import { getCurrentWebview } from '@tauri-apps/api/webview';
import { ChevronRight, FileAudio, ImageIcon, Plus, Search, Trash2, Upload, X } from 'lucide-react';
import { useEffect, useId, useRef, useState, type ClipboardEvent, type ReactNode } from 'react';
import registry from '../compatibility/slots.json';
import { AudioPreview, ClipEditor, Field, ImageEditor, ImagePreview, useClipChecks, usePicture, useWave } from './Media';
import {
  clipGain, emptyLocale, emptyTrophy, languages, newClip, newPicture, putAsset, sizes,
  type Clip, type Form, type Language, type Locale, type OpenProject, type Picture, type ProjectPatch, type Size, type Slot, type Trophy,
} from './model';

export interface EditorProps extends OpenProject {
  change: (patch: ProjectPatch) => void;
  onError: (reason: unknown) => void;
}
const languageKeys = Object.keys(languages) as Language[];
const pictureSizes: Size[] = ['sm', 'md', 'lg'];

function Panels({ left, content, right }: { left: ReactNode; content: ReactNode; right: ReactNode }) {
  return <div className="editor-grid"><aside className="editor-nav">{left}</aside><section className="editor-body">{content}</section><aside className="editor-preview">{right}</aside></div>;
}

function Basics({ project, change, trailing }: EditorProps & { trailing?: ReactNode }) {
  return <section className="editor-section">
    <div className="section-head"><h2>资源信息</h2>{trailing}</div>
    <div className="form-grid">
      <Field label="显示名称"><input value={project.name} onChange={e => change({ name: e.target.value })} /></Field>
      <Field label={project.kind === 'titles' ? '导出文件名（不含扩展名）' : '资源 ID'}><input value={project.id}
        spellCheck={false} onChange={e => change({ id: e.target.value })} /></Field>
    </div>
  </section>;
}

function useNativeDrop(add: (path: string) => void, enabled = true) {
  const [dragging, setDragging] = useState(false);
  const drop = useRef(add);
  drop.current = add;
  useEffect(() => {
    if (!enabled) { setDragging(false); return; }
    let unsubscribe: (() => void) | null = null;
    let active = true;
    try {
      void getCurrentWebview().onDragDropEvent(event => {
        if (!active) return;
        if (event.payload.type === 'drop') {
          setDragging(false);
          const path = event.payload.paths[0];
          if (path) drop.current(path);
        } else {
          setDragging(event.payload.type !== 'leave');
        }
      }).then(stop => { if (active) unsubscribe = stop; else stop(); }).catch(() => undefined);
    } catch { /* A browser preview has no operating-system file events. */ }
    return () => { active = false; unsubscribe?.(); };
  }, [enabled]);
  return dragging;
}

const toneNames: Record<string, string> = {
  default: '默认', clap: '拍手', rain: '雨滴', woodblock: '木块', bell: '铃',
  kick: '鼓点', shortclap: '短拍', taiko: '太鼓', mai: 'maimai', ong: 'Ongeki',
};
const grades = { jc: 'JUSTICE CRITICAL', justice: 'JUSTICE', attack: 'ATTACK' };
const voiceSlots: Slot[] = registry.voice;
const knownVoice = new Set(voiceSlots.flatMap(slot => [slot.id, slot.id + '_long']));

