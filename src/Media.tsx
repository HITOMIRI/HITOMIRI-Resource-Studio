import { invoke } from '@tauri-apps/api/core';
import { ImagePlus, Play, Repeat2, Square, Upload, Volume2, X } from 'lucide-react';
import { useEffect, useRef, useState, type ReactNode } from 'react';
import { clipGain, errorText, putAsset, newPicture, sizes, type Clip, type ImageSize, type Kind, type Picture, type Wave } from './model';

export function Field({ label, children }: { label: string; children: ReactNode }) {
  return <label className="field"><span>{label}</span>{children}</label>;
}

export function ClipEditor({ clip, wave, onChange, looping, version, allowCueGain = false }: {
  clip: Clip; wave: Wave | null; onChange: (edit: Clip) => void; looping: boolean; version: number; allowCueGain?: boolean;
}) {
  const patch = (changes: Partial<Clip>) => onChange({ ...clip, ...changes });
  const rate = wave?.rate ?? 48000;
  const lastFrame = wave?.frames ?? 1;
  const start = clip.loopFrames?.[0] ?? (clip.loopStartMs === null ? 0 : Math.round(clip.loopStartMs * rate / 1000));
  const end = clip.loopFrames?.[1] ?? lastFrame;
  const enabled = clip.loopFrames !== null || clip.loopStartMs !== null;
  const cueGainInvalid = clip.cueGain != null && (!Number.isFinite(clip.cueGain) || clip.cueGain <= 0 || clip.cueGain > 4);
  const setRange = (first: number, last: number) => {
    if (version === 1) patch({ loopStartMs: Math.round(first * 1000 / rate), loopFrames: null });
    else patch({ loopFrames: [first, last], loopStartMs: null });
  };
  return <>
    <div className="form-grid">
      <Field label="起始时间（秒）"><input type="number" min="0" step="0.001" value={clip.trimStart}
        onChange={e => patch({ trimStart: Number(e.target.value) })} /></Field>
      <Field label="结束时间（秒）"><input type="number" min="0" step="0.001" value={clip.trimEnd ?? ''}
        placeholder={wave ? wave.sourceSeconds.toFixed(3) : '到文件结尾'}
        onChange={e => patch({ trimEnd: e.target.value === '' ? null : Number(e.target.value) })} /></Field>
    </div>
    <Field label={'增益 · ' + clip.gainDb + ' dB'}><input type="range" {...clipGain} value={clip.gainDb} onChange={e => patch({ gainDb: Number(e.target.value) })} /></Field>
    {wave?.clipped && <p className="warning-text" role="status">波峰超过满幅。降低增益可以避免削波。</p>}
    {allowCueGain ? <section className="settings-group">
      <Field label="回放增益倍率（cueGains）"><input type="number" min="0.01" max="4" step="any" placeholder="1（默认）"
        value={clip.cueGain ?? ''} onChange={e => patch({ cueGain: e.target.value === '' ? null : Number(e.target.value) })} /></Field>
      {cueGainInvalid ? <p className="error-text" role="alert">回放增益倍率须大于 0 且不超过 4。</p> :
        <p className="hint">仅写入 manifest.json，由游戏以 0–4 倍增益播放，不改动 WAV 采样（留空或填 1 为默认倍率）。</p>}
    </section> : clip.cueGain != null && <section className="settings-group">
      <p className="warning-text" role="status">v1 打击音包不支持回放增益倍率（cueGains），请清除或升级到 v2。</p>
      <div className="button-row"><button className="compact" onClick={() => patch({ cueGain: null })}>清除回放增益倍率</button></div>
    </section>}
    {looping && <section className="settings-group">
      <label className="check-line"><input type="checkbox" checked={enabled} onChange={e => {
        if (e.target.checked) setRange(0, lastFrame);
        else patch({ loopFrames: null, loopStartMs: null });
      }} /> 自定义循环区间</label>
      {enabled && <>
        <div className="form-grid">
          <Field label={version === 1 ? '起点（毫秒）' : '起点（采样帧）'}><input type="number" min="0" max={version === 1 ? undefined : Math.max(0, lastFrame - 1)}
            value={version === 1 ? clip.loopStartMs ?? 0 : start}
            onChange={e => version === 1 ? patch({ loopStartMs: Number(e.target.value) }) : setRange(Number(e.target.value), end)} /></Field>
          <Field label="终点（采样帧）"><input type="number" min="1" max={lastFrame} value={end}
            readOnly={version === 1} onChange={e => setRange(start, Number(e.target.value))} /></Field>
        </div>
        <p className="hint">{version === 1 ? 'v1 从音频末尾回到指定的毫秒位置。' : '点击波形标记起点，按住 Shift 点击标记终点。'}</p>
      </>}
    </section>}
  </>;
}

