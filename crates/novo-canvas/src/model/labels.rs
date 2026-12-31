//! Label hits, text records and the drawn text of symbols.

use super::*;
use novo_core::DeviceId;
use novo_symbols::page_shape::{
    Caption, PICTURE_KEY, PageShape, SCREEN_ONLY_KEY, SHAPE_KEY, ShapeKind, TEXT_COLOR_KEY,
    parse_color,
};
use novo_symbols::page_table::Cells;

/// Which kind of text a label is, for rename and edit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LabelKind {
    /// The tag of a device's symbol.
    DeviceTag,
    /// The strip tag drawn beside the first terminal in a run.
    StripTag,
    /// The name of a terminal on a strip (`1`, `PE`).
    TerminalName,
    /// The name of an interruption point.
    InterruptionName,
    WireNumber,
    /// The name of a potential, on its feed or its wire.
    Potential,
    Literal,
    Property,
    /// The device's part number, drawn from its part (Delete hides it).
    PartNumber,
    /// Fixed text from a symbol's artwork.
    Fixed,
    /// A cross-reference note next to a symbol (text or a contact table's
    /// text): not edited by double click, but dragged by hand
    /// ([`PageScene::note_offset_after`]).
    Note,
}

/// The kind of the name a symbol of this role shows.
fn role_label_kind(role: &SymbolRole) -> LabelKind {
    match role {
        SymbolRole::Terminal { .. } => LabelKind::TerminalName,
        SymbolRole::Interruption { .. } => LabelKind::InterruptionName,
        SymbolRole::PotentialFeed { .. } => LabelKind::Potential,
        SymbolRole::Device { .. } | SymbolRole::Unassigned => LabelKind::DeviceTag,
    }
}

/// The label under a pick ([`PageScene::label_hit`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LabelHit {
    /// The object the text belongs to: the host of a text record, the symbol
    /// of its tag, the wire of its number.
    pub owner: AnyId,
    /// The text record, when the text is one.
    pub text: Option<TextId>,
    pub kind: LabelKind,
}

/// A device tag as drawn on `page`: the product part alone (`-XM1`) when the
/// tag has the page's own structure, which the title block already names.
/// Properties, reports and pages of another structure keep the full tag.
pub fn drawn_tag(project: &Project, page: PageId, tag: &DeviceTag) -> String {
    let same = project
        .page(page)
        .is_some_and(|p| !p.structure.is_empty() && p.structure.same_structure(tag));
    if same && !tag.product.is_empty() {
        let product = DeviceTag {
            product: tag.product.clone(),
            ..DeviceTag::default()
        };
        return product.to_string();
    }
    tag.to_string()
}

/// The text shown next to a symbol: its device tag, terminal designation,
/// interruption point name or potential name.
pub fn symbol_text(project: &Project, sym: &SymbolInstance) -> Option<String> {
    match &sym.role {
        SymbolRole::Device { device, .. } => project
            .device(*device)
            .map(|d| drawn_tag(project, sym.page, &d.tag)),
        // Terminals sit a few mm apart on a strip, so they show only their
        // own name (1, 2, ...); the full designation (-X1:2) would run over
        // the neighbours. One name per level; levels usually share it.
        SymbolRole::Terminal { terminals } => {
            let mut names: Vec<String> = Vec::new();
            for t in terminals {
                if let Some(n) = project.terminal(*t).map(|t| t.name.clone())
                    && !names.contains(&n)
                {
                    names.push(n);
                }
            }
            (!names.is_empty()).then(|| names.join(" / "))
        }
        SymbolRole::Interruption { name } => Some(name.clone()),
        SymbolRole::PotentialFeed { potential } => {
            project.potential(*potential).map(|p| p.name.clone())
        }
        SymbolRole::Unassigned => None,
    }
}

/// Poles of one device drawn side by side (the three single-pole symbols of
/// a power contactor, 8 mm apart): a pole this close to an earlier pole of
/// the same device and kind shares that pole's tag. Millimetres, between
/// symbol origins.
const POLE_TAG_DX: f64 = 24.0;
/// How close two poles are to share one tag (F15-1, R3-5): a contact on
/// another branch keeps its own tag even 16 mm away, two grid steps right of
/// the hold-in contact, where a learner put the lamp contact. Poles drawn as
/// a row stand 8 or 12 mm apart. Notes still sit alike up to [`POLE_TAG_DX`].
const POLE_SHARE_DX: f64 = 12.0;

