//! Symbols used: the legend of a drawing set. Every symbol on the pages once, drawn, with its name,
//! the standard its artwork follows and the pages it is on, so a reader who does not know a symbol
//! finds it without asking.

use std::collections::BTreeMap;

use novo_core::{EntityKind, PageId, Project};
use novo_symbols::{Graphic, Library, Pack, Point, Symbol};

use crate::Align;
use crate::order::join_distinct;
use crate::page::{Line, PageLayout, PageSetup, ReportPage, RowBox, TextBox, paginate};
use crate::report::{Dependencies, Report};
use crate::table::{Cell, Column, ReportOutput, Section};

/// One row per symbol: `symbol` (library id), `name`, `description`, `standard`, `count`, `pages`.
#[derive(Debug, Clone, Copy, Default)]
pub struct SymbolLegend;

impl SymbolLegend {
    pub const ID: &'static str = "symbols";
}

/// The definition of a symbol in the libraries that ship with the program.
fn definition(id: &str) -> Option<&'static Symbol> {
    [Pack::Iec, Pack::Nfpa]
        .into_iter()
        .find_map(|pack| Library::shared(pack).get(id))
}

fn columns() -> Vec<Column> {
    vec![
        Column::new("name", "Name", 40.0),
        Column::new("description", "Description", 80.0),
        Column::new("standard", "Standard", 22.0),
        Column::new("count", "Count", 12.0).right(),
        Column::new("pages", "Pages", 40.0),
        Column::new("symbol", "Library name", 35.0),
    ]
}

impl Report for SymbolLegend {
    fn id(&self) -> &str {
        Self::ID
    }

    fn title(&self) -> String {
        "Symbols used".into()
    }

    fn dependencies(&self) -> Dependencies {
        Dependencies::on(&[EntityKind::Page, EntityKind::Symbol])
    }

    /// Added on request: many drawing sets go to readers who know the symbols.
    fn proposed_by_default(&self) -> bool {
        false
    }

    fn generate(&self, project: &Project) -> ReportOutput {
        let order: BTreeMap<PageId, usize> = project
            .pages_in_order()
            .iter()
            .enumerate()
            .map(|(i, p)| (p.id, i))
            .collect();
        // By symbol: how often, the pages in order, and a symbol to go to.
        let mut used: BTreeMap<&str, (i64, BTreeMap<usize, PageId>, novo_core::SymbolId)> =
            BTreeMap::new();
        for symbol in project.symbols() {
            let entry = used
                .entry(symbol.symbol.0.as_str())
                .or_insert_with(|| (0, BTreeMap::new(), symbol.id));
            entry.0 += 1;
            if let Some(&at) = order.get(&symbol.page) {
                entry.1.insert(at, symbol.page);
            }
        }
        let mut rows: Vec<(String, String, Vec<Cell>, novo_core::SymbolId)> = used
            .into_iter()
            .map(|(id, (count, pages, first))| {
                let known = definition(id);
                let name = known.map_or(id, |s| s.name.as_str()).to_owned();
                let pages = join_distinct(
                    pages
                        .values()
                        .filter_map(|&p| project.page(p))
                        .map(|p| p.name.to_string()),
                );
                let cells = vec![
                    Cell::text(name.clone()),
                    Cell::text(known.map_or("", |s| s.description.as_str())),
                    Cell::text(known.map_or("", |s| s.standard.as_str())),
                    count.into(),
                    Cell::text(pages),
                    Cell::text(id),
                ];
                let category = known.map_or(String::new(), |s| s.category.clone());
                (category, name, cells, first)
            })
            .collect();
        // Contacts by contacts, coils by coils, each by name.
        rows.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
        let mut section = Section::new("symbols", "", columns());
        for (_, _, cells, first) in rows {
            section.push(cells, vec![first.into()]);
        }
        ReportOutput {
            report: Self::ID.into(),
            title: self.title(),
            revision: project.revision(),
            sections: vec![section],
        }
    }
}

/// Cards beside each other on a sheet.
const COLUMNS: usize = 3;
/// The room for the drawn symbol on a card, mm.
const PICTURE_MM: f64 = 26.0;
const PAD_MM: f64 = 1.5;

