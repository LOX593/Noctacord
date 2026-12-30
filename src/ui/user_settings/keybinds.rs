//! Settings → Keybinds (docs/SETTINGS_NOTES.md §3 Keybinds, this device only): the app's
//! shortcuts with Discord's defaults, each re-recordable (click, press the new combination;
//! Esc cancels, Backspace clears; Shift+Esc can be recorded). `shortcut` is what the call sites read (inbox, search, pins,
//! accept call, the quick switcher's keys in `ui/switcher.rs`); mute / deafen / Streamer Mode are handled in `app::frame`. Push to talk stays
//! on Voice & Video (it needs a key-up, outside egui).
//! OWNERSHIP: user-settings engineer.

use super::super::messages::Pal;
use super::super::{UiCx, hint, section};
use crate::config::Settings;
use egui::{Key, KeyboardShortcut, ModifierNames, Modifiers, RichText, vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bind {
    ToggleMute,
    ToggleDeafen,
    ToggleStreamerMode,
    Inbox,
    Search,
    Pins,
    AcceptCall,
    QuickSwitcher,
    Shortcuts,
    PrevChannel,
    NextChannel,
    PrevUnread,
    NextUnread,
    PrevServer,
    NextServer,
    MarkServerRead,
    FocusMode,
}

impl Bind {
    pub(super) const ALL: [Bind; 17] = [
        Bind::ToggleMute,
        Bind::ToggleDeafen,
        Bind::ToggleStreamerMode,
        Bind::Inbox,
        Bind::Search,
        Bind::Pins,
        Bind::AcceptCall,
        Bind::QuickSwitcher,
        Bind::Shortcuts,
        Bind::PrevChannel,
        Bind::NextChannel,
        Bind::PrevUnread,
        Bind::NextUnread,
        Bind::PrevServer,
        Bind::NextServer,
        Bind::MarkServerRead,
        Bind::FocusMode,
    ];

    /// Key in `Settings::keybinds`.
    fn name(self) -> &'static str {
        match self {
            Bind::ToggleMute => "toggle_mute",
            Bind::ToggleDeafen => "toggle_deafen",
            Bind::ToggleStreamerMode => "toggle_streamer_mode",
            Bind::Inbox => "inbox",
            Bind::Search => "search",
            Bind::Pins => "pins",
            Bind::AcceptCall => "accept_call",
            Bind::QuickSwitcher => "quick_switcher",
            Bind::Shortcuts => "shortcuts",
            Bind::PrevChannel => "prev_channel",
            Bind::NextChannel => "next_channel",
            Bind::PrevUnread => "prev_unread",
            Bind::NextUnread => "next_unread",
            Bind::PrevServer => "prev_server",
            Bind::NextServer => "next_server",
            Bind::MarkServerRead => "mark_server_read",
            Bind::FocusMode => "focus_mode",
        }
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Bind::ToggleMute => crate::i18n::tr("Toggle mute"),
            Bind::ToggleDeafen => crate::i18n::tr("Toggle deafen"),
            Bind::ToggleStreamerMode => crate::i18n::tr("Toggle streamer mode"),
            Bind::Inbox => crate::i18n::tr("Open inbox"),
            Bind::Search => crate::i18n::tr("Search the Channel"),
            Bind::Pins => crate::i18n::tr("Pinned messages"),
            Bind::AcceptCall => crate::i18n::tr("Answer incoming call"),
            Bind::QuickSwitcher => crate::i18n::tr("Open quick switcher"),
            Bind::Shortcuts => crate::i18n::tr("Show keyboard shortcuts"),
            Bind::PrevChannel => crate::i18n::tr("Previous channel"),
            Bind::NextChannel => crate::i18n::tr("Next channel"),
            Bind::PrevUnread => crate::i18n::tr("Previous unread channel"),
            Bind::NextUnread => crate::i18n::tr("Next unread channel"),
            Bind::PrevServer => crate::i18n::tr("Previous server"),
            Bind::NextServer => crate::i18n::tr("Next server"),
            Bind::MarkServerRead => crate::i18n::tr("Mark server as read"),
            Bind::FocusMode => crate::i18n::tr("Focus mode"),
        }
    }

    fn default_text(self) -> &'static str {
        match self {
            Bind::ToggleMute => "Ctrl+Shift+M",
            Bind::ToggleDeafen => "Ctrl+Shift+D",
            Bind::ToggleStreamerMode => "",
            Bind::Inbox => "Ctrl+I",
            Bind::Search => "Ctrl+F",
            Bind::Pins => "Ctrl+P",
            Bind::AcceptCall => "Ctrl+Enter",
            Bind::QuickSwitcher => "Ctrl+K",
            Bind::Shortcuts => "Ctrl+Slash",
            Bind::PrevChannel => "Alt+Up",
            Bind::NextChannel => "Alt+Down",
            Bind::PrevUnread => "Alt+Shift+Up",
            Bind::NextUnread => "Alt+Shift+Down",
            Bind::PrevServer => "Ctrl+Alt+Up",
            Bind::NextServer => "Ctrl+Alt+Down",
            Bind::MarkServerRead => "Shift+Escape",
            Bind::FocusMode => "Ctrl+Shift+F",
        }
    }
}

