//! The names of rails, ducts and busbars: "Rail 1", "Duct 2", "Busbar 1", counted per kind on
//! each plate from the top left (top to bottom, then left to right, then model order). Every list,
//! drawing and screen takes its names from here, so one piece has one name everywhere (B7-44).

use std::collections::BTreeMap;

use novo_core::{Project, RailKind, StructureId};

use crate::{Duct, Rail};

pub fn rail_name(n: usize) -> String {
    format!("Rail {n}")
}

pub fn duct_name(n: usize) -> String {
    format!("Duct {n}")
}

pub fn busbar_name(n: usize) -> String {
    format!("Busbar {n}")
}

/// The name of every rail, duct and busbar of one enclosure's plate, by id.
pub fn structure_names(project: &Project, structure: StructureId) -> BTreeMap<u64, String> {
    let all: Vec<&novo_core::Rail> = project
        .all::<novo_core::Rail>()
        .filter(|r| r.structure == structure)
        .collect();
    let (mut rail, mut duct, mut bar) = (0, 0, 0);
    order(&all, |r| (r.y, r.x, r.id.raw()))
        .into_iter()
        .map(|i| {
            let name = match all[i].kind {
                RailKind::DinRail => {
                    rail += 1;
                    rail_name(rail)
                }
                RailKind::Duct => {
                    duct += 1;
                    duct_name(duct)
                }
                RailKind::Busbar => {
                    bar += 1;
                    busbar_name(bar)
                }
            };
            (all[i].id.raw(), name)
        })
        .collect()
}

fn order<T>(items: &[T], key: impl Fn(&T) -> (f64, f64, u64)) -> Vec<usize> {
    let mut at: Vec<usize> = (0..items.len()).collect();
    at.sort_by(|&a, &b| {
        let (ka, kb) = (key(&items[a]), key(&items[b]));
        ka.0.total_cmp(&kb.0)
            .then(ka.1.total_cmp(&kb.1))
            .then(ka.2.cmp(&kb.2))
    });
    at
}

/// "Rail 1", "Rail 2", ... by rail id.
pub fn rail_marks(rails: &[Rail]) -> BTreeMap<u64, String> {
    order(rails, |r| (r.y, r.x, r.id))
        .into_iter()
        .enumerate()
        .map(|(n, i)| (rails[i].id, rail_name(n + 1)))
        .collect()
}

/// "Duct 1", "Duct 2", ... by duct id.
pub fn duct_marks(ducts: &[Duct]) -> BTreeMap<u64, String> {
    order(ducts, |d| (d.y, d.x, d.id))
        .into_iter()
        .enumerate()
        .map(|(n, i)| (ducts[i].id, duct_name(n + 1)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_count_from_the_top_left_and_ignore_model_order() {
        let rail = |id: u64, x: f64, y: f64| Rail {
            id,
            x,
            y,
            length: 300.0,
            vertical: false,
        };
        // Model order 9, 3, 5; on the plate 3 is above 5, which is left of 9.
        let marks = rail_marks(&[
            rail(9, 200.0, 100.0),
            rail(3, 50.0, 40.0),
            rail(5, 10.0, 100.0),
        ]);
        assert_eq!(marks[&3], "Rail 1");
        assert_eq!(marks[&5], "Rail 2");
        assert_eq!(marks[&9], "Rail 3");
    }

    #[test]
    fn equal_positions_fall_back_to_the_model_id() {
        let duct = |id: u64| Duct {
            id,
            x: 10.0,
            y: 10.0,
            length: 100.0,
            width: 30.0,
            vertical: false,
        };
        let marks = duct_marks(&[duct(8), duct(2)]);
        assert_eq!(
            (marks[&2].as_str(), marks[&8].as_str()),
            ("Duct 1", "Duct 2")
        );
    }
}
