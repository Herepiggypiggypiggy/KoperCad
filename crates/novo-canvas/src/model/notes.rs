//! Symbol notes and the placement of tags and notes.

use super::*;
use crate::geom::ChangedBoxes;

/// How far a device tag keeps from the page frame lines, in mm, plus this
/// fraction of its own width. Text is drawn no smaller than a readable pixel
/// size, so at the fit zoom of a small window it is wider than its box in mm
/// (about 1.7 times at A3 in 1366 px): the extra room keeps it off the border
/// there too.
const TAG_FRAME_CLEAR: f32 = 1.5;

const TAG_FRAME_CLEAR_PER_WIDTH: f32 = 0.8;

/// Text drawn next to a symbol that the model does not hold itself, such
/// as a cross reference (`/2.3` under a contact, a coil's contact image).
/// It is part of the printed drawing, so it lives in the scene: the canvas
/// and the PDF show the same text in the same place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SymbolNote {
    pub symbol: SymbolId,
    /// One line per row.
    pub lines: Vec<String>,
    /// Draw in [`ModelStyle::note_warning_color`].
    pub warning: bool,
    /// Where the note sits relative to its symbol.
    pub anchor: NoteAnchor,
    /// A coil's contact table, drawn under the symbol with the contact
    /// symbols, pins and locations in columns; `lines` then holds only
    /// what goes below the table (warnings). Empty: `lines` is the note.
    pub rows: Vec<NoteRow>,
    /// How tightly the table is drawn.
    pub density: NoteDensity,
    /// Whether the note is drawn at [`ModelStyle::note_fade_alpha`] so it
    /// stays out of the way of lines, parts and text it overlaps.
    pub fade: NoteFade,
}

/// How much of a note is drawn on screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NoteFade {
    /// Full opacity.
    #[default]
    Clear,
    /// Always at the fade opacity.
    Faded,
    /// At the fade opacity only while it overlaps a wire, a symbol or text
    /// that no free place nearby avoids (or that its person moved it onto);
    /// at full opacity otherwise.
    WhereCrossed,
}

/// Where a [`SymbolNote`] sits relative to its symbol's ink.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NoteAnchor {
    /// Above the top right corner.
    #[default]
    TopRight,
    /// Under the symbol, left-aligned with it: a coil's contact image
    /// (IEC 61082).
    Below,
    /// Right of the symbol on its centre line, under the tag when it has
    /// one: a contact's or interruption point's single reference.
    Right,
    /// Like `Right`, for a device's part and rating text (a transformer's
    /// type, voltages and power): it is drawing data, so it is kept like a
    /// tag and not dropped first as a cross reference is.
    Part,
}

/// How far the user moved the symbol's note from where its anchor puts it.
fn note_offset(sym: &SymbolInstance) -> Option<Vec2> {
    let get = |key: &str| match sym.properties.get(key) {
        Some(novo_core::Value::Float(v)) => Some(*v as f32),
        Some(novo_core::Value::Int(v)) => Some(*v as f32),
        _ => None,
    };
    let (dx, dy) = (get(NOTE_DX), get(NOTE_DY));
    (dx.is_some() || dy.is_some()).then(|| Vec2::new(dx.unwrap_or(0.0), dy.unwrap_or(0.0)))
}

pub(super) use crate::text::wrap_lines;

/// A device's tag in its symbol's item (the first label): where the symbol's
/// library asks for it, and where it is drawn after the free place search
/// (see `PageScene::place_tags`).
#[derive(Clone, Debug)]
pub(super) struct TagSlot {
    pub(super) preferred: (Vec2, Anchor),
    /// The symbol's ink, which the free places are measured from.
    pub(super) ink: crate::Aabb,
    /// Where the tag is drawn now.
    pub(super) at: (Vec2, Anchor),
}

/// A note in its symbol's item: its text, or under a coil its contact
/// table, drawn after everything else the item has.
#[derive(Clone, Debug)]
pub(super) struct NoteSlot {
    /// How many primitives and labels the item has before the note.
    pub(super) primitives: usize,
    pub(super) labels: usize,
    /// The symbol's ink, which the free places are measured from.
    ink: crate::Aabb,
    what: NoteWhat,
    /// The user's offset from the default place (zero when never moved).
    offset: Vec2,
    /// Where the anchor asks for the note (with the user's offset).
    preferred: (Vec2, Anchor),
    /// Where the note is drawn now: `(position, anchor of the whole note)`.
    at: (Vec2, Anchor),
    /// The note's place when the user moved it: it stays there.
    moved: bool,
    /// The note's fade, from its [`SymbolNote`].
    fade: NoteFade,
    /// The note still overlaps a wire, a symbol or text at `at`.
    pub(super) crossed: bool,
    /// Drawing data (a part and rating text) that keeps off the page frame,
    /// like a tag does; a cross reference may cross it.
    off_frame: bool,
}

#[derive(Clone, Debug)]
enum NoteWhat {
    /// A line or lines of text, at the place its anchor asks for.
    Text(Label),
    /// A contact table (and the warning under it), `size` big.
    Table { note: SymbolNote, size: Vec2 },
}

/// The strip where a wire leaves the pin at `at` on the edge of its symbol's `ink`, or `None` for
/// a pin inside the symbol.
fn pin_lane(at: Vec2, ink: &crate::Aabb) -> Option<crate::Aabb> {
    const LONG: f32 = 6.0;
    const HALF: f32 = 0.5;
    const EDGE: f32 = 0.6;
    let out = if at.y >= ink.max.y - EDGE {
        Vec2::new(0.0, LONG)
    } else if at.y <= ink.min.y + EDGE {
        Vec2::new(0.0, -LONG)
    } else if at.x >= ink.max.x - EDGE {
        Vec2::new(LONG, 0.0)
    } else if at.x <= ink.min.x + EDGE {
        Vec2::new(-LONG, 0.0)
    } else {
        return None;
    };
    Some(crate::Aabb::new(at, at + out).expand(HALF))
}

/// The least distance from its symbol's ink, in mm, that a change can still
/// move a note from (see [`NoteSlot::reach`] for the real, per-note value).
const NOTE_REACH: f32 = 60.0;

impl NoteSlot {
    /// How far from the symbol's ink a change can reach the note: the last
    /// search ring, the slide along a side, and the note's own size, but not
    /// less than [`NOTE_REACH`]. A tall contact table reaches farther than a
    /// line of text.
    fn reach(&self, height: f32) -> f32 {
        let size = match &self.what {
            NoteWhat::Table { size, .. } => *size,
            NoteWhat::Text(base) => {
                let b = base.bounds();
                b.max - b.min
            }
        };
        (crate::note_place::MAX_RING
            + 1.0
            + 4.0 * height
            + size.x.max(size.y)
            + crate::note_place::PAD)
            .max(NOTE_REACH)
    }
}

/// Symbol properties (in mm) a user-moved note's offset is kept in, from
/// the place its anchor asks for.
pub const NOTE_DX: &str = "note_dx";

pub const NOTE_DY: &str = "note_dy";

/// How much nearer a part number stands to its own device than to another, in mm.
const CLEARLY: f32 = 1.0;

/// Air between a part number and the drawing or tag of another device, in mm: a number that runs
/// up to the `Q` of the flow switch beside it reads as if the `Q` belonged to it.
const FOREIGN_AIR: f32 = 1.5;

/// Air between a contact table and its coil or the names of the pins, in mm.
const TABLE_AIR: f32 = 2.0;

/// Two names of one row of terminals, in mm, need this much room between
/// them besides their own width: the terminal's body and some air.
const NAME_ROOM: f64 = 4.6;