export function useWave(root: string, edit?: Clip) {
  const [state, set] = useState<{ wave: Wave | null; error: string }>({ wave: null, error: '' });
  useEffect(() => {
    let active = true;
    if (!edit) { set({ wave: null, error: '' }); return; }
    set({ wave: null, error: '' });
    const timeout = window.setTimeout(() => {
      invoke<Wave>('waveform', { root, edit }).then(wave => {
        if (active) set({ wave, error: '' });
      }).catch(error => { if (active) set({ wave: null, error: errorText(error) }); });
    }, 140);
    return () => { active = false; window.clearTimeout(timeout); };
  }, [root, edit]);
  return state;
}

type ClipCheck = { clipped: boolean } | { error: string };

function peakKey(clip: Clip) {
  return JSON.stringify([clip.asset, clip.trimStart, clip.trimEnd, clip.preserveRate]);
}

export function useClipChecks(root: string, kind: Kind, clips?: Record<string, Clip>) {
  const [results, setResults] = useState<ReadonlyMap<string, ClipCheck>>(() => new Map());
  const checked = useRef(new Map<string, ClipCheck>());
  const peaks = useRef(new Map<string, number>());
  const worker = useRef(Promise.resolve());

  useEffect(() => {
    if (!clips) return;
    let active = true;
    const timeout = window.setTimeout(() => {
      // Let the previous request finish before starting a new decode.
      worker.current = worker.current.then(async () => {
        if (!active) return;
        const requests = new Map<string, { edit: Clip; source: string }>();
        const sources = new Set<string>();
        for (const edit of Object.values(clips)) {
          const source = peakKey(edit);
          sources.add(source);
          requests.set(`${source}:${edit.gainDb}`, { edit, source });
        }
        for (const source of peaks.current.keys()) {
          if (!sources.has(source)) peaks.current.delete(source);
        }
        const cache = checked.current;
        for (const [key, check] of cache) {
          // Rebinding the same file can repair a missing asset without changing its hash.
          if (!requests.has(key) || 'error' in check) cache.delete(key);
        }
        setResults(new Map(cache));

        for (const [key, { edit, source }] of requests) {
          if (cache.has(key)) continue;
          let check: ClipCheck;
          try {
            const { peak, clipped } = await invoke<{ peak: number; clipped: boolean }>('audio_clip_status', {
              root, edit, kind, cachedPeak: peaks.current.get(source) ?? null,
            });
            peaks.current.set(source, peak);
            check = { clipped };
          } catch (error) {
            check = { error: errorText(error) };
          }
          if (!active) return;
          cache.set(key, check);
          setResults(new Map(cache));
        }
      });
    }, 140);
    return () => { active = false; window.clearTimeout(timeout); };
  }, [root, kind, clips]);

  return (edit: Clip) => results.get(`${peakKey(edit)}:${edit.gainDb}`);
}

function Waveform({ wave, clip, mark }: { wave: Wave; clip: Clip; mark?: (frame: number, end: boolean) => void }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const node = canvas.current!;
    function draw() {
      const scale = window.devicePixelRatio;
      const width = node.clientWidth, height = node.clientHeight;
      node.width = width * scale; node.height = height * scale;
      const ctx = node.getContext('2d');
      if (!ctx) return;
      ctx.scale(scale, scale);
      const center = height / 2;
      ctx.fillStyle = '#f5fbff';
      ctx.fillRect(0, 0, width, height);
      const loop = clip.loopFrames ?? (clip.loopStartMs === null ? null : [clip.loopStartMs * wave.rate / 1000, wave.frames]);
      if (loop) {
        ctx.fillStyle = '#daf2fd';
        ctx.fillRect(loop[0] / wave.frames * width, 0, (loop[1] - loop[0]) / wave.frames * width, height);
      }
      ctx.fillStyle = '#e1f2fb';
      for (let x = 0; x <= width; x += width / 8) {
        if (width === 0) break;
        ctx.fillRect(x, 0, 1, height);
      }
      ctx.fillRect(0, center, width, 1);
      const step = width / wave.peaks.length;
      ctx.fillStyle = '#189dd4';
      wave.peaks.forEach((peak, i) => ctx.fillRect(i * step, center - peak * (center - 6), Math.max(1, step - 1), Math.max(1, peak * (height - 12))));
      if (loop) {
        ctx.fillStyle = '#1c3552';
        for (const frame of loop) {
          const x = Math.min(width - 2, frame / wave.frames * width);
          ctx.fillRect(x, 0, 2, height);
          ctx.fillStyle = '#36bff0';
          ctx.fillRect(x - 2, 0, 6, 4);
          ctx.fillStyle = '#1c3552';
        }
      }
    }
    const observer = new ResizeObserver(draw);
    observer.observe(node);
    draw();
    return () => observer.disconnect();
  }, [wave, clip]);
  return <canvas className={'waveform' + (mark ? ' markable' : '')} ref={canvas} aria-label="导出音频波形"
    onPointerDown={mark ? event => {
      const rect = event.currentTarget.getBoundingClientRect();
      mark(Math.round((event.clientX - rect.left) / rect.width * wave.frames), event.shiftKey);
    } : undefined} />;
}

