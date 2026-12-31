//! Page frame, title block, revision table and the imported underlay.

use novo_symbols::title_block::{LOGO_FIELD, LOGO_KEY, TITLE_BLOCK_KEY, TitleBlock, fill};

use super::*;

/// The title block template of the project; `None` for the standard block, also when the stored
/// one cannot be read.
pub(super) fn title_template(project: &Project) -> Option<TitleBlock> {
    match project.info().properties.get(TITLE_BLOCK_KEY) {
        Some(novo_core::Value::Text(t)) => TitleBlock::parse(t).ok(),
        _ => None,
    }
}

/// Width of the page frame margin, in mm.
pub const FRAME_MARGIN: f32 = 10.0;

const TITLE_BLOCK_WIDTH: f32 = 140.0;

const TITLE_ROW: f32 = 6.0;

const TITLE_ROWS: usize = 6;
/// Width and height of the standard title block, mm.
pub const STANDARD_TITLE_BLOCK: (f64, f64) = (
    TITLE_BLOCK_WIDTH as f64,
    (TITLE_ROW * TITLE_ROWS as f32) as f64,
);

/// The revision table above the title block: a header and at most this many
/// revisions, newest nearest the title block.
const TABLE_ROW: f32 = 5.0;

const TABLE_ROWS: usize = 5;

/// Where the revision table was drawn, and what decided it.
#[derive(Clone, Copy)]
pub(super) struct TableSpot {
    block_min: Vec2,
    corner: Vec2,
    size: Vec2,
    at: Vec2,
}

/// The revision fields a title block prints (DESIGN §7), worked out by the
/// caller from the issued revisions: the canvas only draws them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TitleRevisions {
    /// The page's own revision, `(index, date)`: the latest in which the
    /// page changed. `None` for a page added since the latest revision.
    pub page: Option<(String, String)>,
    /// The project's revision, the latest index; `None` before the first.
    pub project: Option<String>,
    /// Every issued revision, newest first, for the revision table above
    /// the title block (DESIGN §7). Empty draws no table.
    pub table: Vec<RevisionRow>,
}

/// One line of the revision table.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RevisionRow {
    pub index: String,
    pub date: String,
    pub author: String,
    pub description: String,
}

impl TitleRevisions {
    /// The text of the title block's revision row: "B  2026-09-01", with
    /// "(set D)" when the project is further on than the page.
    pub fn text(&self) -> String {
        let page = self
            .page
            .as_ref()
            .map(|(index, date)| format!("{index}  {date}"));
        let set = self
            .project
            .as_ref()
            .filter(|p| self.page.as_ref().is_none_or(|(index, _)| index != *p))
            .map(|p| format!("(set {p})"));
        [page, set]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join("  ")
    }
}

/// One printed sheet of a generated page (a report): text boxes and rules
/// laid out by its generator (novo-reports' `layout_sheet`), in page
/// millimetres with the origin at the sheet's top left. The canvas stays
/// independent of the report crate; callers convert.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SheetContent {
    /// Printed where the page name goes: `20`, or `20b` for the second
    /// of several sheets.
    pub name: String,
    /// "n of m" for the title block when the caller counts sheets (a
    /// generated page can print as several); `None` counts pages.
    pub number: Option<(usize, usize)>,
    pub texts: Vec<SheetText>,
    pub lines: Vec<SheetLine>,
}

/// A line of text in a box; text wider than the box is cut to fit.
#[derive(Clone, Debug, PartialEq)]
pub struct SheetText {
    /// Top-left corner, mm.
    pub min: Vec2,
    pub size: Vec2,
    pub text: String,
    /// Character height, mm.
    pub height: f32,
    /// Where in the box: `CenterLeft`, `Center` or `CenterRight` (the text
    /// is always centred vertically).
    pub align: Anchor,
    /// A header cell, drawn bold.
    pub bold: bool,
}

/// A rule of a sheet's table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SheetLine {
    pub from: Vec2,
    pub to: Vec2,
    /// The outline and header rule; thin between rows.
    pub heavy: bool,
}

/// `text` cut with an ellipsis so that it fits `width` mm at `height`,
/// by the same width estimate as [`Label::size`].
fn fit_text(text: &str, width: f32, height: f32, bold: bool) -> String {
    let advance = crate::text::advance(bold) * height;
    if advance <= 0.0 {
        return text.to_owned();
    }
    let max = (width / advance).floor().max(0.0) as usize;
    if text.chars().count() <= max {
        return text.to_owned();
    }
    if max == 0 {
        return String::new();
    }
    let mut out: String = text.chars().take(max - 1).collect();
    out.push('…');
    out
}

/// The smallest share of the table text height that a long name is shrunk to.
const SHRINK_FLOOR: f32 = 0.5;

/// The character height for a cell. A name that cannot be broken at a space (a net name such as
/// `=MCC+CTL-T1:L+`) and is wider than its box is set smaller, down to [`SHRINK_FLOOR`] of the
/// table height, so it reads in full; only a name still too wide after that is cut by
/// [`fit_text`]. Text with spaces and text that fits keep `height`.
fn shrunk_height(text: &str, width: f32, height: f32, bold: bool) -> f32 {
    let advance = crate::text::advance(bold) * height;
    let chars = text.chars().count() as f32;
    if advance <= 0.0 || text.contains(char::is_whitespace) || chars * advance <= width {
        return height;
    }
    (height * width / (chars * advance) * 0.97).max(height * SHRINK_FLOOR)
}