function AudioEditor(props: EditorProps) {
  const { root, project, change, onError } = props;
  const voice = project.kind === 'voice';
  const hit = project.kind === 'hit';
  const [selected, setSelected] = useState(voice ? 'scene_user_box_confirm' : hit ? 'tap_default' : 'touch');
  const [filter, setFilter] = useState('');
  const [group, setGroup] = useState('');
  const [mode, setMode] = useState<'normal' | 'long' | 'unknown'>('normal');
  const [tone, setTone] = useState('default');
  const [grade, setGrade] = useState('jc');
  const [toneFilter, setToneFilter] = useState('');
  const [gradeFilter, setGradeFilter] = useState('');
  const [reading, setReading] = useState(false);
  const [voiceInfo, setVoiceInfo] = useState(false);
  const [checkedSlots, setCheckedSlots] = useState<Set<string>>(() => new Set());
  const [gainInput, setGainInput] = useState('');
  const statusId = useId();
  const allSlots = voice ? mode === 'unknown' ?
    Object.keys(project.clips).filter(key => !knownVoice.has(key)).map(key => ({id: key, label: key, group: '已有文件', looping: false, version: 1})) :
    voiceSlots.map(slot => ({ ...slot, id: mode === 'long' ? slot.id + '_long' : slot.id })) :
    (hit ? registry.hit : registry.system).filter(slot => slot.version <= project.formatVersion);
  const slot = allSlots.find(item => item.id === selected) ?? allSlots[0];
  const clip = slot && project.clips[slot.id];
  const { wave, error } = useWave(root, voiceInfo ? undefined : clip);
  const clipCheck = useClipChecks(root, project.kind, voice ? undefined : project.clips);
  const assigned = Object.keys(project.clips).length;
  const matching = allSlots.filter(slot => (!group || group === slot.group) &&
    (!toneFilter || slot.id.endsWith('_' + toneFilter) || slot.id.includes('_' + toneFilter + '_')) &&
    (!gradeFilter || slot.id.endsWith('_' + gradeFilter)) &&
    (slot.label + ' ' + slot.id).toLowerCase().includes(filter.trim().toLowerCase()));
  const ranges = [...new Set(allSlots.map(slot => slot.group))];
  const visibleBound = matching.filter(item => project.clips[item.id]).map(item => item.id);
  const checkedClips = [...checkedSlots].map(id => project.clips[id]).filter(Boolean);
  const checkedCount = checkedClips.length;
  const hiddenCount = checkedCount - visibleBound.filter(id => checkedSlots.has(id)).length;
  const gainDb = gainInput.trim() === '' ? NaN : Number(gainInput);
  const canApplyGain = gainDb >= clipGain.min && gainDb <= clipGain.max &&
    Number.isInteger(gainDb / clipGain.step) && checkedClips.some(edit => edit.gainDb !== gainDb);

  function checkSlot(id: string, checked: boolean) {
    setCheckedSlots(current => {
      const next = new Set(current);
      if (checked) next.add(id);
      else next.delete(id);
      return next;
    });
  }
  function applyGain() {
    if (!canApplyGain) return;
    change(current => ({ clips: Object.fromEntries(Object.entries(current.clips).map(([id, clip]) =>
      [id, checkedSlots.has(id) && clip.gainDb !== gainDb ? { ...clip, gainDb } : clip])) }));
  }
  const changeClip = (edit: Clip) => {
    if (slot) change(current => ({ clips: { ...current.clips, [slot.id]: edit } }));
  };
  async function add(source?: string) {
    if (!slot || voiceInfo || reading) return;
    setReading(true);
    try {
      const asset = await putAsset(root, true, source);
      if (asset) changeClip(newClip(asset));
    } catch (error) { onError(error); }
    finally { setReading(false); }
  }
  const dragging = useNativeDrop(add, !!slot && !voiceInfo);
  function remove() {
    const id = slot.id;
    change(current => {
      const clips = { ...current.clips };
      delete clips[id];
      return { clips };
    });
    if (!voice) checkSlot(id, false);
  }
  function changeMode(next: typeof mode) {
    const base = slot?.id.replace(/_long$/, '');
    if (base) setSelected(next === 'long' ? base + '_long' : base);
    setGroup('');
    setMode(next);
  }
  const allowCueGain = !voice && (!hit || project.formatVersion === 2);
  const cueGainValue = (edit?: Clip) => edit?.cueGain != null && Number.isFinite(edit.cueGain) && edit.cueGain > 0 && edit.cueGain <= 4 ? edit.cueGain : 1;
  const isEx = hit && slot?.id === 'extap';
  const isFlick = hit && project.formatVersion === 2 &&
    (slot?.id === 'flick' || slot?.id === 'flick_jc' || slot?.id === 'flick_justice' || slot?.id === 'flick_attack');
  const overlayEnabled = isEx || isFlick;
  const fixedGrade = slot?.id.startsWith('flick_') ? slot.id.slice('flick_'.length) : null;
  const overlayGrade = fixedGrade ?? grade;
  const mix = overlayEnabled ? [
    ...(project.formatVersion === 2 ? ['tap_' + tone + '_' + overlayGrade, 'tap_default_' + overlayGrade] : []),
    'tap_' + tone, 'tap_default',
  ].map(key => project.clips[key]).find(Boolean) : undefined;
  function mark(frame: number, end: boolean) {
    if (!wave || !clip) return;
    if (project.formatVersion === 1) {
      if (!end) changeClip({ ...clip, loopStartMs: Math.min(Math.round(frame * 1000 / wave.rate), Math.max(0, Math.ceil(wave.frames * 1000 / wave.rate) - 1)), loopFrames: null });
    } else {
      const current = clip.loopFrames ?? [Math.round((clip.loopStartMs ?? 0) * wave.rate / 1000), wave.frames];
      const next: [number, number] = end ? [current[0], Math.max(current[0] + 1, Math.min(wave.frames, frame))] :
        [Math.max(0, Math.min(current[1] - 1, frame)), current[1]];
      changeClip({ ...clip, loopFrames: next, loopStartMs: null });
    }
  }

  return <Panels left={<>
    <div className="panel-label"><span>音频槽位</span><strong>{assigned} 已绑定</strong></div>
    {voice && <>
      <button className={'wide auxiliary' + (voiceInfo ? ' active' : '')} onClick={() => setVoiceInfo(!voiceInfo)}>编辑语音资料<ChevronRight size={15} /></button>
      <div className="segmented">
        <button className={mode === 'normal' ? 'active' : ''} onClick={() => { changeMode('normal'); setVoiceInfo(false); }}>普通</button>
        <button className={mode === 'long' ? 'active' : ''} onClick={() => { changeMode('long'); setVoiceInfo(false); }}>长语音</button>
        {Object.keys(project.clips).some(key => !knownVoice.has(key)) &&
          <button className={mode === 'unknown' ? 'active' : ''} onClick={() => { changeMode('unknown'); setVoiceInfo(false); }}>其他</button>}
      </div>
    </>}
    <label className="search"><Search size={16} /><input placeholder="搜索槽位或 ID" aria-label="搜索槽位或 ID" value={filter} onChange={e => setFilter(e.target.value)} /></label>
    <select aria-label="槽位分组" value={group} onChange={e => setGroup(e.target.value)}><option value="">全部分组</option>{ranges.map(range => <option key={range}>{range}</option>)}</select>
    {hit && project.formatVersion === 2 && <div className="form-grid slot-filters">
      <select aria-label="筛选音色" value={toneFilter} onChange={e => setToneFilter(e.target.value)}>
        <option value="">全部音色</option>{Object.entries(toneNames).map(([name, label]) => <option key={name} value={name}>{label}</option>)}
      </select>
      <select aria-label="筛选判定" value={gradeFilter} onChange={e => setGradeFilter(e.target.value)}>
        <option value="">全部判定</option>{Object.entries({ ...grades, miss: 'MISS' }).map(([name, label]) => <option key={name} value={name}>{label}</option>)}
      </select>
    </div>}
    {!voice && <div className="slot-selection">
      <p className="hint" role="status">已选 {checkedCount} 项{hiddenCount > 0 && `（${hiddenCount} 项被筛选隐藏）`}</p>
      <div className="button-row">
        <button className="compact" disabled={visibleBound.every(id => checkedSlots.has(id))}
          onClick={() => setCheckedSlots(current => new Set([...current, ...visibleBound]))}>全选当前结果</button>
        <button className="compact" disabled={checkedCount === 0} onClick={() => setCheckedSlots(new Set())}>清空选择</button>
      </div>
    </div>}
    <div className="nav-scroll">
      {matching.map(item => {
        const bound = project.clips[item.id];
        const check = !voice && bound ? clipCheck(bound) : undefined;
        let mark = '';
        let detail = '未绑定音频';
        if (bound) {
          if (voice || (check && 'clipped' in check && !check.clipped)) {
            mark = ' linked';
            detail = '已绑定音频';
          } else if (!check) {
            mark = ' pending';
            detail = '正在检测波峰';
          } else if ('error' in check) {
            mark = ' failed';
            detail = '波峰检测失败 · ' + check.error;
          } else {
            mark = ' clipped';
            detail = '波峰超过满幅';
          }
        }
        const description = `${statusId}-${item.id}`;
        const row = <button className={'list-button' + (!voiceInfo && item.id === slot?.id ? ' selected' : '')}
          aria-describedby={voice ? undefined : description}
          onClick={() => { setSelected(item.id); setVoiceInfo(false); }} key={item.id}>
          <span className={'sound-mark' + mark} title={voice ? undefined : detail} aria-hidden="true">
            {mark === ' clipped' ? '!' : mark === ' failed' ? '?' : null}
          </span>
          <span>{item.label}<small>{item.id}</small></span>
        </button>;
        return voice ? row : <div className="sound-slot" key={item.id}>
          {bound ? <input type="checkbox" checked={checkedSlots.has(item.id)} aria-label={`勾选 ${item.label} ${item.id}`}
            onChange={event => checkSlot(item.id, event.target.checked)} /> : <span className="sound-select-placeholder" aria-hidden="true" />}
          {row}
          <span className="sr-only" id={description}>{detail}</span>
        </div>;
      })}
      {!matching.length && <p className="hint nav-empty">没有符合条件的槽位。</p>}
    </div>
  </>} content={<>
    <Basics {...props} trailing={hit && <div className="format-line"><span>.hitse v{project.formatVersion}</span>
      {project.formatVersion === 1 && <button className="compact" onClick={() => change({ formatVersion: 2 })}>升级到 v2</button>}
    </div>} />
    {!voice && <section className="editor-section">
      <h2>批量设置增益</h2>
      <form className="batch-gain" onSubmit={event => { event.preventDefault(); applyGain(); }}>
        <Field label="目标增益（dB）"><input type="number" {...clipGain} required value={gainInput}
          onChange={event => setGainInput(event.target.value)} /></Field>
        <button type="submit" disabled={!canApplyGain}>应用到 {checkedCount} 个音效</button>
      </form>
    </section>}
    {voiceInfo ? <VoiceInfo {...props} /> : slot && <section className="editor-section slot-section">
      <div className="section-head"><div><h2>{slot.label}</h2><code>{slot.id}</code></div>{clip && <button className="icon-button" aria-label="移除音频" title="移除音频" onClick={remove}><X size={17} /></button>}</div>
      <button className={'dropzone' + (dragging ? ' dragging' : '')} disabled={reading} onClick={() => void add()}>
        {clip ? <FileAudio size={24} /> : <Upload size={24} />}
        <strong>{reading ? '正在读取…' : clip ? '更换音频' : '选择或拖入音频'}</strong>
        <span>WAV / MP3 / OGG {hit ? '· 导出上限 10 秒' : !voice ? '· 导出上限 15 秒' : ''}</span>
      </button>
      {clip ? <ClipEditor clip={clip} wave={wave} looping={slot.looping} version={project.formatVersion} allowCueGain={allowCueGain} onChange={changeClip} /> :
        <p className="hint">{voice ? '此事件没有对应语音时保持静音。' : '空槽由游戏尝试通用音色，再使用内置音效。'}</p>}
    </section>}
  </>} right={voiceInfo ? <div className="preview-card">
    <div className="preview-title"><ImageIcon size={17} />封面预览</div>
    <ImagePreview root={root} size="voice" image={project.cover} />
  </div> : <AudioPreview root={root} clip={clip} wave={wave} error={error} looping={!!slot?.looping}
    onMark={clip && slot.looping && (clip.loopFrames !== null || clip.loopStartMs !== null) ? mark : undefined}
    overlayEnabled={overlayEnabled} overlayLabel={isFlick ? '试听 TAP + FLICK' : '试听 TAP + EX'} mix={mix}
    volume={voice ? project.voiceVolume : allowCueGain ? cueGainValue(clip) : 1}
    mixVolume={allowCueGain ? cueGainValue(mix) : 1} mixOptions={<div className="form-grid">
      <Field label="TAP 音色"><select value={tone} onChange={e => setTone(e.target.value)}>
        {Object.entries(toneNames).map(([name, label]) => <option key={name} value={name}>{label}</option>)}
      </select></Field>
      {project.formatVersion === 2 && !fixedGrade && <Field label="判定"><select value={grade} onChange={e => setGrade(e.target.value)}>
        {Object.entries(grades).map(([name, label]) => <option key={name} value={name}>{label}</option>)}
      </select></Field>}
    </div>} />} />;
}