/// Where the name of a terminal in a tight row goes instead of the place its symbol asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum NameSpot {
    /// A small shift along the symbol's y axis (mm).
    Shift(f32),
    /// Right of the lead, centred on this height in the symbol (mm).
    Beside(f32),
    /// Right of the lead and standing upright, over this span in the symbol (mm).
    Upright(f32, f32),
}

/// A name right of its lead starts this far from it (mm).
pub(super) const NAME_OFF_LEAD: f32 = 1.6;

/// A name beside its lead must end before the next terminal's: the gap needs its width plus this.
const BESIDE_ROOM: f64 = 2.4;

/// The gap an upright name needs (mm): its offset, its height and some air.
const UPRIGHT_ROOM: f64 = 5.6;

/// The free stretch of lead beside which a terminal's name fits, as the height of a level name's
/// centre in the symbol and whether an upright name runs up from there (`true`) or down. The
/// drawing right of the circle (the earth sign, the N) and the bar of connected terminals are
/// kept clear. `None` for a shape without such a stretch.
fn lead_spot(symbol: &str) -> Option<(f32, bool)> {
    match novo_symbols::Pack::path_of(symbol) {
        "terminals/terminal" | "terminals/terminal_n" | "terminals/terminal_pe" => {
            Some((0.9, true))
        }
        "terminals/terminal_fused" | "terminals/terminal_disconnect" => Some((0.0, true)),
        "terminals/terminal_end" | "terminals/terminal_n_end" | "terminals/terminal_pe_end" => {
            Some((4.8, true))
        }
        // The jumper bar runs over the upper leads.
        "terminals/terminal_bridged" => Some((7.2, false)),
        "terminals/terminal_end_bridged" => Some((4.8, true)),
        _ => None,
    }
}

/// Where the names of a row of terminals go when they are so tight that the names beside the
/// circles would run into the next terminal: right of the lead, on one row, each checked against
/// the gap to its own neighbour (of any strip), and upright where it is wider than that gap. A
/// row with a shape that has no room there (a stacked terminal) alternates on two levels
/// instead. Only terminals whose wires run up and down (a row side by side on the page); a
/// column of terminals has room already.
pub(super) fn terminal_levels(project: &Project, page: PageId) -> HashMap<SymbolId, NameSpot> {
    use novo_core::Rotation;
    // Level shift: the name's anchor sits at the body's middle, 4 mm down.
    const LEVEL: f32 = 2.4;
    struct Name {
        x: f64,
        id: SymbolId,
        width: f64,
        spot: Option<(f32, bool)>,
        /// The name grows to the right on the page (a half turn or a mirror turns it).
        right: bool,
    }
    let mut rows: HashMap<i64, Vec<Name>> = HashMap::new();
    for id in project.page_contents(page).symbols {
        let Some(sym) = project.symbol(id) else {
            continue;
        };
        if !matches!(sym.placement.rotation, Rotation::R0 | Rotation::R180)
            || !matches!(sym.role, SymbolRole::Terminal { .. })
        {
            continue;
        }
        let Some(text) = symbol_text(project, sym) else {
            continue;
        };
        rows.entry((sym.placement.origin.y / 2.5).round() as i64)
            .or_default()
            .push(Name {
                x: sym.placement.origin.x,
                id,
                width: text.chars().count() as f64 * 3.0 * f64::from(crate::text::ADVANCE),
                spot: lead_spot(&sym.symbol.0),
                right: (sym.placement.rotation == Rotation::R0) != sym.placement.mirrored,
            });
    }
    let mut levels = HashMap::new();
    for (_, mut row) in rows {
        row.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.id.cmp(&b.id)));
        // Runs: neighbours at most STRIP_RUN_GAP apart.
        for run in row.chunk_by(|a, b| b.x - a.x <= STRIP_RUN_GAP) {
            let pitch = run
                .windows(2)
                .map(|w| w[1].x - w[0].x)
                .fold(f64::INFINITY, f64::min);
            let widest = run.iter().map(|r| r.width).fold(0.0, f64::max);
            if run.len() < 2 || pitch >= widest + NAME_ROOM {
                continue;
            }
            let gap = |i: usize| {
                let next = if run[i].right {
                    run.get(i + 1)
                } else {
                    i.checked_sub(1).map(|k| &run[k])
                };
                next.map_or(f64::INFINITY, |n| (n.x - run[i].x).abs())
            };
            let fits = |i: usize| {
                run[i].spot.is_some() && gap(i) >= UPRIGHT_ROOM.min(run[i].width + BESIDE_ROOM)
            };
            let beside = (0..run.len()).all(fits);
            for (i, name) in run.iter().enumerate() {
                let spot = match name.spot.filter(|_| beside) {
                    None => NameSpot::Shift(if i % 2 == 0 { -LEVEL } else { LEVEL }),
                    Some((y, _)) if gap(i) >= name.width + BESIDE_ROOM => NameSpot::Beside(y),
                    Some((y, up)) => {
                        let (near, width) = (if up { y + 1.5 } else { y - 1.5 }, name.width as f32);
                        NameSpot::Upright(near, if up { near - width } else { near + width })
                    }
                };
                levels.insert(name.id, spot);
            }
        }
    }
    levels
}

/// The terminals with a terminal of another strip within `CROWD` to their
/// left on the same row: a strip name placed left of them would run into
/// that strip's terminal names.
pub(super) fn terminal_crowds(
    project: &Project,
    page: PageId,
) -> std::collections::HashSet<SymbolId> {
    use novo_core::Rotation;
    const CROWD: f64 = 40.0;
    // Per line (a row of horizontal terminals, a column of rotated ones):
    // position along it, symbol and its strip (none for a device, such as
    // a PE block). A device is on both kinds of line.
    type Entry = (f64, SymbolId, Option<novo_core::DeviceId>);
    let mut rows: HashMap<(bool, i64), Vec<Entry>> = HashMap::new();
    for id in project.page_contents(page).symbols {
        let Some(sym) = project.symbol(id) else {
            continue;
        };
        let o = sym.placement.origin;
        let strip = match &sym.role {
            SymbolRole::Terminal { terminals } => {
                let Some(t) = terminals.first().and_then(|t| project.terminal(*t)) else {
                    continue;
                };
                Some(t.strip)
            }
            SymbolRole::Device { .. } => None,
            _ => continue,
        };
        let vertical = matches!(sym.placement.rotation, Rotation::R90 | Rotation::R270);
        if strip.is_none() || !vertical {
            rows.entry((false, (o.y / 2.5).round() as i64))
                .or_default()
                .push((o.x, id, strip));
        }
        if strip.is_none() || vertical {
            rows.entry((true, (o.x / 2.5).round() as i64))
                .or_default()
                .push((o.y, id, strip));
        }
    }
    let mut crowded = std::collections::HashSet::new();
    for (_, mut row) in rows {
        row.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for (i, (x, id, strip)) in row.iter().enumerate() {
            if strip.is_none() {
                continue;
            }
            // A device (a PE block, a wide marker) has its origin
            // somewhere inside its body: it counts a little behind too.
            let device_near = row
                .iter()
                .any(|(px, _, s)| s.is_none() && (-14.0..=CROWD).contains(&(x - px)));
            let other = device_near
                || row[..i]
                    .iter()
                    .rev()
                    .take_while(|(px, ..)| x - px <= CROWD)
                    .any(|(px, _, s)| px < x && s != strip);
            if other {
                crowded.insert(*id);
            }
        }
    }
    crowded
}