/// A drawing shown under a page, already in page millimetres (y down). It
/// is reference only: never selected, snapped to or printed by the page
/// exporters, which do not set one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Underlay {
    pub primitives: Vec<Primitive>,
    pub labels: Vec<Label>,
}

/// Item id of the bridge bars of a page's jumper groups (no model object
/// has this id).
pub(super) const BARS_ITEM: ItemId = ItemId(u64::MAX - 1);

const UNDERLAY_ITEM: ItemId = ItemId(u64::MAX - 2);
/// The cable routes of a floor plan page.
const ROUTES_ITEM: ItemId = ItemId(u64::MAX - 3);
/// The circuit legend of a floor plan page.
const LEGEND_ITEM: ItemId = ItemId(u64::MAX - 4);

/// `, 16 A, 2.5 mm²` for the legend, as far as the breaker states them.
fn cable_of(device: &novo_core::Device) -> String {
    let number = |key: &str| match device.properties.get(key) {
        Some(novo_core::Value::Float(v)) => Some(*v),
        Some(novo_core::Value::Int(v)) => Some(*v as f64),
        _ => None,
    };
    let mut out = String::new();
    if let Some(a) = number("rated_current_a") {
        out += &format!(", {a} A");
    }
    if let Some(mm2) = number("circuit_mm2") {
        out += &format!(", {mm2} mm²");
    }
    out
}

/// One stored room; novo-checks `plan::rooms::Room` writes it.
#[derive(serde::Deserialize)]
struct PlanRoom {
    name: String,
    points: Vec<(f64, f64)>,
}

/// One stored route; novo-checks `plan::route::Route` writes it.
#[derive(serde::Deserialize)]
struct PlanRoute {
    circuit: u64,
    points: Vec<(f64, f64)>,
}

/// A text or whole number of a property bag; empty for anything else.
fn stored(props: &novo_core::Properties, key: &str) -> String {
    match props.get(key) {
        Some(novo_core::Value::Text(t)) => t.clone(),
        Some(novo_core::Value::Int(i)) => i.to_string(),
        _ => String::new(),
    }
}

/// The page's own structure; older files kept it in a property.
fn page_structure(page: &novo_core::Page) -> String {
    if page.structure.is_empty() {
        stored(&page.properties, "structure")
    } else {
        page.structure.to_string()
    }
}

impl PageScene {
    /// Shows `sheet` inside the frame: the content of a generated page
    /// (a report) and its sheet name and number in the title block. `None`
    /// goes back to the page alone. Kept across rebuilds. Returns whether
    /// anything changed.
    pub fn set_sheet(&mut self, project: &Project, sheet: Option<SheetContent>) -> bool {
        if sheet == self.sheet {
            return false;
        }
        self.sheet = sheet;
        self.frame(project);
        for id in self.field_texts(project) {
            self.sync_text(project, id);
        }
        true
    }

    /// Sets the revision fields of the title block (DESIGN §7): the page's
    /// own revision and the project's. `None` goes back to the project
    /// properties. Kept across rebuilds. Returns whether anything changed.
    pub fn set_revisions(&mut self, project: &Project, revisions: Option<TitleRevisions>) -> bool {
        if revisions == self.revisions {
            return false;
        }
        self.revisions = revisions;
        self.frame(project);
        for id in self.field_texts(project) {
            self.sync_text(project, id);
        }
        true
    }

    /// Shows `underlay` under the page, or nothing for `None`. Kept across
    /// rebuilds. Returns whether anything changed.
    pub fn set_underlay(&mut self, underlay: Option<Underlay>) -> bool {
        if underlay == self.underlay {
            return false;
        }
        self.underlay = underlay;
        self.draw_underlay();
        true
    }

    pub(super) fn draw_underlay(&mut self) {
        self.scene.remove(UNDERLAY_ITEM);
        let Some(u) = &self.underlay else {
            return;
        };
        let mut item = Item::new(self.layers.underlay).unselectable();
        item.primitives = u.primitives.clone();
        // Background text gives way to the drawing's own: a room name must
        // not hide the tag of a socket that stands near it.
        item.labels = u.labels.iter().cloned().map(Label::secondary).collect();
        self.scene.insert(UNDERLAY_ITEM, item);
    }

    /// The sheet shown, if any.
    pub fn sheet(&self) -> Option<&SheetContent> {
        self.sheet.as_ref()
    }

