//! Restart protection of the crane template.
//!
//! The motion pages are fed through the main contactor's auxiliary contact, so a control that is
//! held (a pendant button, a receiver output) cannot be seen before the main contactor pulls in:
//! the motion starts the moment Start is pressed, or after an emergency stop is reset. Two chains
//! close that, each running through the motion pages and back to the main page:
//!
//! * the zero chain: break contacts of every motion button in series, in the Start branch only
//!   (never in the self-hold), behind the make contact of the armed relay;
//! * the trip chain: contacts of the temperature switch (break) and of the motor protection breaker (make, it
//!   follows the handle) of every motion, in the control feed of the main page, so a trip drops the main contactor and it
//!   needs a fresh Start.
//!
//! The armed relay is held by its own contact and fed through the Start button's break contact:
//! a Start button that is stuck closed, or held while the emergency stop is reset, never arms it,
//! so the main contactor cannot come in without a new press.

use novo_core::{
    Endpoint, JunctionId, PageId, Point, Result as ModelResult, SymbolId, SymbolInstance,
    SymbolRole, Tx,
};

use crate::gallery::kit::{End, Kit};

const CONTROL: &str = "CRANE-48V";
const RETURN: &str = "CRANE-0V";
const BUTTON: &str = "iec/operators/pushbutton_nc";
/// The columns of the chains on a motion page, mm from the left.
const ZERO_X: f64 = 392.0;
const TRIP_X: f64 = 404.0;
/// The left chain ends at least this low: below the circuits, so the point it goes to is
/// written to its left instead of past the frame.
const ZERO_END_Y: f64 = 188.0;

fn tag_of(tx: &Tx<'_>, symbol: SymbolId) -> Option<String> {
    let project = tx.project();
    let s = project.symbol(symbol)?;
    Some(project.device(s.device()?)?.tag.to_string())
}

/// The symbols of `page` whose key ends with `suffix`: id and device tag.
fn on_page(tx: &Tx<'_>, page: PageId, suffix: &str) -> Vec<(SymbolId, String)> {
    let project = tx.project();
    let mut found: Vec<(SymbolId, Point, String)> = project
        .symbols()
        .filter(|s| s.page == page && s.symbol.0.ends_with(suffix))
        .filter_map(|s| Some((s.id, s.placement.origin, tag_of(tx, s.id)?)))
        .collect();
    found.sort_by(|a, b| a.1.x.total_cmp(&b.1.x).then(a.1.y.total_cmp(&b.1.y)));
    found.into_iter().map(|(id, _, tag)| (id, tag)).collect()
}

/// Pin names for one more contact of `device`: the pairs 11-12 (13-14 for a make contact that
/// follows a breaker's handle) and on that no other block of the device has taken.
fn next_names(tx: &Tx<'_>, device: &str, make: bool) -> [String; 2] {
    let project = tx.project();
    let taken: Vec<String> = project
        .symbols()
        .filter(|s| tag_of(tx, s.id).as_deref() == Some(device))
        .flat_map(|s| s.pins.iter().map(|p| p.name.clone()).collect::<Vec<_>>())
        .collect();
    (1..)
        .map(|n| {
            if make {
                [format!("{n}3"), format!("{n}4")]
            } else {
                [format!("{n}1"), format!("{n}2")]
            }
        })
        .find(|pair| !taken.contains(&pair[0]) && !taken.contains(&pair[1]))
        .expect("pin names")
}

/// One column of break contacts from the interruption point `from` down to `to`.
///
/// The two chains stand side by side at the right of the page, so the point each comes from is
/// written to the left, clear of the frame, and the left chain's (`lower` mm) stands below.
/// The chain ends at `floor` or lower, so the right chain's end can stand below the left one's;
/// returns where it ended.
fn column(
    kit: &mut Kit<'_, '_>,
    x: f64,
    lower: f64,
    floor: f64,
    from: &str,
    to: &str,
    items: &[(String, String)],
) -> f64 {
    let mut col = kit.rung_from_interruption(from, x);
    if let End::Idx(point, _) = col.last {
        kit.tx
            .update::<SymbolInstance>(point, |s| {
                s.placement.mirrored = true;
                s.placement.origin.y += lower;
            })
            .expect("chain point");
    }
    for (key, device) in items {
        let names = next_names(kit.tx(), device, key.ends_with("contacts/no"));
        let s = kit.put_child(key, (x, col.y), device, &names);
        kit.link(col.last, End::Idx(s, 0), &[]);
        col.last = End::Idx(s, 1);
        col.y += 24.0;
    }
    let at = (col.y - 2.0).max(floor);
    let end = kit.ip(to, (x, at), false);
    kit.link(col.last, End::Idx(end, 0), &[]);
    at
}

