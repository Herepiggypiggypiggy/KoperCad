use super::logic::*;
use novo_site::model::{LinkKind, PortRef, Site};

fn entry(id: &str) -> Entry {
    palette(None)
        .0
        .into_iter()
        .find(|e| e.snapshot.module_id == id)
        .unwrap_or_else(|| panic!("no core module {id}"))
}

#[test]
fn palette_offers_the_core_stand_ins() {
    let (p, problems) = palette(None);
    assert!(problems.is_empty());
    assert_eq!(p.len(), 9);
    assert!(p.iter().all(|e| e.kit == "core" && e.snapshot.stub));
}

#[test]
fn placing_names_and_tags_each_machine_once() {
    let mut site = Site::new("T");
    let e = &palette(None).0[0];
    let a = place(&mut site, e, 1000.0, 1000.0, 100.0).unwrap();
    let b = place(&mut site, e, 5000.0, 1000.0, 100.0).unwrap();
    let (ia, ib) = (&site.instances[&a], &site.instances[&b]);
    assert_ne!(ia.tag_prefix, ib.tag_prefix);
    assert_ne!(ia.name, ib.name);
    assert_eq!(ia.placement.x_mm % 100.0, 0.0);
}

#[test]
fn a_machine_dropped_inside_an_area_belongs_to_it() {
    let mut site = Site::new("T");
    let area = add_area(&mut site, 0.0, 0.0).unwrap();
    let e = &palette(None).0[0];
    let inside = place(&mut site, e, 2000.0, 2000.0, 100.0).unwrap();
    let outside = place(&mut site, e, 20000.0, 2000.0, 100.0).unwrap();
    assert_eq!(site.instances[&inside].area, Some(area));
    assert_eq!(site.instances[&outside].area, None);
}

/// Finds an output port of `a` and an input port of `b` of the same link kind.
fn pair(site: &Site) -> Option<(PortRef, PortRef)> {
    use novo_site::model::PortKind::*;
    let ids: Vec<_> = site.instances.keys().copied().collect();
    for &x in &ids {
        for &y in &ids {
            if x == y {
                continue;
            }
            for p in &site.instances[&x].snapshot.ports {
                for q in &site.instances[&y].snapshot.ports {
                    let ok = matches!(
                        (p.kind, q.kind),
                        (PowerOut, PowerIn) | (SignalOut, SignalIn) | (ProcessOut, ProcessIn)
                    );
                    if ok {
                        return Some((PortRef::new(x, &p.id), PortRef::new(y, &q.id)));
                    }
                }
            }
        }
    }
    None
}

#[test]
fn linking_works_in_either_click_order_and_refuses_the_same_machine() {
    let mut site = Site::new("T");
    for (i, e) in palette(None).0.iter().enumerate() {
        place(&mut site, e, 2000.0 + 3000.0 * i as f64, 1000.0, 100.0).unwrap();
    }
    let (from, to) = pair(&site).expect("the stand-ins have a matching pair");
    // The user clicks the input first: the link still runs from the output.
    let id = link(&mut site, to.clone(), from.clone()).unwrap();
    assert_eq!(site.links[&id].from, from);
    assert!(
        link(&mut site, from.clone(), to).is_err(),
        "a duplicate is refused"
    );
    let same = PortRef::new(
        from.instance,
        &site.instances[&from.instance].snapshot.ports[0].id,
    );
    assert!(link(&mut site, from, same).is_err());
}

#[test]
fn port_spots_put_inputs_left_and_outputs_right() {
    let mut site = Site::new("T");
    let e = entry("core.motor-load");
    let id = place(&mut site, &e, 3000.0, 3000.0, 100.0).unwrap();
    let inst = &site.instances[&id];
    let r = inst.footprint();
    for (_, kind, (x, _)) in port_spots(inst) {
        use novo_site::model::PortKind::*;
        match kind {
            PowerIn | SignalIn | ProcessIn => assert_eq!(x, r.x),
            PowerOut | SignalOut | ProcessOut => assert_eq!(x, r.x + r.w),
            _ => {}
        }
    }
    let _ = LinkKind::Power;
}

#[test]
fn generate_makes_pages_once_and_keeps_hand_edits() {
    use novo_core::{Document, Value};
    use novo_site::model::regen::Accept;
    use novo_site::model::store;
    let mut doc = Document::default();
    let mut site = Site::new("Plant");
    for (i, e) in palette(None).0.iter().take(2).enumerate() {
        place(&mut site, e, 2000.0 + 4000.0 * i as f64, 1000.0, 100.0).unwrap();
    }
    doc.transact("site", |tx| store::save_in(tx, &site))
        .unwrap();
    let run = |doc: &mut Document| {
        let site = store::load(doc.project()).unwrap().unwrap();
        let (want, pages) = desired(&site);
        let plan = store::plan(doc.project(), &want, &scope(&site)).unwrap();
        let acc = Accept::all(&plan);
        let report = store::apply(
            doc,
            "Generate",
            &plan,
            &want,
            &acc,
            &mut PageGen {
                pages,
                projects: build_projects(&site, &plan, &Default::default()).unwrap(),
                cabinets: Default::default(),
            },
        )
        .unwrap();
        (plan, report)
    };
    let before = doc.project().pages().count();
    let (_, r1) = run(&mut doc);
    assert_eq!(
        r1.created, 3,
        "one overview page and a page for each of two machines"
    );
    assert_eq!(doc.project().pages().count(), before + 3);
    let (p2, r2) = run(&mut doc);
    assert!(
        p2.is_noop() && r2.created == 0 && r2.updated == 0,
        "a second run changes nothing"
    );
    // A hand edit of a generated page survives a change of the site.
    let site = store::load(doc.project()).unwrap().unwrap();
    let page = site
        .ownership
        .of(novo_site::model::Owner::Site)
        .next()
        .unwrap()
        .1
        .id;
    doc.transact("edit", |tx| {
        tx.set_property(page, "title", Some(Value::Text("mine".into())))
    })
    .unwrap();
    let mut site = site;
    place(&mut site, &palette(None).0[2], 9000.0, 1000.0, 100.0).unwrap();
    doc.transact("site", |tx| store::save_in(tx, &site))
        .unwrap();
    let (p3, _) = run(&mut doc);
    assert!(
        p3.conflicts().count() >= 1,
        "the edited overview is a conflict, not overwritten"
    );
}

