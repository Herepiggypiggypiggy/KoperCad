//! The 3D picture page: one rendered image of the cabinet, set on a page of
//! its own after the drawing (and before the checks), with a title and a few
//! caption lines. The image is a render of the 3D view, not a drawing: the
//! page says so in its last line, and sizes stay in the drawing and the
//! cabinet layout.

use crate::{APPENDIX_LEADING_MM, APPENDIX_MARGIN_MM, APPENDIX_TEXT_MM, DrawOp, PdfError};
use novo_canvas::{Anchor, Color, Label, Primitive, Shape, Stroke, Vec2};
use std::io::Write;

/// Page of the picture: A4 landscape, mm.
pub const PICTURE_PAGE_MM: (f32, f32) = (297.0, 210.0);

/// The line every picture page ends with.
pub const RENDER_NOTE: &str = "Rendered picture of the 3D view, not to scale.";

/// Room for the title above the picture, mm.
const TITLE_BAND_MM: f32 = 15.0;
/// Room for the caption under it, mm (three lines and the note).
const CAPTION_BAND_MM: f32 = 24.0;

/// The box the image is fitted into: x, y, width, height in mm.
fn frame_mm() -> (f32, f32, f32, f32) {
    let (pw, ph) = PICTURE_PAGE_MM;
    let (bx, by) = (APPENDIX_MARGIN_MM, TITLE_BAND_MM + APPENDIX_MARGIN_MM / 2.0);
    (
        bx,
        by,
        pw - 2.0 * APPENDIX_MARGIN_MM,
        ph - by - CAPTION_BAND_MM - APPENDIX_MARGIN_MM / 2.0,
    )
}

/// Width over height of the image box: a picture rendered at this aspect
/// fills the page.
pub fn picture_aspect() -> f32 {
    let (_, _, w, h) = frame_mm();
    w / h
}

/// A colour key printed under the picture: a bar of colours from `low` to
/// `high`, with what the colours stand for above it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColourKey {
    /// Colours from the low end to the high end.
    pub colours: Vec<[u8; 3]>,
    /// What the colours mean (`Device colour: air temperature (estimate)`).
    pub label: String,
    pub low: String,
    pub high: String,
}

/// Width and height of the key's bar, mm.
const KEY_BAR_MM: (f32, f32) = (80.0, 4.0);

/// A rendered picture and the words printed with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CabinetPicture {
    pub width: u32,
    pub height: u32,
    /// Tightly packed RGB8 rows, top row first.
    pub rgb: Vec<u8>,
    /// The page label (`3D`, `3D door open`).
    pub name: String,
    /// The page's heading and its bookmark (`3D view =A1+CAB`).
    pub title: String,
    /// What the picture shows: the view, the enclosure, what is drawn.
    pub caption: Vec<String>,
    /// A colour key, for a picture whose colours carry a value.
    pub key: Option<ColourKey>,
}

impl CabinetPicture {
    /// From RGBA8 pixels (the renderer's output), laid over white.
    pub fn from_rgba(
        width: u32,
        height: u32,
        rgba: &[u8],
        title: impl Into<String>,
        caption: Vec<String>,
    ) -> Result<Self, PdfError> {
        if width == 0 || height == 0 || rgba.len() != width as usize * height as usize * 4 {
            return Err(PdfError::BadPicture);
        }
        let mut rgb = Vec::with_capacity(rgba.len() / 4 * 3);
        for px in rgba.as_chunks::<4>().0 {
            let a = u32::from(px[3]);
            for c in &px[..3] {
                // Over white: c*a + 255*(1-a).
                rgb.push(((u32::from(*c) * a + 255 * (255 - a) + 127) / 255) as u8);
            }
        }
        Ok(Self {
            width,
            height,
            rgb,
            name: "3D".into(),
            title: title.into(),
            caption,
            key: None,
        })
    }

    /// The picture with a colour key under it.
    pub fn with_key(mut self, key: ColourKey) -> Self {
        self.key = Some(key);
        self
    }