/// The rows of `page` as cards: the drawn symbol with its name, standard and pages beside it. A
/// sheet holds as many symbols as the plain table has rows, so the sheets stay the same.
pub(crate) fn sheet(output: &ReportOutput, page: &ReportPage, setup: &PageSetup) -> PageLayout {
    let (width, height) = setup.format.size_mm();
    let (x0, y0, table_w, table_h) = setup.table_area();
    let mut out = PageLayout {
        width,
        height,
        ..PageLayout::default()
    };
    let heading = |x: f64, width: f64, text: String, size: f64, align, bold| TextBox {
        x,
        y: setup.margins.top,
        width,
        height: setup.heading_mm,
        text,
        text_mm: size,
        align,
        bold,
    };
    let mut title = output.title.clone();
    if page.continued {
        title.push_str(" (continued)");
    }
    out.texts.push(heading(
        x0,
        table_w * 0.75,
        title,
        setup.text_mm * 1.4,
        Align::Left,
        true,
    ));
    if setup.page_number {
        out.texts.push(heading(
            x0 + table_w * 0.75,
            table_w * 0.25,
            format!("page {} / {}", page.number, page.count),
            setup.text_mm,
            Align::Right,
            false,
        ));
    }
    let Some(section) = output.sections.get(page.section) else {
        return out;
    };
    let lines = setup.rows_per_page().max(1).div_ceil(COLUMNS);
    let (w, h) = (table_w / COLUMNS as f64, table_h / lines as f64);
    let rows = section
        .rows
        .iter()
        .skip(page.rows.start)
        .take(page.rows.len());
    for (i, row) in rows.enumerate() {
        // Down the first column, then the next, as an alphabetical list is read.
        let (x, y) = (x0 + (i / lines) as f64 * w, y0 + (i % lines) as f64 * h);
        let text = |at: usize| {
            row.cells
                .get(at)
                .map(|c| section.cell_text(c))
                .unwrap_or_default()
        };
        out.rows.push(RowBox {
            x,
            y,
            width: w,
            height: h,
            sources: row.sources.clone(),
        });
        let corners = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)];
        for k in 0..4 {
            out.lines.push(Line {
                from: corners[k],
                to: corners[(k + 1) % 4],
                heavy: false,
            });
        }
        let room = (PICTURE_MM.min(w * 0.35), h - 2.0 * PAD_MM);
        if let Some(symbol) = definition(&text(5)) {
            picture(&mut out, symbol, (x + PAD_MM, y + PAD_MM), room);
        }
        let left = x + room.0 + 2.0 * PAD_MM;
        let times = match text(3).as_str() {
            "1" => "once".to_owned(),
            n => format!("{n} times"),
        };
        let about = [
            (text(0), true),
            (text(2), false),
            (format!("{times}, page {}", text(4)), false),
        ];
        let line_h = ((h - 2.0 * PAD_MM) / about.len() as f64).min(setup.text_mm * 1.6);
        for (k, (text, bold)) in about.into_iter().enumerate() {
            out.texts.push(TextBox {
                x: left,
                y: y + PAD_MM + k as f64 * line_h,
                width: x + w - left - PAD_MM,
                height: line_h,
                text,
                text_mm: setup.text_mm.min(line_h * 0.8),
                align: Align::Left,
                bold,
            });
        }
    }
    out
}

/// The whole legend, sheet by sheet: the PDF of the report.
pub fn layouts(output: &ReportOutput, setup: &PageSetup) -> Vec<PageLayout> {
    paginate(output, setup)
        .iter()
        .map(|page| sheet(output, page, setup))
        .collect()
}

/// Draws `symbol` in the middle of `room` at `at`, at its size on the page or smaller to fit.
fn picture(out: &mut PageLayout, symbol: &Symbol, at: (f64, f64), room: (f64, f64)) {
    let (min, max) = symbol.bounds();
    let (w, h) = (max[0] - min[0], max[1] - min[1]);
    let scale = [room.0 / w, room.1 / h]
        .into_iter()
        .filter(|s| s.is_finite())
        .fold(1.0, f64::min);
    let place = |p: Point| {
        (
            at.0 + room.0 / 2.0 + (p[0] - (min[0] + max[0]) / 2.0) * scale,
            at.1 + room.1 / 2.0 + (p[1] - (min[1] + max[1]) / 2.0) * scale,
        )
    };
    let mut run = |points: &[Point], closed: bool, heavy: bool| {
        let ends = points
            .iter()
            .skip(1)
            .chain(points.first().filter(|_| closed));
        for (&from, &to) in points.iter().zip(ends) {
            out.lines.push(Line {
                from: place(from),
                to: place(to),
                heavy,
            });
        }
    };
    for graphic in &symbol.graphics {
        match graphic {
            Graphic::Line { from, to, .. } => run(&[*from, *to], false, false),
            Graphic::Polyline {
                points,
                closed,
                fill,
                ..
            } => run(points, *closed || *fill, *fill),
            Graphic::Rect { at, size, fill, .. } => {
                let (x, y) = (at[0] + size[0], at[1] + size[1]);
                run(&[*at, [x, at[1]], [x, y], [at[0], y]], true, *fill);
            }
            Graphic::Circle {
                center, r, fill, ..
            } => run(&round(*center, (*r, *r), 0.0, 360.0), true, *fill),
            Graphic::Ellipse {
                center,
                rx,
                ry,
                fill,
                ..
            } => run(&round(*center, (*rx, *ry), 0.0, 360.0), true, *fill),
            Graphic::Arc {
                center,
                r,
                start,
                end,
                ..
            } => run(&round(*center, (*r, *r), *start, *end), false, false),
            Graphic::Text { .. } => {}
        }
    }
    for graphic in &symbol.graphics {
        let Graphic::Text { at, text, size, .. } = graphic else {
            continue;
        };
        let (x, y) = place(*at);
        let height = size * scale;
        let width = (text.chars().count() as f64 + 1.0) * height;
        out.texts.push(TextBox {
            x: x - width / 2.0,
            y: y - height,
            width,
            height: 2.0 * height,
            text: text.clone(),
            text_mm: height,
            align: Align::Center,
            bold: false,
        });
    }
}

