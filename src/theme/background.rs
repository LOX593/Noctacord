//! CSS image backgrounds. Network requests never use Discord credentials.
use serde::{Deserialize, Serialize};
use std::{net::IpAddr, time::Duration};

pub(crate) const PREFIX: &str = "theme-background:";
const MAX_BYTES: usize = 16 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Background {
    pub url: String,
    pub size: String,
    pub position: [f32; 2],
    pub overlay: f32,
    pub animate: bool,
}

impl Default for Background {
    fn default() -> Self {
        Self { url: String::new(), size: "cover".into(), position: [0.5, 0.5], overlay: 0.65, animate: true }
    }
}

pub(crate) fn valid_url(raw: &str) -> bool {
    reqwest::Url::parse(raw).is_ok_and(|u| u.scheme() == "https" && u.host_str().is_some()
        && u.username().is_empty() && u.password().is_none() && u.port_or_known_default() == Some(443))
}

// Resolve and pin every hop: an imported theme cannot reach loopback / LAN services,
// including through redirects, DNS rebinding or the system proxy.
fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a,b,_,_] = ip.octets();
            !(ip.is_private() || ip.is_loopback() || ip.is_link_local() || ip.is_multicast()
                || ip.is_unspecified() || a == 0 || a >= 240 || (a == 100 && (64..=127).contains(&b))
                || (a == 192 && b == 0) || (a == 198 && (18..=19).contains(&b)))
        }
        IpAddr::V6(ip) => ip.to_ipv4_mapped().map_or_else(|| (ip.segments()[0] & 0xe000) == 0x2000, |v| public(v.into())),
    }
}

pub(crate) async fn download(raw: &str) -> Result<Vec<u8>, String> {
    download_limited(raw, MAX_BYTES).await.map(|(bytes, _)| bytes)
}

pub(super) async fn download_limited(raw: &str, limit: usize) -> Result<(Vec<u8>, reqwest::Url), String> {
    tokio::time::timeout(Duration::from_secs(30), async {
        let mut url = reqwest::Url::parse(raw).map_err(|e| e.to_string())?;
        for _ in 0..6 {
            if !valid_url(url.as_str()) { return Err("invalid background URL".into()); }
            let host = url.host_str().ok_or("missing host")?;
            let addresses: Vec<_> = tokio::net::lookup_host((host, 443)).await.map_err(|e| e.to_string())?.collect();
            if addresses.is_empty() || addresses.iter().any(|a| !public(a.ip())) {
                return Err("background host must have public addresses".into());
            }
            let http = reqwest::Client::builder().no_proxy()
                .resolve_to_addrs(host, &addresses)
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(15)).build().map_err(|e| e.to_string())?;
            let mut response = http.get(url.clone()).send().await.map_err(|e| e.to_string())?;
            if response.status().is_redirection() {
                let location = response.headers().get(reqwest::header::LOCATION).ok_or("redirect without location")?
                    .to_str().map_err(|e| e.to_string())?;
                url = url.join(location).map_err(|e| e.to_string())?;
                continue;
            }
            if !response.status().is_success() { return Err(format!("background HTTP {}", response.status())); }
            if response.content_length().is_some_and(|n| n > limit as u64) { return Err(format!("theme asset exceeds {limit} bytes")); }
            let mut bytes = Vec::new();
            while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())? {
                if bytes.len() + chunk.len() > limit { return Err(format!("theme asset exceeds {limit} bytes")); }
                bytes.extend_from_slice(&chunk);
            }
            return Ok((bytes, url));
        }
        Err("too many background redirects".into())
    }).await.map_err(|_| "background download timed out".to_owned())?
}

pub(crate) fn decode(bytes: &[u8], max_side: u32) -> Result<crate::backend::DecodedImage, String> {
    if bytes.len() > MAX_BYTES { return Err("background exceeds 16 MiB".into()); }
    let dimensions = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()
        .map_err(|e| e.to_string())?.into_dimensions().map_err(|e| e.to_string())?;
    if dimensions.0 == 0 || dimensions.1 == 0 || dimensions.0 > 8192 || dimensions.1 > 8192
        || u64::from(dimensions.0) * u64::from(dimensions.1) * 4 > 64 * 1024 * 1024 {
        return Err("background canvas is too large".into());
    }
    let max_side = max_side.clamp(1, 1920);
    if let Some(animation) = crate::cache::images::stream_background(bytes, max_side) {
        return Ok(animation);
    }
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().map_err(|e| e.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().map_err(|e| e.to_string())?;
    let image = if dimensions.0.max(dimensions.1) > max_side { image.thumbnail(max_side, max_side) } else { image }.into_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    Ok(crate::backend::DecodedImage { frames: vec![crate::backend::ImageFrame {
        image: egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw()), delay_ms: 0,
    }], stream: None })
}