/// The anchor of a tag whose library position was moved by `place`. The tag
/// stays horizontal, so mirroring or a half turn cannot turn its text; what
/// they turn is the side the text grows to, and the anchor has to follow, or
/// the text grows back over the symbol it was moved away from. A quarter
/// turn moves the position only: the text still grows sideways.
pub(super) fn tag_anchor_after(anchor: Anchor, place: &crate::shape::Placement) -> Anchor {
    use Anchor::*;
    let grows = match anchor {
        TopLeft | CenterLeft | BottomLeft => 1.0,
        TopRight | CenterRight | BottomRight => -1.0,
        TopCenter | Center | BottomCenter => return anchor,
    };
    let x = place.affine().transform_vector2(Vec2::new(grows, 0.0)).x;
    match (anchor, x) {
        (TopLeft, x) if x < -0.5 => TopRight,
        (CenterLeft, x) if x < -0.5 => CenterRight,
        (BottomLeft, x) if x < -0.5 => BottomRight,
        (TopRight, x) if x > 0.5 => TopLeft,
        (CenterRight, x) if x > 0.5 => CenterLeft,
        (BottomRight, x) if x > 0.5 => BottomLeft,
        _ => anchor,
    }
}

impl PageScene {
    /// The offset (mm, from the default place) that puts `symbol`'s note
    /// `delta` further on than it is drawn now. It is what a drag of the
    /// note stores in the symbol's `note_dx` and `note_dy` properties; the
    /// note keeps the anchor its symbol gives it, so the whole note ends
    /// exactly `delta` from where it was, whichever free place it was at.
    /// `None` when the symbol has no text note on this page.
    pub fn note_offset_after(&self, symbol: SymbolId, delta: Vec2) -> Option<Vec2> {
        let slot = self.note_slots.get(&symbol)?;
        let item = self.scene.get(item_id(AnyId::Symbol(symbol)))?;
        let (min, size) = match &slot.what {
            NoteWhat::Text(_) => {
                let b = item.labels.get(slot.labels)?.bounds();
                (b.min, b.max - b.min)
            }
            NoteWhat::Table { size, .. } => (slot.at.0 - slot.at.1.fractions() * *size, *size),
        };
        let default = slot.preferred.0 - slot.offset;
        Some(min + delta + slot.preferred.1.fractions() * size - default)
    }

    /// Replaces the notes drawn next to symbols (cross references). Only
    /// symbols whose note changed are redrawn, so calling this every frame
    /// with the same notes costs a comparison. Returns whether anything
    /// changed.
    pub fn set_notes(
        &mut self,
        project: &Project,
        notes: impl IntoIterator<Item = SymbolNote>,
        art: &dyn SymbolArt,
    ) -> bool {
        let mut fresh: HashMap<SymbolId, SymbolNote> = HashMap::new();
        for note in notes {
            if !note.rows.is_empty() || !note.lines.iter().all(|l| l.trim().is_empty()) {
                fresh.insert(note.symbol, note);
            }
        }
        let mut touched: Vec<SymbolId> = self
            .notes
            .iter()
            .filter(|(id, n)| fresh.get(id) != Some(n))
            .map(|(id, _)| *id)
            .collect();
        touched.extend(
            fresh
                .iter()
                .filter(|(id, n)| self.notes.get(id) != Some(n))
                .map(|(id, _)| *id),
        );
        touched.sort();
        touched.dedup();
        self.notes = fresh;
        let mut bounds = Vec::new();
        for &id in &touched {
            let key = item_id(AnyId::Symbol(id));
            bounds.extend(self.scene.item_bounds(key));
            self.sync_symbol(project, id, art);
            bounds.extend(self.scene.item_bounds(key));
        }
        if !touched.is_empty() {
            // Drawing a symbol again puts its part text back at the
            // preferred place: place the part texts against the drawing as
            // it is now (the tables just drawn are in the way too).
            bounds.extend(self.place_part_labels(None));
            // The first table of a row found its place before the tags and part texts after it
            // had theirs: beside its coil it lay on the tag of the next one.
            let moved = self.refresh_notes(Some(&bounds));
            // Drawing a symbol again takes its pin names off: place them again, now that the
            // note is in the way too (C3-4: a coil's contacts lost their pin numbers).
            self.place_pin_names((!moved).then_some(&bounds));
        }
        !touched.is_empty()
    }

    /// The notes currently drawn, by symbol.
    pub fn notes(&self) -> impl Iterator<Item = &SymbolNote> {
        self.notes.values()
    }

    /// Adds a note to the symbol's item: its text, and under a coil the
    /// contact table with the text of any warning below it. The note goes
    /// to its preferred place next to the symbol or, when wires, symbols or
    /// text cover that, to the first free place nearby (see
    /// [`crate::note_place`]).
    pub(super) fn add_note(
        &self,
        id: SymbolId,
        item: &mut Item,
        tag: Option<&Label>,
        note: &SymbolNote,
        sym: &SymbolInstance,
        follow_drag: bool,
    ) -> Option<NoteSlot> {
        let offset = note_offset(sym).filter(|_| follow_drag);
        let (primitives, labels) = (item.primitives.len(), item.labels.len());
        let mut slot = if note.rows.is_empty() || note.anchor != NoteAnchor::Below {
            if note.lines.is_empty() {
                return None;
            }
            let (ink, mut base) = self.note_label(item, tag, note);
            base.pos += offset.unwrap_or(Vec2::ZERO);
            NoteSlot {
                primitives,
                labels,
                ink,
                offset: offset.unwrap_or(Vec2::ZERO),
                preferred: (base.pos, base.anchor),
                at: (base.pos, base.anchor),
                what: NoteWhat::Text(base),
                moved: offset.is_some(),
                fade: note.fade,
                crossed: false,
                off_frame: note.anchor == NoteAnchor::Part,
            }
        } else {
            let ink = item
                .primitives
                .iter()
                .fold(crate::Aabb::EMPTY, |b, p| b.union(&p.shape.bounds()));
            let (left, top) = if ink.is_empty() {
                let at = item.snap_points.first().map_or(Vec2::ZERO, |s| s.pos);
                (at.x, at.y)
            } else {
                (ink.min.x, ink.max.y)
            };
            let origin = Vec2::new(left, top + 1.0) + offset.unwrap_or(Vec2::ZERO);
            let (_, _, bounds) = self.table_parts(note, origin, false);
            NoteSlot {
                primitives,
                labels,
                ink,
                offset: offset.unwrap_or(Vec2::ZERO),
                preferred: (origin, Anchor::TopLeft),
                at: (origin, Anchor::TopLeft),
                what: NoteWhat::Table {
                    note: note.clone(),
                    size: bounds.max - bounds.min,
                },
                moved: offset.is_some(),
                fade: note.fade,
                crossed: false,
                off_frame: note.anchor == NoteAnchor::Part,
            }
        };
        self.settle(&mut slot, item, id);
        let (p, l) = self.note_parts(&slot, slot.at, slot.crossed);
        item.primitives.extend(p);
        item.labels.extend(l);
        Some(slot)
    }

    /// `color` as `note` is drawn: at the fade opacity when it is faded.
    fn note_tone(&self, color: Color, note: &SymbolNote, crossed: bool) -> Color {
        if note.fade == NoteFade::Faded || (note.fade == NoteFade::WhereCrossed && crossed) {
            let a = u16::from(color.0[3]) * u16::from(self.style.note_fade_alpha) / 255;
            color.with_alpha(u8::try_from(a).unwrap_or(u8::MAX))
        } else {
            color
        }
    }

