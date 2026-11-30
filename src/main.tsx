import { invoke, isTauri } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { ArrowLeft, ArrowRight, AudioLines, Award, Check, CircleAlert, Download, FileArchive, FolderOpen, HardDrive,
  ImageIcon, Import, MicVocal, Plus, Save, UserRound, Volume2, X } from 'lucide-react';
import { useEffect, useRef, useState, type FormEvent, type ReactNode } from 'react';
import { createRoot } from 'react-dom/client';
import mark from './studio-mark.png';
import { ProjectEditor } from './Editors';
import { Field } from './Media';
import { baseName, errorText, pickDirectory, pickFile, type ProjectPatch, type Kind, type OpenProject, type Report } from './model';
import './style.css';

const types = {
  hit: { name: '打击音', defaultId: 'custom-hit', detail: '音符、判定和长音循环', extension: '.hitse', icon: AudioLines, tint: 'cyan' },
  system: { name: '系统音效', defaultId: 'custom-system', detail: '菜单、演奏和结算的反馈音', extension: '.sysse', icon: Volume2, tint: 'ice' },
  character: { name: '角色', defaultId: 'custom-character', detail: '多形态、立绘和头像', extension: 'characters/', icon: UserRound, tint: 'violet' },
  titles: { name: '称号', defaultId: 'custom-titles', detail: '批量编辑称号与稀有度', extension: 'titles/', icon: Award, tint: 'gold' },
  nameplate: { name: '名牌', defaultId: 'custom-nameplate', detail: '背景裁切与玩家信息预览', extension: 'nameplates/', icon: ImageIcon, tint: 'mint' },
  voice: { name: '语音', defaultId: 'custom-voice', detail: '游戏播报、长语音和封面', extension: 'voices/', icon: MicVocal, tint: 'iris' },
} satisfies Record<Kind, { name: string; defaultId: string; detail: string; extension: string; icon: typeof MicVocal; tint: string }>;
const kinds = Object.keys(types) as Kind[];
type ModalState = { type: 'new'; kind: Kind } | { type: 'import' } | { type: 'report'; value: Report } | { type: 'leave'; close?: boolean };

function Modal({ title, onClose, children }: { title: string; onClose: () => void; children: ReactNode }) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => { const node = dialog.current!; node.showModal(); return () => node.close(); }, []);
  return <dialog ref={dialog} aria-labelledby="modal-heading" onCancel={event => { event.preventDefault(); onClose(); }}>
    <header className="modal-head"><h2 id="modal-heading">{title}</h2><button className="icon-button" aria-label="关闭" onClick={onClose}><X size={19} /></button></header>
    {children}
  </dialog>;
}

function NewProject({ kind, onCreate, busy }: { kind: Kind; onCreate: (id: string, name: string) => void; busy: boolean }) {
  const [name, setName] = useState('我的' + types[kind].name);
  const [id, setId] = useState(types[kind].defaultId);
  function submit(event: FormEvent) {
    event.preventDefault();
    if (name.trim() && id.trim()) onCreate(id.trim(), name.trim());
  }
  return <form className="modal-body" onSubmit={submit}>
    <Field label="工程名称"><input autoFocus value={name} onChange={e => setName(e.target.value)} required /></Field>
    <Field label="资源 ID"><input value={id} onChange={e => setId(e.target.value)} required spellCheck={false} /></Field>
    <p className="hint">选择父目录后，工具会新建一个工程文件夹。</p>
    <button type="submit" className="primary" disabled={busy}><FolderOpen size={17} />选择保存位置</button>
  </form>;
}

function showTarget(target: string) {
  const title = /^title:(\d+):(.+)$/.exec(target);
  if (title) return '第 ' + title[1] + ' 行 · ' + ({id: 'ID', text: '称号原文', rarity: '稀有度', description: '获取说明'}[title[2]] ?? title[2]);
  const form = /^form:(\d+):(.+)$/.exec(target);
  if (form) return '形态 ' + (Number(form[1]) + 1) + ' · ' + ({sm: '头像',md:'卡片',lg:'立绘',ja:'日语',en:'英语','zh-CN':'简体中文'}[form[2]] ?? form[2]);
  return ({ id: '资源 ID', name: '显示名称', cover: '图片', category: '分类目录', defaultSkill: '默认技能 ID',
    voiceVolume: '语音包音量', displayCategory: '分类显示名称' }[target] ?? target);
}

