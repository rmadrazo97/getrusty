//! Rusty's own icon for the clipboard manager, drawn in code from simple shapes: a rust-coloured
//! rounded square holding a light clipboard with a dark clip and three lines of "text".
//!
//! No image file is committed; the tray uses these pixels directly and packaging writes PNGs
//! with `maccy-alternative --write-icon <path.png> <size>`.

/// Rusty's palette (see `public/css/styles.css`).
const ACCENT: [u8; 3] = [0xb7, 0x41, 0x0e];
const PAPER: [u8; 3] = [0xfa, 0xf7, 0xf4];
const INK: [u8; 3] = [0x1d, 0x1a, 0x17];
const LINE: [u8; 3] = [0xe0, 0x70, 0x3b];

/// Samples per pixel along each axis (anti-aliasing).
const SS: u32 = 4;

/// A rounded rectangle in unit coordinates (0..1 on both axes).
struct Shape {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    r: f32,
    color: [u8; 3],
}

impl Shape {
    fn contains(&self, x: f32, y: f32) -> bool {
        let cx = (self.x0 + self.x1) / 2.0;
        let cy = (self.y0 + self.y1) / 2.0;
        let hw = (self.x1 - self.x0) / 2.0;
        let hh = (self.y1 - self.y0) / 2.0;
        let dx = ((x - cx).abs() - (hw - self.r)).max(0.0);
        let dy = ((y - cy).abs() - (hh - self.r)).max(0.0);
        if (x - cx).abs() > hw || (y - cy).abs() > hh {
            return false;
        }
        dx * dx + dy * dy <= self.r * self.r
    }
}

/// Shapes from back to front.
const SHAPES: [Shape; 6] = [
    // Background tile.
    Shape {
        x0: 0.03,
        y0: 0.03,
        x1: 0.97,
        y1: 0.97,
        r: 0.21,
        color: ACCENT,
    },
    // Clipboard board.
    Shape {
        x0: 0.23,
        y0: 0.19,
        x1: 0.77,
        y1: 0.87,
        r: 0.07,
        color: PAPER,
    },
    // Clip.
    Shape {
        x0: 0.36,
        y0: 0.12,
        x1: 0.64,
        y1: 0.27,
        r: 0.05,
        color: INK,
    },
    // Lines of text.
    Shape {
        x0: 0.32,
        y0: 0.40,
        x1: 0.68,
        y1: 0.45,
        r: 0.02,
        color: LINE,
    },
    Shape {
        x0: 0.32,
        y0: 0.53,
        x1: 0.68,
        y1: 0.58,
        r: 0.02,
        color: LINE,
    },
    Shape {
        x0: 0.32,
        y0: 0.66,
        x1: 0.56,
        y1: 0.71,
        r: 0.02,
        color: LINE,
    },
];

/// The icon as straight (non-premultiplied) RGBA pixels, row by row: `size * size * 4` bytes.
pub fn rgba(size: u32) -> Vec<u8> {
    let size = size.max(1);
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    let n = (SS * SS) as f32;
    for py in 0..size {
        for px in 0..size {
            let mut sum = [0.0f32; 3];
            let mut covered = 0u32;
            for sy in 0..SS {
                for sx in 0..SS {
                    let x = (px as f32 + (sx as f32 + 0.5) / SS as f32) / size as f32;
                    let y = (py as f32 + (sy as f32 + 0.5) / SS as f32) / size as f32;
                    if let Some(shape) = SHAPES.iter().rev().find(|s| s.contains(x, y)) {
                        covered += 1;
                        for (acc, c) in sum.iter_mut().zip(shape.color) {
                            *acc += c as f32;
                        }
                    }
                }
            }
            if covered == 0 {
                out.extend_from_slice(&[0, 0, 0, 0]);
            } else {
                let c = covered as f32;
                for acc in sum {
                    out.push((acc / c).round() as u8);
                }
                out.push((covered as f32 / n * 255.0).round() as u8);
            }
        }
    }
    out
}

/// The icon encoded as a PNG file.
pub fn png(size: u32) -> Result<Vec<u8>, png::EncodingError> {
    let size = size.max(1);
    let pixels = rgba(size);
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, size, size);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&pixels)?;
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgba_has_size_squared_pixels() {
        for size in [1, 16, 32, 64] {
            assert_eq!(rgba(size).len(), (size * size * 4) as usize);
        }
    }

    #[test]
    fn corners_are_transparent_and_centre_is_paper() {
        let size = 64;
        let px = rgba(size);
        let at = |x: u32, y: u32| {
            let i = ((y * size + x) * 4) as usize;
            [px[i], px[i + 1], px[i + 2], px[i + 3]]
        };
        assert_eq!(at(0, 0)[3], 0);
        assert_eq!(at(63, 63)[3], 0);
        // Between the first two text lines, on the board.
        assert_eq!(at(32, 31), [PAPER[0], PAPER[1], PAPER[2], 255]);
        // On the tile, left of the board.
        assert_eq!(at(8, 32), [ACCENT[0], ACCENT[1], ACCENT[2], 255]);
    }

    #[test]
    fn png_starts_with_signature() {
        let bytes = png(32).unwrap();
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    }
}
