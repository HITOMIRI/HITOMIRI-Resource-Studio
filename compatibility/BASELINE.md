# HITOMIRI format baseline

The first release targets HITOMIRI commit `1337a35631dcbf4dbc1c2968f32685d33ea89bd1`.
Record the commit and review registry differences whenever updating the target.
Sound keys come from HitSoundPack.cs and NativeSoundRequests.cs. The voice list
comes from runtime calls, including the generated rank and chain names.

Project schemas only describe editable material. Game exports follow HITOMIRI's
existing ZIP, text, PNG and WAV conventions and require no Unity dependency.