/// The shortcut bound to `b` (the user's, else the default); None = unbound.
pub fn shortcut(s: &Settings, b: Bind) -> Option<KeyboardShortcut> {
    parse(s.keybinds.get(b.name()).map_or(b.default_text(), String::as_str))
}

#[cfg(windows)]
fn background(s: &Settings, b: Bind) -> bool {
    use Bind::*;
    s.background_keys.get(b.name()).copied().unwrap_or(matches!(b, ToggleMute | ToggleDeafen | ToggleStreamerMode | AcceptCall))
}

#[cfg(windows)]
fn chord(k: KeyboardShortcut) -> Option<u32> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{MOD_ALT, MOD_CONTROL, MOD_SHIFT};
    let vk = if k.logical_key == Key::Escape { 0x1b } else { u32::from(super::voice::vk_code(k.logical_key)?) };
    let m = k.modifiers;
    // Never reserve ordinary typing or Shift+letters in every other application.
    if !(m.command || m.ctrl || m.alt || (0x70..=0x87).contains(&vk)) || vk == 0x7b {
        return None;
    }
    Some((vk << 16) | MOD_CONTROL * u32::from(m.command || m.ctrl)
        | MOD_ALT * u32::from(m.alt) | MOD_SHIFT * u32::from(m.shift))
}

#[cfg(windows)]
pub(super) fn registrations(s: &Settings, incoming: bool) -> Vec<(usize, u32)> {
    Bind::ALL.into_iter().enumerate().filter_map(|(i, b)| {
        if !background(s, b) || (b == Bind::AcceptCall && !incoming) { return None; }
        Some((i + 1, chord(shortcut(s, b)?)?))
    }).collect()
}

// A background navigation request is consumed only by its own UI action. Never
// synthesize an Enter or text event in a chat field.
pub(in crate::ui) fn take_background(ctx: &egui::Context, b: Bind) -> bool {
    let key = egui::Id::unique("nc_background_action");
    ctx.data_mut(|d| d.get_temp::<Bind>(key).filter(|v| *v == b).inspect(|_| d.remove::<Bind>(key)).is_some())
}

#[cfg(windows)]
pub(super) fn queue_background(ctx: &egui::Context, b: Bind) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("nc_background_action"), b));
}

pub(in crate::ui) fn end_frame(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<Bind>(egui::Id::unique("nc_background_action")));
}

/// "Ctrl+Shift+M" (egui key names; "Ctrl" is the platform command key).
pub(in crate::ui) fn parse(text: &str) -> Option<KeyboardShortcut> {
    let (mut mods, mut key) = (Modifiers::NONE, None);
    for part in text.split('+').map(str::trim).filter(|p| !p.is_empty()) {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "cmd" => mods |= Modifiers::COMMAND,
            "shift" => mods.shift = true,
            "alt" => mods.alt = true,
            _ => key = Some(Key::from_name(part)?),
        }
    }
    Some(KeyboardShortcut::new(mods, key?))
}

fn format(k: &KeyboardShortcut) -> String {
    k.format(&ModifierNames::NAMES, false)
}

