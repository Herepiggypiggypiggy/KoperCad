//! A picture on a page: a photo of a machine, a logo. The file (PNG or JPEG) is kept as it is in
//! the project; its pixels are read when it is shown, printed or exported.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use crate::geom::Aabb;

/// The most pixels along one side of a picture that is read.
pub const MOST_SIDE: u32 = 8192;

/// A picture and where it is, upright.
#[derive(Clone, Debug, PartialEq)]
pub struct Photo {
    pub area: Aabb,
    /// The file as base64.
    data: Arc<str>,
    /// Names the file: the same for the same picture in two places.
    pub key: u64,
}

/// The pixels of a picture, row by row from the top, four bytes each (red, green, blue, opacity).
#[derive(Clone, Debug, PartialEq)]
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Photo {
    pub fn new(area: Aabb, data: &str) -> Self {
        let mut hasher = DefaultHasher::new();
        data.hash(&mut hasher);
        Photo {
            area,
            data: data.into(),
            key: hasher.finish(),
        }
    }

    /// The file as base64.
    pub fn base64(&self) -> &str {
        &self.data
    }
}

#[cfg(feature = "model")]
mod read {
    use super::{MOST_SIDE, Photo, Pixels};
    use crate::Vec2;
    use crate::geom::Aabb;
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD;

    /// A file as the text that is kept in the project.
    pub fn to_base64(file: &[u8]) -> String {
        STANDARD.encode(file)
    }

    impl Photo {
        /// The file; `None` when the text is damaged.
        pub fn file(&self) -> Option<Vec<u8>> {
            STANDARD.decode(self.base64()).ok()
        }

        /// The picture as large as it can be in `room` in its own shape, in the middle; `None`
        /// when it cannot be read.
        pub fn fitted(room: Aabb, data: &str) -> Option<Photo> {
            let photo = Photo::new(room, data);
            let reader = image::ImageReader::new(std::io::Cursor::new(photo.file()?));
            let (w, h) = reader.with_guessed_format().ok()?.into_dimensions().ok()?;
            let shape = Vec2::new(w.max(1) as f32, h.max(1) as f32);
            let size = shape * (room.size() / shape).min_element();
            let min = room.center() - size * 0.5;
            Some(Photo {
                area: Aabb::new(min, min + size),
                ..photo
            })
        }

        /// The pixels; `None` when the file is damaged, of another kind or far too large.
        pub fn pixels(&self) -> Option<Pixels> {
            let file = self.file()?;
            let mut reader = image::ImageReader::new(std::io::Cursor::new(file))
                .with_guessed_format()
                .ok()?;
            let mut limits = image::Limits::default();
            limits.max_image_width = Some(MOST_SIDE);
            limits.max_image_height = Some(MOST_SIDE);
            reader.limits(limits);
            let picture = reader.decode().ok()?.into_rgba8();
            Some(Pixels {
                width: picture.width(),
                height: picture.height(),
                rgba: picture.into_raw(),
            })
        }
    }

    impl Pixels {
        /// Red, green and blue on white paper.
        pub fn on_white(&self) -> Vec<u8> {
            let mut out = Vec::with_capacity(self.rgba.len() / 4 * 3);
            for px in self.rgba.chunks_exact(4) {
                let a = u32::from(px[3]);
                for c in &px[..3] {
                    out.push(((u32::from(*c) * a + 255 * (255 - a) + 127) / 255) as u8);
                }
            }
            out
        }
    }
}

#[cfg(feature = "model")]
pub use read::to_base64;

#[cfg(all(test, feature = "model"))]
mod tests {
    use super::*;
    use crate::Vec2;

    fn png() -> Vec<u8> {
        let mut file = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_fn(4, 2, |x, _| {
            image::Rgba([200, 0, 0, if x < 2 { 255 } else { 0 }])
        })
        .write_to(&mut file, image::ImageFormat::Png)
        .unwrap();
        file.into_inner()
    }

    #[test]
    fn a_picture_comes_back_from_its_text_and_clear_parts_are_white_on_paper() {
        let area = Aabb::new(Vec2::ZERO, Vec2::new(40.0, 20.0));
        let photo = Photo::new(area, &to_base64(&png()));
        assert_eq!(photo.file().unwrap(), png());
        let pixels = photo.pixels().unwrap();
        assert_eq!((pixels.width, pixels.height), (4, 2));
        let paper = pixels.on_white();
        assert_eq!(&paper[..3], &[200, 0, 0]);
        assert_eq!(&paper[9..12], &[255, 255, 255]);
        assert_eq!(photo.key, Photo::new(Aabb::EMPTY, photo.base64()).key);
    }

    #[test]
    fn a_logo_keeps_its_shape_in_the_middle_of_its_room() {
        let room = Aabb::new(Vec2::new(10.0, 10.0), Vec2::new(30.0, 30.0));
        let logo = Photo::fitted(room, &to_base64(&png())).unwrap();
        assert_eq!(logo.area.min, Vec2::new(10.0, 15.0));
        assert_eq!(logo.area.max, Vec2::new(30.0, 25.0));
        assert!(Photo::fitted(room, "bm8=").is_none());
    }

    #[test]
    fn damaged_text_shows_nothing() {
        for bad in ["", "no base64!", "bm8gcGljdHVyZQ=="] {
            assert!(Photo::new(Aabb::EMPTY, bad).pixels().is_none(), "{bad}");
        }
    }
}
