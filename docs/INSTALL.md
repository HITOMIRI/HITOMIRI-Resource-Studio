# Install a HITOMIRI resource

The export contains an installation-ready `data` tree. Copy the resource folders under the exported data directory into the matching game data root. For example, keep hitsounds/example.hitse inside hitsounds. This tool never installs resources or edits game profiles.

| Platform | Hit sounds and system sounds | Characters, titles, nameplates and voices |
| --- | --- | --- |
| Windows | `data` next to `HITOMIRI.exe` | `%USERPROFILE%\AppData\LocalLow\inonote\HITOMIRI\data` |
| Android | The authorized `Documents/HITOMIRI/data` | Same directory |
| iPhone and iPad | Files → On My iPhone/iPad → HITOMIRI → `HITOMIRI/data` | Files → On My iPhone/iPad → HITOMIRI → `data` |

| Copy under the data root | Find it in the game |
| --- | --- |
| `hitsounds/*.hitse` | Settings → Audio → Hit sounds → Refresh packs |
| `systemsounds/*.sysse` | Settings → Audio → System sounds → Refresh packs |
| `characters/<category>/<id>/` | Restart → Song ready → Character |
| `titles/*.txt` | Restart → User Box → Titles |
| `nameplates/<id>/` | Restart → User Box → Nameplates |
| `voices/<id>/` | Restart → User Box → Voices |

Keep a copy of any existing content before replacing its ID. Audio pack files
with the same internal ID cannot coexist in a single audio-pack folder.
If a required subfolder does not exist, create it in the specified data root.
