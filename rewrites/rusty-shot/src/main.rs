// Release builds on Windows use the windows subsystem, so no console window opens.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() -> eframe::Result {
    rusty_shot::app::run()
}

#[cfg(test)]
mod tests {
    #[test]
    fn binary_links_the_app_under_its_approved_name() {
        assert_eq!(rusty_shot::messages::APP_NAME, "Rusty Shot");
        assert!(!rusty_shot::version().is_empty());
    }
}
