//! Putting another symbol in the place of a drawn one: a timer coil for a coil, a contact that
//! breaks for one that makes. The device, its tag, its part and the wires stay.

use super::*;

/// Whether `new` can take the place of a drawn symbol of the kind `old`: a device part for a
/// device part of the same rank, a terminal for a terminal. A feed, an interruption point and a
/// symbol without a device keep the symbol they have.
pub fn can_swap(old: &Symbol, new: &Symbol) -> bool {
    old.id != new.id
        && match (classify(old), classify(new)) {
            (SymbolClass::Main { .. }, SymbolClass::Main { .. })
            | (SymbolClass::Child { .. }, SymbolClass::Child { .. }) => true,
            (SymbolClass::Terminal { kind: a }, SymbolClass::Terminal { kind: b }) => {
                a == b && old.bridges().len() == new.bridges().len()
            }
            _ => false,
        }
}

fn refuse(reason: String) -> ModelError {
    ModelError::Refused {
        what: "Swap symbol".into(),
        reason,
    }
}

/// Where each connection point of `old` goes on `new`: to the one with the same library name when
/// all that `wired` need one find it, else in reading order. `None` for a point without a partner.
fn partners(old: &Symbol, new: &Symbol, wired: &BTreeSet<u16>) -> Vec<Option<u16>> {
    let index = |i: usize| u16::try_from(i).ok();
    let by_name: Vec<Option<u16>> = old
        .connections
        .iter()
        .map(|c| {
            new.connections
                .iter()
                .position(|n| n.id == c.id)
                .and_then(index)
        })
        .collect();
    let found = |to: &[Option<u16>]| {
        wired
            .iter()
            .all(|p| to.get(usize::from(*p)).is_some_and(Option::is_some))
    };
    if found(&by_name) {
        return by_name;
    }
    // Reading order: from the top, and from the left at the same height.
    let order = |s: &Symbol| {
        let mut at: Vec<usize> = (0..s.connections.len()).collect();
        at.sort_by(|&a, &b| {
            let (a, b) = (s.connections[a].at, s.connections[b].at);
            a[1].total_cmp(&b[1]).then(a[0].total_cmp(&b[0]))
        });
        at
    };
    let mut to = vec![None; old.connections.len()];
    for (from, into) in order(old).into_iter().zip(order(new)) {
        to[from] = index(into);
    }
    to
}

