//! Another contact of the same device: which ones a drawn contact can be, and giving it one.
//!
//! A contact is drawn with the next free numbers. On site another pair is easier to reach, or the
//! free one is needed for something else; then two contacts change their numbers and the wires stay
//! where they are.

use novo_core::{DeviceId, Project, Result, SymbolId, SymbolInstance, Tx, natural_cmp};

use crate::function::{ContactKind, Functions};
use crate::index::XrefIndex;

/// A contact the selected one can be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContactChoice {
    /// Its connection numbers in order: `23`, `24`.
    pub pins: Vec<String>,
    /// The symbol that draws it now, which takes the numbers of the selected one in return.
    /// `None` for a free contact.
    pub used_by: Option<SymbolId>,
}

impl ContactChoice {
    /// `23-24`, `11-12-14`.
    pub fn name(&self) -> String {
        self.pins.join("-")
    }
}

/// The names of the pins of `symbol` in order.
fn sorted(symbol: &SymbolInstance) -> Vec<String> {
    let mut names: Vec<String> = symbol.pins.iter().map(|p| p.name.clone()).collect();
    names.sort_by(|a, b| natural_cmp(a, b));
    names
}

fn kind(functions: &dyn Functions, symbol: &SymbolInstance) -> ContactKind {
    ContactKind::classify(functions.function(&symbol.symbol), &symbol.symbol)
}

/// The full function (`contact.no.delay_on`), or the symbol's key without a library. A delayed
/// contact and a plain one never exchange numbers.
fn function_of(functions: &dyn Functions, symbol: &SymbolInstance) -> String {
    let function = functions.function(&symbol.symbol);
    function.unwrap_or(&symbol.symbol.0).to_owned()
}

/// The device `symbol` is a contact of, with the kind of contact.
fn contact_of(
    project: &Project,
    functions: &dyn Functions,
    symbol: SymbolId,
) -> Option<(DeviceId, ContactKind)> {
    let s = project.symbol(symbol)?;
    let kind = kind(functions, s);
    (kind != ContactKind::Other && s.pins.len() > 1).then_some((s.device()?, kind))
}

/// Whether `symbol` is a contact, so that [`contact_choices`] has something to say about it.
pub fn is_contact(project: &Project, functions: &dyn Functions, symbol: SymbolId) -> bool {
    contact_of(project, functions, symbol).is_some()
}

