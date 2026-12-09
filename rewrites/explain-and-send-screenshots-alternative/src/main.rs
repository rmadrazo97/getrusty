// Release builds on Windows use the windows subsystem, so no console window opens.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() -> eframe::Result {
    esa::app::run()
}
