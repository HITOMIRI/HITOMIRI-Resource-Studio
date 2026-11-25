use crate::{
    Result,
    project::{AudioEdit, asset_path},
};
use serde::Serialize;
use std::{f64::consts::PI, fs, io::Cursor, path::Path};
use symphonia::core::{
    audio::SampleBuffer, codecs::DecoderOptions, errors::Error, formats::FormatOptions,
    io::MediaSourceStream, meta::MetadataOptions, probe::Hint,
};

pub struct Pcm {
    pub rate: u32,
    pub channels: u16,
    pub samples: Vec<f32>,
}

impl Pcm {
    pub fn frames(&self) -> usize {
        self.samples.len() / self.channels as usize
    }
    pub fn seconds(&self) -> f64 {
        self.frames() as f64 / self.rate as f64
    }
}

pub fn decode(input: &[u8], extension: &str) -> Result<Pcm> {
    let mut hint = Hint::new();
    hint.with_extension(extension);
    let stream = MediaSourceStream::new(Box::new(Cursor::new(input.to_vec())), Default::default());
    let mut format = symphonia::default::get_probe()
        .format(
            &hint,
            stream,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )?
        .format;
    let track = format.default_track().ok_or("音频文件没有可用轨道")?;
    let (id, delay, padding) = (
        track.id,
        track.codec_params.delay.unwrap_or(0),
        track.codec_params.padding.unwrap_or(0),
    );
    let mut decoder =
        symphonia::default::get_codecs().make(&track.codec_params, &DecoderOptions::default())?;
    let mut result = Pcm {
        rate: 0,
        channels: 1,
        samples: Vec::new(),
    };
    loop {
        let packet = match format.next_packet() {
            Ok(packet) => packet,
            Err(Error::IoError(ref error)) if error.kind() == std::io::ErrorKind::UnexpectedEof => {
                break;
            }
            Err(error) => return Err(error.into()),
        };
        if packet.track_id() != id {
            continue;
        }
        let decoded = decoder.decode(&packet)?;
        let spec = *decoded.spec();
        let channels = spec.channels.count();
        if !matches!(channels, 1 | 2) || !(8000..=192000).contains(&spec.rate) {
            return Err("音频须为单声道或双声道，采样率 8–192 kHz".into());
        }
        if result.rate == 0 {
            result.rate = spec.rate;
            result.channels = channels as u16;
        } else if result.rate != spec.rate || result.channels != channels as u16 {
            return Err("同一音频中的采样率或声道数发生变化".into());
        }
        let mut buffer = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
        buffer.copy_interleaved_ref(decoded);
        if result.samples.len() + buffer.samples().len() > 16_000_000 {
            return Err("音频超过可编辑的采样帧上限".into());
        }
        result.samples.extend_from_slice(buffer.samples());
    }
    if result.samples.is_empty() || result.samples.iter().any(|value| !value.is_finite()) {
        return Err("音频为空或含有无效采样".into());
    }
    if extension == "mp3" && ((delay + padding) as usize) < result.frames() {
        let start = delay as usize * result.channels as usize;
        let end = result.samples.len() - padding as usize * result.channels as usize;
        result.samples.truncate(end);
        result.samples.drain(..start);
    }
    Ok(result)
}

fn resample(samples: &[f32], channels: usize, from: u32, to: u32) -> Vec<f32> {
    let steps = ((samples.len() / channels) as f64 * to as f64 / from as f64).round() as usize;
    let frames = samples.len() / channels;
    let mut result = Vec::with_capacity(steps * channels);
    let cutoff = (to as f64 / from as f64).min(1.0);
    for i in 0..steps {
        let at = i as f64 * from as f64 / to as f64;
        let center = at.floor() as isize;
        let mut weighted = [0.0; 2];
        let mut total = 0.0;
        for offset in -11..=12 {
            let distance = at - (center + offset) as f64;
            if distance.abs() >= 12.0 {
                continue;
            }
            let angle = PI * distance * cutoff;
            let sinc = if angle.abs() < 1e-12 {
                cutoff
            } else {
                cutoff * angle.sin() / angle
            };
            let weight = sinc * (0.5 + 0.5 * (distance * PI / 12.0).cos());
            let index = (center + offset).clamp(0, frames as isize - 1) as usize * channels;
            for channel in 0..channels {
                weighted[channel] += samples[index + channel] as f64 * weight;
            }
            total += weight;
        }
        result.extend(
            weighted[..channels]
                .iter()
                .map(|value| (value / total) as f32),
        );
    }
    result
}

