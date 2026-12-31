//! Installation plan pages: which page is a floor plan, which symbols on it
//! are points (sockets, lights, switches), and which circuit of the board
//! drawing each point belongs to.
//!
//! Nothing here adds to the model. A plan is an ordinary page with the page
//! property [`KEY_SCALE`]; a point is an ordinary symbol from the
//! `installation` folder; its circuit is the symbol property [`KEY_CIRCUIT`],
//! the id of the protective device that feeds it. An id survives renumbering,
//! so a point keeps its circuit when `-F3` becomes `-F4`.

use novo_core::{
    Command, DeviceId, Page, PageId, Project, SymbolId, SymbolInstance, SymbolRole, Value,
};
use novo_symbols::Pack;

pub mod cable;
pub mod lines;
pub mod materials;
pub mod review;
pub mod rooms;
pub mod route;
pub mod switching;
pub mod wet;

/// Page property of a plan page: the drawing scale as `n` in 1:n.
pub const KEY_SCALE: &str = "plan.scale";
/// Symbol property of a point: the raw id of the protective device feeding it.
pub const KEY_CIRCUIT: &str = "plan.circuit";
/// The usual scale of a dwelling floor plan.
pub const DEFAULT_SCALE: f64 = 50.0;

/// The scale of a plan page, `None` for any other page.
pub fn scale_of(page: &Page) -> Option<f64> {
    match page.properties.get(KEY_SCALE)? {
        Value::Float(v) => Some(*v),
        Value::Int(v) => Some(*v as f64),
        _ => None,
    }
    .filter(|s| s.is_finite() && *s > 0.0)
}

/// The command that makes `page` a plan at 1:`scale`.
pub fn set_scale(page: PageId, scale: f64) -> Command {
    Command::SetProperty {
        target: page.into(),
        key: KEY_SCALE.into(),
        value: Some(Value::Float(scale)),
    }
}

/// Whether a symbol is an installation point. The distribution board is where
/// the circuits start, not a point on one.
pub fn is_point(symbol: &SymbolInstance) -> bool {
    let path = Pack::path_of(&symbol.symbol.0);
    path.starts_with("installation/") && path != "installation/distribution_board"
}

/// The points on a page, or in the whole project.
pub fn points(project: &Project, page: Option<PageId>) -> impl Iterator<Item = &SymbolInstance> {
    project
        .symbols()
        .filter(move |s| is_point(s) && page.is_none_or(|p| s.page == p))
}

/// The circuit a point is on: `None` when it has none, or when the device it
/// named has been deleted.
pub fn circuit_of(project: &Project, symbol: &SymbolInstance) -> Option<DeviceId> {
    let Value::Int(raw) = symbol.properties.get(KEY_CIRCUIT)? else {
        return None;
    };
    let id = DeviceId(u64::try_from(*raw).ok()?);
    project.device(id).map(|d| d.id)
}

/// The commands that put `symbols` on `circuit`, or take them off.
pub fn assign(symbols: &[SymbolId], circuit: Option<DeviceId>) -> Vec<Command> {
    symbols
        .iter()
        .map(|&s| Command::SetProperty {
            target: s.into(),
            key: KEY_CIRCUIT.into(),
            value: circuit.and_then(|c| i64::try_from(c.raw()).ok().map(Value::Int)),
        })
        .collect()
}

/// Whether a symbol draws a device that can feed an outgoing circuit: a
/// miniature circuit breaker, a breaker with residual current protection or
/// a fuse. A residual current device alone guards a group, not a circuit.
fn protects_a_circuit(symbol: &SymbolInstance) -> bool {
    let path = Pack::path_of(&symbol.symbol.0);
    ["protection/mcb", "protection/rcbo", "protection/fuse"]
        .iter()
        .any(|p| path.starts_with(p))
}

/// What one circuit of the board feeds on the plan.
#[derive(Debug, Clone, PartialEq)]
pub struct Circuit {
    pub device: DeviceId,
    /// The breaker's tag, `-F3`.
    pub tag: String,
    /// The breaker's description: what the circuit is for.
    pub name: String,
    pub sockets: usize,
    pub lights: usize,
    pub switches: usize,
    /// Every other kind of point.
    pub other: usize,
    /// The points, on all plan pages.
    pub points: Vec<SymbolId>,
}