/// Bind being recorded, in egui temp memory.
fn recording_id() -> egui::Id {
    egui::Id::unique("rc_keybind_recording")
}

/// The page. True when `cx.settings` changed.
pub(super) fn show(ui: &mut egui::Ui, cx: &mut UiCx<'_>) -> bool {
    let pal = Pal::new(cx.theme);
    let ctx = ui.ctx().clone();
    let mut recording: Option<usize> = ctx.data(|d| d.get_temp(recording_id()));
    let mut changed = false;
    // The next key press (with its modifiers) becomes the shortcut; Esc cancels, Backspace clears.
    if let Some(i) = recording {
        let pressed = ctx.input_mut(|inp| {
            let hit = inp.events.iter().find_map(|e| match e {
                egui::Event::Key { key, pressed: true, modifiers, .. } => Some((*key, *modifiers)),
                _ => None,
            });
            if hit.is_some() {
                inp.events.retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_)));
            }
            hit
        });
        if let Some((key, mods)) = pressed {
            let b = Bind::ALL[i];
            let text = match key {
                Key::Escape if mods.is_none() => None,
                Key::Backspace | Key::Delete => Some(String::new()),
                _ => Some(format(&KeyboardShortcut::new(mods, key))),
            };
            if let Some(t) = text {
                if t == b.default_text() {
                    cx.settings.keybinds.remove(b.name());
                } else {
                    cx.settings.keybinds.insert(b.name().into(), t);
                }
                changed = true;
            }
            recording = None;
        }
    }
    hint(ui, cx.theme, crate::i18n::tr("Click a shortcut, then press the new keys. Esc cancels, Backspace removes it."));
    #[cfg(windows)]
    hint(ui, cx.theme, &crate::i18n::format!("Background shortcuts also work in the tray. Use Ctrl, Alt or a function key other than F12. Windows reserves the combination while Noctacord is in the background.", "«В фоне» работает и в трее. Используй Ctrl, Alt или функциональную клавишу, кроме F12. Пока Noctacord в фоне, Windows резервирует выбранные сочетания для него."));
    section(ui, cx.theme, crate::i18n::tr("Keybinds"));
    for (i, b) in Bind::ALL.into_iter().enumerate() {
        if b == Bind::QuickSwitcher {
            section(ui, cx.theme, crate::i18n::tr("Navigation"));
        }
        ui.horizontal(|ui| {
            ui.set_min_height(36.0);
            ui.label(RichText::new(b.label()).color(pal.text));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let custom = cx.settings.keybinds.contains_key(b.name());
                if custom && super::super::messages::vector_button(ui, &pal, crate::ui::icons::Icon::Reset, crate::i18n::tr("Reset to default"), 28.0, false, pal.text).clicked() {
                    cx.settings.keybinds.remove(b.name());
                    changed = true;
                }
                let text = match (recording == Some(i), shortcut(cx.settings, b)) {
                    (true, _) => crate::i18n::tr("Press keys…").to_owned(),
                    (false, Some(k)) => format(&k),
                    (false, None) => crate::i18n::tr("None").to_owned(),
                };
                // Recording: link blue, so it never reads as the accent.
                let color = if recording == Some(i) { pal.link } else { pal.text };
                let btn = egui::Button::new(RichText::new(text).color(color).monospace()).min_size(vec2(170.0, 30.0));
                if ui.add(btn).on_hover_text(crate::i18n::tr("Record a new shortcut")).clicked() {
                    recording = if recording == Some(i) { None } else { Some(i) };
                }
                #[cfg(windows)]
                {
                    let supported = shortcut(cx.settings, b).and_then(chord).is_some();
                    let mut on = supported && background(cx.settings, b);
                    let label = crate::i18n::format!("Background", "В фоне");
                    if ui.add_enabled(supported, egui::Checkbox::new(&mut on, label)).changed() {
                        cx.settings.background_keys.insert(b.name().into(), on);
                        changed = true;
                    }
                }
            });
        });
    }
    section(ui, cx.theme, crate::i18n::tr("Voice"));
    ui.horizontal(|ui| {
        ui.label(RichText::new(crate::i18n::tr("Push to Talk")).color(pal.text));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.link(crate::i18n::tr("Set in Voice & Video")).clicked() {
                cx.view.settings_page = super::Page::VoiceVideo;
            }
        });
    });
    section(ui, cx.theme, crate::i18n::tr("Built in"));
    for (what, keys) in [(crate::i18n::tr("Close settings, popups and dialogs"), "Esc"), (crate::i18n::tr("Mark channel as read"), "Esc"), (crate::i18n::tr("Zoom in / out / reset"), "Ctrl + / Ctrl − / Ctrl 0"), (crate::i18n::tr("New line in a message"), "Shift+Enter")] {
        ui.horizontal(|ui| {
            ui.label(RichText::new(what).color(pal.muted));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(RichText::new(keys).monospace().color(pal.muted)));
        });
    }
    ctx.data_mut(|d| match recording {
        Some(i) => _ = d.insert_temp(recording_id(), i),
        None => d.remove::<usize>(recording_id()),
    });
    changed
}

