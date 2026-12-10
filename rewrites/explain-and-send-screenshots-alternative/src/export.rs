//! Renders a [`Document`] onto the captured image, applies the crop and encodes PNG. Also names
//! and writes saved files. The editor preview uses the same [`render`], so the preview and the
//! exported PNG always match. No UI calls.

use crate::annotate::{Document, HIGHLIGHTER_ALPHA, HIGHLIGHTER_WIDTH_FACTOR, Shape, ShapeKind};
use crate::annotate::{Rgba, text_size};
use crate::geometry::{PixelRect, Pt, RectF, arrow_head};
use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use image::RgbaImage;
use resvg::tiny_skia::{
    FillRule, IntSize, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform,
};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The font used for text annotations: Ubuntu Light, from egui's default fonts (Ubuntu Font
/// Licence 1.0), embedded in the binary.
pub fn font() -> &'static FontRef<'static> {
    static FONT: OnceLock<FontRef<'static>> = OnceLock::new();
    FONT.get_or_init(|| {
        FontRef::try_from_slice(epaint_default_fonts::UBUNTU_LIGHT)
            .expect("the embedded font is valid")
    })
}

/// Smallest pixelate block side, in logical points of the display.
pub const MIN_PIXELATE_POINTS: f32 = 16.0;

/// Smallest side, in image pixels, of the blocks a pixelate region is divided into: at least
/// [`MIN_PIXELATE_POINTS`] times the display `scale` (16 px at 100%, 32 px at 200%), larger for
/// big regions.
pub fn pixelate_block(rect: PixelRect, scale: f32) -> u32 {
    let min = (MIN_PIXELATE_POINTS * scale.max(1.0)).ceil() as u32;
    (rect.w.min(rect.h) / 12).max(min)
}

/// Splits `len` pixels from `start` into blocks of at least `block` pixels: `len / block` equal
/// parts (one when `len` is shorter), so no thin leftover is left at the end. Returns the
/// block edges, from `start` to `start + len`.
pub fn block_edges(start: u32, len: u32, block: u32) -> Vec<u32> {
    let n = (len / block.max(1)).max(1) as u64;
    (0..=n)
        .map(|i| start + (len as u64 * i / n) as u32)
        .collect()
}

/// Renders every shape in z-order onto a copy of `base`. With `apply_crop`, the result is
/// cut to the document's crop.
pub fn render(base: &RgbaImage, doc: &Document, apply_crop: bool) -> RgbaImage {
    let Some(mut pm) = to_pixmap(base) else {
        return base.clone();
    };
    for shape in &doc.shapes {
        draw_shape(&mut pm, shape, doc.scale);
    }
    let img = from_pixmap(&pm);
    if !apply_crop {
        return img;
    }
    let mut cropped_doc = doc.clone();
    cropped_doc.width = img.width();
    cropped_doc.height = img.height();
    let r = cropped_doc.output_rect();
    if r.x == 0 && r.y == 0 && r.w == img.width() && r.h == img.height() {
        img
    } else {
        image::imageops::crop_imm(&img, r.x, r.y, r.w, r.h).to_image()
    }
}

/// The exported image: rendered and cropped.
pub fn export(base: &RgbaImage, doc: &Document) -> RgbaImage {
    render(base, doc, true)
}

/// Encodes an image as PNG bytes.
pub fn encode_png(img: &RgbaImage) -> Result<Vec<u8>, String> {
    use image::ImageEncoder;
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(
            img.as_raw(),
            img.width(),
            img.height(),
            image::ExtendedColorType::Rgba8,
        )
        .map_err(|e| e.to_string())?;
    Ok(out)
}

/// Renders, crops and encodes `doc` over `base` as PNG.
pub fn export_png(base: &RgbaImage, doc: &Document) -> Result<Vec<u8>, String> {
    encode_png(&export(base, doc))
}

/// `Screenshot YYYY-MM-DD at HH.MM.SS.png`.
pub fn file_name(t: chrono::NaiveDateTime) -> String {
    format!("Screenshot {}.png", t.format("%Y-%m-%d at %H.%M.%S"))
}

