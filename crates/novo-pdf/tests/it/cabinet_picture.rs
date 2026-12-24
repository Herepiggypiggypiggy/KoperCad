//! The 3D picture page: an image page after the drawing, before the checks,
//! with a bookmark, caption and the render note; deterministic; refused when
//! the pixels do not match.

use lopdf::{Document as Pdf, Object};
use novo_core::Document;
use novo_pdf::print::{Orientation, PrintPaper, PrintScale, PrintSetup};
use novo_pdf::{
    Appendix, AppendixLine, CabinetPicture, PICTURE_PAGE_MM, PdfError, PdfOptions, RENDER_NOTE,
    export_pdf,
};
use novo_tests::motor_starter;

fn doc() -> Document {
    let mut doc = Document::default();
    motor_starter(&mut doc).expect("fixture builds");
    doc
}

/// A gradient with a red block at the top left, 40 x 20 px.
fn picture() -> CabinetPicture {
    let (w, h) = (40u32, 20u32);
    let mut rgba = Vec::new();
    for y in 0..h {
        for x in 0..w {
            if x < 8 && y < 8 {
                rgba.extend_from_slice(&[255, 0, 0, 255]);
            } else {
                rgba.extend_from_slice(&[(x * 6) as u8, (y * 12) as u8, 90, 255]);
            }
        }
    }
    CabinetPicture::from_rgba(
        w,
        h,
        &rgba,
        "3D view =A1+CAB",
        vec!["Isometric, enclosure +CAB".into()],
    )
    .expect("pixels match")
}

fn with_picture() -> PdfOptions {
    PdfOptions {
        cabinet_pictures: vec![picture()],
        ..PdfOptions::default()
    }
}

fn parse(bytes: &[u8]) -> Pdf {
    Pdf::load_mem(bytes).expect("the export parses as a PDF")
}

#[test]
fn the_picture_is_one_more_page_after_the_drawing() {
    let doc = doc();
    let plain = parse(&export_pdf(doc.project(), &PdfOptions::default()).unwrap());
    let pdf = parse(&export_pdf(doc.project(), &with_picture()).unwrap());
    let n = plain.get_pages().len() as u32;
    assert_eq!(pdf.get_pages().len() as u32, n + 1);
    let text = pdf.extract_text(&[n + 1]).expect("text");
    for want in ["3D view =A1+CAB", "Isometric, enclosure +CAB", RENDER_NOTE] {
        assert!(text.contains(want), "picture page lacks {want}: {text}");
    }
    // Drawing pages carry no image.
    let page = |k: u32| pdf.get_page_images(pdf.get_pages()[&k]).unwrap();
    assert!(page(1).is_empty());
    let images = page(n + 1);
    assert_eq!(images.len(), 1);
    assert_eq!((images[0].width, images[0].height), (40, 20));
}

#[test]
fn the_page_is_a4_landscape_and_the_image_keeps_its_shape() {
    let doc = doc();
    let bytes = export_pdf(doc.project(), &with_picture()).unwrap();
    let pdf = parse(&bytes);
    let last = *pdf.get_pages().keys().last().unwrap();
    let dict = pdf.get_dictionary(pdf.get_pages()[&last]).unwrap();
    let b = dict.get(b"MediaBox").unwrap().as_array().unwrap();
    let num = |i: usize| match &b[i] {
        Object::Real(r) => *r,
        Object::Integer(i) => *i as f32,
        o => panic!("{o:?}"),
    };
    assert!((num(2) * 25.4 / 72.0 - PICTURE_PAGE_MM.0).abs() < 0.1);
    assert!((num(3) * 25.4 / 72.0 - PICTURE_PAGE_MM.1).abs() < 0.1);
    let (_, _, w, h) = picture().image_box();
    assert!((w / h - 2.0).abs() < 1e-3, "40x20 stays 2:1, got {w}x{h}");
}

#[test]
fn the_pixels_survive_the_compression() {
    let doc = doc();
    let pdf = parse(&export_pdf(doc.project(), &with_picture()).unwrap());
    let last = *pdf.get_pages().keys().last().unwrap();
    let images = pdf.get_page_images(pdf.get_pages()[&last]).unwrap();
    // Raw samples are the zlib stream's content: RGB, top row first.
    let mut raw = Vec::new();
    std::io::Read::read_to_end(
        &mut flate2::read::ZlibDecoder::new(images[0].content),
        &mut raw,
    )
    .expect("a zlib stream");
    assert_eq!(raw, picture().rgb);
    assert_eq!(&raw[..3], &[255, 0, 0], "top left pixel is red");
}

#[test]
fn it_sits_before_the_checks_and_has_a_bookmark_and_label() {
    let doc = doc();
    let options = PdfOptions {
        appendix: Some(Appendix {
            title: "Design checks".into(),
            lines: vec![AppendixLine::plain("No problems")],
        }),
        ..with_picture()
    };
    let bytes = export_pdf(doc.project(), &options).unwrap();
    let pdf = parse(&bytes);
    let total = pdf.get_pages().len() as u32;
    assert!(
        pdf.extract_text(&[total - 1])
            .unwrap()
            .contains("3D view =A1+CAB")
    );
    assert!(pdf.extract_text(&[total]).unwrap().contains("No problems"));
    assert!(bytes.windows(15).any(|w| w == b"(3D view =A1+CA"));
}

