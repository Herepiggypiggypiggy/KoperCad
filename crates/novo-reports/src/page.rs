//! Paging a report onto sheets and laying a sheet out as positioned text.
//!
//! The output is renderer-neutral: text boxes and lines in millimetres on
//! the sheet, origin at the top-left corner, y pointing down (the same
//! convention as schematic pages). The canvas (WS-03) and the PDF export
//! (WS-09) draw a [`PageLayout`] inside their usual page frame and title
//! block; this crate draws nothing itself. [`PageSetup`] says how much of
//! the sheet the frame and title block take, so set it from the frame they
//! draw.

use std::ops::Range;

use novo_core::{AnyId, PageFormat};

use crate::table::{Align, ReportOutput};

/// Margins of the usable area, in mm from the sheet edges.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Margins {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

/// How report pages are laid out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageSetup {
    pub format: PageFormat,
    /// The page frame: the binding edge on the left is wider.
    pub margins: Margins,
    /// Height kept free above the bottom margin for the title block.
    pub title_block_mm: f64,
    /// Height of the band with the report and section title.
    pub heading_mm: f64,
    /// Height of the repeated column header row.
    pub header_row_mm: f64,
    pub row_mm: f64,
    /// Character height of table text; headings are 1.4 times this.
    pub text_mm: f64,
    /// Space between a cell's border and its text.
    pub padding_mm: f64,
    /// Print `page n / count` on the right of the heading. A PDF that numbers
    /// the whole document in its footer turns this off.
    pub page_number: bool,
}

impl Default for PageSetup {
    /// A3 landscape, like the schematic pages.
    fn default() -> Self {
        PageSetup::for_format(PageFormat::default())
    }
}

impl PageSetup {
    /// Default layout on a given sheet, inside the page frame the canvas and
    /// PDF draw on every page (`novo_canvas::model`: frame line 10 mm in
    /// from each edge, title block 36 mm high in the bottom-right corner):
    /// 5 mm clear of the frame, and the table stops 4 mm above the title
    /// block.
    pub fn for_format(format: PageFormat) -> Self {
        PageSetup {
            format,
            margins: Margins {
                left: 15.0,
                top: 15.0,
                right: 15.0,
                bottom: 10.0,
            },
            title_block_mm: 40.0,
            heading_mm: 12.0,
            header_row_mm: 8.0,
            row_mm: 6.0,
            text_mm: 2.5,
            padding_mm: 1.5,
            page_number: true,
        }
    }

    /// The table area: `(x, y, width, height)` in mm, below the heading
    /// band and above the title block.
    pub fn table_area(&self) -> (f64, f64, f64, f64) {
        let (width, height) = self.format.size_mm();
        let m = self.margins;
        let x = m.left;
        let y = m.top + self.heading_mm;
        let w = (width - m.left - m.right).max(0.0);
        let h = (height - y - m.bottom - self.title_block_mm).max(0.0);
        (x, y, w, h)
    }

    /// Data rows that fit on one page below the header row (at least one).
    pub fn rows_per_page(&self) -> usize {
        let (_, _, _, h) = self.table_area();
        let rows = ((h - self.header_row_mm) / self.row_mm).floor();
        if rows.is_finite() && rows >= 1.0 {
            rows as usize
        } else {
            1
        }
    }
}

/// One sheet of a paged report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportPage {
    /// 1-based page number within the report.
    pub number: usize,
    /// Pages of the whole report.
    pub count: usize,
    /// Index into [`ReportOutput::sections`].
    pub section: usize,
    /// The section's rows on this page.
    pub rows: Range<usize>,
    /// Whether the section started on an earlier page.
    pub continued: bool,
    /// Further whole sections on this page, below the first, by index: short sections that may
    /// [flow](crate::Section::flow) share a page.
    pub also: Vec<usize>,
}

/// Space between two sections that share a page, mm.
const SECTION_GAP_MM: f64 = 8.0;

