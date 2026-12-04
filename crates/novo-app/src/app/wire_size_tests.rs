//! Wire thickness in the 3D cabinet follows the current: a wire with no
//! section is drawn at the section its load needs.

fn example() -> (novo_core::Project, novo_core::StructureId) {
    let mut doc = crate::backend::new_document("Example").unwrap();
    super::example::build_example(&mut doc).unwrap();
    let ids: Vec<_> = doc.project().wires().map(|w| w.id).collect();
    doc.transact("Clear sections", |tx| {
        for id in ids {
            tx.update::<novo_core::Wire>(id, |w| w.cross_section_mm2 = None)?;
        }
        Ok(())
    })
    .unwrap();
    let project = doc.into_project();
    let cab = project
        .all::<novo_core::Structure>()
        .find(|s| s.enclosure)
        .map(|s| s.id)
        .unwrap();
    (project, cab)
}

#[test]
fn wires_without_a_section_are_drawn_at_the_section_the_load_needs() {
    let (p, cab) = example();
    let drawn = novo_view3d::build::model::wires(&p, cab);
    let sizes = novo_checks::wire_size::size_wires(
        &p,
        &p.netlist(),
        &novo_checks::calc::tables::TableSet::builtin(),
    );
    let with_diameter: Vec<_> = drawn.iter().filter(|w| w.diameter_mm.is_some()).collect();
    assert!(!with_diameter.is_empty(), "no power wire got a thickness");
    for w in with_diameter {
        let need = sizes
            .get(novo_core::WireId::from(w.id))
            .and_then(|s| s.required_mm2)
            .expect("sized");
        assert_eq!(
            w.diameter_mm,
            novo_routing::model::wire_diameter_mm(Some(need))
        );
    }
}

#[test]
fn a_stated_section_still_decides_the_thickness() {
    let (mut p, cab) = example();
    let id = p.wires().next().unwrap().id;
    let mut doc = novo_core::Document::new(p);
    doc.transact("Section", |tx| {
        tx.update::<novo_core::Wire>(id, |w| w.cross_section_mm2 = Some(95.0))
    })
    .unwrap();
    p = doc.into_project();
    let drawn = novo_view3d::build::model::wires(&p, cab);
    if let Some(w) = drawn.iter().find(|w| w.id == id.raw()) {
        assert_eq!(
            w.diameter_mm,
            novo_routing::model::wire_diameter_mm(Some(95.0))
        );
    }
}

#[test]
fn a_thin_protective_wire_next_to_thick_phases_is_a_check_error_and_a_thick_one_is_not() {
    use novo_core::PotentialKind;
    let (p, _) = example();
    let netlist = p.netlist();
    let pe_wires: Vec<novo_core::WireId> = p
        .wires()
        .filter(|w| {
            netlist
                .net_of_wire(w)
                .and_then(|n| netlist.net(n).potential())
                .and_then(|pid| p.potential(pid))
                .is_some_and(|pot| pot.kind == PotentialKind::ProtectiveEarth)
        })
        .map(|w| w.id)
        .collect();
    assert!(
        !pe_wires.is_empty(),
        "the example has protective earth wires"
    );
    let phases: Vec<_> = p
        .wires()
        .filter(|w| !pe_wires.contains(&w.id))
        .map(|w| w.id)
        .collect();
    let with = |pe_mm2: f64| {
        let mut doc = novo_core::Document::new(p.clone());
        let (pe, ph) = (pe_wires.clone(), phases.clone());
        doc.transact("Sections", |tx| {
            for id in ph {
                tx.update::<novo_core::Wire>(id, |w| w.cross_section_mm2 = Some(6.0))?;
            }
            for id in pe {
                tx.update::<novo_core::Wire>(id, |w| w.cross_section_mm2 = Some(pe_mm2))?;
            }
            Ok(())
        })
        .unwrap();
        doc.into_project()
    };
    let flagged = |project: &novo_core::Project| -> Vec<novo_core::WireId> {
        novo_checks::check(project)
            .into_iter()
            .filter(|p| p.kind == novo_checks::ProblemKind::ProtectiveConductor)
            .flat_map(|p| p.at)
            .filter_map(|a| match a {
                novo_core::AnyId::Wire(w) => Some(w),
                _ => None,
            })
            .collect()
    };
    let thin = with(1.5);
    let sizes = novo_checks::wire_size::size_wires(
        &thin,
        &thin.netlist(),
        &novo_checks::calc::tables::TableSet::builtin(),
    );
    assert!(
        sizes
            .conductors
            .values()
            .any(|c| c.verdict == novo_checks::wire_size::Verdict::Undersized
                && (c.required_mm2 - 6.0).abs() < 1e-9),
        "{:?}",
        sizes.conductors
    );
    assert!(!flagged(&thin).is_empty());
    assert!(flagged(&with(6.0)).is_empty());
}
