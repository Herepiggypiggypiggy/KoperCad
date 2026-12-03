use super::*;

#[test]
fn a_long_path_in_a_toast_is_cut_to_folder_and_name() {
    let file = Path::new("/home/someone/Documents/KoperCAD/Motor starter.pdf");
    let text = format!("Exported the drawing to {}", file.display());
    assert_eq!(
        elide_path(&text, file, 36),
        "Exported the drawing to …/KoperCAD/Motor starter.pdf"
    );
    // Short paths and texts without the path stay as they are.
    let short = Path::new("/tmp/a.pdf");
    assert_eq!(
        elide_path("Saved /tmp/a.pdf", short, 36),
        "Saved /tmp/a.pdf"
    );
    assert_eq!(elide_path("Saved", file, 36), "Saved");
}