/// `folder/name`, or `name (2)`, `name (3)` ... when the name is taken.
pub fn unique_path(folder: &Path, name: &str, exists: impl Fn(&Path) -> bool) -> PathBuf {
    let first = folder.join(name);
    if !exists(&first) {
        return first;
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) => (s, format!(".{e}")),
        None => (name, String::new()),
    };
    (2..)
        .map(|n| folder.join(format!("{stem} ({n}){ext}")))
        .find(|p| !exists(p))
        .expect("an unused name exists")
}

/// Writes PNG `bytes` into `folder` (created if missing) under a timestamped, unused name.
pub fn save_png(
    folder: &Path,
    bytes: &[u8],
    now: chrono::NaiveDateTime,
) -> Result<PathBuf, String> {
    std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let path = unique_path(folder, &file_name(now), |p| p.exists());
    std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

/// The box a text annotation covers, in image pixels.
pub fn text_bounds(text: &str, pos: Pt, width: f32) -> RectF {
    let font = font().as_scaled(PxScale::from(text_size(width)));
    let line_h = font.height() + font.line_gap();
    let mut w: f32 = 0.0;
    let mut lines = 0;
    for line in text.split('\n') {
        lines += 1;
        w = w.max(line_width(&font, line));
    }
    RectF {
        min: pos,
        max: Pt::new(pos.x + w.max(1.0), pos.y + line_h * lines.max(1) as f32),
    }
}

fn line_width<F: Font>(font: &ab_glyph::PxScaleFont<F>, line: &str) -> f32 {
    let mut x = 0.0;
    let mut prev = None;
    for c in line.chars() {
        let id = font.glyph_id(c);
        if let Some(p) = prev {
            x += font.kern(p, id);
        }
        x += font.h_advance(id);
        prev = Some(id);
    }
    x
}

fn premultiply(c: Rgba) -> [u8; 4] {
    let a = c[3] as u16;
    let m = |v: u8| ((v as u16 * a + 127) / 255) as u8;
    [m(c[0]), m(c[1]), m(c[2]), c[3]]
}

fn to_pixmap(img: &RgbaImage) -> Option<Pixmap> {
    let size = IntSize::from_wh(img.width(), img.height())?;
    let mut data = Vec::with_capacity(img.as_raw().len());
    for px in img.pixels() {
        data.extend_from_slice(&premultiply(px.0));
    }
    Pixmap::from_vec(data, size)
}

fn from_pixmap(pm: &Pixmap) -> RgbaImage {
    let mut data = Vec::with_capacity(pm.data().len());
    for px in pm.pixels() {
        let c = px.demultiply();
        data.extend_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
    }
    RgbaImage::from_raw(pm.width(), pm.height(), data).expect("pixmap size matches")
}

fn paint(color: Rgba) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(color[0], color[1], color[2], color[3]);
    p.anti_alias = true;
    p
}

fn stroke(width: f32) -> Stroke {
    Stroke {
        width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Stroke::default()
    }
}

