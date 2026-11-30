use crate::{
    Result, audio,
    catalogue::{catalogue, slots},
    project::{AudioEdit, Kind, Project, asset_path, put_asset},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    format_version: u8,
    id: String,
    name: String,
    sounds: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    loop_start_ms: BTreeMap<String, u32>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    loop_frames: BTreeMap<String, [u32; 2]>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    cue_gains: BTreeMap<String, f64>,
}

fn deserialize_present<'de, T, D>(deserializer: D) -> std::result::Result<Option<T>, D::Error>
where
    T: Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    T::deserialize(deserializer).map(Some)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ManifestInput {
    format_version: u8,
    id: String,
    name: String,
    sounds: BTreeMap<String, String>,
    #[serde(default)]
    loop_start_ms: BTreeMap<String, u32>,
    #[serde(default)]
    loop_frames: BTreeMap<String, [u32; 2]>,
    #[serde(default, deserialize_with = "deserialize_present")]
    cue_gains: Option<Option<BTreeMap<String, f64>>>,
}

pub fn valid_identity(id: &str, name: &str, kind: Kind, version: u8) -> Result<()> {
    if version != 1 && !(kind == Kind::Hit && version == 2) {
        return Err("音效包版本不受支持".into());
    }
    let name = name.trim();
    if id.is_empty()
        || id.len() > 64
        || !id
            .bytes()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || b"._-".contains(&ch))
    {
        return Err("音效包 ID 仅接受 1–64 个小写字母、数字、点、下划线和短横线".into());
    }
    if name.is_empty() || name.encode_utf16().count() > 80 || name.chars().any(char::is_control) {
        return Err("音效包名称须包含 1–80 个字符".into());
    }
    Ok(())
}

fn limits(kind: Kind, version: u8) -> (usize, usize) {
    if kind == Kind::Hit && version == 1 {
        (128, 16 * 1024 * 1024)
    } else {
        (256, 64 * 1024 * 1024)
    }
}

fn member_path(name: &str) -> bool {
    !name.contains(['\\', ':', '\0'])
        && name
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}

fn verify_directory_count(input: &[u8], start: u64, expected: usize) -> Result<()> {
    // ZipArchive indexes entries by name before exposing them. Count central records
    // before relying on that index to reject name collisions.
    let mut offset = start as usize;
    let mut count = 0;
    while let Some(header) = input
        .get(offset..offset + 46)
        .filter(|h| &h[..4] == b"PK\x01\x02")
    {
        count += 1;
        if count > expected {
            return Err("压缩包包含重复条目".into());
        }
        let extra = [28, 30, 32]
            .into_iter()
            .map(|i| u16::from_le_bytes([header[i], header[i + 1]]) as usize)
            .sum::<usize>();
        offset += 46 + extra;
    }
    if count != expected {
        return Err("压缩包目录条目不完整".into());
    }
    Ok(())
}

