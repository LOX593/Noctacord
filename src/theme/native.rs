//! Browser CSS alpha must not make native text or window contents transparent.
use super::{
    Rgba, Theme,
    apply::{contrast_ratio, luminance},
};

pub(super) const MIN_BACKGROUND_OVERLAY: f32 = 0.85;

fn raw(c: Rgba) -> egui::Color32 {
    let [r, g, b, a] = c.0;
    egui::Color32::from_rgba_unmultiplied(r, g, b, a)
}

impl Theme {
    pub(crate) fn stabilize_background_palette(&mut self) {
        let Some(background) = &mut self.background else {
            return;
        };
        background.overlay = background.overlay.max(MIN_BACKGROUND_OVERLAY);
        let overlay = background.overlay;
        let opaque = |c: Rgba| Rgba([c.0[0], c.0[1], c.0[2], 255]);
        let c = &mut self.colors;
        c.background = opaque(c.background);
        self.dark = luminance(c.background) < 0.4;
        // Test against the most hostile possible picture, not the current cached frame.
        let picture = if self.dark {
            egui::Color32::WHITE
        } else {
            egui::Color32::BLACK
        };
        let worst = |c: Rgba| {
            let mut rgba = c.0;
            rgba[3] = (overlay * 255.0).round() as u8;
            let color = picture.blend(raw(Rgba(rgba)));
            Rgba([color.r(), color.g(), color.b(), 255])
        };
        let readable = |fg: Rgba| {
            let color = super::readable_on(raw(opaque(fg)), raw(worst(c.background)));
            Rgba(color.to_srgba_unmultiplied())
        };
        c.text = readable(c.text);
        c.text_muted = readable(c.text_muted);
        c.link = readable(c.link);
        let label = super::readable_on(raw(opaque(c.accent_text)), raw(opaque(c.accent)));
        c.accent_text = Rgba(label.to_srgba_unmultiplied());
        for surface in [
            &mut c.sidebar,
            &mut c.guild_bar,
            &mut c.surface,
            &mut c.code_background,
        ] {
            let blended = raw(c.background).blend(raw(*surface));
            let original = Rgba([blended.r(), blended.g(), blended.b(), 255]);
            // A single native text role cannot serve both light and dark CSS surfaces.
            // Move only conflicting surfaces towards the main palette.
            for step in 0..=100 {
                let mixed = raw(original).lerp_to_gamma(raw(c.background), step as f32 / 100.0);
                let at = Rgba(mixed.to_srgba_unmultiplied());
                if [c.text, c.text_muted]
                    .iter()
                    .all(|fg| contrast_ratio(*fg, worst(at)) >= 4.45)
                {
                    *surface = at;
                    break;
                }
            }
        }
    }

    /// The main viewport always has an opaque base, even without its background image.
    pub(crate) fn canvas_color(&self) -> egui::Color32 {
        let [r, g, b, _] = self.colors.background.0;
        egui::Color32::from_rgb(r, g, b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_light_and_transparent_dark_themes_stay_readable_without_a_picture() {
        for dark in [false, true] {
            let mut t = if dark {
                Theme::nightshade()
            } else {
                Theme::lilac()
            };
            t.background = Some(super::super::background::Background {
                url: "https://example.com/a.png".into(),
                overlay: 0.4,
                ..Default::default()
            });
            t.colors.text_muted.0[3] = 90;
            t.colors.surface = if dark {
                Rgba([0, 0, 0, 0])
            } else {
                Rgba([87, 84, 74, 150])
            };
            t.stabilize_background_palette();
            assert_eq!(t.canvas_color().a(), 255);
            for fg in [t.colors.text, t.colors.text_muted] {
                assert_eq!(fg.0[3], 255);
                for pane in [
                    t.colors.background,
                    t.colors.sidebar,
                    t.colors.guild_bar,
                    t.colors.surface,
                    t.colors.code_background,
                ] {
                    for image in [egui::Color32::BLACK, egui::Color32::WHITE] {
                        let mut fill = pane.0;
                        fill[3] = (t.background.as_ref().unwrap().overlay * 255.0).round() as u8;
                        let bg = image.blend(Rgba(fill).to_color32());
                        assert!(
                            contrast_ratio(fg, Rgba([bg.r(), bg.g(), bg.b(), 255])) >= 4.4,
                            "{dark} {fg:?} {bg:?}"
                        );
                    }
                }
            }
            let stable = t.clone();
            t.stabilize_background_palette();
            assert_eq!(stable, t);
        }
    }
}
