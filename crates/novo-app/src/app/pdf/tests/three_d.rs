//! The 3D picture page of the PDF: the option in the dialog, the page it
//! adds, what it holds, and the export that goes on without a picture.

use crate::app::test_support::drive_with_cabinet;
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

fn pdf_dir(d: &mut crate::app::gate1_tests::Drive, dir: &std::path::Path) {
    d.app.wb.exports.pdf_dir = Some(dir.to_owned());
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
    let a = d
        .app
        .cabinet_pictures_for_pdf("workspace", false, false)
        .remove(0);
    // Not one flat colour: the cabinet is drawn.
    let first = &a.rgb[..3];
    assert!(
        a.rgb.as_chunks::<3>().0.iter().any(|p| p != first),
        "the picture is not a single colour"
    );
    let b = d
        .app
        .cabinet_pictures_for_pdf("workspace", false, false)
        .remove(0);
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
    let mut d = crate::app::gate1_tests::Drive::new(&dir.path().join("untitled"));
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
    let mut d = crate::app::gate1_tests::Drive::new(&dir.path().join("untitled"));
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
        crate::app::pdf::three_d::JOB,
        "3D picture left out",
        crate::app::Level::Warning,
        "x",
    );
    assert_eq!(d.app.job_flags().len(), 1);
    assert!(
        !d.app
            .cabinet_pictures_for_pdf("workspace", false, false)
            .is_empty()
    );
    assert!(d.app.job_flags().is_empty(), "a made picture clears it");
    d.app.job_fail(
        crate::app::pdf::three_d::JOB,
        "3D picture left out",
        crate::app::Level::Warning,
        "x",
    );
    assert!(
        !d.app
            .cabinet_pictures_for_pdf("workspace", false, false)
            .is_empty(),
        "from the cache"
    );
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
        Some((String::new(), false, Vec::new())),
        "no picture page until it is ticked"
    );
    d.app.print_preview_set_picture(true);
    let (_, with) = d.app.print_preview_counts().unwrap();
    assert_eq!(with, sheets + 1, "one more sheet");
    let (name, has_box, small) = d.app.print_preview_picture().unwrap();
    assert_eq!(small.len(), 1);
    assert_eq!(name, "3D");
    assert!(has_box);
    let [w, h] = small[0];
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
        Some((String::new(), false, Vec::new()))
    );
}

#[test]
fn the_view_and_the_open_door_make_different_pictures_on_their_own_pages() {
    if no_adapter() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let iso = d.app.cabinet_pictures_for_pdf("iso", false, false);
    let front = d.app.cabinet_pictures_for_pdf("front", false, false);
    assert_eq!((iso.len(), front.len()), (1, 1));
    assert_ne!(iso[0].rgb, front[0].rgb, "another view is another picture");
    assert!(
        front[0].caption[0].contains("Front"),
        "{:?}",
        front[0].caption
    );
    assert_eq!(front[0].name, "3D");

    let both = d.app.cabinet_pictures_for_pdf("front", true, false);
    assert_eq!(both.len(), 2, "the closed cabinet and the open door");
    assert_eq!(
        both[0].rgb, front[0].rgb,
        "the first page is the closed one"
    );
    assert_eq!(both[1].name, "3D door open");
    assert_ne!(both[1].rgb, both[0].rgb, "the door is drawn open");
    assert!(
        both[1].caption.iter().any(|l| l == "Door open 100 degrees"),
        "{:?}",
        both[1].caption
    );
    assert!(both[1].title.ends_with("door open"), "{}", both[1].title);
}

#[test]
fn the_choice_writes_both_pages_with_the_view_and_door_it_names() {
    if no_adapter() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    pdf_dir(&mut d, dir.path());
    assert_eq!(PdfChoice::default().picture_view, "workspace");
    let plain = d
        .app
        .export_pdf_with_choice(&PdfChoice::default())
        .expect("exports");
    let n = lopdf::Document::load_mem(&std::fs::read(plain).unwrap())
        .unwrap()
        .get_pages()
        .len();
    let choice = PdfChoice {
        cabinet_picture: true,
        picture_view: "top".into(),
        picture_door: true,
        ..Default::default()
    };
    let path = d.app.export_pdf_with_choice(&choice).expect("exports");
    let pdf = lopdf::Document::load_mem(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(pdf.get_pages().len(), n + 2, "two picture pages");
    let with_images = pdf
        .get_pages()
        .iter()
        .filter(|(_, id)| !pdf.get_page_images(**id).unwrap().is_empty())
        .count();
    assert_eq!(with_images, 2);
}

#[test]
fn a_heat_result_adds_a_tinted_page_with_its_colour_key_and_the_estimate_note() {
    if no_adapter() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    pdf_dir(&mut d, dir.path());
    let ctx = d.ctx.clone();
    // Without a result the option has nothing to draw.
    assert_eq!(d.app.cabinet_pictures_for_pdf("iso", false, true).len(), 1);
    d.app.run(&ctx, crate::app::Action::ShowCabinet);
    d.frame();
    d.app.run_command(&ctx, "heat.simulate", None);
    for _ in crate::app::test_wait::patient() {
        d.frame();
        if d.app.cabinet.heat.solution().is_some() && !d.app.cabinet.heat.running() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(d.app.cabinet.heat.solution().is_some(), "a result to draw");
    let plain = d.app.cabinet_pictures_for_pdf("iso", false, false);
    let hot = d.app.cabinet_pictures_for_pdf("iso", false, true);
    assert_eq!((plain.len(), hot.len()), (1, 2));
    assert_eq!(hot[1].name, "3D heat");
    assert_eq!(hot[0].rgb, plain[0].rgb, "the plain page is untouched");
    assert_ne!(hot[1].rgb, hot[0].rgb, "the devices are tinted");
    assert!(hot[1].title.contains("estimate"), "{}", hot[1].title);
    let key = hot[1].key.as_ref().expect("a colour key");
    assert!(key.low.ends_with("\u{b0}C") && key.high.ends_with("\u{b0}C"));

    let choice = PdfChoice {
        cabinet_picture: true,
        picture_view: "iso".into(),
        picture_heat: true,
        ..Default::default()
    };
    let path = d.app.export_pdf_with_choice(&choice).expect("exports");
    let pdf = lopdf::Document::load_mem(&std::fs::read(path).unwrap()).unwrap();
    let pages: Vec<_> = pdf
        .get_pages()
        .into_iter()
        .filter(|(_, id)| !pdf.get_page_images(*id).unwrap().is_empty())
        .collect();
    assert_eq!(pages.len(), 2, "closed cabinet and heat page");
    let text = pdf.extract_text(&[pages[1].0]).unwrap();
    assert!(text.contains("estimate"), "{text}");
}