    /// Draws the cable routes of a floor plan page (page property
    /// `plan.routes`, see novo-checks `plan::route`), each named by the tag
    /// of the breaker that feeds it.
    fn draw_routes(&mut self, project: &Project) {
        self.scene.remove(ROUTES_ITEM);
        let stored = |key: &str| match project.page(self.page)?.properties.get(key)? {
            novo_core::Value::Text(json) => Some(json.as_str()),
            _ => None,
        };
        let routes: Vec<PlanRoute> = stored("plan.routes")
            .and_then(|json| serde_json::from_str(json).ok())
            .unwrap_or_default();
        // Walls drawn here rather than imported (novo-checks `plan::lines`).
        let walls: Vec<Vec<(f64, f64)>> = stored("plan.walls")
            .and_then(|json| serde_json::from_str(json).ok())
            .unwrap_or_default();
        // Rooms (novo-checks `plan::rooms`): a thin outline, name and area.
        let rooms: Vec<PlanRoom> = stored("plan.rooms")
            .and_then(|json| serde_json::from_str(json).ok())
            .unwrap_or_default();
        if routes.is_empty() && walls.is_empty() && rooms.is_empty() {
            return;
        }
        let mut item = Item::new(self.layers.underlay).unselectable();
        let heavy = Stroke::world(1.4, self.style.frame_color);
        let thin = Stroke::world(0.25, self.style.frame_color);
        let scale = project
            .page(self.page)
            .and_then(|p| match p.properties.get("plan.scale")? {
                novo_core::Value::Float(v) => Some(*v),
                novo_core::Value::Int(v) => Some(*v as f64),
                _ => None,
            })
            .unwrap_or(50.0) as f32;
        for room in &rooms {
            let corners: Vec<Vec2> = room
                .points
                .iter()
                .map(|&(x, y)| Vec2::new(x as f32, y as f32))
                .collect();
            if corners.len() < 3 {
                continue;
            }
            let mut twice = 0.0;
            for (i, &a) in corners.iter().enumerate() {
                let b = corners[(i + 1) % corners.len()];
                item.primitives
                    .push(Primitive::stroked(Shape::line(a, b), thin));
                twice += a.x * b.y - b.x * a.y;
            }
            let m2 = twice.abs() / 2.0 * (scale / 1000.0) * (scale / 1000.0);
            // Inside the top left corner of the outline's box, clear of the
            // points, which stand along the walls or in the middle.
            let low = corners
                .iter()
                .fold(corners[0], |a, b| Vec2::new(a.x.min(b.x), a.y.min(b.y)));
            item.labels.push(
                Label::new(
                    low + Vec2::new(2.0, 3.5),
                    format!("{}  {m2:.1} m²", room.name),
                    3.0,
                )
                .anchored(Anchor::CenterLeft)
                .colored(self.style.sheet_text_color)
                .secondary(),
            );
        }
        for wall in &walls {
            for leg in wall.windows(2) {
                let [a, b] = [leg[0], leg[1]].map(|(x, y)| Vec2::new(x as f32, y as f32));
                item.primitives
                    .push(Primitive::stroked(Shape::line(a, b), heavy));
            }
        }
        let ink = Stroke::world(0.5, self.style.frame_color);
        for route in routes {
            let points: Vec<Vec2> = route
                .points
                .iter()
                .map(|&(x, y)| Vec2::new(x as f32, y as f32))
                .collect();
            for leg in points.windows(2) {
                item.primitives
                    .push(Primitive::stroked(Shape::line(leg[0], leg[1]), ink));
            }
            // The name sits on the middle of the longest leg.
            let longest = points
                .windows(2)
                .max_by(|a, b| a[0].distance(a[1]).total_cmp(&b[0].distance(b[1])));
            if let (Some(leg), Some(device)) =
                (longest, project.device(novo_core::DeviceId(route.circuit)))
            {
                let at = (leg[0] + leg[1]) * 0.5 - Vec2::new(0.0, 1.0);
                let tag = device.tag.to_string().trim_start_matches('-').to_owned();
                item.labels.push(
                    Label::new(at, tag, 2.5)
                        .anchored(Anchor::BottomCenter)
                        .colored(self.style.sheet_text_color)
                        .secondary(),
                );
            }
        }
        self.scene.insert(ROUTES_ITEM, item);
    }

    /// Lists the circuits of a floor plan page in its lower left corner:
    /// breaker tag, description and how many points it feeds here, so the
    /// printed plan can be read on its own.
    pub(super) fn draw_legend(&mut self, project: &Project) {
        self.scene.remove(LEGEND_ITEM);
        let Some(page) = project.page(self.page) else {
            return;
        };
        if !page.properties.contains_key("plan.scale") {
            return;
        }
        let mut circuits = std::collections::BTreeMap::new();
        for symbol in project.symbols().filter(|s| s.page == self.page) {
            let Some(device) = super::scene::plan_circuit(symbol).and_then(|d| project.device(d))
            else {
                continue;
            };
            let tag = device.tag.to_string().trim_start_matches('-').to_owned();
            let entry = circuits.entry((tag.len(), tag)).or_insert((
                language::shown(self.language.as_ref(), &device.description, " / "),
                0usize,
                cable_of(device),
            ));
            entry.1 += 1;
        }
        if circuits.is_empty() {
            return;
        }
        // Wide enough apart to stay readable when the whole sheet is shown.
        const ROW: f32 = 7.0;
        let height = page.format.size_mm().1 as f32;
        let left = FRAME_MARGIN + 3.0;
        let mut y = height - FRAME_MARGIN - 5.0 - ROW * circuits.len() as f32;
        let mut item = Item::new(self.layers.frame).unselectable();
        let mut row = |y: f32, text: String| {
            item.labels.push(
                Label::new(Vec2::new(left, y), text, 3.0)
                    .anchored(Anchor::CenterLeft)
                    .colored(self.style.sheet_text_color),
            );
        };
        row(y, language::caption(self.language.as_ref(), "Circuits"));
        for ((_, tag), (name, points, cable)) in circuits {
            y += ROW;
            let plural = if points == 1 { "point" } else { "points" };
            let name = format!("{tag}  {name}");
            row(
                y,
                format!("{}  ({points} {plural}{cable})", name.trim_end()),
            );
        }
        self.scene.insert(LEGEND_ITEM, item);
    }