fn read_entry(zip: &mut ZipArchive<Cursor<&[u8]>>, index: usize) -> Result<Vec<u8>> {
    let mut entry = zip.by_index(index)?;
    let size = entry.size();
    let mut bytes = Vec::with_capacity(size as usize);
    (&mut entry).take(size + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 != size {
        return Err("压缩包包含长度不符的文件".into());
    }
    Ok(bytes)
}

pub fn unpack(root: &Path, source: &Path, kind: Kind) -> Result<Project> {
    const MAX: usize = 64 * 1024 * 1024;
    if source.metadata()?.len() > MAX as u64 {
        return Err("音效包超过 64 MiB".into());
    }
    let input = fs::read(source)?;
    let mut archive = ZipArchive::new(Cursor::new(input.as_slice()))?;
    if archive.len() > 256 {
        return Err("音效包条目数超出限制".into());
    }
    verify_directory_count(&input, archive.central_directory_start(), archive.len())?;
    let mut entries = HashMap::new();
    let mut total = 0_u64;
    for index in 0..archive.len() {
        let entry = archive.by_index(index)?;
        let name = entry.name().trim_end_matches('/');
        if !member_path(name)
            || entry.is_symlink()
            || entries.insert(name.to_ascii_lowercase(), index).is_some()
        {
            return Err("压缩包包含无效路径或同名条目".into());
        }
        total = total.checked_add(entry.size()).ok_or("无效的压缩包长度")?;
        if total > MAX as u64 {
            return Err("音效包解压后超过 64 MiB".into());
        }
    }
    let &index = entries.get("manifest.json").ok_or("找不到 manifest.json")?;
    let manifest_index = index;
    if archive.by_index(index)?.size() > 32 * 1024 {
        return Err("manifest.json 超出 32 KiB".into());
    }
    let bytes = read_entry(&mut archive, index)?;
    let manifest: ManifestInput =
        serde_json::from_str(std::str::from_utf8(&bytes)?.trim_start_matches('\u{feff}'))?;
    let version = manifest.format_version;
    valid_identity(&manifest.id, &manifest.name, kind, version)?;
    let (max_entries, max_bytes) = limits(kind, version);
    if archive.len() > max_entries || input.len() > max_bytes || total > max_bytes as u64 {
        return Err("音效包尺寸超出该版本的限制".into());
    }
    if manifest.sounds.is_empty() {
        return Err("音效包至少需要一条音效".into());
    }
    for key in manifest.loop_start_ms.keys() {
        if kind == Kind::System
            || !matches!(key.as_str(), "slideloop" | "airholdloop")
            || !manifest.sounds.contains_key(key)
        {
            return Err(format!("{key} 的毫秒循环点不适用").into());
        }
    }
    let set = catalogue();
    let allowed = slots(&set, kind);
    for key in manifest.loop_frames.keys() {
        if version != 2
            || !allowed.iter().any(|s| s.id == *key && s.looping)
            || !manifest.sounds.contains_key(key)
            || manifest.loop_start_ms.contains_key(key)
        {
            return Err(format!("{key} 的采样帧循环点不适用").into());
        }
    }
    let supports_cue_gains = kind == Kind::System || version == 2;
    let cue_gains = match manifest.cue_gains {
        None => BTreeMap::new(),
        Some(Some(gains)) if supports_cue_gains => {
            for (key, &gain) in &gains {
                if !manifest.sounds.contains_key(key)
                    || !gain.is_finite()
                    || gain <= 0.0
                    || gain > 4.0
                {
                    return Err(format!("{key} 的回放增益倍率无效").into());
                }
            }
            gains
        }
        Some(_) => return Err("此版本不支持回放增益倍率（cueGains）".into()),
    };
    let mut read = HashMap::new();
    let mut project = Project::new(kind, manifest.id, manifest.name);
    project.format_version = version;
    for (id, member) in manifest.sounds {
        if !allowed.iter().any(|s| s.id == id && s.version <= version)
            || !member_path(&member)
            || !member.starts_with("sounds/")
            || !member.to_ascii_lowercase().ends_with(".wav")
        {
            return Err(format!("{id} 的音效槽位或 WAV 路径无效").into());
        }
        let &index = entries
            .get(&member.to_ascii_lowercase())
            .ok_or_else(|| format!("{id} 缺少 {member}"))?;
        if let std::collections::hash_map::Entry::Vacant(entry) = read.entry(index) {
            let bytes = read_entry(&mut archive, index)?;
            let (frames, rate) = audio::pcm_info(&bytes, kind.sound_pack_limit())
                .map_err(|e| format!("{id} · {e}"))?;
            entry.insert((put_asset(root, "wav", &bytes)?, frames, rate));
        }
        let (asset, frames, rate) = &read[&index];
        let edit = AudioEdit {
            asset: asset.clone(),
            cue_gain: cue_gains.get(&id).copied(),
            loop_frames: manifest.loop_frames.get(&id).copied(),
            loop_start_ms: manifest.loop_start_ms.get(&id).copied(),
            preserve_rate: true,
            ..Default::default()
        };
        audio::loop_bounds(&edit, *frames, *rate).map_err(|e| format!("{id} · {e}"))?;
        project.clips.insert(id, edit);
    }
    for index in 0..archive.len() {
        if index == manifest_index || read.contains_key(&index) {
            continue;
        }
        let entry = archive.by_index(index)?;
        if entry.is_dir() {
            continue;
        }
        let name = entry.name().to_owned();
        drop(entry);
        let data = read_entry(&mut archive, index)?;
        project
            .pack_extras
            .insert(name, put_asset(root, "bin", &data)?);
    }
    Ok(project)
}

pub struct PackBuilder {
    manifest: Manifest,
    kind: Kind,
    wavs: BTreeMap<String, Vec<u8>>,
    names: HashMap<[u8; 32], String>,
    allowed: HashSet<String>,
    looping: HashSet<String>,
    extras: BTreeMap<String, Vec<u8>>,
}

impl PackBuilder {
    pub fn new(root: &Path, project: &Project) -> Result<Self> {
        valid_identity(
            &project.id,
            &project.name,
            project.kind,
            project.format_version,
        )?;
        let set = catalogue();
        let available = slots(&set, project.kind)
            .iter()
            .filter(|s| s.version <= project.format_version);
        let mut extras = BTreeMap::new();
        for (name, asset) in &project.pack_extras {
            if !member_path(name)
                || name.eq_ignore_ascii_case("manifest.json")
                || extras
                    .keys()
                    .any(|path: &String| path.eq_ignore_ascii_case(name))
            {
                return Err("附带文件含有无效路径或同名条目".into());
            }
            extras.insert(name.clone(), fs::read(asset_path(root, asset)?)?);
        }
        Ok(Self {
            manifest: Manifest {
                format_version: project.format_version,
                id: project.id.clone(),
                name: project.name.trim().into(),
                sounds: BTreeMap::new(),
                loop_start_ms: BTreeMap::new(),
                loop_frames: BTreeMap::new(),
                cue_gains: BTreeMap::new(),
            },
            kind: project.kind,
            wavs: BTreeMap::new(),
            extras,
            names: HashMap::new(),
            allowed: available.clone().map(|s| s.id.clone()).collect(),
            looping: available
                .filter(|s| s.looping)
                .map(|s| s.id.clone())
                .collect(),
        })
    }

    pub fn add(&mut self, root: &Path, key: &str, edit: &AudioEdit) -> Result<bool> {
        if !self.allowed.contains(key) {
            return Err("此版本没有该音效槽".into());
        }
        let limit = self.kind.sound_pack_limit();
        let rendered = audio::render(root, edit, limit)?;
        let (frames, rate) = audio::pcm_info(&rendered.bytes, limit)?;
        if let Some(region) = audio::loop_bounds(edit, frames, rate)? {
            if !self.looping.contains(key) {
                return Err("此槽位不支持循环".into());
            }
            if let Some(milliseconds) = edit.loop_start_ms {
                if !matches!(key, "slideloop" | "airholdloop") {
                    return Err("此槽位只支持采样帧循环点".into());
                }
                self.manifest.loop_start_ms.insert(key.into(), milliseconds);
            } else if self.manifest.format_version == 2 {
                self.manifest.loop_frames.insert(key.into(), region);
            } else {
                return Err("v1 只支持以毫秒为单位的循环起点".into());
            }
        }
        if let Some(gain) = edit.cue_gain {
            if self.kind == Kind::Hit && self.manifest.format_version == 1 {
                return Err("v1 打击音包不支持回放增益倍率（cueGains）".into());
            }
            if !gain.is_finite() || gain <= 0.0 || gain > 4.0 {
                return Err("回放增益倍率须大于 0 且不超过 4".into());
            }
            if gain != 1.0 {
                self.manifest.cue_gains.insert(key.into(), gain);
            }
        }
        let sum: [u8; 32] = Sha256::digest(&rendered.bytes).into();
        let name = self.names.entry(sum).or_insert_with(|| {
            let mut name = format!("sounds/{key}.wav");
            let mut n = 2;
            while self
                .extras
                .keys()
                .any(|path| path.eq_ignore_ascii_case(&name))
            {
                name = format!("sounds/{key}-{n}.wav");
                n += 1;
            }
            self.wavs.insert(name.clone(), rendered.bytes);
            name
        });
        self.manifest.sounds.insert(key.to_owned(), name.clone());
        Ok(rendered.clipped)
    }

    pub fn finish(self) -> Result<Vec<u8>> {
        if self.manifest.sounds.is_empty() {
            return Err("请至少设置一条音效".into());
        }
        let manifest = serde_json::to_vec(&self.manifest)?;
        let (count, bytes) = limits(self.kind, self.manifest.format_version);
        if manifest.len() > 32 * 1024
            || self.wavs.len() + self.extras.len() + 1 > count
            || manifest.len()
                + self
                    .wavs
                    .values()
                    .chain(self.extras.values())
                    .map(Vec::len)
                    .sum::<usize>()
                > bytes
        {
            return Err("音效包超过该版本的文件数或容量限制".into());
        }
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        let options =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        zip.start_file("manifest.json", options)?;
        zip.write_all(&manifest)?;
        for (path, wav) in self.wavs.into_iter().chain(self.extras) {
            zip.start_file(path, options)?;
            zip.write_all(&wav)?;
        }
        let result = zip.finish()?.into_inner();
        if result.len() > bytes {
            return Err("压缩包超过该版本的容量限制".into());
        }
        Ok(result)
    }
}
