//! Insert picture: the `draw.picture` command. Pick a PNG or JPEG file (a photo of the machine, a
//! logo), then two clicks on the page say where it goes and how large; it keeps its shape. The
//! picture is kept in the project itself, at most [`MOST_SIDE`] pixels wide or high, without what
//! a camera writes into a file (place, time). It moves, copies and deletes like a text, and comes
//! out in the PDF, on paper and in page pictures. DXF files leave it out.
//!
//! Where the user finds it: Draw > Arrange > Insert on the page..., or Ctrl+K "picture". Its size and
//! words: select it, then Draw > Arrange > Insert on the page.

use std::io::Cursor;
use std::path::Path;

use image::{DynamicImage, ImageDecoder as _, ImageFormat, ImageReader};
use novo_editor::PictureInHand;

use super::learn::files::FileWork;
use super::{Level, NovoApp};

/// The most pixels along one side: sharp over a third of an A3 sheet, and a small project file.
const MOST_SIDE: u32 = 1600;
/// A drawing kept without loss may be this large; above it, it is kept as a photo.
const MOST_PNG: usize = 700_000;
/// The largest side of a file that is opened at all.
const MOST_READ: u32 = 20_000;

/// Makes a file ready for the project; the reason when it cannot be used.
pub(super) fn prepare(file: &[u8]) -> Result<PictureInHand, String> {
    let broken = |e: image::ImageError| format!("the picture cannot be read ({e})");
    let mut reader = ImageReader::new(Cursor::new(file))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let format = reader
        .format()
        .filter(|f| matches!(f, ImageFormat::Png | ImageFormat::Jpeg))
        .ok_or("only PNG and JPEG pictures can be used")?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MOST_READ);
    limits.max_image_height = Some(MOST_READ);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(broken)?;
    let turned = decoder.orientation().map_err(broken)?;
    let mut picture = DynamicImage::from_decoder(decoder).map_err(broken)?;
    // A phone held upright writes the picture on its side and says so.
    picture.apply_orientation(turned);
    if picture.width().max(picture.height()) > MOST_SIDE {
        let filter = image::imageops::FilterType::Lanczos3;
        picture = picture.resize(MOST_SIDE, MOST_SIDE, filter);
    }
    let clear = picture.color().has_alpha();
    let mut kept = Vec::new();
    if format == ImageFormat::Png {
        picture
            .write_to(&mut Cursor::new(&mut kept), ImageFormat::Png)
            .map_err(broken)?;
    }
    if kept.is_empty() || (kept.len() > MOST_PNG && !clear) {
        kept.clear();
        let mut out = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut kept, 88);
        out.encode_image(&picture.to_rgb8()).map_err(broken)?;
    }
    Ok(PictureInHand {
        data: novo_canvas::photo::to_base64(&kept),
        aspect: f64::from(picture.width().max(1)) / f64::from(picture.height().max(1)),
    })
}

impl NovoApp {
    /// Asks for the file.
    pub(super) fn insert_picture(&mut self) {
        let dialog = crate::dialogs::FileDialog::new()
            .set_title("Insert picture")
            .add_filter("Pictures", &["png", "jpg", "jpeg"]);
        if let Some(path) = dialog.pick_file() {
            self.insert_picture_from(&path);
        }
    }

    /// Puts the picture at `path` in hand; the next two clicks place it.
    pub fn insert_picture_from(&mut self, path: &Path) -> bool {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let picture = std::fs::read(path)
            .map_err(|e| e.to_string())
            .and_then(|file| prepare(&file));
        let picture = match picture {
            Ok(picture) => picture,
            Err(why) => {
                self.refuse(Level::Error, format!("{name}: {why}"));
                return false;
            }
        };
        let Some(view) = self.canvas.schematic() else {
            self.message(Level::Info, "Open a page first");
            return false;
        };
        view.canvas.selection.clear();
        view.editor.begin_picture(picture);
        self.learn_file(FileWork::Read, "draw.picture");
        self.message(
            Level::Info,
            "Click where a corner of the picture goes, then where the opposite one goes",
        );
        true
    }
}

#[cfg(test)]
mod tests {
    use super::{MOST_SIDE, prepare};
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;
    use novo_canvas::{Aabb, Photo};
    use novo_core::Point;

    fn file(width: u32, height: u32, format: image::ImageFormat) -> Vec<u8> {
        let mut out = std::io::Cursor::new(Vec::new());
        image::RgbImage::from_fn(width, height, |x, y| {
            image::Rgb([(x % 256) as u8, (y % 256) as u8, 90])
        })
        .write_to(&mut out, format)
        .unwrap();
        out.into_inner()
    }

    #[test]
    fn a_large_photo_is_made_smaller_and_keeps_its_shape() {
        for format in [image::ImageFormat::Png, image::ImageFormat::Jpeg] {
            let ready = prepare(&file(3200, 1600, format)).unwrap();
            assert!((ready.aspect - 2.0).abs() < 1e-9);
            let pixels = Photo::new(Aabb::EMPTY, &ready.data).pixels().unwrap();
            assert_eq!((pixels.width, pixels.height), (MOST_SIDE, MOST_SIDE / 2));
        }
        assert!(prepare(b"GIF89a, not one of ours").is_err());
        assert!(prepare(b"").is_err());
    }

    #[test]
    fn two_clicks_place_the_picture_and_undo_takes_it_away() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        let path = dir.path().join("motor.png");
        std::fs::write(&path, file(200, 100, image::ImageFormat::Png)).unwrap();
        assert!(crate::app::workbench::app_runs("draw.picture"));
        assert!(d.app.insert_picture_from(&path));
        d.click(Point::new(80.0, 80.0));
        d.click(Point::new(120.0, 90.0));
        d.frame();
        let texts = |d: &Drive| -> Vec<novo_core::Text> {
            let project = d.app.backend.document().unwrap().project();
            project.texts().cloned().collect()
        };
        let made = texts(&d);
        assert_eq!(made.len(), 1);
        let shape = novo_canvas::model::page_shape(&made[0]).unwrap();
        assert_eq!(shape.to, [40.0, 20.0], "as wide as asked, in its own shape");
        let view = d.app.canvas.schematic_ref().unwrap();
        assert!(view.editor.drawing_shape().is_none(), "one for each file");
        d.app.run(&ctx, Action::Undo);
        d.frame();
        assert!(texts(&d).is_empty());
    }
}