function LocaleFields({ locales, onChange, character }: {
  locales: Partial<Record<Language, Locale>>; onChange: (value: Partial<Record<Language, Locale>>) => void; character?: boolean;
}) {
  const [language, setLanguage] = useState<Language>('ja');
  const locale = locales[language] ?? emptyLocale;
  const patch = (values: Partial<Locale>) => onChange({ ...locales, [language]: { ...locale, ...values } });
  return <>
    <div className="segmented">{languageKeys.map(key => <button key={key} className={key === language ? 'active' : ''}
      onClick={() => setLanguage(key)}>{languages[key]}</button>)}</div>
    <Field label={character ? '形态名称' : '本地化名称'}><input value={locale.name} onChange={e => patch({ name: e.target.value })} /></Field>
    {character ? <Field label="画师"><input value={locale.illustrator} onChange={e => patch({ illustrator: e.target.value })} /></Field> : <>
      <Field label="说明"><textarea value={locale.description} onChange={e => patch({ description: e.target.value })} /></Field>
      <Field label="提示"><textarea value={locale.notice} onChange={e => patch({ notice: e.target.value })} /></Field>
    </>}
  </>;
}

function VoiceInfo({ root, project, change, onError }: EditorProps) {
  return <section className="editor-section">
    <h2>语音资料</h2>
    <LocaleFields locales={project.locales} onChange={locales => change({ locales })} />
    <div className="form-grid">
      <Field label="语音包音量倍率"><input type="number" min=".01" max="4" step=".05" value={project.voiceVolume}
        onChange={e => change({ voiceVolume: Number(e.target.value) })} /></Field>
      <label className="check-line"><input type="checkbox" checked={project.longVoice} onChange={e => change({ longVoice: e.target.checked })} /> 支持长语音</label>
    </div>
    <ImageEditor root={root} image={project.cover} size="voice" onChange={cover => change({ cover })} onError={onError} />
  </section>;
}

