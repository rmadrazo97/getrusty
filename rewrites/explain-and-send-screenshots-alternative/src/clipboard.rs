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
            .set_image(image_data(img))
            .map_err(|e| e.to_string())
    }
}

/// The clipboard form of an RGBA image, borrowing its pixels.
fn image_data(img: &RgbaImage) -> arboard::ImageData<'_> {
    arboard::ImageData {
        width: img.width() as usize,
        height: img.height() as usize,
        bytes: Cow::Borrowed(img.as_raw()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_data_keeps_size_and_rgba_pixels() {
        let img = RgbaImage::from_fn(3, 2, |x, y| image::Rgba([x as u8, y as u8, 7, 255]));
        let data = image_data(&img);
        assert_eq!((data.width, data.height), (3, 2));
        assert_eq!(data.bytes.len(), 3 * 2 * 4);
        assert_eq!(&data.bytes[4..8], &[1, 0, 7, 255]);
        assert_eq!(data.bytes.as_ref(), img.as_raw().as_slice());
    }
}
