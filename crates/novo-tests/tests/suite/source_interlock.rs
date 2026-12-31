//! Two contactors that feed one load from different supplies must be interlocked (check
//! `source_interlock`): the bypass beside a drive output, forward beside reverse.

use novo_checks::ProblemKind;
use novo_core::{BlockDefinitionId, Document, Point, Project, Record, SymbolRole, Value};
use novo_parts::{MacroFile, starter_macros};

fn starter(name: &str) -> MacroFile {
    starter_macros()
        .into_iter()
        .map(|(_, f)| f)
        .find(|f| f.name == name)
        .unwrap_or_else(|| panic!("no starter {name}"))
}

fn placed(name: &str) -> Document {
    let file = starter(name);
    let mut doc = Document::new(Project::new(""));
    doc.transact("place", |tx| {
        let page = tx.add_page("1")?;
        let mut definition = file.definition.clone();
        definition.id = BlockDefinitionId(9_000_000);
        let def = definition.id;
        tx.insert_record(Record::BlockDefinition(definition))?;
        tx.place_block(def, page, Point::new(20.0, 20.0), vec![])?;
        Ok(())
    })
    .unwrap();
    doc
}

fn interlock_problems(doc: &Document) -> Vec<String> {
    novo_checks::check(doc.project())
        .into_iter()
        .filter(|p| p.kind == ProblemKind::SourceInterlock)
        .map(|p| p.message)
        .collect()
}

/// Removes the break contact of the device `tag`.
fn remove_break_contact(doc: &mut Document, tag: &str) {
    let id = doc
        .project()
        .symbols()
        .find(|s| {
            s.symbol.0.as_str() == "iec/contacts/nc"
                && matches!(s.role, SymbolRole::Device { device, .. }
                    if doc.project().device(device).is_some_and(|d| d.tag.to_string() == tag))
        })
        .map(|s| s.id)
        .unwrap_or_else(|| panic!("no break contact of {tag}"));
    doc.transact("remove interlock", |tx| tx.remove(id))
        .unwrap();
}

fn device_of(doc: &Document, tag: &str) -> novo_core::DeviceId {
    doc.project()
        .devices()
        .find(|d| d.tag.to_string() == tag)
        .map(|d| d.id)
        .unwrap_or_else(|| panic!("no device {tag}"))
}

#[test]
fn no_starter_macro_trips_the_interlock_check() {
    for (_, file) in starter_macros() {
        let doc = placed(&file.name);
        assert!(
            interlock_problems(&doc).is_empty(),
            "{}: {:?}",
            file.name,
            interlock_problems(&doc)
        );
    }
}

#[test]
fn the_bypass_is_flagged_when_the_drive_side_has_no_interlock_contact() {
    let mut doc = placed("Drive with bypass");
    remove_break_contact(&mut doc, "-K3");
    let found = interlock_problems(&doc);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].contains("-K2") && found[0].contains("-K3"),
        "{}",
        found[0]
    );
    assert!(found[0].contains("no break contact"), "{}", found[0]);
}

#[test]
fn an_interlock_in_one_direction_only_is_flagged_and_names_the_missing_side() {
    let mut doc = placed("Drive with bypass");
    remove_break_contact(&mut doc, "-K2");
    let found = interlock_problems(&doc);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("holds no break contact"), "{}", found[0]);
}

#[test]
fn a_reversing_starter_without_its_interlock_is_flagged() {
    let mut doc = placed("Motor starter reversing");
    let tags: Vec<String> = doc
        .project()
        .symbols()
        .filter(|s| s.symbol.0.as_str() == "iec/contacts/nc")
        .filter_map(|s| match s.role {
            SymbolRole::Device { device, .. } => doc.project().device(device),
            _ => None,
        })
        .map(|d| d.tag.to_string())
        .collect();
    assert!(
        !tags.is_empty(),
        "the reversing starter has interlock contacts"
    );
    for tag in &tags {
        remove_break_contact(&mut doc, tag);
    }
    assert!(!interlock_problems(&doc).is_empty());
}

#[test]
fn a_stated_mechanical_interlock_silences_the_check() {
    let mut doc = placed("Drive with bypass");
    remove_break_contact(&mut doc, "-K3");
    remove_break_contact(&mut doc, "-K2");
    assert_eq!(interlock_problems(&doc).len(), 1);
    let k3 = device_of(&doc, "-K3");
    doc.transact("mechanical", |tx| {
        tx.set_property(k3, "mechanical_interlock", Some(Value::Text("yes".into())))
    })
    .unwrap();
    assert!(interlock_problems(&doc).is_empty());
}

#[test]
fn the_star_delta_and_soft_starter_macros_are_not_pairs() {
    for name in [
        "Star-delta starter",
        "Soft starter with bypass",
        "Autotransformer starter",
    ] {
        assert!(interlock_problems(&placed(name)).is_empty(), "{name}");
    }
}

#[test]
fn the_autotransformer_starter_is_a_pair_through_its_winding_and_needs_its_interlock() {
    // -K2 feeds the winding, -K3 runs straight to the motor: both are fed from
    // the line contactor, so they meet the load only through the autotransformer.
    let mut doc = placed("Autotransformer starter");
    assert!(interlock_problems(&doc).is_empty());
    remove_break_contact(&mut doc, "-K2");
    let found = interlock_problems(&doc);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].contains("-K3") && found[0].contains("-K2"),
        "{}",
        found[0]
    );
    remove_break_contact(&mut doc, "-K3");
    assert!(interlock_problems(&doc)[0].contains("neither"));
}

#[test]
fn the_autotransformer_symbol_is_a_three_phase_transformer_for_the_simulation() {
    let lib = novo_symbols::Library::shared(novo_symbols::Pack::Iec);
    let s = lib
        .get("iec/transformers/autotransformer_3ph")
        .expect("symbol");
    let ids: Vec<&str> = s.connections.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, ["1U", "1V", "1W", "2U", "2V", "2W"]);
}

#[test]
fn alu309_bypass_interlock_quotes_the_macro_devices_and_the_message() {
    let file = starter("Drive with bypass");
    assert!(file.name == "Drive with bypass");
    let mut doc = placed("Drive with bypass");
    let tags: Vec<String> = doc.project().devices().map(|d| d.tag.to_string()).collect();
    for t in ["-F1", "-F2", "-K1", "-K2", "-K3", "-M1", "-T1"] {
        assert!(tags.iter().any(|x| x == t), "{t} missing in {tags:?}");
    }
    assert!(interlock_problems(&doc).is_empty());
    remove_break_contact(&mut doc, "-K3");
    let found = interlock_problems(&doc);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(
        found[0],
        "-K2 and -K3 feed the same load from different supplies and are not interlocked in the drawing: the coil circuit of -K2 holds no break contact of -K3; if both close, the supplies are joined through them (a mechanical interlock or one in a program is not seen: if there is one, tick Mechanical interlock in the Inspector of either contactor)"
    );
}