const POLE_TAG_DY: f64 = 10.0;

/// Whether `sym` is a symbol whose device already shows its tag beside it.
/// The pins of a plug and the boxes an import draws for the parts of one
/// device name themselves once on a page (a plug of twenty pins, each pin
/// keeping its own number); the poles of one device drawn in a row do the
/// same, so the single-pole symbols (`*_1p`) of a three-pole contactor or
/// breaker do not print their tag three times over each other. Two contacts of a device far apart keep a tag each.
pub(super) fn repeats_pin_tag(project: &Project, sym: &SymbolInstance) -> bool {
    let SymbolRole::Device { device, .. } = &sym.role else {
        return false;
    };
    let path = novo_symbols::Pack::path_of(&sym.symbol.0);
    if matches!(path, "connectivity/device_pin" | "import/box") {
        return project
            .symbols_of_device(*device)
            .into_iter()
            .any(|o| o.id < sym.id && o.page == sym.page && o.symbol == sym.symbol);
    }
    // The first pole of a row is the leftmost (then the topmost, then the
    // oldest): it does not depend on the order the poles were placed in, and
    // nothing stands left of it for the tag.
    pole_row(project, sym).is_some_and(|row| {
        row.iter().any(|o| {
            precedes(o, sym)
                && (o.placement.origin.x - sym.placement.origin.x).abs() <= POLE_SHARE_DX
        })
    })
}

/// The device property that turns the part number on (`true`) or off
/// (`false`) for that device; without it the Preferences default applies.
pub const SHOW_PART_KEY: &str = "show_part";

/// The symbol that carries a device's part number: its main symbol, or the
/// first symbol when it has none; a pole that only repeats the tag of a row
/// gives way to the pole that shows it.
pub fn part_number_symbol(project: &Project, device: DeviceId) -> Option<SymbolId> {
    let mut shown: Vec<&SymbolInstance> = project
        .symbols_of_device(device)
        .into_iter()
        .filter(|s| matches!(s.role, SymbolRole::Device { .. }) && !repeats_pin_tag(project, s))
        .collect();
    shown.sort_by_key(|s| {
        let main = matches!(s.role, SymbolRole::Device { main: true, .. });
        (!main, s.id)
    });
    shown.first().map(|s| s.id)
}

/// Whether a device writes its part on the drawing: its own choice, else the
/// default.
pub fn part_number_wanted(project: &Project, device: DeviceId, default: bool) -> bool {
    match project
        .device(device)
        .and_then(|d| d.properties.get(SHOW_PART_KEY))
    {
        Some(novo_core::Value::Bool(b)) => *b,
        _ => default,
    }
}

/// The part number lines a symbol draws, `None` when it draws none.
pub(super) fn part_number_lines(
    project: &Project,
    sym: &SymbolInstance,
    default: bool,
) -> Option<Vec<String>> {
    let SymbolRole::Device { device, .. } = &sym.role else {
        return None;
    };
    if !part_number_wanted(project, *device, default)
        || part_number_symbol(project, *device) != Some(sym.id)
    {
        return None;
    }
    project.part_number_text(*device).map(|t| vec![t])
}

/// The device property that writes the device's description on the drawing (`true`). Without it
/// the description stays in the lists only.
pub const SHOW_DESCRIPTION_KEY: &str = "show_description";

/// The longest line of a description on the drawing, in characters; a longer one goes on below.
const DESCRIPTION_LINE: usize = 26;

/// Whether a device writes its description on the drawing.
pub fn description_wanted(project: &Project, device: DeviceId) -> bool {
    project
        .device(device)
        .and_then(|d| d.properties.get(SHOW_DESCRIPTION_KEY))
        == Some(&novo_core::Value::Bool(true))
}