/// Symbol key and device tag of each contact a chain takes.
type Contacts = Vec<(String, String)>;

/// The break contacts of a motion page: the zero chain gets one per button, the trip chain the
/// temperature contact and the motor protection breaker.
fn motion_items(tx: &Tx<'_>, page: PageId) -> (Contacts, Contacts) {
    let mut zero = Vec::new();
    for (_, tag) in on_page(tx, page, "operators/pushbutton_no") {
        zero.push((BUTTON.to_owned(), tag));
    }
    let mut trip = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for suffix in ["sensors/temperature_nc"] {
        for (_, tag) in on_page(tx, page, suffix) {
            if !seen.contains(&tag) {
                seen.push(tag.clone());
                trip.push(("iec/sensors/temperature_nc".to_owned(), tag));
            }
        }
    }
    for suffix in ["motor_protection_breaker", "protection/mcb_3p"] {
        for (_, tag) in on_page(tx, page, suffix) {
            // The motor protection breaker of the page: the first breaker of each motion.
            if !seen.contains(&tag) && trip.len() < 2 {
                seen.push(tag.clone());
                trip.push(("iec/contacts/no".to_owned(), tag));
            }
        }
    }
    (zero, trip)
}

fn pin_of(tx: &Tx<'_>, symbol: SymbolId, index: usize) -> Option<Point> {
    tx.project()
        .endpoint_position(Endpoint::pin(symbol, u16::try_from(index).ok()?))
}

/// Draws both chains and the armed relay.
pub(super) fn add(kit: &mut Kit<'_, '_>, main: PageId, motions: &[PageId]) -> ModelResult<()> {
    // The chains, one column pair per motion page. Names run CRANE-ZERO-0 (from the main page)
    // to CRANE-ZERO-n (back to it); the trip chain starts on the control feed itself.
    let n = motions.len();
    for (i, &page) in motions.iter().enumerate() {
        let (zero, trip) = motion_items(kit.tx(), page);
        kit.on(page);
        let from = |chain: &str, first: &str| {
            if i == 0 {
                first.to_owned()
            } else {
                format!("CRANE-{chain}-{i}")
            }
        };
        let to = |chain: &str| format!("CRANE-{chain}-{}", i + 1);
        let mut zero_end = 0.0;
        if !zero.is_empty() {
            zero_end = column(
                kit,
                ZERO_X,
                12.0,
                ZERO_END_Y,
                &from("ZERO", "CRANE-ZERO-0"),
                &to("ZERO"),
                &zero,
            );
        }
        if !trip.is_empty() {
            column(
                kit,
                TRIP_X,
                0.0,
                zero_end + 12.0,
                &from("TRIP", CONTROL),
                &to("TRIP"),
                &trip,
            );
        }
    }
    kit.on(main);
    let hooks = main_hooks(kit.tx(), main);
    // The armed relay and the main page's ends of the chains sit right of the circuit.
    let ka_x = 256.0;
    let rung = kit.rung_from_interruption("CRANE-ARM-A", ka_x);
    let start = on_page(kit.tx(), main, "operators/pushbutton_no")
        .into_iter()
        .next()
        .map(|(_, tag)| tag);
    let start = start.expect("the start button");
    // Break contact of Start in parallel with the relay's own make contact.
    let coil = kit.put("iec/coils/contactor", (ka_x, rung.y + 40.0), "");
    let ka = tag_of(kit.tx(), coil).expect("armed relay tag");
    let y = rung.y;
    let top = kit.junction((ka_x, y));
    kit.link(rung.last, End::Junction(top), &[]);
    let names = next_names(kit.tx(), &start, false);
    let nc = kit.put_child(BUTTON, (ka_x, y + 8.0), &start, &names);
    let hold = kit.put_child(
        "iec/contacts/no",
        (ka_x + 16.0, y + 8.0),
        &ka,
        &["13".into(), "14".into()],
    );
    kit.link(End::Junction(top), End::Idx(nc, 0), &[]);
    kit.link(End::Junction(top), End::Idx(hold, 0), &[]);
    let bottom = kit.junction((ka_x, y + 32.0));
    kit.link(End::Idx(nc, 1), End::Junction(bottom), &[]);
    kit.link(End::Idx(hold, 1), End::Junction(bottom), &[]);
    kit.link(End::Junction(bottom), End::Idx(coil, 0), &[]);
    let ret = kit.ip(RETURN, (ka_x, rung.y + 48.0 + 40.0), false);
    let below = pin_of(kit.tx(), coil, 1)
        .map(|p| (p.x, p.y))
        .unwrap_or((ka_x, rung.y + 64.0));
    kit.link(End::Idx(coil, 1), End::Idx(ret, 0), &[(below.0, below.1)]);
    // Make contact of the armed relay, then the zero chain, then the Start button.
    let mut start_col = kit.rung_from_interruption("CRANE-ARM-B", ka_x + 40.0);
    let ka_no = kit.put_child(
        "iec/contacts/no",
        (ka_x + 40.0, start_col.y),
        &ka,
        &["23".into(), "24".into()],
    );
    kit.link(start_col.last, End::Idx(ka_no, 0), &[]);
    start_col.last = End::Idx(ka_no, 1);
    start_col.y += 24.0;
    let into = kit.ip("CRANE-ZERO-0", (ka_x + 40.0, start_col.y - 2.0), false);
    kit.link(start_col.last, End::Idx(into, 0), &[]);
    let out = kit.rung_from_interruption(&format!("CRANE-ZERO-{n}"), ka_x + 80.0);
    let go = kit.ip("CRANE-START-IN", (ka_x + 80.0, out.y + 2.0), false);
    kit.link(out.last, End::Idx(go, 0), &[]);
    // The main page's own wiring: the bus feeds both taps, Start takes its feed from the chain, and
    // the control feed of the page comes back through the trip chain.
    if let Some(h) = hooks {
        for (name, (junction, at)) in ["CRANE-ARM-A", "CRANE-ARM-B"].into_iter().zip(h.taps) {
            let tap = kit.ip(name, (at.x, at.y - 3.0), true);
            kit.link(End::Idx(tap, 0), End::Junction(junction), &[]);
        }
        let _ = kit.tx.remove(h.start_wire);
        let at = h.start_pin;
        let feed = kit.ip("CRANE-START-IN", (at.x, at.y - 3.0), true);
        kit.link(End::Idx(feed, 0), End::Idx(h.start, 0), &[]);
        let end = format!("CRANE-TRIP-{n}");
        kit.tx.update::<SymbolInstance>(h.control, |s| {
            s.role = SymbolRole::Interruption { name: end };
        })?;
    }
    Ok(())
}