/// Splits a report into pages: every section starts on a new page, except a
/// [flowing](crate::Section::flow) one that fits whole below the previous
/// section. The column header repeats on every page. A section without
/// rows and title (the parts table of a project without parts) gets a page only when no section
/// has rows, as its header alone says nothing. Pure and cheap (no text measuring).
pub fn paginate(report: &ReportOutput, setup: &PageSetup) -> Vec<ReportPage> {
    let per_page = setup.rows_per_page();
    let table_mm = |rows: usize| setup.header_row_mm + rows as f64 * setup.row_mm;
    let (_, _, _, height) = setup.table_area();
    let any_rows = report.sections.iter().any(|s| !s.rows.is_empty());
    let mut pages: Vec<ReportPage> = Vec::new();
    // What the last page holds so far, mm.
    let mut used = 0.0;
    for (section, s) in report.sections.iter().enumerate() {
        if any_rows && s.rows.is_empty() && s.title.is_empty() {
            continue;
        }
        let below = SECTION_GAP_MM + setup.heading_mm + table_mm(s.rows.len());
        if s.flow
            && let Some(page) = pages.last_mut()
            && used + below <= height + 1e-6
        {
            page.also.push(section);
            used += below;
            continue;
        }
        let mut start = 0;
        loop {
            let mut end = (start + per_page).min(s.rows.len());
            // Pull the page break up so a kept tail (sign-off rows) never stands alone.
            let left = s.rows.len() - end;
            if left > 0 && left < s.keep_tail && end - start > s.keep_tail - left {
                end -= s.keep_tail - left;
            }
            pages.push(ReportPage {
                number: pages.len() + 1,
                count: 0,
                section,
                rows: start..end,
                continued: start > 0,
                also: Vec::new(),
            });
            used = table_mm(end - start);
            start = end;
            if start >= s.rows.len() {
                break;
            }
        }
    }
    if pages.is_empty() {
        pages.push(ReportPage {
            number: 1,
            count: 0,
            section: 0,
            rows: 0..0,
            continued: false,
            also: Vec::new(),
        });
    }
    let count = pages.len();
    for page in &mut pages {
        page.count = count;
    }
    pages
}

impl ReportPage {
    /// What the page shows, for a contents list or a bookmark: the title of its section, or the
    /// first and last of the sections that share it (`Overview, =A1-W1 to =A1-W9`).
    pub fn shows(&self, report: &ReportOutput) -> String {
        let section = |i: usize| report.sections.get(i);
        let Some(first) = section(self.section) else {
            return String::new();
        };
        let name = |s: &crate::Section| {
            if s.key.is_empty() {
                s.title.clone()
            } else {
                s.key.clone()
            }
        };
        match self.also.as_slice() {
            [] => first.title.clone(),
            also => {
                let last = also.last().and_then(|&i| section(i)).map(name);
                let last = last.unwrap_or_default();
                if self.section == 0 && !first.flow {
                    let next = section(also[0]).map(name).unwrap_or_default();
                    if next == last {
                        format!("{}, {last}", first.title)
                    } else {
                        format!("{}, {next} to {last}", first.title)
                    }
                } else {
                    format!("{} to {last}", name(first))
                }
            }
        }
    }
}

/// A text box on a laid-out page.
#[derive(Debug, Clone, PartialEq)]
pub struct TextBox {
    /// Top-left corner of the box, mm.
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub text: String,
    /// Character height, mm.
    pub text_mm: f64,
    /// Horizontal alignment inside the box; vertically the text is centred.
    /// Text wider than the box is clipped to it by the renderer.
    pub align: Align,
    pub bold: bool,
}

/// A straight line on a laid-out page (table rules).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    pub from: (f64, f64),
    pub to: (f64, f64),
    /// Thick for the outline and header rule, thin between rows.
    pub heavy: bool,
}

/// A table row's area on a laid-out page and the model objects it describes, so a renderer can
/// make the row clickable (the contents page of a PDF links each row to its page).
#[derive(Debug, Clone, PartialEq)]
pub struct RowBox {
    /// Top-left corner of the row, mm.
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// What the row describes (the report row's sources); empty for a row that describes nothing.
    pub sources: Vec<AnyId>,
}

/// A report page as positioned text and rules, ready to draw.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PageLayout {
    /// Sheet size, mm.
    pub width: f64,
    pub height: f64,
    pub texts: Vec<TextBox>,
    pub lines: Vec<Line>,
    /// The table rows of the page, in order (empty for a layout that is not a table).
    pub rows: Vec<RowBox>,
}

impl PageLayout {
    /// The lowest y of any rule or text box, mm (0 for an empty page).
    pub fn bottom(&self) -> f64 {
        let lines = self.lines.iter().flat_map(|l| [l.from.1, l.to.1]);
        let texts = self.texts.iter().map(|t| t.y + t.height);
        lines.chain(texts).fold(0.0, f64::max)
    }
}