/// The description lines a symbol draws, none when it draws none. They sit with the symbol that
/// carries the part number, in the language the drawing is shown in.
pub(super) fn description_lines(
    project: &Project,
    sym: &SymbolInstance,
    language: Option<&super::DrawingLanguage>,
) -> Vec<String> {
    let SymbolRole::Device { device, .. } = &sym.role else {
        return Vec::new();
    };
    if !description_wanted(project, *device) || part_number_symbol(project, *device) != Some(sym.id)
    {
        return Vec::new();
    }
    let typed = project.device(*device).map_or("", |d| d.description.trim());
    super::language::shown(language, typed, "\n")
        .lines()
        .flat_map(|line| wrapped(line, DESCRIPTION_LINE))
        .collect()
}

/// `text` in lines of at most `width` characters, broken between words. A single word longer than
/// that keeps its line.
pub(super) fn wrapped(text: &str, width: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(line) if line.chars().count() + 1 + word.chars().count() <= width => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_owned()),
        }
    }
    lines
}

/// Whether `sym` is a pole symbol: a contact (`contacts/*`) or a single-pole
/// main contact (`*_1p`), the parts a multi-pole device is drawn from.
fn is_pole(sym: &SymbolInstance) -> bool {
    let path = novo_symbols::Pack::path_of(&sym.symbol.0);
    path.ends_with("_1p") || path.starts_with("contacts/")
}

/// The other poles of `sym`'s device drawn in a row with it (same page,
/// same symbol, close by), or `None` when `sym` is not a pole.
fn pole_row<'p>(project: &'p Project, sym: &SymbolInstance) -> Option<Vec<&'p SymbolInstance>> {
    let SymbolRole::Device { device, .. } = &sym.role else {
        return None;
    };
    if !is_pole(sym) {
        return None;
    }
    Some(
        project
            .symbols_of_device(*device)
            .into_iter()
            .filter(|o| {
                o.id != sym.id
                    && o.page == sym.page
                    && o.symbol == sym.symbol
                    && (o.placement.origin.x - sym.placement.origin.x).abs() <= POLE_TAG_DX
                    && (o.placement.origin.y - sym.placement.origin.y).abs() <= POLE_TAG_DY
            })
            .collect(),
    )
}

/// Whether `a` comes before `b` in a row: left, then up, then older.
fn precedes(a: &SymbolInstance, b: &SymbolInstance) -> bool {
    let (pa, pb) = (a.placement.origin, b.placement.origin);
    pa.x.total_cmp(&pb.x)
        .then(pa.y.total_cmp(&pb.y))
        .then(a.id.cmp(&b.id))
        .is_lt()
}

/// Whether `sym` is one of several poles of its device drawn in a row. Its
/// notes (the cross reference) then sit right of the pole on its centre
/// line, the same for every pole, instead of hanging under whichever pole
/// shows the tag.
pub(super) fn in_pole_row(project: &Project, sym: &SymbolInstance) -> bool {
    pole_row(project, sym).is_some_and(|row| !row.is_empty())
}

/// The shape a free text draws, if it is the caption of one.
pub fn page_shape(text: &novo_core::Text) -> Option<PageShape> {
    match text.properties.get(SHAPE_KEY) {
        Some(novo_core::Value::Text(t)) => PageShape::parse(t),
        _ => None,
    }
}

/// The file of a picture, as base64.
fn picture_of(text: &novo_core::Text) -> Option<&str> {
    match text.properties.get(PICTURE_KEY) {
        Some(novo_core::Value::Text(data)) => Some(data),
        _ => None,
    }
}

/// Where the caption of `shape` stands once it is turned, from the place of the text.
fn caption_of(shape: &PageShape, turned: novo_core::Rotation) -> Caption {
    let to = turned.apply(novo_core::Point::new(shape.to[0], shape.to[1]));
    PageShape {
        to: [to.x, to.y],
        ..shape.clone()
    }
    .caption()
}

