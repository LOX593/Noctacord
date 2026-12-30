//! Game overlay (Windows only; docs/OVERLAY_DESIGN.md §8): Noctacord's own windows over the game
//! show who is in your voice call and new messages. All options live on this device
//! (`config::OverlaySettings`).
//! OWNERSHIP: overlay.

use super::{choice_row, switch_row};
use crate::config::{Corner, Show};
use crate::ui::{UiCx, hint, section};

const CORNERS: [(Corner, &str); 5] = [(Corner::TopLeft, "Top left"), (Corner::TopRight, "Top right"), (Corner::BottomLeft, "Bottom left"), (Corner::BottomRight, "Bottom right"), (Corner::Off, "Off")];

/// The page. True when a setting changed (the caller saves).
pub(super) fn show(ui: &mut egui::Ui, cx: &mut UiCx<'_>) -> bool {
    let theme = &*cx.theme;
    let o = &mut cx.settings.overlay;
    let mut changed = switch_row(
        ui,
        theme,
        crate::i18n::tr("Enable in-game overlay"),
        Some(crate::i18n::tr("Shows your voice call and new messages on top of games in windowed and borderless fullscreen. Exclusive fullscreen isn't supported.")),
        &mut o.enabled,
    );
    ui.add_enabled_ui(o.enabled, |ui| {
        section(ui, theme, crate::i18n::tr("Voice"));
        changed |= choice_row(ui, theme, "voice_corner", crate::i18n::tr("Position"), Some(crate::i18n::tr("Where the people in your call show.")), &mut o.voice_corner, &CORNERS);
        let mut small = !o.large_avatars;
        changed |= choice_row(ui, theme, "avatar_size", crate::i18n::tr("Avatar size"), None, &mut small, &[(true, crate::i18n::tr("Small")), (false, crate::i18n::tr("Large"))]);
        o.large_avatars = !small;
        changed |= choice_row(ui, theme, "show_names", crate::i18n::tr("Show names"), None, &mut o.show_names, &[(Show::Always, crate::i18n::tr("Always")), (Show::Speaking, crate::i18n::tr("While speaking")), (Show::Never, crate::i18n::tr("Never"))]);
        changed |= choice_row(ui, theme, "show_users", crate::i18n::tr("Show users"), None, &mut o.show_users, &[(Show::Always, crate::i18n::tr("Always")), (Show::Speaking, crate::i18n::tr("While speaking"))]);
        section(ui, theme, crate::i18n::tr("Notifications"));
        let text = crate::i18n::tr("New direct messages and mentions, as your notification settings allow. Each one hides after 5 seconds.");
        changed |= choice_row(ui, theme, "notification_corner", crate::i18n::tr("Position"), Some(text), &mut o.notification_corner, &CORNERS);
    });
    ui.add_space(16.0);
    hint(ui, theme, crate::i18n::tr("The overlay shows while a game from Registered games is in front. It's a separate Noctacord window: nothing is added to the game."));
    changed
}
