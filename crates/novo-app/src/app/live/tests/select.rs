//! AC-17: a click on a pole or coil badge works the device and also selects it.

use crate::app::gate1_tests::Drive;

#[test]
fn a_badge_click_selects_the_device_it_works() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let fixture = dir.path().join("travel-brake-wind.novo");
    std::fs::copy(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../qa/fixtures/travel-brake-wind.novo"),
        &fixture,
    )
    .unwrap();
    d.app.open_path(&fixture);
    for _ in 0..5 {
        d.frame_with(Vec::new());
    }
    d.app.wb.live.on = true;
    let page = d.app.current_page.expect("a page is open");
    let symbol = d
        .app
        .backend
        .document()
        .unwrap()
        .project()
        .symbols()
        .find(|s| s.page == page && s.pins.len() >= 2)
        .expect("a device on the page")
        .id;
    let none = |d: &Drive| d.app.canvas.schematic_ref().unwrap().selection().is_empty();
    assert!(none(&d), "nothing is selected to begin with");
    d.app.live_pole_clicked(symbol, 0, true);
    let selected = d.app.canvas.schematic_ref().unwrap().selection();
    assert_eq!(selected, vec![novo_core::AnyId::Symbol(symbol)]);
    // PW-B-021: selected, but the Inspector does not open over the Live card.
    for _ in 0..3 {
        d.frame_with(Vec::new());
    }
    assert_eq!(d.app.wb.inspector.device, None);
}
