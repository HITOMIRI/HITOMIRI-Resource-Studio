# Release verification

The tool exports the formats shipped by HITOMIRI at
1337a35631dcbf4dbc1c2968f32685d33ea89bd1.

- Rust integration tests reopen a relocated project of each kind, check and
  export it, then import it again. They cover repeat-export safety, PCM data,
  v1 loop preservation, blocked invalid rows, the system audio length limit,
  exact duplicate ZIP paths, ancillary files, and UTF-16 TSV admission.
- The release build passes 11 Windows desktop checks via Windows UI
  Automation and the native file picker. These cover creating a title
  project, validation, preview, importing and exporting all six types,
  EX TAP, AIR-CRUSH and loop audition, portable project reopening, and
  the unsaved-changes prompt on window close. All 17 game resource files
  from the desktop run match the files used for the Player check.
- Windows Player verification uses the pinned Unity 6000.3.27f2 project
  and generated Studio assets. The first run verifies 15 conditions,
  including both audio packs, two named character forms and their PNGs,
  titles, nameplate, voice playback and selection via game controls.
  A fresh Player process verifies 9 conditions, including restoration of
  all six choices. The targeted Unity EditMode run passes all 7 cases.
- Android and iPad use the same resource formats and the paths in INSTALL.md.
  No Android or iPad device was connected for this release.

## Reproduce the desktop check

Generate the examples and exports first. Open the release executable at its
home screen, then run verification/desktop.ps1 with -StudioPid set to the
application process ID. Choose a fresh test directory using -Output.

## Reproduce the Windows Player check

1. Generate fixtures with the command in the README.
2. Use a separate verification copy of the pinned game project. Copy
   verification/StudioResourceSmoke.cs into its Assets/HITOMIRI/Validation
   folder and build a Windows Player.
3. Put the Player in a test folder named player. Copy the two sound package
   exports under player/data. Create a sibling folder named data-root and
   copy the four other exports under data-root/data.
4. Launch the Player with -hitomiri-data-root and the absolute path to
   data-root. Pass -hitomiri-studio-smoke followed by an absolute path to
   a report in the test folder. Repeat with -hitomiri-studio-restore and
   a distinct report file.

The pinned game exposes musicSelectStart as a system sound. Its voice-event
list follows existing runtime calls, including gameplay awards, ranks,
course results and the User Box confirmation.