#[test]
fn a_missing_generator_is_said_in_words_and_listed_as_a_finding() {
    let mut site = Site::new("T");
    let mut e = palette(None).0[0].clone();
    // A name no program has: `generate.pump_station` exists since the pumping kit.
    e.generator = Some("generate.nothing_here".into());
    let a = place(&mut site, &e, 1000.0, 1000.0, 100.0).unwrap();
    e.generator = Some("generate.crane_project".into());
    let b = place(&mut site, &e, 6000.0, 1000.0, 100.0).unwrap();
    for id in [a, b] {
        let note = generator_note(&site.instances[&id]).unwrap();
        assert!(note.starts_with("No schematics are drawn"), "{note}");
    }
    let f = findings(&site, &Default::default());
    assert_eq!(f.iter().filter(|f| f.code == "SB-01").count(), 2);
    let (_, pages) = desired(&site);
    assert!(
        pages
            .values()
            .any(|p| p.lines.join(" ").contains("only a summary page"))
    );
}

#[test]
fn a_crane_on_the_site_gets_its_schematics_once_under_its_own_tag() {
    use novo_core::Document;
    use novo_site::model::regen::Accept;
    use novo_site::model::store;
    let mut doc = Document::default();
    let mut site = Site::new("Hall");
    let area = add_area(&mut site, 0.0, 0.0).unwrap();
    let mut crane = palette(None).0[0].clone();
    crane.generator = Some("generate.crane_configured".into());
    let a = place(&mut site, &crane, 1000.0, 1000.0, 100.0).unwrap();
    assert!(generator_note(&site.instances[&a]).is_none());
    doc.transact("site", |tx| store::save_in(tx, &site))
        .unwrap();
    let run = |doc: &mut Document| {
        let site = store::load(doc.project()).unwrap().unwrap();
        let (want, pages) = desired(&site);
        let plan = store::plan(doc.project(), &want, &scope(&site)).unwrap();
        let projects = build_projects(&site, &plan, &Default::default()).unwrap();
        let accept = Accept::all(&plan);
        let mut generator = PageGen {
            pages,
            projects,
            cabinets: Default::default(),
        };
        store::apply(doc, "Generate", &plan, &want, &accept, &mut generator).unwrap()
    };
    run(&mut doc);
    let inst = &site.instances[&a];
    let code = &site.areas[&area].code;
    let prefix = inst.tag_prefix.trim_start_matches(['-', '=']);
    let devices = doc.project().devices().count();
    assert!(devices > 5, "the crane's devices are there");
    for d in doc.project().devices() {
        assert_eq!(d.tag.function.first().unwrap(), prefix, "{}", d.tag);
        assert_eq!(d.tag.location.first(), Some(code), "{}", d.tag);
    }
    let again = run(&mut doc);
    assert_eq!((again.created, again.updated), (0, 0));
    assert_eq!(doc.project().devices().count(), devices);

    // Taking the machine off the site removes its summary page and keeps its drawings.
    let mut site = store::load(doc.project()).unwrap().unwrap();
    site.remove_instance(a).unwrap();
    doc.transact("site", |tx| store::save_in(tx, &site))
        .unwrap();
    run(&mut doc);
    assert_eq!(doc.project().devices().count(), devices);
}

#[test]
fn every_generator_the_builder_may_run_builds() {
    use novo_addons::kit_content::generators::GENERATORS;
    for g in GENERATORS.iter().filter(|g| g.into_site) {
        let doc = super::machine::build(g.id, &Default::default())
            .unwrap_or_else(|e| panic!("{}: {e}", g.id));
        assert!(doc.project().devices().count() > 0, "{}", g.id);
    }
}

#[test]
fn the_warehouse_example_loads_without_errors_and_generates() {
    use novo_core::Document;
    use novo_site::model::regen::Accept;
    use novo_site::model::{Severity, store};
    let mut with_crane = palette(None).0;
    let mut crane = with_crane[0].clone();
    crane.snapshot.module_id = "crane.overhead".into();
    crane.generator = Some("generate.crane_configured".into());
    for entries in [palette(None).0, {
        with_crane.push(crane);
        with_crane
    }] {
        let mut site = Site::new("Warehouse");
        super::example::warehouse(&mut site, &entries).unwrap();
        let outside: Vec<_> = site
            .instances
            .values()
            .filter(|i| i.area.is_none())
            .map(|i| i.name.clone())
            .collect();
        assert_eq!(outside, Vec::<String>::new());
        let found = findings(&site, &Default::default());
        for f in &found {
            println!("{} {:?} {}", f.code, f.severity, f.message);
        }
        assert!(found.iter().all(|f| f.severity != Severity::Error));
        assert!(super::example::warehouse(&mut site, &entries).is_err());
        let mut doc = Document::default();
        doc.transact("site", |tx| store::save_in(tx, &site))
            .unwrap();
        let (want, pages) = desired(&site);
        let plan = store::plan(doc.project(), &want, &scope(&site)).unwrap();
        let projects = build_projects(&site, &plan, &Default::default()).unwrap();
        let mut generator = PageGen {
            pages,
            projects,
            cabinets: Default::default(),
        };
        let accept = Accept::all(&plan);
        store::apply(&mut doc, "Generate", &plan, &want, &accept, &mut generator).unwrap();
        assert!(doc.project().pages().count() > site.instances.len());
    }
}

