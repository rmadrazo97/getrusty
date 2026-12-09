//! Package-time helper: writes Rusty's icon as the PNG sizes of a macOS `.iconset` folder, for
//! `iconutil`. Usage: `cargo run --example iconset -- <dir>.iconset`.

use std::path::Path;

fn main() -> Result<(), String> {
    let dir = std::env::args_os()
        .nth(1)
        .map(std::path::PathBuf::from)
        .ok_or("usage: iconset <dir>.iconset")?;
    write_iconset(&dir)
}

/// Writes `icon_<n>x<n>[@2x].png` for the sizes `iconutil` expects into `dir`.
fn write_iconset(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    for base in [16u32, 32, 128, 256, 512] {
        for (scale, suffix) in [(1, ""), (2, "@2x")] {
            let name = format!("icon_{base}x{base}{suffix}.png");
            let png = esa::icon::png(base * scale)?;
            std::fs::write(dir.join(&name), png).map_err(|e| format!("{name}: {e}"))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