function CharacterEditor(props: EditorProps) {
  const { root, project, change, onError } = props;
  const [index, setIndex] = useState(0);
  const [size, setSize] = useState<Size>('sm');
  const form = project.forms[index];
  const editForm = (update: (form: Form) => Form) => change(current => ({ forms: current.forms.map((item, i) => i === index ? update(item) : item) }));
  const setImage = (value: Picture | null) => {
    editForm(current => {
      const pictures = { ...current.pictures };
      if (value) pictures[size] = value;
      else delete pictures[size];
      return { ...current, pictures };
    });
  };
  async function source() {
    try {
      const asset = await putAsset(root, false);
      if (asset) editForm(current => ({ ...current, pictures: { sm: newPicture(asset), md: newPicture(asset), lg: newPicture(asset) } }));
    } catch (error) { onError(error); }
  }
  return <Panels left={<>
    <div className="panel-label"><span>角色形态</span><strong>{project.forms.length}</strong></div>
    <div className="nav-scroll">{project.forms.map((item, i) => <button key={i} className={'list-button' + (index === i ? ' selected' : '')} onClick={() => setIndex(i)}>
      <ImageIcon size={17} /><span>{item.locales['zh-CN']?.name || item.locales.ja?.name || item.locales.en?.name || '形态 ' + (i + 1)}<small>image_{i}_*</small></span>
    </button>)}</div>
    <button className="wide" onClick={() => {
      change({ forms: [...project.forms, { locales: {}, pictures: {} }] });
      setIndex(project.forms.length);
    }}><Plus size={17} />添加形态</button>
  </>} content={<>
    <Basics {...props} />
    <section className="editor-section">
      <div className="form-grid">
        <Field label="分类目录"><input value={project.category} onChange={e => change({ category: e.target.value })} /></Field>
        <Field label="分类显示名称（可选）"><input placeholder={project.category} value={project.displayCategory}
          onChange={e => change({ displayCategory: e.target.value })} /></Field>
        <Field label="默认技能 ID（可选）"><input value={project.defaultSkill} onChange={e => change({ defaultSkill: e.target.value })} /></Field>
      </div>
    </section>
    {form && <section className="editor-section">
      <div className="section-head"><h2>形态 {index + 1}</h2>
        <button className="icon-button" title="移除形态" aria-label="移除形态" disabled={project.forms.length < 2} onClick={() => {
          change({ forms: project.forms.filter((_, i) => i !== index) }); setIndex(Math.max(0, index - 1));
        }}><Trash2 size={16} /></button></div>
      <LocaleFields character locales={form.locales} onChange={locales => editForm(current => ({ ...current, locales }))} />
      <div className="button-row"><button onClick={() => void source()}><Upload size={17} />用一张图设置三种尺寸</button></div>
      <div className="segmented">{pictureSizes.map(key => <button key={key} className={key === size ? 'active' : ''} onClick={() => setSize(key)}>{sizes[key].label}</button>)}</div>
      <ImageEditor root={root} size={size} image={form.pictures[size]} onChange={setImage} onError={onError} />
    </section>}
  </>} right={<div className="preview-card">
    <div className="preview-title"><ImageIcon size={17} />角色预览</div>
    <div className="portrait-preview">{pictureSizes.map(key => <ImagePreview key={key} root={root} size={key}
      image={form?.pictures[key]} active={key === size} onSelect={() => setSize(key)} />)}</div>
  </div>} />;
}

