//! A drawn frame that names a place (`+FLD`, `=A2+PUMP`) and the devices that stand in it. A frame
//! whose caption is a function or a location says where everything inside it belongs, so the tags
//! of those devices follow from the drawing.

use std::collections::BTreeMap;

use novo_core::{
    Device, DeviceId, DeviceTag, PageId, Point, Project, Result, SymbolId, SymbolRole, Text,
    TextContent, TextId, TextPlacement, Tx, Value,
};
use novo_symbols::page_shape::{LineStyle, PageShape, SHAPE_KEY, ShapeKind};

use crate::catalog::Catalog;
use crate::row::bounds_on_page;

/// Room between the parts and the frame drawn round them, in mm.
const ROOM: f64 = 8.0;

/// A frame that names a place.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaceFrame {
    pub id: TextId,
    pub lo: Point,
    pub hi: Point,
    /// Function and location levels, never a product.
    pub place: DeviceTag,
}

impl PlaceFrame {
    fn holds(&self, p: Point) -> bool {
        self.lo.x < p.x && p.x < self.hi.x && self.lo.y < p.y && p.y < self.hi.y
    }

    fn area(&self) -> f64 {
        (self.hi.x - self.lo.x) * (self.hi.y - self.lo.y)
    }
}

/// A device whose tag does not say the place of the frame it stands in.
#[derive(Debug, Clone, PartialEq)]
pub struct Misplaced {
    pub device: DeviceId,
    pub symbol: SymbolId,
    pub frame: TextId,
    /// The tag it should have.
    pub to: DeviceTag,
}

/// The place `words` name: `+FLD`, `=A2`, `=A2+PUMP`. `None` for any other caption.
pub fn place_of(words: &str) -> Option<DeviceTag> {
    let tag = DeviceTag::parse(words.trim()).ok()?;
    (tag.product.is_empty() && !tag.is_empty()).then_some(tag)
}

/// The frames of a page that name a place.
pub fn frames(project: &Project, page: PageId) -> Vec<PlaceFrame> {
    let of = |id: TextId| {
        let text = project.text(id)?;
        let Some(Value::Text(shape)) = text.properties.get(SHAPE_KEY) else {
            return None;
        };
        let shape = PageShape::parse(shape).filter(|s| s.kind == ShapeKind::Frame)?;
        let TextContent::Literal { text: words } = &text.content else {
            return None;
        };
        let from = project.text_position(id)?;
        let to = from
            + text
                .placement
                .rotation
                .apply(Point::new(shape.to[0], shape.to[1]));
        Some(PlaceFrame {
            id,
            lo: Point::new(from.x.min(to.x), from.y.min(to.y)),
            hi: Point::new(from.x.max(to.x), from.y.max(to.y)),
            place: place_of(words)?,
        })
    };
    let texts = project.page_contents(page).texts;
    texts.into_iter().filter_map(of).collect()
}

/// `tag` with the levels that `place` states in the stead of its own.
fn at_place(tag: &DeviceTag, place: &DeviceTag) -> DeviceTag {
    let mut out = tag.clone();
    if !place.function.is_empty() {
        out.function.clone_from(&place.function);
    }
    if !place.location.is_empty() {
        out.location.clone_from(&place.location);
    }
    out
}

/// The device a symbol belongs to: its own, or the strip of its terminal.
fn owner(project: &Project, symbol: SymbolId) -> Option<DeviceId> {
    match &project.symbol(symbol)?.role {
        SymbolRole::Device { device, .. } => Some(*device),
        SymbolRole::Terminal { terminals } => Some(project.terminal(*terminals.first()?)?.strip),
        _ => None,
    }
}

