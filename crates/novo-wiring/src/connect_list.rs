//! Connections from a pasted list: a line such as `K1:A1  X1:5  12  BU  1.5` draws the wire between
//! two connection points that stand on the drawing already. Points on two pages get a link: a short
//! piece of wire at each end with one name.
//!
//! Every line is worked out on a copy first, one after the other, so the list says beforehand what
//! each line does; [`apply`] then does the same in the project.

use novo_core::{
    Document, Endpoint, ModelError, PageId, Point, Project, Result, SymbolRole, Tx, Wire, WireId,
};

use crate::catalog::Catalog;
use crate::edit::{draw_wire, free_interruption_name};
use crate::geometry::{Target, endpoint_direction};
use crate::relocate::stub;

/// More lines than this are not read: a list that long comes in as a project.
pub const MAX_LINES: usize = 1000;

/// One line of the list as read.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Line {
    pub text: String,
    /// `K1:A1`, then the other end.
    pub ends: Option<[(String, String); 2]>,
    pub number: Option<String>,
    pub color: Option<String>,
    pub cross_section_mm2: Option<f64>,
}

/// What a line comes to.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// A wire on this page.
    Wire(PageId),
    /// A link between two pages, with this name.
    Link(String, [PageId; 2]),
    /// The two points are on one net already.
    Connected,
    /// Not drawn, and why.
    Left(String),
}

impl Outcome {
    pub fn draws(&self) -> bool {
        matches!(self, Outcome::Wire(_) | Outcome::Link(..))
    }
}

/// The colour codes of IEC 60757 and the usual pairs with green-yellow.
const COLOURS: [&str; 17] = [
    "BK", "BN", "RD", "OG", "YE", "GN", "BU", "VT", "GY", "WH", "PK", "GD", "TQ", "SR", "GNYE",
    "DBU", "LBU",
];

/// `bu` is BU; `GN/YE`, `GN-YE` and `YEGN` are GNYE.
fn colour_of(word: &str) -> Option<String> {
    let code = word.to_uppercase().replace(['/', '-'], "");
    let code = if code == "YEGN" { "GNYE" } else { &code };
    COLOURS.contains(&code).then(|| code.to_owned())
}

/// Reads the list; empty lines and a heading without two points are passed over.
pub fn parse(text: &str) -> Vec<Line> {
    let lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    let mut out: Vec<Line> = lines.take(MAX_LINES).map(parse_line).collect();
    if out.len() > 1 && out[0].ends.is_none() && !out[0].text.contains(':') {
        out.remove(0);
    }
    out
}

fn parse_line(text: &str) -> Line {
    let mut line = Line {
        text: text.to_owned(),
        ..Line::default()
    };
    let words = text
        .split(|c: char| c.is_whitespace() || matches!(c, ';' | '|'))
        .filter(|w| !w.is_empty());
    let mut ends = Vec::new();
    for word in words {
        if let Some((tag, pin)) = word.rsplit_once(':')
            && !tag.is_empty()
            && !pin.is_empty()
            && ends.len() < 2
        {
            ends.push((tag.to_owned(), pin.to_owned()));
        } else if let Some(area) = area_of(word) {
            line.cross_section_mm2 = Some(area);
        } else if let Some(colour) = colour_of(word) {
            line.color = Some(colour);
        } else if word.chars().any(char::is_alphanumeric)
            && !matches!(
                word.to_lowercase().as_str(),
                "to" | "from" | "naar" | "mm2" | "mm²"
            )
        {
            line.number.get_or_insert_with(|| word.to_owned());
        }
    }
    line.ends = <[(String, String); 2]>::try_from(ends).ok();
    line
}

/// The standard conductor sizes in mm2 that are written with a decimal point.
const SIZES: [f64; 7] = [0.14, 0.25, 0.34, 0.5, 0.75, 1.5, 2.5];

/// `1.5`, `1,5`, `2.5mm2` and `6mm²` are cross-sections; a bare `6` is a wire number.
fn area_of(word: &str) -> Option<f64> {
    let lower = word.to_lowercase();
    let bare = lower.trim_end_matches("mm2").trim_end_matches("mm²");
    let value: f64 = bare.replace(',', ".").parse().ok()?;
    // `12.3` without the unit is a wire number (page and column), `1.5` is a size.
    let marked = bare.len() < lower.len() || (bare.contains(['.', ',']) && SIZES.contains(&value));
    (marked && value > 0.0 && value <= 1000.0).then_some(value)
}

