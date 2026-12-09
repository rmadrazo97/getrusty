//! Rusty's icon, embedded from `public/brand/rusty.svg` and rasterised at runtime.

use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg;

/// Rusty's own icon (SVG), the only artwork the app uses.
pub const RUSTY_SVG: &[u8] = include_bytes!("../../../public/brand/rusty.svg");

/// Rasterises the icon to a `size` x `size` straight-alpha RGBA buffer.
pub fn rgba(size: u32) -> Vec<u8> {
    let size = size.max(1);
    let tree = usvg::Tree::from_data(RUSTY_SVG, &usvg::Options::default())
        .expect("the embedded icon is valid SVG");
    let mut pm = Pixmap::new(size, size).expect("non-zero icon size");
    let s = tree.size();
    let scale = size as f32 / s.width().max(s.height());
    resvg::render(&tree, Transform::from_scale(scale, scale), &mut pm.as_mut());
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for px in pm.pixels() {
        let c = px.demultiply();
        out.extend_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
    }
    out
}

/// Encodes the icon as PNG at `size` x `size` (used for the macOS app icon at package time).
pub fn png(size: u32) -> Result<Vec<u8>, String> {
    let img = image::RgbaImage::from_raw(size.max(1), size.max(1), rgba(size))
        .ok_or("icon buffer size")?;
    crate::export::encode_png(&img)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_rasterises_with_rusty_colours() {
        let px = rgba(64);
        assert_eq!(px.len(), 64 * 64 * 4);
        // Rust-orange outer gear (#b7410e) somewhere, transparent corners.
        assert!(px.chunks(4).any(|p| p[3] == 255 && p[0] > 150 && p[1] < 90));
        assert_eq!(px[3], 0);
        let png = png(32).unwrap();
        assert_eq!(&png[1..4], b"PNG");
    }
}