/// Puts `new` in the place of the drawn `symbol`, a library symbol `old`. Its wires move to the
/// connection points with the same names, or in reading order when the names differ, and are
/// routed again where a point is elsewhere. Refused, with the reason, when a wire would have
/// nowhere to go or the two are not of one kind.
pub fn swap_symbol(tx: &mut Tx<'_>, symbol: SymbolId, old: &Symbol, new: &Symbol) -> Result<()> {
    let was = tx
        .project()
        .symbol(symbol)
        .ok_or(ModelError::NotFound(symbol.into()))?
        .clone();
    if !can_swap(old, new) || was.pins.len() != old.connections.len() {
        return Err(refuse(format!(
            "{} cannot take the place of {}",
            new.name, old.name
        )));
    }
    let on_this = |e: Endpoint| match e {
        Endpoint::Pin { symbol: s, pin } if s == symbol => Some(pin),
        _ => None,
    };
    let wires: Vec<Wire> = tx
        .project()
        .wires()
        .filter(|w| w.ends().into_iter().any(|e| on_this(e).is_some()))
        .cloned()
        .collect();
    let mut wired: BTreeSet<u16> = wires
        .iter()
        .flat_map(|w| w.ends())
        .filter_map(on_this)
        .collect();
    wired.extend(was.feeds.iter().map(|f| f.pin));
    let to = partners(old, new, &wired);
    let goes = |pin: u16| to.get(usize::from(pin)).copied().flatten();
    if wired.iter().any(|p| goes(*p).is_none()) {
        return Err(refuse(format!(
            "{} has {} connection points and {} of this symbol are in use",
            new.name,
            new.connections.len(),
            wired.len()
        )));
    }

    let mut pins = model_pins(new);
    let own_names = was
        .pins
        .iter()
        .zip(&old.connections)
        .any(|(p, c)| p.name != c.id);
    // A contact that makes ends in 3 and 4, one that breaks in 1 and 2: the position on the
    // device stays and the last digit follows the symbol. Other names are kept where the
    // library names agree.
    for (from, into) in to.iter().enumerate() {
        let Some(into) = into.map(usize::from) else {
            continue;
        };
        let (kept, default) = (&was.pins[from].name, &new.connections[into].id);
        if *default == old.connections[from].id {
            pins[into].name.clone_from(kept);
        } else if own_names {
            match same_position(kept, default) {
                Some(name) => pins[into].name = name,
                // A name a person typed, such as `X5`, says nothing about the function.
                None if *kept != old.connections[from].id => pins[into].name.clone_from(kept),
                None => {}
            }
        }
    }
    let (bridges, pass_through) = model_groups(new);
    let mut feeds = was.feeds.clone();
    for f in &mut feeds {
        f.pin = goes(f.pin).unwrap_or(f.pin);
    }
    feeds.sort_by_key(|f| f.pin);
    // Wires hold on to a point by its number. Until they have moved, the symbol has its new points
    // and enough spare ones for the old numbers.
    let count = pins.len();
    let mut both = pins.clone();
    while both.len() < was.pins.len() {
        both.push(was.pins[both.len()].clone());
    }
    tx.update::<SymbolInstance>(symbol, |s| {
        s.symbol = novo_core::SymbolKey(new.id.clone());
        s.pins = both;
        s.bridges = bridges;
        s.pass_through = pass_through;
        s.feeds = feeds;
    })?;
    let moved = |e: Endpoint| match on_this(e).and_then(goes) {
        Some(pin) => Endpoint::Pin { symbol, pin },
        None => e,
    };
    for w in &wires {
        let (from, into) = (moved(w.from), moved(w.to));
        if (from, into) != (w.from, w.to) {
            tx.update::<Wire>(w.id, |w| (w.from, w.to) = (from, into))?;
        }
    }
    tx.update::<SymbolInstance>(symbol, |s| s.pins.truncate(count))?;

    // Only a wire whose point really moved gets a new route.
    let at = |pin: u16| was.pin_position(pin);
    let now = tx.project().symbol(symbol).cloned();
    let shifted: Vec<WireId> = wires
        .iter()
        .filter(|w| {
            w.ends().into_iter().filter_map(on_this).any(|pin| {
                let new_at = goes(pin).and_then(|p| now.as_ref()?.pin_position(p));
                match (at(pin), new_at) {
                    (Some(a), Some(b)) => (a.x - b.x).hypot(a.y - b.y) > EPS,
                    _ => true,
                }
            })
        })
        .map(|w| w.id)
        .collect();
    for &w in &shifted {
        tx.update::<Wire>(w, |w| w.route.clear())?;
    }
    for &w in &shifted {
        reroute(tx, w)?;
    }
    Ok(())
}

