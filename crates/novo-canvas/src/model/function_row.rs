//! The function row of a page: under each circuit what it is for (`Circulation pump`, `Fault
//! lamp`), taken from the description of the coil, motor, lamp or load the circuit ends in. The row
//! stands at the foot of the sheet, left of the title block, and above the title block for the
//! circuits over it. It is drawn from the devices, so it follows every change.

use super::sheet::FRAME_MARGIN;
use super::*;
use novo_core::DeviceId;
use novo_symbols::Pack;

/// Page property: `true` draws the function row.
pub const FUNCTION_ROW_KEY: &str = "function_row";

pub(super) const FUNCTION_ROW_ITEM: ItemId = ItemId(u64::MAX - 5);

const TEXT: f32 = 2.5;
const LINE: f32 = 3.6;
/// The most lines a text of the row takes; what does not fit ends in an ellipsis.
const LINES: usize = 3;
/// Height of the row, mm.
pub const FUNCTION_ROW_HEIGHT: f32 = LINE * LINES as f32 + 2.0;
/// The widest cell, mm: a lone circuit does not get a line across the whole sheet.
const WIDEST: f32 = 48.0;

/// Whether `page` draws its function row.
pub fn function_row_on(page: &novo_core::Page) -> bool {
    page.properties.get(FUNCTION_ROW_KEY) == Some(&novo_core::Value::Bool(true))
}

/// Whether a circuit ends in this symbol: it does something, and is not on the way there.
fn is_load(symbol: &SymbolInstance) -> bool {
    let path = Pack::path_of(&symbol.symbol.0);
    let (folder, name) = path.split_once('/').unwrap_or((path, ""));
    match folder {
        "coils" | "motors" | "signalling" => true,
        "loads" => !matches!(name, "ssr" | "dimmer"),
        "passive" => name.starts_with("heater"),
        _ => false,
    }
}

/// The circuits of a page with something to say: where they stand and the device they end in, from
/// left to right. Every pole of a row and every further symbol of a device gives way to the first.
pub fn function_circuits(project: &Project, page: novo_core::PageId) -> Vec<(f64, DeviceId)> {
    let mut out: Vec<(f64, DeviceId)> = Vec::new();
    let mut symbols: Vec<&SymbolInstance> = (project.page_contents(page).symbols)
        .into_iter()
        .filter_map(|id| project.symbol(id))
        .filter(|s| is_load(s))
        .collect();
    symbols.sort_by(|a, b| {
        let (a, b) = ((a.placement.origin.x, a.id), (b.placement.origin.x, b.id));
        a.0.total_cmp(&b.0).then(a.1.cmp(&b.1))
    });
    for symbol in symbols {
        let Some(device) = symbol.device() else {
            continue;
        };
        let described = (project.device(device)).is_some_and(|d| !d.description.trim().is_empty());
        if described && out.iter().all(|(_, d)| *d != device) {
            out.push((symbol.placement.origin.x, device));
        }
    }
    out
}

/// `text` in at most [`LINES`] lines of `width` mm.
fn cell(text: &str, width: f32) -> Vec<String> {
    let chars = ((width / (TEXT * crate::text::ADVANCE)) as usize).max(4);
    let mut lines = labels::wrapped(text, chars);
    let cut = lines.len() > LINES;
    lines.truncate(LINES);
    let last = lines.len().saturating_sub(1);
    for (n, line) in lines.iter_mut().enumerate() {
        if line.chars().count() > chars || (cut && n == last) {
            *line = line
                .chars()
                .take(chars - 1)
                .collect::<String>()
                .trim_end()
                .to_owned()
                + "…";
        }
    }
    lines
}