    pub(super) fn frame(&mut self, project: &Project) {
        self.draw_routes(project);
        self.draw_legend(project);
        self.draw_function_row(project);
        let Some(page) = project.page(self.page) else {
            return;
        };
        let (w, h) = page.format.size_mm();
        let size = Vec2::new(w as f32, h as f32);
        let color = self.style.frame_color;
        let ink = Stroke::world(0.5, color);
        let thin = Stroke::world(0.25, color);
        // The sheet's fill is painted by the view under the grid dots, not
        // by this item, so the dots show inside the page.
        let sheet = Primitive::stroked(Shape::rect(Vec2::ZERO, size), thin);
        let inner_min = Vec2::splat(FRAME_MARGIN);
        let inner_max = size - Vec2::splat(FRAME_MARGIN);
        self.inner_frame = Some(crate::Aabb::from_corners(inner_min, inner_max));
        let mut item = Item::new(self.layers.frame)
            .with(sheet)
            .with(Primitive::stroked(Shape::rect(inner_min, inner_max), ink))
            .unselectable();

        // Column numbers in the top and bottom margins, on the same grid as
        // PageFormat::column_at, so a cross reference like 3.4 reads off
        // the page.
        let columns = page.format.columns.max(1);
        let col_w = size.x / f32::from(columns);
        for c in 0..columns {
            let x0 = f32::from(c) * col_w;
            let x1 = x0 + col_w;
            if c > 0 {
                for (y0, y1) in [(0.0, FRAME_MARGIN), (inner_max.y, size.y)] {
                    item.primitives.push(Primitive::stroked(
                        Shape::line(Vec2::new(x0, y0), Vec2::new(x0, y1)),
                        thin,
                    ));
                }
            }
            let cx = (x0 + x1) * 0.5;
            for cy in [FRAME_MARGIN * 0.5, size.y - FRAME_MARGIN * 0.5] {
                item.labels.push(
                    Label::new(Vec2::new(cx, cy), (c + 1).to_string(), 3.0)
                        .anchored(Anchor::Center)
                        .colored(self.style.sheet_text_color),
                );
            }
        }

        if let Some(sheet) = &self.sheet {
            for l in &sheet.lines {
                let stroke = if l.heavy { ink } else { thin };
                item.primitives
                    .push(Primitive::stroked(Shape::line(l.from, l.to), stroke));
            }
            for t in &sheet.texts {
                let fx = t.align.fractions().x;
                let pos = Vec2::new(t.min.x + fx * t.size.x, t.min.y + 0.5 * t.size.y);
                let anchor = match fx {
                    f if f < 0.25 => Anchor::CenterLeft,
                    f if f > 0.75 => Anchor::CenterRight,
                    _ => Anchor::Center,
                };
                let height = shrunk_height(&t.text, t.size.x, t.height, t.bold);
                let text = fit_text(&t.text, t.size.x, height, t.bold);
                if !text.is_empty() {
                    item.labels.push(
                        Label::new(pos, text, height)
                            .anchored(anchor)
                            .colored(self.style.tag_color)
                            .bolded(t.bold)
                            .fitted_to(t.size.x)
                            .in_row(t.size.y),
                    );
                }
            }
        }
        self.table_spot = self.title_block(project, page, inner_max, &mut item);
        let mut lines = Vec::new();
        for p in &item.primitives {
            frame_segments(&p.shape, &mut lines);
        }
        self.scene.set_sheet(Some(Sheet {
            rect: crate::Aabb::from_corners(Vec2::ZERO, size),
            fill: self.style.sheet_fill,
            lines,
        }));
        self.scene.insert(item_id(self.page), item);
    }

    /// The number of the page and how many there are. Schematic pages count among themselves:
    /// generated pages (reports) number their own sheets, so a growing report never renumbers a
    /// frozen schematic page (DESIGN.md §8).
    fn sheet_number(&self, project: &Project, page: &novo_core::Page) -> (usize, usize) {
        if let Some(number) = self.sheet.as_ref().and_then(|s| s.number) {
            return number;
        }
        let generated = |p: &novo_core::Page| matches!(p.kind, PageKind::Generated { .. });
        let order: Vec<_> = project
            .pages_in_order()
            .into_iter()
            .filter(|p| generated(p) == generated(page))
            .collect();
        let n = order
            .iter()
            .position(|p| p.id == page.id)
            .map_or(0, |i| i + 1);
        (n, order.len())
    }

    fn revision_text(&self, project: &Project) -> String {
        let info = &project.info().properties;
        match &self.revisions {
            Some(revisions) => revisions.text(),
            None => [stored(info, "revision"), stored(info, "revision_date")]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join("  "),
        }
    }