pub struct Rendered {
    pub pcm: Pcm,
    pub bytes: Vec<u8>,
    pub clipped: bool,
}

fn load_source(root: &Path, edit: &AudioEdit) -> Result<(Vec<u8>, Pcm)> {
    let path = asset_path(root, &edit.asset)?;
    let bytes = fs::read(&path)?;
    let source = decode(
        &bytes,
        path.extension().and_then(|ext| ext.to_str()).unwrap_or(""),
    )?;
    Ok((bytes, source))
}

fn prepare_pcm(source: &Pcm, edit: &AudioEdit, seconds_limit: Option<u32>) -> Result<(Pcm, bool)> {
    let end = edit.trim_end.unwrap_or(source.seconds());
    if !edit.trim_start.is_finite()
        || !end.is_finite()
        || edit.trim_start < 0.0
        || end <= edit.trim_start
        || end > source.seconds() + 0.5 / source.rate as f64
    {
        return Err("截取范围或增益无效".into());
    }
    let first = (edit.trim_start * source.rate as f64).round() as usize;
    let last = ((end * source.rate as f64).round() as usize).min(source.frames());
    if first >= last {
        return Err("截取后没有采样帧".into());
    }
    let rate = if edit.preserve_rate && matches!(source.rate, 44100 | 48000) {
        source.rate
    } else {
        48000
    };
    if seconds_limit.is_some_and(|limit| {
        ((last - first) as f64 * rate as f64 / source.rate as f64).round() > (rate * limit) as f64
    }) {
        return Err(format!("导出音效超过 {} 秒，请缩短截取范围", seconds_limit.unwrap()).into());
    }
    let channels = source.channels as usize;
    let selected = &source.samples[first * channels..last * channels];
    let samples = if rate == source.rate {
        selected.to_vec()
    } else {
        resample(selected, channels, source.rate, rate)
    };
    if samples.is_empty() {
        return Err("重新采样后没有音频".into());
    }
    let pcm = Pcm {
        channels: source.channels,
        rate,
        samples,
    };
    Ok((pcm, first == 0 && last == source.frames()))
}

fn gain_factor(gain_db: f64) -> Result<f32> {
    if !(-60.0..=24.0).contains(&gain_db) {
        return Err("截取范围或增益无效".into());
    }
    Ok(10.0_f32.powf(gain_db as f32 / 20.0))
}

fn exceeds_full_scale(sample: f32) -> bool {
    sample.abs() > 1.0
}

fn apply_gain(pcm: &mut Pcm, gain: f32) -> bool {
    for value in &mut pcm.samples {
        *value *= gain;
    }
    pcm.samples.iter().copied().any(exceeds_full_scale)
}

#[derive(Serialize)]
pub struct ClipStatus {
    pub peak: f32,
    pub clipped: bool,
}

pub fn clip_status(
    root: &Path,
    edit: &AudioEdit,
    seconds_limit: u32,
    cached_peak: Option<f32>,
) -> Result<ClipStatus> {
    let gain = gain_factor(edit.gain_db)?;
    let peak = if let Some(peak) = cached_peak {
        if !peak.is_finite() || peak < 0.0 {
            return Err("无效的音频峰值".into());
        }
        peak
    } else {
        let (_, source) = load_source(root, edit)?;
        let (pcm, _) = prepare_pcm(&source, edit, Some(seconds_limit))?;
        pcm.samples
            .iter()
            .fold(0.0_f32, |peak, sample| peak.max(sample.abs()))
            // Keep the peak JSON-serializable if resampling overflowed an f32.
            .min(f32::MAX)
    };
    Ok(ClipStatus {
        peak,
        clipped: exceeds_full_scale(peak * gain),
    })
}

pub fn render(root: &Path, edit: &AudioEdit, seconds_limit: Option<u32>) -> Result<Rendered> {
    let gain = gain_factor(edit.gain_db)?;
    let (bytes, source) = load_source(root, edit)?;
    let (mut pcm, untrimmed) = prepare_pcm(&source, edit, seconds_limit)?;
    let clipped = apply_gain(&mut pcm, gain);
    let bytes = if untrimmed
        && edit.gain_db == 0.0
        && source.rate == pcm.rate
        && pcm_info(&bytes, None).is_ok()
    {
        bytes
    } else {
        encode(&pcm)?
    };
    Ok(Rendered {
        pcm,
        bytes,
        clipped,
    })
}

