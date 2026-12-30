//! Screen share picker (`Modal::ScreenShare`, opened by a screen-share button while I don't
//! share): Screens / Windows tabs filled by the `ListScreenSources` its opening sends (⟳ lists
//! again), the sources by name, quality (720p / 1080p, 15 / 30 / 60 fps) and Go Live
//! → `StartScreenShare` with optional process audio. The user picks the source; nothing is
//! preselected.
//! OWNERSHIP: video-ui engineer.

use super::icons::{self, Icon};
use super::messages::{MenuIcon, Pal, menu_item, menu_setup, vector_button};
use super::{Modal, UiCx, dialog, dialog_buttons, one_line};
use crate::backend::Command;
use crate::voice::video::{ScreenSource, VideoCommand};
use egui::{Color32, FontId, Rect, Role, Sense, Stroke, StrokeKind, Vec2, WidgetInfo, pos2, vec2};

/// The picker's choices (`CallUi::share`), reset on every opening.
#[derive(Clone)]
pub struct ShareForm {
    /// Windows tab (else Screens).
    windows: bool,
    pick: Option<ScreenSource>,
    /// 1080p (else 720p).
    hd: bool,
    fps: u8,
    audio: bool,
}

impl Default for ShareForm {
    fn default() -> Self {
        Self { windows: false, pick: None, hd: true, fps: 60, audio: true }
    }
}

/// Opens the picker and lists the screens and windows (local, no request).
pub(super) fn open(cx: &mut UiCx<'_>) {
    cx.view.call_ui.share_before = cx.state.voice.video.sharing().then(|| cx.view.call_ui.share.clone());
    if !cx.state.voice.video.sharing() {
        cx.view.call_ui.share = ShareForm::default();
    }
    cx.cmd.send(Command::Video(VideoCommand::ListScreenSources));
    cx.view.modal = Some(Modal::ScreenShare);
}

/// Test hook (call.rs `demo`): a source picked.
pub(super) fn demo_pick(f: &mut ShareForm, source: ScreenSource) {
    f.pick = Some(source);
}

/// The arrow beside Share and the context menu of my stream.
pub(super) fn active_menu(ui: &mut egui::Ui, cx: &mut UiCx<'_>) {
    menu_setup(ui);
    ui.set_width(280.0);
    ui.spacing_mut().item_spacing.y = 4.0;
    let text = cx.theme.colors.text.to_color32();
    if !cx.state.voice.video.sharing() {
        if ui.add_enabled(cx.state.voice.connected && crate::voice::video::capture::SUPPORTED, egui::Button::new(crate::i18n::tr("Share your screen"))).clicked() {
            open(cx);
            ui.close();
        }
        return;
    }
    if menu_item(ui, crate::i18n::tr("Stop streaming"), MenuIcon::Icon(Icon::Close), cx.theme.colors.danger.to_color32()) {
        super::call::toggle_share(cx);
        ui.close();
    }
    if menu_item(ui, &crate::i18n::format!("Change source", "Изменить источник"), MenuIcon::Icon(Icon::Screen), text) {
        open(cx);
        ui.close();
    }
    ui.separator();
    let f = &mut cx.view.call_ui.share;
    let before = (f.hd, f.fps, f.audio);
    ui.menu_button(crate::i18n::format!("Stream quality", "Качество передачи"), |ui| {
        ui.label(crate::i18n::tr("Resolution"));
        ui.horizontal(|ui| {
            ui.selectable_value(&mut f.hd, false, "720p");
            ui.selectable_value(&mut f.hd, true, "1080p");
        });
        ui.label(crate::i18n::tr("Frame rate"));
        ui.horizontal(|ui| {
            for fps in [15, 30, 60] {
                ui.selectable_value(&mut f.fps, fps, format!("{fps} FPS"));
            }
        });
    });
    ui.label(format!("{}p · {} FPS", if f.hd { 1080 } else { 720 }, f.fps));
    ui.checkbox(&mut f.audio, crate::i18n::tr("Передавать звук"));
    if before != (f.hd, f.fps, f.audio) {
        cx.cmd.send(Command::Video(VideoCommand::UpdateScreenShare { fps: f.fps, max_height: if f.hd { 1080 } else { 720 }, audio: f.audio }));
    }
    ui.separator();
    if menu_item(ui, crate::i18n::tr("Voice settings"), MenuIcon::Icon(Icon::Gear), text) {
        cx.view.settings_page = super::user_settings::Page::VoiceVideo;
        cx.view.settings_open = true;
        ui.close();
    }
}

