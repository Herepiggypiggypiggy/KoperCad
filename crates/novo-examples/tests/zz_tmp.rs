use novo_core::{Document, Project};
use novo_layout::sizing::*;
#[test]
fn show() {
    let mut doc = Document::new(Project::new(""));
    novo_examples::gallery::mcc::build_mcc_example(&mut doc).unwrap();
    let p = doc.project();
    let cab = p.structures().find(|s| s.plate.is_some()).unwrap().id;
    let devices = novo_layout::sizing_model::sizing_devices(p, cab);
    let mut cat = EnclosureCatalog::new();
    cat.add_starter();
    let rec = recommend(&devices, &cat, &SizingRequest::default());
    println!("REC loss {} enc {:?} natural {:?} thermal {:?}", rec.loss, rec.enclosure.map(|e| e.name), rec.natural.map(|e| e.name), rec.thermal);
    for n in &rec.notes { println!("NOTE {:?}", n); }
    for e in &cat.items { println!("ENC {} plate {}x{} {:?}", e.name, e.plate_width, e.plate_height, e.width); }
}
