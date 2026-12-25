//! A contact that makes becomes one that breaks, and the other way round: the same symbol of the
//! library with the other function. Its wires, device and part stay; its numbers follow the
//! function, and go on to the next free ones when the device draws those already.

use novo_core::{Project, Result, SymbolId, SymbolInstance, Tx};
use novo_symbols::Symbol;

use crate::catalog::Catalog;
use crate::edit::{can_swap, swap_symbol};
use crate::naming::child_pin_names;

/// The library symbol with the other function: `contacts/no` for `contacts/nc`, `float_nc` for
/// `float_no`, `no_delay_on` for `nc_delay_on`.
pub fn counterpart<'a>(catalog: &'a Catalog, id: &str) -> Option<&'a Symbol> {
    let (folder, name) = id.rsplit_once('/')?;
    let other = |word: &str| match word {
        "no" => Some("nc"),
        "nc" => Some("no"),
        _ => None,
    };
    let mut words: Vec<&str> = name.split('_').collect();
    let at = words.iter().position(|w| other(w).is_some())?;
    words[at] = other(words[at])?;
    let new = catalog.get(&format!("{folder}/{}", words.join("_")))?;
    can_swap(catalog.get(id)?, new).then_some(new)
}

/// Whether one of these symbols has a counterpart.
pub fn possible(project: &Project, catalog: &Catalog, symbols: &[SymbolId]) -> bool {
    symbols
        .iter()
        .filter_map(|s| project.symbol(*s))
        .any(|s| counterpart(catalog, &s.symbol.0).is_some())
}

/// Turns each of `symbols` that has a counterpart into it. Returns those that changed.
pub fn flip(tx: &mut Tx<'_>, catalog: &Catalog, symbols: &[SymbolId]) -> Result<Vec<SymbolId>> {
    let mut done = Vec::new();
    for &id in symbols {
        let Some(was) = tx.project().symbol(id).cloned() else {
            continue;
        };
        let (Some(old), Some(new)) = (
            catalog.get(&was.symbol.0),
            counterpart(catalog, &was.symbol.0),
        ) else {
            continue;
        };
        swap_symbol(tx, id, old, new)?;
        renumber(tx, id, new)?;
        done.push(id);
    }
    Ok(done)
}

/// Gives a contact the next free numbers when another symbol of its device has one of its own.
fn renumber(tx: &mut Tx<'_>, id: SymbolId, library: &Symbol) -> Result<()> {
    let project = tx.project();
    let Some((now, device)) = project.symbol(id).and_then(|s| Some((s, s.device()?))) else {
        return Ok(());
    };
    let others = project.symbols_of_device(device);
    let taken = others
        .iter()
        .filter(|s| s.id != id)
        .flat_map(|s| &s.pins)
        .any(|p| now.pins.iter().any(|own| own.name == p.name));
    if !taken {
        return Ok(());
    }
    let defaults: Vec<&str> = library.connections.iter().map(|c| c.id.as_str()).collect();
    if let Some(names) = child_pin_names(project, device, &defaults) {
        tx.update::<SymbolInstance>(id, |s| {
            for (pin, name) in s.pins.iter_mut().zip(names) {
                pin.name = name;
            }
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use novo_core::{DeviceTag, Document, Placement, Point};

    use super::*;
    use crate::edit::{PlaceOptions, place};

    #[test]
    fn every_make_contact_of_the_library_has_its_break_contact_and_back() {
        let c = Catalog::builtin();
        for (from, to) in [
            ("iec/contacts/no", "iec/contacts/nc"),
            ("iec/contacts/no_delay_on", "iec/contacts/nc_delay_on"),
            ("iec/operators/pushbutton_no", "iec/operators/pushbutton_nc"),
            ("iec/sensors/float_no", "iec/sensors/float_nc"),
        ] {
            assert_eq!(counterpart(&c, from).unwrap().id, to);
            assert_eq!(counterpart(&c, to).unwrap().id, from);
        }
        assert!(counterpart(&c, "iec/coils/relay").is_none());
        assert!(counterpart(&c, "iec/contacts/changeover").is_none());
    }

    #[test]
    fn the_numbers_follow_and_never_double() {
        let c = Catalog::builtin();
        let mut doc = Document::new(Project::new("P"));
        let (ids, _) = doc
            .transact("draw", |tx| {
                let page = tx.add_page("1")?;
                let options = PlaceOptions {
                    parent: Some(DeviceTag::parse("-K1")?),
                    ..PlaceOptions::default()
                };
                let mut put = |key: &str, x: f64| {
                    let at = Placement::at(Point::new(x, 80.0));
                    place(tx, page, c.get(key).unwrap(), at, &options)
                };
                put("iec/coils/relay", 40.0)?;
                Ok([
                    put("iec/contacts/no", 80.0)?,
                    put("iec/contacts/no", 120.0)?,
                ])
            })
            .unwrap();
        let names = |doc: &Document, id| -> Vec<String> {
            let s: &SymbolInstance = doc.project().symbol(id).unwrap();
            s.pins.iter().map(|p| p.name.clone()).collect()
        };
        assert_eq!(names(&doc, ids[0]), ["13", "14"]);
        assert_eq!(names(&doc, ids[1]), ["23", "24"]);
        let (done, _) = doc.transact("flip", |tx| flip(tx, &c, &ids[1..])).unwrap();
        assert_eq!(done, ids[1..]);
        assert_eq!(names(&doc, ids[1]), ["21", "22"]);
        // Its own 11 and 12 are drawn already: the next free position.
        doc.transact("name", |tx| {
            tx.update::<SymbolInstance>(ids[1], |s| {
                s.pins[0].name = "11".into();
                s.pins[1].name = "12".into();
            })
        })
        .unwrap();
        doc.transact("flip", |tx| flip(tx, &c, &ids[..1])).unwrap();
        assert_eq!(names(&doc, ids[0]), ["21", "22"]);
    }
}
