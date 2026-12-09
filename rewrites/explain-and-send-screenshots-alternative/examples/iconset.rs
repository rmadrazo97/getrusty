//! Package-time helper: writes Rusty's icon as the PNG sizes of a macOS `.iconset` folder, for
//! `iconutil`. Usage: `cargo run --example iconset -- <dir>.iconset`.

fn main() -> Result<(), String> {
    let dir = std::env::args_os()
        .nth(1)
        .map(std::path::PathBuf::from)
        .ok_or("usage: iconset <dir>.iconset")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    for base in [16u32, 32, 128, 256, 512] {
        for (scale, suffix) in [(1, ""), (2, "@2x")] {
            let name = format!("icon_{base}x{base}{suffix}.png");
            let png = esa::icon::png(base * scale)?;
            std::fs::write(dir.join(&name), png).map_err(|e| format!("{name}: {e}"))?;
        }
    }
    Ok(())
}