#[test]
fn a_print_setup_places_the_picture_page_too() {
    let doc = doc();
    let options = PdfOptions {
        print: Some(PrintSetup {
            paper: PrintPaper::A3,
            orientation: Orientation::Landscape,
            scale: PrintScale::Fit,
            ..PrintSetup::default()
        }),
        ..with_picture()
    };
    let pdf = parse(&export_pdf(doc.project(), &options).unwrap());
    let last = *pdf.get_pages().keys().last().unwrap();
    assert_eq!(
        pdf.get_page_images(pdf.get_pages()[&last]).unwrap().len(),
        1
    );
}

#[test]
fn the_export_is_deterministic_and_a_missing_picture_changes_nothing() {
    let doc = doc();
    let a = export_pdf(doc.project(), &with_picture()).unwrap();
    assert_eq!(a, export_pdf(doc.project(), &with_picture()).unwrap());
    assert_eq!(
        export_pdf(doc.project(), &PdfOptions::default()).unwrap(),
        export_pdf(
            doc.project(),
            &PdfOptions {
                cabinet_pictures: vec![],
                ..PdfOptions::default()
            }
        )
        .unwrap()
    );
}

#[test]
fn pixels_that_do_not_match_the_size_are_refused() {
    assert!(matches!(
        CabinetPicture::from_rgba(4, 4, &[0; 10], "x", vec![]),
        Err(PdfError::BadPicture)
    ));
    assert!(matches!(
        CabinetPicture::from_rgba(0, 4, &[], "x", vec![]),
        Err(PdfError::BadPicture)
    ));
    let doc = doc();
    let mut bad = picture();
    bad.rgb.pop();
    let options = PdfOptions {
        cabinet_pictures: vec![bad],
        ..PdfOptions::default()
    };
    assert!(matches!(
        export_pdf(doc.project(), &options),
        Err(PdfError::BadPicture)
    ));
}

#[test]
fn transparent_pixels_print_on_white() {
    let p = CabinetPicture::from_rgba(1, 1, &[0, 0, 0, 0], "x", vec![]).unwrap();
    assert_eq!(p.rgb, vec![255, 255, 255]);
    let half = CabinetPicture::from_rgba(1, 1, &[0, 0, 0, 128], "x", vec![]).unwrap();
    assert!((i32::from(half.rgb[0]) - 127).abs() <= 1);
}

#[test]
fn two_pictures_are_two_pages_each_with_its_own_image_and_label() {
    let doc = doc();
    let plain = parse(&export_pdf(doc.project(), &PdfOptions::default()).unwrap());
    let n = plain.get_pages().len() as u32;
    let mut other = picture();
    other.rgb.iter_mut().for_each(|c| *c = 255 - *c);
    let options = PdfOptions {
        cabinet_pictures: vec![picture(), other.clone().named("3D door open")],
        ..PdfOptions::default()
    };
    let bytes = export_pdf(doc.project(), &options).unwrap();
    let pdf = parse(&bytes);
    assert_eq!(pdf.get_pages().len() as u32, n + 2);
    for (k, want) in [(n + 1, picture().rgb), (n + 2, other.rgb)] {
        let images = pdf.get_page_images(pdf.get_pages()[&k]).unwrap();
        assert_eq!(images.len(), 1, "page {k}");
        let mut raw = Vec::new();
        std::io::Read::read_to_end(
            &mut flate2::read::ZlibDecoder::new(images[0].content),
            &mut raw,
        )
        .unwrap();
        assert_eq!(raw, want, "page {k} holds its own picture");
    }
    assert!(bytes.windows(12).any(|w| w == b"3D door open"));
    assert_eq!(bytes, export_pdf(doc.project(), &options).unwrap());
}

#[test]
fn a_colour_key_is_printed_under_the_picture_with_its_words() {
    let doc = doc();
    let keyed = picture().with_key(novo_pdf::ColourKey {
        colours: vec![[0, 0, 255], [255, 0, 0]],
        label: "Device colour KEYLABEL".into(),
        low: "LOWEND".into(),
        high: "HIGHEND".into(),
    });
    let options = PdfOptions {
        cabinet_pictures: vec![keyed],
        ..PdfOptions::default()
    };
    let pdf = parse(&export_pdf(doc.project(), &options).unwrap());
    let last = *pdf.get_pages().keys().last().unwrap();
    let text = pdf.extract_text(&[last]).unwrap();
    for word in ["KEYLABEL", "LOWEND", "HIGHEND"] {
        assert!(text.contains(word), "{word} in {text}");
    }
    let plain = parse(&export_pdf(doc.project(), &with_picture()).unwrap());
    let l = *plain.get_pages().keys().last().unwrap();
    assert!(!plain.extract_text(&[l]).unwrap().contains("KEYLABEL"));
}