/// Average width of a character as a fraction of the text height, set a bit
/// high (capitals, digits and bold are wider than the average) so an estimate
/// errs on the side of room.
pub(crate) const CHAR_EM: f64 = 0.6;

/// The same for a bold column header, which the renderers draw wider than
/// the estimate above ("Route length mm" was cut to "Route length..." at 0.6).
const HEADER_EM: f64 = 0.72;

/// Column widths in mm that add up to `table_w`. Each column starts from its
/// declared share ([`Column::width`](crate::Column::width)); a column whose
/// text (header or any row of the page) is narrower than that share gives the
/// difference to the columns whose text is wider, in proportion to what they
/// lack, so no cell is cut while the page has room. What is left after every
/// column has its text goes by the declared shares. A table too wide for the
/// page still lets the narrow columns keep their text and cuts the wide ones.
fn shared_widths(
    section: &crate::Section,
    page: &ReportPage,
    setup: &PageSetup,
    table_w: f64,
) -> Vec<f64> {
    let n = section.columns.len();
    if n == 0 {
        return Vec::new();
    }
    let total: f64 = section.columns.iter().map(|c| c.width.max(0.0)).sum();
    let declared: Vec<f64> = section
        .columns
        .iter()
        .map(|c| {
            let share = if total > 0.0 {
                c.width.max(0.0) / total
            } else {
                1.0 / n as f64
            };
            share * table_w
        })
        .collect();
    let line_chars = |text: &str| text.lines().next().map_or(0, |l| l.chars().count());
    let needed: Vec<f64> = section
        .columns
        .iter()
        .enumerate()
        .map(|(i, column)| {
            let rows = section.rows[page.rows.clone()].iter().map(|row| {
                row.cells
                    .get(i)
                    .map_or(0, |c| line_chars(&section.cell_text(c)))
            });
            let chars = rows.chain([line_chars(&column.header)]).max().unwrap_or(0);
            chars as f64 * setup.text_mm * CHAR_EM + 2.0 * setup.padding_mm
        })
        .collect();
    // Water filling: a column whose text needs no more than its share takes
    // just that; the others split what is left by their declared shares, and
    // the check repeats because their shares grew.
    let mut widths = vec![0.0; n];
    let mut active: Vec<usize> = (0..n).collect();
    let mut room = table_w;
    loop {
        let weight: f64 = active.iter().map(|&i| declared[i]).sum();
        if weight <= 0.0 {
            break;
        }
        let scale = room / weight;
        let (done, rest): (Vec<usize>, Vec<usize>) = active
            .iter()
            .partition(|&&i| needed[i] <= declared[i] * scale);
        if done.is_empty() {
            for &i in &rest {
                widths[i] = declared[i] * scale;
            }
            return widths;
        }
        for &i in &done {
            widths[i] = needed[i];
            room -= needed[i];
        }
        active = rest;
        if active.is_empty() {
            break;
        }
    }
    // Every column has its text: what is left goes by the declared shares.
    if room > 1e-9 {
        for (w, d) in widths.iter_mut().zip(&declared) {
            *w += room * d / table_w;
        }
    }
    widths
}

/// [`shared_widths`], then every column header made whole: a column whose
/// header would be cut off takes the width from columns that have more than
/// their own text needs (the Option column made the wire list's "Route length
/// mm" disappear that way). When there is not enough slack, the shares stay.
fn column_widths(
    section: &crate::Section,
    page: &ReportPage,
    setup: &PageSetup,
    table_w: f64,
) -> Vec<f64> {
    let mut widths = shared_widths(section, page, setup, table_w);
    let width_of = |text: &str, em: f64| {
        let chars = text.lines().next().map_or(0, |l| l.chars().count());
        chars as f64 * setup.text_mm * em + 2.0 * setup.padding_mm
    };
    // What each column needs to keep its header and its rows whole.
    let floor: Vec<f64> = section
        .columns
        .iter()
        .enumerate()
        .map(|(i, column)| {
            let rows = section.rows[page.rows.clone()].iter().map(|row| {
                row.cells
                    .get(i)
                    .map_or(0.0, |c| width_of(&section.cell_text(c), CHAR_EM))
            });
            rows.fold(width_of(&column.header, HEADER_EM), f64::max)
        })
        .collect();
    let deficit: f64 = widths
        .iter()
        .zip(&floor)
        .map(|(w, f)| (*f - w).max(0.0))
        .sum();
    let slack: f64 = widths
        .iter()
        .zip(&floor)
        .map(|(w, f)| (w - f).max(0.0))
        .sum();
    if deficit <= 1e-9 || slack < deficit {
        return widths;
    }
    let give = deficit / slack;
    for (w, f) in widths.iter_mut().zip(&floor) {
        if *w < *f {
            *w = *f;
        } else {
            *w -= (*w - f) * give;
        }
    }
    widths
}

