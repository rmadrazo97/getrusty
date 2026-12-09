//! One long-lived clipboard, kept for the life of the process so Linux clipboard contents
//! survive while the app runs.

use image::RgbaImage;
use std::borrow::Cow;

#[derive(Default)]
pub struct Clipboard {
    inner: Option<arboard::Clipboard>,
}

impl Clipboard {
    pub fn copy_image(&mut self, img: &RgbaImage) -> Result<(), String> {
        if self.inner.is_none() {
            self.inner = Some(arboard::Clipboard::new().map_err(|e| e.to_string())?);
        }
        let clipboard = self.inner.as_mut().expect("set above");
        clipboard
            .set_image(arboard::ImageData {
                width: img.width() as usize,
                height: img.height() as usize,
                bytes: Cow::Borrowed(img.as_raw()),
            })
            .map_err(|e| e.to_string())
    }
}