#[test]
fn the_pumping_line_example_loads_without_errors_and_generates() {
    use novo_core::Document;
    use novo_site::interface::ModuleDescriptor;
    use novo_site::model::regen::Accept;
    use novo_site::model::{Severity, store};
    let mut entries = palette(None).0;
    let mut site = Site::new("Line");
    assert!(super::example::pumping_line(&mut site, &entries).is_err());
    assert!(site.instances.is_empty() && site.areas.is_empty());
    macro_rules! kit {
        ($kit:literal, $id:literal) => {
            include_str!(concat!(
                "../../../../../addons/",
                $kit,
                "/pack/data/modules/",
                $id,
                ".module.toml"
            ))
        };
    }
    for text in [
        kit!("process-pumping", "tank.process"),
        kit!("process-pumping", "pump-station.duplex"),
        kit!("conveyor-kit", "packaging.filler-oil"),
        kit!("conveyor-kit", "packaging.filler-drum"),
        kit!("conveyor-kit", "packaging.filler-ibc"),
        kit!("conveyor-kit", "conveyor.heavy-roller"),
        kit!("conveyor-kit", "conveyor.belt"),
        kit!("conveyor-kit", "packaging.labeller"),
        kit!("conveyor-kit", "packaging.case-packer"),
        kit!("conveyor-kit", "packaging.palletiser"),
    ] {
        entries.push(entry_of(&ModuleDescriptor::from_toml(text).unwrap()));
    }
    super::example::pumping_line(&mut site, &entries).unwrap();
    let outside: Vec<_> = site
        .instances
        .values()
        .filter(|i| i.area.is_none())
        .map(|i| i.name.clone())
        .collect();
    assert_eq!(outside, Vec::<String>::new());
    let found = findings(&site, &Default::default());
    for f in &found {
        println!("LINE {} {:?} {}", f.code, f.severity, f.message);
    }
    assert!(found.iter().all(|f| f.severity != Severity::Error));
    let mut doc = Document::default();
    doc.transact("site", |tx| store::save_in(tx, &site))
        .unwrap();
    let (want, pages) = desired(&site);
    let plan = store::plan(doc.project(), &want, &scope(&site)).unwrap();
    let projects = build_projects(&site, &plan, &Default::default()).unwrap();
    let mut generator = PageGen {
        pages,
        projects,
        cabinets: Default::default(),
    };
    let accept = Accept::all(&plan);
    store::apply(&mut doc, "Generate", &plan, &want, &accept, &mut generator).unwrap();
    assert!(doc.project().pages().count() > site.instances.len());
}

#[test]
fn generate_draws_the_machines_and_links_on_the_pages() {
    use novo_core::{Document, TextContent};
    use novo_site::model::regen::Accept;
    use novo_site::model::store;
    let mut site = Site::new("Hall");
    let entries = palette(None).0;
    super::example::warehouse(&mut site, &entries).unwrap();
    let mut doc = Document::default();
    // As the window does: the stored site carries what was generated, so read it back.
    let run = |doc: &mut Document, site: &mut Site| {
        doc.transact("site", |tx| store::save_in(tx, site)).unwrap();
        let (want, pages) = desired(site);
        let plan = store::plan(doc.project(), &want, &scope(site)).unwrap();
        let projects = build_projects(site, &plan, &Default::default()).unwrap();
        let mut generator = PageGen {
            pages,
            projects,
            cabinets: Default::default(),
        };
        let accept = Accept::all(&plan);
        store::apply(doc, "Generate", &plan, &want, &accept, &mut generator).unwrap();
        *site = store::load(doc.project()).unwrap().unwrap();
    };
    let texts = |doc: &Document| -> Vec<String> {
        doc.project()
            .texts()
            .filter_map(|t| match &t.content {
                TextContent::Literal { text } => Some(text.clone()),
                _ => None,
            })
            .collect()
    };
    run(&mut doc, &mut site);
    let first = texts(&doc);
    assert!(first.iter().any(|t| t == "Links"));
    assert!(
        doc.project()
            .pages()
            .any(|p| p.title == "Machines and links of the site")
    );
    assert!(
        first
            .iter()
            .any(|t| t.contains("Infeed belt, Discharge to ")),
        "{first:?}"
    );
    assert!(
        first.iter().any(|t| t.starts_with("Run command to ")),
        "{first:?}"
    );
    // A renamed machine is rewritten, not doubled.
    let id = *site.instances.keys().next().unwrap();
    site.instance_mut(id).unwrap().name = "Renamed".into();
    run(&mut doc, &mut site);
    let second = texts(&doc);
    assert_eq!(second.len(), first.len());
    assert!(second.iter().any(|t| t.contains("Renamed")));
    // A removed machine leaves the overview. Its own page stays, as drawn work does.
    site.safety.functions.clear();
    site.remove_instance(id).unwrap();
    run(&mut doc, &mut site);
    let listed = texts(&doc)
        .into_iter()
        .filter(|t| t.starts_with("-P1 Renamed:"))
        .count();
    assert_eq!(listed, 0);
}

