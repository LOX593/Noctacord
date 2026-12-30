//! The sound mapping in Discord's public 2026 client bundle; source hashes live with the assets.

use super::Sound;

pub(super) fn bytes(sound: Sound) -> &'static [u8] {
    macro_rules! wav {
        ($name:literal) => { include_bytes!(concat!("../../assets/sounds/discord-winter-2026/", $name, ".wav")) };
    }
    match sound {
        Sound::Message | Sound::Mention => wav!("message1"),
        Sound::IncomingRing => wav!("winter_call_ringing"),
        Sound::OutgoingRing => wav!("winter_call_calling"),
        Sound::Join => wav!("winter_user_join"),
        Sound::Leave => wav!("winter_user_leave"),
        Sound::Disconnect => wav!("winter_disconnect"),
        Sound::Mute => wav!("winter_mute"),
        Sound::Unmute => wav!("winter_unmute"),
        Sound::Deafen => wav!("winter_deafen"),
        Sound::Undeafen => wav!("winter_undeafen"),
        // Discord's Winter pack falls back to these standard cues too.
        Sound::PttOn => wav!("ptt_start"),
        Sound::PttOff => wav!("ptt_stop"),
        Sound::StreamStart => wav!("stream_started"),
        Sound::StreamEnd => wav!("stream_ended"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{SoundPack, SoundSettings};
    use crate::sounds::{file, pcm_of};

    #[test]
    fn every_event_has_a_decodable_audible_complete_bundled_sound() {
        let mut unique = std::collections::HashSet::new();
        for sound in Sound::ALL {
            let data = bytes(sound);
            unique.insert(data);
            let pcm = file::bundled(data).expect("all bundled files must decode without the synthesized fallback");
            assert_eq!(pcm.channels, 2, "{sound:?}");
            assert!((44_100..=48_000).contains(&pcm.rate));
            let frames = pcm.samples.len() / pcm.channels;
            assert!(frames > pcm.rate as usize / 20 && frames < pcm.rate as usize * 22, "{sound:?}");
            assert!(pcm.samples.iter().all(|v| v.is_finite() && v.abs() <= 1.0));
            assert!(pcm.samples.iter().any(|v| v.abs() > 0.01), "{sound:?} is silent");
            let played = pcm_of(SoundPack::Winter2026, sound, None);
            assert_eq!(played.samples, pcm.samples, "{sound:?} must use the selected pack");
            // All converted files are PCM16; no event may be cut by the custom-file time limit.
            let data_at = data.windows(4).position(|w| w == b"data").unwrap();
            let n = u32::from_le_bytes(data[data_at + 4..data_at + 8].try_into().unwrap()) as usize;
            assert_eq!(pcm.samples.len() * 2, n, "{sound:?} was truncated");
        }
        assert_eq!(unique.len(), 14, "only message and mention share a sound");
    }

    #[test]
    fn old_and_new_settings_use_winter_without_overriding_user_choices() {
        assert_eq!(SoundSettings::default().pack, SoundPack::Winter2026);
        let mut old: SoundSettings = toml::from_str("volume = 32\noff = ['mute']").unwrap();
        assert_eq!(old.pack, SoundPack::Winter2026);
        assert_eq!(old.volume, 32);
        assert_eq!(old.off, ["mute"]);
        old.pack = SoundPack::Halloween2026;
        assert_eq!(toml::from_str::<SoundSettings>(&toml::to_string(&old).unwrap()).unwrap().pack, old.pack);
        for sound in Sound::ALL {
            let pcm = pcm_of(old.pack, sound, None);
            assert_eq!(pcm.samples, file::bundled(crate::sounds::halloween::bytes(sound)).unwrap().samples);
        }
    }

    #[test]
    fn full_ringtone_but_imports_still_have_a_ten_second_limit() {
        let ring = bytes(Sound::IncomingRing);
        let full = file::bundled(ring).unwrap();
        assert_eq!(full.samples.len(), 2 * 1_025_280);
        assert_eq!(file::decode(ring).unwrap().samples.len(), 2 * 480_000);
    }

    #[test]
    fn custom_file_wins_and_missing_custom_file_uses_the_pack() {
        let name = format!("rustcord-sound-{}-{}.wav", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
        let path = std::env::temp_dir().join(name);
        std::fs::write(&path, bytes(Sound::PttOn)).unwrap();
        let custom = pcm_of(SoundPack::Winter2026, Sound::Message, Some(&path));
        std::fs::remove_file(&path).unwrap();
        assert_eq!(custom.samples, file::bundled(bytes(Sound::PttOn)).unwrap().samples);
        assert_eq!(pcm_of(SoundPack::Winter2026, Sound::Message, Some(&path)).samples, file::bundled(bytes(Sound::Message)).unwrap().samples);
    }
}