/// The middle of a symbol on its page.
fn middle(project: &Project, catalog: &Catalog, symbol: SymbolId) -> Option<Point> {
    let s = project.symbol(symbol)?;
    let Some(art) = catalog.get(&s.symbol.0) else {
        return Some(s.placement.origin);
    };
    let (lo, hi) = bounds_on_page(art, &s.placement);
    Some(Point::new((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0))
}

/// The devices that stand in each place of a page: a device goes where its main symbol stands. One
/// without a main symbol, such as a terminal strip, belongs to a frame only when all of it is in
/// there. Of frames inside each other the smallest counts.
pub fn devices_in(
    project: &Project,
    catalog: &Catalog,
    page: PageId,
) -> Vec<(DeviceId, SymbolId, PlaceFrame)> {
    let mut frames = frames(project, page);
    if frames.is_empty() {
        return Vec::new();
    }
    frames.sort_by(|a, b| a.area().total_cmp(&b.area()));
    let mut symbols: BTreeMap<DeviceId, Vec<SymbolId>> = BTreeMap::new();
    let mut mains: BTreeMap<DeviceId, SymbolId> = BTreeMap::new();
    for s in project.symbols() {
        if let Some(device) = owner(project, s.id) {
            symbols.entry(device).or_default().push(s.id);
            if matches!(s.role, SymbolRole::Device { main: true, .. }) {
                mains.insert(device, s.id);
            }
        }
    }
    let frame_of = |symbol: SymbolId| {
        project.symbol(symbol).filter(|s| s.page == page)?;
        let at = middle(project, catalog, symbol)?;
        frames.iter().find(|f| f.holds(at))
    };
    let mut out = Vec::new();
    for (device, all) in symbols {
        let one = match mains.get(&device) {
            Some(main) => frame_of(*main).map(|f| (*main, f)),
            None => frame_of(all[0])
                .filter(|f| {
                    all.iter()
                        .all(|s| frame_of(*s).is_some_and(|o| o.id == f.id))
                })
                .map(|f| (all[0], f)),
        };
        if let Some((symbol, frame)) = one {
            out.push((device, symbol, frame.clone()));
        }
    }
    out
}

/// The devices of a page whose tag says another place than the frame they stand in.
pub fn misplaced(project: &Project, catalog: &Catalog, page: PageId) -> Vec<Misplaced> {
    devices_in(project, catalog, page)
        .into_iter()
        .filter_map(|(device, symbol, frame)| {
            let tag = &project.device(device)?.tag;
            let to = at_place(tag, &frame.place);
            (to != *tag).then_some(Misplaced {
                device,
                symbol,
                frame: frame.id,
                to,
            })
        })
        .collect()
}

/// Gives each device the tag of its place. A tag that is taken there gets the next free number.
/// The tags they have now.
pub fn put_in_place(tx: &mut Tx<'_>, wrong: &[Misplaced]) -> Result<Vec<(DeviceTag, DeviceTag)>> {
    let mut done = Vec::new();
    for one in wrong {
        let Some(was) = tx.project().device(one.device).map(|d| d.tag.clone()) else {
            continue;
        };
        let mut to = one.to.clone();
        let taken = |tag: &DeviceTag| {
            let there = tx.project().devices_by_tag(tag);
            there.iter().any(|d| *d != one.device)
        };
        if taken(&to) && to.number().is_some() {
            let next = tx.project().next_tag_number(&to.parent(), to.letter_code());
            to = to.with_number(next);
        }
        tx.update::<Device>(one.device, |d| d.tag = to.clone())?;
        done.push((was, to));
    }
    Ok(done)
}

/// Draws a dashed frame named `place` round `symbols`; `None` when none of them has a size.
pub fn frame_round(
    tx: &mut Tx<'_>,
    catalog: &Catalog,
    page: PageId,
    symbols: &[SymbolId],
    place: &DeviceTag,
) -> Result<Option<TextId>> {
    let project = tx.project();
    let mut area: Option<(Point, Point)> = None;
    for id in symbols {
        let Some(s) = project.symbol(*id).filter(|s| s.page == page) else {
            continue;
        };
        let Some(art) = catalog.get(&s.symbol.0) else {
            continue;
        };
        let (lo, hi) = bounds_on_page(art, &s.placement);
        area = Some(area.map_or((lo, hi), |(a, b)| {
            (
                Point::new(a.x.min(lo.x), a.y.min(lo.y)),
                Point::new(b.x.max(hi.x), b.y.max(hi.y)),
            )
        }));
    }
    let Some((lo, hi)) = area else {
        return Ok(None);
    };
    let mut shape = PageShape::new(
        ShapeKind::Frame,
        [hi.x - lo.x + 2.0 * ROOM, hi.y - lo.y + 2.0 * ROOM],
    );
    shape.style = LineStyle::Dashed;
    let from = TextPlacement {
        offset: Point::new(lo.x - ROOM, lo.y - ROOM),
        ..TextPlacement::default()
    };
    let words = TextContent::Literal {
        text: place.to_string(),
    };
    let id = tx.add_text(page, words, from, None)?;
    tx.update::<Text>(id, |t| {
        let shape = Value::Text(shape.to_text());
        t.properties.insert(SHAPE_KEY.into(), shape);
    })?;
    Ok(Some(id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_core::{Document, Placement};

    #[test]
    fn devices_in_a_frame_get_its_place_and_a_taken_tag_the_next_number() {
        let catalog = Catalog::builtin();
        let mut doc = Document::default();
        let ((page, devices, symbols), _) = doc
            .transact("draw", |tx| {
                let page = tx.add_page("1")?;
                let mut devices = Vec::new();
                let mut symbols = Vec::new();
                for (tag, x) in [("+CAB-P1", 60.0), ("+CAB-P2", 90.0), ("+CAB-P3", 200.0)] {
                    let device = tx.add_device(DeviceTag::parse(tag)?, "")?;
                    let role = SymbolRole::Device { device, main: true };
                    let at = Placement::at(Point::new(x, 80.0));
                    symbols.push(tx.place_symbol(page, "iec/signalling/lamp", at, vec![], role)?);
                    devices.push(device);
                }
                // The field has a P1 already, drawn nowhere.
                tx.add_device(DeviceTag::parse("+FLD-P1")?, "")?;
                Ok((page, devices, symbols))
            })
            .unwrap();
        assert!(misplaced(doc.project(), &catalog, page).is_empty());
        let place = place_of(" +FLD ").unwrap();
        doc.transact("frame", |tx| {
            frame_round(tx, &catalog, page, &symbols[..2], &place)
        })
        .unwrap();
        let wrong = misplaced(doc.project(), &catalog, page);
        let named: Vec<_> = wrong.iter().map(|w| w.device).collect();
        assert_eq!(named, devices[..2], "the third stands outside");
        doc.transact("place", |tx| put_in_place(tx, &wrong))
            .unwrap();
        let tag = |n: usize| doc.project().device(devices[n]).unwrap().tag.to_string();
        assert_eq!([tag(0), tag(1), tag(2)], ["+FLD-P2", "+FLD-P3", "+CAB-P3"]);
        assert!(misplaced(doc.project(), &catalog, page).is_empty());
    }

    #[test]
    fn only_a_function_or_a_location_is_a_place() {
        for words in ["Control panel", "", "+FLD-K1", "-K1"] {
            assert!(place_of(words).is_none(), "{words}");
        }
        assert_eq!(place_of("=A2+FLD").unwrap().to_string(), "=A2+FLD");
    }
}