pub fn encode(pcm: &Pcm) -> Result<Vec<u8>> {
    let mut bytes = Cursor::new(Vec::new());
    let mut writer = hound::WavWriter::new(
        &mut bytes,
        hound::WavSpec {
            channels: pcm.channels,
            sample_rate: pcm.rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        },
    )?;
    for value in &pcm.samples {
        writer.write_sample((*value * 32768.0).round().clamp(-32768.0, 32767.0) as i16)?;
    }
    writer.finalize()?;
    Ok(bytes.into_inner())
}

pub fn pcm_info(data: &[u8], limit: Option<u32>) -> Result<(u32, u32)> {
    fn u16_at(data: &[u8], offset: usize) -> u16 {
        u16::from_le_bytes(data[offset..offset + 2].try_into().unwrap())
    }
    fn u32_at(data: &[u8], offset: usize) -> u32 {
        u32::from_le_bytes(data[offset..offset + 4].try_into().unwrap())
    }
    let bad = "需要 44.1 或 48 kHz 的单声道／双声道 PCM16 WAV";
    if data.len() < 12
        || &data[..4] != b"RIFF"
        || &data[8..12] != b"WAVE"
        || u32_at(data, 4) as usize != data.len() - 8
    {
        return Err(bad.into());
    }
    let mut offset = 12;
    let (mut rate, mut align, mut frames) = (0, 0, 0);
    while offset + 8 <= data.len() {
        let tag = &data[offset..offset + 4];
        let length = u32_at(data, offset + 4) as usize;
        let start = offset + 8;
        if length > data.len() - start {
            return Err(bad.into());
        }
        let block = &data[start..start + length];
        if tag == b"fmt " {
            if rate != 0 || length < 16 {
                return Err(bad.into());
            }
            let format = u16_at(block, 0);
            let extensible = length >= 40
                && u16_at(block, 16) >= 22
                && u16_at(block, 18) == 16
                && block[24..40]
                    == [
                        1, 0, 0, 0, 0, 0, 0x10, 0, 0x80, 0, 0, 0xaa, 0, 0x38, 0x9b, 0x71,
                    ];
            if (format != 1 && !(format == 0xfffe && extensible)) || u16_at(block, 14) != 16 {
                return Err(bad.into());
            }
            let channels = u16_at(block, 2);
            rate = u32_at(block, 4);
            align = channels as usize * 2;
            if !matches!(channels, 1 | 2)
                || !matches!(rate, 44100 | 48000)
                || u16_at(block, 12) as usize != align
                || u32_at(block, 8) != rate * align as u32
            {
                return Err(bad.into());
            }
        } else if tag == b"data" {
            if align == 0 || frames != 0 || length == 0 || length % align != 0 {
                return Err(bad.into());
            }
            frames = (length / align) as u32;
        }
        offset = start + length + length % 2;
    }
    if frames == 0 || offset != data.len() {
        return Err(bad.into());
    }
    if limit.is_some_and(|seconds| frames > rate * seconds) {
        return Err("包内音频时长超出格式限制".into());
    }
    Ok((frames, rate))
}

pub fn loop_bounds(edit: &AudioEdit, frames: u32, rate: u32) -> Result<Option<[u32; 2]>> {
    match (edit.loop_frames, edit.loop_start_ms) {
        (None, None) => Ok(None),
        (Some([start, end]), None) if start < end && end <= frames => Ok(Some([start, end])),
        (None, Some(ms))
            if ((ms as f64 * rate as f64 / 1000.0).round_ties_even() as u32) < frames =>
        {
            Ok(Some([
                ((ms as f64 * rate as f64 / 1000.0).round_ties_even() as u32),
                frames,
            ]))
        }
        _ => Err("循环起点须早于终点，且两点都在导出音频内".into()),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WaveInfo {
    pub source_seconds: f64,
    pub frames: usize,
    pub rate: u32,
    pub peaks: Vec<f32>,
    pub clipped: bool,
}

pub fn wave_info(root: &Path, edit: &AudioEdit) -> Result<WaveInfo> {
    let gain = gain_factor(edit.gain_db)?;
    let (_, source) = load_source(root, edit)?;
    let (mut pcm, _) = prepare_pcm(&source, edit, None)?;
    let clipped = apply_gain(&mut pcm, gain);
    let block = pcm.samples.len().div_ceil(320).max(1);
    let peaks = pcm
        .samples
        .chunks(block)
        .map(|group| {
            group
                .iter()
                .fold(0.0_f32, |max, value| max.max(value.abs()).min(1.0))
        })
        .collect();
    Ok(WaveInfo {
        source_seconds: source.seconds(),
        frames: pcm.frames(),
        rate: pcm.rate,
        peaks,
        clipped,
    })
}
