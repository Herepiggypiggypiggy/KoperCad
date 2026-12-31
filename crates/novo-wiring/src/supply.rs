//! Supply at each device: a potential feed of its own at the same connection point of every selected
//! device, such as 0 V at A2 of each coil, instead of one line that runs past all of them.

use novo_core::{Endpoint, ModelError, Placement, Point, Project, Result, Rotation, Tx};

use crate::catalog::Catalog;
use crate::edit::{PlaceOptions, find_or_add_potential, place};
use crate::geometry::endpoint_direction;
use crate::potential::{FEED_PE_SYMBOL, FEED_SYMBOL, PotentialSpec, draws_as_earth};
use crate::relocate::free_gap;

/// How far the pin of a feed is from its origin, in mm.
const FEED_PIN: f64 = 8.0;

fn refused(reason: impl Into<String>) -> ModelError {
    ModelError::Refused {
        what: "Supply at each device".into(),
        reason: reason.into(),
    }
}

/// The potentials that can be given: those of the project by name, then the usual ones it lacks.
pub fn choices(project: &Project) -> Vec<PotentialSpec> {
    let mut own: Vec<PotentialSpec> = project
        .potentials()
        .map(|p| PotentialSpec::new(&p.name, p.kind, p.voltage))
        .collect();
    own.sort_by(|a, b| novo_core::natural_cmp(&a.name, &b.name));
    let bare = |s: &str| s.replace(' ', "").to_lowercase();
    for chip in crate::potential_menu::chips() {
        if !own.iter().any(|p| bare(&p.name) == bare(&chip.name)) {
            own.push(chip);
        }
    }
    own
}

/// Draws a feed of `spec` at every point; how many. A point that has this potential already gets
/// none; one that belongs to another potential is refused, since that would be a short.
pub fn feed_each(
    tx: &mut Tx<'_>,
    catalog: &Catalog,
    points: &[Endpoint],
    spec: &PotentialSpec,
) -> Result<usize> {
    let potential = find_or_add_potential(tx, &spec.name, spec.kind, spec.voltage)?;
    let key = match draws_as_earth(spec.kind) {
        true => FEED_PE_SYMBOL,
        false => FEED_SYMBOL,
    };
    let art = catalog
        .get(key)
        .ok_or_else(|| refused("the library has no supply symbol"))?;
    let mut drawn = 0;
    for &end in points {
        let nets = tx.project().netlist();
        let defined = nets
            .net_of(end)
            .map(|n| nets.net(n).defined.clone())
            .unwrap_or_default();
        if defined.contains(&potential) {
            continue;
        }
        if let Some(other) = defined.first() {
            let other = tx.project().potential(*other);
            let other = other.map_or("another potential", |p| p.name.as_str());
            return Err(refused(format!(
                "that would short {other} and {}",
                spec.name
            )));
        }
        let symbol = match end {
            Endpoint::Pin { symbol, .. } => tx.project().symbol(symbol),
            _ => None,
        };
        let page = symbol
            .map(|s| s.page)
            .ok_or_else(|| refused("a device is gone"))?;
        let at = tx.project().endpoint_position(end);
        let way = endpoint_direction(tx.project(), end).map(|d| d.vector());
        let (Some(at), Some(way)) = (at, way) else {
            return Err(refused("a connection point has no free side"));
        };
        let rotation = [Rotation::R0, Rotation::R90, Rotation::R180, Rotation::R270]
            .into_iter()
            .find(|r| {
                let up = r.apply(Point::new(0.0, -1.0));
                (up.x - way.x).abs() < 1e-9 && (up.y - way.y).abs() < 1e-9
            })
            .unwrap_or_default();
        let spot = |gap: f64| Placement {
            origin: Point::new(
                at.x + way.x * (gap + FEED_PIN),
                at.y + way.y * (gap + FEED_PIN),
            ),
            rotation,
            mirrored: false,
        };
        let gap = free_gap(tx.project(), catalog, page, art, end, &spot).ok_or_else(|| {
            refused(format!(
                "no room for {} beside one of the points",
                spec.name
            ))
        })?;
        let options = PlaceOptions {
            potential: Some(potential),
            auto_connect: false,
            ..PlaceOptions::default()
        };
        let feed = place(tx, page, art, spot(gap), &options)?;
        tx.connect_on(page, end, Endpoint::pin(feed, 0))?;
        drawn += 1;
    }
    novo_terminals::mark_earthed(tx)?;
    Ok(drawn)
}

#[cfg(test)]
mod tests {
    use novo_core::{Document, PotentialKind, SymbolId, SymbolRole};

    use super::*;

    fn coils(n: usize) -> (Document, Vec<SymbolId>) {
        let c = Catalog::builtin();
        let mut doc = Document::new(Project::new("P"));
        let ids = doc
            .transact("draw", |tx| {
                let page = tx.add_page("1")?;
                (0..n)
                    .map(|i| {
                        let at = Placement::at(Point::new(80.0 + 40.0 * i as f64, 120.0));
                        let coil = c.get("iec/coils/relay").unwrap();
                        place(tx, page, coil, at, &PlaceOptions::default())
                    })
                    .collect::<Result<Vec<_>>>()
            })
            .unwrap()
            .0;
        (doc, ids)
    }

    #[test]
    fn every_coil_gets_its_own_supply_below_it_and_a_second_time_none() {
        let c = Catalog::builtin();
        let (mut doc, ids) = coils(3);
        let row = crate::chain::rows(doc.project(), &ids).remove(1);
        assert_eq!(row.name, "A2");
        let zero = PotentialSpec::new("0 V", PotentialKind::DcNegative, Some(0.0));
        let mut run = |spec: &PotentialSpec| {
            doc.transact("supply", |tx| feed_each(tx, &c, &row.points, spec))
                .map(|(n, _)| n)
        };
        assert_eq!(run(&zero).unwrap(), 3);
        assert_eq!(run(&zero).unwrap(), 0);
        let plus = PotentialSpec::new("+24 V", PotentialKind::DcPositive, Some(24.0));
        let e = run(&plus).unwrap_err().to_string();
        assert!(e.contains("short 0 V and +24 V"), "{e}");
        let p = doc.project();
        assert_eq!(p.potentials().count(), 1, "a refused supply leaves nothing");
        for id in &ids {
            let coil = p.symbol(*id).unwrap();
            let feed = p
                .symbols()
                .filter(|s| matches!(s.role, SymbolRole::PotentialFeed { .. }))
                .find(|s| s.placement.origin.x == coil.placement.origin.x)
                .unwrap();
            let pin = feed.pin_position(0).unwrap();
            let a2 = coil.pin_position(1).unwrap();
            assert!(
                pin.y > a2.y && feed.placement.origin.y > pin.y,
                "it hangs below"
            );
        }
    }
}
