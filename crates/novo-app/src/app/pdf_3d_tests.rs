//! The 3D picture page of the PDF: the option in the dialog, the page it
//! adds, what it holds, and the export that goes on without a picture.

use super::view3d_tests::drive_with_cabinet;
use crate::settings::PdfChoice;

/// Machines without any graphics adapter cannot render: those tests pass
/// with a note, like `novo-view3d/tests/gpu.rs`.
fn no_adapter() -> bool {
    let none = !novo_view3d::render::picture::available();
    if none {
        println!("no adapter, skipped");
    }
    none
}

fn pdf_dir(d: &mut super::gate1_tests::Drive, dir: &std::path::Path) {
    d.app.wb.pdf_dir = Some(dir.to_owned());
}

fn last_page_images(bytes: &[u8]) -> (u32, Vec<(i64, i64)>) {
    let pdf = lopdf::Document::load_mem(bytes).unwrap();
    let last = *pdf.get_pages().keys().last().unwrap();
    let images = pdf.get_page_images(pdf.get_pages()[&last]).unwrap();
    (last, images.iter().map(|i| (i.width, i.height)).collect())
}

#[test]
fn the_choice_adds_one_picture_page_of_the_cabinet() {
    if no_adapter() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    pdf_dir(&mut d, dir.path());
    assert!(!PdfChoice::default().cabinet_picture, "off by default");
    let plain = d
        .app
        .export_pdf_with_choice(&PdfChoice::default())
        .expect("exports");
    let plain_bytes = std::fs::read(&plain).unwrap();
    let (n, images) = last_page_images(&plain_bytes);
    assert!(images.is_empty(), "no picture unless asked for");

    let choice = PdfChoice {
        cabinet_picture: true,
        ..Default::default()
    };
    let path = d.app.export_pdf_with_choice(&choice).expect("exports");
    let bytes = std::fs::read(&path).unwrap();
    // NOVO_PDF3D_OUT=<file> keeps the PDF, for screenshots.
    if let Some(out) = std::env::var_os("NOVO_PDF3D_OUT") {
        std::fs::write(out, &bytes).unwrap();
    }
    let pdf = lopdf::Document::load_mem(&bytes).unwrap();
    let (pages, _) = last_page_images(&bytes);
    // The checks page, if there is one, comes after the picture.
    assert!(pages > n);
    let picture_page = (1..=pages)
        .find(|p| !pdf.get_page_images(pdf.get_pages()[p]).unwrap().is_empty())
        .expect("one page holds the picture");
    let text = pdf.extract_text(&[picture_page]).unwrap();
    assert!(text.contains("3D view +CAB"), "{text}");
    assert!(text.contains(novo_pdf::RENDER_NOTE), "{text}");
    assert!(text.contains("2 devices"), "{text}");
    let on_page = pdf.get_page_images(pdf.get_pages()[&picture_page]).unwrap();
    assert_eq!(on_page.len(), 1);
    assert_eq!(on_page[0].width, 2400);
}

#[test]
fn the_picture_is_not_a_blank_render_and_is_the_same_until_something_changes() {
    if no_adapter() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let a = d.app.cabinet_picture_for_pdf().expect("a picture");
    // Not one flat colour: the cabinet is drawn.
    let first = &a.rgb[..3];
    assert!(
        a.rgb.as_chunks::<3>().0.iter().any(|p| p != first),
        "the picture is not a single colour"
    );
    let b = d.app.cabinet_picture_for_pdf().expect("a picture");
    assert_eq!(a, b, "reused until the project or camera changes");
    let aspect = a.width as f32 / a.height as f32;
    assert!(
        (aspect - novo_pdf::picture_aspect()).abs() < 0.01,
        "at the page's aspect, got {aspect}"
    );
}

