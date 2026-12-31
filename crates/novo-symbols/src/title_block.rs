//! Title block templates: what stands in the bottom right corner of a drawn page, as data.
//!
//! A template is rows of cells; each cell has a caption and a text with `{fields}`. The project
//! keeps the template it uses as text ([`TITLE_BLOCK_KEY`]), so the drawing prints the same for
//! whoever opens it. Without one the page has the standard block.
//!
//! The canvas and the PDF draw it, the editor keeps symbols off it ([`TitleBlock::size`]).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Project property: the template the drawn pages use (TOML).
pub const TITLE_BLOCK_KEY: &str = "titleblock.template";
/// Project property: the logo in the cells that ask for it (a PNG or JPEG file as base64).
pub const LOGO_KEY: &str = "titleblock.logo";
/// What a cell holds to show the logo.
pub const LOGO_FIELD: &str = "{logo}";
/// Size of the standard block, mm.
pub const STANDARD_SIZE: (f64, f64) = (140.0, 36.0);

const MAX_HEIGHT: f64 = 100.0;
const MIN_ROW: f64 = 4.0;

/// One cell of a row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TitleCell {
    /// Small text that names the cell; may be empty.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub caption: String,
    /// What it shows, with `{fields}`.
    #[serde(default)]
    pub text: String,
    /// Share of the row's width, relative to the other cells.
    #[serde(default = "one")]
    pub share: f64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bold: bool,
}

fn one() -> f64 {
    1.0
}

impl TitleCell {
    pub fn new(caption: &str, text: &str, share: f64) -> Self {
        TitleCell {
            caption: caption.into(),
            text: text.into(),
            share,
            bold: false,
        }
    }

    fn bold(mut self) -> Self {
        self.bold = true;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TitleRow {
    pub height_mm: f64,
    #[serde(rename = "cell", default)]
    pub cells: Vec<TitleCell>,
}

impl TitleRow {
    pub fn new(height_mm: f64, cells: Vec<TitleCell>) -> Self {
        TitleRow { height_mm, cells }
    }
}

/// A title block.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TitleBlock {
    pub name: String,
    /// 0 runs it across the whole frame.
    pub width_mm: f64,
    #[serde(rename = "row", default)]
    pub rows: Vec<TitleRow>,
}

/// A cell with its place in the block, mm from the block's top left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlacedCell<'a> {
    pub cell: &'a TitleCell,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl TitleBlock {
    /// Reads a stored template. A broken one is an error with the reason; the page then shows
    /// the standard block.
    pub fn parse(text: &str) -> Result<Self, String> {
        let block: TitleBlock = toml::from_str(text).map_err(|e| e.message().to_owned())?;
        match block.problem() {
            Some(why) => Err(why),
            None => Ok(block),
        }
    }

    /// Whether a cell shows the logo.
    pub fn has_logo(&self) -> bool {
        let mut cells = self.rows.iter().flat_map(|r| &r.cells);
        cells.any(|c| c.text.trim() == LOGO_FIELD)
    }

    /// Makes room for the logo: a cell before the others in the highest row, unless there is one.
    pub fn add_logo(&mut self) {
        if self.has_logo() {
            return;
        }
        let highest = self
            .rows
            .iter_mut()
            .rev()
            .max_by(|a, b| a.height_mm.total_cmp(&b.height_mm));
        if let Some(row) = highest {
            let share = row.cells.iter().map(|c| c.share).sum::<f64>() / 5.0;
            row.cells.insert(0, TitleCell::new("", LOGO_FIELD, share));
        }
    }

    pub fn to_text(&self) -> String {
        toml::to_string(self).unwrap_or_default()
    }

    /// Why this template cannot be drawn.
    pub fn problem(&self) -> Option<String> {
        let finite = |v: f64| v.is_finite() && v >= 0.0;
        if self.rows.is_empty() {
            return Some("The title block has no rows".into());
        }
        if !finite(self.width_mm) || self.width_mm > 0.0 && self.width_mm < 60.0 {
            return Some("A title block is at least 60 mm wide".into());
        }
        for (i, row) in self.rows.iter().enumerate() {
            let n = i + 1;
            if !finite(row.height_mm) || row.height_mm < MIN_ROW {
                return Some(format!("Row {n} is lower than {MIN_ROW} mm"));
            }
            if row.cells.is_empty() {
                return Some(format!("Row {n} has no cells"));
            }
            if row.cells.iter().any(|c| !finite(c.share) || c.share < 0.05) {
                return Some(format!("A cell of row {n} has no width"));
            }
        }
        (self.height() > MAX_HEIGHT)
            .then(|| format!("The title block is higher than {MAX_HEIGHT} mm"))
    }

