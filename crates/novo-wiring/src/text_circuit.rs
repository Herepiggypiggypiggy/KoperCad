//! A circuit from one line of text: `L, F1 mcb 1p, S1 pushbutton nc, S2 pushbutton no | K1 no,
//! K1 coil, N` is drawn as one line from the top down, wired and fed, at a free place on the page.
//!
//! Every line of the text is a circuit of its own, beside the one before it. Pieces are separated by
//! commas. The words of a piece are those of the symbol search, a tag in
//! front names the device, and `|` puts another symbol in parallel. The first and the last piece may
//! be supplies; `L1/L2/L3` feeds three poles.

use novo_core::{
    AnyId, DeviceTag, Document, Endpoint, ModelError, NetId, PageId, Placement, Point,
    PotentialKind, Project, Result, SymbolId, SymbolRole, Tx,
};

use crate::catalog::{Catalog, Match, SymbolClass, classify};
use crate::edit::{PlaceOptions, place};
use crate::parallel::{self, Part};
use crate::potential::PotentialSpec;
use crate::potential_menu::new_spec;
use crate::relocate::{Circuit, extent, gather};
use crate::supply;
use crate::tidy_page::harm;

const EPS: f64 = 1e-6;
/// The drawing grid, in mm.
const GRID: f64 = 4.0;
/// Where the first symbol starts: below the page frame and a supply symbol, in mm.
const TOP: f64 = 44.0;
/// The first line of a page, and the distance to what is drawn already, in mm.
const LEFT: f64 = 48.0;
const BESIDE: f64 = 40.0;
/// The wire between two symbols, in mm; shorter when the line would not fit the sheet.
const GAPS: [f64; 3] = [16.0, 12.0, 8.0];
/// How many places from left to right are tried.
const PLACES: usize = 24;

fn refused(reason: impl Into<String>) -> ModelError {
    ModelError::Refused {
        what: "Circuit from text".into(),
        reason: reason.into(),
    }
}

/// Circuits to start from, by name. [`with_free_tags`] fits their devices to a project.
pub const EXAMPLES: [(&str, &str); 4] = [
    (
        "Start and stop",
        "L, F1 mcb 1p, S1 pushbutton nc, S2 pushbutton no | K1 no, K1 contactor coil, N",
    ),
    (
        "Motor",
        "L1/L2/L3, Q1 motor protection breaker, K1 main 3p, M1 motor 3ph",
    ),
    (
        "Relay and lamp",
        "+24V, S1 selector no, K1 relay coil, 0V\n+24V, K1 no, P1 lamp, 0V",
    ),
    (
        "Two contactors, interlocked",
        "L, S1 pushbutton nc, S2 pushbutton no | K1 no, K2 nc, K1 contactor coil, N\n\
         L, S3 pushbutton nc, S4 pushbutton no | K2 no, K1 nc, K2 contactor coil, N",
    ),
];

/// A letter and a number, such as `K1`; `None` for a supply and for any other word.
fn tag_word(word: &str) -> Option<(char, u32)> {
    let letter = word.chars().next().filter(char::is_ascii_uppercase)?;
    let number = word[1..].parse().ok()?;
    (letter != 'L').then_some((letter, number))
}

/// The text with its devices renamed to the next numbers that are free in the project, the same
/// device to the same name everywhere.
pub fn with_free_tags(project: &Project, text: &str) -> String {
    let mut last: std::collections::HashMap<char, u32> = std::collections::HashMap::new();
    for device in project.devices() {
        let own = device.tag.product.last().and_then(|p| tag_word(p));
        if let Some((letter, number)) = own {
            let high = last.entry(letter).or_default();
            *high = number.max(*high);
        }
    }
    let words = text.split_inclusive([' ', ',', '\n', '|']);
    words
        .map(|part| {
            let word = part.trim_end_matches([' ', ',', '\n', '|']);
            match tag_word(word) {
                Some((letter, number)) => {
                    let free = number + last.get(&letter).copied().unwrap_or(0);
                    format!("{letter}{free}{}", &part[word.len()..])
                }
                None => part.to_owned(),
            }
        })
        .collect()
}

