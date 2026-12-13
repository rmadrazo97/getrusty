//! The background picture of the macOS disk image, rendered at package time from
//! the SVG below (`rusty-shot --write-dmg-background <path.png> <scale>`, used by
//! `scripts/package.sh`). The text uses a font embedded in the binary, never system fonts, so
//! the picture is the same on every build machine.

use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg;
use std::path::Path;

/// The background artwork (640 x 400 user units): dark rust with a glow where Finder places the
/// app icon, and the instruction below it. Kept in code, like the icon, because image files
/// belong only in `public/brand/` (the site's guardrails).
pub const SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="640" height="400" viewBox="0 0 640 400">
  <defs>
    <linearGradient id="base" x1="0" y1="0" x2="640" y2="400" gradientUnits="userSpaceOnUse">
      <stop offset="0" stop-color="#120a06"/>
      <stop offset="0.55" stop-color="#24110a"/>
      <stop offset="1" stop-color="#4a1d0a"/>
    </linearGradient>
    <radialGradient id="glow" cx="320" cy="160" r="150" gradientUnits="userSpaceOnUse">
      <stop offset="0" stop-color="#b7410e" stop-opacity="0.6"/>
      <stop offset="0.45" stop-color="#b7410e" stop-opacity="0.25"/>
      <stop offset="1" stop-color="#b7410e" stop-opacity="0"/>
    </radialGradient>
  </defs>
  <rect width="640" height="400" fill="url(#base)"/>
  <circle cx="320" cy="160" r="150" fill="url(#glow)"/>
  <text x="320" y="300" text-anchor="middle" font-family="Ubuntu" font-size="22" fill="#f6e9df">Double-click Rusty Shot to open</text>
  <text x="320" y="328" text-anchor="middle" font-family="Ubuntu" font-size="15" fill="#d99a78">Drag Rusty Shot to Applications to install</text>
</svg>"##;

/// Size of the dmg window's content, in points; the picture is this times the scale.
pub const WIDTH: u32 = 640;
pub const HEIGHT: u32 = 400;

/// Font family of the embedded font (Ubuntu Light, from `epaint_default_fonts`).
const FONT_FAMILY: &str = "Ubuntu";

/// Renders the background at `scale` (1 or 2): `WIDTH * scale` x `HEIGHT * scale` pixels.
pub fn render(scale: u32) -> Result<Pixmap, String> {
    if !(1..=2).contains(&scale) {
        return Err(format!("scale must be 1 or 2, not {scale}"));
    }
    let mut options = usvg::Options {
        font_family: FONT_FAMILY.to_string(),
        ..usvg::Options::default()
    };
    options
        .fontdb_mut()
        .load_font_data(epaint_default_fonts::UBUNTU_LIGHT.to_vec());
    let tree = usvg::Tree::from_data(SVG, &options).map_err(|e| format!("background SVG: {e}"))?;
    let mut pixmap =
        Pixmap::new(WIDTH * scale, HEIGHT * scale).ok_or("cannot allocate the background")?;
    let size = tree.size();
    let transform = Transform::from_scale(
        (WIDTH * scale) as f32 / size.width(),
        (HEIGHT * scale) as f32 / size.height(),
    );
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    Ok(pixmap)
}

/// Renders the background at `scale` and encodes it as PNG.
pub fn png(scale: u32) -> Result<Vec<u8>, String> {
    render(scale)?
        .encode_png()
        .map_err(|e| format!("cannot encode the background: {e}"))
}

/// Writes the background PNG at `scale` to `path`.
pub fn write(path: &Path, scale: u32) -> Result<(), String> {
    let bytes = png(scale)?;
    std::fs::write(path, bytes).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (dark share, has rust tones, light pixels in the lower half) of a rendered background.
    fn look(pixmap: &Pixmap) -> (f32, bool, usize) {
        let (w, h) = (pixmap.width() as usize, pixmap.height() as usize);
        let mut dark = 0usize;
        let mut rust = false;
        let mut light_low = 0usize;
        for (i, px) in pixmap.pixels().iter().enumerate() {
            let c = px.demultiply();
            let (r, g, b) = (c.red() as u32, c.green() as u32, c.blue() as u32);
            if r + g + b < 3 * 90 {
                dark += 1;
            }
            if r > 90 && r > g + 40 && g >= b {
                rust = true;
            }
            if i / w >= h / 2 && r.min(g).min(b) > 190 {
                light_low += 1;
            }
        }
        (dark as f32 / (w * h) as f32, rust, light_low)
    }

    #[test]
    fn renders_at_one_and_two_times() {
        let one = render(1).unwrap();
        assert_eq!((one.width(), one.height()), (640, 400));
        let two = render(2).unwrap();
        assert_eq!((two.width(), two.height()), (1280, 800));
    }

    #[test]
    fn background_is_dark_rust_with_light_text_below() {
        let (dark, rust, light_low) = look(&render(1).unwrap());
        assert!(dark > 0.8, "dark share {dark}");
        assert!(rust, "no rust tones");
        assert!(
            light_low > 50,
            "only {light_low} light text pixels in the lower half"
        );
    }

    #[test]
    fn upper_half_has_no_text() {
        let pixmap = render(1).unwrap();
        let w = pixmap.width() as usize;
        let light_high = pixmap
            .pixels()
            .iter()
            .enumerate()
            .filter(|(i, px)| {
                let c = px.demultiply();
                i / w < pixmap.height() as usize / 2 && c.red().min(c.green()).min(c.blue()) > 190
            })
            .count();
        assert_eq!(light_high, 0);
    }

    #[test]
    fn svg_carries_the_instruction() {
        let svg = std::str::from_utf8(SVG).unwrap();
        assert!(svg.contains("Double-click Rusty Shot to open"));
        assert!(svg.contains("Drag Rusty Shot to Applications to install"));
        assert!(!svg.contains("automatically"));
    }

    #[test]
    fn rejects_other_scales() {
        assert!(render(0).is_err());
        assert!(render(3).is_err());
    }

    #[test]
    fn png_round_trips() {
        let bytes = png(1).unwrap();
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        let back = Pixmap::decode_png(&bytes).unwrap();
        assert_eq!((back.width(), back.height()), (640, 400));
    }
}
