// Release builds on Windows use the windows subsystem, so no console window opens.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() -> eframe::Result {
    esa::app::run()
}

#[cfg(test)]
mod tests {
    #[test]
    fn binary_links_the_app_under_its_approved_name() {
        assert_eq!(
            esa::messages::APP_NAME,
            "Explain and Send Screenshots alternative"
        );
        assert!(!esa::version().is_empty());
    }
}