const rarityLabels = ['普通', '铜', '银', '金', '白金', '彩虹', '稀有'];
const fields: (keyof Trophy)[] = ['id', 'rarity', 'text', 'description'];
function TitleEditor(props: EditorProps) {
  const { project, change } = props;
  const [index, setIndex] = useState(0);
  const title = project.titles[index];
  function cell(row: number, column: keyof Trophy, value: string | number) {
    setIndex(row);
    change({ titles: project.titles.map((record, i) => i === row ? { ...record, [column]: value } : record) });
  }
  function paste(event: ClipboardEvent, row: number, column: number) {
    const text = event.clipboardData.getData('text/plain');
    if (!/[\t\r\n]/.test(text)) return;
    event.preventDefault();
    const next = project.titles.map(record => ({ ...record }));
    text.replace(/\r\n?/g, '\n').replace(/\n$/, '').split('\n').forEach((line, offset) => {
      const item = next[row + offset] ??= { ...emptyTrophy };
      line.split('\t').forEach((value, offset) => {
        const field = fields[column + offset];
        if (field === 'rarity') {
          const rarity = Number(value);
          item.rarity = Number.isInteger(rarity) && rarity >= 0 && rarity <= 255 ? rarity : 7;
        } else if (field) {
          item[field] = value;
        }
      });
    });
    change({ titles: next });
    setIndex(row);
  }
  return <Panels left={<>
    <div className="panel-label"><span>称号条目</span><strong>{project.titles.length}</strong></div>
    <div className="nav-scroll">{project.titles.map((item, i) => <button key={i}
      onClick={() => { setIndex(i); document.getElementById('title-row-' + i)?.scrollIntoView({ block: 'nearest' }); }}
      className={'list-button' + (index === i ? ' selected' : '')}><span>{item.text || '第 ' + (i + 1) + ' 行'}<small>{item.id || '尚未填写 ID'}</small></span></button>)}</div>
    <button className="wide" onClick={() => { change({ titles: [...project.titles, { ...emptyTrophy }] }); setIndex(project.titles.length); }}><Plus size={17} />添加称号</button>
  </>} content={<>
    <Basics {...props} />
    <section className="editor-section">
      <h2>称号表</h2><p className="hint">可从表格复制多行，粘贴到起始单元格。</p>
      <div className="table-scroll"><table className="titles-table">
        <thead><tr><th>ID</th><th>稀有度</th><th>称号原文</th><th>获取说明</th><th><span className="sr-only">操作</span></th></tr></thead>
        <tbody>{project.titles.map((item, i) => <tr id={'title-row-' + i} key={i} className={i === index ? 'selected' : ''}>
          {fields.map((column, c) => <td key={column}>
            {column === 'rarity' ? <select aria-label={'第 ' + (i + 1) + ' 行 稀有度'} value={item.rarity} onFocus={() => setIndex(i)}
              onChange={e => cell(i, column, Number(e.target.value))} onPaste={e => paste(e, i, c)}>
              {item.rarity > 6 && <option value={item.rarity}>无效</option>}
              {rarityLabels.map((label, value) => <option value={value} key={value}>{value} {label}</option>)}
            </select> : <input aria-label={'第 ' + (i + 1) + ' 行 ' + column} value={item[column]} onFocus={() => setIndex(i)}
              onChange={e => cell(i, column, e.target.value)} onPaste={e => paste(e, i, c)} />}
          </td>)}
          <td><button className="icon-button" aria-label={'删除第 ' + (i + 1) + ' 行'} onClick={() => {
            change({ titles: project.titles.filter((_, row) => row !== i) }); setIndex(Math.min(index, Math.max(0, project.titles.length - 2)));
          }}><Trash2 size={15} /></button></td>
        </tr>)}</tbody>
      </table></div>
    </section>
  </>} right={<div className="preview-card">
    <div className="preview-title"><ImageIcon size={17} />称号预览</div>
    <PlateOverlay title={title?.text || '称号'} rarity={title?.rarity ?? 0} />
    {title?.description && <p className="preview-description">{title.description}</p>}
  </div>} />;
}

