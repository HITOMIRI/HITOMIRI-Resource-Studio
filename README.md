# HITOMIRI Resource Studio

[简体中文](#简体中文) | [English](#english)

---

## 简体中文

面向 Windows 的独立桌面端资源制作工具，用于编辑、预览和导出 HITOMIRI 的六类扩展资源（打击音 `.hitse`、系统音效 `.sysse`、角色、称号、名牌与语音）。安装后可完全离线使用，游戏侧放置方式请参阅 [安装指南](docs/INSTALL.md)。

### 下载与自动发布

- 前往本仓库的 [Releases](../../releases) 页面下载 Windows x64 安装包（NSIS）或免安装便携压缩包。
- 推送 `v*` 标签（如 `v0.1.0`）或在 GitHub Actions 中手动触发 [Release Windows](.github/workflows/release-windows.yml) 工作流，即可自动运行测试、编译 Windows x64 安装包与便携包并发布 Release。

### 制作与导出流程

1. **新建、打开或导入**：新建空白工程、打开已有 `project.json`，或直接导入游戏现有资源。导入角色、名牌或语音时请选择对应的资源目录；导入角色时请保留其上层分类目录结构。
2. **编辑与预览**：编辑各条目并在右侧实时试听或预览。音频支持 WAV、MP3 与 Ogg Vorbis（支持裁剪、增益、批量增益、v2 / 系统音效 `cueGains` 回放增益倍率及采样帧/毫秒循环点）；图片支持 PNG 与 JPEG。导入素材会自动复制到工程的 `assets/` 目录中。
3. **保存与导出**：按 `Ctrl+S` 保存工程，点击「校验与导出」检查潜在问题并选择输出位置。工具会生成可直接复制的 `data/` 目录结构并附带安装说明。
4. **放入游戏**：按 [docs/INSTALL.md](docs/INSTALL.md) 中的路径说明将导出内容复制到 HITOMIRI 数据目录并在游戏内选用。

`examples/` 目录包含六套可编辑示例工程（使用合成音频与程序化生成图片）。新建打击音包默认使用 v2 格式，导入的 v1 打击音包在手动升级前保持 v1；当前版本不包含 ARC 与 DDS 打包制作。精确的 HITOMIRI 格式兼容基线记录在 [compatibility/BASELINE.md](compatibility/BASELINE.md)。

### Windows 本地构建

需要 Node.js 24、Rust stable 1.95 或更高版本、WebView2 以及 Visual Studio C++ 生成工具与 Windows SDK。依赖由 `npm ci` 与 `Cargo.lock` 锁定。

```powershell
npm ci
npm run test:core
npm run desktop -- dev
npm run desktop -- build --target x86_64-pc-windows-msvc
```

生成的 NSIS x64 安装包位于 `src-tauri/target/x86_64-pc-windows-msvc/release/bundle/nsis`（缺失 WebView2 时会自动引导安装；安装包未签名，适用于本地分发）。开发与构建均不依赖 Unity 或游戏本体。

### 验证示例导出

运行以下命令重新生成示例工程并导出游戏可用文件：

```powershell
cargo run --locked --manifest-path src-tauri/core/Cargo.toml --example generate -- artifacts/examples artifacts/game-exports
```

初始版本的完整验证流程与结果记录在 [docs/VERIFICATION.md](docs/VERIFICATION.md)。

---

## English

A standalone Windows desktop editor for authoring, previewing, and exporting six kinds of external HITOMIRI resources (hit sound packs `.hitse`, system sound packs `.sysse`, characters, titles, nameplates, and voices). Studio works fully offline after installation. See [the installation guide](docs/INSTALL.md) for game-side placement.

### Download & Automated Releases

- Download the Windows x64 NSIS installer or portable ZIP from the [Releases](../../releases) page.
- Pushing a `v*` tag (for example `v0.1.0`) or manually triggering the [Release Windows](.github/workflows/release-windows.yml) workflow in GitHub Actions automatically runs tests, builds the Windows x64 installer and portable archive, computes SHA-256 checksums, and publishes a GitHub Release.

### Create and Export

1. **Create, open, or import**: Create a new project, open an existing `project.json`, or import an existing game resource. Choose the actual resource folder when importing a character, nameplate, or voice; for a character, keep it under its original category folder.
2. **Edit and preview**: Edit entries and check the live audio or image preview. Audio inputs support WAV, MP3, and Ogg Vorbis (with trimming, gain, batch gain, `cueGains` playback multipliers for v2 hit / system packs, and frame/millisecond loop points). Image inputs support PNG and JPEG. Imported assets are copied into the project's `assets/` folder.
3. **Save and export**: Save the editable project with `Ctrl+S`. Use **Validate and Export** to inspect issues and choose a destination. Studio writes an installation-ready `data/` tree together with an installation guide.
4. **Install in HITOMIRI**: Copy the exported files as documented in [docs/INSTALL.md](docs/INSTALL.md) and select the resource inside HITOMIRI.

The `examples/` folder contains six editable projects using synthetic tones and original procedural images. New hit packs default to v2 and imported v1 hit packs remain v1 until explicitly upgraded. ARC and DDS authoring are excluded from this release. The exact game compatibility baseline is recorded in [compatibility/BASELINE.md](compatibility/BASELINE.md).

### Build on Windows

Use Node.js 24, Rust stable 1.95 or later, WebView2, and the Visual Studio C++ Build Tools with the Windows SDK. `npm ci` and `Cargo.lock` pin dependencies.

```powershell
npm ci
npm run test:core
npm run desktop -- dev
npm run desktop -- build --target x86_64-pc-windows-msvc
```

The NSIS x64 installer is generated under `src-tauri/target/x86_64-pc-windows-msvc/release/bundle/nsis`. WebView2 is installed automatically if absent. The installer is unsigned and intended for local distribution. Development and release builds do not require Unity or a copy of the game.

### Verify Exports

Run the following command to generate fresh examples and export their game files:

```powershell
cargo run --locked --manifest-path src-tauri/core/Cargo.toml --example generate -- artifacts/examples artifacts/game-exports
```

The verification workflow and initial release results are documented in [docs/VERIFICATION.md](docs/VERIFICATION.md).
