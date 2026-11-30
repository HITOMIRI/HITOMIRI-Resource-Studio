# HITOMIRI format baseline

The current release targets HITOMIRI commit `7f89fb6aa4bc35923f03f75d2dfebcd57c6ce014`
(`codex/game-optimization`).
Record the commit and review registry differences whenever updating the target.
Sound keys and `cueGains` rules come from HitSoundPack.cs and NativeSoundRequests.cs. The voice list
comes from runtime calls, including the generated rank and chain names.

Project schemas only describe editable material. Game exports follow HITOMIRI's
existing ZIP, text, PNG and WAV conventions and require no Unity dependency.