/// The connection points `tag:pin` names on the drawing.
fn points(
    project: &Project,
    (tag, pin): &(String, String),
) -> std::result::Result<Vec<Endpoint>, String> {
    let bare = tag.trim_start_matches('-').to_lowercase();
    let full = tag.to_lowercase();
    let is = |t: &novo_core::DeviceTag| {
        t.to_string().to_lowercase() == full
            || t.product.last().is_some_and(|p| p.to_lowercase() == bare)
    };
    let devices: Vec<_> = project.devices().filter(|d| is(&d.tag)).collect();
    let exact = devices
        .iter()
        .find(|d| d.tag.to_string().to_lowercase() == full);
    let device = match (exact, &devices[..]) {
        (Some(d), _) | (None, [d]) => d.id,
        (None, []) => return Err(format!("there is no {tag}")),
        (None, _) => return Err(format!("{tag} is more than one device: write the full tag")),
    };
    let mut out = Vec::new();
    for s in project.symbols() {
        let own = match &s.role {
            SymbolRole::Device { device: d, .. } => *d == device,
            _ => false,
        };
        // A terminal of this name in this strip: only the pins of that terminal.
        let terminal = |pin_index: u16| {
            let terminal = s.terminal_of_pin(pin_index);
            terminal
                .and_then(|t| project.terminal(t))
                .is_some_and(|t| t.strip == device && t.name.eq_ignore_ascii_case(pin))
        };
        for (i, p) in s.pins.iter().enumerate() {
            if terminal(i as u16) || own && p.name.eq_ignore_ascii_case(pin) {
                out.push(Endpoint::pin(s.id, i as u16));
            }
        }
    }
    match out.is_empty() {
        true => Err(format!("{tag} has no drawn connection point {pin}")),
        false => Ok(out),
    }
}

/// A connection point with its page and place.
type Spot = (Endpoint, PageId, Point);

/// The pair of points a wire is drawn between: on one page before two, free before in use, and then
/// the nearest.
fn nearest(project: &Project, from: &[Endpoint], to: &[Endpoint]) -> Option<[Spot; 2]> {
    let place = |e: Endpoint| match e {
        Endpoint::Pin { symbol, .. } => Some((
            e,
            project.symbol(symbol)?.page,
            project.endpoint_position(e)?,
        )),
        _ => None,
    };
    let used = |e: Endpoint| usize::from(project.wires_at(e).next().is_some());
    let mut best: Option<((bool, usize, f64), [Spot; 2])> = None;
    for a in from.iter().filter_map(|e| place(*e)) {
        for b in to.iter().filter_map(|e| place(*e)).filter(|b| b.0 != a.0) {
            let far = (a.2.x - b.2.x).hypot(a.2.y - b.2.y);
            let key = (a.1 != b.1, used(a.0) + used(b.0), far);
            if best.as_ref().is_none_or(|(k, _)| key < *k) {
                best = Some((key, [a, b]));
            }
        }
    }
    best.map(|b| b.1)
}

fn draw(tx: &mut Tx<'_>, catalog: &Catalog, line: &Line) -> std::result::Result<Outcome, String> {
    let words = |e: ModelError| match e {
        ModelError::Refused { reason, .. } => reason,
        other => other.to_string(),
    };
    let Some([first, second]) = &line.ends else {
        return Err("write both ends as device:point, such as K1:A1".into());
    };
    let project = tx.project();
    let (from, to) = (points(project, first)?, points(project, second)?);
    let nets = project.netlist();
    let one_net = from.iter().any(|a| {
        let net = nets.net_of(*a);
        net.is_some() && to.iter().any(|b| nets.net_of(*b) == net)
    });
    if one_net {
        return Ok(Outcome::Connected);
    }
    let Some([a, b]) = nearest(project, &from, &to) else {
        return Err("both ends are the same point".into());
    };
    let dress = |w: &mut Wire| {
        w.number.clone_from(&line.number);
        w.color.clone_from(&line.color);
        w.cross_section_mm2 = line.cross_section_mm2;
    };
    if a.1 == b.1 {
        let wire = draw_wire(
            tx,
            a.1,
            Target::Endpoint(a.0, a.2),
            &[],
            Target::Endpoint(b.0, b.2),
        )
        .map_err(words)?;
        tx.update::<Wire>(wire, dress).map_err(words)?;
        return Ok(Outcome::Wire(a.1));
    }
    let name = free_interruption_name(project);
    let mut like = Wire::new(WireId(0), a.1, a.0, b.0);
    dress(&mut like);
    let before = crate::edit::NetsBefore::of(tx.project(), a.0, b.0);
    for (end, page, _) in [a, b] {
        let towards = endpoint_direction(tx.project(), end)
            .ok_or("this point has no free side")?
            .vector();
        stub(tx, catalog, page, end, towards, &name, &like).map_err(words)?;
    }
    crate::edit::refuse_mixed_potentials(tx.project(), a.0, &before).map_err(words)?;
    Ok(Outcome::Link(name, [a.1, b.1]))
}