    pub fn height(&self) -> f64 {
        self.rows.iter().map(|r| r.height_mm).sum()
    }

    /// Width and height in a frame `inner_width` mm wide.
    pub fn size(&self, inner_width: f64) -> (f64, f64) {
        let width = if self.width_mm > 0.0 {
            self.width_mm.min(inner_width)
        } else {
            inner_width
        };
        (width, self.height())
    }

    /// Every cell with its place, in a frame `inner_width` mm wide.
    pub fn cells(&self, inner_width: f64) -> Vec<PlacedCell<'_>> {
        let (width, _) = self.size(inner_width);
        let mut out = Vec::new();
        let mut y = 0.0;
        for row in &self.rows {
            let total: f64 = row.cells.iter().map(|c| c.share).sum();
            let mut x = 0.0;
            for cell in &row.cells {
                let w = width * cell.share / total;
                out.push(PlacedCell {
                    cell,
                    x,
                    y,
                    width: w,
                    height: row.height_mm,
                });
                x += w;
            }
            y += row.height_mm;
        }
        out
    }

    /// The size of the block on a page `page_width` mm wide of a project whose template property
    /// is `stored`: the editor keeps symbols off it.
    pub fn stored_size(stored: Option<&str>, page_width: f64, margin: f64) -> (f64, f64) {
        stored
            .and_then(|t| TitleBlock::parse(t).ok())
            .map_or(STANDARD_SIZE, |b| b.size(page_width - 2.0 * margin))
    }

    /// The templates to start from. The standard block is not one of them: it is what a page has
    /// without a template.
    pub fn builtin() -> Vec<TitleBlock> {
        let c = TitleCell::new;
        vec![
            TitleBlock {
                name: "Company".into(),
                width_mm: 180.0,
                rows: vec![
                    TitleRow::new(
                        10.0,
                        vec![
                            c("Company", "{company}", 3.0).bold(),
                            c("Customer", "{customer}", 3.0),
                        ],
                    ),
                    TitleRow::new(
                        12.0,
                        vec![
                            c("Project", "{project.name}", 3.0),
                            c("Page title", "{page.title}", 3.0).bold(),
                        ],
                    ),
                    TitleRow::new(
                        9.0,
                        vec![
                            c("Order no.", "{order_number}", 2.0),
                            c("Drawing no.", "{drawing_number}", 2.0),
                            c("Structure", "{page.structure}", 2.0),
                        ],
                    ),
                    TitleRow::new(
                        9.0,
                        vec![
                            c("Drawn", "{drawn_by}", 1.5),
                            c("Checked", "{checked_by}", 1.5),
                            c("Revision", "{revision}", 1.2),
                            c("Page", "{page.name}", 0.9).bold(),
                            c("Sheet", "{page} of {pages}", 0.9),
                        ],
                    ),
                ],
            },
            TitleBlock {
                name: "Compact".into(),
                width_mm: 140.0,
                rows: vec![
                    TitleRow::new(
                        8.0,
                        vec![
                            c("Project", "{project.name}", 2.0),
                            c("Revision", "{revision}", 1.0),
                        ],
                    ),
                    TitleRow::new(
                        8.0,
                        vec![
                            c("Page title", "{page.title}", 2.0),
                            c("Page", "{page.name}", 0.5).bold(),
                            c("Sheet", "{page} of {pages}", 0.5),
                        ],
                    ),
                ],
            },
            TitleBlock {
                name: "Strip across the sheet".into(),
                width_mm: 0.0,
                rows: vec![TitleRow::new(
                    12.0,
                    vec![
                        c("Company", "{company}", 2.0).bold(),
                        c("Customer", "{customer}", 2.0),
                        c("Project", "{project.name}", 2.5),
                        c("Page title", "{page.title}", 3.0).bold(),
                        c("Structure", "{page.structure}", 1.5),
                        c("Drawn / checked", "{drawn_by} / {checked_by}", 1.7),
                        c("Revision", "{revision}", 1.5),
                        c("Page", "{page.name}", 0.7).bold(),
                        c("Sheet", "{page} of {pages}", 0.9),
                    ],
                )],
            },
        ]
    }

    /// The names used in `{}` in the cells, each once, in reading order.
    pub fn fields(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for cell in self.rows.iter().flat_map(|r| &r.cells) {
            fill(&cell.text, |name| {
                if !out.iter().any(|n| n == name) {
                    out.push(name.to_owned());
                }
                Some(String::new())
            });
        }
        out
    }
}

