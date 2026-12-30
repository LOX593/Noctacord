//! Drive the real dock and its floating device menu. No device enumeration or audio I/O.
use super::*;
use crate::config::Settings;
use egui::{Event, Modifiers, Pos2};

const MIC: &str = "Микрофон (fifine Microphone)";
const SPEAKERS: &str = "Динамики (MCHOSE S9 PRO)";

struct Dock {
    ctx: egui::Context,
    state: AppState,
    view: ViewState,
    theme: crate::theme::Theme,
    settings: Settings,
    images: crate::ui::images::ImageCache,
    cmd: CommandSender,
    rx: tokio::sync::mpsc::UnboundedReceiver<Command>,
    text: Vec<(String, Rect)>,
    menu: egui::Id,
}

impl Dock {
    fn open() -> Self {
        let ctx = egui::Context::default();
        let theme = crate::theme::Theme::find(crate::theme::GRAPHITE);
        crate::theme::ThemeApplier::default().apply(&ctx, &theme);
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        let cmd = CommandSender(tx);
        let mut state = AppState::default();
        state.voice.connected = true;
        state.voice.video.screen_share = Some("guild:1:2:3".into());
        state.voice.inputs = vec![MIC.into(), "Studio USB".into()];
        state.voice.outputs = vec![SPEAKERS.into(), "Headset USB".into()];
        let mut dock = Self {
            ctx,
            state,
            theme,
            cmd: cmd.clone(),
            rx,
            text: vec![],
            menu: egui::Id::NULL,
            settings: Settings {
                voice_input: Some(MIC.into()),
                voice_output: Some(SPEAKERS.into()),
                ..Default::default()
            },
            images: crate::ui::images::ImageCache::new(cmd),
            view: Default::default(),
        };
        dock.frame(vec![]);
        dock.click(pos2(326.0, 46.0));
        assert!(matches!(dock.rx.try_recv(), Ok(Command::ListVoiceDevices)));
        while let Ok(command) = dock.rx.try_recv() {
            assert!(matches!(command, Command::Video(VideoCommand::ListCameras)));
        }
        dock.rect(MIC);
        dock.rect(SPEAKERS);
        dock
    }

    fn frame(&mut self, events: Vec<Event>) {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 512.0))),
            events,
            ..Default::default()
        };
        let out = self.ctx.run_ui(input, |ui| {
            let mut cx = UiCx {
                state: &mut self.state,
                view: &mut self.view,
                images: &mut self.images,
                theme: &mut self.theme,
                settings: &mut self.settings,
                cmd: &self.cmd,
                overrides: &mut Default::default(),
            };
            self.menu = ui.make_persistent_id("call_more_0").with("popup");
            controls(ui, &mut cx, Rect::from_center_size(pos2(450.0, 46.0), vec2(900.0, BAR_H)));
        });
        self.text.clear();
        for clipped in &out.shapes {
            if let egui::Shape::Text(t) = &clipped.shape {
                let rect = t.visual_bounding_rect().intersect(clipped.clip_rect);
                if rect.is_positive() {
                    self.text.push((t.galley.text().to_string(), rect));
                }
            }
        }
        out.drop_without_applying_deltas();
    }

    fn rect(&self, name: &str) -> Rect {
        self.text
            .iter()
            .rev()
            .find(|(text, _)| text == name)
            .unwrap_or_else(|| panic!("missing {name}: {:?}", self.text))
            .1
    }

    fn click(&mut self, pos: Pos2) {
        self.frame(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            self.frame(vec![Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
        // A broken nested menu can appear for just the release frame.
        for _ in 0..3 {
            self.frame(vec![]);
        }
    }

    fn scroll(&mut self, pos: Pos2, y: f32) {
        self.frame(vec![Event::PointerMoved(pos)]);
        self.frame(vec![Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, y),
            modifiers: Modifiers::NONE,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
        }]);
        for _ in 0..40 {
            self.frame(vec![]);
        }
    }

    fn escape(&mut self) {
        for pressed in [true, false] {
            self.frame(vec![Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            }]);
        }
        self.frame(vec![]);
    }

    fn check_selection(&mut self, input: Option<&str>, output: Option<&str>) {
        let Ok(Command::SetVoiceDevices {
            input: mic,
            output: speakers,
        }) = self.rx.try_recv()
        else {
            panic!("no device update")
        };
        assert_eq!((mic.as_deref(), speakers.as_deref()), (input, output));
        assert!(self.rx.try_recv().is_err());
        assert!(self.state.voice.connected && self.state.voice.video.sharing());
        let saved: Settings = crate::config::read_toml(&crate::config::paths().settings_file()).unwrap();
        assert_eq!((saved.voice_input, saved.voice_output), (mic, speakers));
    }
}

