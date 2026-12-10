//! Rusty's icon, embedded from `public/brand/rusty.svg` and rasterised at runtime.

use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg;
use std::path::Path;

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

/// The file names and pixel sizes of a macOS `.iconset` folder, as `iconutil` expects them:
/// `icon_<n>x<n>.png` and `icon_<n>x<n>@2x.png` for n = 16, 32, 128, 256 and 512.
pub fn iconset_files() -> Vec<(String, u32)> {
    let mut files = Vec::new();
    for base in [16u32, 32, 128, 256, 512] {
        for (scale, suffix) in [(1, ""), (2, "@2x")] {
            files.push((format!("icon_{base}x{base}{suffix}.png"), base * scale));
        }
    }
    files
}

/// Writes every [`iconset_files`] PNG into `dir` (created if missing), for `iconutil` at
/// package time (`rusty-shot --write-iconset <dir>.iconset`).
pub fn write_iconset(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for (name, size) in iconset_files() {
        let png = png(size)?;
        std::fs::write(dir.join(&name), png).map_err(|e| format!("{name}: {e}"))?;
    }
    Ok(())
}

/// Writes the iconset into the folder named by the first argument after the program name.
pub fn run_iconset(mut args: impl Iterator<Item = std::ffi::OsString>) -> Result<(), String> {
    let dir = args
        .nth(1)
        .ok_or("usage: rusty-shot --write-iconset <dir>.iconset")?;
    write_iconset(Path::new(&dir))
}

/// The sizes in the Windows `.ico` (Start menu, Explorer, Apps list and the installer).
pub const ICO_SIZES: [u32; 6] = [16, 24, 32, 48, 64, 256];

/// The icon as a Windows `.ico` file with every [`ICO_SIZES`] image: 32-bit BMP images, and a
/// PNG image for 256 pixels (as Windows itself stores them). Used by the Windows installer.
pub fn ico() -> Result<Vec<u8>, String> {
    let mut images = Vec::with_capacity(ICO_SIZES.len());
    for size in ICO_SIZES {
        let data = if size >= 256 { png(size)? } else { dib(size) };
        images.push((size, data));
    }
    let header_len = 6 + 16 * images.len();
    let mut out = Vec::new();
    out.extend_from_slice(&0u16.to_le_bytes()); // reserved
    out.extend_from_slice(&1u16.to_le_bytes()); // type: icon
    out.extend_from_slice(&(images.len() as u16).to_le_bytes());
    let mut offset = header_len;
    for (size, data) in &images {
        // 0 stands for 256 in the one-byte width and height.
        let side = if *size >= 256 { 0 } else { *size as u8 };
        out.extend_from_slice(&[side, side, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes()); // colour planes
        out.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(offset as u32).to_le_bytes());
        offset += data.len();
    }
    for (_, data) in images {
        out.extend_from_slice(&data);
    }
    Ok(out)
}