/// Destination and UVs, preserving aspect ratio for cover / contain.
pub fn geometry(view: egui::Rect, image: egui::Vec2, size: &str, position: [f32; 2]) -> (egui::Rect, egui::Rect) {
    let unit = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
    if size == "stretch" || view.width() <= 0.0 || view.height() <= 0.0 || image.min_elem() <= 0.0 { return (view, unit); }
    let ratio = view.size() / image;
    let scale = if size == "contain" { ratio.min_elem() } else { ratio.max_elem() };
    let drawn = image * scale;
    let pos = egui::vec2(position[0], position[1]);
    if size == "contain" {
        (egui::Rect::from_min_size(view.min + (view.size() - drawn) * pos, drawn), unit)
    } else {
        let visible = view.size() / drawn;
        (view, egui::Rect::from_min_size(egui::Pos2::ZERO + (egui::Vec2::splat(1.0) - visible) * pos, visible))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_backgrounds_enable_animation_and_pause_choice_persists() {
        let mut background: Background = toml::from_str("url = 'https://example.com/bg.gif'").unwrap();
        assert!(background.animate);
        background.animate = false;
        assert_eq!(toml::from_str::<Background>(&toml::to_string(&background).unwrap()).unwrap(), background);
    }

    #[test]
    fn still_background_stays_static_and_bad_files_fail() {
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(4, 2, image::Rgba([30, 50, 70, 255])).write_to(&mut png, image::ImageFormat::Png).unwrap();
        let image = decode(png.get_ref(), 1920).unwrap();
        assert!(image.stream.is_none());
        assert_eq!(image.frames[0].image.size, [4, 2]);
        assert!(decode(b"GIF89a truncated", 1920).is_err());
        assert!(decode(&vec![0; MAX_BYTES + 1], 1920).is_err());
    }

    #[test]
    fn background_url_and_addresses_are_bounded() {
        assert!(valid_url("https://clearvision.github.io/images/sapphire.jpg"));
        for s in ["file:///secret", "http://example.com/a", "https://u:p@example.com/a", "https://example.com:8443/a"] { assert!(!valid_url(s)); }
        for s in ["127.0.0.1", "10.0.0.1", "169.254.169.254", "100.64.0.1", "::1", "::ffff:127.0.0.1", "fe80::1", "fc00::1"] { assert!(!public(s.parse().unwrap()), "{s}"); }
        assert!(public("1.1.1.1".parse().unwrap()));
        assert!(public("2606:4700:4700::1111".parse().unwrap()));
    }
    #[test]
    fn cover_crops_contain_letterboxes_and_position_moves() {
        let view = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(100.0, 100.0));
        let image = egui::vec2(200.0, 100.0);
        let (r, uv) = geometry(view, image, "cover", [0.5, 0.5]);
        assert_eq!(r, view); assert_eq!(uv.min.x, 0.25); assert_eq!(uv.max.x, 0.75);
        let (r, uv) = geometry(view, image, "contain", [0.5, 1.0]);
        assert_eq!(r.min.y, 50.0); assert_eq!(r.size(), egui::vec2(100.0, 50.0)); assert_eq!(uv.width(), 1.0);
        assert_eq!(geometry(view, image, "cover", [1.0, 0.0]).1.min.x, 0.5);
    }

    #[test]
    #[ignore = "fetches the official ClearVision example background"]
    fn official_background_download_and_bounded_decode() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let bytes = rt.block_on(download("https://clearvision.github.io/images/sapphire.jpg")).unwrap();
        let image = decode(&bytes, 1920).unwrap();
        assert_eq!(image.frames.len(), 1);
        assert!(image.frames[0].image.size.iter().all(|s| *s > 0 && *s <= 1920));
        let path = std::env::temp_dir().join("rc-css-background-qa.jpg");
        std::fs::write(&path, &bytes).unwrap();
        println!("background: {} bytes, {:?}, {}", bytes.len(), image.frames[0].image.size, path.display());
    }
}