/// A dimension: its lines and the number with the typed words after it. It is worked out as it lies
/// on the page, so the number reads upright after a turn.
fn draw_dimension(
    item: &mut Item,
    shape: &PageShape,
    (words, height): (String, f32),
    turned: novo_core::Rotation,
    pos: novo_core::Point,
    stroke: Stroke,
) {
    use novo_core::Rotation::{R90, R270};
    let to = turned.apply(novo_core::Point::new(shape.to[0], shape.to[1]));
    let quarter = matches!(turned, R90 | R270);
    let dimension = shape.turned_to([to.x, to.y], quarter).dimension();
    let place = |[x, y]: [f64; 2]| vec(pos + novo_core::Point::new(x, y));
    for line in dimension.strokes() {
        item.primitives.push(Primitive::stroked(
            Shape::polyline(line.into_iter().map(place), false),
            stroke,
        ));
    }
    #[allow(clippy::cast_possible_truncation)]
    let turn = dimension.turn as f32;
    item.labels.push(
        Label::new(place(dimension.words_at), dimension.said(&words), height)
            .anchored(Anchor::BottomCenter)
            .rotated(turn)
            .colored(stroke.color),
    );
}

impl PageScene {
    /// The label a pick hit, with what it belongs to and what kind of text
    /// it is, so a double click can rename a tag, a wire number or a free
    /// text. `None` when the pick did not hit text.
    /// Whether label `index` of the item is one of the symbol's pin names or numbers, which are
    /// placed after its cross-reference note and are not part of it.
    fn is_pin_label(&self, item: ItemId, index: usize) -> bool {
        self.scene
            .get(item)
            .and_then(|item| item.labels.get(index))
            .is_some_and(|label| label.alt.is_some())
    }

    pub fn label_hit(&self, project: &Project, hit: &Hit) -> Option<LabelHit> {
        let index = hit.label?;
        let id = self.model_id(hit.id)?;
        match id {
            AnyId::Text(t) => {
                let text = project.text(t)?;
                let kind = match text.content {
                    TextContent::DeviceTag => text
                        .attached_to
                        .and_then(|h| match h {
                            AnyId::Symbol(s) => project.symbol(s),
                            _ => None,
                        })
                        .map_or(LabelKind::DeviceTag, |s| role_label_kind(&s.role)),
                    TextContent::WireNumber => LabelKind::WireNumber,
                    TextContent::Potential => LabelKind::Potential,
                    TextContent::Literal { .. } => LabelKind::Literal,
                    TextContent::Property { .. } => LabelKind::Property,
                };
                Some(LabelHit {
                    owner: text.attached_to.unwrap_or(id),
                    text: Some(t),
                    kind,
                })
            }
            // A symbol's own tag is its first label when no text record
            // draws it; everything after is the canvas's own text.
            AnyId::Symbol(s) => {
                let sym = project.symbol(s)?;
                if self.strip_tag_slots.get(&s) == Some(&index)
                    && let SymbolRole::Terminal { terminals } = &sym.role
                    && let Some(terminal) = terminals.first().and_then(|t| project.terminal(*t))
                {
                    return Some(LabelHit {
                        owner: AnyId::Device(terminal.strip),
                        text: None,
                        kind: LabelKind::StripTag,
                    });
                }
                let has_record = project.texts_of(s).into_iter().any(|t| {
                    project
                        .text(t)
                        .is_some_and(|t| t.content == TextContent::DeviceTag)
                });
                let tag = index == 0 && !has_record && symbol_text(project, sym).is_some();
                Some(LabelHit {
                    owner: id,
                    text: None,
                    kind: if tag {
                        role_label_kind(&sym.role)
                    } else if self.part_slots.get(&s).is_some_and(|p| p.labels == index) {
                        LabelKind::PartNumber
                    } else if self.note_slots.get(&s).is_some_and(|n| index >= n.labels)
                        && !self.is_pin_label(hit.id, index)
                    {
                        LabelKind::Note
                    } else {
                        LabelKind::Fixed
                    },
                })
            }
            AnyId::Wire(_) => Some(LabelHit {
                owner: id,
                text: None,
                kind: LabelKind::WireNumber,
            }),
            _ => None,
        }
    }