    /// The contact table of `note` with its top left corner at `origin`.
    fn table_layout(
        &self,
        note: &SymbolNote,
        origin: Vec2,
        crossed: bool,
    ) -> note_table::NoteTable {
        let color = if note.warning {
            self.style.note_warning_color
        } else {
            self.style.note_color
        };
        note_table::layout(
            &note.rows,
            note.density,
            origin,
            self.style.tag_height,
            Stroke::world(0.25, self.note_tone(color, note, crossed)),
            self.note_tone(self.style.note_color, note, crossed),
            self.note_tone(self.style.note_dim_color, note, crossed),
        )
    }

    /// The contact a double click at `at` (page coordinates) on a coil's
    /// contact table leads to: the coil whose table is there, and the
    /// symbol of the row under the point. `None` outside every table or on
    /// a spare row.
    pub fn note_row_at(&self, at: Vec2) -> Option<(SymbolId, SymbolId)> {
        self.note_slots.iter().find_map(|(&coil, slot)| {
            let NoteWhat::Table { note, size } = &slot.what else {
                return None;
            };
            let origin = slot.at.0 - slot.at.1.fractions() * *size;
            let table = self.table_layout(note, origin, false);
            let row = note.rows.get(table.row_at(at)?)?;
            Some((coil, row.target?))
        })
    }

    /// The contact table of `note` with its top left corner at `origin`,
    /// and the warning text under it: what is drawn, and the box it takes.
    fn table_parts(
        &self,
        note: &SymbolNote,
        origin: Vec2,
        crossed: bool,
    ) -> (Vec<crate::Primitive>, Vec<Label>, crate::Aabb) {
        let h = self.style.tag_height;
        let table = self.table_layout(note, origin, crossed);
        let mut bounds = table.bounds;
        let mut labels = table.labels.clone();
        if !note.lines.is_empty() {
            let warn = Label::new(
                Vec2::new(origin.x, table.bottom() + 0.3 * h),
                note.lines.join("\n"),
                h,
            )
            .anchored(Anchor::TopLeft);
            let warn = if note.warning {
                warn.colored(self.note_tone(self.style.note_warning_color, note, crossed))
                    .keeping_color()
            } else {
                warn.colored(self.note_tone(self.style.note_color, note, crossed))
            };
            bounds = bounds.union(&warn.bounds());
            labels.push(warn);
        }
        (table.primitives, labels, bounds)
    }

    /// What `slot` draws with its note at `at`.
    fn note_parts(
        &self,
        slot: &NoteSlot,
        at: (Vec2, Anchor),
        crossed: bool,
    ) -> (Vec<crate::Primitive>, Vec<Label>) {
        match &slot.what {
            NoteWhat::Text(base) => {
                let mut label = base.clone();
                label.pos = at.0;
                label.anchor = at.1;
                if slot.fade == NoteFade::WhereCrossed && crossed {
                    let a =
                        u16::from(label.color.0[3]) * u16::from(self.style.note_fade_alpha) / 255;
                    label.color = label.color.with_alpha(u8::try_from(a).unwrap_or(u8::MAX));
                }
                (Vec::new(), vec![label])
            }
            NoteWhat::Table { note, size } => {
                let origin = at.0 - at.1.fractions() * *size;
                let (p, l, _) = self.table_parts(note, origin, crossed);
                (p, l)
            }
        }
    }

    /// Puts `slot`'s note in its place. A contact table that has no free place at its full size
    /// is drawn compact where that one fits: between the wires of a row of coils (PW-A-029).
    fn settle(&self, slot: &mut NoteSlot, item: &Item, id: SymbolId) {
        (slot.at, slot.crossed) = self.chosen_place(slot, item, id);
        if !slot.crossed || slot.moved {
            return;
        }
        let NoteWhat::Table { note, .. } = &slot.what else {
            return;
        };
        if note.density == NoteDensity::Compact {
            return;
        }
        let mut small = note.clone();
        small.density = NoteDensity::Compact;
        let (_, _, bounds) = self.table_parts(&small, slot.preferred.0, false);
        let mut alt = slot.clone();
        alt.what = NoteWhat::Table {
            note: small,
            size: bounds.max - bounds.min,
        };
        let (at, crossed) = self.chosen_place(&alt, item, id);
        if !crossed {
            (alt.at, alt.crossed) = (at, crossed);
            *slot = alt;
        }
    }

    /// Where `slot`'s note goes: where the user put it, else the first
    /// free place. `item` is the symbol's item as it is now (the note's own
    /// parts, after `slot.primitives` and `slot.labels`, do not count as
    /// obstacles).
    fn chosen_place(&self, slot: &NoteSlot, item: &Item, id: SymbolId) -> ((Vec2, Anchor), bool) {
        let preferred = slot.preferred;
        let later = |key: ItemId| match self.ids.get(&key) {
            Some(AnyId::Symbol(s)) if *s > id => self
                .note_slots
                .get(s)
                // A note the user put somewhere is fixed: it is there
                // whatever its id, so everything keeps clear of it.
                .filter(|slot| !slot.moved)
                .map(|slot| (slot.primitives, slot.labels))
                // A part text still to be placed is not in the way of the
                // ones before it either: each one keeps clear of those
                // placed before it, so a row of long part numbers settles
                // one after the other instead of all giving up.
                .or_else(|| {
                    self.part_slots
                        .get(s)
                        .map(|slot| (slot.primitives, slot.labels))
                }),
            _ => None,
        };
        let obstacles = crate::note_place::Obstacles {
            scene: &self.scene,
            own: item,
            own_id: item_id(AnyId::Symbol(id)),
            keep: (slot.primitives, slot.labels),
            later: &later,
            no_tag: &|_| false,
        };
        if slot.moved {
            let (p, l) = self.note_parts(slot, preferred, false);
            return (preferred, obstacles.blocks(&p, &l));
        }
        let height = self.style.tag_height;
        // A part text stays inside the frame and off its lines, the way a
        // tag does (`place_tags`).
        let on_frame = |labels: &[Label], force: bool| {
            (slot.off_frame || force)
                && (self.scene.sheet().is_some_and(|sheet| {
                    labels.iter().any(|l| {
                        let b = l.bounds().expand(crate::note_place::PAD);
                        !(sheet.rect.contains_point(b.min) && sheet.rect.contains_point(b.max))
                            || sheet
                                .lines
                                .iter()
                                .any(|(p, q)| crate::geom::segment_intersects_aabb(*p, *q, &b))
                    })
                }) || self.inner_frame.is_some_and(|frame| {
                    // An ordinary page: the drawing frame is not an obstacle
                    // item, so a part text keeps inside it by this check.
                    labels.iter().any(|l| {
                        let b = l.bounds().expand(crate::note_place::PAD);
                        !(frame.contains_point(b.min) && frame.contains_point(b.max))
                    })
                }))
        };
        // A part text keeps off the way out of the pins, where the wire of an open one will run and
        // its warning sign stands: under a breaker with a free pin below it lay on that pin.
        let lanes: Vec<crate::Aabb> = item
            .snap_points
            .iter()
            .filter_map(|pin| pin_lane(pin.pos, &slot.ink))
            .collect();
        let on_a_lane = |b: &crate::Aabb| lanes.iter().any(|lane| lane.intersects(b));
        // Two passes over the same places: first only those inside the frame,
        // then (a cross reference may cross a frame line) any free one. So a
        // table such as a contact mirror leaves the sheet only when the sheet
        // has no free place for it. A one-line reference stays beside its pole,
        // where the others of its row are.
        // A table beside its coil keeps some air to it and to the names of its pins, where there is
        // room: a small screen enlarges the texts, and `13` ran into the coil and `33` into `A2`.
        let table = matches!(slot.what, NoteWhat::Table { .. });
        let close: Vec<crate::Aabb> = std::iter::once(slot.ink.expand(TABLE_AIR))
            .chain(lanes.iter().map(|lane| lane.expand(TABLE_AIR)))
            .collect();
        // A part number likewise keeps clear of the neighbour first, and only then stands closer.
        for (inside, airy) in [(true, true), (true, false), (false, false)] {
            if airy && !table && !slot.off_frame {
                continue;
            }
            let mut places = if slot.off_frame {
                crate::note_place::part_candidates(preferred, &slot.ink, height)
            } else {
                crate::note_place::note_candidates(preferred, &slot.ink, height)
            };
            if let (true, NoteWhat::Table { size, .. }) = (inside, &slot.what) {
                places.extend(crate::note_place::sideways_candidates(&slot.ink, size.x));
            }
            for (i, at) in places.into_iter().enumerate() {
                let (p, l) = self.note_parts(slot, at, false);
                // The first two places are where a table always stands.
                if airy
                    && table
                    && i > 1
                    && l.iter()
                        .any(|l| close.iter().any(|c| c.intersects(&l.bounds())))
                {
                    continue;
                }
                // The corner place (second) is new: it never goes onto a frame line or off the
                // sheet, whatever kind of note this is.
                // Nor does a contact table: the wire of an open coil pin runs there.
                if inside
                    && (slot.off_frame || table)
                    && (l.iter().any(|l| on_a_lane(&l.bounds()))
                        || (table && p.iter().any(|p| on_a_lane(&p.shape.bounds()))))
                {
                    continue;
                }
                // A part number that stands as near to the neighbour reads as the neighbour's.
                // Under its own tag it only has to be nearer; anywhere else it is clearly nearer.
                if slot.off_frame
                    && let [label] = l.as_slice()
                {
                    let (own, other) = self.nearest_devices(id, item, &label.bounds());
                    let clear = if i == 0 { 0.0 } else { CLEARLY };
                    let air = if airy { FOREIGN_AIR } else { 0.0 };
                    if other.is_some_and(|(gap, _)| gap <= (own + clear).max(air)) {
                        continue;
                    }
                }
                if !on_frame(&l, (inside && l.len() > 1) || i == 1) && !obstacles.blocks(&p, &l) {
                    return (at, false);
                }
            }
        }
        // Nowhere is free: it stays at the preferred place, crossed.
        (preferred, true)
    }

