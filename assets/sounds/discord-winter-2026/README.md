# Discord Winter 2026

Discord [announced Winter on December 14, 2026](https://discord.com/announcements/889960284020699156/1582082253951860746). Exyl Sounds created the holiday ringtone. These assets belong to Discord and their respective creators and are outside the project's MIT code license.

The public Discord web client's `WINTER_HOLIDAY` mapping provides nine overrides. Each plays from the embedded WAV file, including the full 21.36-second incoming call loop.

| Event | Sound |
| --- | --- |
| Incoming / outgoing call | `winter_call_ringing` / `winter_call_calling` |
| Join / leave | `winter_user_join` / `winter_user_leave` |
| Disconnect | `winter_disconnect` |
| Mute / unmute | `winter_mute` / `winter_unmute` |
| Deafen / undeafen | `winter_deafen` / `winter_undeafen` |
| Message and mention | `message1` |
| Push to talk | `ptt_start` / `ptt_stop` |
| Screen share | `stream_started` / `stream_ended` |

The final three rows use Discord's regular sounds. [The manifest](manifest.json) records the source bundle, URLs, SHA-256 hashes and conversion details. The ten-second limit still applies to custom imports.
