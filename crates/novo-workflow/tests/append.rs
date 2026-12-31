use novo_core::*;
use novo_workflow::append::append_project;

fn tag(text: &str) -> DeviceTag {
    DeviceTag::parse(text).unwrap()
}

/// What a generator leaves: the empty first page, one drawn page, a breaker
/// on a terminal and a cable.
fn generated() -> Document {
    let mut doc = Document::default();
    doc.transact("Generate", |tx| {
        tx.add_page("1")?;
        let page = tx.add_page("2")?;
        let q = tx.add_device(tag("=GEN-Q1"), "Breaker")?;
        let strip = tx.add_terminal_strip(tag("-X1"))?;
        let t = tx.add_terminal(strip, "1")?;
        let pins = vec![Pin::new("1", 0.0, 5.0)];
        let at = |x| Placement::at(Point::new(x, 20.0));
        let a = tx.place_symbol(
            page,
            "x",
            at(10.0),
            pins.clone(),
            SymbolRole::Device {
                device: q,
                main: true,
            },
        )?;
        let b = tx.place_symbol(
            page,
            "t",
            at(50.0),
            pins,
            SymbolRole::Terminal { terminals: vec![t] },
        )?;
        let w = tx.connect(Endpoint::pin(a, 0), Endpoint::pin(b, 0))?;
        tx.update::<Wire>(w, |w| w.number = Some("7".into()))?;
        let mut core = CableCore::new("1");
        core.wire = Some(w);
        tx.add_cable(tag("-W1"), vec![core])?;
        Ok(())
    })
    .unwrap();
    doc
}

fn append(target: &mut Document, source: &Document, structure: &str) {
    target
        .transact("Append", |tx| {
            append_project(tx, source.project(), &tag(structure))
        })
        .unwrap();
}

fn tags(doc: &Document) -> Vec<String> {
    let p = doc.project();
    let mut t: Vec<String> = p
        .devices()
        .map(|d| d.tag.to_string())
        .chain(p.cables().map(|c| c.tag.to_string()))
        .collect();
    t.sort();
    t
}

#[test]
fn everything_takes_the_structure_and_stays_connected() {
    let source = generated();
    let mut site = Document::default();
    append(&mut site, &source, "=C1+A1");

    assert_eq!(tags(&site), ["=C1+A1-W1", "=C1+A1-X1", "=C1=GEN+A1-Q1"]);
    let p = site.project();
    // The generator's empty first page is left behind.
    assert_eq!(p.pages_in_order().len(), 1);
    assert_eq!(p.pages_in_order()[0].structure, tag("=C1+A1"));
    let wire = p.wires().next().unwrap();
    assert_eq!(wire.number, None);
    for end in [wire.from, wire.to] {
        let Endpoint::Pin { symbol, .. } = end else {
            panic!("a wire end came loose")
        };
        assert!(p.symbol(symbol).is_some());
    }
    assert_eq!(p.cables().next().unwrap().cores[0].wire, Some(wire.id));
}

#[test]
fn two_machines_do_not_share_tags_or_strips() {
    let source = generated();
    let mut site = Document::default();
    append(&mut site, &source, "=C1+A1");
    append(&mut site, &source, "=C2+A1");

    assert_eq!(
        tags(&site),
        [
            "=C1+A1-W1",
            "=C1+A1-X1",
            "=C1=GEN+A1-Q1",
            "=C2+A1-W1",
            "=C2+A1-X1",
            "=C2=GEN+A1-Q1"
        ]
    );
    assert_eq!(site.project().terminals().count(), 2);
}

#[test]
fn the_same_structure_again_gets_free_tags_and_page_names() {
    let source = generated();
    let mut site = Document::default();
    append(&mut site, &source, "=C1");
    let (done, _) = site
        .transact("Append", |tx| {
            append_project(tx, source.project(), &tag("=C1"))
        })
        .unwrap();

    let mut all = tags(&site);
    all.dedup();
    assert_eq!(all.len(), 6);
    assert_eq!(done.renamed.len(), 3);
    let pages = site.project().pages_in_order();
    assert_ne!(pages[0].name, pages[1].name);
}

#[test]
fn one_undo_takes_all_of_it_away() {
    let mut site = Document::default();
    append(&mut site, &generated(), "=C1");
    site.undo().unwrap();
    let p = site.project();
    assert_eq!(
        p.devices().count() + p.symbols().count() + p.wires().count(),
        0
    );
    assert_eq!(p.pages_in_order().len(), 0);
}

/// A generator's project whose breaker runs a cog that the project carries.
fn with_cog(program: &str) -> Document {
    let mut doc = generated();
    doc.transact("Cog", |tx| {
        let q = tx.project().devices().next().unwrap().id;
        tx.update::<Device>(q, |d| {
            d.properties
                .insert("sim.cog".into(), Value::Text("a.cog.toml".into()));
        })?;
        tx.set_info(|info| {
            info.properties
                .insert("cog:a.cog.toml".into(), Value::Text("toml".into()));
            info.properties
                .insert("cog:a.cog.toml:st".into(), Value::Text(program.into()));
            info.properties
                .insert("other".into(), Value::Text("stays behind".into()));
        })
    })
    .unwrap();
    doc
}

