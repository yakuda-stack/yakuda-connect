use image::ImageFormat;
use std::io::Cursor;

const MAX_SIDE: u32 = 256;

pub fn shrink(data: &[u8]) -> Option<Vec<u8>> {
    let picture = image::load_from_memory(data).ok()?;
    if picture.width().max(picture.height()) <= MAX_SIDE {
        return None;
    }
    let mut small = Cursor::new(Vec::new());
    picture.thumbnail(MAX_SIDE, MAX_SIDE).write_to(&mut small, ImageFormat::Png).ok()?;
    Some(small.into_inner()).filter(|small| small.len() < data.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{DynamicImage, Rgb, RgbImage};

    fn picture(width: u32, height: u32) -> Vec<u8> {
        let noise = RgbImage::from_fn(width, height, |x, y| Rgb([(x * 7 + y * 13) as u8, (x * y) as u8, (x ^ y) as u8]));
        let mut data = Cursor::new(Vec::new());
        DynamicImage::from(noise).write_to(&mut data, ImageFormat::Png).unwrap_or_else(|err| panic!("{err}"));
        data.into_inner()
    }

    #[test]
    fn only_big_pictures_get_smaller() {
        let small = shrink(&picture(1200, 600)).and_then(|data| image::load_from_memory(&data).ok());
        assert_eq!(small.map(|small| (small.width(), small.height())), Some((256, 128)));
        assert!(shrink(&picture(128, 128)).is_none());
        assert!(shrink(b"<svg/>").is_none());
    }
}