    /// How far `label` stands from the device of `id` (drawn as `item`) and from the nearest other
    /// device, with the symbol of that one: to the drawing of a symbol or to its tag.
    pub(super) fn nearest_devices(
        &self,
        id: SymbolId,
        item: &Item,
        label: &crate::Aabb,
    ) -> (f32, Option<(f32, SymbolId)>) {
        let key = item_id(AnyId::Symbol(id));
        let found = crate::owner::nearest(&self.scene, key, item, label);
        let (own, other) = found.unwrap_or((0.0, None));
        let symbol = |key| match self.ids.get(&key) {
            Some(AnyId::Symbol(s)) => Some(*s),
            _ => None,
        };
        (own, other.and_then(|(gap, key)| Some((gap, symbol(key)?))))
    }

    /// Settles the strip names that stand above their row: 1 mm above it, clear of the circles
    /// beside them, or half that where the name of a terminal next to them hangs so low that
    /// the two would touch, and right of its own terminal where a wire runs left of it. `changed` limits the work to names near those boxes. Returns where
    /// names were and are.
    pub(super) fn settle_strip_names(
        &mut self,
        changed: Option<&[crate::Aabb]>,
    ) -> Vec<crate::Aabb> {
        const LOWER: f32 = 0.5;
        // A label's box has this much air inside it all round.
        const AIR: f32 = 0.15;
        let mut heads: Vec<(SymbolId, crate::Aabb)> =
            self.strips_above.iter().map(|(s, b)| (*s, *b)).collect();
        heads.sort_by_key(|(s, _)| *s);
        let mut changed = changed.map(ChangedBoxes::from);
        let mut touched = Vec::new();
        for (id, ends) in heads {
            let key = item_id(AnyId::Symbol(id));
            let (Some(item), Some(&slot)) = (self.scene.get(key), self.strip_tag_slots.get(&id))
            else {
                continue;
            };
            let Some(mut label) = item.labels.get(slot).cloned() else {
                continue;
            };
            let was = (label.pos, label.anchor);
            let y = ends.min.y;
            (label.pos, label.anchor) = (ends.min, Anchor::BottomRight);
            let mut right = label.clone();
            (right.pos, right.anchor) = (Vec2::new(ends.max.x, y), Anchor::BottomLeft);
            if changed.as_ref().is_some_and(|boxes| {
                let reach = label
                    .bounds()
                    .union(&right.bounds())
                    .expand(2.0 * self.style.tag_height);
                !boxes.touches(&reach)
            }) {
                continue;
            }
            // Over a wire or a symbol: right of its terminal instead, when that place is free.
            let crossed = |label: &Label| {
                let rect = label.bounds().expand(-AIR);
                self.scene.query(&rect).into_iter().any(|other| {
                    other != key
                        && self.scene.get(other).is_some_and(|item| {
                            item.primitives
                                .iter()
                                .any(|p| p.shape.outline_intersects(&rect))
                        })
                })
            };
            // Nor onto a text: its own terminal's, a neighbour's, or the name of another strip. One
            // that is settled after this counts where it asks to stand.
            let on_a_text = |label: &Label| {
                let own = label.bounds();
                // Clear of the texts of others, not just off them.
                let rect = own.expand(crate::note_place::PAD);
                let own_text = |(i, text): (usize, &Label)| {
                    i != slot && text.bounds().expand(-AIR).intersects(&own)
                };
                let other_text = |other: ItemId| {
                    let Some(item) = self.scene.get(other).filter(|_| other != key) else {
                        return false;
                    };
                    let waiting = match self.ids.get(&other) {
                        Some(AnyId::Symbol(s)) if *s > id => {
                            self.strips_above.get(s).zip(self.strip_tag_slots.get(s))
                        }
                        _ => None,
                    };
                    item.labels.iter().enumerate().any(|(i, l)| {
                        let at = match waiting {
                            Some((ends, slot)) if *slot == i => Label {
                                pos: ends.min,
                                anchor: Anchor::BottomRight,
                                ..l.clone()
                            }
                            .bounds(),
                            _ => l.bounds(),
                        };
                        at.intersects(&rect)
                    })
                };
                item.labels.iter().enumerate().any(own_text)
                    || self.scene.query(&rect).into_iter().any(other_text)
            };
            if crossed(&label) && !on_a_text(&right) && !crossed(&right) {
                label = right;
            }
            let rect = label.bounds();
            let rect = rect.expand(-AIR);
            // Terminal names stay where they are; device tags are placed after this.
            let under_a_name = self.scene.query(&rect).into_iter().any(|other| {
                other != key
                    && matches!(self.ids.get(&other), Some(AnyId::Symbol(s))
                        if !self.tag_slots.contains_key(s))
                    && self
                        .scene
                        .get(other)
                        .and_then(|item| item.labels.first())
                        .is_some_and(|name| name.bounds().expand(-AIR).intersects(&rect))
            });
            let to = if under_a_name { y + LOWER } else { y };
            label.pos.y = to;
            if (label.pos, label.anchor) == was {
                continue;
            }
            touched.extend(self.scene.item_bounds(key));
            let mut item = item.clone();
            item.labels[slot] = label;
            self.scene.insert(key, item);
            touched.extend(self.scene.item_bounds(key));
            if let Some(boxes) = &mut changed {
                boxes.extend(self.scene.item_bounds(key));
            }
        }
        touched
    }