/// `text` with each `{name}` replaced by what `value` says; a name it does not know stays as
/// typed, so a typing error is seen on the sheet. A text of which every field is empty is empty:
/// ` / ` between two missing names says nothing.
pub fn fill(text: &str, mut value: impl FnMut(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let mut rest = text;
    let (mut fields, mut filled) = (0, 0);
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let Some(close) = rest[open..].find('}') else {
            rest = &rest[open..];
            break;
        };
        let name = &rest[open + 1..open + close];
        fields += 1;
        match value(name.trim()) {
            Some(v) => {
                filled += usize::from(!v.trim().is_empty());
                out.push_str(&v);
            }
            None => {
                filled += 1;
                out.push_str(&rest[open..=open + close]);
            }
        }
        rest = &rest[open + close + 1..];
    }
    out.push_str(rest);
    if fields > 0 && filled == 0 {
        return String::new();
    }
    out.trim().to_owned()
}

/// Values by name, for a preview without a project.
pub fn sample_fields() -> BTreeMap<String, String> {
    [
        ("project.name", "Packaging line 3"),
        ("page.name", "12"),
        ("page.title", "Motor starter"),
        ("page.structure", "=A1+CAB"),
        ("page", "4"),
        ("pages", "38"),
        ("revision", "B  2026-10-16"),
        ("company", "Example Panels"),
        ("customer", "Example Foods"),
        ("order_number", "24-1180"),
        ("drawing_number", "E-1180-01"),
        ("drawn_by", "A. Drafter"),
        ("checked_by", "C. Checker"),
    ]
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_templates_are_sound_and_survive_being_stored() {
        for block in TitleBlock::builtin() {
            assert_eq!(block.problem(), None, "{}", block.name);
            assert_eq!(TitleBlock::parse(&block.to_text()), Ok(block.clone()));
            let known = sample_fields();
            for f in block.fields() {
                assert!(known.contains_key(&f), "{}: {f}", block.name);
            }
        }
    }

    #[test]
    fn the_cells_fill_the_block() {
        for block in TitleBlock::builtin() {
            let (w, h) = block.size(400.0);
            let area: f64 = block.cells(400.0).iter().map(|c| c.width * c.height).sum();
            assert!((area - w * h).abs() < 1e-6, "{}", block.name);
        }
        let strip = &TitleBlock::builtin()[2];
        assert_eq!(strip.size(400.0).0, 400.0);
        assert_eq!(
            TitleBlock::builtin()[0].size(150.0).0,
            150.0,
            "a small sheet"
        );
    }

    #[test]
    fn a_template_that_cannot_be_drawn_says_why() {
        assert!(TitleBlock::parse("name = 1").is_err());
        let empty = "name = \"x\"\nwidth_mm = 100.0";
        assert!(TitleBlock::parse(empty).unwrap_err().contains("no rows"));
        let nan =
            "name = \"x\"\nwidth_mm = nan\n[[row]]\nheight_mm = 8.0\n[[row.cell]]\ntext = \"a\"";
        assert!(TitleBlock::parse(nan).is_err());
        assert_eq!(
            TitleBlock::stored_size(Some("junk"), 420.0, 10.0),
            STANDARD_SIZE
        );
        assert_eq!(TitleBlock::stored_size(None, 420.0, 10.0), STANDARD_SIZE);
    }

    #[test]
    fn fields_are_filled_in_and_empty_ones_leave_nothing_behind() {
        let known = |n: &str| match n {
            "a" => Some("A".to_owned()),
            "none" => Some(String::new()),
            _ => None,
        };
        assert_eq!(fill("{a} / {none}", known), "A /");
        assert_eq!(fill("{none} / {none}", known), "");
        assert_eq!(fill("{typo}", known), "{typo}");
        assert_eq!(fill("no fields", known), "no fields");
        assert_eq!(fill("{a", known), "{a");
    }
}