    /// What the field `name` says on this page: in a cell of the title block and between braces
    /// in a text on the page. A field of the page itself wins over one of the project. `None`
    /// for a name that neither has.
    pub(super) fn field(
        &self,
        project: &Project,
        page: &novo_core::Page,
        name: &str,
    ) -> Option<String> {
        Some(match name {
            "project.name" => project.info().name.clone(),
            "project.description" => project.info().description.clone(),
            "page.name" => self.sheet.as_ref().map_or(&page.name, |s| &s.name).clone(),
            "page.title" => language::shown(self.language.as_ref(), &page.title, " / "),
            "page.structure" => page_structure(page),
            "page" => self.sheet_number(project, page).0.to_string(),
            "pages" => self.sheet_number(project, page).1.to_string(),
            "revision" => self.revision_text(project),
            other => {
                let info = &project.info().properties;
                let own = stored(&page.properties, other);
                if !own.is_empty() {
                    own
                } else if info.contains_key(other) || page.properties.contains_key(other) {
                    stored(info, other)
                } else {
                    return None;
                }
            }
        })
    }

    /// A text of the page with its fields (`{page.title}`) filled in. One of which every field is
    /// still empty stays as typed: there would be nothing left to see or to click.
    pub(super) fn with_fields(&self, project: &Project, typed: String) -> String {
        let Some(page) = project.page(self.page).filter(|_| typed.contains('{')) else {
            return typed;
        };
        let filled = fill(&typed, |name| self.field(project, page, name));
        if filled.is_empty() { typed } else { filled }
    }

    /// The texts of this page that carry a field.
    pub(super) fn field_texts(&self, project: &Project) -> Vec<novo_core::TextId> {
        project
            .texts()
            .filter(|t| t.page == self.page)
            .filter(|t| match &t.content {
                novo_core::TextContent::Literal { text } => text.contains('{'),
                _ => false,
            })
            .map(|t| t.id)
            .collect()
    }

    /// The title block in the bottom-right corner of the inner frame
    /// (docs/DESIGN.md §3): project, page name and title, "n of m", the
    /// page's `=function +location`, revision and drawn / checked by.
    ///
    /// The revision row comes from [`Self::set_revisions`]; without it (and
    /// for drawn by / checked by) it is read from the project's `revision`,
    /// `revision_date`, `drawn_by` and `checked_by` properties.
    fn title_block(
        &self,
        project: &Project,
        page: &novo_core::Page,
        corner: Vec2,
        item: &mut Item,
    ) -> Option<TableSpot> {
        let color = self.style.frame_color;
        let thin = Stroke::world(0.25, color);
        let size = Vec2::new(TITLE_BLOCK_WIDTH, TITLE_ROW * TITLE_ROWS as f32);
        let min = corner - size;
        let (n, of) = self.sheet_number(project, page);
        let info = &project.info().properties;
        let structure = page_structure(page);
        let revision = self.revision_text(project);
        let people = match (stored(info, "drawn_by"), stored(info, "checked_by")) {
            (d, c) if d.is_empty() && c.is_empty() => String::new(),
            (d, c) => format!("{d} / {c}"),
        };
        let name = self.sheet.as_ref().map_or(&page.name, |s| &s.name);
        let title = language::shown(self.language.as_ref(), &page.title, " / ");
        let caption = |english: &str| language::caption(self.language.as_ref(), english);
        let count = caption("{n} of {m}")
            .replace("{n}", &n.to_string())
            .replace("{m}", &of.to_string());
        if let Some(block) = &self.title {
            // One that nobody filled in yet prints empty.
            let fields = |name: &str| {
                self.field(project, page, name)
                    .or_else(|| Some(String::new()))
            };
            let logo = match info.get(LOGO_KEY) {
                Some(novo_core::Value::Text(data)) => Some(data.as_str()),
                _ => None,
            };
            return self.template_block(block, corner, &count, fields, logo, item);
        }
        item.primitives
            .push(Primitive::stroked(Shape::rect(min, corner), thin));
        for r in 1..TITLE_ROWS {
            let y = min.y + TITLE_ROW * r as f32;
            item.primitives.push(Primitive::stroked(
                Shape::line(Vec2::new(min.x, y), Vec2::new(corner.x, y)),
                thin,
            ));
        }
        let page_line = if title.is_empty() {
            name.clone()
        } else {
            format!("{name}  {title}")
        };
        let rows = [
            ("Project", project.info().name.clone()),
            ("Page", page_line),
            ("Sheet", count),
            ("Structure", structure),
            ("Revision", revision),
            ("Drawn / checked", people),
        ];
        for (r, (name, value)) in rows.into_iter().enumerate() {
            let y = min.y + TITLE_ROW * (r as f32 + 0.5);
            item.labels.push(
                Label::new(Vec2::new(min.x + 2.0, y), caption(name), 2.0)
                    .secondary()
                    .anchored(Anchor::CenterLeft)
                    .in_row(TITLE_ROW)
                    .colored(self.style.sheet_text_color),
            );
            if !value.is_empty() {
                // A long text is set smaller and then cut, never past the block (PC2-288).
                let room = size.x - 24.0 - 1.2;
                let needed = crate::text::advance(false) * 3.0 * value.chars().count() as f32;
                let height = if needed > room {
                    (3.0 * room / needed * 0.98).max(2.0)
                } else {
                    3.0
                };
                let value = fit_text(&value, room, height, false);
                item.labels.push(
                    Label::new(Vec2::new(min.x + 24.0, y), value, height)
                        .anchored(Anchor::CenterLeft)
                        .in_row(TITLE_ROW)
                        .colored(self.style.sheet_text_color)
                        .fitted_to(room),
                );
            }
        }
        self.draw_revision_table(min, corner, size.x, item)
    }