fn draw_shape(pm: &mut Pixmap, shape: &Shape, scale: f32) {
    let width = shape.width;
    match &shape.kind {
        ShapeKind::Arrow { from, to } => {
            let [l, tip, r] = arrow_head(*from, *to, width);
            let base = Pt::new((l.x + r.x) / 2.0, (l.y + r.y) / 2.0);
            let mut pb = PathBuilder::new();
            pb.move_to(from.x, from.y);
            pb.line_to(base.x, base.y);
            if let Some(path) = pb.finish() {
                pm.stroke_path(
                    &path,
                    &paint(shape.color),
                    &stroke(width),
                    Transform::identity(),
                    None,
                );
            }
            let mut pb = PathBuilder::new();
            pb.move_to(l.x, l.y);
            pb.line_to(tip.x, tip.y);
            pb.line_to(r.x, r.y);
            pb.close();
            if let Some(path) = pb.finish() {
                pm.fill_path(
                    &path,
                    &paint(shape.color),
                    FillRule::Winding,
                    Transform::identity(),
                    None,
                );
            }
        }
        ShapeKind::Rect { rect } => {
            let mut pb = PathBuilder::new();
            pb.move_to(rect.min.x, rect.min.y);
            pb.line_to(rect.max.x, rect.min.y);
            pb.line_to(rect.max.x, rect.max.y);
            pb.line_to(rect.min.x, rect.max.y);
            pb.close();
            if let Some(path) = pb.finish() {
                let mut s = stroke(width);
                s.line_cap = LineCap::Square;
                s.line_join = LineJoin::Miter;
                pm.stroke_path(&path, &paint(shape.color), &s, Transform::identity(), None);
            }
        }
        ShapeKind::Highlighter { points } => {
            let Some(first) = points.first() else {
                return;
            };
            let mut pb = PathBuilder::new();
            pb.move_to(first.x, first.y);
            if points.len() == 1 {
                pb.line_to(first.x + 0.01, first.y);
            }
            for p in &points[1..] {
                pb.line_to(p.x, p.y);
            }
            if let Some(path) = pb.finish() {
                let mut c = shape.color;
                c[3] = HIGHLIGHTER_ALPHA;
                pm.stroke_path(
                    &path,
                    &paint(c),
                    &stroke(width * HIGHLIGHTER_WIDTH_FACTOR),
                    Transform::identity(),
                    None,
                );
            }
        }
        ShapeKind::Text { pos, text } => draw_text(pm, text, *pos, width, shape.color),
        ShapeKind::Pixelate { rect } => pixelate(pm, *rect, scale),
    }
}

fn blend(pm: &mut Pixmap, x: i64, y: i64, color: Rgba, coverage: f32) {
    if x < 0 || y < 0 || x >= pm.width() as i64 || y >= pm.height() as i64 {
        return;
    }
    let a = (color[3] as f32 / 255.0) * coverage.clamp(0.0, 1.0);
    if a <= 0.0 {
        return;
    }
    let i = (y as usize * pm.width() as usize + x as usize) * 4;
    let data = pm.data_mut();
    for (k, src) in [color[0], color[1], color[2]].into_iter().enumerate() {
        let d = data[i + k] as f32;
        data[i + k] = (src as f32 * a + d * (1.0 - a)).round().clamp(0.0, 255.0) as u8;
    }
    let da = data[i + 3] as f32;
    data[i + 3] = (255.0 * a + da * (1.0 - a)).round().clamp(0.0, 255.0) as u8;
}

fn draw_text(pm: &mut Pixmap, text: &str, pos: Pt, width: f32, color: Rgba) {
    let font = font().as_scaled(PxScale::from(text_size(width)));
    let line_h = font.height() + font.line_gap();
    for (row, line) in text.split('\n').enumerate() {
        let baseline = pos.y + font.ascent() + line_h * row as f32;
        let mut x = pos.x;
        let mut prev = None;
        for c in line.chars() {
            let id = font.glyph_id(c);
            if let Some(p) = prev {
                x += font.kern(p, id);
            }
            let glyph = id.with_scale_and_position(font.scale(), ab_glyph::point(x, baseline));
            x += font.h_advance(id);
            prev = Some(id);
            if let Some(outlined) = font.outline_glyph(glyph) {
                let b = outlined.px_bounds();
                outlined.draw(|gx, gy, cov| {
                    blend(
                        pm,
                        b.min.x as i64 + gx as i64,
                        b.min.y as i64 + gy as i64,
                        color,
                        cov,
                    );
                });
            }
        }
    }
}