#[test]
fn select_input_and_output_while_sharing() {
    let mut dock = Dock::open();
    dock.click(dock.rect(MIC).center());
    dock.click(dock.rect("Studio USB").center());
    dock.check_selection(Some("Studio USB"), Some(SPEAKERS));
    dock.click(dock.rect(SPEAKERS).center());
    dock.click(dock.rect("Headset USB").center());
    dock.check_selection(Some("Studio USB"), Some("Headset USB"));
    dock.click(dock.rect("Studio USB").center());
    dock.click(dock.rect(crate::i18n::tr("Default")).center());
    dock.check_selection(None, Some("Headset USB"));

    dock.click(dock.rect("Headset USB").center());
    dock.click(dock.rect(crate::i18n::tr("Default")).center());
    dock.check_selection(None, None);

    // Long names extend the actual combo area past the edge of the parent.
    let mut expected_input = None;
    for output in [false, true] {
        let name = if output { "USB headphones" } else { "USB microphone" };
        let long = format!("{name} (External audio interface with a very long device name)");
        let devices = if output {
            &mut dock.state.voice.outputs
        } else {
            &mut dock.state.voice.inputs
        };
        devices.extend((0..24).map(|n| format!("{name} {n}")));
        devices.push(long.clone());
        let button = dock.text.iter().find(|(s, _)| s == crate::i18n::tr("Default")).unwrap().1.center();
        dock.click(button);
        dock.scroll(dock.rect(&format!("{name} 0")).center(), -1300.0);
        let option = dock.rect(&long);
        let pos = option.right_center() - vec2(12.0, 0.0);
        assert!(!dock.ctx.read_response(dock.menu).unwrap().rect.contains(pos));
        dock.click(pos);
        if !output {
            expected_input = Some(long.clone());
        }
        dock.check_selection(expected_input.as_deref(), output.then_some(long.as_str()));
        assert!(dock.ctx.read_response(dock.menu).is_some());
        assert!(!egui::Popup::is_any_open(&dock.ctx));
    }
    dock.click(pos2(20.0, 300.0));
    assert!(dock.ctx.read_response(dock.menu).is_none());
}

#[test]
fn output_list_survives_release_and_dismisses_without_change() {
    let mut dock = Dock::open();
    dock.click(dock.rect(SPEAKERS).center());
    dock.rect("Headset USB");
    dock.escape();
    dock.rect(SPEAKERS);
    assert!(!egui::Popup::is_any_open(&dock.ctx));
    dock.escape();
    assert!(dock.ctx.read_response(dock.menu).is_none());
    dock.click(pos2(326.0, 46.0));
    while dock.rx.try_recv().is_ok() {}
    dock.click(dock.rect(SPEAKERS).center());
    dock.click(pos2(20.0, 300.0));
    assert!(dock.ctx.read_response(dock.menu).is_none());
    assert!(!egui::Popup::is_any_open(&dock.ctx));
    assert!(dock.rx.try_recv().is_err());
}

#[test]
fn scrolling_the_audio_menu_keeps_it_interactive() {
    let mut dock = Dock::open();
    let speaker = dock.rect(SPEAKERS).center();
    dock.scroll(speaker, -400.0);
    dock.rect(crate::i18n::tr("Voice settings"));
    dock.scroll(speaker, 400.0);
    dock.click(dock.rect(MIC).center());
    dock.rect("Studio USB");
    dock.click(pos2(326.0, 46.0));
    assert!(dock.ctx.read_response(dock.menu).is_none());
    assert!(!egui::Popup::is_any_open(&dock.ctx));
}