/// What each line comes to, worked out on a copy of the project.
pub fn preview(project: &Project, catalog: &Catalog, lines: &[Line]) -> Vec<Outcome> {
    let mut copy = Document::new(project.clone());
    lines
        .iter()
        .map(|line| {
            let mut left = None;
            let done = copy.transact("line", |tx| {
                draw(tx, catalog, line).map_err(|reason| {
                    left = Some(reason.clone());
                    ModelError::Refused {
                        what: "Connections from a list".into(),
                        reason,
                    }
                })
            });
            match done {
                Ok((outcome, _)) => outcome,
                Err(e) => Outcome::Left(left.unwrap_or_else(|| e.to_string())),
            }
        })
        .collect()
}

/// Draws the lines that [`preview`] said it draws; how many.
pub fn apply(
    tx: &mut Tx<'_>,
    catalog: &Catalog,
    lines: &[Line],
    outcomes: &[Outcome],
) -> Result<usize> {
    let mut drawn = 0;
    for (line, _) in lines.iter().zip(outcomes).filter(|(_, o)| o.draws()) {
        draw(tx, catalog, line).map_err(|reason| ModelError::Refused {
            what: line.text.clone(),
            reason,
        })?;
        drawn += 1;
    }
    Ok(drawn)
}

#[cfg(test)]
mod tests {
    use novo_core::{DeviceTag, Placement};

    use super::*;
    use crate::edit::{PlaceOptions, place};

    #[test]
    fn a_line_is_read_in_any_order_after_its_two_ends() {
        let l =
            parse("From;To;Number\n-K1:A1\tX1:5\t12\tbu\t1,5\n K1:A2 -> X1:6 2.5mm2 GNYE\nK1\n");
        assert_eq!(l.len(), 3, "the heading is no line");
        let ends = l[0].ends.clone().unwrap();
        assert_eq!(ends[0], ("-K1".into(), "A1".into()));
        assert_eq!(ends[1], ("X1".into(), "5".into()));
        assert_eq!(l[0].number.as_deref(), Some("12"));
        assert_eq!(l[0].color.as_deref(), Some("BU"));
        assert_eq!(l[0].cross_section_mm2, Some(1.5));
        assert_eq!(
            (l[1].cross_section_mm2, l[1].number.clone()),
            (Some(2.5), None)
        );
        assert!(l[2].ends.is_none());
    }

    #[test]
    fn wires_on_a_page_links_between_pages_and_reasons_for_the_rest() {
        let c = Catalog::builtin();
        let mut doc = Document::new(Project::new("P"));
        doc.transact("draw", |tx| {
            let one = tx.add_page("1")?;
            let two = tx.add_page("2")?;
            for (page, key, tag, x, y) in [
                (one, "iec/coils/relay", "-K1", 80.0, 120.0),
                (one, "iec/contacts/no", "-K2", 80.0, 60.0),
                (two, "iec/coils/relay", "-K2", 80.0, 120.0),
            ] {
                let options = PlaceOptions {
                    parent: Some(DeviceTag::parse(tag)?),
                    ..PlaceOptions::default()
                };
                let at = Placement::at(Point::new(x, y));
                place(tx, page, c.get(key).unwrap(), at, &options)?;
            }
            Ok(())
        })
        .unwrap();
        let lines = parse("K2:14 K1:A1 7 BK\nK1:A2 K2:A2 8\nK2:14 K1:A1\nK9:1 K1:A1\nK1:99 K2:13");
        let found = preview(doc.project(), &c, &lines);
        let pages: Vec<PageId> = doc.project().pages().map(|p| p.id).collect();
        assert!(matches!(found[0], Outcome::Wire(p) if pages.contains(&p)));
        assert!(matches!(&found[1], Outcome::Link(..)), "{found:?}");
        assert_eq!(found[2], Outcome::Connected);
        assert_eq!(found[3], Outcome::Left("there is no K9".into()));
        assert_eq!(
            found[4],
            Outcome::Left("K1 has no drawn connection point 99".into())
        );
        assert_eq!(
            doc.project().wires().count(),
            0,
            "the preview draws nothing"
        );
        let (drawn, _) = doc
            .transact("list", |tx| apply(tx, &c, &lines, &found))
            .unwrap();
        assert_eq!(drawn, 2);
        let numbers: Vec<_> = doc.project().wires().map(|w| w.number.clone()).collect();
        assert_eq!(
            numbers.iter().filter(|n| n.as_deref() == Some("7")).count(),
            1
        );
        assert_eq!(
            numbers.iter().filter(|n| n.as_deref() == Some("8")).count(),
            2
        );
        // Now everything the list asks for is there.
        let again = preview(doc.project(), &c, &lines);
        assert!(
            again[..3].iter().all(|o| *o == Outcome::Connected),
            "{again:?}"
        );
    }

    #[test]
    fn a_number_with_a_point_stays_a_number_and_green_yellow_is_read() {
        let line = parse_line("K1:A1 K2:A1 12.3 GN/YE 1.5");
        assert_eq!(line.number.as_deref(), Some("12.3"));
        assert_eq!(line.color.as_deref(), Some("GNYE"));
        assert_eq!(line.cross_section_mm2, Some(1.5));
    }
}