/// Lays out one page of a report: a heading (`Bill of materials · Devices
/// without parts`, `continued` on follow-on pages, `page n / count` on the
/// right), the column header row and the page's rows, each cell a
/// [`TextBox`] inside a ruled grid. Column widths split the table width in
/// proportion to [`Column::width`](crate::Column::width).
pub fn layout_page(report: &ReportOutput, page: &ReportPage, setup: &PageSetup) -> PageLayout {
    let mut layout = layout_section(report, page, setup);
    let own = PageSetup {
        page_number: false,
        ..*setup
    };
    for &section in &page.also {
        let rows = report.sections.get(section).map_or(0, |s| s.rows.len());
        let part = ReportPage {
            section,
            rows: 0..rows,
            continued: false,
            also: Vec::new(),
            ..page.clone()
        };
        let dy = layout.bottom() + SECTION_GAP_MM - setup.margins.top;
        let part = layout_section(report, &part, &own);
        layout
            .texts
            .extend(part.texts.into_iter().map(|t| TextBox { y: t.y + dy, ..t }));
        layout.lines.extend(part.lines.into_iter().map(|l| Line {
            from: (l.from.0, l.from.1 + dy),
            to: (l.to.0, l.to.1 + dy),
            ..l
        }));
        layout
            .rows
            .extend(part.rows.into_iter().map(|r| RowBox { y: r.y + dy, ..r }));
    }
    layout
}