#[test]
fn cogs_come_along_and_a_different_one_is_renamed() {
    let mut site = Document::default();
    append(&mut site, &with_cog("one"), "=A");
    append(&mut site, &with_cog("one"), "=B");
    append(&mut site, &with_cog("two"), "=C");
    let p = site.project();
    let text = |key: &str| p.info().properties.get(key).cloned();
    assert_eq!(text("cog:a.cog.toml:st"), Some(Value::Text("one".into())));
    assert_eq!(text("cog:a-2.cog.toml"), Some(Value::Text("toml".into())));
    assert_eq!(text("cog:a-2.cog.toml:st"), Some(Value::Text("two".into())));
    assert_eq!(text("cog:a-3.cog.toml"), None);
    assert_eq!(text("other"), None);
    let cog_of = |function: &str| {
        p.devices()
            .filter(|d| d.tag.function.first().is_some_and(|f| f == function))
            .find_map(|d| d.properties.get("sim.cog").cloned())
    };
    assert_eq!(cog_of("A"), Some(Value::Text("a.cog.toml".into())));
    assert_eq!(cog_of("B"), Some(Value::Text("a.cog.toml".into())));
    assert_eq!(cog_of("C"), Some(Value::Text("a-2.cog.toml".into())));
}

#[test]
fn a_shared_part_gets_the_sizes_it_lacks_and_keeps_its_own() {
    let part = |doc: &mut Document, order: &str, props: &[(&str, f64)]| {
        doc.transact("part", |tx| {
            tx.insert(|id| Part {
                id,
                manufacturer: "Maker".into(),
                order_number: order.into(),
                type_number: String::new(),
                description: String::new(),
                properties: props
                    .iter()
                    .map(|&(k, v)| (k.into(), Value::Float(v)))
                    .collect(),
            })
        })
        .unwrap();
    };
    let mut source = generated();
    part(
        &mut source,
        "A1",
        &[("width_mm", 30.0), ("height_mm", 30.0)],
    );
    part(&mut source, "", &[("width_mm", 40.0)]);
    let mut target = Document::default();
    part(&mut target, "A1", &[("width_mm", 22.0)]);
    part(&mut target, "", &[]);
    append(&mut target, &source, "=M1");
    let parts: Vec<_> = target.project().parts().collect();
    // The numbered part is shared; without a number, a different part stays apart.
    assert_eq!(parts.len(), 3);
    let a1 = parts.iter().find(|p| p.order_number == "A1").unwrap();
    assert_eq!(a1.properties["width_mm"], Value::Float(22.0));
    assert_eq!(a1.properties["height_mm"], Value::Float(30.0));
}

#[test]
fn a_project_gets_one_set_of_front_matter() {
    let mut source = generated();
    source
        .transact("Front", |tx| {
            let page = tx.add_page("00")?;
            tx.update::<Page>(page, |p| {
                p.kind = PageKind::Generated {
                    generator: FRONT_GENERATOR.into(),
                };
            })
        })
        .unwrap();
    let mut site = Document::default();
    append(&mut site, &source, "=C1");
    append(&mut site, &source, "=C2");

    let front: Vec<&Page> = site
        .project()
        .pages()
        .filter(|p| matches!(p.kind, PageKind::Generated { .. }))
        .collect();
    assert_eq!(front.len(), 1);
    assert_eq!(front[0].structure, DeviceTag::default());
}

// "Same conductor as" holds the id of a potential, which is another number in another project.

fn named(doc: &mut Document, names: &[&str], stated: &[(&str, &str)]) {
    doc.transact("Potentials", |tx| {
        let mut ids = std::collections::BTreeMap::new();
        for &name in names {
            ids.insert(name, tx.add_potential(name, PotentialKind::Line)?);
        }
        for &(name, earlier) in stated {
            let earlier = Value::Int(i64::try_from(ids[earlier].raw()).unwrap());
            tx.update::<Potential>(ids[name], |p| {
                p.properties.insert("continues".to_owned(), earlier);
            })?;
        }
        Ok(())
    })
    .unwrap();
}

/// What the potential named `name` states it continues, by name.
fn stated(doc: &Document, name: &str) -> Option<String> {
    let project = doc.project();
    let potential = project.potentials().find(|p| p.name == name)?;
    let earlier = novo_wiring::clash::stated(potential)?;
    Some(
        project
            .potential(earlier)
            .expect("points at a potential")
            .name
            .clone(),
    )
}

#[test]
fn an_appended_statement_points_at_the_same_names_not_the_same_numbers() {
    let mut source = Document::default();
    named(&mut source, &["MA1", "MB1"], &[("MB1", "MA1")]);
    // In the target the source's number for MA1 belongs to another phase.
    let mut target = Document::default();
    named(&mut target, &["L1", "L2", "L3"], &[]);
    append(&mut target, &source, "=A2");
    assert_eq!(stated(&target, "MB1").as_deref(), Some("MA1"));
}

#[test]
fn a_rail_the_target_has_takes_a_statement_only_when_it_has_none() {
    let mut source = Document::default();
    named(
        &mut source,
        &["MA1", "MB1", "MC1"],
        &[("MB1", "MA1"), ("MC1", "MA1")],
    );
    let mut target = Document::default();
    named(&mut target, &["MB1", "Q", "MC1"], &[("MC1", "Q")]);
    append(&mut target, &source, "=A2");
    assert_eq!(stated(&target, "MB1").as_deref(), Some("MA1"));
    assert_eq!(stated(&target, "MC1").as_deref(), Some("Q"));
}

#[test]
fn an_appended_statement_never_makes_names_continue_each_other() {
    let mut source = Document::default();
    named(&mut source, &["MA1", "MB1"], &[("MB1", "MA1")]);
    let mut target = Document::default();
    named(&mut target, &["MB1", "MA1"], &[("MA1", "MB1")]);
    append(&mut target, &source, "=A2");
    assert_eq!(stated(&target, "MB1"), None);
    assert_eq!(stated(&target, "MA1").as_deref(), Some("MB1"));
}