/// One symbol that was named.
#[derive(Debug, Clone, PartialEq)]
pub struct Named {
    /// Library id of the symbol.
    pub key: String,
    pub name: String,
    /// The device that was typed, such as `-K1`.
    pub tag: Option<String>,
}

/// What one piece of the text stands for.
#[derive(Debug, Clone, PartialEq)]
pub enum Piece {
    /// One potential per pole.
    Supply(Vec<PotentialSpec>),
    /// The symbol in the line, then those in parallel with it.
    Symbols(Vec<Named>),
}

impl Piece {
    /// `Pushbutton, NO (-S2) beside NO contact (-K1)`.
    pub fn says(&self) -> String {
        match self {
            Piece::Supply(specs) => {
                let names: Vec<&str> = specs.iter().map(|s| s.name.as_str()).collect();
                format!("supply {}", names.join(", "))
            }
            Piece::Symbols(all) => {
                let one = |n: &Named| match &n.tag {
                    Some(tag) => format!("{} ({tag})", n.name),
                    None => n.name.clone(),
                };
                all.iter().map(one).collect::<Vec<_>>().join(" beside ")
            }
        }
    }
}

/// What the words name: a symbol called exactly that (`pushbutton no`) before a longer one that
/// also has those words.
fn best(catalog: &Catalog, words: &str) -> Option<Match> {
    let typed = words.to_lowercase();
    let typed: Vec<&str> = typed.split_whitespace().collect();
    let exact = |m: &Match| {
        let parts = m.symbol.rsplit('/').next().unwrap_or_default().split('_');
        parts.clone().count() + usize::from(m.parent.is_some()) == typed.len()
            && parts.clone().all(|p| typed.contains(&p))
    };
    let mut matches = catalog.search(words);
    let at = matches.iter().position(exact).unwrap_or(0);
    (at < matches.len()).then(|| matches.swap_remove(at))
}

fn bare(name: &str) -> String {
    name.replace([' ', '+'], "").to_lowercase()
}

/// Reads one line; each piece with what it stands for, or why nothing does.
pub fn parse(
    project: &Project,
    catalog: &Catalog,
    text: &str,
) -> Vec<(String, std::result::Result<Piece, String>)> {
    let supplies = supply::choices(project);
    let find = |words: &str| {
        let names = |s: &&PotentialSpec| s.name.eq_ignore_ascii_case(words);
        let same = |s: &&PotentialSpec| bare(&s.name) == bare(words);
        let mut all = supplies.iter();
        let known = all.clone().find(names).or_else(|| all.find(same)).cloned();
        // A supply this project lacks: `L`, `+12V`, `230 V`.
        let volts = bare(words).trim_end_matches('v').parse::<f64>().is_ok();
        let named = words.eq_ignore_ascii_case("L") || words.starts_with('+');
        let new = named || volts && words.to_lowercase().ends_with('v');
        let own = |spec: PotentialSpec| match spec.name.eq_ignore_ascii_case("L") {
            true => PotentialSpec::new(&spec.name, PotentialKind::Line, None),
            false => spec,
        };
        known.or_else(|| new.then(|| new_spec(words)).flatten().map(own))
    };
    let symbol = |words: &str| -> std::result::Result<Named, String> {
        let found = best(catalog, words);
        let found = found.ok_or_else(|| format!("no symbol found for \"{words}\""))?;
        Ok(Named {
            key: found.symbol,
            name: found.name,
            tag: found.parent,
        })
    };
    let read = |piece: &str| -> std::result::Result<Piece, String> {
        let poles: Option<Vec<_>> = piece.split('/').map(|w| find(w.trim())).collect();
        if let Some(specs) = poles {
            return Ok(Piece::Supply(specs));
        }
        let mut named = Vec::new();
        for words in piece.split('|').map(str::trim) {
            if words.is_empty() {
                return Err("nothing is named on one side of the |".into());
            }
            named.push(symbol(words)?);
        }
        Ok(Piece::Symbols(named))
    };
    let pieces = text.split([',', ';']).map(str::trim);
    let pieces: Vec<&str> = pieces.filter(|p| !p.is_empty()).collect();
    let count = pieces.len();
    let mut out: Vec<_> = pieces.iter().map(|p| ((*p).to_owned(), read(p))).collect();
    for (i, (_, piece)) in out.iter_mut().enumerate() {
        if matches!(piece, Ok(Piece::Supply(_))) && i != 0 && i + 1 != count {
            *piece = Err("a supply stands first or last".into());
        }
    }
    out
}