    /// Places every device tag against the drawing as it is now: the tag
    /// stays where its symbol's library asks for it unless wires, symbols or
    /// text cover that place, and then moves to the first free place of the
    /// same fixed list the notes use. Tags go down one symbol at a time in
    /// id order and a tag keeps clear only of the tags before it, so the
    /// result does not depend on where the others happen to be drawn at the
    /// moment. `changed` limits the work to tags near those boxes (more
    /// tags may then move, a tag moving back is found the same way).
    /// Returns where tags were and are now, for the notes to follow.
    pub(super) fn place_tags(&mut self, changed: Option<&[crate::Aabb]>) -> Vec<crate::Aabb> {
        let mut ids: Vec<SymbolId> = self.tag_slots.keys().copied().collect();
        ids.sort();
        let mut changed = changed.map(ChangedBoxes::from);
        let mut touched = Vec::new();
        let height = self.style.tag_height;
        for id in ids {
            let key = item_id(AnyId::Symbol(id));
            let Some(item) = self.scene.get(key) else {
                continue;
            };
            let slot = &self.tag_slots[&id];
            if let Some(boxes) = &changed {
                // Near a changed box, or where the tag is drawn now.
                let reach = slot.ink.expand(crate::note_place::MAX_RING + 8.0 * height);
                if !boxes.touches(&reach) {
                    continue;
                }
            }
            let Some(base) = item.labels.first().cloned() else {
                continue;
            };
            let mut own = item.clone();
            own.labels.remove(0);
            let later_tag = |k: ItemId| {
                matches!(self.ids.get(&k), Some(AnyId::Symbol(s)) if *s > id
                    && self.tag_slots.contains_key(s))
            };
            let obstacles = crate::note_place::Obstacles {
                scene: &self.scene,
                own: &own,
                own_id: key,
                keep: (own.primitives.len(), own.labels.len()),
                later: &|_| None,
                no_tag: &later_tag,
            };
            let mut at = slot.preferred;
            // Three passes over the same places: first with room round the tag
            // to the frame (see `TAG_FRAME_CLEAR`), then with the bare
            // minimum. A place that is only tight against the frame is used
            // when no roomier place is free, never traded for a wire. Last a
            // place that is tight against its neighbours too: close to a line
            // still reads, on it does not. That pass also searches in finer steps.
            'passes: for (roomy, tight) in [(true, false), (false, false), (false, true)] {
                let mut places = crate::note_place::candidates(slot.preferred, &slot.ink, height);
                if tight {
                    places.extend(crate::note_place::fine_candidates(&slot.ink, height));
                }
                for cand in places {
                    let mut label = base.clone();
                    label.pos = cand.0;
                    label.anchor = cand.1;
                    let room = if roomy {
                        TAG_FRAME_CLEAR + TAG_FRAME_CLEAR_PER_WIDTH * label.size().x
                    } else {
                        crate::note_place::PAD
                    };
                    let b = label.bounds().expand(room);
                    let on_frame = self.scene.sheet().is_some_and(|sheet| {
                        !(sheet.rect.contains_point(b.min) && sheet.rect.contains_point(b.max))
                            || sheet
                                .lines
                                .iter()
                                .any(|(p, q)| crate::geom::segment_intersects_aabb(*p, *q, &b))
                    });
                    let blocked = if tight {
                        obstacles.crowds(&label)
                    } else {
                        obstacles.blocks(&[], std::slice::from_ref(&label))
                    };
                    if !on_frame && !blocked {
                        at = cand;
                        break 'passes;
                    }
                }
            }
            if at == slot.at && at == (base.pos, base.anchor) {
                continue;
            }
            let before = self.scene.item_bounds(key);
            let mut item = item.clone();
            item.labels[0].pos = at.0;
            item.labels[0].anchor = at.1;
            self.scene.insert(key, item);
            if let Some(slot) = self.tag_slots.get_mut(&id) {
                slot.at = at;
            }
            let after = self.scene.item_bounds(key);
            for b in before.into_iter().chain(after) {
                touched.push(b);
                if let Some(boxes) = &mut changed {
                    boxes.push(b);
                }
            }
        }
        touched
    }

    /// Whether a wire other than the pin's own lead runs within a millimetre of `label`: a wire
    /// drawn sideways along a pin passes so close under its name that it reads as crossing it
    /// (RW-53). A wire that leaves a pin straight along its lead is the normal case and is fine.
    fn wire_close_to(&self, id: SymbolId, label: &Label) -> bool {
        let rect = label.bounds().expand(crate::note_place::PAD + 0.8);
        let leads = self.pin_leads.get(&id).map_or(&[][..], Vec::as_slice);
        let along_a_lead = |a: Vec2, b: Vec2| {
            leads.iter().any(|&(pin, vertical)| {
                let touches = (a - pin).length() < 0.05 || (b - pin).length() < 0.05;
                let straight = if vertical {
                    (a.x - b.x).abs() < 0.05
                } else {
                    (a.y - b.y).abs() < 0.05
                };
                touches && straight
            })
        };
        self.scene.query(&rect).into_iter().any(|item| {
            self.scene.get(item).is_some_and(|item| {
                item.layer == self.layers.wires
                    && item.primitives.iter().any(|p| match &p.shape {
                        Shape::Line { a, b } => {
                            !along_a_lead(*a, *b)
                                && crate::geom::segment_intersects_aabb(*a, *b, &rect)
                        }
                        Shape::Polyline { points, .. } => points.windows(2).any(|w| {
                            !along_a_lead(w[0], w[1])
                                && crate::geom::segment_intersects_aabb(w[0], w[1], &rect)
                        }),
                        _ => false,
                    })
            })
        })
    }

    /// Whether a frame or title block line of the sheet touches `label`: a pin name slid along
    /// its lead must not end up on the drawing frame.
    fn on_frame_line(&self, label: &Label) -> bool {
        let rect = label.bounds().expand(crate::note_place::PAD);
        self.scene.sheet().is_some_and(|sheet| {
            sheet
                .lines
                .iter()
                .any(|&(a, b)| crate::geom::segment_intersects_aabb(a, b, &rect))
        })
    }

    /// `label` moved `by` mm further from its pin along the pin's lead (the nearest pin of the
    /// symbol decides which way the lead runs).
    fn slid_along_lead(&self, id: SymbolId, label: &Label, by: f32) -> Option<Label> {
        let leads = self.pin_leads.get(&id)?;
        let &(pin, vertical) = leads.iter().min_by(|a, b| {
            (a.0 - label.pos)
                .length()
                .total_cmp(&(b.0 - label.pos).length())
        })?;
        let mut moved = label.clone();
        if vertical {
            let up = if label.pos.y >= pin.y { 1.0 } else { -1.0 };
            moved.pos.y += up * by;
        } else {
            let right = if label.pos.x >= pin.x { 1.0 } else { -1.0 };
            moved.pos.x += right * by;
        }
        Some(moved)
    }

    /// Places every part number label again against the drawing as it is now
    /// (wires are drawn after the symbols, so the first place was chosen
    /// without them). Returns where labels were and are, for the notes to
    /// follow.
    pub(super) fn place_part_labels(
        &mut self,
        changed: Option<&[crate::Aabb]>,
    ) -> Vec<crate::Aabb> {
        let mut ids: Vec<SymbolId> = self.part_slots.keys().copied().collect();
        ids.sort();
        let mut changed = changed.map(ChangedBoxes::from);
        let mut touched = Vec::new();
        for id in ids {
            let key = item_id(AnyId::Symbol(id));
            let Some(item) = self.scene.get(key) else {
                continue;
            };
            let slot = &self.part_slots[&id];
            if let Some(boxes) = &changed {
                let reach = slot.ink.expand(slot.reach(self.style.tag_height) + 8.0);
                if !boxes.touches(&reach) {
                    continue;
                }
            }
            // Everything else the item draws is in the way of its part text,
            // the contact table of a coil too (it is drawn after the text).
            let mut others = item.clone();
            if slot.labels < others.labels.len() {
                others.labels.remove(slot.labels);
            }
            // The part text goes with its tag, which may stand elsewhere than its symbol's
            // library asks for by now.
            let mut slot = slot.clone();
            if !slot.moved
                && self.tag_slots.contains_key(&id)
                && let Some(tag) = item.labels.first()
            {
                slot.preferred = part_place(tag, self.style.tag_height);
            }
            let slot = &slot;
            let probe = |s: &NoteSlot| NoteSlot {
                primitives: usize::MAX,
                labels: usize::MAX,
                ..s.clone()
            };
            let (mut at, mut crossed) = self.chosen_place(&probe(slot), &others, id);
            // No free place for one line: the same text on two lines is
            // about half as wide, and on three lines a third, which fits
            // between the columns of a row of breakers or coils. Where even
            // that has no free place the text is left off rather than drawn
            // across a wire or another text (the part stays in the reports).
            let mut alt = slot.clone();
            let mut wrapped = false;
            // On two lines beside its tag rather than on one line somewhere else, or up against the
            // drawing of the neighbour.
            let cramped = |s: &NoteSlot, at| {
                let label = self.note_parts(&probe(s), at, false).1.into_iter().next();
                label.is_some_and(|l| {
                    let (_, other) = self.nearest_devices(id, item, &l.bounds());
                    other.is_some_and(|(gap, _)| gap <= FOREIGN_AIR)
                })
            };
            if (at != slot.preferred || cramped(slot, at))
                && let NoteWhat::Text(base) = &slot.what
                && let Some(text) = wrap_lines(&base.text, 2)
            {
                let mut label = base.clone();
                label.text = text;
                alt.what = NoteWhat::Text(label);
                // The contact table of the same symbol looks for its place after this.
                let mut before_note = others.clone();
                if let Some(note) = self.note_slots.get(&id).filter(|n| !n.moved) {
                    before_note.primitives.truncate(note.primitives);
                    let mut at = 0;
                    before_note.labels.retain(|l| {
                        at += 1;
                        at < note.labels || l.alt.is_some()
                    });
                }
                let (a, c) = self.chosen_place(&probe(&alt), &before_note, id);
                if !c && a == slot.preferred && !cramped(&alt, a) {
                    (at, crossed, wrapped) = (a, c, true);
                }
            }
            if crossed && let NoteWhat::Text(base) = &slot.what {
                for lines in [2, 3] {
                    let Some(text) = wrap_lines(&base.text, lines) else {
                        break;
                    };
                    let mut label = base.clone();
                    label.text = text;
                    alt.what = NoteWhat::Text(label);
                    let (a, c) = self.chosen_place(&probe(&alt), &others, id);
                    if !c {
                        (at, crossed, wrapped) = (a, c, true);
                        break;
                    }
                }
                if crossed {
                    let mut label = base.clone();
                    label.text = String::new();
                    alt.what = NoteWhat::Text(label);
                    (crossed, wrapped) = (false, true);
                }
            }
            // The item may have been drawn again since (its own label is then
            // the unwrapped one): that counts as a change.
            let drawn = item.labels.get(slot.labels).map(|l| l.text.as_str());
            let wanted = match if wrapped { &alt.what } else { &slot.what } {
                NoteWhat::Text(l) => Some(l.text.as_str()),
                _ => None,
            };
            if at == slot.at
                && crossed == slot.crossed
                && wrapped == self.part_wrapped.contains(&id)
                && (wanted.is_none() || drawn == wanted)
            {
                continue;
            }
            let (_, labels) = self.note_parts(if wrapped { &alt } else { slot }, at, crossed);
            if wrapped {
                self.part_wrapped.insert(id);
            } else {
                self.part_wrapped.remove(&id);
            }
            let before = self.scene.item_bounds(key);
            let mut item = item.clone();
            if let Some(old) = item.labels.get_mut(slot.labels) {
                match labels.into_iter().next() {
                    Some(new) => *old = new,
                    // Left off: nothing of it is drawn.
                    None => old.text.clear(),
                }
            }
            self.scene.insert(key, item);
            if let Some(slot) = self.part_slots.get_mut(&id) {
                slot.at = at;
                slot.crossed = crossed;
            }
            let after = self.scene.item_bounds(key);
            for b in before.into_iter().chain(after) {
                touched.push(b);
                if let Some(boxes) = &mut changed {
                    boxes.push(b);
                }
            }
        }
        touched
    }

    /// Puts each pin name of a symbol where it touches no wire, symbol or other text: beside its
    /// lead, else on the other side of the lead, else not at all (a crowded pin shows no name
    /// rather than a name over something). Run after tags and notes, so those keep their places.
    /// `changed` limits the work to symbols near those boxes.
    pub(super) fn place_pin_names(&mut self, changed: Option<&[crate::Aabb]>) {
        let mut ids: Vec<SymbolId> = self.pin_labels.keys().copied().collect();
        ids.sort();
        let mut touched = Vec::new();
        let changed = changed.map(ChangedBoxes::from);
        for id in ids {
            let key = item_id(AnyId::Symbol(id));
            let Some(item) = self.scene.get(key) else {
                continue;
            };
            if let Some(boxes) = &changed
                && !item_bounds_near(self, key, boxes)
            {
                continue;
            }
            let had = item.labels.iter().filter(|l| l.alt.is_some()).count();
            let mut own = item.clone();
            let drawn_primitives = item.primitives.clone();
            own.labels.retain(|l| l.alt.is_none());
            // A pin name may stand inside a box the symbol draws (a safety relay names its pins
            // inside the body): the box blocks along its outline, not over its whole area.
            for p in &mut own.primitives {
                if let Shape::Rect { min, max } = p.shape {
                    p.shape = Shape::Polyline {
                        points: vec![min, Vec2::new(max.x, min.y), max, Vec2::new(min.x, max.y)],
                        closed: true,
                    };
                }
            }
            let mut placed = 0;
            for want in self.pin_labels[&id].clone() {
                // The places the name asks for, each naming the next.
                let mut spots = Vec::new();
                let mut next = Some(want);
                while let Some(mut spot) = next {
                    next = spot.alt.take().map(|a| *a);
                    spots.push(spot);
                }
                // Then the same places slid along the lead: a box symbol with its pins on its edge
                // has room only above, further out.
                let asked = spots.clone();
                for shift in [1.6_f32, 3.2] {
                    for spot in &asked {
                        spots.extend(self.slid_along_lead(id, spot, shift));
                    }
                }
                for cand in spots {
                    let obstacles = crate::note_place::Obstacles {
                        scene: &self.scene,
                        own: &own,
                        own_id: key,
                        keep: (own.primitives.len(), own.labels.len()),
                        later: &|_| None,
                        no_tag: &|_| false,
                    };
                    let on_frame = self.scene.sheet().is_some_and(|sheet| {
                        let b = cand.bounds();
                        !(sheet.rect.contains_point(b.min) && sheet.rect.contains_point(b.max))
                    });
                    if !on_frame
                        && !obstacles.blocks(&[], std::slice::from_ref(&cand))
                        && !self.wire_close_to(id, &cand)
                        && !self.on_frame_line(&cand)
                    {
                        own.labels.push(cand);
                        placed += 1;
                        break;
                    }
                }
            }
            let mut marked = own;
            marked.primitives = drawn_primitives;
            // The pin names are the item's last labels; `alt` is kept as the mark that they are
            // pin names, so the next pass can take them off again.
            let from = marked.labels.len() - placed;
            for l in &mut marked.labels[from..] {
                l.alt = Some(Box::new(l.clone()));
            }
            if placed == 0 && had == 0 {
                continue;
            }
            let before = self.scene.item_bounds(key);
            self.scene.insert(key, marked);
            touched.extend(before);
            touched.extend(self.scene.item_bounds(key));
        }
        let _ = touched;
    }

    /// Places every note again against the drawing as it is now: a wire
    /// drawn through a note, or a symbol moved onto it, moves the note to a
    /// free place, and a note moves back when the way is clear. Returns
    /// whether any note moved.
    pub(super) fn refresh_notes(&mut self, changed: Option<&[crate::Aabb]>) -> bool {
        let mut ids: Vec<SymbolId> = self.note_slots.keys().copied().collect();
        ids.sort();
        let mut changed = changed.map(ChangedBoxes::from);
        let mut moved = false;
        for id in ids {
            let key = item_id(AnyId::Symbol(id));
            let Some(item) = self.scene.get(key) else {
                continue;
            };
            let slot = &self.note_slots[&id];
            if slot.moved && slot.fade != NoteFade::WhereCrossed {
                continue;
            }
            if let Some(boxes) = &changed {
                let reach = slot.ink.expand(slot.reach(self.style.tag_height));
                if !boxes.touches(&reach) {
                    continue;
                }
            }
            let mut slot = slot.clone();
            let before_place = (slot.at, slot.crossed);
            self.settle(&mut slot, item, id);
            let (at, crossed) = (slot.at, slot.crossed);
            if (at, crossed) == before_place {
                continue;
            }
            let (p, l) = self.note_parts(&slot, at, crossed);
            let before = self.scene.item_bounds(key);
            let mut item = item.clone();
            item.primitives.truncate(slot.primitives);
            // The pin names stand after the note: they stay while the note moves.
            let pins: Vec<Label> = item
                .labels
                .split_off(slot.labels.min(item.labels.len()))
                .into_iter()
                .filter(|label| label.alt.is_some())
                .collect();
            item.primitives.extend(p);
            item.labels.extend(l);
            item.labels.extend(pins);
            self.scene.insert(key, item);
            self.note_slots.insert(id, slot);
            // Notes after this one may now have to move, or move back.
            if let Some(boxes) = &mut changed {
                boxes.extend(before);
                boxes.extend(self.scene.item_bounds(key));
            }
            moved = true;
        }
        moved
    }

    /// A note next to the symbol's ink (see [`NoteAnchor`]), in the tag's
    /// size so both read alike. A warning keeps its colour while the
    /// symbol is selected.
    fn note_label(
        &self,
        item: &Item,
        tag: Option<&Label>,
        note: &SymbolNote,
    ) -> (crate::Aabb, Label) {
        let ink = item
            .primitives
            .iter()
            .fold(crate::Aabb::EMPTY, |b, p| b.union(&p.shape.bounds()));
        let ink = if ink.is_empty() {
            let at = item.snap_points.first().map_or(Vec2::ZERO, |s| s.pos);
            crate::Aabb::from_corners(at, at)
        } else {
            ink
        };
        let h = self.style.tag_height;
        let (pos, anchor) = match note.anchor {
            NoteAnchor::TopRight => (
                Vec2::new(ink.max.x + 1.0, ink.min.y - 0.5),
                Anchor::BottomLeft,
            ),
            NoteAnchor::Below => (Vec2::new(ink.min.x, ink.max.y + 1.0), Anchor::TopLeft),
            NoteAnchor::Right | NoteAnchor::Part => match tag {
                Some(t) if note.anchor == NoteAnchor::Part => part_place(t, h),
                // One line under the tag, aligned with it.
                Some(t) => {
                    let b = t.bounds();
                    (Vec2::new(b.min.x, b.max.y + 0.2 * h), Anchor::TopLeft)
                }
                None => (
                    Vec2::new(ink.max.x + 1.0, ink.center().y),
                    Anchor::CenterLeft,
                ),
            },
        };
        let label = Label::new(pos, note.lines.join("\n"), h)
            .anchored(anchor)
            .as_note();
        let label = if note.anchor == NoteAnchor::Part {
            Label {
                names_part: true,
                ..label
            }
        } else {
            label.secondary()
        };
        let label = if note.warning {
            label
                .colored(self.note_tone(self.style.note_warning_color, note, false))
                .keeping_color()
        } else {
            label.colored(self.note_tone(self.style.note_color, note, false))
        };
        (ink, label)
    }
}

