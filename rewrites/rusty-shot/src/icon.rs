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
/// package time (`cargo run --example iconset -- <dir>.iconset`).
pub fn write_iconset(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for (name, size) in iconset_files() {
        let png = png(size)?;
        std::fs::write(dir.join(&name), png).map_err(|e| format!("{name}: {e}"))?;
    }
    Ok(())
}

/// The `iconset` example's entry point: `cargo run --example iconset -- <dir>.iconset`.
pub fn iconset_main() -> Result<(), String> {
    run_iconset(std::env::args_os())
}

/// Writes the iconset into the folder named by the first argument after the program name.
pub fn run_iconset(mut args: impl Iterator<Item = std::ffi::OsString>) -> Result<(), String> {
    let dir = args.nth(1).ok_or("usage: iconset <dir>.iconset")?;
    write_iconset(Path::new(&dir))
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
}