/// `Modal::ScreenShare`.
pub fn modal(ctx: &egui::Context, cx: &mut UiCx<'_>) {
    let theme = &*cx.theme;
    let pal = Pal::new(theme);
    let v = &cx.state.voice.video;
    let connected = cx.state.voice.connected;
    let f = &mut cx.view.call_ui.share;
    let mut refresh = false;
    let resp = dialog(ctx, theme, "rc_screen_share", 520.0, crate::i18n::tr("Share screen"), |ui| {
        ui.horizontal(|ui| {
            // Screens | Windows: the shared segmented control (§9).
            let mut windows = f.windows;
            let windows_label = crate::i18n::format!("Windows", "Окна");
            ui.allocate_ui(vec2((ui.available_width() - 48.0).min(256.0), 36.0), |ui| {
                crate::ui::login::segmented(ui, theme, &mut windows, &[(false, crate::i18n::tr("Screens")), (true, windows_label.as_str())])
            });
            if windows != f.windows {
                (f.windows, f.pick) = (windows, None);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                refresh = vector_button(ui, &pal, Icon::Refresh, crate::i18n::tr("Refresh the list"), 32.0, false, pal.text).clicked();
            });
        });
        let rows: Vec<(ScreenSource, &str, String)> = if f.windows {
            v.windows.iter().map(|w| (w.source, w.title.as_str(), w.process.clone())).collect()
        } else {
            let detail =
                |w: u32, h: u32, primary: bool| if primary { crate::i18n::format!("{w} × {h} · Primary", "{w} × {h} · Основной") } else { format!("{w} × {h}") };
            v.monitors.iter().map(|m| (m.source, m.name.as_str(), detail(m.width, m.height, m.primary))).collect()
        };
        egui::Frame::new().fill(pal.bg).corner_radius(pal.card_radius()).inner_margin(4).show(ui, |ui| {
            egui::ScrollArea::vertical().max_height((ctx.content_rect().height() - 520.0).clamp(116.0, 232.0)).auto_shrink([false, true]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                if rows.is_empty() {
                    let text =
                        if f.windows { crate::i18n::tr("No windows to share. Open one, then refresh the list.") } else { crate::i18n::tr("No screens found. Refresh the list.") };
                    ui.add_sized(vec2(ui.available_width(), 44.0), egui::Label::new(egui::RichText::new(text).color(pal.muted)));
                }
                for (source, title, detail) in &rows {
                    if source_row(ui, &pal, title, detail, f.pick == Some(*source), f.windows).clicked() {
                        f.pick = Some(*source);
                    }
                }
            });
        });
        ui.add_space(4.0);
        let settings = |ui: &mut egui::Ui, resolution: bool, f: &mut ShareForm| {
            ui.label(egui::RichText::new(crate::i18n::tr(if resolution { "Resolution" } else { "Frame rate" })).color(pal.text));
            if resolution {
                crate::ui::login::segmented(ui, theme, &mut f.hd, &[(false, "720p"), (true, "1080p")]);
            } else {
                crate::ui::login::segmented(ui, theme, &mut f.fps, &[(15, "15 FPS"), (30, "30 FPS"), (60, "60 FPS")]);
            }
        };
        if ui.available_width() >= 464.0 {
            ui.columns(2, |cols| {
                settings(&mut cols[0], true, f);
                settings(&mut cols[1], false, f);
            });
        } else {
            settings(ui, true, f);
            settings(ui, false, f);
        }
        ui.label(
            egui::RichText::new(crate::i18n::format!("Smaller sources keep their original size", "Если разрешение источника ниже, оно сохранится"))
                .color(pal.muted)
                .size(pal.meta()),
        );
        ui.separator();
        ui.checkbox(&mut f.audio, crate::i18n::tr("Передавать звук"));
        let audio = if f.windows {
            crate::i18n::format!("Audio from this app and its subprocesses", "Звук приложения и его дочерних процессов")
        } else {
            crate::i18n::format!("Computer audio without Noctacord or microphone input", "Звук компьютера без Noctacord и микрофона")
        };
        ui.label(egui::RichText::new(audio).color(pal.muted).size(pal.meta()));
        // A picked source must still be listed (⟳ may have dropped it).
        let ok = connected && f.pick.is_some_and(|p| rows.iter().any(|r| r.0 == p));
        dialog_buttons(ui, theme, crate::i18n::tr("Go live"), false, ok)
    });
    if refresh {
        cx.cmd.send(Command::Video(VideoCommand::ListScreenSources));
    }
    match resp.inner {
        Some(true) if let Some(source) = f.pick => {
            let max_height = if f.hd { 1080 } else { 720 };
            cx.cmd.send(Command::Video(VideoCommand::StartScreenShare { source, fps: f.fps, max_height, audio: f.audio }));
            cx.state.voice.video.share_starting = true;
            cx.view.call_ui.share_before = None;
            cx.view.modal = None;
        }
        Some(_) => cancel(cx.view),
        None if resp.should_close() => cancel(cx.view),
        None => {}
    }
}