#[test]
fn the_water_bottling_example_loads_without_errors_and_generates() {
    use novo_core::Document;
    use novo_site::interface::ModuleDescriptor;
    use novo_site::model::regen::Accept;
    use novo_site::model::{Severity, store};
    let mut entries = palette(None).0;
    let mut site = Site::new("Water");
    assert!(super::example::water_bottling(&mut site, &entries).is_err());
    assert!(site.instances.is_empty() && site.areas.is_empty());
    macro_rules! kit {
        ($kit:literal, $id:literal) => {
            include_str!(concat!(
                "../../../../../addons/",
                $kit,
                "/pack/data/modules/",
                $id,
                ".module.toml"
            ))
        };
    }
    for text in [
        kit!("process-pumping", "pump-station.booster"),
        kit!("process-pumping", "water-treatment.unit"),
        kit!("conveyor-kit", "packaging.filler-water"),
        kit!("conveyor-kit", "conveyor.belt"),
        kit!("conveyor-kit", "packaging.labeller"),
        kit!("conveyor-kit", "packaging.case-packer"),
        kit!("conveyor-kit", "packaging.palletiser"),
        kit!("mcc-kit", "mcc-lineup"),
    ] {
        entries.push(entry_of(&ModuleDescriptor::from_toml(text).unwrap()));
    }
    super::example::water_bottling(&mut site, &entries).unwrap();
    let outside: Vec<_> = site
        .instances
        .values()
        .filter(|i| i.area.is_none())
        .map(|i| i.name.clone())
        .collect();
    assert_eq!(outside, Vec::<String>::new());
    let found = findings(&site, &Default::default());
    for f in &found {
        println!("WATER {} {:?} {}", f.code, f.severity, f.message);
    }
    assert!(found.iter().all(|f| f.severity != Severity::Error));
    let mut doc = Document::default();
    doc.transact("site", |tx| store::save_in(tx, &site))
        .unwrap();
    let (want, pages) = desired(&site);
    let plan = store::plan(doc.project(), &want, &scope(&site)).unwrap();
    let projects = build_projects(&site, &plan, &Default::default()).unwrap();
    let mut generator = PageGen {
        pages,
        projects,
        cabinets: Default::default(),
    };
    let accept = Accept::all(&plan);
    store::apply(&mut doc, "Generate", &plan, &want, &accept, &mut generator).unwrap();
    assert!(doc.project().pages().count() > site.instances.len());
}

/// The core stand-ins and every kit module the examples use, read from the repository.
fn example_palette() -> Vec<Entry> {
    let mut entries = palette(None).0;
    entries.extend(kit_descriptors().iter().map(entry_of));
    entries
}

/// The modules of the kits the examples use, read from the add-on sources.
fn kit_descriptors() -> Vec<novo_site::interface::ModuleDescriptor> {
    use novo_site::interface::ModuleDescriptor;
    macro_rules! kit {
        ($kit:literal, $id:literal) => {
            include_str!(concat!(
                "../../../../../addons/",
                $kit,
                "/pack/data/modules/",
                $id,
                ".module.toml"
            ))
        };
    }
    [
        kit!("process-pumping", "tank.process"),
        kit!("process-pumping", "pump-station.duplex"),
        kit!("process-pumping", "pump-station.booster"),
        kit!("process-pumping", "water-treatment.unit"),
        kit!("conveyor-kit", "packaging.filler-oil"),
        kit!("conveyor-kit", "packaging.filler-water"),
        kit!("conveyor-kit", "packaging.filler-drum"),
        kit!("conveyor-kit", "packaging.filler-ibc"),
        kit!("conveyor-kit", "conveyor.belt"),
        kit!("conveyor-kit", "conveyor.heavy-roller"),
        kit!("conveyor-kit", "packaging.labeller"),
        kit!("conveyor-kit", "packaging.case-packer"),
        kit!("conveyor-kit", "packaging.palletiser"),
        kit!("mcc-kit", "mcc-lineup"),
    ]
    .into_iter()
    .map(|text| ModuleDescriptor::from_toml(text).unwrap())
    .collect()
}

type Load = fn(&mut Site, &[Entry]) -> Result<(), String>;

const EXAMPLES: [(&str, Load); 3] = [
    ("warehouse", super::example::warehouse),
    ("pumping-line", super::example::pumping_line),
    ("water-bottling", super::example::water_bottling),
];