    /// The project's own title block: its cells with their captions above the texts, or beside
    /// them in a low row. A text that is too long is set smaller and then cut.
    fn template_block(
        &self,
        block: &TitleBlock,
        corner: Vec2,
        count: &str,
        fields: impl Fn(&str) -> Option<String>,
        logo: Option<&str>,
        item: &mut Item,
    ) -> Option<TableSpot> {
        const CAPTION: f32 = 1.8;
        const INSET: f32 = 1.2;
        let thin = Stroke::world(0.25, self.style.frame_color);
        let inner = f64::from(corner.x - FRAME_MARGIN);
        let (w, h) = block.size(inner);
        let size = Vec2::new(w as f32, h as f32);
        let min = corner - size;
        item.primitives
            .push(Primitive::stroked(Shape::rect(min, corner), thin));
        for cell in block.cells(inner) {
            let at = min + Vec2::new(cell.x as f32, cell.y as f32);
            let area = Vec2::new(cell.width as f32, cell.height as f32);
            // Its left and top line; the block's own rectangle has the other two.
            for (on, end) in [
                (cell.x > 0.0, at + Vec2::new(0.0, area.y)),
                (cell.y > 0.0, at + Vec2::new(area.x, 0.0)),
            ] {
                if on {
                    item.primitives
                        .push(Primitive::stroked(Shape::line(at, end), thin));
                }
            }
            let color = self.style.sheet_text_color;
            let caption = language::caption(self.language.as_ref(), &cell.cell.caption);
            let stacked = area.y >= 7.5;
            let mut left = at.x + INSET;
            if !caption.is_empty() {
                let pos = if stacked {
                    Vec2::new(left, at.y + 0.8 + CAPTION * 0.5)
                } else {
                    Vec2::new(left, at.y + area.y * 0.5)
                };
                let caption = fit_text(&caption, area.x - 2.0 * INSET, CAPTION, false);
                let label = Label::new(pos, caption, CAPTION)
                    .secondary()
                    .anchored(Anchor::CenterLeft)
                    .colored(color);
                if !stacked {
                    left += label.size().x + INSET;
                }
                item.labels.push(label);
            }
            if cell.cell.text.trim() == LOGO_FIELD {
                let top = if stacked && !cell.cell.caption.is_empty() {
                    CAPTION + 0.8
                } else {
                    0.0
                };
                let room = crate::Aabb::new(
                    Vec2::new(left, at.y + top + 0.8),
                    at + area - Vec2::new(INSET, 0.8),
                );
                if item.photo.is_none() && !room.is_empty() {
                    item.photo = logo.and_then(|data| crate::Photo::fitted(room, data));
                }
                continue;
            }
            let text = if cell.cell.text == "{page} of {pages}" {
                count.to_owned()
            } else {
                fill(&cell.cell.text, &fields)
            };
            let top = if stacked && !cell.cell.caption.is_empty() {
                at.y + 0.8 + CAPTION
            } else {
                at.y
            };
            let room = Vec2::new(at.x + area.x - INSET - left, at.y + area.y - top);
            let bold = cell.cell.bold;
            let full = (room.y * 0.62).clamp(2.0, 4.5);
            let needed = crate::text::advance(bold) * full * text.chars().count() as f32;
            let height = if needed > room.x {
                (full * room.x / needed * 0.98).max(2.0)
            } else {
                full
            };
            let text = fit_text(&text, room.x, height, bold);
            if !text.is_empty() {
                item.labels.push(
                    Label::new(Vec2::new(left, top + room.y * 0.5), text, height)
                        .anchored(Anchor::CenterLeft)
                        .colored(color)
                        .bolded(bold)
                        .fitted_to(room.x),
                );
            }
        }
        // Over the right end of a block that runs across the sheet.
        let width = size.x.min(TITLE_BLOCK_WIDTH);
        let min = Vec2::new(corner.x - width, min.y);
        self.draw_revision_table(min, corner, width, item)
    }

    /// Redraws the bridge bars of the page's jumper groups.
    pub(super) fn sync_bars(&mut self, project: &Project) {
        let bars = bridge_bars(project, self.page);
        if bars.is_empty() {
            self.scene.remove(BARS_ITEM);
            return;
        }
        let stroke = Stroke::world(0.5, self.style.symbol.color);
        let mut item = Item::new(self.layers.symbols).unselectable();
        for (a, b) in bars {
            item = item.with(Primitive::stroked(Shape::line(a, b), stroke));
        }
        self.scene.insert(BARS_ITEM, item);
    }

