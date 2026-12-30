//! Quick controls use the same saved settings and audio path as Voice & Video.
use super::{
    UiCx,
    icons::{self, Icon},
    messages::{MenuIcon, menu_item, menu_setup},
};
use crate::backend::Command;
use crate::voice::video::{VideoCommand, VideoKey};

fn save(ui: &egui::Ui, cx: &mut UiCx<'_>, changed: bool) {
    cx.view.call_ui.settings_dirty |= changed;
    if cx.view.call_ui.settings_dirty && !ui.input(|i| i.pointer.any_down()) {
        cx.view.call_ui.settings_dirty = false;
        if let Err(e) = cx.settings.save() {
            cx.view.toast(e, true);
        }
    }
}

pub(super) fn arrow(ui: &mut egui::Ui, cx: &mut UiCx<'_>, rect: egui::Rect, kind: usize, salt: &str) {
    let colors = &cx.theme.colors;
    let text = colors.text.to_color32();
    let button = colors.surface.to_color32().blend(text.gamma_multiply(0.06));
    let active = if kind == 0 { cx.state.voice.video.camera_on } else { cx.state.voice.video.sharing() };
    let (base, ink) = if active { (text, button) } else { (button, text) };
    arrow_on(ui, cx, rect, kind, salt, base, ink);
}

pub(super) fn arrow_on(ui: &mut egui::Ui, cx: &mut UiCx<'_>, rect: egui::Rect, kind: usize, salt: &str, base: egui::Color32, ink: egui::Color32) {
    let more = ui.interact(rect, ui.make_persistent_id(salt), egui::Sense::click());
    let fill = if more.hovered() || more.has_focus() { base.lerp_to_gamma(ink, 0.12) } else { base };
    let radius = if rect.height() <= 32.0 { egui::CornerRadius::from(cx.theme.layout.corner_radius).ne } else { 8 };
    ui.painter().rect_filled(rect, egui::CornerRadius { nw: 0, sw: 0, ne: radius, se: radius }, fill);
    ui.painter().vline(rect.left() + 0.5, rect.top() + 8.0..=rect.bottom() - 8.0, egui::Stroke::new(1.0, ink.gamma_multiply(0.16)));
    let icon = egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(rect.width().min(16.0)));
    icons::paint(ui.painter(), Icon::ChevronUp, icon, ink, fill);
    let tip = match kind {
        0 => crate::i18n::format!("Camera settings", "Настройки камеры"),
        1 => crate::i18n::format!("Screen share settings", "Настройки демонстрации"),
        _ => crate::i18n::format!("Audio settings", "Настройки звука"),
    };
    more.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &tip));
    let more = more.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand);
    if more.clicked() {
        cx.cmd.send(Command::ListVoiceDevices);
        if crate::voice::video::capture::SUPPORTED {
            cx.cmd.send(Command::Video(VideoCommand::ListCameras));
        }
    }
    if kind == 1 {
        egui::Popup::menu(&more).align(egui::RectAlign::TOP_START).gap(8.0)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| super::screen_share::active_menu(ui, cx));
    } else {
        device_menu(cx, &more, kind == 0);
    }
}

pub(super) fn device_menu_open(cx: &UiCx<'_>, button: &egui::Response) -> bool {
    let id = egui::Popup::default_response_id(button);
    cx.view.call_ui.device_menu == Some(id) && button.ctx.read_response(id).is_some()
}

/// egui allows only one memory-backed popup per viewport. Let ComboBox own that
/// slot and keep its parent open independently, including overhanging options.
pub(super) fn device_menu(cx: &mut UiCx<'_>, button: &egui::Response, is_camera: bool) {
    let ctx = &button.ctx;
    let id = egui::Popup::default_response_id(button);
    let mut open = device_menu_open(cx, button);
    if button.clicked() {
        open = !open;
        egui::Popup::close_all(ctx);
    }
    if open {
        let over_list = ctx.pointer_interact_pos().and_then(|p| ctx.layer_id_at(p))
            .is_some_and(|layer| egui::Popup::is_id_open(ctx, layer.id));
        let escape_list = egui::Popup::is_any_open(ctx) && ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let close = if over_list { egui::PopupCloseBehavior::IgnoreClicks } else { egui::PopupCloseBehavior::CloseOnClickOutside };
        egui::Popup::menu(button).open_bool(&mut open).align(egui::RectAlign::TOP_START).gap(8.0)
            .close_behavior(close).show(|ui| {
                if is_camera { camera(ui, cx); } else { audio(ui, cx); }
            });
        // First Escape dismisses the list. A second Escape closes the parent.
        open |= escape_list;
    }
    if open {
        cx.view.call_ui.device_menu = Some(id);
    } else if cx.view.call_ui.device_menu == Some(id) {
        cx.view.call_ui.device_menu = None;
    }
}

fn settings(ui: &mut egui::Ui, cx: &mut UiCx<'_>, label: &str) {
    ui.separator();
    if menu_item(ui, label, MenuIcon::Icon(Icon::Gear), cx.theme.colors.text.to_color32()) {
        cx.view.settings_page = super::user_settings::Page::VoiceVideo;
        cx.view.settings_open = true;
        ui.close();
    }
}

pub(super) fn audio(ui: &mut egui::Ui, cx: &mut UiCx<'_>) {
    menu_setup(ui);
    let width = (ui.ctx().content_rect().width() - 40.0).clamp(196.0, 288.0);
    ui.set_width(width);
    let height = (ui.ctx().content_rect().height() - 112.0).max(120.0);
    egui::ScrollArea::vertical().max_height(height).auto_shrink([false, true]).show(ui, |ui| {
        ui.set_width(width);
        ui.spacing_mut().slider_width = width - 80.0;
        ui.spacing_mut().item_spacing.y = 4.0;
        audio_controls(ui, cx);
    });
}