function App() {
  const [workspace, setWorkspace] = useState<OpenProject | null>(null);
  const [dirty, setDirty] = useState(false);
  const [busy, setBusy] = useState('');
  const [modal, setModal] = useState<ModalState | null>(null);
  const [message, setMessage] = useState<{ kind: 'ok' | 'error'; text: string } | null>(null);
  const activeProject = useRef<OpenProject | null>(null);
  const editRevision = useRef(0);
  const closeState = useRef({ dirty: false, busy: false });
  closeState.current = { dirty, busy: !!busy };
  const status = (text: string) => setMessage({ kind: 'ok', text });
  const onError = (error: unknown) => setMessage({ kind: 'error', text: errorText(error) });

  async function operation(label: string, action: () => Promise<void>) {
    if (busy) return;
    setBusy(label);
    setMessage(null);
    try { await action(); } catch (error) { onError(error); }
    finally { setBusy(''); }
  }
  function activate(project: OpenProject) {
    activeProject.current = project;
    setWorkspace(project);
    setModal(null);
    setDirty(false);
  }
  function returnHome() {
    activeProject.current = null;
    setWorkspace(null);
    setModal(null);
    setDirty(false);
    setMessage(null);
  }
  function updateFor(owner: OpenProject | null, patch: ProjectPatch) {
    if (owner !== activeProject.current) return;
    editRevision.current++;
    setModal(value => value?.type === 'report' ? null : value);
    setWorkspace(value => value ? {
      ...value, project: { ...value.project, ...(typeof patch === 'function' ? patch(value.project) : patch) },
    } : null);
    setDirty(true);
  }
  async function save(destination: 'stay' | 'home' | 'close' = 'stay') {
    if (!workspace) return;
    await operation('正在保存…', async () => {
      const savedRevision = editRevision.current;
      await invoke('save_project', { ...workspace });
      if (savedRevision !== editRevision.current) {
        status('已保存当前版本，另有素材更改尚未保存。');
        return;
      }
      setDirty(false);
      if (destination === 'close') await getCurrentWindow().destroy();
      else {
        if (destination === 'home') returnHome();
        status('工程已保存');
      }
    });
  }
  useEffect(() => {
    if (!isTauri()) return;
    let unsubscribed = false;
    let unlisten: (() => void) | undefined;
    void getCurrentWindow().onCloseRequested(event => {
      if (closeState.current.dirty || closeState.current.busy) {
        event.preventDefault();
        if (!closeState.current.busy) setModal({ type: 'leave', close: true });
      }
    }).then(stop => {
      if (unsubscribed) stop();
      else unlisten = stop;
    }).catch(onError);
    return () => { unsubscribed = true; unlisten?.(); };
  }, []);
  async function openProject() {
    await operation('正在打开…', async () => {
      const source = await pickFile('打开 project.json', ['json']);
      if (source) activate(await invoke<OpenProject>('open_project', { source }));
    });
  }
  async function create(kind: Kind, id: string, name: string) {
    await operation('正在创建…', async () => {
      const parent = await pickDirectory('选择工程的父目录');
      if (parent) activate(await invoke<OpenProject>('create_project', { parent, kind, id, name }));
    });
  }
  async function importExisting(kind: Kind) {
    await operation('正在导入…', async () => {
      const extensions = kind === 'hit' ? ['hitse'] : kind === 'system' ? ['sysse'] : kind === 'titles' ? ['txt', 'tsv'] : [];
      const source = extensions.length ? await pickFile('选择' + types[kind].name + '文件', extensions) :
        await pickDirectory('选择含 meta.txt 或 meta.json 的资源目录');
      if (!source) return;
      const parent = await pickDirectory('选择导入工程的父目录');
      if (parent) {
        activate(await invoke<OpenProject>('import_resource', { parent, source, kind }));
        status('资源已导入，可继续编辑。');
      }
    });
  }
  async function inspect() {
    if (!workspace) return;
    await operation('正在校验导出文件…', async () => {
      const checkedRevision = editRevision.current;
      const value = await invoke<Report>('inspect_export', { ...workspace });
      if (checkedRevision !== editRevision.current) {
        status('素材已更新，请重新校验。');
        return;
      }
      setModal({ type: 'report', value });
    });
  }
  async function exportProject() {
    if (!workspace) return;
    await operation('正在导出…', async () => {
      const parent = await pickDirectory('选择导出的父目录');
      if (!parent) return;
      const destination = await invoke<string>('export_project', { ...workspace, parent });
      setModal(null);
      status('已导出到 ' + destination);
    });
  }
  useEffect(() => {
    function keys(event: KeyboardEvent) {
      if (workspace && !modal && (event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 's') {
        event.preventDefault(); void save();
      }
    }
    window.addEventListener('keydown', keys);
    return () => window.removeEventListener('keydown', keys);
  });

  const kind = workspace?.project.kind;
  const owner = activeProject.current;
  return <div className="app-shell">
    <div className="ambient-canvas" aria-hidden="true">
      <div className="ambient-grid" />
      <div className="ambient-corner top-right" />
      <div className="ambient-corner bottom-left" />
      <svg className="ambient-shards" viewBox="0 0 1440 900" preserveAspectRatio="none">
        <polygon points="1352,78 1368,66 1360,88" fill="#fde047" opacity="0.72" />
        <polygon points="1374,108 1396,102 1380,126" fill="#f986b6" opacity="0.62" />
        <polygon points="94,768 112,776 92,792" fill="#f986b6" opacity="0.56" />
        <polygon points="62,728 74,736 60,746" fill="#fde047" opacity="0.65" />
        <g stroke="#8bcce8" strokeWidth="1" opacity="0.45">
          <path d="M288 180h10M293 175v10M720 180h10M725 175v10M1152 180h10M1157 175v10" />
          <path d="M288 640h10M293 635v10M720 640h10M725 635v10M1152 640h10M1157 635v10" />
        </g>
      </svg>
    </div>
    <header className="topbar">
      <div className="wordmark"><img src={mark} alt="" /><div><strong>HITOMIRI</strong><span>RESOURCE STUDIO</span></div></div>
      {workspace && kind && <>
        <span className="header-divider" />
        <div className="crumb"><span className="crumb-kind">{types[kind].name}</span><ArrowRight size={13} /><strong>{workspace.project.name || workspace.project.id}</strong>{dirty && <span className="dirty-dot" title="有未保存的更改" />}</div>
        <div className="toolbar">
          <button title="保存工程（Ctrl+S）" disabled={!!busy} onClick={() => void save()}><Save size={16} />保存</button>
          <button className="primary" disabled={!!busy} onClick={() => void inspect()}><Download size={16} />校验与导出</button>
        </div>
      </>}
    </header>
    {workspace && kind ? <main className="editor-page">
      <div className="editor-top">
        <button className="back-button" disabled={!!busy} onClick={() => dirty ? setModal({ type: 'leave' }) : returnHome()}><ArrowLeft size={15} />首页</button>
        <span><HardDrive size={14} />{baseName(workspace.root)}</span>
        <span className="file-extension">{types[kind].extension}</span>
      </div>
      <div className="editor-stage" inert={!!busy}><ProjectEditor key={workspace.root} {...workspace} change={patch => updateFor(owner, patch)} onError={onError} /></div>
    </main> : <main className="home-page">
      <section className="hero">
        <div className="hero-grid" aria-hidden="true" />
        <div className="hero-content">
          <span className="triad-bar" aria-hidden="true"><i /><i /><i /></span>
          <h1>资源制作工具</h1>
          <div className="button-row">
            <button className="primary" disabled={!!busy} onClick={() => void openProject()}><FolderOpen size={17} />打开工程</button>
            <button disabled={!!busy} onClick={() => setModal({ type: 'import' })}><Import size={17} />导入现有资源</button>
          </div>
        </div>
        <div className="hero-visual" aria-hidden="true">
          <div className="hero-reticle" />
          <img className="hero-mark" src={mark} alt="" />
        </div>
      </section>
      <div className="home-section-heading"><h2>新建工程</h2></div>
      <section className="type-grid" aria-label="资源种类">
        {kinds.map(key => {
          const item = types[key];
          return <button className={'type-card ' + item.tint} key={key} onClick={() => setModal({ type: 'new', kind: key })} disabled={!!busy}>
            <div className="type-top"><span className="type-icon"><item.icon size={21} strokeWidth={1.85} /></span><span className="file-extension">{item.extension}</span></div>
            <span className="type-name">{item.name}</span>
            <span className="type-detail">{item.detail}</span>
            <Plus className="type-arrow" size={18} aria-hidden="true" />
          </button>;
        })}
      </section>
    </main>}
    {(busy || message) && <footer className="status-toast">
      <div role={message?.kind === 'error' ? 'alert' : 'status'} className={message?.kind === 'error' ? 'error-text' : ''}>
        {busy || (message && <>{message.kind === 'error' ? <CircleAlert size={15} /> : <Check size={15} />}{message.text}</>)}
      </div>
      {message && !busy && <button className="icon-button" aria-label="关闭消息" onClick={() => setMessage(null)}><X size={14} /></button>}
    </footer>}
    {modal?.type === 'new' && <Modal title={'新建' + types[modal.kind].name + '工程'} onClose={() => !busy && setModal(null)}>
      <NewProject kind={modal.kind} onCreate={(id, name) => void create(modal.kind, id, name)} busy={!!busy} />
      {message?.kind === 'error' && <p className="modal-error" role="alert">{message.text}</p>}
    </Modal>}
    {modal?.type === 'import' && <Modal title="导入现有资源" onClose={() => !busy && setModal(null)}>
      <div className="modal-body import-types">{kinds.map(key => {
        const item = types[key];
        return <button key={key} disabled={!!busy} onClick={() => void importExisting(key)}><item.icon size={17} />{item.name}<small>{item.extension}</small></button>;
      })}</div>
      {message?.kind === 'error' && <p className="modal-error" role="alert">{message.text}</p>}
    </Modal>}
    {modal?.type === 'leave' && <Modal title="保存当前工程？" onClose={() => !busy && setModal(null)}>
      <div className="modal-body"><p className="hint">当前工程有未保存的更改。</p>
        <div className="button-row"><button disabled={!!busy} onClick={() => setModal(null)}>继续编辑</button>
          <button disabled={!!busy} onClick={() => modal.close ? void getCurrentWindow().destroy().catch(onError) : returnHome()}>放弃更改</button>
          <button className="primary" disabled={!!busy} onClick={() => void save(modal.close ? 'close' : 'home')}><Save size={16} />{modal.close ? '保存并退出' : '保存并返回'}</button></div>
      </div>
    </Modal>}
    {modal?.type === 'report' && <Modal title="导出检查" onClose={() => !busy && setModal(null)}>
      <div className="modal-body export-report">
        {modal.value.issues.length ? <ul className="issues">{modal.value.issues.map((issue, index) => <li key={index} className={issue.severity}>
          <CircleAlert size={16} /><span><strong>{showTarget(issue.target)}</strong> · {issue.message}</span>
        </li>)}</ul> : <p className="good-check"><Check size={18} />所有资源均通过检查。</p>}
        <h3><FileArchive size={17} />导出文件</h3>
        <ul className="file-tree">{modal.value.files.map(file => <li key={file}>{file}</li>)}</ul>
        <p className="hint">导出目录内附有 Windows、Android 和 iPad 的放置说明。</p>
        <div className="button-row"><button disabled={!!busy} onClick={() => setModal(null)}>返回编辑</button>
          <button className="primary" disabled={!!busy || modal.value.issues.some(item => item.severity === 'error')}
            onClick={() => void exportProject()}><Download size={17} />选择位置并导出</button></div>
        {message?.kind === 'error' && <p className="error-text" role="alert">{message.text}</p>}
      </div>
    </Modal>}
  </div>;
}

createRoot(document.getElementById('root')!).render(<App />);