/// A shortcut is being recorded (the global keybinds wait meanwhile).
pub(super) fn recording(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<usize>(recording_id()).is_some())
}

/// Leaving the page stops a recording.
pub(super) fn stop_recording(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<usize>(recording_id()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn background_combinations_respect_overrides_and_incoming_calls() {
        let mut s = Settings::default();
        assert_eq!(registrations(&s, false), vec![(1, 0x4d0006), (2, 0x440006)]);
        assert!(registrations(&s, true).contains(&(7, 0x0d0002)));
        s.keybinds.insert("toggle_mute".into(), "F8".into());
        s.keybinds.insert("toggle_streamer_mode".into(), "M".into());
        s.background_keys.insert("toggle_deafen".into(), false);
        s.background_keys.insert("search".into(), true);
        assert_eq!(registrations(&s, false), vec![(1, 0x770000), (5, 0x460002)]);
        s.keybinds.insert("toggle_mute".into(), String::new());
        assert_eq!(registrations(&s, false), vec![(5, 0x460002)]);
        let ctx = egui::Context::default();
        queue_background(&ctx, Bind::Search);
        assert!(!take_background(&ctx, Bind::Inbox));
        assert!(take_background(&ctx, Bind::Search));
        assert!(!take_background(&ctx, Bind::Search));
    }

    #[test]
    fn shortcuts_parse_format_and_override() {
        for b in Bind::ALL {
            let text = b.default_text();
            assert_eq!(parse(text).map(|k| format(&k)).unwrap_or_default(), text, "{b:?}");
        }
        let mut s = Settings::default();
        assert_eq!(shortcut(&s, Bind::Inbox), Some(KeyboardShortcut::new(Modifiers::COMMAND, Key::I)));
        s.keybinds.insert("inbox".into(), "Alt+Shift+F5".into());
        assert_eq!(shortcut(&s, Bind::Inbox), Some(KeyboardShortcut::new(Modifiers::ALT | Modifiers::SHIFT, Key::F5)));
        s.keybinds.insert("inbox".into(), String::new());
        assert_eq!(shortcut(&s, Bind::Inbox), None);
        // Every bind has its own key name and no two defaults collide (Ctrl+Shift+F vs Ctrl+F).
        let names: std::collections::HashSet<_> = Bind::ALL.iter().map(|b| b.name()).collect();
        assert_eq!(names.len(), Bind::ALL.len());
        let defaults: Vec<_> = Bind::ALL.iter().map(|b| b.default_text()).filter(|t| !t.is_empty()).collect();
        assert_eq!(defaults.iter().collect::<std::collections::HashSet<_>>().len(), defaults.len());
        assert_eq!(parse("Ctrl+Nope"), None);
        assert_eq!(parse("Shift+Escape"), Some(KeyboardShortcut::new(Modifiers::SHIFT, Key::Escape)));
        assert_eq!(parse("Ctrl+Slash"), Some(KeyboardShortcut::new(Modifiers::COMMAND, Key::Slash)));
        assert_eq!(parse("Ctrl+Minus").map(|k| k.logical_key), Some(Key::Minus));
    }
}