fn audio_controls(ui: &mut egui::Ui, cx: &mut UiCx<'_>) {
    let mut devices = false;
    for output in [false, true] {
        let (list, pick, label) = if output {
            (&cx.state.voice.outputs, &mut cx.settings.voice_output, crate::i18n::tr("Output device"))
        } else {
            (&cx.state.voice.inputs, &mut cx.settings.voice_input, crate::i18n::tr("Input device"))
        };
        ui.horizontal(|ui| {
            super::messages::vector_icon(ui, if output { Icon::Headphones } else { Icon::Mic }, 16.0, cx.theme.colors.text_muted.to_color32(), cx.theme.tokens().raised);
            ui.label(label);
        });
        egui::ComboBox::from_id_salt(("quick_device", output)).width(ui.available_width()).truncate().selected_text(pick.as_deref().unwrap_or(crate::i18n::tr("Default"))).show_ui(
            ui,
            |ui| {
                devices |= ui.selectable_value(pick, None, crate::i18n::tr("Default")).changed();
                for name in list {
                    devices |= ui.selectable_value(pick, Some(name.clone()), name).changed();
                }
            },
        );
    }
    if devices {
        cx.cmd.send(Command::SetVoiceDevices { input: cx.settings.voice_input.clone(), output: cx.settings.voice_output.clone() });
    }
    ui.separator();
    ui.label(crate::i18n::tr("Input volume"));
    let input = ui.add(egui::Slider::new(&mut cx.settings.voice_input_volume, 0..=200).suffix("%"));
    if input.changed() {
        crate::voice::audio::set_input_volume(cx.settings.voice_input_volume);
    }
    ui.label(crate::i18n::tr("Input sensitivity"));
    let threshold = ui.add_enabled(!cx.settings.push_to_talk, egui::Slider::new(&mut cx.settings.voice_threshold_db, -100.0..=0.0).suffix(" dB"));
    if threshold.changed() {
        cx.cmd.send(Command::SetVoiceInputMode(crate::voice::InputMode::VoiceActivity { threshold_db: cx.settings.voice_threshold_db }));
    }
    ui.add(egui::ProgressBar::new(cx.state.voice.level.clamp(0.0, 1.0)).desired_height(6.0));
    ui.label(crate::i18n::tr("Output volume"));
    let output = ui.add(egui::Slider::new(&mut cx.settings.voice_output_volume, 0..=200).suffix("%"));
    if output.changed() {
        crate::voice::audio::set_output_volume(cx.settings.voice_output_volume);
    }
    let noise = ui.checkbox(&mut cx.settings.voice_noise_suppression, crate::i18n::tr("Noise suppression")).changed();
    if noise {
        crate::voice::audio::set_noise_suppression(cx.settings.voice_noise_suppression);
    }
    let filter = super::user_settings::voice::noise_filter(ui, &mut cx.settings.voice_noise_filter, cx.settings.voice_noise_suppression);
    let mut deaf = cx.view.self_deaf;
    if ui.checkbox(&mut deaf, crate::i18n::tr("Deafen")).changed() {
        super::call::toggle_mute(cx, false);
    }
    save(ui, cx, devices || input.changed() || threshold.changed() || output.changed() || noise || filter);
    settings(ui, cx, crate::i18n::tr("Voice settings"));
}

pub(super) fn camera(ui: &mut egui::Ui, cx: &mut UiCx<'_>) {
    menu_setup(ui);
    ui.set_width((ui.ctx().content_rect().width() - 40.0).clamp(196.0, 288.0));
    ui.spacing_mut().item_spacing.y = 4.0;
    ui.label(crate::i18n::tr("Camera"));
    let cams = &cx.state.voice.video.cameras;
    let pick = &mut cx.settings.camera;
    let shown = pick.as_ref().and_then(|id| cams.iter().find(|c| c.id == *id)).map_or(crate::i18n::tr("Default"), |c| c.name.as_str());
    let mut changed = false;
    egui::ComboBox::from_id_salt("quick_camera").width(ui.available_width()).truncate().selected_text(shown).show_ui(ui, |ui| {
        changed |= ui.selectable_value(pick, None, crate::i18n::tr("Default")).changed();
        for c in cams {
            changed |= ui.selectable_value(pick, Some(c.id.clone()), &c.name).changed();
        }
    });
    if changed && cx.state.voice.video.camera_on {
        cx.cmd.send(Command::Video(VideoCommand::StartCamera { device: cx.settings.camera.clone() }));
    }
    if cx.state.voice.video.camera_on {
        let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ui.available_width() * 9.0 / 16.0), egui::Sense::hover());
        if let Some(me) = &cx.state.me {
            super::call::paint_video(ui.painter(), &mut cx.view.call_ui, &VideoKey::User(me.id), r, true);
        }
    }
    let on = cx.state.voice.video.camera_on;
    if ui
        .add_enabled(cx.state.voice.connected && crate::voice::video::capture::SUPPORTED, egui::Button::new(crate::i18n::tr(if on { "Turn off camera" } else { "Turn on camera" })))
        .clicked()
    {
        super::call::toggle_camera(cx);
    }
    save(ui, cx, changed);
    settings(ui, cx, &crate::i18n::format!("Video settings", "Настройки видео"));
}
