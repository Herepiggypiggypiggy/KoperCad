//! The short names of rails and ducts on one plate: `R1`, `R2`, ... for DIN
//! rails and `D1`, `D2`, ... for wiring ducts, counted from the top left
//! (top to bottom, then left to right, then model order). The plate drawing,
//! the cut list, the assembly checklist, the kitting list and the drill plan
//! ("Rail 1", "Duct 1") all count the same way, so a bar on the saw bench
//! can be found on the drawing.

use std::collections::BTreeMap;

use crate::{Duct, Rail};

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

/// `R1`, `R2`, ... by rail id.
pub fn rail_marks(rails: &[Rail]) -> BTreeMap<u64, String> {
    order(rails, |r| (r.y, r.x, r.id))
        .into_iter()
        .enumerate()
        .map(|(n, i)| (rails[i].id, format!("R{}", n + 1)))
        .collect()
}

/// `D1`, `D2`, ... by duct id.
pub fn duct_marks(ducts: &[Duct]) -> BTreeMap<u64, String> {
    order(ducts, |d| (d.y, d.x, d.id))
        .into_iter()
        .enumerate()
        .map(|(n, i)| (ducts[i].id, format!("D{}", n + 1)))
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
        assert_eq!(marks[&3], "R1");
        assert_eq!(marks[&5], "R2");
        assert_eq!(marks[&9], "R3");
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
        assert_eq!((marks[&2].as_str(), marks[&8].as_str()), ("D1", "D2"));
    }
}