/// The first section of a page; see [`layout_page`].
fn layout_section(report: &ReportOutput, page: &ReportPage, setup: &PageSetup) -> PageLayout {
    let (width, height) = setup.format.size_mm();
    let mut layout = PageLayout {
        width,
        height,
        ..PageLayout::default()
    };
    let (x0, y0, table_w, _) = setup.table_area();
    let heading_text = setup.text_mm * 1.4;
    let heading_y = setup.margins.top;

    // A report with no sections (no strips, no cables) still prints its
    // heading on one page.
    let section = report.sections.get(page.section);
    let mut heading = report.title.clone();
    if let Some(title) = section.map(|s| &s.title).filter(|t| !t.is_empty()) {
        heading.push_str(" · ");
        heading.push_str(title);
    }
    if page.continued {
        heading.push_str(" (continued)");
    }
    let heading_w = table_w * 0.75;
    let heading_em = |text: &str| text.chars().count() as f64 * heading_text * HEADER_EM;
    if heading_em(&heading) <= heading_w || !heading.contains(' ') {
        layout.texts.push(TextBox {
            x: x0,
            y: heading_y,
            width: heading_w,
            height: setup.heading_mm,
            text: heading,
            text_mm: heading_text,
            align: Align::Left,
            bold: true,
        });
    } else {
        // A heading too long for its box (A4 portrait) is set on two lines, split at the space
        // nearest the middle, and made smaller if a line is still too wide, never cut off.
        let mid = heading.chars().count() / 2;
        let split = heading
            .char_indices()
            .filter(|(_, c)| *c == ' ')
            .min_by_key(|(at, _)| heading[..*at].chars().count().abs_diff(mid))
            .map_or(0, |(at, _)| at);
        let halves = [heading[..split].trim(), heading[split..].trim()];
        let size = halves
            .iter()
            .map(|h| heading_em(h))
            .fold(0.0, f64::max)
            .max(1e-9);
        let size = (heading_text * (heading_w / size).min(1.0)).max(heading_text * 0.5);
        for (k, line) in halves.into_iter().enumerate() {
            layout.texts.push(TextBox {
                x: x0,
                y: heading_y + setup.heading_mm / 2.0 * k as f64,
                width: heading_w,
                height: setup.heading_mm / 2.0,
                text: line.to_owned(),
                text_mm: size,
                align: Align::Left,
                bold: true,
            });
        }
    }
    if setup.page_number {
        layout.texts.push(TextBox {
            x: x0 + table_w * 0.75,
            y: heading_y,
            width: table_w * 0.25,
            height: setup.heading_mm,
            text: format!("page {} / {}", page.number, page.count),
            text_mm: setup.text_mm,
            align: Align::Right,
            bold: false,
        });
    }

    let Some(section) = section else {
        return layout;
    };

    // Column edges: the declared widths are shares, then content that does
    // not fit its share borrows from columns wider than they need.
    let widths = column_widths(section, page, setup, table_w);
    let mut edges = vec![x0];
    for w in &widths {
        edges.push(edges.last().copied().unwrap_or(x0) + w);
    }

    let pad = setup.padding_mm;
    let cell = |x0: f64, x1: f64, y: f64, h: f64, text: String, align, bold| TextBox {
        x: x0 + pad,
        y,
        width: (x1 - x0 - 2.0 * pad).max(0.0),
        height: h,
        text,
        text_mm: setup.text_mm,
        align,
        bold,
    };
    for (i, column) in section.columns.iter().enumerate() {
        let room = (edges[i + 1] - edges[i] - 2.0 * pad).max(0.0);
        let one_line = |text: &str| text.chars().count() as f64 * setup.text_mm * HEADER_EM;
        if one_line(&column.header) <= room || !column.header.contains(' ') {
            let mut b = cell(
                edges[i],
                edges[i + 1],
                y0,
                setup.header_row_mm,
                column.header.clone(),
                column.align,
                true,
            );
            // One word wider than its column is made smaller, not cut off.
            let need = one_line(&column.header);
            if need > room && room > 0.0 {
                b.text_mm = (setup.text_mm * room / need).max(setup.text_mm * 0.6);
            }
            layout.texts.push(b);
            continue;
        }
        // A header too wide for a narrow column (A4 portrait) is set on two lines, split at
        // the space nearest the middle, instead of being cut off with an ellipsis.
        let mid = column.header.chars().count() / 2;
        let split = column
            .header
            .char_indices()
            .filter(|(_, c)| *c == ' ')
            .min_by_key(|(at, _)| column.header[..*at].chars().count().abs_diff(mid))
            .map_or(0, |(at, _)| at);
        let (first, second) = (column.header[..split].trim(), column.header[split..].trim());
        let half = setup.header_row_mm / 2.0;
        for (k, line) in [first, second].into_iter().enumerate() {
            let mut b = cell(
                edges[i],
                edges[i + 1],
                y0 + half * k as f64,
                half,
                line.to_owned(),
                column.align,
                true,
            );
            // A line that is still wider than the column is made smaller, not cut.
            let need = one_line(line);
            if need > room && room > 0.0 {
                b.text_mm = (setup.text_mm * room / need).max(setup.text_mm * 0.6);
            }
            layout.texts.push(b);
        }
    }
    let mut y = y0 + setup.header_row_mm;
    let mut rules = vec![(y0, true), (y, true)];
    let table_right = edges.last().copied().unwrap_or(x0);
    for row in &section.rows[page.rows.clone()] {
        if !row.sources.is_empty() {
            layout.rows.push(RowBox {
                x: x0,
                y,
                width: table_right - x0,
                height: setup.row_mm,
                sources: row.sources.clone(),
            });
        }
        for (i, column) in section.columns.iter().enumerate() {
            let text = row
                .cells
                .get(i)
                .map(|c| section.cell_text(c))
                .unwrap_or_default();
            if !text.is_empty() {
                layout.texts.push(cell(
                    edges[i],
                    edges[i + 1],
                    y,
                    setup.row_mm,
                    text,
                    column.align,
                    false,
                ));
            }
        }
        y += setup.row_mm;
        rules.push((y, false));
    }
    if let Some(last) = rules.last_mut() {
        last.1 = true;
    }
    let x1 = edges.last().copied().unwrap_or(x0);
    for (ry, heavy) in rules {
        layout.lines.push(Line {
            from: (x0, ry),
            to: (x1, ry),
            heavy,
        });
    }
    for (i, &ex) in edges.iter().enumerate() {
        layout.lines.push(Line {
            from: (ex, y0),
            to: (ex, y),
            heavy: i == 0 || i == edges.len() - 1,
        });
    }
    layout
}

#[cfg(test)]
mod header_tests {
    use super::*;
    use crate::table::{Cell, Column, Row, Section};