/// Everything a run of an example decides, as text: a change to it shows up in review.
fn summary(site: &Site) -> String {
    let name = |id| {
        site.instances
            .get(&id)
            .map_or("?", |i| i.name.as_str())
            .to_string()
    };
    let mut out = format!(
        "machines {}, links {}, areas {}\n",
        site.instances.len(),
        site.links.len(),
        site.areas.len()
    );
    for i in site.instances.values() {
        let area = i
            .area
            .and_then(|a| site.areas.get(&a))
            .map_or("-", |a| a.code.as_str());
        out.push_str(&format!(
            "machine {} {} {} in {area}\n",
            i.tag_prefix, i.name, i.snapshot.module_id
        ));
    }
    let mut lines: Vec<String> = site
        .links
        .values()
        .map(|l| {
            format!(
                "link {:?} {}.{} -> {}.{}",
                l.kind,
                name(l.from.instance),
                l.from.port,
                name(l.to.instance),
                l.to.port
            )
        })
        .collect();
    for f in site.safety.functions.values() {
        for a in &f.actuations {
            lines.push(format!(
                "safety {} removes power from {}",
                f.name,
                name(a.instance)
            ));
        }
    }
    lines.extend(
        findings(site, &super::example::routes(site))
            .into_iter()
            .map(|f| format!("finding {} {:?} {}", f.code, f.severity, f.message)),
    );
    lines.sort();
    let (_, pages) = desired(site);
    lines.extend(
        pages
            .values()
            .map(|p| format!("page {} ({} lines)", p.name, p.lines.len())),
    );
    for l in lines {
        out.push_str(&l);
        out.push('\n');
    }
    out
}

#[test]
fn the_examples_match_their_golden_run_summaries() {
    let entries = example_palette();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/app/site_builder/golden");
    for (file, load) in EXAMPLES {
        let mut site = Site::new("Example");
        load(&mut site, &entries).unwrap();
        let got = summary(&site);
        let path = dir.join(format!("{file}.txt"));
        if std::env::var_os("KOPERCAD_REGENERATE").is_some() {
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(&path, &got).unwrap();
        }
        let want = std::fs::read_to_string(&path).unwrap_or_default();
        assert_eq!(
            got,
            want.replace("\r\n", "\n"),
            "{file}: if the change is meant, rerun with KOPERCAD_REGENERATE=1"
        );
    }
}

#[test]
fn every_walkthrough_step_finds_its_machine() {
    let entries = example_palette();
    for (file, load) in EXAMPLES {
        let mut site = Site::new("Example");
        load(&mut site, &entries).unwrap();
        let steps = super::walkthrough::steps_for(&site).unwrap_or_else(|| panic!("{file}"));
        for step in steps {
            assert_eq!(
                step.focus.is_some(),
                super::walkthrough::focused(&site, step).is_some(),
                "{file}: {}",
                step.title
            );
        }
    }
    assert!(super::walkthrough::steps_for(&Site::new("Empty")).is_none());
}

#[test]
fn each_template_makes_rooms_that_do_not_overlap_and_only_on_an_empty_site() {
    for t in super::template::TEMPLATES {
        let mut site = Site::new("T");
        super::template::apply(&mut site, t, &example_palette()).unwrap();
        assert_eq!(site.areas.len(), t.rooms.len(), "{}", t.name);
        for (i, (_, _, _, a)) in t.rooms.iter().enumerate() {
            for (_, _, _, b) in &t.rooms[i + 1..] {
                let apart =
                    a.0 + a.2 <= b.0 || b.0 + b.2 <= a.0 || a.1 + a.3 <= b.1 || b.1 + b.3 <= a.1;
                assert!(apart, "{}", t.name);
            }
        }
        for f in findings(&site, &Default::default()) {
            println!("TPL {} {:?} {}", f.code, f.severity, f.message);
            assert!(f.severity != novo_site::model::Severity::Error);
        }
        assert!(super::template::apply(&mut site, t, &example_palette()).is_err());
    }
}

#[test]
fn the_examples_open_with_no_warning_but_the_machines_generate_cannot_draw() {
    use novo_site::model::Severity;
    let mut entries = example_palette();
    for e in &mut entries {
        // As with the kits installed.
        e.snapshot.stub = false;
    }
    for (file, load) in EXAMPLES {
        let mut site = Site::new("Example");
        load(&mut site, &entries).unwrap();
        let plan = super::example::routes(&site);
        for f in findings(&site, &plan) {
            assert!(
                f.severity == Severity::Info || f.code == "SB-01",
                "{file}: {} {}",
                f.code,
                f.message
            );
        }
    }
}

#[test]
fn only_the_board_where_the_mains_comes_in_may_go_without_a_feeder() {
    use novo_site::model::Severity;
    let board = entry("core.board");
    let mut site = Site::new("Boards");
    let first = place(&mut site, &board, 2000.0, 2000.0, 100.0).unwrap();
    let second = place(&mut site, &board, 8000.0, 2000.0, 100.0).unwrap();
    let feeders = |site: &Site| -> Vec<(String, Severity)> {
        findings(site, &Default::default())
            .into_iter()
            .filter(|f| f.code == "SITE-08")
            .map(|f| (f.message, f.severity))
            .collect()
    };
    // Nothing ticked: both warn.
    let none = feeders(&site);
    assert_eq!(none.len(), 2);
    assert!(none.iter().all(|(_, s)| *s == Severity::Warning));
    // The mains board is excused, the second board that nobody feeds still warns.
    site.instance_mut(first).unwrap().fed_by_mains = true;
    let got = feeders(&site);
    let warned: Vec<_> = got
        .iter()
        .filter(|(_, s)| *s == Severity::Warning)
        .collect();
    assert_eq!(warned.len(), 1);
    assert!(warned[0].0.starts_with(&site.instances[&second].name));
    // Ticking a second one by hand does not excuse two.
    site.instance_mut(second).unwrap().fed_by_mains = true;
    let got = feeders(&site);
    assert_eq!(
        got.iter().filter(|(_, s)| *s == Severity::Warning).count(),
        1
    );
}