/// One `.ico` image as a 32-bit BMP without the file header: a BITMAPINFOHEADER with the height
/// doubled, BGRA rows bottom-up, then the 1-bit transparency mask (1 = transparent).
fn dib(size: u32) -> Vec<u8> {
    let pixels = rgba(size);
    let mask_row = size.div_ceil(32) as usize * 4;
    let image_len = (size * size * 4) as usize + mask_row * size as usize;
    let mut out = Vec::with_capacity(40 + image_len);
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(size as i32).to_le_bytes());
    out.extend_from_slice(&((size * 2) as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    out.extend_from_slice(&(image_len as u32).to_le_bytes());
    out.extend_from_slice(&[0; 16]); // resolution and palette: unused
    for y in (0..size).rev() {
        for x in 0..size {
            let i = ((y * size + x) * 4) as usize;
            out.extend_from_slice(&[pixels[i + 2], pixels[i + 1], pixels[i], pixels[i + 3]]);
        }
    }
    for y in (0..size).rev() {
        let mut row = vec![0u8; mask_row];
        for x in 0..size {
            if pixels[((y * size + x) * 4 + 3) as usize] == 0 {
                row[(x / 8) as usize] |= 0x80 >> (x % 8);
            }
        }
        out.extend_from_slice(&row);
    }
    out
}

/// Writes the `.ico` to the path named by the first argument after the program name
/// (`rusty-shot --write-ico <path.ico>`, for the Windows installer).
pub fn run_ico(mut args: impl Iterator<Item = std::ffi::OsString>) -> Result<(), String> {
    let path = args
        .nth(1)
        .ok_or("usage: rusty-shot --write-ico <path.ico>")?;
    let path = Path::new(&path);
    std::fs::write(path, ico()?).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iconset_lists_every_size_iconutil_expects() {
        let files = iconset_files();
        assert_eq!(files.len(), 10);
        assert_eq!(files[0], ("icon_16x16.png".to_string(), 16));
        assert_eq!(files[1], ("icon_16x16@2x.png".to_string(), 32));
        assert_eq!(files[9], ("icon_512x512@2x.png".to_string(), 1024));
    }

    #[test]
    fn writes_every_iconset_size() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("AppIcon.iconset");
        write_iconset(&dir).unwrap();
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names.len(), 10);
        assert!(names.contains(&"icon_16x16.png".to_string()));
        assert!(names.contains(&"icon_512x512@2x.png".to_string()));
        let big = image::open(dir.join("icon_512x512@2x.png")).unwrap();
        assert_eq!((big.width(), big.height()), (1024, 1024));
    }

    #[test]
    fn iconset_takes_its_folder_from_the_arguments() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("From args.iconset");
        let args = ["iconset".into(), dir.clone().into_os_string()];
        run_iconset(args.into_iter()).unwrap();
        assert!(dir.join("icon_32x32@2x.png").is_file());
        let err = run_iconset(["iconset".into()].into_iter()).unwrap_err();
        assert!(err.starts_with("usage:"), "{err}");
    }

    #[test]
    fn iconset_reports_an_unwritable_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("not-a-folder");
        std::fs::write(&file, b"x").unwrap();
        let err = write_iconset(&file.join("AppIcon.iconset")).unwrap_err();
        assert!(err.contains("not-a-folder"), "{err}");
    }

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

    fn u16_at(b: &[u8], i: usize) -> u16 {
        u16::from_le_bytes([b[i], b[i + 1]])
    }

    fn u32_at(b: &[u8], i: usize) -> u32 {
        u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
    }

    #[test]
    fn ico_has_a_directory_entry_for_every_size() {
        let bytes = ico().unwrap();
        assert_eq!(u16_at(&bytes, 0), 0);
        assert_eq!(u16_at(&bytes, 2), 1);
        assert_eq!(u16_at(&bytes, 4) as usize, ICO_SIZES.len());
        let mut end = 6 + 16 * ICO_SIZES.len();
        for (n, size) in ICO_SIZES.iter().enumerate() {
            let entry = 6 + 16 * n;
            let side = if *size == 256 { 0 } else { *size as u8 };
            assert_eq!(bytes[entry], side);
            assert_eq!(bytes[entry + 1], side);
            assert_eq!(u16_at(&bytes, entry + 6), 32);
            let len = u32_at(&bytes, entry + 8) as usize;
            let offset = u32_at(&bytes, entry + 12) as usize;
            assert_eq!(offset, end, "images follow each other");
            end = offset + len;
        }
        assert_eq!(end, bytes.len());
    }

    #[test]
    fn ico_images_are_bmp_and_a_256_png() {
        let bytes = ico().unwrap();
        let image = |n: usize| {
            let entry = 6 + 16 * n;
            let offset = u32_at(&bytes, entry + 12) as usize;
            &bytes[offset..offset + u32_at(&bytes, entry + 8) as usize]
        };
        // 32 x 32: header, height doubled, BGRA pixels and a 4-byte-per-row mask.
        let small = image(2);
        assert_eq!(u32_at(small, 0), 40);
        assert_eq!(u32_at(small, 4), 32);
        assert_eq!(u32_at(small, 8), 64);
        assert_eq!(small.len(), 40 + 32 * 32 * 4 + 4 * 32);
        // Same pixels as rgba(32), stored bottom-up in BGRA order, transparent ones masked.
        let px = rgba(32);
        let mask = &small[40 + 32 * 32 * 4..];
        for (y, x) in [(0u32, 0u32), (16, 16), (31, 5)] {
            let src = ((y * 32 + x) * 4) as usize;
            let dst = 40 + (((31 - y) * 32 + x) * 4) as usize;
            let want = [px[src + 2], px[src + 1], px[src], px[src + 3]];
            assert_eq!(&small[dst..dst + 4], &want);
            let masked = mask[((31 - y) * 4 + x / 8) as usize] & (0x80 >> (x % 8)) != 0;
            assert_eq!(masked, px[src + 3] == 0);
        }
        assert!(image(ICO_SIZES.len() - 1).starts_with(b"\x89PNG\r\n\x1a\n"));
    }

    #[test]
    fn ico_takes_its_path_from_the_arguments() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("rusty-shot.ico");
        let args = ["ico".into(), path.clone().into_os_string()];
        run_ico(args.into_iter()).unwrap();
        assert_eq!(&std::fs::read(&path).unwrap()[..4], &[0, 0, 1, 0]);
        let err = run_ico(["ico".into()].into_iter()).unwrap_err();
        assert!(err.starts_with("usage:"), "{err}");
        let missing = tmp.path().join("no-such-folder").join("x.ico");
        let err = run_ico(["ico".into(), missing.into_os_string()].into_iter()).unwrap_err();
        assert!(err.contains("no-such-folder"), "{err}");
    }
}