    /// The lines and cells of a table. `place` turns mm from the corner of the table into a place
    /// on the page.
    #[allow(clippy::too_many_arguments)]
    fn draw_table(
        &self,
        project: &Project,
        item: &mut Item,
        words: &str,
        shape: &PageShape,
        text: &novo_core::Text,
        stroke: Stroke,
        place: &dyn Fn([f64; 2]) -> glam::Vec2,
    ) {
        let mut cells = Cells::parse(words);
        for cell in cells.rows.iter_mut().flatten() {
            let said = language::shown(self.language.as_ref(), cell, " / ");
            *cell = self.with_fields(project, said);
        }
        let advance = crate::text::advance(shape.header);
        let layout = cells.layout(text.height_mm, f64::from(advance));
        for line in layout.lines() {
            item.primitives.push(Primitive::stroked(
                Shape::polyline(line.into_iter().map(place), false),
                stroke,
            ));
        }
        let turn = angle(text.placement.rotation);
        for c in 0..cells.columns() {
            let right = cells.is_number(c, shape.header);
            let (x, anchor) = if right {
                (layout.left(c + 1) - layout.pad, Anchor::CenterRight)
            } else {
                (layout.left(c) + layout.pad, Anchor::CenterLeft)
            };
            for (r, cell) in cells.rows.iter().map(|row| &row[c]).enumerate() {
                if cell.is_empty() {
                    continue;
                }
                let y = layout.row * (r as f64 + 0.5);
                item.labels.push(
                    Label::new(place([x, y]), cell.clone(), text.height_mm as f32)
                        .anchored(anchor)
                        .rotated(turn)
                        .bolded(shape.header && r == 0)
                        .fitted_to((layout.columns[c] - layout.pad) as f32)
                        .inside()
                        .colored(stroke.color),
                );
            }
        }
    }

    /// A QR code, black on white on any background. Without words, or with too many, a frame on the
    /// screen says so and nothing goes on paper.
    fn draw_qr(
        &self,
        item: &mut Item,
        words: &str,
        shape: &PageShape,
        place: &dyn Fn([f64; 2]) -> Vec2,
    ) {
        use novo_symbols::qr::{QUIET, Qr};
        let [x, y] = shape.to;
        let side = x.abs().min(y.abs());
        // The top left corner, whichever way the shape was drawn.
        let from = [x.min(0.0), y.min(0.0)];
        let rect = |x: f64, y: f64, w: f64, h: f64| {
            let (a, b) = (
                place([from[0] + x, from[1] + y]),
                place([from[0] + x + w, from[1] + y + h]),
            );
            Shape::rect(a.min(b), a.max(b))
        };
        let Some(code) = Qr::new(words) else {
            if !self.style.paper {
                let ink = self.style.note_warning_color;
                let line = Stroke::world(0.25, ink);
                item.primitives
                    .push(Primitive::stroked(rect(0.0, 0.0, side, side), line));
                let said = if words.is_empty() {
                    "QR code without words"
                } else {
                    "Too long for a QR code"
                };
                item.labels.push(
                    Label::new(place([from[0], from[1] + side + 1.0]), said, 2.5)
                        .anchored(Anchor::TopLeft)
                        .colored(ink),
                );
            }
            return;
        };
        let (white, black) = (Color::rgb(255, 255, 255), Color::rgb(0, 0, 0));
        #[allow(clippy::cast_precision_loss)]
        let (one, edge) = {
            let one = side / (code.size + 2 * QUIET) as f64;
            (one, one * QUIET as f64)
        };
        item.primitives
            .push(Primitive::filled(rect(0.0, 0.0, side, side), white));
        for (row, column, length) in code.runs() {
            #[allow(clippy::cast_precision_loss)]
            let (row, column, length) = (row as f64, column as f64, length as f64);
            // A hair taller, or a light line shows between the rows.
            let at = rect(
                edge + column * one,
                edge + row * one,
                length * one,
                one * 1.02,
            );
            item.primitives.push(Primitive::filled(at, black));
        }
    }

