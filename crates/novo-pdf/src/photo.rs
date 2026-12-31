//! The pictures on a page in the PDF: a JPEG photo goes in as it is, anything else as pixels on
//! white paper.

use std::io::Write as _;

use novo_canvas::Photo;
use pdf_writer::{Filter, Finish, Pdf, Ref};

/// One picture as the PDF holds it.
pub(crate) struct PdfPhoto {
    width: i32,
    height: i32,
    filter: Filter,
    data: Vec<u8>,
}

/// The name a page uses for the picture with this key.
pub(crate) fn name(key: u64) -> String {
    format!("Photo{key:016x}")
}

/// Whether a JPEG file has the three colours every reader shows as they are (one for grey and
/// four for print would each need their own handling).
fn is_plain_jpeg(file: &[u8]) -> bool {
    if !file.starts_with(&[0xff, 0xd8]) {
        return false;
    }
    let mut at = 2;
    // The parts before the picture, up to the one that says how it is built.
    while let Some(&[0xff, kind, high, low]) = file.get(at..at + 4) {
        let built = matches!(kind, 0xc0..=0xc2);
        if built {
            return file.get(at + 9) == Some(&3);
        }
        at += 2 + usize::from(u16::from_be_bytes([high, low]));
    }
    false
}

impl PdfPhoto {
    /// `None` when the picture cannot be read.
    pub(crate) fn read(photo: &Photo) -> Option<Self> {
        let pixels = photo.pixels()?;
        let (width, height) = (pixels.width as i32, pixels.height as i32);
        let file = photo.file()?;
        if is_plain_jpeg(&file) {
            return Some(PdfPhoto {
                width,
                height,
                filter: Filter::DctDecode,
                data: file,
            });
        }
        let mut packed =
            flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        packed.write_all(&pixels.on_white()).ok()?;
        Some(PdfPhoto {
            width,
            height,
            filter: Filter::FlateDecode,
            data: packed.finish().ok()?,
        })
    }

    pub(crate) fn write(&self, pdf: &mut Pdf, id: Ref) {
        let mut image = pdf.image_xobject(id, &self.data);
        image.filter(self.filter);
        image.width(self.width);
        image.height(self.height);
        image.color_space().device_rgb();
        image.bits_per_component(8);
        image.finish();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_canvas::{Aabb, Vec2, photo::to_base64};

    // The start of a JPEG file of one pixel, in colour and in grey.
    const COLOUR: &[u8] = &[
        0xff, 0xd8, 0xff, 0xe0, 0, 4, 1, 2, 0xff, 0xc0, 0, 17, 8, 0, 1, 0, 1, 3, 0, 0,
    ];
    const GREY: &[u8] = &[0xff, 0xd8, 0xff, 0xc0, 0, 11, 8, 0, 1, 0, 1, 1, 0, 0];

    #[test]
    fn only_a_jpeg_in_colour_goes_in_as_it_is() {
        assert!(is_plain_jpeg(COLOUR));
        assert!(!is_plain_jpeg(GREY));
        assert!(!is_plain_jpeg(b"\x89PNG"));
        assert!(!is_plain_jpeg(&COLOUR[..9]));
    }

    #[test]
    fn a_damaged_picture_is_left_out() {
        let area = Aabb::new(Vec2::ZERO, Vec2::new(10.0, 10.0));
        assert!(PdfPhoto::read(&Photo::new(area, &to_base64(COLOUR))).is_none());
    }
}