/// What the main page's circuit offers to hook into.
struct Hooks {
    /// The two junctions of the line the taps stand above, and their positions.
    taps: [(JunctionId, Point); 2],
    /// The Start button, its first pin and the wire that fed it from the bus.
    start: SymbolId,
    start_pin: Point,
    start_wire: novo_core::WireId,
    /// The interruption point that brings the control supply to the page's breaker.
    control: SymbolId,
}

fn main_hooks(tx: &Tx<'_>, main: PageId) -> Option<Hooks> {
    let project = tx.project();
    let start = on_page(tx, main, "operators/pushbutton_no")
        .into_iter()
        .next()?
        .0;
    let start_end = Endpoint::pin(start, 0);
    let start_wire = project
        .wires()
        .find(|w| w.page == main && (w.from == start_end || w.to == start_end))?;
    let other = if start_wire.from == start_end {
        start_wire.to
    } else {
        start_wire.from
    };
    let Endpoint::Junction { .. } = other else {
        return None;
    };
    let at = project.endpoint_position(other)?;
    // The junctions along the same line, left to right: the taps stand above two of them.
    let mut line: Vec<(JunctionId, Point)> = project
        .junctions()
        .filter(|j| j.page == main && (j.position.y - at.y).abs() < 0.1)
        .map(|j| (j.id, j.position))
        .collect();
    line.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
    let taps = match line.as_slice() {
        [_, _, a, b, ..] => [*a, *b],
        _ => return None,
    };
    let control = project
        .symbols()
        .find(|s| {
            s.page == main
                && matches!(&s.role, SymbolRole::Interruption { name } if name == CONTROL)
        })?
        .id;
    Some(Hooks {
        taps,
        start,
        start_pin: project.endpoint_position(start_end)?,
        start_wire: start_wire.id,
        control,
    })
}
