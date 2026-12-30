# Discord Halloween 2026

Sound assets belong to Discord and their respective creators; the Halloween 2026 ringtone is by The Living Tombstone. These assets are not covered by Rustcord's MIT code license.

Sources: [Discord's event announcement](https://support.discord.com/hc/en-us/articles/27304636159895-Halloween-Event-2026-FAQ) and the public Discord client bundle linked in `manifest.json`. All audio was retrieved directly from `https://discord.com/assets/`, without account credentials. The manifest records exact source URLs, SHA-256 hashes, original durations, and converted WAV hashes.

Ten Halloween sounds are used by Discord's HALLOWEEN sound-pack mapping. Push-to-talk and stream start/end have no Halloween override in that mapping; the four normal Discord cues are included as its fallback. The duplicated misspellings `defean` and `undefean` are not separate events.

MP3 sources were converted with FFmpeg 9.0.2 to signed 16-bit PCM WAV at their original rate and channel count. No gain changes, trimming, mixing, or generated substitute sounds. WAV permits decoding with the existing Rust code; FFmpeg is only used during asset preparation and is not required by the app.