/// The findings above Info, with the appended structure taken out of the tags again.
fn findings_of(project: &novo_core::Project) -> Vec<String> {
    let mut out: Vec<String> = novo_checks::check(project)
        .into_iter()
        .filter(|p| p.severity != novo_checks::Severity::Info)
        .map(|p| p.message.replace("=B1", ""))
        .collect();
    out.sort();
    out
}

#[test]
fn a_generator_appended_to_a_project_checks_as_it_does_on_its_own() {
    use novo_core::{DeviceTag, Document};
    // A project with parts of the same order numbers but without their sizes.
    // Opening upgrades an old file in place, so work on a copy.
    let dir = std::env::temp_dir().join(format!("kopercad-append-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("base.novo");
    std::fs::copy(
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../novo-tests/tests/golden/v0.1-motor-starter.novo"
        ),
        &file,
    )
    .unwrap();
    let base = novo_storage::ProjectFile::open(&file)
        .unwrap()
        .load()
        .unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    let before = findings_of(&base);
    let tag = DeviceTag {
        function: vec!["B1".into()],
        location: Vec::new(),
        product: Vec::new(),
    };
    let ids = novo_addons::kit_content::generators::GENERATORS
        .iter()
        .filter(|g| g.into_site)
        .map(|g| g.id);
    for id in ids {
        let source = super::machine::build(id, &Default::default()).unwrap();
        let mut doc = Document::new(base.clone());
        doc.transact("append", |tx| {
            novo_workflow::append::append_project(tx, source.project(), &tag)
        })
        .unwrap();
        let mut want = [before.clone(), findings_of(source.project())].concat();
        want.sort();
        assert_eq!(findings_of(doc.project()), want, "{id}");
    }
}

#[test]
fn an_industry_template_is_a_working_site_with_every_motor_fed_controlled_and_stopped() {
    use novo_site::model::{LinkKind, Severity};
    let palette = example_palette();
    let industries: Vec<_> = super::template::TEMPLATES
        .iter()
        .filter(|t| !t.machines.is_empty())
        .collect();
    assert_eq!(industries.len(), 5);
    let ratings = super::logic::ratings(None);
    for t in industries {
        let mut site = Site::new("T");
        super::template::apply(&mut site, t, &palette).unwrap();
        let plan = super::example::routes(&site);
        for f in findings(&site, &plan) {
            assert!(f.severity != Severity::Error, "{}: {}", t.name, f.message);
        }
        let balance = novo_site::report::load::load_balance(&site, &ratings);
        assert!(balance.unfed.is_empty(), "{}: {:?}", t.name, balance.unfed);
        assert!(balance.notes.is_empty(), "{}: {:?}", t.name, balance.notes);
        assert!(
            site.links.values().any(|l| l.kind == LinkKind::Process),
            "{}",
            t.name
        );
        let stopped = site
            .safety
            .functions
            .values()
            .next()
            .unwrap()
            .actuations
            .len();
        assert_eq!(
            stopped,
            site.instances.values().filter(|i| i.needs_estop).count(),
            "{}",
            t.name
        );
    }
}

#[test]
fn the_switchboard_is_drawn_with_a_feeder_for_every_motor() {
    let mut site = Site::new("Test");
    let (palette, _) = palette(None);
    let pick = |id: &str| palette.iter().find(|e| e.snapshot.module_id == id).unwrap();
    place(&mut site, pick("core.board"), 0.0, 0.0, 100.0).unwrap();
    place(&mut site, pick("core.pump"), 5000.0, 0.0, 100.0).unwrap();
    place(&mut site, pick("core.belt"), 9000.0, 3000.0, 100.0).unwrap();
    let ratings = ratings(None);
    let feeders = super::feeders::plan(&site, &ratings);
    assert_eq!(feeders.rows.len(), 2, "{:?}", feeders.notes);
    assert!(
        feeders
            .rows
            .iter()
            .all(|r| r.length_m > 5.0 && r.power_kw > 0.0)
    );
    let doc = super::feeders::build(&site, &feeders).unwrap();
    let pages = doc.project().pages().count();
    let devices = doc.project().devices().count();
    assert!(
        pages >= 3 && devices >= 8,
        "{pages} pages, {devices} devices"
    );

    // Generate puts those drawings into the project, once.
    use novo_site::model::regen::{Accept, Desired, Owner};
    use novo_site::model::store;
    let mut project = novo_core::Document::default();
    let (mut want, page_texts) = desired(&site);
    want.push(Desired::new(
        Owner::Site,
        super::feeders::KEY,
        "machines",
        &super::feeders::hash_text(&feeders),
    ));
    project
        .transact("Store", |tx| store::save_in(tx, &site))
        .unwrap();
    let plan = store::plan(project.project(), &want, &scope(&site)).unwrap();
    let mut generator = PageGen {
        pages: page_texts,
        projects: build_projects(&site, &plan, &Default::default()).unwrap(),
        cabinets: [(super::feeders::KEY, (doc, "SB"))].into(),
    };
    store::apply(
        &mut project,
        "Generate",
        &plan,
        &want,
        &Accept::all(&plan),
        &mut generator,
    )
    .unwrap();
    assert!(project.project().devices().count() >= devices);
    let again = store::plan(project.project(), &want, &scope(&site)).unwrap();
    assert_eq!(again.counts().get("create"), None);
}

#[test]
fn the_plc_cabinet_is_drawn_from_the_sites_io_list() {
    let mut site = Site::new("Test");
    let entries = example_palette();
    super::example::warehouse(&mut site, &entries).unwrap();
    let plan = super::example::routes(&site);
    let ratings = ratings(None);
    let signals = super::plc_pages::plan(&site, &plan, &ratings);
    assert!(!signals.groups.is_empty(), "{:?}", signals.notes);
    let doc = super::plc_pages::build(&site, &signals).unwrap();
    let (pages, devices) = (
        doc.project().pages().count(),
        doc.project().devices().count(),
    );
    assert!(
        pages >= 2 && devices >= signals.groups.len(),
        "{pages} pages, {devices} devices"
    );
}

#[test]
fn untouched_drawings_are_replaced_and_worked_on_ones_are_kept() {
    use novo_site::model::regen::Owner;
    let mut small = novo_core::Document::default();
    small
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            write_lines(tx, page, &["first".to_owned()])
        })
        .unwrap();
    let mut doc = novo_core::Document::default();
    let ids = doc
        .transact("Append", |tx| {
            let structure = novo_core::DeviceTag::default();
            let done = novo_workflow::append::append_project(tx, small.project(), &structure)?;
            super::replace::stamp(tx, Owner::Site, "k", &done.ids)?;
            Ok(done.ids)
        })
        .unwrap()
        .0;
    let found = super::replace::untouched(doc.project(), Owner::Site, "k").expect("untouched");
    assert_eq!(found.len(), ids.len());

    // A text the user adds on a generated page keeps the whole drawing.
    let page = doc.project().pages().next().unwrap().id;
    doc.transact("Mine", |tx| write_lines(tx, page, &["my note".to_owned()]))
        .unwrap();
    assert!(super::replace::untouched(doc.project(), Owner::Site, "k").is_none());
    assert!(super::replace::untouched(doc.project(), Owner::Site, "other").is_none());
}

