# HITOMIRI Resource Studio

A Windows desktop editor for six kinds of external HITOMIRI resources.
Studio is a standalone application and works offline after installation.
See [the installation guide](docs/INSTALL.md) for game-side placement.

## Create and export

1. Create a project, open its project.json, or import a game resource.
   Choose the actual resource folder when importing a character, nameplate
   or voice; for a character, keep it under its original category folder.
2. Edit the entries and check the corresponding preview. Audio inputs support
   WAV, MP3 and Ogg Vorbis. Images support PNG and JPEG. Assets are copied
   into the project's assets folder.
3. Save the editable project with Ctrl+S. Use Validate and Export to inspect
   problems and choose a destination. The application creates a new export
   directory with a data hierarchy and an installation guide.
4. Copy the output as documented and select the resource inside HITOMIRI.

The examples folder contains six editable projects using synthetic tones and
original procedural images. The voice project uses distinguishable test tones
to demonstrate cue routing. New hit packs default to v2 and imported v1 hit
packs remain v1 until explicitly upgraded. ARC and DDS authoring are excluded
from this release. The exact game baseline is recorded in
[compatibility/BASELINE.md](compatibility/BASELINE.md).

## Build on Windows

Use Node.js 24, Rust stable 1.95 or later, WebView2 and the Visual Studio C++
build tools with the Windows SDK. npm ci and Cargo.lock fix dependencies.

```powershell
npm ci
npm run test:core
npm run desktop -- dev
npm run desktop -- build --target x86_64-pc-windows-msvc
```

The NSIS x64 installer is under src-tauri/target/x86_64-pc-windows-msvc/release/bundle/nsis.
WebView2 installs if absent. The installer is unsigned and intended for local distribution.
The development and runtime builds do not require Unity or a copy of the game.

## Verify exports

Run the following command to make fresh examples and export their game files.

```powershell
cargo run --locked --manifest-path src-tauri/core/Cargo.toml --example generate -- artifacts/examples artifacts/game-exports
```

The workflow and results from the initial release are in
[docs/VERIFICATION.md](docs/VERIFICATION.md).
