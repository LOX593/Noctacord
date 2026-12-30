//! The sound mapping in Discord's public 2026 client bundle; source hashes live with the assets.

use super::Sound;

pub(super) fn bytes(sound: Sound) -> &'static [u8] {
    macro_rules! wav {
        ($name:literal) => { include_bytes!(concat!("../../assets/sounds/discord-halloween-2026/", $name, ".wav")) };
    }
    match sound {
        Sound::Message | Sound::Mention => wav!("halloween_message1"),
        Sound::IncomingRing => wav!("halloween_call_ringing"),
        Sound::OutgoingRing => wav!("halloween_call_calling"),
        Sound::Join => wav!("halloween_user_join"),
        Sound::Leave => wav!("halloween_user_leave"),
        Sound::Disconnect => wav!("halloween_disconnect"),
        Sound::Mute => wav!("halloween_mute"),
        Sound::Unmute => wav!("halloween_unmute"),
        Sound::Deafen => wav!("halloween_deafen"),
        Sound::Undeafen => wav!("halloween_undeafen"),
        // Discord's Halloween pack falls back to these standard cues too.
        Sound::PttOn => wav!("ptt_start"),
        Sound::PttOff => wav!("ptt_stop"),
        Sound::StreamStart => wav!("stream_started"),
        Sound::StreamEnd => wav!("stream_ended"),
    }
}