    /// The room the title block and the revision table over it take in the lower right corner of
    /// the frame.
    pub(super) fn title_room(&self, page: &novo_core::Page) -> Vec2 {
        let block = match &self.title {
            Some(block) => {
                let inner = page.format.size_mm().0 - 2.0 * f64::from(FRAME_MARGIN);
                let (w, h) = block.size(inner);
                Vec2::new(w as f32, h as f32)
            }
            None => Vec2::new(TITLE_BLOCK_WIDTH, TITLE_ROW * TITLE_ROWS as f32),
        };
        let rows = self.revisions.as_ref().map_or(0, |r| r.table.len());
        let table = match rows.min(TABLE_ROWS) {
            0 => 0.0,
            shown => TABLE_ROW * (shown + 1) as f32,
        };
        block + Vec2::new(0.0, table)
    }

    /// Draws the revision table, if there is anything to list, and says
    /// where it stands.
    fn draw_revision_table(
        &self,
        block_min: Vec2,
        corner: Vec2,
        width: f32,
        item: &mut Item,
    ) -> Option<TableSpot> {
        let rows = &self
            .revisions
            .as_ref()
            .filter(|r| !r.table.is_empty())?
            .table;
        let height = TABLE_ROW * (rows.len().min(TABLE_ROWS) + 1) as f32;
        let at = self.table_place(block_min, corner, Vec2::new(width, height));
        self.revision_table(rows, at, width, item);
        Some(TableSpot {
            block_min,
            corner,
            size: Vec2::new(width, height),
            at,
        })
    }

    /// The top left corner for a revision table of `size`: directly above the
    /// title block, or, where the drawing is there, beside the block or in the
    /// sheet's top right corner. Above the block when every place is taken.
    fn table_place(&self, block_min: Vec2, corner: Vec2, size: Vec2) -> Vec2 {
        let above = Vec2::new(block_min.x, block_min.y - size.y);
        let beside = Vec2::new(block_min.x - size.x, corner.y - size.y);
        let top = Vec2::new(corner.x - size.x, FRAME_MARGIN);
        let covered = |at: Vec2| {
            let place = crate::Aabb::from_corners(at, at + size);
            let drawn = self
                .scene
                .query(&place)
                .into_iter()
                .filter(|&id| self.scene.get(id).is_some_and(|i| i.selectable))
                .count();
            let written = self.sheet.as_ref().map_or(0, |sheet| {
                let meets =
                    |min: Vec2, max: Vec2| crate::Aabb::from_corners(min, max).intersects(&place);
                sheet.lines.iter().filter(|l| meets(l.from, l.to)).count()
                    + sheet
                        .texts
                        .iter()
                        .filter(|t| meets(t.min, t.min + t.size))
                        .count()
            });
            drawn + written
        };
        [above, beside, top]
            .into_iter()
            .find(|&at| covered(at) == 0)
            .unwrap_or(above)
    }

    /// Moves the revision table when the drawing has come or gone where it
    /// stands.
    pub(super) fn settle_revision_table(&mut self, project: &Project) {
        if let Some(spot) = self.table_spot
            && self.table_place(spot.block_min, spot.corner, spot.size) != spot.at
        {
            self.frame(project);
        }
    }

    /// The revision table: Rev, Date, By and what changed, with its top left
    /// corner at `min`. Shows the latest revisions that fit; the oldest are
    /// left off.
    fn revision_table(&self, rows: &[RevisionRow], min: Vec2, width: f32, item: &mut Item) {
        let color = self.style.frame_color;
        let thin = Stroke::world(0.25, color);
        let shown = rows.len().min(TABLE_ROWS);
        let height = TABLE_ROW * (shown + 1) as f32;
        item.primitives.push(Primitive::stroked(
            Shape::rect(min, min + Vec2::new(width, height)),
            thin,
        ));
        for r in 1..=shown {
            let y = min.y + TABLE_ROW * r as f32;
            item.primitives.push(Primitive::stroked(
                Shape::line(Vec2::new(min.x, y), Vec2::new(min.x + width, y)),
                thin,
            ));
        }
        // Columns: Rev, Date, By, Description.
        let columns = [2.0, 12.0, 36.0, 48.0];
        let heads = ["Rev", "Date", "By", "Changed"]
            .map(|head| language::caption(self.language.as_ref(), head));
        let mut put = |row: usize, cells: [&str; 4]| {
            let y = min.y + TABLE_ROW * (row as f32 + 0.5);
            for (x, text) in columns.into_iter().zip(cells) {
                if !text.is_empty() {
                    item.labels.push(
                        Label::new(Vec2::new(min.x + x, y), text, 2.5)
                            .anchored(Anchor::CenterLeft)
                            .in_row(TABLE_ROW)
                            .colored(self.style.sheet_text_color),
                    );
                }
            }
        };
        put(0, [&heads[0], &heads[1], &heads[2], &heads[3]]);
        // Newest at the bottom, nearest the title block.
        for (i, r) in rows.iter().take(shown).enumerate() {
            put(shown - i, [&r.index, &r.date, &r.author, &r.description]);
        }
    }
}

#[cfg(test)]
mod template_tests {
    use super::*;
    use novo_core::{Document, Value};

