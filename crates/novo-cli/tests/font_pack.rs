//! `kopercad-cli export pdf` reads the font pack like the app: with a font in
//! `<profile>/roaming/KoperCAD/fonts` a CJK page title is embedded from it,
//! without one the PDF has no pack font. Runs the real binary, so the
//! environment is its own. The font is a tiny test subset (see its NOTICE).

use std::path::Path;
use std::process::Command;

use novo_py::{Role, ScriptProject};

fn export(project: &Path, out: &Path, profile: &Path) -> Vec<u8> {
    let run = Command::new(env!("CARGO_BIN_EXE_kopercad-cli"))
        .args(["export", "pdf"])
        .arg(project)
        .arg("-o")
        .arg(out)
        .env("KOPERCAD_PROFILE_DIR", profile)
        .output()
        .expect("runs");
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let bytes = std::fs::read(out).expect("the PDF was written");
    // Set KOPERCAD_PDF_OUT to keep the PDFs for pdftotext and pdftoppm.
    if let Some(keep) = std::env::var_os("KOPERCAD_PDF_OUT") {
        std::fs::create_dir_all(&keep).unwrap();
        std::fs::write(Path::new(&keep).join(out.file_name().unwrap()), &bytes).unwrap();
    }
    bytes
}

#[test]
fn the_cli_sets_cjk_in_the_font_pack_and_not_without_one() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("cjk.novo");
    let mut p = ScriptProject::create(&path, "电机", false).unwrap();
    let page = p.add_page("1", "电机").unwrap();
    // The tiny test font has CJK only; the "-" of the tag stays missing from it.
    let k1 = p.add_device("-电机", "电机", "general").unwrap();
    p.place(
        page,
        "coil",
        0.0,
        0.0,
        0,
        false,
        Role::Device {
            device: k1,
            main: true,
        },
    )
    .unwrap();
    p.save().unwrap();
    drop(p);

    let profile = dir.path().join("profile");
    let without = export(&path, &dir.path().join("a.pdf"), &profile);
    assert!(!String::from_utf8_lossy(&without).contains("PackFont1"));

    let fonts = profile.join("roaming").join("KoperCAD").join("fonts");
    std::fs::create_dir_all(&fonts).unwrap();
    std::fs::write(
        fonts.join("test.ttf"),
        include_bytes!("fixtures/cjk-test-subset.ttf"),
    )
    .unwrap();
    let with = export(&path, &dir.path().join("b.pdf"), &profile);
    assert!(String::from_utf8_lossy(&with).contains("PackFont1"));
}