    /// The same picture under another page label.
    pub fn named(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    pub(crate) fn check(&self) -> Result<(), PdfError> {
        if self.width == 0
            || self.height == 0
            || self.rgb.len() != self.width as usize * self.height as usize * 3
        {
            return Err(PdfError::BadPicture);
        }
        Ok(())
    }

    /// The image compressed for the PDF (zlib, fixed level: the same picture
    /// always gives the same bytes).
    pub(crate) fn compressed(&self) -> Vec<u8> {
        let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(6));
        // Writing to a Vec cannot fail.
        let _ = enc.write_all(&self.rgb);
        enc.finish().unwrap_or_default()
    }

    /// Where the image sits on the page (x, y, width, height, mm): as large
    /// as the picture's shape allows between the title and the caption,
    /// centred.
    pub fn image_box(&self) -> (f32, f32, f32, f32) {
        let (bx, by, bw, bh) = frame_mm();
        let ratio = self.width as f32 / self.height as f32;
        let (w, h) = if bw / bh > ratio {
            (bh * ratio, bh)
        } else {
            (bw, bw / ratio)
        };
        (bx + (bw - w) / 2.0, by + (bh - h) / 2.0, w, h)
    }

    /// The text and the frame round the image, as ordinary sheet ops (the
    /// print preview shows them too).
    pub(crate) fn ops(&self) -> Vec<DrawOp> {
        let (x, y, w, h) = self.image_box();
        let label = |pos: Vec2, text: &str, height: f32, bold: bool| {
            DrawOp::Label(Label {
                pos,
                text: text.to_owned(),
                height,
                color: Color::BLACK,
                anchor: Anchor::TopLeft,
                rotation: 0.0,
                keep_color: false,
                note: false,
                bold,
                priority: Default::default(),
                inside: false,
                fit_width: None,
                row_height: None,
                names_part: false,
                alt: None,
            })
        };
        let label_at = |pos: Vec2, text: &str, height: f32, anchor: Anchor| {
            DrawOp::Label(Label {
                pos,
                text: text.to_owned(),
                height,
                color: Color::BLACK,
                anchor,
                rotation: 0.0,
                keep_color: false,
                note: false,
                bold: false,
                priority: Default::default(),
                inside: false,
                fit_width: None,
                row_height: None,
                names_part: false,
                alt: None,
            })
        };
        let mut ops = vec![
            label(
                Vec2::new(APPENDIX_MARGIN_MM, APPENDIX_MARGIN_MM - 4.0),
                &self.title,
                5.0,
                true,
            ),
            DrawOp::Primitive(Primitive::stroked(
                Shape::rect(Vec2::new(x, y), Vec2::new(x + w, y + h)),
                Stroke::world(0.25, Color::rgb(130, 130, 130)),
            )),
        ];
        if let Some(key) = &self.key
            && !key.colours.is_empty()
        {
            let right = x + w;
            let left = right - KEY_BAR_MM.0;
            let top = y + h + 9.0;
            let step = KEY_BAR_MM.0 / key.colours.len() as f32;
            ops.push(label_at(
                Vec2::new(left, y + h + 4.0),
                &key.label,
                APPENDIX_TEXT_MM,
                Anchor::TopLeft,
            ));
            for (n, c) in key.colours.iter().enumerate() {
                let x0 = left + step * n as f32;
                ops.push(DrawOp::Primitive(Primitive::filled(
                    Shape::rect(
                        Vec2::new(x0, top),
                        // A hair over the next strip: no white seams.
                        Vec2::new(x0 + step + 0.05, top + KEY_BAR_MM.1),
                    ),
                    Color::rgb(c[0], c[1], c[2]),
                )));
            }
            let below = top + KEY_BAR_MM.1 + 1.0;
            ops.push(label_at(
                Vec2::new(left, below),
                &key.low,
                APPENDIX_TEXT_MM,
                Anchor::TopLeft,
            ));
            ops.push(label_at(
                Vec2::new(right, below),
                &key.high,
                APPENDIX_TEXT_MM,
                Anchor::TopRight,
            ));
        }
        let mut at = y + h + 4.0;
        for line in self
            .caption
            .iter()
            .chain(std::iter::once(&RENDER_NOTE.to_owned()))
        {
            ops.push(label(
                Vec2::new(APPENDIX_MARGIN_MM, at),
                line,
                APPENDIX_TEXT_MM,
                false,
            ));
            at += APPENDIX_LEADING_MM;
        }
        ops
    }
}