    #[test]
    fn a_template_replaces_the_block_and_stays_inside_the_frame() {
        let mut doc = Document::new(Project::new("Line 3"));
        let (page, _) = doc
            .transact("draw", |tx| {
                let page = tx.add_page("7")?;
                tx.set_info(|i| {
                    i.properties
                        .insert("company".into(), Value::Text("Example Panels".into()));
                })?;
                Ok(page)
            })
            .unwrap();
        for block in TitleBlock::builtin() {
            let (_, changes) = doc
                .transact("template", |tx| {
                    tx.set_info(|i| {
                        i.properties
                            .insert(TITLE_BLOCK_KEY.into(), Value::Text(block.to_text()));
                    })
                })
                .unwrap();
            let mut scene = PageScene::new(doc.project(), page, &PlaceholderArt);
            scene.apply(doc.project(), &changes, &PlaceholderArt);
            let item = scene.scene().get(item_id(page)).unwrap();
            let texts: Vec<&str> = item.labels.iter().map(|l| l.text.as_str()).collect();
            assert!(texts.contains(&"Line 3"), "{}: {texts:?}", block.name);
            assert!(texts.contains(&"1 of 1"), "{}: {texts:?}", block.name);
            assert!(!texts.iter().any(|t| t.contains('{')), "{texts:?}");
            assert!(!texts.contains(&"Drawn / checked") || block.name != "Company");
            let (w, h) = doc.project().page(page).unwrap().format.size_mm();
            let (bw, bh) = block.size(w - 20.0);
            let area = crate::Aabb::from_corners(
                Vec2::new((w - 10.0 - bw) as f32 - 0.1, (h - 10.0 - bh) as f32 - 0.1),
                Vec2::new(w as f32 - 9.9, h as f32 - 9.9),
            );
            // Every text of the block is in it, and no two lie over each other.
            let inside: Vec<_> = item
                .labels
                .iter()
                .filter(|l| area.contains_point(l.bounds().center()))
                .collect();
            for (i, a) in inside.iter().enumerate() {
                let b = a.bounds();
                let crossed = |p: &&Primitive| p.shape.outline_intersects(&b);
                let line = item.primitives.iter().find(crossed);
                assert!(line.is_none(), "{} / {line:?}: {}", a.text, block.name);
                assert!(b.min.x >= area.min.x && b.max.x <= area.max.x, "{}", a.text);
                for other in &inside[i + 1..] {
                    assert!(!other.intersects(&b), "{} / {}", a.text, other.text);
                }
            }
        }
    }
}

#[cfg(test)]
mod logo_tests {
    use super::*;
    use novo_core::{Document, Value};

    #[test]
    fn the_logo_stands_in_its_cell_and_an_empty_cell_shows_nothing() {
        let mut file = std::io::Cursor::new(Vec::new());
        image::RgbImage::new(30, 10)
            .write_to(&mut file, image::ImageFormat::Png)
            .unwrap();
        let mut block = TitleBlock::builtin()[0].clone();
        block.add_logo();
        let once = block.clone();
        block.add_logo();
        assert_eq!(block, once);
        assert!(block.problem().is_none() && block.has_logo());
        let mut doc = Document::new(Project::new("Line 3"));
        let (page, _) = doc
            .transact("draw", |tx| {
                let page = tx.add_page("7")?;
                tx.set_info(|i| {
                    let text = Value::Text(block.to_text());
                    i.properties.insert(TITLE_BLOCK_KEY.into(), text);
                })?;
                Ok(page)
            })
            .unwrap();
        let frame = |doc: &Document| {
            let scene = PageScene::new(doc.project(), page, &PlaceholderArt);
            scene.scene().get(item_id(page)).unwrap().clone()
        };
        let empty = frame(&doc);
        assert!(empty.photo.is_none());
        assert!(!empty.labels.iter().any(|l| l.text.contains("logo")));
        doc.transact("logo", |tx| {
            tx.set_info(|i| {
                let logo = crate::photo::to_base64(file.get_ref());
                i.properties.insert(LOGO_KEY.into(), Value::Text(logo));
            })
        })
        .unwrap();
        let with = frame(&doc);
        let area = with.photo.unwrap().area;
        let size = area.size();
        assert!((size.x / size.y - 3.0).abs() < 1e-3, "{size:?}");
        assert!(with.labels.iter().all(|l| !l.intersects(&area)));
    }
}

#[cfg(test)]
mod shrink_tests {
    use super::*;

    #[test]
    fn a_long_name_without_spaces_is_set_smaller_not_cut() {
        let name = "=MCC+CTL-T1:L+";
        let advance = crate::text::advance(false) * 2.5;
        let width = advance * name.chars().count() as f32 * 0.7;
        assert!(fit_text(name, width, 2.5, false).ends_with('…'));
        let height = shrunk_height(name, width, 2.5, false);
        assert!((2.5 * SHRINK_FLOOR..2.5).contains(&height), "{height}");
        assert_eq!(fit_text(name, width, height, false), name);
    }

    #[test]
    fn text_with_spaces_and_text_that_fits_keep_their_height() {
        assert_eq!(shrunk_height("Route length mm", 5.0, 2.5, true), 2.5);
        assert_eq!(shrunk_height("-K1", 30.0, 2.5, false), 2.5);
    }

    #[test]
    fn a_name_far_too_long_stops_at_the_floor_and_is_cut() {
        let height = shrunk_height("=VERYLONGPLANT+VERYLONGCABINET-T1:L+", 6.0, 2.5, false);
        assert_eq!(height, 2.5 * SHRINK_FLOOR);
    }
}