/// `13` for a contact whose library name ends in 1 is `11`: the position with the new function.
/// `None` when either is not such a number.
fn same_position(kept: &str, default: &str) -> Option<String> {
    let digits = |s: &str| s.len() == 2 && s.bytes().all(|b| b.is_ascii_digit());
    (digits(kept) && digits(default)).then(|| format!("{}{}", &kept[..1], &default[1..]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Catalog;
    use novo_core::Document;

    struct Drawn {
        doc: Document,
        page: PageId,
        coil: SymbolId,
        contact: SymbolId,
        wire: WireId,
    }

    /// The contact 13/14 of -K1 above the coil of -K2, wired.
    fn drawn(c: &Catalog) -> Drawn {
        let get = |id: &str| c.get(id).unwrap().clone();
        let mut doc = Document::new(Project::new("P"));
        let ((page, coil, contact, wire), _) = doc
            .transact("draw", |tx| {
                let page = tx.add_page("1")?;
                let none = PlaceOptions::default();
                let at = |x, y| Placement::at(Point::new(x, y));
                place(tx, page, &get("iec/coils/relay"), at(120.0, 120.0), &none)?;
                let parent = PlaceOptions {
                    parent: Some(DeviceTag::parse("-K1").unwrap()),
                    ..PlaceOptions::default()
                };
                let no = get("iec/contacts/no");
                let contact = place(tx, page, &no, at(60.0, 60.0), &parent)?;
                let coil = place(tx, page, &get("iec/coils/relay"), at(60.0, 120.0), &none)?;
                let ends = |tx: &Tx<'_>, s, low: bool| {
                    let sym = tx.project().symbol(s).unwrap();
                    let y = |i: &u16| sym.pin_position(*i).unwrap().y;
                    let pins = 0..sym.pins.len() as u16;
                    let pin = if low {
                        pins.max_by(|a, b| y(a).total_cmp(&y(b)))
                    } else {
                        pins.min_by(|a, b| y(a).total_cmp(&y(b)))
                    };
                    Endpoint::Pin {
                        symbol: s,
                        pin: pin.unwrap(),
                    }
                };
                let (a, b) = (ends(tx, contact, true), ends(tx, coil, false));
                let wire = tx.connect(a, b)?;
                Ok((page, coil, contact, wire))
            })
            .unwrap();
        Drawn {
            doc,
            page,
            coil,
            contact,
            wire,
        }
    }

    fn names(doc: &Document, s: SymbolId) -> Vec<String> {
        let s = doc.project().symbol(s).unwrap();
        s.pins.iter().map(|p| p.name.clone()).collect()
    }

    #[test]
    fn a_contact_that_breaks_takes_the_place_of_one_that_makes() {
        let c = Catalog::builtin();
        let mut d = drawn(&c);
        let (no, nc) = (
            c.get("iec/contacts/no").unwrap(),
            c.get("iec/contacts/nc").unwrap(),
        );
        assert_eq!(names(&d.doc, d.contact), ["13", "14"]);
        let role = d.doc.project().symbol(d.contact).unwrap().role.clone();
        d.doc
            .transact("swap", |tx| swap_symbol(tx, d.contact, no, nc))
            .unwrap();
        let p = d.doc.project();
        let now = p.symbol(d.contact).unwrap();
        assert_eq!(now.symbol.0, "iec/contacts/nc");
        assert_eq!(now.role, role, "still a contact of -K1");
        let ends: Vec<char> = names(&d.doc, d.contact)
            .iter()
            .filter_map(|n| n.chars().last())
            .collect();
        assert_eq!(ends, ['1', '2']);
        // The wire still joins the lower point of the contact and the coil, without a corner.
        let points = crate::geometry::wire_points(p, d.wire).unwrap();
        assert!(points.windows(2).all(|w| (w[0].x - w[1].x).abs() < 1e-9));
        let [a, b] = p.wire(d.wire).unwrap().ends();
        assert!(matches!(a, Endpoint::Pin { symbol, .. } if symbol == d.contact));
        assert!(matches!(b, Endpoint::Pin { symbol, .. } if symbol == d.coil));
        d.doc.undo().unwrap();
        assert_eq!(names(&d.doc, d.contact), ["13", "14"]);
    }

    #[test]
    fn a_typed_name_of_a_connection_point_stays() {
        let c = Catalog::builtin();
        let mut d = drawn(&c);
        let (no, nc) = (
            c.get("iec/contacts/no").unwrap(),
            c.get("iec/contacts/nc").unwrap(),
        );
        d.doc
            .transact("name", |tx| {
                tx.update::<SymbolInstance>(d.contact, |s| s.pins[0].name = "X5".into())
            })
            .unwrap();
        d.doc
            .transact("swap", |tx| swap_symbol(tx, d.contact, no, nc))
            .unwrap();
        assert!(names(&d.doc, d.contact).contains(&"X5".to_owned()));
    }

    #[test]
    fn only_symbols_of_one_kind_change_places() {
        let c = Catalog::builtin();
        let mut d = drawn(&c);
        let get = |id: &str| c.get(id).unwrap();
        let (coil, contact) = (get("iec/coils/relay"), get("iec/contacts/no"));
        assert!(!can_swap(coil, contact) && !can_swap(coil, coil));
        let refused = d
            .doc
            .transact("swap", |tx| swap_symbol(tx, d.coil, coil, contact));
        assert!(refused.is_err());
        let shown = d.doc.project().page_contents(d.page).symbols.len();
        assert_eq!(shown, 3, "nothing changed");
    }

    #[test]
    fn every_symbol_that_may_change_places_keeps_its_wires_or_says_why_not() {
        let c = Catalog::builtin();
        for (which, id) in [(0, "iec/contacts/no"), (1, "iec/coils/relay")] {
            let old = c.get(id).unwrap();
            let mut swapped = 0;
            for new in c.library().iter().filter(|n| can_swap(old, n)) {
                let mut d = drawn(&c);
                let symbol = [d.contact, d.coil][which];
                let done = d
                    .doc
                    .transact("swap", |tx| swap_symbol(tx, symbol, old, new));
                if done.is_err() {
                    continue;
                }
                swapped += 1;
                let ends = d.doc.project().wire(d.wire).unwrap().ends();
                assert!(
                    ends.iter()
                        .any(|e| matches!(e, Endpoint::Pin { symbol: s, .. } if *s == symbol)),
                    "{}",
                    new.id
                );
            }
            assert!(swapped > 2, "{id}: {swapped}");
        }
    }
}
