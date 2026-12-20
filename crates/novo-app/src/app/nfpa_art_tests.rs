//! Switching a project's symbols to NFPA draws NFPA art, not an empty rectangle per symbol
//! (lesson walk F13-1: the catalogue was swapped but the drawn art was never refreshed).
use super::Action;
use super::gate1_tests::Drive;
use novo_core::AnyId;
use novo_symbols::Pack;

/// Number of drawn primitives of each placed symbol on the open page.
fn drawn(d: &mut Drive) -> Vec<(String, usize)> {
    let project = d.doc().project().clone();
    let page = d.app.current_page.expect("a page");
    let view = d.app.canvas.schematic().expect("a schematic");
    let scene = view.scene().expect("a scene").scene();
    project
        .page_contents(page)
        .symbols
        .iter()
        .filter_map(|s| {
            let sym = project.symbol(*s)?;
            let item = scene.get(novo_canvas::model::item_id(AnyId::Symbol(*s)))?;
            Some((
                format!("{:?}", sym.symbol)
                    .trim_start_matches("SymbolKey(\"")
                    .trim_end_matches("\")")
                    .to_owned(),
                item.primitives.len(),
            ))
        })
        .collect()
}

#[test]
fn nfpa_symbols_are_drawn_with_their_own_art() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    for _ in 0..4 {
        d.frame();
    }
    d.app.set_standard(Pack::Nfpa);
    d.app.switch_placed_symbols();
    for _ in 0..4 {
        d.frame();
    }
    let after = drawn(&mut d);
    assert!(
        after.iter().any(|(k, _)| k.starts_with("nfpa/")),
        "{after:?}"
    );
    // Each NFPA symbol is drawn with the primitives its library drawing has (the placeholder
    // box has its own, few, primitives).
    let nfpa = novo_symbols::Library::builtin_pack(Pack::Nfpa).unwrap();
    let stroke = novo_canvas::model::ModelStyle::default().symbol;
    let mut wrong = vec![];
    for (key, n) in &after {
        if let Some(sym) = nfpa.get(key.as_str()) {
            let want = novo_editor::art::primitives(sym, stroke).len();
            if *n < want {
                wrong.push((key.to_owned(), *n, want));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "(symbol, drawn, library): fewer primitives than the library drawing: {wrong:?}"
    );
}