/// Points along an arc of an ellipse, from `start` to `end` degrees.
fn round(center: Point, r: (f64, f64), start: f64, end: f64) -> Vec<Point> {
    let steps = (((end - start).abs() / 15.0).ceil() as usize).clamp(2, 48);
    (0..=steps)
        .map(|i| {
            let a = (start + (end - start) * i as f64 / steps as f64).to_radians();
            [center[0] + r.0 * a.cos(), center[1] + r.1 * a.sin()]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_core::Document;
    use novo_tests::motor_starter;

    #[test]
    fn every_symbol_is_in_the_legend_once_with_its_pages() {
        let mut doc = Document::default();
        motor_starter(&mut doc).unwrap();
        let project = doc.project();
        let out = SymbolLegend.generate(project);
        let rows = out.sections[0].text_rows();
        let ids: std::collections::BTreeSet<_> =
            project.symbols().map(|s| s.symbol.0.clone()).collect();
        assert_eq!(rows.len(), ids.len());
        let count: usize = rows.iter().map(|r| r[3].parse::<usize>().unwrap()).sum();
        assert_eq!(count, project.symbols().count());
        assert!(rows.iter().all(|r| !r[4].is_empty()), "{rows:?}");
        assert!(rows.iter().any(|r| r[2].contains("60617")), "{rows:?}");
    }

    #[test]
    fn every_known_symbol_is_drawn_inside_its_card() {
        // Every symbol of the library on one legend, on paper of two shapes.
        let ids: Vec<&Symbol> = Library::shared(Pack::Iec).iter().collect();
        let mut section = Section::new("symbols", "", columns());
        for s in &ids {
            let cells = [&s.name, &s.description, &s.standard]
                .map(|t| Cell::text(t.clone()))
                .into_iter()
                .chain([Cell::from(1), Cell::text("1"), Cell::text(s.id.clone())])
                .collect();
            section.push(cells, Vec::new());
        }
        let output = ReportOutput {
            report: SymbolLegend::ID.into(),
            title: "Symbols used".into(),
            revision: 0,
            sections: vec![section],
        };
        for paper in [novo_core::PaperSize::A3, novo_core::PaperSize::A4] {
            let format = novo_core::PageFormat {
                size: paper,
                landscape: paper == novo_core::PaperSize::A3,
                ..Default::default()
            };
            let setup = PageSetup::for_format(format);
            let (x, y, w, h) = setup.table_area();
            let sheets = layouts(&output, &setup);
            let cards: usize = sheets.iter().map(|s| s.rows.len()).sum();
            assert_eq!(cards, ids.len());
            for sheet in &sheets {
                for card in &sheet.rows {
                    assert!(card.x + card.width <= x + w + 1e-6);
                    assert!(card.y + card.height <= y + h + 1e-6);
                }
                for l in &sheet.lines {
                    for p in [l.from, l.to] {
                        let inside = |c: &RowBox| {
                            p.0 >= c.x - 0.1
                                && p.0 <= c.x + c.width + 0.1
                                && p.1 >= c.y - 0.1
                                && p.1 <= c.y + c.height + 0.1
                        };
                        assert!(sheet.rows.iter().any(inside), "{p:?} is outside every card");
                    }
                }
            }
        }
    }
}
