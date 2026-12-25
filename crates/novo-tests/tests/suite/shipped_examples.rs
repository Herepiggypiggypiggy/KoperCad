//! The checks that run over every shipped example, over one build of each. They were separate tests
//! that each built every example again (nextest runs one process per test).

use novo_core::{Document, Project};

/// One shipped example, built.
pub struct Shipped {
    pub id: &'static str,
    pub cabinet: Option<&'static str>,
    project: Project,
}

impl Shipped {
    /// A document of its own to read or to change.
    pub fn document(&self) -> Document {
        Document::new(self.project.clone())
    }

    pub fn project(&self) -> &Project {
        &self.project
    }
}

/// Every shipped example, built once in this process, a few at a time.
pub fn examples() -> &'static [Shipped] {
    static BUILT: std::sync::LazyLock<Vec<Shipped>> = std::sync::LazyLock::new(build_all);
    &BUILT
}

fn build_all() -> Vec<Shipped> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let specs = novo_examples::all_examples(&root);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let slots: Vec<std::sync::Mutex<Option<Shipped>>> =
        specs.iter().map(|_| std::sync::Mutex::new(None)).collect();
    let workers = std::thread::available_parallelism().map_or(2, |n| n.get().min(4));
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    let Some(spec) = specs.get(i) else { break };
                    let mut doc = Document::new(Project::new(""));
                    (spec.build)(&mut doc).unwrap_or_else(|e| panic!("{}: {e}", spec.id));
                    *slots[i].lock().unwrap() = Some(Shipped {
                        id: spec.id,
                        cabinet: spec.cabinet,
                        project: doc.project().clone(),
                    });
                }
            });
        }
    });
    slots
        .into_iter()
        .map(|s| s.into_inner().unwrap().expect("every example was built"))
        .collect()
}

#[test]
fn every_shipped_example_passes_its_routing_and_3d_checks() {
    use crate::wire_geometry_3d as three_d;
    use crate::{example_cabinet_clean as clean, route_through_ducts as ducts};
    let checks: &[(&str, fn())] = &[
        (
            "drawn_lanes_of_every_example_cabinet_stay_inside_the_ducts",
            ducts::drawn_lanes_of_every_example_cabinet_stay_inside_the_ducts,
        ),
        (
            "example_cabinet_routes_stay_in_the_ducts_and_clear_of_devices",
            ducts::example_cabinet_routes_stay_in_the_ducts_and_clear_of_devices,
        ),
        (
            "no_example_gets_more_unconnected_wires",
            clean::no_example_gets_more_unconnected_wires,
        ),
        (
            "every_cable_entry_is_on_a_plate_edge_and_no_wire_leaves_the_plate",
            clean::every_cable_entry_is_on_a_plate_edge_and_no_wire_leaves_the_plate,
        ),
        (
            "a_wire_leaves_the_plate_in_3d_only_at_its_cable_entry",
            clean::a_wire_leaves_the_plate_in_3d_only_at_its_cable_entry,
        ),
        (
            "every_wire_segment_is_straight_along_an_axis",
            three_d::every_wire_segment_is_straight_along_an_axis,
        ),
        (
            "no_wire_runs_past_its_terminals_and_ducts_and_none_hangs_in_free_air",
            three_d::no_wire_runs_past_its_terminals_and_ducts_and_none_hangs_in_free_air,
        ),
        (
            "every_cable_entry_has_a_marker_where_its_wires_end",
            three_d::every_cable_entry_has_a_marker_where_its_wires_end,
        ),
        (
            "no_wire_starts_and_ends_on_one_spot",
            three_d::no_wire_starts_and_ends_on_one_spot,
        ),
    ];
    let failed: Vec<&str> = checks
        .iter()
        .filter(|(_, check)| std::panic::catch_unwind(check).is_err())
        .map(|(name, _)| *name)
        .collect();
    assert!(failed.is_empty(), "failed (messages above): {failed:?}");
}