#[test]
fn an_emergency_stop_on_the_site_gives_the_switchboard_a_safety_section() {
    let mut site = Site::new("Test");
    let (palette, _) = palette(None);
    let pick = |id: &str| palette.iter().find(|e| e.snapshot.module_id == id).unwrap();
    place(&mut site, pick("core.board"), 0.0, 0.0, 100.0).unwrap();
    for i in 0..3 {
        place(
            &mut site,
            pick("core.pump"),
            5000.0,
            f64::from(i) * 3000.0,
            100.0,
        )
        .unwrap();
    }
    let ratings = ratings(None);
    let plain = super::feeders::plan(&site, &ratings);
    place(&mut site, pick("core.e-stop"), 0.0, 6000.0, 100.0).unwrap();
    let safe = super::feeders::plan(&site, &ratings);
    assert!(!plain.safety && safe.safety);
    assert_ne!(
        super::feeders::hash_text(&plain),
        super::feeders::hash_text(&safe)
    );
    let count = |f: &super::feeders::Feeders| {
        let doc = super::feeders::build(&site, f).unwrap();
        doc.project().devices().count()
    };
    assert!(count(&safe) > count(&plain));
}

/// Every kit machine Generate draws, with what its drawings hold.
fn designs() -> Vec<(String, Vec<String>)> {
    use novo_core::TextContent;
    use novo_site::interface::ModuleDescriptor;
    let mut out = Vec::new();
    let mut texts: Vec<String> = Vec::new();
    let addons = concat!(env!("CARGO_MANIFEST_DIR"), "/../../addons");
    for kit in std::fs::read_dir(addons).unwrap() {
        let modules = kit.unwrap().path().join("pack/data/modules");
        let Ok(dir) = std::fs::read_dir(modules) else {
            continue;
        };
        for f in dir {
            let path = f.unwrap().path();
            if path.to_string_lossy().ends_with(".module.toml") {
                texts.push(std::fs::read_to_string(path).unwrap());
            }
        }
    }
    for text in texts {
        let entry = entry_of(&ModuleDescriptor::from_toml(&text).unwrap());
        let mut site = Site::new("T");
        let id = place(&mut site, &entry, 1000.0, 1000.0, 100.0).unwrap();
        let inst = &site.instances[&id];
        if !super::machine::draws(inst) {
            continue;
        }
        let generator = &inst.wizard["generator"];
        let doc = super::machine::build(generator, &inst.wizard)
            .unwrap_or_else(|e| panic!("{}: {e}", entry.name));
        let project = doc.project();
        let mut drawn: Vec<String> = project
            .texts()
            .filter_map(|t| match &t.content {
                TextContent::Literal { text } => Some(text.clone()),
                _ => None,
            })
            .chain(project.pages().map(|p| p.title.clone()))
            .chain(
                project
                    .devices()
                    .map(|d| format!("{} {} {:?}", d.tag, d.description, d.properties)),
            )
            .collect();
        drawn.sort();
        out.push((inst.snapshot.module_id.clone(), drawn));
    }
    out.sort();
    out
}

#[test]
fn every_machine_type_that_is_drawn_gets_its_own_design() {
    let drawn = designs();
    let ids: Vec<&str> = drawn.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "conveyor.belt",
            "conveyor.heavy-roller",
            "crane.overhead",
            "pump-station.booster",
            "pump-station.duplex",
            "ventilation.unit",
            "water-treatment.unit",
        ]
    );
    for (n, (a, x)) in drawn.iter().enumerate() {
        for (b, y) in &drawn[n + 1..] {
            assert_ne!(x, y, "{a} and {b} are drawn the same");
        }
    }
    let roller = &drawn[1].1.join("\n");
    assert!(roller.contains("Roller conveyor for drum-200l"), "{roller}");
    assert!(roller.contains("1.5 kW"), "no 1.5 kW motor: {roller}");
}