/// The other contacts of the device of `symbol` of the same kind: first the free ones its part has,
/// then those drawn elsewhere, each in the order of their numbers.
pub fn contact_choices(
    project: &Project,
    functions: &dyn Functions,
    index: &XrefIndex,
    symbol: SymbolId,
) -> Vec<ContactChoice> {
    let (Some((device, kind)), Some(me)) = (
        contact_of(project, functions, symbol),
        project.symbol(symbol),
    ) else {
        return Vec::new();
    };
    let mine = sorted(me);
    let others = project.symbols_of_device(device);
    let mut free: Vec<Vec<String>> = others
        .iter()
        .filter_map(|s| index.label(s.id))
        .flat_map(|l| l.spare)
        // The part's spare contacts are plain ones: none for a delayed contact.
        .filter(|row| row.kind == kind && !function_of(functions, me).contains("delay"))
        .map(|row| {
            row.pins
                .split([' ', '-'])
                .filter(|p| !p.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .collect();
    free.retain(|pins: &Vec<String>| pins.len() == mine.len());
    let mut drawn: Vec<(Vec<String>, SymbolId)> = others
        .iter()
        .filter(|s| s.id != symbol && function_of(functions, s) == function_of(functions, me))
        .map(|s| (sorted(s), s.id))
        .filter(|(pins, _)| pins.len() == mine.len() && *pins != mine)
        .collect();
    let by_first = |a: &[String], b: &[String]| natural_cmp(&a[0], &b[0]);
    free.sort_by(|a, b| by_first(a, b));
    free.dedup();
    drawn.sort_by(|a, b| by_first(&a.0, &b.0).then(a.1.cmp(&b.1)));
    let free = free.into_iter().map(|pins| (pins, None));
    let drawn = drawn.into_iter().map(|(pins, by)| (pins, Some(by)));
    free.chain(drawn)
        .map(|(pins, used_by)| ContactChoice { pins, used_by })
        .collect()
}

/// Gives the pins of `symbol` the names of `pins`, lowest to lowest.
fn rename(symbol: &mut SymbolInstance, pins: &[String]) {
    let mut order: Vec<usize> = (0..symbol.pins.len()).collect();
    order.sort_by(|&a, &b| natural_cmp(&symbol.pins[a].name, &symbol.pins[b].name));
    for (i, name) in order.into_iter().zip(pins) {
        symbol.pins[i].name.clone_from(name);
    }
}

/// Makes `symbol` the contact of `choice`. The contact that was drawn with those numbers takes the
/// old ones of `symbol`. Wires, texts and places stay as they are.
pub fn use_contact(tx: &mut Tx<'_>, symbol: SymbolId, choice: &ContactChoice) -> Result<()> {
    let was = tx.project().symbol(symbol).map(sorted).unwrap_or_default();
    tx.update(symbol, |s: &mut SymbolInstance| rename(s, &choice.pins))?;
    if let Some(other) = choice.used_by {
        tx.update(other, |s: &mut SymbolInstance| rename(s, &was))?;
    }
    Ok(())
}

/// Hands the numbers that the contacts of `device` have on the drawing to the same contacts in the
/// order they are read: page after page, from left to right, then from top to bottom. Every kind of
/// contact keeps its own numbers. How many contacts changed.
pub fn order_contacts(
    tx: &mut Tx<'_>,
    functions: &dyn Functions,
    device: DeviceId,
) -> Result<usize> {
    let project = tx.project();
    let pages: Vec<_> = project.pages_in_order().iter().map(|p| p.id).collect();
    let mut kinds: Vec<(String, usize, Vec<SymbolId>)> = Vec::new();
    for s in project.symbols_of_device(device) {
        if contact_of(project, functions, s.id).is_none() {
            continue;
        }
        let kind = function_of(functions, s);
        let poles = s.pins.len();
        match kinds.iter_mut().find(|k| (&k.0, k.1) == (&kind, poles)) {
            Some(k) => k.2.push(s.id),
            None => kinds.push((kind, poles, vec![s.id])),
        }
    }
    let mut renames: Vec<(SymbolId, Vec<String>)> = Vec::new();
    for (_, _, mut symbols) in kinds {
        let place = |id: &SymbolId| {
            let s = project.symbol(*id);
            let at = s.map_or((f64::MAX, f64::MAX), |s| {
                (s.placement.origin.x, s.placement.origin.y)
            });
            let page = s.and_then(|s| pages.iter().position(|p| *p == s.page));
            (page.unwrap_or(usize::MAX), at)
        };
        symbols.sort_by(|a, b| {
            let ((pa, a), (pb, b)) = (place(a), place(b));
            pa.cmp(&pb)
                .then(a.0.total_cmp(&b.0))
                .then(a.1.total_cmp(&b.1))
        });
        let mut numbers: Vec<Vec<String>> = symbols
            .iter()
            .filter_map(|s| project.symbol(*s).map(sorted))
            .collect();
        let old = numbers.clone();
        numbers.sort_by(|a, b| natural_cmp(&a[0], &b[0]));
        let changed = symbols.into_iter().zip(numbers).zip(old);
        renames.extend(changed.filter(|((_, n), o)| n != o).map(|(r, _)| r));
    }
    for (symbol, pins) in &renames {
        tx.update(*symbol, |s: &mut SymbolInstance| rename(s, pins))?;
    }
    Ok(renames.len())
}

#[cfg(test)]
mod tests {
    use novo_core::{DeviceTag, Document, Pin, Placement, Point, SymbolRole, Value};

    use super::*;
    use crate::FromKey;

    /// `-K1` with a coil and make contacts drawn with these numbers, top pin first.
    fn relay(contacts: &[[&str; 2]], make: Option<i64>) -> (Document, Vec<SymbolId>) {
        let mut doc = Document::default();
        let ids = doc
            .transact("Draw", |tx| {
                let page = tx.add_page("1")?;
                let k1 = tx.add_device(DeviceTag::parse("-K1")?, "")?;
                if let Some(n) = make {
                    tx.set_property(k1, "contacts.no", Some(Value::Int(n)))?;
                }
                let pin = |name: &str, y| Pin::new(name, 0.0, y);
                let mut at = 0.0;
                let mut put = |tx: &mut Tx<'_>, key: &str, pins: [&str; 2], main| {
                    at += 40.0;
                    tx.place_symbol(
                        page,
                        key,
                        Placement::at(Point::new(at, 100.0)),
                        vec![pin(pins[0], -8.0), pin(pins[1], 8.0)],
                        SymbolRole::Device { device: k1, main },
                    )
                };
                put(tx, "iec/coils/relay", ["A1", "A2"], true)?;
                contacts
                    .iter()
                    .map(|pins| put(tx, "iec/contacts/no", *pins, false))
                    .collect::<Result<Vec<_>>>()
            })
            .unwrap()
            .0;
        (doc, ids)
    }

    fn choices(doc: &Document, symbol: SymbolId) -> Vec<(String, bool)> {
        let p = doc.project();
        contact_choices(p, &FromKey, &XrefIndex::build(p, &FromKey), symbol)
            .iter()
            .map(|c| (c.name(), c.used_by.is_some()))
            .collect()
    }

    fn pins(doc: &Document, symbol: SymbolId) -> Vec<String> {
        let s = doc.project().symbol(symbol).unwrap();
        s.pins.iter().map(|p| p.name.clone()).collect()
    }

    #[test]
    fn the_free_contacts_come_first_and_then_the_drawn_ones() {
        let (doc, ids) = relay(&[["13", "14"], ["23", "24"]], Some(4));
        assert_eq!(
            choices(&doc, ids[0]),
            [
                ("33-34".to_owned(), false),
                ("43-44".to_owned(), false),
                ("23-24".to_owned(), true)
            ]
        );
    }

    #[test]
    fn a_device_that_does_not_say_what_it_has_offers_the_drawn_ones_only() {
        let (doc, ids) = relay(&[["13", "14"], ["23", "24"]], None);
        assert_eq!(choices(&doc, ids[1]), [("13-14".to_owned(), true)]);
    }

    #[test]
    fn a_coil_is_not_a_contact() {
        let (doc, _) = relay(&[["13", "14"]], Some(4));
        let coil = doc
            .project()
            .symbols()
            .find(|s| s.symbol.0.contains("coil"))
            .unwrap();
        assert!(!is_contact(doc.project(), &FromKey, coil.id));
        assert!(choices(&doc, coil.id).is_empty());
    }

    #[test]
    fn two_contacts_exchange_their_numbers_and_one_undo_brings_them_back() {
        // The second one is wired from below: its higher number is on top and stays there.
        let (mut doc, ids) = relay(&[["13", "14"], ["24", "23"]], Some(2));
        let p = doc.project();
        let choice = contact_choices(p, &FromKey, &XrefIndex::build(p, &FromKey), ids[0]).remove(0);
        assert_eq!(choice.used_by, Some(ids[1]));
        doc.transact("Use contact", |tx| use_contact(tx, ids[0], &choice))
            .unwrap();
        assert_eq!(pins(&doc, ids[0]), ["23", "24"]);
        assert_eq!(pins(&doc, ids[1]), ["14", "13"]);
        let _ = doc.undo();
        assert_eq!(pins(&doc, ids[0]), ["13", "14"]);
        assert_eq!(pins(&doc, ids[1]), ["24", "23"]);
    }

    #[test]
    fn the_numbers_follow_the_reading_order_and_no_number_is_new() {
        // Drawn from left to right with 33, 13 (upside down) and 23.
        let (mut doc, ids) = relay(&[["33", "34"], ["14", "13"], ["23", "24"]], None);
        let device = doc.project().symbol(ids[0]).unwrap().device().unwrap();
        let (changed, _) = doc
            .transact("Order", |tx| order_contacts(tx, &FromKey, device))
            .unwrap();
        assert_eq!(changed, 3);
        assert_eq!(pins(&doc, ids[0]), ["13", "14"]);
        assert_eq!(pins(&doc, ids[1]), ["24", "23"]);
        assert_eq!(pins(&doc, ids[2]), ["33", "34"]);
        let (again, _) = doc
            .transact("Order", |tx| order_contacts(tx, &FromKey, device))
            .unwrap();
        assert_eq!(again, 0);
    }

    #[test]
    fn a_timed_contact_never_takes_the_numbers_of_a_plain_one() {
        let (mut doc, ids) = relay(&[["17", "18"], ["13", "14"]], None);
        doc.transact("timed", |tx| {
            tx.update(ids[0], |s: &mut SymbolInstance| {
                s.symbol.0 = "iec/contacts/no_delay_on".into();
            })
        })
        .unwrap();
        assert_eq!(choices(&doc, ids[0]), []);
        assert_eq!(choices(&doc, ids[1]), []);
        let device = doc.project().symbol(ids[0]).unwrap().device().unwrap();
        let (changed, _) = doc
            .transact("Order", |tx| order_contacts(tx, &FromKey, device))
            .unwrap();
        assert_eq!(changed, 0);
    }
}
