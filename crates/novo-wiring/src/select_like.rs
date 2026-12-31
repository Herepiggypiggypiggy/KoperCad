//! Finding what is like the selection on a page: the same symbol, part, device, circuit, wire or
//! text. A person who wants to change or move ten equal things selects one and asks for the rest.

use std::collections::BTreeSet;

use novo_core::{AnyId, DeviceId, PageId, Project, Wire};

use crate::relocate;

/// In what way things must be like the selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Like {
    /// The same symbol of the library.
    Symbol,
    /// A symbol of a device with the same part.
    Part,
    /// Another symbol of the same device: the coil and its contacts.
    Device,
    /// Everything wired to it, directly or through other parts.
    Circuit,
    /// A wire of the same colour and cross-section.
    Wire,
    /// A free text of the same size.
    Text,
}

impl Like {
    pub const ALL: [Like; 6] = [
        Like::Symbol,
        Like::Part,
        Like::Device,
        Like::Circuit,
        Like::Wire,
        Like::Text,
    ];
}

/// Two cross-sections or text heights that a person would call the same.
fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn same_wire(a: &Wire, b: &Wire) -> bool {
    let area = match (a.cross_section_mm2, b.cross_section_mm2) {
        (Some(a), Some(b)) => near(a, b),
        (None, None) => true,
        _ => false,
    };
    area && a.color == b.color
}