/// A symbol in a drawn line: the nets at its top and at its bottom, one per pole.
struct Stage {
    symbol: SymbolId,
    top: Vec<NetId>,
    bottom: Vec<NetId>,
}

/// The words that [`parse`] reads as this symbol of this device.
fn words_for(project: &Project, catalog: &Catalog, id: SymbolId) -> Option<String> {
    let s = project.symbol(id)?;
    let device = s.device().and_then(|d| project.device(d));
    let tag = device.and_then(|d| d.tag.product.last().cloned());
    let short = s.symbol.0.rsplit('/').next()?.to_owned();
    let name = catalog.get(&s.symbol.0)?.name.to_lowercase();
    let same = |words: &String| {
        let found = best(catalog, words);
        found.is_some_and(|m| m.symbol == s.symbol.0)
    };
    let with_tag = |words: String| match &tag {
        Some(tag) => format!("{tag} {words}"),
        None => words,
    };
    [short, name].map(with_tag).into_iter().find(same)
}

/// The circuit that `symbols` are part of as a line of text that [`parse`] reads, from the top
/// down. Terminals are left out: they are no switching part of the line. A circuit that branches
/// further than symbols side by side is refused, since one line can't say it.
pub fn write(
    project: &Project,
    catalog: &Catalog,
    symbols: &[SymbolId],
) -> std::result::Result<String, String> {
    let seeds: Vec<AnyId> = symbols.iter().map(|s| (*s).into()).collect();
    let nets = project.netlist();
    let sides = |pins: &[(Endpoint, Point)]| -> Option<Vec<NetId>> {
        pins.iter().map(|p| nets.net_of(p.0)).collect()
    };
    let mut stages: Vec<Stage> = Vec::new();
    for symbol in gather(project, &seeds, true).symbols() {
        let device = project.symbol(symbol).and_then(|s| s.device()).is_some();
        let Some([top, bottom]) = top_and_bottom(project, symbol).filter(|_| device) else {
            continue;
        };
        if let (Some(top), Some(bottom)) = (sides(&top), sides(&bottom)) {
            stages.push(Stage {
                symbol,
                top,
                bottom,
            });
        }
    }
    let first = stages
        .iter()
        .filter(|s| !stages.iter().any(|o| o.bottom == s.top))
        .map(|s| s.top.clone())
        .collect::<Vec<_>>();
    let start = first.first().ok_or("select a circuit first")?.clone();
    if first.iter().any(|f| *f != start) {
        return Err("the selection is more than one circuit".into());
    }
    let supply = |at: &[NetId]| -> Option<String> {
        let name = |n: &NetId| {
            let id = nets.net(*n).defined.first()?;
            Some(project.potential(*id)?.name.clone())
        };
        let names: Option<Vec<String>> = at.iter().map(name).collect();
        names.filter(|n| !n.is_empty()).map(|n| n.join("/"))
    };
    let mut pieces: Vec<String> = supply(&start).into_iter().collect();
    let mut at = start;
    let mut left = stages.len();
    loop {
        let mut here: Vec<&Stage> = stages.iter().filter(|s| s.top == at).collect();
        let Some(next) = here.first().map(|s| s.bottom.clone()) else {
            break;
        };
        if here.iter().any(|s| s.bottom != next) {
            return Err("the circuit branches; select one that runs in one line".into());
        }
        let place = |s: &Stage| project.symbol(s.symbol).map(|s| s.placement.origin.x);
        here.sort_by(|a, b| {
            place(a)
                .partial_cmp(&place(b))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let words: Option<Vec<String>> = here
            .iter()
            .map(|s| words_for(project, catalog, s.symbol))
            .collect();
        let words = words.ok_or("a symbol in it can't be found by its name")?;
        pieces.push(words.join(" | "));
        // Every symbol is passed once, also where a line runs round in a ring.
        left = left.saturating_sub(here.len());
        let end = left == 0 || next.is_empty();
        at = next;
        if end {
            break;
        }
    }
    if left > 0 {
        return Err("the circuit branches; select one that runs in one line".into());
    }
    pieces.extend(supply(&at));
    Ok(pieces.join(", "))
}

/// The pins on the top and on the bottom of a symbol, each from left to right. The protective
/// conductor is left out: it has no pole in the line.
fn top_and_bottom(project: &Project, symbol: SymbolId) -> Option<[Vec<(Endpoint, Point)>; 2]> {
    let s = project.symbol(symbol)?;
    let pins: Vec<(Endpoint, Point)> = (0..s.pins.len() as u16)
        .filter(|i| s.pins[usize::from(*i)].name != "PE")
        .filter_map(|i| Some((Endpoint::pin(symbol, i), s.pin_position(i)?)))
        .collect();
    let top = pins.iter().map(|p| p.1.y).fold(f64::INFINITY, f64::min);
    let low = pins.iter().map(|p| p.1.y).fold(f64::NEG_INFINITY, f64::max);
    let at = |y: f64| {
        let mut row: Vec<_> = pins
            .iter()
            .filter(|p| (p.1.y - y).abs() < EPS)
            .copied()
            .collect();
        row.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
        row
    };
    let bottom = if low - top < EPS { Vec::new() } else { at(low) };
    (!pins.is_empty()).then(|| [at(top), bottom])
}

/// Refuses a second coil or main part for a device that has one.
fn check_main(project: &Project, catalog: &Catalog, page: PageId, named: &Named) -> Result<()> {
    let Some(tag) = &named.tag else {
        return Ok(());
    };
    let main = catalog
        .get(&named.key)
        .is_some_and(|s| matches!(classify(s), SymbolClass::Main { .. }));
    if !main {
        return Ok(());
    }
    let parsed = DeviceTag::parse(tag).map_err(|e| refused(e.to_string()))?;
    let place = project.page(page).map(|p| p.structure.clone());
    let same = |t: &DeviceTag| {
        t.product == parsed.product
            && match parsed.function.is_empty() && parsed.location.is_empty() {
                true => place
                    .as_ref()
                    .is_some_and(|s| s.function == t.function && s.location == t.location),
                false => t.function == parsed.function && t.location == parsed.location,
            }
    };
    let drawn = project.symbols().any(|s| match s.role {
        SymbolRole::Device { device, main: true } => {
            project.device(device).is_some_and(|d| same(&d.tag))
        }
        _ => false,
    });
    match drawn {
        true => Err(refused(format!("{tag} is drawn already"))),
        false => Ok(()),
    }
}

/// Draws the pieces from the top down with the first pole at `x`.
fn draw_at(
    tx: &mut Tx<'_>,
    catalog: &Catalog,
    page: PageId,
    pieces: &[Piece],
    x: f64,
    gap: f64,
) -> Result<Vec<SymbolId>> {
    let mut line: Vec<(SymbolId, &[Named])> = Vec::new();
    let mut y = TOP;
    for piece in pieces {
        let Piece::Symbols(all) = piece else { continue };
        let named = &all[0];
        check_main(tx.project(), catalog, page, named)?;
        let art = catalog
            .get(&named.key)
            .ok_or_else(|| refused("the symbol library changed"))?;
        let options = PlaceOptions {
            parent: tag_of(named)?,
            auto_connect: false,
            ..PlaceOptions::new()
        };
        let id = place(tx, page, art, Placement::at(Point::new(x, y)), &options)?;
        let no_pins = || refused(format!("{} has no connection points", named.name));
        let [top, _] = top_and_bottom(tx.project(), id).ok_or_else(no_pins)?;
        let by = Point::new(x - top[0].1.x, y - top[0].1.y);
        tx.update::<novo_core::SymbolInstance>(id, |s| {
            s.placement.origin = s.placement.origin + by;
        })?;
        let [top, bottom] = top_and_bottom(tx.project(), id).ok_or_else(no_pins)?;
        if let Some((above, _)) = line.last() {
            let [_, from] = top_and_bottom(tx.project(), *above).ok_or_else(no_pins)?;
            if from.is_empty() {
                return Err(refused(format!("the line ends above {}", named.name)));
            }
            if from.len() != top.len() {
                return Err(refused(format!(
                    "{} has {} poles, what stands above it has {}",
                    named.name,
                    top.len(),
                    from.len()
                )));
            }
            for (a, b) in from.iter().zip(&top) {
                tx.connect_on(page, a.0, b.0)?;
            }
        }
        let low = bottom.first().map_or(y, |p| p.1.y);
        y = ((low + gap) / GRID).ceil() * GRID;
        line.push((id, &all[1..]));
    }
    let (Some(first), Some(last)) = (line.first(), line.last()) else {
        return Err(refused("name at least one symbol"));
    };
    let ends = [(first.0, 0, pieces.first()), (last.0, 1, pieces.last())];
    for (symbol, side, piece) in ends {
        let Some(Piece::Supply(specs)) = piece else {
            continue;
        };
        let rows = top_and_bottom(tx.project(), symbol).unwrap_or_default();
        let pins = &rows[side];
        if pins.len() != specs.len() {
            return Err(refused(match pins.len() {
                0 => "the last symbol has no connection point for a supply below it".to_owned(),
                n => format!("{n} poles need {n} supplies, such as L1/L2/L3"),
            }));
        }
        for (pin, spec) in pins.iter().zip(specs) {
            supply::feed_each(tx, catalog, &[pin.0], spec)?;
        }
    }
    let mut out: Vec<SymbolId> = line.iter().map(|l| l.0).collect();
    for (symbol, beside) in &line {
        for named in *beside {
            check_main(tx.project(), catalog, page, named)?;
            let tag = tag_of(named)?;
            let part = Part {
                key: &named.key,
                parent: tag.as_ref(),
                first: None,
            };
            out.push(parallel::add_part(tx, catalog, &[*symbol], &part)?);
        }
    }
    Ok(out)
}

fn tag_of(named: &Named) -> Result<Option<DeviceTag>> {
    let parse = |t: &String| DeviceTag::parse(t).map_err(|e| refused(e.to_string()));
    named.tag.as_ref().map(parse).transpose()
}

/// Where the first pole can stand: right of what is on the page, then every place from the left.
fn places(project: &Project, catalog: &Catalog, page: PageId) -> Vec<f64> {
    let items = project.page_contents(page);
    let all: Vec<AnyId> = items.symbols.iter().map(|s| (*s).into()).collect();
    let drawn = Circuit {
        items: all.into_iter().collect(),
        ..Circuit::default()
    };
    let right = extent(project, catalog, &drawn).map(|(_, b)| b.x);
    let after = right.map(|r| ((r + BESIDE) / GRID).ceil() * GRID);
    let step = 4.0 * GRID;
    let first = after.into_iter();
    first
        .chain((0..PLACES).map(|i| LEFT + step * i as f64))
        .collect()
}

/// Draws several circuits side by side, in the order given. A contact of a relay may come before or
/// after the line with its coil.
pub fn draw_all(
    tx: &mut Tx<'_>,
    catalog: &Catalog,
    page: PageId,
    circuits: &[Vec<Piece>],
) -> Result<Vec<SymbolId>> {
    let mut out = Vec::new();
    for pieces in circuits {
        out.extend(draw(tx, catalog, page, pieces)?);
    }
    Ok(out)
}

/// Draws the circuit at the first free place of the page; the new symbols without the supplies.
/// Refused, with nothing drawn, when a piece can't be drawn or no place is free.
pub fn draw(
    tx: &mut Tx<'_>,
    catalog: &Catalog,
    page: PageId,
    pieces: &[Piece],
) -> Result<Vec<SymbolId>> {
    let before = harm(tx.project(), catalog, page);
    let places = places(tx.project(), catalog, page);
    let mut why = refused("there is no free place on this page");
    for gap in GAPS {
        for &x in &places {
            // Tried on a copy, so that a place that does not work leaves nothing behind.
            let mut copy = Document::new(tx.project().clone());
            match copy.transact("try", |tx| draw_at(tx, catalog, page, pieces, x, gap)) {
                Ok(_) if harm(copy.project(), catalog, page).no_worse_than(&before) => {
                    return draw_at(tx, catalog, page, pieces, x, gap);
                }
                Ok(_) => {}
                // What is wrong with the line itself is wrong everywhere.
                Err(e) => why = e,
            }
        }
    }
    Err(why)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page() -> (Document, PageId) {
        let mut doc = Document::new(Project::new("P"));
        let page = doc.transact("page", |tx| tx.add_page("1")).unwrap().0;
        (doc, page)
    }

    fn pieces(doc: &Document, c: &Catalog, text: &str) -> Vec<Piece> {
        let read = parse(doc.project(), c, text).into_iter();
        read.map(|(t, p)| p.unwrap_or_else(|e| panic!("{t}: {e}")))
            .collect()
    }

    const STARTER: &str =
        "L, F1 mcb_1p, S1 pushbutton_nc, S2 pushbutton_no | K1 no, K1 contactor coil, N";

    #[test]
    fn a_start_stop_circuit_is_drawn_from_one_line() {
        let c = Catalog::builtin();
        let (mut doc, page) = page();
        let read = pieces(&doc, &c, STARTER);
        let new = doc
            .transact("text", |tx| draw(tx, &c, page, &read))
            .unwrap()
            .0;
        assert_eq!(new.len(), 5, "breaker, two buttons, coil and the contact");
        let p = doc.project();
        let tag = |s: &SymbolId| {
            let device = p.symbol(*s).unwrap().device().unwrap();
            p.device(device).unwrap().tag.product.join("")
        };
        let tags: Vec<String> = new.iter().map(tag).collect();
        assert_eq!(tags, ["F1", "S1", "S2", "K1", "K1"]);
        let nets = p.netlist();
        let net = |s: usize, pin: u16| nets.net_of(Endpoint::pin(new[s], pin)).unwrap();
        for i in 0..3 {
            assert_eq!(net(i, 1), net(i + 1, 0), "in one line");
        }
        // The contact stands beside the start button.
        let mut sides = [net(4, 0), net(4, 1)];
        let mut button = [net(2, 0), net(2, 1)];
        sides.sort();
        button.sort();
        assert_eq!(sides, button);
        let named = |s: usize, pin: u16| {
            let defined = &nets.net(net(s, pin)).defined;
            p.potential(*defined.first().unwrap()).unwrap().name.clone()
        };
        assert_eq!((named(0, 0), named(3, 1)), ("L".into(), "N".into()));
        assert_eq!(harm(p, &c, page).parts_on_parts, 0);
    }

    #[test]
    fn three_poles_are_fed_by_three_supplies_and_end_at_the_motor() {
        let c = Catalog::builtin();
        let (mut doc, page) = page();
        let text = "L1/L2/L3, Q1 mcb_3p, K1 main_3p, M1 motor_3ph";
        let read = pieces(&doc, &c, text);
        let new = doc
            .transact("text", |tx| draw(tx, &c, page, &read))
            .unwrap()
            .0;
        assert_eq!(new.len(), 3);
        let nets = doc.project().netlist();
        let motor = |i: u16| nets.net_of(Endpoint::pin(new[2], i)).unwrap();
        assert!(motor(0) != motor(1) && motor(1) != motor(2) && motor(0) != motor(2));
        assert_eq!(doc.project().potentials().count(), 3);
    }

    #[test]
    fn a_second_circuit_stands_beside_the_first_and_a_second_coil_is_refused() {
        let c = Catalog::builtin();
        let (mut doc, page) = page();
        for text in [STARTER, "+24V, K1 no, K2 relay coil, 0V"] {
            let read = pieces(&doc, &c, text);
            doc.transact("text", |tx| draw(tx, &c, page, &read))
                .unwrap();
        }
        let p = doc.project();
        assert_eq!(harm(p, &c, page).parts_on_parts, 0);
        let count = p.symbols().count();
        let read = pieces(&doc, &c, "+24V, K2 relay coil, 0V");
        let e = doc
            .transact("text", |tx| draw(tx, &c, page, &read))
            .unwrap_err();
        assert!(e.to_string().contains("-K2 is drawn already"), "{e}");
        assert_eq!(doc.project().symbols().count(), count);
    }

    #[test]
    fn a_contact_drawn_before_its_coil_belongs_to_the_same_relay() {
        let c = Catalog::builtin();
        let (mut doc, page) = page();
        let lines = [
            "+24V, K1 no, P1 lamp, 0V",
            "+24V, S1 pushbutton_no, K1 relay coil, 0V",
        ];
        let circuits: Vec<_> = lines.iter().map(|l| pieces(&doc, &c, l)).collect();
        let new = doc
            .transact("text", |tx| draw_all(tx, &c, page, &circuits))
            .unwrap()
            .0;
        let p = doc.project();
        let device = |i: usize| p.symbol(new[i]).unwrap().device();
        assert_eq!(new.len(), 4);
        assert_eq!(device(0), device(3), "one relay K1");
        let x = |i: usize| p.symbol(new[i]).unwrap().placement.origin.x;
        assert!(x(2) - x(0) >= 40.0, "side by side");
        assert_eq!(p.potentials().count(), 2, "both lines share the supplies");
    }

    #[test]
    fn every_example_can_be_drawn_twice_in_one_project() {
        let c = Catalog::builtin();
        for (name, text) in EXAMPLES {
            let (mut doc, page) = page();
            let mut last = 0;
            for time in 1..=2 {
                let text = with_free_tags(doc.project(), text);
                let circuits: Vec<_> = text.lines().map(|l| pieces(&doc, &c, l)).collect();
                doc.transact("text", |tx| draw_all(tx, &c, page, &circuits))
                    .unwrap_or_else(|e| panic!("{name}, time {time}: {e}"));
                let devices = doc.project().devices().count();
                assert!(devices > last, "{name}: devices of its own");
                last = devices;
            }
        }
        let (mut doc, page) = page();
        assert_eq!(with_free_tags(doc.project(), STARTER), STARTER);
        let read = pieces(&doc, &c, STARTER);
        doc.transact("text", |tx| draw(tx, &c, page, &read))
            .unwrap();
        let again = with_free_tags(doc.project(), "L1/L2, K1 no | K2 no, S1 lamp");
        assert_eq!(again, "L1/L2, K2 no | K3 no, S3 lamp");
    }

    #[test]
    fn a_drawn_circuit_reads_back_as_the_line_it_was_drawn_from() {
        let c = Catalog::builtin();
        for text in [
            "L, F1 mcb_1p, S1 pushbutton_nc, S2 pushbutton_no | K1 no, K1 contactor, N",
            "L1/L2/L3, Q1 mcb_3p, K1 main_3p, M1 motor_3ph",
        ] {
            let (mut doc, page) = page();
            let read = pieces(&doc, &c, text);
            let new = doc
                .transact("text", |tx| draw(tx, &c, page, &read))
                .unwrap()
                .0;
            let back = write(doc.project(), &c, &new[..1]).unwrap();
            assert_eq!(back, text);
        }
    }

    #[test]
    fn a_circuit_that_branches_is_refused() {
        let c = Catalog::builtin();
        let (mut doc, page) = page();
        let read = pieces(&doc, &c, STARTER);
        let new = doc
            .transact("text", |tx| draw(tx, &c, page, &read))
            .unwrap()
            .0;
        doc.transact("lamp", |tx| {
            let lamp = c.get("iec/signalling/lamp").unwrap();
            let at = Placement::at(Point::new(120.0, 180.0));
            let options = PlaceOptions {
                auto_connect: false,
                ..PlaceOptions::new()
            };
            let lamp = place(tx, page, lamp, at, &options)?;
            tx.connect(Endpoint::pin(new[1], 1), Endpoint::pin(lamp, 0))
        })
        .unwrap();
        let e = write(doc.project(), &c, &new[..1]).unwrap_err();
        assert!(e.contains("branches"), "{e}");
    }

    #[test]
    fn what_can_not_be_read_or_wired_is_named() {
        let c = Catalog::builtin();
        let (mut doc, page) = page();
        let read = parse(doc.project(), &c, "L, qqqxyz, N, K1 no");
        assert!(read[1].1.as_ref().unwrap_err().contains("qqqxyz"));
        assert!(read[2].1.as_ref().unwrap_err().contains("first or last"));
        let mixed = pieces(&doc, &c, "Q1 mcb_3p, K1 no");
        let e = doc
            .transact("text", |tx| draw(tx, &c, page, &mixed))
            .unwrap_err();
        assert!(e.to_string().contains("has 1 poles"), "{e}");
    }
}