export function AudioPreview({ root, clip, wave, error, looping, mix, mixOptions, onMark, volume = 1, mixVolume = 1, overlayEnabled = false, overlayLabel = '试听 TAP + EX' }: {
  root: string; clip?: Clip; wave: Wave | null; error: string; looping: boolean; mix?: Clip; mixOptions?: ReactNode;
  onMark?: (frame: number, end: boolean) => void; volume?: number; mixVolume?: number; overlayEnabled?: boolean; overlayLabel?: string;
}) {
  const engine = useRef<AudioContext | null>(null);
  const players = useRef<AudioBufferSourceNode[]>([]);
  const generation = useRef(0);
  const [playing, setPlaying] = useState(false);
  const [errorAudio, setError] = useState('');
  function stop() {
    generation.current++;
    players.current.splice(0).forEach(player => player.stop());
    setPlaying(false);
  }
  useEffect(() => { stop(); setError(''); }, [root, clip, mix, volume, mixVolume]);
  useEffect(() => () => {
    generation.current++;
    players.current.splice(0).forEach(player => player.stop());
    if (engine.current) void engine.current.close();
  }, []);
  async function play(repeat: boolean, both: boolean) {
    if (!clip || !wave) return;
    stop();
    setError('');
    const request = generation.current;
    try {
      const context = engine.current ??= new AudioContext();
      await context.resume();
      const clips = both && mix ? [clip, mix] : [clip];
      const decoded = await Promise.all(clips.map(async edit =>
        context.decodeAudioData(await invoke<ArrayBuffer>('audio_preview', { root, edit }))));
      if (generation.current !== request) return;
      const start = context.currentTime + 0.025;
      const scale = both && mix ? 0.5 : 1;
      let left = decoded.length;
      const next = decoded.map((buffer, index) => {
        const gain = context.createGain();
        const factor = index === 0 ? volume : mixVolume;
        gain.gain.value = scale * Math.max(0, Math.min(4, Number.isFinite(factor) ? factor : 1));
        gain.connect(context.destination);
        const player = context.createBufferSource();
        player.buffer = buffer;
        player.connect(gain);
        player.loop = repeat;
        if (repeat) {
          if (clip.loopFrames) {
            const [from, to] = clip.loopFrames;
            if (from >= to || to > wave.frames) throw new Error('请先修正循环区间');
            player.loopStart = from / wave.rate;
            player.loopEnd = to / wave.rate;
          } else if (clip.loopStartMs !== null) {
            if (clip.loopStartMs / 1000 >= buffer.duration) throw new Error('循环起点超出音频末尾');
            player.loopStart = clip.loopStartMs / 1000;
          }
        }
        player.onended = () => {
          player.disconnect();
          gain.disconnect();
          if (generation.current !== request) return;
          players.current = players.current.filter(active => active !== player);
          if (--left === 0) setPlaying(false);
        };
        return player;
      });
      players.current = next;
      next.forEach(player => player.start(start));
      setPlaying(true);
    } catch (reason) {
      if (generation.current === request) setError(errorText(reason));
    }
  }
  return <div className="preview-card audio-preview">
    <div className="preview-title"><Volume2 size={17} /><span>试听</span></div>
    {!clip ? <div className="preview-empty">添加音频后试听</div> : wave ?
      <><Waveform wave={wave} clip={clip} mark={onMark} />
        <div className="wave-meta"><span>0:00</span><span>{(wave.frames / wave.rate).toFixed(3)} 秒</span><span>{(wave.rate / 1000).toFixed(1)} kHz</span></div></> :
      <div className="preview-empty" role="status">{error || '正在生成波形…'}</div>}
    <div className="button-row audio-actions">
      <button className="primary" disabled={!wave || playing} onClick={() => void play(false, false)}><Play size={16} />试听</button>
      <button className="icon-button" title="停止试听" aria-label="停止试听" disabled={!playing} onClick={stop}><Square size={16} /></button>
      {looping && <button disabled={!wave || playing} onClick={() => void play(true, false)}><Repeat2 size={16} />循环试听</button>}
    </div>
    {overlayEnabled && <div className="settings-group">
      {mixOptions}
      <button disabled={!wave || !mix || playing} onClick={() => void play(false, true)}><Play size={16} />{overlayLabel}</button>
      {!mix && <p className="hint">请先添加所选音色的 TAP，或设置默认 TAP。</p>}
    </div>}
    {errorAudio && <p className="error-text" role="alert">{errorAudio}</p>}
  </div>;
}