/// Where the part text of `tag` goes: one line under it, aligned with it. It keeps clear of the
/// tag once the screen lifts the tag to the text floor (the tag grows about its anchor and would
/// otherwise cover the text, which the declutter then drops). A tag left of its symbol
/// (right-aligned) keeps it on its right edge, so it grows away from the symbol like the tag does.
fn part_place(tag: &Label, height: f32) -> (Vec2, Anchor) {
    let b = tag.bounds();
    let y = b.max.y + height;
    match tag.anchor {
        Anchor::TopRight | Anchor::CenterRight | Anchor::BottomRight => {
            (Vec2::new(b.max.x, y), Anchor::TopRight)
        }
        _ => (Vec2::new(b.min.x, y), Anchor::TopLeft),
    }
}

/// Whether the item `key` lies within reach of any of `boxes` (a pin name may sit a little off its
/// symbol).
fn item_bounds_near(scene: &PageScene, key: ItemId, boxes: &ChangedBoxes) -> bool {
    scene
        .scene
        .item_bounds(key)
        .is_some_and(|b| boxes.touches(&b.expand(10.0)))
}

#[cfg(test)]
mod changed_near_tests {
    use super::*;

    /// A pin name may sit a little off its symbol: a change within 10 mm counts, one further
    /// off does not.
    #[test]
    fn a_change_counts_within_ten_millimetres_of_a_symbol() {
        let mut doc = novo_core::Document::default();
        let ((page, symbol), _) = doc
            .transact("one", |tx| {
                let page = tx.add_page("1")?;
                let symbol = tx.place_symbol(
                    page,
                    "iec/coil",
                    novo_core::Placement::at(novo_core::Point::new(100.0, 100.0)),
                    Vec::new(),
                    SymbolRole::Unassigned,
                )?;
                Ok((page, symbol))
            })
            .unwrap();
        let ps = PageScene::new(doc.project(), page, &PlaceholderArt);
        let key = item_id(AnyId::Symbol(symbol));
        let right = ps.scene.item_bounds(key).unwrap().max;
        let near = |gap: f32| {
            let mut boxes = ChangedBoxes::default();
            let at = Vec2::new(right.x + gap, right.y);
            boxes.push(crate::Aabb::new(at, at + Vec2::ONE));
            item_bounds_near(&ps, key, &boxes)
        };
        assert!(near(9.0));
        assert!(!near(11.0));
    }
}
