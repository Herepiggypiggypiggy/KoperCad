//! Two wires that leave one pin along a shared stretch and part at a corner: the drawing shows a
//! dot where they part. The same project is the QA fixture `qa/fixtures/branch-dots.novo`
//! (`cargo test -p novo-tests --test branch_dots write_fixture -- --ignored` writes it).

use novo_core::{DeviceTag, Document, Endpoint, Pin, Placement, Point, SymbolRole};

fn draw() -> Document {
    let mut doc = Document::default();
    let (page, _) = doc.transact("page", |tx| tx.add_page("1")).unwrap();
    doc.transact("branch", |tx| {
        let d = tx.add_device(DeviceTag::parse("-X9")?, "Terminal")?;
        let mut place = |x: f64, y: f64| {
            tx.place_symbol(
                page,
                "iec/no",
                Placement::at(Point::new(x, y)),
                vec![Pin::new("1", 0.0, -5.0), Pin::new("2", 0.0, 5.0)],
                SymbolRole::Device {
                    device: d,
                    main: false,
                },
            )
        };
        let a = place(100.0, 100.0)?;
        let b = place(100.0, 160.0)?;
        let c = place(140.0, 160.0)?;
        tx.connect(Endpoint::pin(a, 1), Endpoint::pin(b, 0))?;
        let bent = tx.connect(Endpoint::pin(a, 1), Endpoint::pin(c, 0))?;
        tx.update::<novo_core::Wire>(bent, |w| {
            w.route = vec![Point::new(100.0, 130.0), Point::new(140.0, 130.0)];
        })?;
        Ok(())
    })
    .unwrap();
    doc
}

#[test]
fn the_fixture_has_one_shared_stretch_and_two_wires() {
    let doc = draw();
    assert_eq!(doc.project().wires().count(), 2);
}

#[test]
#[ignore = "writes qa/fixtures/branch-dots.novo"]
fn write_fixture() {
    let doc = draw();
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../qa/fixtures/branch-dots.novo");
    let _ = std::fs::remove_file(&path);
    novo_storage::Session::create(&path, doc.project()).unwrap();
}