export function ImageEditor({ root, image, size, onChange, onError }: {
  root: string; image?: Picture | null; size: ImageSize; onChange: (value: Picture | null) => void; onError: (error: unknown) => void;
}) {
  async function select() {
    try {
      const asset = await putAsset(root, false);
      if (asset) onChange(newPicture(asset));
    } catch (error) { onError(error); }
  }
  return <>
    <div className="button-row">
      <button className={image ? '' : 'primary'} onClick={() => void select()}>{image ? <Upload size={17} /> : <ImagePlus size={17} />}{image ? '更换图片' : '选择图片'}</button>
      {image && <button onClick={() => onChange(null)} aria-label="移除图片" title="移除图片"><X size={16} /></button>}
    </div>
    {image && <>
      <label className="check-line"><input type="checkbox" checked={image.originalSize} onChange={e => onChange({ ...image, originalSize: e.target.checked })} /> 保留原始画幅</label>
      {!image.originalSize && <>
        <Field label={'缩放 · ' + image.zoom.toFixed(2) + '×'}><input type="range" min="1" max="5" step=".01" value={image.zoom}
          onChange={e => onChange({ ...image, zoom: Number(e.target.value) })} /></Field>
        <Field label="水平位置"><input type="range" min="-1" max="1" step=".01" value={image.x} onChange={e => onChange({ ...image, x: Number(e.target.value) })} /></Field>
        <Field label="垂直位置"><input type="range" min="-1" max="1" step=".01" value={image.y} onChange={e => onChange({ ...image, y: Number(e.target.value) })} /></Field>
      </>}
    </>}
    <p className="hint">PNG / JPEG · 参考画幅 {sizes[size].width} × {sizes[size].height}</p>
  </>;
}

export function usePicture(root: string, size: ImageSize, edit?: Picture | null) {
  const [url, setUrl] = useState('');
  const [message, setMessage] = useState('');
  useEffect(() => {
    let active = true;
    let objectUrl = '';
    setUrl('');
    setMessage('');
    if (!edit) return;
    const timeout = window.setTimeout(() => {
      invoke<ArrayBuffer>('picture_preview', { root, edit, size }).then(data => {
        if (!active) return;
        objectUrl = URL.createObjectURL(new Blob([data], { type: 'image/png' }));
        setUrl(objectUrl);
      }).catch(error => { if (active) setMessage(errorText(error)); });
    }, 90);
    return () => { active = false; window.clearTimeout(timeout); if (objectUrl) URL.revokeObjectURL(objectUrl); };
  }, [root, size, edit]);
  return { url, message };
}

export function ImagePreview({ root, size, image, active, onSelect }: {
  root: string; size: ImageSize; image?: Picture | null; active?: boolean; onSelect?: () => void;
}) {
  const { url, message } = usePicture(root, size, image);
  return <div className={'image-tile' + (active ? ' active' : '')}>
    {onSelect ? <button className="image-tile-label" onClick={onSelect}>{sizes[size].label}</button> : <span className="image-tile-label">{sizes[size].label}</span>}
    <div className={'checker image-frame image-' + size} style={{ aspectRatio: sizes[size].width + '/' + sizes[size].height }}>
      {url ? <img src={url} alt={sizes[size].label + '预览'} /> : <span>{message || (image ? '正在渲染…' : '尚未添加')}</span>}
    </div>
  </div>;
}