impl PageScene {
    /// Draws the function row of the page, or takes it away.
    pub(super) fn draw_function_row(&mut self, project: &Project) {
        self.scene.remove(FUNCTION_ROW_ITEM);
        let Some(page) = project.page(self.page).filter(|p| function_row_on(p)) else {
            return;
        };
        let circuits = function_circuits(project, self.page);
        if circuits.is_empty() {
            return;
        }
        let (w, h) = page.format.size_mm();
        let (left, right) = (FRAME_MARGIN, w as f32 - FRAME_MARGIN);
        let bottom = h as f32 - FRAME_MARGIN;
        let block = self.title_room(page);
        let mut item = Item::new(self.layers.frame).unselectable();
        let thin = Stroke::world(0.25, self.style.frame_color);
        let mut over_block = false;
        for (n, &(x, device)) in circuits.iter().enumerate() {
            let x = x as f32;
            // Half way to the circuit beside it, and inside the frame.
            let before = n
                .checked_sub(1)
                .map_or(left, |p| (circuits[p].0 as f32 + x) / 2.0);
            let after = circuits
                .get(n + 1)
                .map_or(right, |c| (c.0 as f32 + x) / 2.0);
            let above = x > right - block.x;
            let edge = if above { right } else { right - block.x };
            let half = (x - before.max(left))
                .min(after.min(edge) - x)
                .min(WIDEST / 2.0)
                - 1.0;
            if half <= 0.0 {
                continue;
            }
            over_block |= above;
            let foot = if above { bottom - block.y } else { bottom };
            let typed = project.device(device).map_or("", |d| d.description.trim());
            let text = language::shown(self.language.as_ref(), typed, " / ");
            for (row, line) in cell(&text, half * 2.0).into_iter().enumerate() {
                let y = foot - FUNCTION_ROW_HEIGHT + 1.0 + LINE * (row as f32 + 0.5);
                item.labels.push(
                    Label::new(Vec2::new(x, y), line, TEXT)
                        .anchored(Anchor::Center)
                        .colored(self.style.sheet_text_color),
                );
            }
        }
        let mut rule = |x0: f32, x1: f32, foot: f32| {
            let y = foot - FUNCTION_ROW_HEIGHT;
            let line = Shape::line(Vec2::new(x0, y), Vec2::new(x1, y));
            item.primitives.push(Primitive::stroked(line, thin));
        };
        rule(left, right - block.x, bottom);
        if over_block {
            rule(right - block.x, right, bottom - block.y);
        }
        self.scene.insert(FUNCTION_ROW_ITEM, item);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_core::{DeviceTag, Document, Page, PageId, Placement, Point, Value};

    fn drawn() -> (Document, PageId, Vec<DeviceId>) {
        let mut doc = Document::default();
        let ((page, devices), _) = doc
            .transact("draw", |tx| {
                let page = tx.add_page("1")?;
                let mut devices = Vec::new();
                for (tag, words, symbol, x) in [
                    (
                        "-K1",
                        "Circulation pump of the heating circuit on",
                        "iec/coils/relay",
                        60.0,
                    ),
                    ("-P1", "Fault", "iec/signalling/lamp", 100.0),
                    ("-S1", "Start", "iec/operators/pushbutton_no", 60.0),
                    ("-K2", "", "iec/coils/relay", 140.0),
                    ("-P2", "Over the title block", "iec/signalling/lamp", 380.0),
                ] {
                    let device = tx.add_device(DeviceTag::parse(tag)?, words)?;
                    let role = SymbolRole::Device { device, main: true };
                    let at = Placement::at(Point::new(x, 120.0));
                    tx.place_symbol(page, symbol, at, vec![], role)?;
                    devices.push(device);
                }
                Ok((page, devices))
            })
            .unwrap();
        (doc, page, devices)
    }

    #[test]
    fn the_row_names_the_loads_from_left_to_right() {
        let (mut doc, page, devices) = drawn();
        let circuits = function_circuits(doc.project(), page);
        let named: Vec<DeviceId> = circuits.iter().map(|c| c.1).collect();
        assert_eq!(named, [devices[0], devices[1], devices[4]]);
        let mut scene = PageScene::new(doc.project(), page, &PlaceholderArt);
        assert!(
            scene.scene().get(FUNCTION_ROW_ITEM).is_none(),
            "off unless asked for"
        );
        let (_, changes) = doc
            .transact("on", |tx| {
                tx.update::<Page>(page, |p| {
                    p.properties
                        .insert(FUNCTION_ROW_KEY.into(), Value::Bool(true));
                })
            })
            .unwrap();
        scene.apply(doc.project(), &changes, &PlaceholderArt);
        let item = scene.scene().get(FUNCTION_ROW_ITEM).unwrap();
        let words: Vec<&str> = item.labels.iter().map(|l| l.text.as_str()).collect();
        assert!(words.contains(&"Fault"), "{words:?}");
        assert_eq!(words.len(), 4, "a long text goes on below: {words:?}");
        // Inside the frame, and the last one above the title block.
        let foot = |l: &Label| l.pos.y;
        let last = item.labels.last().unwrap();
        assert!(last.text.contains("block") && foot(last) < foot(&item.labels[0]) - 30.0);
        assert!(item.labels.iter().all(|l| foot(l) < 297.0 - FRAME_MARGIN));
    }

    #[test]
    fn what_does_not_fit_ends_in_an_ellipsis() {
        let lines = cell(
            "Release of the emergency stop chain of the whole machine line",
            20.0,
        );
        assert_eq!(lines.len(), LINES);
        assert!(lines.last().unwrap().ends_with('…'));
        assert_eq!(cell("Pump", 20.0), ["Pump"]);
    }
}