function PlateOverlay({ title, rarity = 0 }: { title: string; rarity?: number }) {
  return <div className="plate-overlay">
    <div className={'plate-title rarity-' + rarity}>{title}</div>
    <div className="plate-player"><div><span>Lv. 1</span><strong>HITOMIRI</strong><small>RATING&nbsp; 0.00</small></div><div className="plate-avatar" aria-label="头像预留区">H</div></div>
  </div>;
}

function NameplateEditor(props: EditorProps) {
  const { root, project, change, onError } = props;
  const [overlay, setOverlay] = useState(true);
  const { url, message } = usePicture(root, 'nameplate', project.cover);
  return <Panels left={<>
    <div className="panel-label"><span>名牌</span></div>
    <div className="list-button selected"><ImageIcon size={17} /><span>背景图片<small>image.png</small></span></div>
  </>} content={<>
    <Basics {...props} />
    <section className="editor-section">
      <h2>名牌图片</h2>
      <ImageEditor root={root} size="nameplate" image={project.cover} onChange={cover => change({ cover })} onError={onError} />
    </section>
  </>} right={<div className="preview-card">
    <div className="preview-title"><ImageIcon size={17} />名牌预览</div>
    <div className="checker plate-stage">
      {url ? <img src={url} alt="名牌背景" /> : !overlay && <span>{message || '尚未添加图片'}</span>}
      {overlay && <PlateOverlay title="示例称号" />}
    </div>
    <label className="check-line"><input type="checkbox" checked={overlay} onChange={e => setOverlay(e.target.checked)} /> 叠加玩家信息</label>
    {message && <p className="error-text">{message}</p>}
  </div>} />;
}

export function ProjectEditor(props: EditorProps) {
  if (props.project.kind === 'titles') return <TitleEditor {...props} />;
  if (props.project.kind === 'character') return <CharacterEditor {...props} />;
  if (props.project.kind === 'nameplate') return <NameplateEditor {...props} />;
  return <AudioEditor {...props} />;
}
