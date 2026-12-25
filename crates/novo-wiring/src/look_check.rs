//! What makes a page hard to read, found by where things are: parts over each other or off the
//! sheet, a wire that runs through a part or along another wire, slanted wires, parts that almost
//! line up or are off the grid, a page without a title. Nothing here is an electrical fault.
//!
//! The words on a page are looked at by the caller, which has the drawn scene
//! (`novo_canvas::text_audit`).

use std::collections::{BTreeMap, BTreeSet};

use novo_core::{AnyId, PageId, PageKind, Point, Project, SymbolId, SymbolRole, Text, TextContent};

use crate::catalog::Catalog;
use crate::edit::{off_grid_count, page_items};
use crate::overlap::page_overlaps;
use crate::relocate::{Box2, overlap, owner, symbol_box};
use crate::row::{SheetSize, off_sheet};
use crate::swap_ends::crosses_over;
use crate::tidy_page::{out_of_line, segments};

/// Boxes that share less than this are side by side, in mm.
const TOUCH: f64 = 0.6;
const EPS: f64 = 1e-6;

/// What is wrong, in the order it is listed: what hides something first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Look {
    PartsOverlap,
    OffSheet,
    WireThroughPart,
    WireAlongWire,
    TextHidden,
    TextOffSheet,
    Slanted,
    AlmostInLine,
    OffGrid,
    OtherPlace,
    TwoSpellings,
    NoSuchPart,
    NoTitle,
}

/// What repairs a finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Remedy {
    /// `draw.tidy_page`
    TidyPage,
    /// `draw.tidy`
    TidyRoutes,
    /// `edit.snap_to_grid`
    SnapToGrid,
    /// `page.rename`
    TitlePage,
    /// `edit.location_frame`
    LocationFrame,
    /// `edit.find_replace`
    Replace,
    /// Only a person can tell where it should go.
    ByHand,
}

impl Look {
    pub const ALL: [Look; 13] = [
        Look::PartsOverlap,
        Look::OffSheet,
        Look::WireThroughPart,
        Look::WireAlongWire,
        Look::TextHidden,
        Look::TextOffSheet,
        Look::Slanted,
        Look::AlmostInLine,
        Look::OffGrid,
        Look::OtherPlace,
        Look::TwoSpellings,
        Look::NoSuchPart,
        Look::NoTitle,
    ];

    /// The heading of a group of findings.
    pub fn title(self) -> &'static str {
        match self {
            Look::PartsOverlap => "Parts over each other",
            Look::OffSheet => "Parts outside the frame or on the title block",
            Look::WireThroughPart => "Wires that run through a part",
            Look::WireAlongWire => "Wires on top of each other",
            Look::TextHidden => "Texts that run into something",
            Look::TextOffSheet => "Texts outside the sheet",
            Look::Slanted => "Slanted wires",
            Look::AlmostInLine => "Parts almost in line",
            Look::OffGrid => "Off the grid",
            Look::OtherPlace => "In a frame of another location",
            Look::TwoSpellings => "Written in two ways",
            Look::NoSuchPart => "Texts that name a part that is not there",
            Look::NoTitle => "Pages without a title",
        }
    }

    pub fn remedy(self) -> Remedy {
        match self {
            Look::WireThroughPart | Look::WireAlongWire | Look::Slanted => Remedy::TidyRoutes,
            Look::AlmostInLine => Remedy::TidyPage,
            Look::OffGrid => Remedy::SnapToGrid,
            Look::OtherPlace => Remedy::LocationFrame,
            Look::TwoSpellings | Look::NoSuchPart => Remedy::Replace,
            Look::NoTitle => Remedy::TitlePage,
            Look::PartsOverlap | Look::OffSheet | Look::TextHidden | Look::TextOffSheet => {
                Remedy::ByHand
            }
        }
    }
}

/// One thing to look at.
#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    pub page: PageId,
    pub look: Look,
    /// What it is about, to show it; empty for the page itself.
    pub ids: Vec<AnyId>,
    pub text: String,
}