    /// A column added to a full table (the Option column on the wire list)
    /// must not push another column's header out of its cell.
    #[test]
    fn every_header_keeps_its_width_when_another_column_is_added() {
        let columns = vec![
            Column::new("a", "Wire no.", 15.0),
            Column::new("option", "Option", 22.0),
            Column::new("from", "From", 35.0),
            Column::new("to", "To", 35.0),
            Column::new("p", "Potential", 15.0),
            Column::new("c", "Colour", 12.0),
            Column::new("mm", "mm²", 10.0).right(),
            Column::new("cable", "Cable", 25.0),
            Column::new("loc", "Location", 15.0),
            Column::new("len", "Route length mm", 14.0).right(),
            Column::new("basis", "Length basis", 12.0),
        ];
        let mut section = Section::new("wires", "", columns);
        for _ in 0..5 {
            let cells = [
                "2",
                "Cooling fan",
                "=A1+CAB-F1:2",
                "=A1+CAB-K1:1",
                "L1",
                "",
                "1.5",
                "=A1-W1 GNYE",
                "=A1+CAB/1.1",
                "200",
                "routed, no depth",
            ];
            section
                .rows
                .push(Row::new(cells.map(Cell::text).to_vec(), Vec::new()));
        }
        let output = ReportOutput {
            report: "wires".into(),
            title: "Wire list".into(),
            revision: 0,
            sections: vec![section],
        };
        let setup = PageSetup::for_format(PageFormat::default());
        let pages = paginate(&output, &setup);
        let layout = layout_page(&output, &pages[0], &setup);
        let header = layout
            .texts
            .iter()
            .find(|t| t.text == "Route length mm")
            .expect("the header is on the page");
        let needed = "Route length mm".chars().count() as f64 * setup.text_mm * CHAR_EM
            + 2.0 * setup.padding_mm;
        assert!(
            header.width + 2.0 * setup.padding_mm >= needed - 1e-6,
            "{} wide, needs {needed}",
            header.width
        );
    }

    /// On a narrow page (A4 portrait) a header that does not fit its column is set on two
    /// lines, not cut off: every header is on the page in full, each line inside its column.
    #[test]
    fn headers_too_wide_for_a_narrow_page_are_set_on_two_lines() {
        let heads = [
            "Wire no.",
            "From",
            "To",
            "Potential",
            "Colour",
            "mm²",
            "Cable",
            "Location",
            "Route length mm",
            "Length basis",
            "Torque",
        ];
        let columns: Vec<Column> = heads.iter().map(|h| Column::new(h, h, 14.0)).collect();
        let mut section = Section::new("wires", "", columns);
        section.rows.push(Row::new(
            heads.iter().map(|_| Cell::text("=A1+CAB-F1:2")).collect(),
            Vec::new(),
        ));
        let output = ReportOutput {
            report: "wires".into(),
            title: "Wire list".into(),
            revision: 0,
            sections: vec![section],
        };
        let portrait = novo_core::PageFormat {
            size: novo_core::PaperSize::A4,
            landscape: false,
            columns: 10,
        };
        let setup = PageSetup::for_format(portrait);
        let pages = paginate(&output, &setup);
        let layout = layout_page(&output, &pages[0], &setup);
        let header_y = setup.table_area().1;
        let in_header: Vec<&TextBox> = layout
            .texts
            .iter()
            .filter(|t| t.y >= header_y - 1e-9 && t.y < header_y + setup.header_row_mm)
            .collect();
        for head in heads {
            let words: Vec<&str> = head.split(' ').collect();
            let whole = in_header.iter().any(|t| t.text == head);
            let lines: Vec<&&TextBox> = in_header
                .iter()
                .filter(|t| words.iter().any(|w| t.text.split(' ').any(|x| x == *w)))
                .collect();
            assert!(
                whole || lines.len() >= 2 || words.len() == 1,
                "{head} is cut: {in_header:?}"
            );
        }
        // No header line is wider than its column at the size it is drawn.
        for t in &in_header {
            let need = t.text.chars().count() as f64 * t.text_mm * HEADER_EM;
            assert!(
                need <= t.width + 1e-6,
                "{} needs {need} mm in {}",
                t.text,
                t.width
            );
        }
        // Two-line headers keep both lines inside the 8 mm header row.
        assert!(
            in_header
                .iter()
                .all(|t| t.y + t.height <= header_y + setup.header_row_mm + 1e-9)
        );
        assert!(
            in_header
                .iter()
                .any(|t| t.text == "Route" || t.text == "length"),
            "Route length mm is split: {in_header:?}"
        );
    }
}