/// The circuits of the project, in tag order: every breaker or fuse on the
/// drawings, plus any device a point already names.
pub fn circuits(project: &Project) -> Vec<Circuit> {
    let mut found = std::collections::BTreeSet::new();
    for s in project.symbols() {
        if protects_a_circuit(s)
            && let SymbolRole::Device { device, .. } = s.role
        {
            found.insert(device);
        }
    }
    found.extend(points(project, None).filter_map(|s| circuit_of(project, s)));

    let mut out: Vec<Circuit> = found
        .into_iter()
        .filter_map(|id| project.device(id))
        .map(|d| Circuit {
            device: d.id,
            tag: d.tag.to_string(),
            name: d.description.clone(),
            sockets: 0,
            lights: 0,
            switches: 0,
            other: 0,
            points: Vec::new(),
        })
        .collect();
    for point in points(project, None) {
        let Some(device) = circuit_of(project, point) else {
            continue;
        };
        let Some(c) = out.iter_mut().find(|c| c.device == device) else {
            continue;
        };
        c.points.push(point.id);
        let path = Pack::path_of(&point.symbol.0);
        let kind = path.trim_start_matches("installation/");
        if kind.starts_with("socket") {
            c.sockets += 1;
        } else if kind.starts_with("light") || kind.starts_with("luminaire") {
            c.lights += 1;
        } else if kind.starts_with("switch") || kind == "dimmer" || kind == "push_button" {
            c.switches += 1;
        } else {
            c.other += 1;
        }
    }
    out.sort_by_cached_key(|c| natural(&c.tag));
    out
}

/// Sort key that puts `-F2` before `-F10`.
/// Sort key that puts `F2` before `F10`.
pub fn natural(tag: &str) -> Vec<(String, u64)> {
    let mut out = Vec::new();
    let mut chars = tag.chars().peekable();
    while chars.peek().is_some() {
        let mut text = String::new();
        while let Some(c) = chars.next_if(|c| !c.is_ascii_digit()) {
            text.push(c);
        }
        let mut number = 0u64;
        while let Some(c) = chars.next_if(char::is_ascii_digit) {
            number = number
                .saturating_mul(10)
                .saturating_add(u64::from(c as u8 - b'0'));
        }
        out.push((text, number));
    }
    out
}