#[test]
fn a_crane_type_without_a_design_says_so() {
    for id in ["crane.gantry", "crane.jib", "crane.monorail"] {
        let mut site = Site::new("T");
        let mut e = palette(None).0[0].clone();
        e.generator = Some("generate.crane_configured".into());
        e.snapshot.module_id = id.into();
        let i = place(&mut site, &e, 1000.0, 1000.0, 100.0).unwrap();
        let note = generator_note(&site.instances[&i]).unwrap();
        assert!(note.starts_with("There is no design"), "{note}");
        assert!(
            !desired(&site)
                .0
                .iter()
                .any(|d| d.key == super::logic::PROJECT_KEY)
        );
    }
}

#[test]
fn a_machine_saved_without_its_answers_gets_them_back() {
    let entries = example_palette();
    let roller = entries
        .iter()
        .find(|e| e.snapshot.module_id == "conveyor.heavy-roller")
        .unwrap();
    let mut site = Site::new("T");
    let id = place(&mut site, roller, 1000.0, 1000.0, 100.0).unwrap();
    site.instance_mut(id)
        .unwrap()
        .wizard
        .retain(|k, _| k == "generator");
    fill_answers(&mut site, &entries);
    assert_eq!(site.instances[&id].wizard["item"], "drum-200l");
}

#[test]
fn only_the_untouched_first_page_of_a_new_project_counts_as_blank() {
    let mut doc = novo_core::Document::default();
    let page = doc.transact("page", |tx| tx.add_page("1")).unwrap().0;
    assert_eq!(super::lone_blank_page(doc.project()), Some(page));
    doc.transact("page", |tx| tx.add_page("2")).unwrap();
    assert_eq!(super::lone_blank_page(doc.project()), None);
}

#[test]
fn no_shipped_example_asks_a_feeder_for_more_than_it_gives() {
    let entries = example_palette();
    let ratings = novo_site::report::ratings_of(
        novo_site::standin::catalog::core_descriptors()
            .into_iter()
            .chain(kit_descriptors()),
    );
    for (name, load) in EXAMPLES {
        let mut site = Site::new("t");
        load(&mut site, &entries).unwrap();
        let balance = novo_site::report::load::load_balance(&site, &ratings);
        let over: Vec<&str> = balance
            .notes
            .iter()
            .filter(|n| n.message.contains("asked for") || n.message.contains("supply rated"))
            .map(|n| n.message.as_str())
            .collect();
        assert!(over.is_empty(), "{name}: {over:?}");
    }
}

#[test]
fn a_packaging_machine_gets_an_interface_panel_drawn() {
    let mut site = Site::new("Plant");
    let kit = novo_site::interface::ModuleDescriptor::from_toml(include_str!(
        "../../../../../addons/conveyor-kit/pack/data/modules/packaging.palletiser.module.toml"
    ))
    .unwrap();
    let id = place(&mut site, &entry_of(&kit), 2000.0, 2000.0, 500.0).unwrap();
    site.instances
        .get_mut(&id)
        .unwrap()
        .wizard
        .insert("generator".to_owned(), "generate.packaging_cell".to_owned());
    let ratings = novo_site::report::ratings_of([kit.clone()]);
    let panels = super::panels::plan(&site, &ratings);
    let p = &panels[&id];
    assert!(p.emergency_stop && p.light_curtain);
    assert!(
        p.signals
            .iter()
            .any(|s| s.name == "Run command" && !s.from_machine)
    );
    super::panels::build(p).unwrap();
    assert!(generator_note(&site.instances[&id]).is_none());
}

#[test]
fn every_packaging_module_of_the_conveyor_kit_has_a_panel_that_builds() {
    for text in [
        include_str!(
            "../../../../../addons/conveyor-kit/pack/data/modules/packaging.filler-water.module.toml"
        ),
        include_str!(
            "../../../../../addons/conveyor-kit/pack/data/modules/packaging.filler-oil.module.toml"
        ),
        include_str!(
            "../../../../../addons/conveyor-kit/pack/data/modules/packaging.filler-drum.module.toml"
        ),
        include_str!(
            "../../../../../addons/conveyor-kit/pack/data/modules/packaging.filler-ibc.module.toml"
        ),
        include_str!(
            "../../../../../addons/conveyor-kit/pack/data/modules/packaging.labeller.module.toml"
        ),
        include_str!(
            "../../../../../addons/conveyor-kit/pack/data/modules/packaging.case-packer.module.toml"
        ),
        include_str!(
            "../../../../../addons/conveyor-kit/pack/data/modules/packaging.palletiser.module.toml"
        ),
    ] {
        let kit = novo_site::interface::ModuleDescriptor::from_toml(text).unwrap();
        let name = kit.module.name.clone();
        let mut site = Site::new("Plant");
        let id = place(&mut site, &entry_of(&kit), 2000.0, 2000.0, 500.0).unwrap();
        site.instances
            .get_mut(&id)
            .unwrap()
            .wizard
            .insert("generator".to_owned(), "generate.packaging_cell".to_owned());
        let ratings = novo_site::report::ratings_of([kit]);
        let panels = super::panels::plan(&site, &ratings);
        let p = panels
            .get(&id)
            .unwrap_or_else(|| panic!("{name}: no panel"));
        super::panels::build(p).unwrap_or_else(|e| panic!("{name}: {e}"));
    }
}