#[test]
fn a_project_without_a_cabinet_exports_without_the_page_and_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = super::gate1_tests::Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, crate::actions::Action::NewProject);
    d.frame();
    novo_tests::motor_starter(d.app.backend.document_mut().unwrap()).expect("fixture builds");
    assert!(d.app.save_to(&dir.path().join("Plant.novo")));
    pdf_dir(&mut d, dir.path());
    let choice = PdfChoice {
        cabinet_picture: true,
        ..Default::default()
    };
    let plain = d.app.export_pdf_with_choice(&PdfChoice::default()).unwrap();
    let with = d
        .app
        .export_pdf_with_choice(&choice)
        .expect("still exports");
    assert_eq!(
        lopdf::Document::load_mem(&std::fs::read(plain).unwrap())
            .unwrap()
            .get_pages()
            .len(),
        lopdf::Document::load_mem(&std::fs::read(with).unwrap())
            .unwrap()
            .get_pages()
            .len()
    );
}

#[test]
fn the_left_out_flag_goes_with_the_option_and_with_a_good_picture() {
    let dir = tempfile::tempdir().unwrap();
    // No cabinet: the option raises the flag, switching it off clears it.
    let mut d = super::gate1_tests::Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, crate::actions::Action::NewProject);
    d.frame();
    novo_tests::motor_starter(d.app.backend.document_mut().unwrap()).expect("fixture builds");
    pdf_dir(&mut d, dir.path());
    let on = PdfChoice {
        cabinet_picture: true,
        ..Default::default()
    };
    d.app.export_pdf_with_choice(&on).expect("still exports");
    assert_eq!(
        d.app.job_flags().len(),
        1,
        "the picture left out is flagged"
    );
    d.app
        .export_pdf_with_choice(&PdfChoice::default())
        .expect("exports");
    assert!(d.app.job_flags().is_empty(), "off clears the flag");

    // A cabinet: a flag still up is cleared by a good picture, also from the cache.
    if no_adapter() {
        return;
    }
    let mut d = drive_with_cabinet(dir.path());
    d.app.job_fail(
        super::pdf_3d::JOB,
        "3D picture left out",
        super::Level::Warning,
        "x",
    );
    assert_eq!(d.app.job_flags().len(), 1);
    assert!(d.app.cabinet_picture_for_pdf().is_some());
    assert!(d.app.job_flags().is_empty(), "a made picture clears it");
    d.app.job_fail(
        super::pdf_3d::JOB,
        "3D picture left out",
        super::Level::Warning,
        "x",
    );
    assert!(d.app.cabinet_picture_for_pdf().is_some(), "from the cache");
    assert!(
        d.app.job_flags().is_empty(),
        "a cached picture clears it too"
    );
}

#[test]
fn the_print_preview_shows_the_picture_page_with_its_image() {
    if no_adapter() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    pdf_dir(&mut d, dir.path());
    d.app.wb.queued.push("export.print_preview");
    d.frame();
    d.frame();
    let (_, sheets) = d.app.print_preview_counts().expect("the preview is open");
    assert_eq!(
        d.app.print_preview_picture(),
        Some((String::new(), false, None)),
        "no picture page until it is ticked"
    );
    d.app.print_preview_set_picture(true);
    let (_, with) = d.app.print_preview_counts().unwrap();
    assert_eq!(with, sheets + 1, "one more sheet");
    let (name, has_box, small) = d.app.print_preview_picture().unwrap();
    assert_eq!(name, "3D");
    assert!(has_box);
    let [w, h] = small.expect("the picture is kept for the screen");
    assert!(w <= 1200 && w > 0 && h > 0, "{w}x{h}");
    // Showing the window makes the texture the paper and thumbnail paint.
    d.frame();
    d.frame();
    assert!(d.app.print_preview_picture_shown());
    // Clearing it takes the page and the image away.
    d.app.print_preview_set_picture(false);
    assert_eq!(d.app.print_preview_counts().unwrap().1, sheets);
    assert_eq!(
        d.app.print_preview_picture(),
        Some((String::new(), false, None))
    );
}