/// Points without a circuit, on all pages.
pub fn unassigned(project: &Project) -> Vec<SymbolId> {
    points(project, None)
        .filter(|s| circuit_of(project, s).is_none())
        .map(|s| s.id)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_core::{DeviceTag, Document, Placement, Point};

    fn place(doc: &mut Document, page: PageId, symbol: &str, tag: &str) -> (SymbolId, DeviceId) {
        place_at(doc, page, symbol, tag, Point::new(40.0, 40.0))
    }

    fn place_at(
        doc: &mut Document,
        page: PageId,
        symbol: &str,
        tag: &str,
        at: Point,
    ) -> (SymbolId, DeviceId) {
        doc.transact("place", |tx| {
            let device = tx.add_device(DeviceTag::parse(tag)?, "Kitchen")?;
            let symbol = tx.place_symbol(
                page,
                symbol,
                Placement::at(at),
                Vec::new(),
                SymbolRole::Device { device, main: true },
            )?;
            Ok((symbol, device))
        })
        .expect("place")
        .0
    }

    fn page(doc: &mut Document, name: &str) -> PageId {
        doc.transact("page", |tx| tx.add_page(name))
            .expect("page")
            .0
    }

    #[test]
    fn a_page_is_a_plan_only_with_a_positive_scale() {
        let mut doc = Document::default();
        let p = page(&mut doc, "1");
        assert_eq!(scale_of(doc.project().page(p).expect("page")), None);
        doc.execute(set_scale(p, 0.0)).expect("scale");
        assert_eq!(scale_of(doc.project().page(p).expect("page")), None);
        doc.execute(set_scale(p, 100.0)).expect("scale");
        assert_eq!(scale_of(doc.project().page(p).expect("page")), Some(100.0));
    }

    #[test]
    fn points_are_counted_under_the_breaker_that_feeds_them() {
        let mut doc = Document::default();
        let board = page(&mut doc, "1");
        let plan = page(&mut doc, "2");
        let (_, f10) = place(&mut doc, board, "iec/protection/mcb_1p", "-F10");
        let (_, f2) = place(&mut doc, board, "iec/protection/mcb_1p", "-F2");
        place(&mut doc, board, "iec/protection/rcd_2p", "-F100");
        let (socket, _) = place(&mut doc, plan, "iec/installation/socket_double", "-XS1");
        let (lamp, _) = place(&mut doc, plan, "nfpa/installation/light_ceiling", "-E1");
        let (switch, _) = place(&mut doc, plan, "iec/installation/dimmer", "-S1");
        assert_eq!(unassigned(doc.project()).len(), 3);
        for c in assign(&[socket], Some(f2))
            .into_iter()
            .chain(assign(&[lamp, switch], Some(f10)))
        {
            doc.execute(c).expect("assign");
        }

        let got = circuits(doc.project());
        assert_eq!(
            got.iter().map(|c| c.tag.as_str()).collect::<Vec<_>>(),
            ["-F2", "-F10"],
            "natural order, and no circuit for the group RCD"
        );
        assert_eq!((got[0].sockets, got[0].lights, got[0].switches), (1, 0, 0));
        assert_eq!((got[1].sockets, got[1].lights, got[1].switches), (0, 1, 1));
        assert!(unassigned(doc.project()).is_empty());

        for c in assign(&[socket], None) {
            doc.execute(c).expect("unassign");
        }
        assert_eq!(unassigned(doc.project()), [socket]);
    }

    #[test]
    fn a_routed_circuit_has_a_length_at_the_page_scale() {
        let mut doc = Document::default();
        let plan = page(&mut doc, "1");
        let circuits_page = page(&mut doc, "2");
        let (breaker, _) = place(&mut doc, circuits_page, "iec/protection/mcb_1p", "-F1");
        let device = match doc.project().symbol(breaker).expect("breaker").role {
            SymbolRole::Device { device, .. } => device,
            _ => panic!("a device"),
        };
        doc.execute(set_scale(plan, 100.0)).expect("scale");
        let (board, _) = place(&mut doc, plan, "iec/installation/distribution_board", "-A1");
        let there = Point::new(140.0, 90.0);
        let (socket, _) = place_at(&mut doc, plan, "iec/installation/socket", "-X1", there);
        for c in assign(&[socket], Some(device)) {
            doc.execute(c).expect("assign");
        }
        let from = doc.project().symbol(board).expect("board").placement.origin;
        let to = doc
            .project()
            .symbol(socket)
            .expect("socket")
            .placement
            .origin;
        let run = route::Route {
            circuit: device.raw(),
            points: route::suggest(from, &[to]),
        };
        let paper = run.paper_mm();
        assert_eq!(paper, 150.0, "100 mm across, 50 mm up");
        doc.execute(route::set_routes(plan, &[run]))
            .expect("routes");
        let got = route::runs(doc.project())[&device].clone();
        // 1:100, so a millimetre of paper is 0.1 m; 1.5 m at each end.
        assert!((got.drawn_m - paper * 0.1).abs() < 1e-9, "{got:?}");
        assert!((got.total_m - got.drawn_m - 3.0).abs() < 1e-9, "{got:?}");
        assert!((got.farthest_m.expect("connected") - got.total_m).abs() < 1e-9);
        assert_eq!(got.unreached, 0);
    }

    #[test]
    fn a_deleted_breaker_leaves_its_points_without_a_circuit() {
        let mut doc = Document::default();
        let plan = page(&mut doc, "1");
        let (socket, _) = place(&mut doc, plan, "iec/installation/socket", "-XS1");
        for c in assign(&[socket], Some(DeviceId(9999))) {
            doc.execute(c).expect("assign");
        }
        assert_eq!(unassigned(doc.project()), [socket]);
        assert!(circuits(doc.project()).is_empty());
    }
}