/// Everything on `page` that is like one of `seeds`, the seeds themselves included. Empty when no
/// seed can be compared in this way: a device without a part has no "same part".
pub fn select_like(project: &Project, page: PageId, seeds: &[AnyId], like: Like) -> Vec<AnyId> {
    let symbols = || project.symbols().filter(move |s| s.page == page);
    let seeded = || {
        seeds.iter().filter_map(|id| match *id {
            AnyId::Symbol(s) => project.symbol(s).filter(|s| s.page == page),
            _ => None,
        })
    };
    let parts_of = |d: DeviceId| project.device(d).map(|d| d.parts.as_slice());
    match like {
        Like::Symbol => {
            let keys: BTreeSet<&str> = seeded().map(|s| s.symbol.0.as_str()).collect();
            symbols()
                .filter(|s| keys.contains(s.symbol.0.as_str()))
                .map(|s| s.id.into())
                .collect()
        }
        Like::Part => {
            let wanted: Vec<_> = seeded()
                .filter_map(|s| parts_of(s.device()?)?.first().copied())
                .collect();
            symbols()
                .filter(|s| {
                    s.device()
                        .and_then(parts_of)
                        .and_then(|p| p.first())
                        .is_some_and(|p| wanted.contains(p))
                })
                .map(|s| s.id.into())
                .collect()
        }
        Like::Device => {
            let wanted: Vec<DeviceId> = seeded().filter_map(|s| s.device()).collect();
            symbols()
                .filter(|s| s.device().is_some_and(|d| wanted.contains(&d)))
                .map(|s| s.id.into())
                .collect()
        }
        Like::Circuit => {
            let circuit = relocate::gather(project, seeds, true);
            if circuit.page != Some(page) {
                return Vec::new();
            }
            let on: BTreeSet<AnyId> = circuit.items.iter().copied().collect();
            let wires = project.wires().filter(|w| {
                w.page == page
                    && w.ends()
                        .into_iter()
                        .filter_map(relocate::owner)
                        .any(|end| on.contains(&end))
            });
            let wires: Vec<AnyId> = wires.map(|w| w.id.into()).collect();
            circuit.items.into_iter().chain(wires).collect()
        }
        Like::Wire => {
            let wanted: Vec<&Wire> = seeds
                .iter()
                .filter_map(|id| match *id {
                    AnyId::Wire(w) => project.wire(w).filter(|w| w.page == page),
                    _ => None,
                })
                .collect();
            project
                .wires()
                .filter(|w| w.page == page && wanted.iter().any(|s| same_wire(s, w)))
                .map(|w| w.id.into())
                .collect()
        }
        Like::Text => {
            let free = || {
                project
                    .texts()
                    .filter(move |t| t.page == page && t.attached_to.is_none())
            };
            let wanted: Vec<f64> = free()
                .filter(|t| seeds.contains(&t.id.into()))
                .map(|t| t.height_mm)
                .collect();
            free()
                .filter(|t| wanted.iter().any(|h| near(*h, t.height_mm)))
                .map(|t| t.id.into())
                .collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use novo_core::{Document, Endpoint, Placement, Point, Result};

    use super::*;
    use crate::catalog::Catalog;
    use crate::edit::{PlaceOptions, place};

    const NO: &str = "iec/contacts/no";
    const COIL: &str = "iec/coils/relay";

    /// Two rungs of a contact over a coil, and a second page with one coil.
    fn two_rungs() -> (Document, PageId, Vec<AnyId>) {
        let c = Catalog::builtin();
        let mut doc = Document::new(Project::new("P"));
        let ((page, ids), _) = doc
            .transact("draw", |tx| {
                let one = tx.add_page("1")?;
                let two = tx.add_page("2")?;
                let mut put = |page, key: &str, x, y| {
                    let def = c.get(key).unwrap().clone();
                    let at = Placement::at(Point::new(x, y));
                    place(tx, page, &def, at, &PlaceOptions::default())
                };
                let a = put(one, NO, 60.0, 60.0)?;
                let b = put(one, COIL, 60.0, 120.0)?;
                let d = put(one, NO, 140.0, 60.0)?;
                let e = put(one, COIL, 140.0, 120.0)?;
                put(two, COIL, 60.0, 60.0)?;
                for (from, to) in [(a, b), (d, e)] {
                    tx.connect_on(one, Endpoint::pin(from, 1), Endpoint::pin(to, 0))?;
                }
                let ids = [a, b, d, e].map(AnyId::from).to_vec();
                Result::Ok((one, ids))
            })
            .unwrap();
        (doc, page, ids)
    }

    fn symbols(ids: Vec<AnyId>) -> BTreeSet<AnyId> {
        let symbol = |id: &AnyId| matches!(id, AnyId::Symbol(_));
        ids.into_iter().filter(symbol).collect()
    }

    #[test]
    fn the_same_symbol_is_found_on_this_page_only() {
        let (doc, page, ids) = two_rungs();
        let found = select_like(doc.project(), page, &ids[1..2], Like::Symbol);
        assert_eq!(symbols(found), [ids[1], ids[3]].into());
    }

    #[test]
    fn a_circuit_is_its_symbols_and_the_wires_between_them() {
        let (doc, page, ids) = two_rungs();
        let found = select_like(doc.project(), page, &ids[..1], Like::Circuit);
        assert!(found.iter().any(|id| matches!(id, AnyId::Wire(_))));
        assert_eq!(symbols(found), [ids[0], ids[1]].into());
    }

    #[test]
    fn nothing_is_like_a_device_without_a_part() {
        let (doc, page, ids) = two_rungs();
        assert!(select_like(doc.project(), page, &ids[..1], Like::Part).is_empty());
        assert!(select_like(doc.project(), page, &ids[..1], Like::Wire).is_empty());
        assert!(select_like(doc.project(), page, &[], Like::Symbol).is_empty());
    }

    #[test]
    fn wires_are_alike_in_colour_and_cross_section() {
        let (mut doc, page, _) = two_rungs();
        let wires: Vec<_> = doc.project().wires().map(|w| w.id).collect();
        let seed = [AnyId::Wire(wires[0])];
        assert_eq!(select_like(doc.project(), page, &seed, Like::Wire).len(), 2);
        doc.transact("size", |tx| {
            tx.update::<Wire>(wires[1], |w| w.cross_section_mm2 = Some(2.5))
        })
        .unwrap();
        assert_eq!(select_like(doc.project(), page, &seed, Like::Wire), seed);
    }
}