fn cancel(view: &mut super::ViewState) {
    if let Some(previous) = view.call_ui.share_before.take() {
        view.call_ui.share = previous;
    }
    view.modal = None;
}

/// Differentiate the selected source by shape as well as colour.
fn source_row(ui: &mut egui::Ui, pal: &Pal, title: &str, detail: &str, selected: bool, window: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::click());
    let fill = if selected {
        pal.tk.chip
    } else if resp.hovered() || resp.has_focus() {
        pal.tk.hover
    } else {
        Color32::TRANSPARENT
    };
    let p = ui.painter();
    let r = pal.radius.saturating_sub(4).max(2);
    p.rect_filled(rect, r, fill);
    if selected || resp.has_focus() {
        p.rect_stroke(rect, r, Stroke::new(if resp.has_focus() { 2.0 } else { 1.0 }, pal.tk.focus), StrokeKind::Inside);
    }
    let icon = Rect::from_center_size(pos2(rect.left() + 22.0, rect.center().y), Vec2::splat(20.0));
    icons::paint(p, if window { Icon::SplitView } else { Icon::Desktop }, icon, if selected { pal.tk.accent_ink } else { pal.muted }, fill);
    if selected {
        icons::paint(p, Icon::Check, Rect::from_center_size(pos2(rect.right() - 24.0, rect.center().y), Vec2::splat(20.0)), pal.tk.accent_ink, fill);
    }
    let max_w = (rect.width() - 88.0).max(1.0);
    let t = one_line(ui, title, FontId::new(pal.body(), crate::theme::medium_family()), pal.text, max_w);
    let d = one_line(ui, detail, FontId::proportional(pal.meta()), pal.muted, max_w);
    let top = rect.center().y - (t.size().y + d.size().y) / 2.0;
    let y = top + t.size().y;
    p.galley(pos2(rect.left() + 44.0, top), t, pal.text);
    p.galley(pos2(rect.left() + 44.0, y), d, pal.muted);
    resp.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, selected, title));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(title)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancelling_source_change_keeps_the_running_quality() {
        let mut view = super::super::ViewState::default();
        view.call_ui.share_before = Some(view.call_ui.share.clone());
        view.call_ui.share.hd = false;
        view.call_ui.share.fps = 15;
        view.call_ui.share.audio = false;
        view.modal = Some(Modal::ScreenShare);
        cancel(&mut view);
        assert!(view.call_ui.share.hd && view.call_ui.share.audio);
        assert_eq!(view.call_ui.share.fps, 60);
        assert!(view.call_ui.share_before.is_none() && view.modal.is_none());
    }

    #[test]
    fn screen_share_defaults_to_full_hd_60_without_premium_checks() {
        let form = ShareForm::default();
        assert!(form.hd);
        assert_eq!(form.fps, 60);
        assert_eq!(form.pick, None);
    }
}