/// How a person calls a symbol: its device tag, its terminal, its link, or what it is.
pub fn name_of(project: &Project, catalog: &Catalog, id: SymbolId) -> String {
    let Some(s) = project.symbol(id) else {
        return String::new();
    };
    let kind = || {
        catalog
            .get(&s.symbol.0)
            .map_or_else(|| "a part".to_owned(), |d| d.name.to_lowercase())
    };
    match &s.role {
        SymbolRole::Device { device, .. } => project
            .device(*device)
            .map_or_else(kind, |d| d.tag.to_string()),
        SymbolRole::Terminal { terminals } => terminals
            .first()
            .and_then(|t| project.terminal(*t))
            .and_then(|t| Some(format!("{}:{}", project.device(t.strip)?.tag, t.name)))
            .unwrap_or_else(kind),
        SymbolRole::Interruption { name } => format!("link {name}"),
        SymbolRole::PotentialFeed { potential } => project
            .potential(*potential)
            .map_or_else(kind, |p| p.name.clone()),
        SymbolRole::Unassigned => kind(),
    }
}

/// `text` without what two people write differently: capitals, spaces, hyphens and full stops.
fn plain(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// The way most of `all` write each text, by [`plain`]; only texts written in more than one way.
fn usual_way<'t>(all: impl Iterator<Item = &'t str>) -> BTreeMap<String, &'t str> {
    // Each way of writing, with how often and where it is used first.
    let mut ways: BTreeMap<String, Vec<(&str, usize)>> = BTreeMap::new();
    for text in all.map(str::trim) {
        let key = plain(text);
        // A number or a letter is not a word; 1.5 and 15 are two things.
        if key.chars().filter(|c| c.is_alphabetic()).count() < 3 {
            continue;
        }
        let list = ways.entry(key).or_default();
        match list.iter_mut().find(|w| w.0 == text) {
            Some(way) => way.1 += 1,
            None => list.push((text, 1)),
        }
    }
    ways.into_iter()
        .filter(|(_, list)| list.len() > 1)
        .filter_map(|(key, list)| {
            let most = list.iter().map(|w| w.1).max()?;
            let usual = list.into_iter().find(|w| w.1 == most)?;
            Some((key, usual.0))
        })
        .collect()
}

/// The free texts and the descriptions of devices on `page` that the project writes in another way
/// elsewhere: `Pump motor` here and `pump-motor` there. Each kind is compared with its own, since
/// a heading may well be in capitals.
fn two_spellings(project: &Project, page: PageId) -> Vec<(AnyId, String)> {
    let typed = |t: &Text| match &t.content {
        // Frames, tables and codes are kept as texts too, with their data in them.
        TextContent::Literal { text }
            if !text.contains('\n')
                && !t
                    .properties
                    .contains_key(novo_symbols::page_shape::SHAPE_KEY) =>
        {
            Some(text.clone())
        }
        _ => None,
    };
    let texts: Vec<(AnyId, bool, String)> = project
        .texts()
        .filter_map(|t| Some((t.id.into(), t.page == page, typed(t)?)))
        .collect();
    let descriptions: Vec<(AnyId, bool, String)> = project
        .devices()
        .filter(|d| !d.description.is_empty())
        .filter_map(|d| {
            let symbols = project.symbols_of_device(d.id);
            let here = symbols.iter().find(|s| s.page == page);
            let symbol = here.or(symbols.first())?;
            Some((symbol.id.into(), here.is_some(), d.description.clone()))
        })
        .collect();
    let mut out = Vec::new();
    for list in [texts, descriptions] {
        let usual = usual_way(list.iter().map(|(_, _, t)| t.as_str()));
        for (id, here, text) in &list {
            if let Some(way) = usual.get(&plain(text))
                && *here
                && text.trim() != *way
            {
                out.push((*id, format!("\"{}\" is \"{way}\" elsewhere", text.trim())));
            }
        }
    }
    out
}