/// Replaces each block of `rect` with the block's average colour, on the pixels composited so
/// far. Blocks cover the whole region (edge blocks are widened rather than left thin), so every
/// pixel of it is replaced and the original pixels are gone afterwards.
fn pixelate(pm: &mut Pixmap, rect: PixelRect, scale: f32) {
    let full = PixelRect::new(0, 0, pm.width(), pm.height());
    let Some(r) = rect.intersect(&full) else {
        return;
    };
    let block = pixelate_block(rect, scale);
    let xs = block_edges(r.x, r.w, block);
    let ys = block_edges(r.y, r.h, block);
    let stride = pm.width() as usize;
    let data = pm.data_mut();
    for rows in ys.windows(2) {
        for cols in xs.windows(2) {
            let (y0, y1, x0, x1) = (rows[0], rows[1], cols[0], cols[1]);
            let mut sum = [0u64; 4];
            for y in y0..y1 {
                for x in x0..x1 {
                    let i = (y as usize * stride + x as usize) * 4;
                    for k in 0..4 {
                        sum[k] += data[i + k] as u64;
                    }
                }
            }
            let n = ((x1 - x0) * (y1 - y0)) as u64;
            let avg = sum.map(|s| ((s + n / 2) / n) as u8);
            for y in y0..y1 {
                for x in x0..x1 {
                    let i = (y as usize * stride + x as usize) * 4;
                    data[i..i + 4].copy_from_slice(&avg);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::annotate::{DEFAULT_COLOR, Document, Shape, ShapeKind};
    use image::Rgba as Px;

    /// A noisy gradient: every pixel differs from its neighbours.
    fn noisy(w: u32, h: u32) -> RgbaImage {
        RgbaImage::from_fn(w, h, |x, y| {
            let n = (x.wrapping_mul(73) ^ y.wrapping_mul(151)).wrapping_mul(2654435761) >> 24;
            Px([
                (x * 255 / w) as u8 ^ (n as u8 & 0x3f),
                (y * 255 / h) as u8 ^ ((n >> 2) as u8 & 0x3f),
                (n as u8).wrapping_add((x + y) as u8),
                255,
            ])
        })
    }

    fn decode(bytes: &[u8]) -> RgbaImage {
        image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
            .unwrap()
            .to_rgba8()
    }

    #[test]
    fn pixelate_destroys_the_original_pixels() {
        let base = noisy(96, 64);
        let region = PixelRect::new(8, 16, 48, 40);
        assert_eq!(pixelate_block(region, 1.0), 16);
        let mut doc = Document::new(96, 64);
        doc.shapes.push(Shape::new(
            ShapeKind::Pixelate { rect: region },
            DEFAULT_COLOR,
            4.0,
        ));
        let out = decode(&export_png(&base, &doc).unwrap());
        assert_eq!(out.dimensions(), base.dimensions());

        let xs = block_edges(region.x, region.w, 16);
        let ys = block_edges(region.y, region.h, 16);
        assert_eq!(xs, vec![8, 24, 40, 56]);
        assert_eq!(ys, vec![16, 36, 56]);
        for rows in ys.windows(2) {
            for cols in xs.windows(2) {
                let first = out.get_pixel(cols[0], rows[0]);
                let mut differs = false;
                for y in rows[0]..rows[1] {
                    for x in cols[0]..cols[1] {
                        assert_eq!(out.get_pixel(x, y), first, "block at {cols:?},{rows:?}");
                        differs |= out.get_pixel(x, y) != base.get_pixel(x, y);
                    }
                }
                assert!(
                    differs,
                    "block at {cols:?},{rows:?} kept its original pixels"
                );
            }
        }
        for (x, y, px) in out.enumerate_pixels() {
            let inside =
                x >= region.x && x < region.right() && y >= region.y && y < region.bottom();
            if !inside {
                assert_eq!(px, base.get_pixel(x, y), "pixel ({x},{y}) outside changed");
            }
        }
    }

    /// Red grows with x and green with y, so a pixel on a block's edge never equals the
    /// block's average.
    fn gradient(w: u32, h: u32) -> RgbaImage {
        RgbaImage::from_fn(w, h, |x, y| Px([(x * 4) as u8, (y * 4) as u8, 90, 255]))
    }

    #[test]
    fn pixelate_leaves_no_edge_pixel_unchanged() {
        let base = gradient(64, 64);
        // 50 x 37 is not a multiple of the block size: the old blocks left thin edge strips.
        let region = PixelRect::new(3, 5, 50, 37);
        for scale in [1.0, 1.5, 2.0] {
            let min = (16.0 * scale) as u32;
            let mut doc = Document::new(64, 64).with_scale(scale);
            doc.shapes.push(Shape::new(
                ShapeKind::Pixelate { rect: region },
                DEFAULT_COLOR,
                4.0,
            ));
            let out = export(&base, &doc);
            for y in region.y..region.bottom() {
                for x in region.x..region.right() {
                    let edge = x == region.x
                        || x == region.right() - 1
                        || y == region.y
                        || y == region.bottom() - 1;
                    if edge {
                        assert_ne!(
                            out.get_pixel(x, y),
                            base.get_pixel(x, y),
                            "edge pixel ({x},{y}) kept its value at scale {scale}"
                        );
                    }
                }
            }
            // Every block is at least 16 points times the scale, or the whole side.
            let block = pixelate_block(region, scale);
            assert!(block >= min);
            for (start, len) in [(region.x, region.w), (region.y, region.h)] {
                let edges = block_edges(start, len, block);
                assert_eq!(*edges.first().unwrap(), start);
                assert_eq!(*edges.last().unwrap(), start + len);
                for pair in edges.windows(2) {
                    assert!(pair[1] - pair[0] >= block.min(len), "{pair:?} at {scale}");
                }
            }
        }
    }

    #[test]
    fn pixelate_runs_on_what_is_drawn_below_it() {
        let base = RgbaImage::from_pixel(64, 64, Px([255, 255, 255, 255]));
        let mut doc = Document::new(64, 64);
        let text = Shape::new(
            ShapeKind::Text {
                pos: Pt::new(2.0, 2.0),
                text: "SECRET".into(),
            },
            [0, 0, 0, 255],
            6.0,
        );
        doc.shapes.push(text);
        let only_text = export(&base, &doc);
        doc.shapes.push(Shape::new(
            ShapeKind::Pixelate {
                rect: PixelRect::new(0, 0, 64, 64),
            },
            DEFAULT_COLOR,
            4.0,
        ));
        let out = export(&base, &doc);
        assert_ne!(out, only_text);
        // 64 / 12 = 5 < 16, so 16 px blocks; every block is uniform.
        for by in (0..64).step_by(16) {
            for bx in (0..64).step_by(16) {
                let c = out.get_pixel(bx, by);
                for y in by..by + 16 {
                    for x in bx..bx + 16 {
                        assert_eq!(out.get_pixel(x, y), c);
                    }
                }
            }
        }
    }

    #[test]
    fn blocks_scale_with_the_display_and_the_region() {
        assert_eq!(pixelate_block(PixelRect::new(0, 0, 600, 240), 1.0), 20);
        assert_eq!(pixelate_block(PixelRect::new(0, 0, 50, 50), 1.0), 16);
        assert_eq!(pixelate_block(PixelRect::new(0, 0, 50, 50), 1.5), 24);
        assert_eq!(pixelate_block(PixelRect::new(0, 0, 50, 50), 2.0), 32);
        assert_eq!(pixelate_block(PixelRect::new(0, 0, 50, 50), 0.5), 16);
        assert_eq!(block_edges(10, 50, 16), vec![10, 26, 43, 60]);
        assert_eq!(block_edges(0, 10, 16), vec![0, 10]);
        assert_eq!(block_edges(0, 32, 16), vec![0, 16, 32]);
    }

    #[test]
    fn png_has_the_cropped_size() {
        let base = noisy(120, 80);
        let mut doc = Document::new(120, 80);
        doc.crop = Some(PixelRect::new(10, 20, 50, 30));
        let out = decode(&export_png(&base, &doc).unwrap());
        assert_eq!(out.dimensions(), (50, 30));
        assert_eq!(out.get_pixel(0, 0), base.get_pixel(10, 20));
        assert_eq!(out.get_pixel(49, 29), base.get_pixel(59, 49));
        // Uncropped render for the editor preview keeps the full size.
        assert_eq!(render(&base, &doc, false).dimensions(), (120, 80));
    }

    #[test]
    fn rect_stroke_colours_expected_pixels() {
        let base = RgbaImage::from_pixel(100, 100, Px([255, 255, 255, 255]));
        let mut doc = Document::new(100, 100);
        doc.shapes.push(Shape::new(
            ShapeKind::Rect {
                rect: RectF::from_drag(Pt::new(20.0, 20.0), Pt::new(80.0, 80.0)),
            },
            [255, 0, 0, 255],
            4.0,
        ));
        let out = decode(&export_png(&base, &doc).unwrap());
        for (x, y) in [(20, 50), (80, 50), (50, 20), (50, 80), (19, 30)] {
            assert_eq!(out.get_pixel(x, y), &Px([255, 0, 0, 255]), "({x},{y})");
        }
        for (x, y) in [(50, 50), (5, 5), (95, 95), (25, 50)] {
            assert_eq!(out.get_pixel(x, y), &Px([255, 255, 255, 255]), "({x},{y})");
        }
    }

    #[test]
    fn arrow_highlighter_and_text_draw_pixels() {
        let white = Px([255, 255, 255, 255]);
        let base = RgbaImage::from_pixel(200, 100, white);
        let mut doc = Document::new(200, 100);
        doc.shapes.push(Shape::new(
            ShapeKind::Arrow {
                from: Pt::new(10.0, 50.0),
                to: Pt::new(100.0, 50.0),
            },
            [0, 0, 255, 255],
            4.0,
        ));
        doc.shapes.push(Shape::new(
            ShapeKind::Highlighter {
                points: vec![Pt::new(120.0, 20.0), Pt::new(190.0, 20.0)],
            },
            [255, 220, 0, 255],
            4.0,
        ));
        let out = export(&base, &doc);
        assert_eq!(out.get_pixel(50, 50), &Px([0, 0, 255, 255]));
        assert_eq!(out.get_pixel(97, 50), &Px([0, 0, 255, 255]));
        let hl = out.get_pixel(150, 20);
        assert!(
            hl.0[2] < 255 && hl.0[2] > 0,
            "highlighter is translucent: {hl:?}"
        );

        let mut doc = Document::new(200, 100);
        doc.shapes.push(Shape::new(
            ShapeKind::Text {
                pos: Pt::new(10.0, 10.0),
                text: "Hi\nthere".into(),
            },
            [0, 0, 0, 255],
            4.0,
        ));
        let out = export(&base, &doc);
        let b = text_bounds("Hi\nthere", Pt::new(10.0, 10.0), 4.0);
        assert!(b.height() > text_size(4.0) * 1.5);
        let dark = out
            .enumerate_pixels()
            .filter(|(_, _, p)| p.0[0] < 128)
            .collect::<Vec<_>>();
        assert!(!dark.is_empty());
        for (x, y, _) in dark {
            assert!(
                b.contains(Pt::new(x as f32, y as f32)),
                "({x},{y}) outside {b:?}"
            );
        }
    }

    #[test]
    fn save_names_are_timestamped_and_unique() {
        let t = chrono::NaiveDate::from_ymd_opt(2026, 3, 4)
            .unwrap()
            .and_hms_opt(5, 6, 7)
            .unwrap();
        assert_eq!(file_name(t), "Screenshot 2026-03-04 at 05.06.07.png");
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("Screenshots");
        let a = save_png(&folder, b"one", t).unwrap();
        let b = save_png(&folder, b"two", t).unwrap();
        let c = save_png(&folder, b"three", t).unwrap();
        assert_eq!(
            a.file_name().unwrap(),
            "Screenshot 2026-03-04 at 05.06.07.png"
        );
        assert_eq!(
            b.file_name().unwrap(),
            "Screenshot 2026-03-04 at 05.06.07 (2).png"
        );
        assert_eq!(
            c.file_name().unwrap(),
            "Screenshot 2026-03-04 at 05.06.07 (3).png"
        );
        assert_eq!(std::fs::read(&b).unwrap(), b"two");
    }
}