    pub(super) fn sync_text(&mut self, project: &Project, id: TextId) {
        self.sync_fill(project, id);
        let Some(text) = project.text(id).filter(|t| t.page == self.page) else {
            self.text_hosts.remove(&id);
            self.remove(id.into());
            return;
        };
        let screen_only =
            text.properties.get(SCREEN_ONLY_KEY) == Some(&novo_core::Value::Bool(true));
        if screen_only && self.style.paper {
            self.text_hosts.remove(&id);
            self.remove(id.into());
            return;
        }
        match text.attached_to {
            Some(host) => self.text_hosts.insert(id, host),
            None => self.text_hosts.remove(&id),
        };
        let shape = page_shape(text);
        let table = (shape.as_ref()).is_some_and(|s| s.kind == ShapeKind::Table);
        let qr = (shape.as_ref()).is_some_and(|s| s.kind == ShapeKind::Qr);
        // A label whose source is missing (an unnumbered wire) shows nothing
        // and has nothing to pick.
        let typed = project.text_string(id).unwrap_or_default();
        let shown = match text.content {
            // The words of a table are its cells: each is a text of its own.
            _ if table => typed,
            // One address, whatever the language.
            _ if qr => typed,
            TextContent::Literal { .. } | TextContent::Property { .. } => {
                language::shown(self.language.as_ref(), &typed, "\n")
            }
            _ => typed,
        };
        let shown = match text.content {
            TextContent::Literal { .. } if !table => self.with_fields(project, shown),
            _ => shown,
        };
        let Some(pos) = project
            .text_position(id)
            .filter(|_| !shown.is_empty() || shape.is_some())
        else {
            self.remove(id.into());
            return;
        };
        let color = match text.content {
            // Paler, so it is told from what goes on paper.
            _ if screen_only => self.style.note_dim_color,
            TextContent::DeviceTag => self.style.tag_color,
            TextContent::WireNumber | TextContent::Potential => self.style.wire.color,
            TextContent::Literal { .. } | TextContent::Property { .. } => self.style.symbol.color,
        };
        let color = match text.properties.get(TEXT_COLOR_KEY) {
            Some(novo_core::Value::Text(own)) => {
                parse_color(own).map_or(color, |[r, g, b]| crate::style::Color::rgb(r, g, b))
            }
            _ => color,
        };
        let mut item = Item::new(self.layers.texts);
        if let Some(shape) = shape {
            let place = |[x, y]: [f64; 2]| {
                vec(pos + text.placement.rotation.apply(novo_core::Point::new(x, y)))
            };
            let ink = shape
                .color
                .map_or(color, |[r, g, b]| crate::style::Color::rgb(r, g, b));
            let stroke = Stroke::world(shape.width_mm as f32, ink);
            if table {
                self.draw_table(project, &mut item, &shown, &shape, text, stroke, &place);
                self.put(id.into(), item);
                return;
            }
            if qr {
                self.draw_qr(&mut item, &shown, &shape, &place);
                self.put(id.into(), item);
                return;
            }
            if shape.kind == ShapeKind::Dimension {
                let words = (shown, text.height_mm as f32);
                draw_dimension(
                    &mut item,
                    &shape,
                    words,
                    text.placement.rotation,
                    pos,
                    stroke,
                );
                self.put(id.into(), item);
                return;
            }
            for line in shape.strokes() {
                item.primitives.push(Primitive::stroked(
                    Shape::polyline(line.into_iter().map(place), false),
                    stroke,
                ));
            }
            if shape.kind == ShapeKind::Picture {
                item.photo = picture_of(text).map(|data| {
                    let (a, b) = (place([0.0, 0.0]), place(shape.to));
                    crate::Photo::new(crate::Aabb::new(a.min(b), a.max(b)), data)
                });
            }
            if !shown.is_empty() {
                // The words stay upright however the shape is turned.
                let (at, anchor) = match caption_of(&shape, text.placement.rotation) {
                    Caption::Corner(at) => (at, Anchor::TopLeft),
                    Caption::Above(at) => (at, Anchor::BottomCenter),
                    Caption::Middle(at) => (at, Anchor::Center),
                    Caption::Below(at) => (at, Anchor::TopCenter),
                };
                let at = vec(pos + novo_core::Point::new(at[0], at[1]));
                item.labels.push(
                    Label::new(at, shown, text.height_mm as f32)
                        .anchored(anchor)
                        .colored(ink),
                );
            }
            self.put(id.into(), item);
            return;
        }
        item.labels.push(
            Label::new(vec(pos), shown, text.height_mm as f32)
                .anchored(anchor(text.placement.anchor))
                .rotated(angle(text.placement.rotation))
                .colored(color),
        );
        self.put(id.into(), item);
    }
}