/// The part names in `text`: `K1` and `X2` of "Bridge -K1 and =P1-X2:4, see -K1.".
fn parts_named(text: &str) -> Vec<&str> {
    let mut out: Vec<&str> = Vec::new();
    for (at, _) in text.match_indices('-') {
        let rest = &text[at + 1..];
        let letters = rest.bytes().take_while(|b| b.is_ascii_uppercase()).count();
        let digits = rest[letters..]
            .bytes()
            .take_while(|b| b.is_ascii_digit())
            .count();
        let ends = !rest[letters + digits..].starts_with(char::is_alphanumeric);
        // "RS-F4" and "IP-X4" are words with a hyphen; a tag stands on its own or after = and +.
        let before = text[..at]
            .rsplit(|c: char| c.is_whitespace() || "(,;/".contains(c))
            .next();
        let own = before.is_none_or(|b| b.is_empty() || b.starts_with(['=', '+']));
        let name = &rest[..letters + digits];
        if (1..=3).contains(&letters) && digits > 0 && ends && own && !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

/// The free texts of `page` that name a part the project does not have: the part was renamed or
/// removed after the note was typed.
fn lost_names(project: &Project, page: PageId) -> Vec<(AnyId, String)> {
    let known: BTreeSet<&str> = project
        .devices()
        .map(|d| &d.tag)
        .chain(project.cables().map(|c| &c.tag))
        .flat_map(|tag| &tag.product)
        .map(String::as_str)
        .collect();
    let mut out = Vec::new();
    // Without any part of its own, the project is a sheet of notes about another one.
    if known.is_empty() {
        return out;
    }
    for text in project.texts().filter(|t| t.page == page) {
        let TextContent::Literal { text: words } = &text.content else {
            continue;
        };
        for name in parts_named(words) {
            if !known.contains(name) {
                out.push((
                    text.id.into(),
                    format!("There is no -{name} in this project"),
                ));
            }
        }
    }
    out
}

/// The box without its rim, so that parts that only touch are apart; `None` when nothing is left.
fn inner((lo, hi): Box2) -> Option<Box2> {
    let half = TOUCH / 2.0;
    let small = (
        Point::new(lo.x + half, lo.y + half),
        Point::new(hi.x - half, hi.y - half),
    );
    (small.0.x < small.1.x && small.0.y < small.1.y).then_some(small)
}

/// Whether a level or upright stretch passes through the box.
fn through(a: Point, b: Point, (lo, hi): Box2) -> bool {
    a.x.min(b.x) < hi.x && a.x.max(b.x) > lo.x && a.y.min(b.y) < hi.y && a.y.max(b.y) > lo.y
}

/// Looks at one drawn page. `grid` in mm, 0 for none. A generated page has no findings.
pub fn check_page(project: &Project, catalog: &Catalog, page: PageId, grid: f64) -> Vec<Finding> {
    let Some(this) = project.page(page) else {
        return Vec::new();
    };
    if matches!(this.kind, PageKind::Generated { .. }) {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut add = |look, ids: Vec<AnyId>, text: String| {
        out.push(Finding {
            page,
            look,
            ids,
            text,
        });
    };
    let name = |id| name_of(project, catalog, id);
    let contents = project.page_contents(page);
    let boxes: Vec<(SymbolId, Box2)> = contents
        .symbols
        .iter()
        .filter_map(|&s| Some((s, symbol_box(project, catalog, s)?)))
        .collect();

    for (i, (a, box_a)) in boxes.iter().enumerate() {
        let Some(small) = inner(*box_a) else {
            continue;
        };
        for (b, box_b) in &boxes[i + 1..] {
            if inner(*box_b).is_some_and(|b| overlap(&small, &b)) {
                let text = format!("{} lies over {}", name(*a), name(*b));
                add(Look::PartsOverlap, vec![(*a).into(), (*b).into()], text);
            }
        }
    }
    if let Some(sheet) = SheetSize::of(project, page) {
        for (s, b) in &boxes {
            if off_sheet(sheet, *b).is_some() {
                let text = format!("{} is outside the free part of the sheet", name(*s));
                add(Look::OffSheet, vec![(*s).into()], text);
            }
        }
    }

    let lines = segments(project, &contents.wires);
    for &wire in &contents.wires {
        let Some(w) = project.wire(wire) else {
            continue;
        };
        let own: Vec<AnyId> = w.ends().into_iter().filter_map(owner).collect();
        let mine = || lines.iter().filter(|l| l.0 == wire);
        for (s, b) in &boxes {
            if own.contains(&(*s).into()) {
                continue;
            }
            if let Some(b) = inner(*b)
                && mine().any(|(_, p, q)| through(*p, *q, b))
            {
                let text = format!("A wire runs through {}", name(*s));
                add(Look::WireThroughPart, vec![wire.into(), (*s).into()], text);
            }
        }
        let slanted = |a: Point, b: Point| {
            (a.x - b.x).abs() > EPS && (a.y - b.y).abs() > EPS && !crosses_over(a, b, &lines)
        };
        if mine().any(|&(_, a, b)| slanted(a, b)) {
            let ends: Vec<String> = own
                .iter()
                .filter_map(|id| match id {
                    AnyId::Symbol(s) => Some(name(*s)),
                    _ => None,
                })
                .collect();
            let text = match ends.as_slice() {
                [a, b] => format!("The wire from {a} to {b} is slanted"),
                [a] => format!("A wire at {a} is slanted"),
                _ => "A wire is slanted".to_owned(),
            };
            add(Look::Slanted, vec![wire.into()], text);
        } else if out_of_line(project, w).is_some()
            && let [AnyId::Symbol(a), AnyId::Symbol(b)] = own.as_slice()
        {
            let text = format!("{} and {} almost line up", name(*a), name(*b));
            add(Look::AlmostInLine, vec![(*a).into(), (*b).into()], text);
        }
    }
    for (wire, along) in page_overlaps(project, page) {
        let text = format!("Two wires share {:.0} mm of line", along.length().max(1.0));
        add(
            Look::WireAlongWire,
            vec![wire.into(), along.wire.into()],
            text,
        );
    }
    if grid > 0.0 {
        let off: Vec<AnyId> = page_items(project, page)
            .into_iter()
            .filter(|id| matches!(id, AnyId::Symbol(_) | AnyId::Junction(_)))
            .filter(|id| off_grid_count(project, &[*id], grid) > 0)
            .collect();
        for id in off {
            let what = match id {
                AnyId::Symbol(s) => name(s),
                _ => "A junction".to_owned(),
            };
            add(Look::OffGrid, vec![id], format!("{what} is off the grid"));
        }
    }
    for wrong in crate::location_frame::misplaced(project, catalog, page) {
        if let Some(device) = project.device(wrong.device) {
            let text = format!(
                "{} stands in the frame of {}",
                device.tag,
                wrong.to.parent()
            );
            add(Look::OtherPlace, vec![wrong.symbol.into()], text);
        }
    }
    for (id, text) in two_spellings(project, page) {
        add(Look::TwoSpellings, vec![id], text);
    }
    for (id, text) in lost_names(project, page) {
        add(Look::NoSuchPart, vec![id], text);
    }
    if this.title.trim().is_empty() && !contents.symbols.is_empty() {
        let text = format!("Page {} has no title", this.name);
        add(Look::NoTitle, Vec::new(), text);
    }
    out.sort_by_key(|f| f.look);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::{PlaceOptions, place};
    use novo_core::{DeviceTag, Document, Endpoint, Placement, Tx};

    const COIL: &str = "iec/coils/relay";

    fn put(tx: &mut Tx<'_>, c: &Catalog, page: PageId, x: f64, y: f64) -> SymbolId {
        let symbol = c.get(COIL).unwrap().clone();
        let at = Placement::at(Point::new(x, y));
        place(tx, page, &symbol, at, &PlaceOptions::default()).unwrap()
    }

    fn looks(doc: &Document, c: &Catalog, page: PageId) -> Vec<Look> {
        check_page(doc.project(), c, page, 4.0)
            .into_iter()
            .map(|f| f.look)
            .collect()
    }

    #[test]
    fn a_text_written_in_another_way_elsewhere_is_named() {
        let mut doc = Document::new(Project::new("T"));
        let c = Catalog::builtin();
        let (pages, _) = doc
            .transact("draw", |tx| {
                let pages = [tx.add_page("1")?, tx.add_page("2")?];
                for (page, words) in [
                    (pages[0], "Pump motor"),
                    (pages[0], "Pump motor"),
                    (pages[1], "pump-motor"),
                    // Too short to be words, and two things.
                    (pages[1], "1.5"),
                    (pages[0], "15"),
                ] {
                    let text = TextContent::Literal { text: words.into() };
                    tx.add_text(page, text, Default::default(), None)?;
                }
                Ok(pages)
            })
            .unwrap();
        let found = |page| -> Vec<String> {
            check_page(doc.project(), &c, page, 4.0)
                .into_iter()
                .filter(|f| f.look == Look::TwoSpellings)
                .map(|f| f.text)
                .collect()
        };
        assert!(found(pages[0]).is_empty());
        assert_eq!(
            found(pages[1]),
            ["\"pump-motor\" is \"Pump motor\" elsewhere"]
        );
    }

    #[test]
    fn a_note_about_a_part_that_is_gone_is_named() {
        assert_eq!(
            parts_named("Bridge -K1 and =P1-X2:4 (-Q3), see -K1. Not -5 V, RS-F4 or -K1a."),
            ["K1", "X2", "Q3"]
        );
        let mut doc = Document::new(Project::new("T"));
        let c = Catalog::builtin();
        let note = |tx: &mut Tx, page| {
            let text = TextContent::Literal {
                text: "Set -F2 to 4 A, -K1 has a spare contact".into(),
            };
            tx.add_text(page, text, Default::default(), None)
        };
        let (page, _) = doc
            .transact("draw", |tx| {
                let page = tx.add_page("1")?;
                note(tx, page)?;
                Ok(page)
            })
            .unwrap();
        assert!(!looks(&doc, &c, page).contains(&Look::NoSuchPart));
        doc.transact("a part", |tx| tx.add_device(DeviceTag::product("K1"), ""))
            .unwrap();
        let found: Vec<String> = check_page(doc.project(), &c, page, 4.0)
            .into_iter()
            .filter(|f| f.look == Look::NoSuchPart)
            .map(|f| f.text)
            .collect();
        assert_eq!(found, ["There is no -F2 in this project"]);
    }

    #[test]
    fn a_page_drawn_well_has_nothing_to_look_at() {
        let mut doc = Document::new(Project::new("T"));
        let c = Catalog::builtin();
        let (page, _) = doc
            .transact("draw", |tx| {
                let page = tx.add_page("1")?;
                tx.update::<novo_core::Page>(page, |p| p.title = "Control".into())?;
                put(tx, &c, page, 60.0, 60.0);
                put(tx, &c, page, 100.0, 60.0);
                Ok(page)
            })
            .unwrap();
        assert_eq!(looks(&doc, &c, page), []);
    }

    #[test]
    fn every_kind_of_untidiness_is_found_and_named() {
        let mut doc = Document::new(Project::new("T"));
        let c = Catalog::builtin();
        let (page, _) = doc
            .transact("draw", |tx| {
                let page = tx.add_page("1")?;
                put(tx, &c, page, 60.0, 60.0);
                put(tx, &c, page, 62.0, 60.0);
                put(tx, &c, page, 0.0, 120.0);
                // A wire across the body of a coil, between two points beside it.
                let coil = put(tx, &c, page, 200.0, 100.0);
                let body = symbol_box(tx.project(), &c, coil).unwrap();
                let y = (body.0.y + body.1.y) / 2.0;
                let from = tx.add_junction(page, Point::new(180.0, y))?;
                let to = tx.add_junction(page, Point::new(220.0, y))?;
                tx.connect_on(page, Endpoint::junction(from), Endpoint::junction(to))?;
                Ok(page)
            })
            .unwrap();
        let found = looks(&doc, &c, page);
        for look in [
            Look::PartsOverlap,
            Look::OffSheet,
            Look::WireThroughPart,
            Look::OffGrid,
            Look::NoTitle,
        ] {
            assert!(found.contains(&look), "{look:?} in {found:?}");
        }
        assert!(found.is_sorted(), "the worst first: {found:?}");
        let findings = check_page(doc.project(), &c, page, 4.0);
        let first = &findings[0];
        assert!(first.text.contains(" lies over "), "{}", first.text);
        assert_eq!(first.ids.len(), 2);
    }
}
