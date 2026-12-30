//! Rasterize the two supplied Noctacord vectors once, keeping resvg out of the desktop runtime.
//! cargo run --example night_assets
use resvg::{tiny_skia, usvg};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    for (name, width) in [("moon", 128), ("district", 960)] {
        let file = format!("assets/night/{name}");
        let source = std::fs::read_to_string(format!("{file}.svg"))?;
        let source = if name == "moon" { source.replace("#a0f0d5", "#ffffff") } else { source };
        let tree = usvg::Tree::from_str(&source, &usvg::Options::default())?;
        let scale = width as f32 / tree.size().width();
        let mut pixels = tiny_skia::Pixmap::new(width, (tree.size().height()*scale).round() as u32).ok_or("invalid size")?;
        resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixels.as_mut());
        pixels.save_png(format!("{file}.png"))?;
    }
    Ok(())
}
