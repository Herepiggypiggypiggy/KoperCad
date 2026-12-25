//! A report as a stand-alone PDF: ruled tables on plain pages, without the
//! schematic frame and title block. Used for documents that leave the
//! project, such as the commissioning report with its sign-off block.
//!
//! Pages come from [`novo_reports::paginate`] and [`novo_reports::layout_page`],
//! the same layout the generated pages use, so a report reads the same on
//! paper as in the app. Each page has a footer with the document title and
//! the page number of the whole document; every section gets a bookmark.

use std::collections::BTreeMap;

use novo_canvas::{Anchor, Color, Label, Primitive, Shape, Stroke, Vec2};
use novo_core::{PageFormat, PaperSize};
use novo_reports::{
    Align, CsvOptions, ExportError, PageLayout, PageSetup, ReportOutput, ReportPage,
    i18n::Translator, i18n::translate_layout, i18n::translate_output, layout_page, paginate,
    to_csv, xlsx_bytes,
};
use pdf_writer::types::PageMode;
use pdf_writer::{Finish, Name, Pdf, Rect, Ref, TextStr};

use crate::draw::{self, PT_PER_MM};
use crate::{font, inter};

/// How to write a report PDF.
#[derive(Clone, Debug, PartialEq)]
pub struct ReportPdfOptions {
    /// Document title: the PDF's title and the left side of every footer.
    pub title: String,
    /// Printed on the right of every footer (a date, a revision); may be
    /// empty. Nothing is read from the clock, so output is reproducible.
    pub footer_right: String,
    /// Paper. A4 landscape by default, which fits the wide check tables.
    pub format: PageFormat,
    /// Row height in mm for sections that need room to write in, by section
    /// key. The sign-off block gets tall rows so it can be signed by hand.
    pub row_mm: BTreeMap<String, f64>,
    /// The language of the report text: titles, headers, fixed section
    /// titles and the pager words. English prints the text as generated.
    pub language: Translator,
}

impl Default for ReportPdfOptions {
    fn default() -> Self {
        Self {
            title: String::new(),
            footer_right: String::new(),
            format: PageFormat {
                size: PaperSize::A4,
                landscape: true,
                ..PageFormat::default()
            },
            row_mm: BTreeMap::from([("signoff".to_owned(), 16.0)]),
            language: Translator::english(),
        }
    }
}

/// Height kept free under the table for the footer.
const FOOTER_MM: f64 = 12.0;

fn setup_for(options: &ReportPdfOptions, section_key: &str) -> PageSetup {
    let mut setup = PageSetup::for_format(options.format);
    setup.title_block_mm = FOOTER_MM;
    setup.margins.left = 15.0;
    setup.margins.bottom = 8.0;
    // The footer numbers the whole document.
    setup.page_number = false;
    if let Some(row) = options.row_mm.get(section_key) {
        setup.row_mm = *row;
    }
    setup
}

/// Width of a line in mm at `size`.
fn width_mm(text: &str, size: f32, bold: bool) -> f32 {
    if font::is_winansi(text) {
        let bytes = font::encode(text);
        size * if bold {
            font::bold_text_width(&bytes)
        } else {
            font::text_width(&bytes)
        }
    } else {
        // Outside WinAnsi the line is set in Inter or a pack font; estimate
        // generously, a CJK character being as wide as it is tall.
        let em: f32 = text
            .chars()
            .map(|c| if (c as u32) >= 0x2E80 { 1.0 } else { 0.62 })
            .sum();
        size * em
    }
}

/// Line pitch of wrapped cell text, as a multiple of the text height.
const LINE_PITCH: f32 = 1.15;

/// `text` cut with an ellipsis to fit `width` mm.
fn fit(text: &str, width: f32, size: f32, bold: bool) -> String {
    let line = text.lines().next().unwrap_or_default();
    if width_mm(line, size, bold) <= width {
        return line.to_owned();
    }
    let mut chars: Vec<char> = line.chars().collect();
    while !chars.is_empty() {
        chars.pop();
        let cut: String = chars.iter().collect::<String>() + "...";
        if width_mm(&cut, size, bold) <= width {
            return cut;
        }
    }
    String::new()
}

/// `text` broken at spaces into at most `max_lines` lines that fit `width`
/// mm; the last line is cut with an ellipsis only when the text still does
/// not fit (a single word wider than the cell, or too many lines).
fn wrap_to_fit(text: &str, width: f32, size: f32, bold: bool, max_lines: usize) -> Vec<String> {
    let text = text.lines().next().unwrap_or_default();
    if width_mm(text, size, bold) <= width || max_lines < 2 {
        return vec![fit(text, width, size, bold)];
    }
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        if let Some(line) = lines.last_mut() {
            let joined = format!("{line} {word}");
            if width_mm(&joined, size, bold) <= width {
                *line = joined;
                continue;
            }
        }
        lines.push(word.to_owned());
    }
    if lines.len() > max_lines {
        let rest = lines.split_off(max_lines - 1).join(" ");
        lines.push(rest);
    }
    lines.iter().map(|l| fit(l, width, size, bold)).collect()
}

fn draw_layout(w: &mut draw::PageWriter, layout: &PageLayout) {
    for t in &layout.texts {
        if t.text == novo_reports::TICK_BOX {
            // The base fonts have no ballot box: draw a square to tick.
            let side = (t.height * 0.6).min(t.width * 0.8).min(4.0) as f32;
            let (cx, cy) = ((t.x + t.width / 2.0) as f32, (t.y + t.height / 2.0) as f32);
            w.primitive(&Primitive::stroked(
                Shape::Rect {
                    min: Vec2::new(cx - side / 2.0, cy - side / 2.0),
                    max: Vec2::new(cx + side / 2.0, cy + side / 2.0),
                },
                Stroke::world(0.25, Color::BLACK),
            ));
            continue;
        }
        let size = t.text_mm as f32;
        // A cell too narrow for its text runs onto a second line when the
        // box is tall enough, so a printed header or sentence is not cut.
        let pitch = size * LINE_PITCH;
        let max_lines = ((t.height as f32 / pitch).floor() as usize).max(1);
        let lines = wrap_to_fit(&t.text, t.width as f32, size, t.bold, max_lines);
        let (x, anchor) = match t.align {
            Align::Left => (t.x, Anchor::CenterLeft),
            Align::Center => (t.x + t.width / 2.0, Anchor::Center),
            Align::Right => (t.x + t.width, Anchor::CenterRight),
        };
        let top = t.y as f32 + (t.height as f32 - pitch * lines.len() as f32) / 2.0;
        for (n, text) in lines.into_iter().enumerate() {
            if text.is_empty() {
                continue;
            }
            let y = top + pitch * (n as f32 + 0.5);
            let mut label = Label::new(Vec2::new(x as f32, y), text, size);
            label.anchor = anchor;
            label.bold = t.bold;
            w.label(&label);
        }
    }
    for l in &layout.lines {
        let width = if l.heavy { 0.35 } else { 0.15 };
        w.primitive(&Primitive::stroked(
            Shape::Line {
                a: Vec2::new(l.from.0 as f32, l.from.1 as f32),
                b: Vec2::new(l.to.0 as f32, l.to.1 as f32),
            },
            Stroke::world(width, Color::BLACK),
        ));
    }
}

/// One sheet to write: its layout, its bookmarks (a sheet shared by flowing
/// sections has several), its height in mm.
struct Sheet {
    layout: PageLayout,
    bookmarks: Vec<String>,
    height: f32,
    /// The report (its place in the list) the sheet belongs to, and where its
    /// content ends (mm).
    report: usize,
    bottom: f64,
}

/// The bookmark and heading name of a section: report, then section title.
fn section_title(report: &ReportOutput, section: &novo_reports::Section) -> String {
    if section.title.is_empty() {
        report.title.clone()
    } else {
        format!("{} · {}", report.title, section.title)
    }
}

/// Space between a section and the one flowing on under it, in mm.
const FLOW_GAP_MM: f64 = 8.0;
/// Fewest rows that make it worth starting a flowing section on a sheet.
const FLOW_MIN_ROWS: f64 = 3.0;

/// The footer line of a report PDF: document title on the left, `right` and
/// the page number on the right.
struct Footer<'a> {
    title: &'a str,
    right: &'a str,
    /// The page counter is printed in this language (`page {page} / {pages}`).
    language: &'a Translator,
}

/// Writes reports as one PDF, each section starting on a new page, with a
/// footer and a bookmark per section. An empty list gives one blank page,
/// so the result always opens in a reader. Output is deterministic.
pub fn export_report_pdf(reports: &[&ReportOutput], options: &ReportPdfOptions) -> Vec<u8> {
    let sheets = build_sheets(reports, options);
    let footer = Footer {
        title: &options.title,
        right: &options.footer_right,
        language: &options.language,
    };
    write_sheets(sheets, options.format, &options.title, Some(&footer))
}

/// Where every section of `reports` starts in the PDF
/// [`export_report_pdf`] writes with the same `options`: the section's
/// bookmark title and its 1-based page number, in order. A section that
/// flows under the previous one reports that page. This is what a contents
/// page prints, so it can never disagree with the bookmarks.
pub fn report_outline(
    reports: &[&ReportOutput],
    options: &ReportPdfOptions,
) -> Vec<(String, usize)> {
    build_sheets(reports, options)
        .iter()
        .enumerate()
        .flat_map(|(n, sheet)| sheet.bookmarks.iter().map(move |b| (b.clone(), n + 1)))
        .collect()
}

fn build_sheets(reports: &[&ReportOutput], options: &ReportPdfOptions) -> Vec<Sheet> {
    let mut sheets: Vec<Sheet> = Vec::new();
    let translated: Vec<ReportOutput> = reports
        .iter()
        .map(|r| translate_output(r, &options.language))
        .collect();
    for (report_no, report) in translated.iter().enumerate() {
        // Paging is per section: rows per page depends on the section's
        // row height.
        for section in &report.sections {
            let setup = setup_for(options, &section.key);
            // Not `..report.clone()`: that copies every section's rows for
            // each section, which is quadratic in the sections of a report
            // (a 600-page project has hundreds of cable and strip sections).
            let single = ReportOutput {
                report: report.report.clone(),
                title: report.title.clone(),
                revision: report.revision,
                sections: vec![section.clone()],
            };
            let mut pages = paginate(&single, &setup);
            // A flowing section starts under the previous one when a few
            // rows fit there; the rest follows on its own pages.
            let mut flowed = false;
            if section.flow
                && let Some(prev) = sheets.last_mut()
                && prev.report == report_no
            {
                let room = setup.format.size_mm().1
                    - setup.margins.bottom
                    - setup.title_block_mm
                    - prev.bottom
                    - FLOW_GAP_MM
                    - setup.heading_mm
                    - setup.header_row_mm;
                let fit_rows = (room / setup.row_mm).floor();
                if fit_rows >= FLOW_MIN_ROWS && !section.rows.is_empty() {
                    let k = (fit_rows as usize).min(section.rows.len());
                    let first = ReportPage {
                        number: 1,
                        count: 1,
                        section: 0,
                        rows: 0..k,
                        continued: false,
                        also: Vec::new(),
                    };
                    let layout = layout_page(&single, &first, &setup);
                    let layout = translate_layout(&layout, &options.language);
                    let dy = prev.bottom + FLOW_GAP_MM - setup.margins.top;
                    for t in layout.texts {
                        prev.layout
                            .texts
                            .push(novo_reports::TextBox { y: t.y + dy, ..t });
                    }
                    for l in layout.lines {
                        prev.layout.lines.push(novo_reports::Line {
                            from: (l.from.0, l.from.1 + dy),
                            to: (l.to.0, l.to.1 + dy),
                            ..l
                        });
                    }
                    prev.bottom = prev.layout.bottom();
                    prev.bookmarks.push(section_title(report, section));
                    let per_page = setup.rows_per_page();
                    pages.clear();
                    let mut start = k;
                    while start < section.rows.len() {
                        let end = (start + per_page).min(section.rows.len());
                        pages.push(ReportPage {
                            number: pages.len() + 1,
                            count: 0,
                            section: 0,
                            rows: start..end,
                            continued: true,
                            also: Vec::new(),
                        });
                        start = end;
                    }
                    let count = pages.len();
                    for page in &mut pages {
                        page.count = count;
                    }
                    flowed = true;
                }
            }
            for (n, page) in pages.iter().enumerate() {
                let layout = layout_page(&single, page, &setup);
                let layout = translate_layout(&layout, &options.language);
                let layout_bottom = layout.bottom();
                sheets.push(Sheet {
                    height: layout.height as f32,
                    layout,
                    bookmarks: if n == 0 && !flowed {
                        vec![section_title(report, section)]
                    } else {
                        Vec::new()
                    },
                    report: report_no,
                    bottom: layout_bottom,
                });
            }
        }
    }
    sheets
}

/// Writes pages laid out by the documentation designer
/// (`novo_reports::designer::render`) as one PDF. The template draws its own
/// frame and title block, so there is no footer; `bookmarks` name pages
/// (0-based index, title). Output is deterministic.
pub fn export_layouts_pdf(
    layouts: &[PageLayout],
    title: &str,
    bookmarks: &[(usize, String)],
) -> Vec<u8> {
    let sheets = layouts
        .iter()
        .enumerate()
        .map(|(i, layout)| Sheet {
            height: layout.height as f32,
            layout: layout.clone(),
            bookmarks: bookmarks
                .iter()
                .filter(|(p, _)| *p == i)
                .map(|(_, t)| t.clone())
                .collect(),
            report: 0,
            bottom: layout.bottom(),
        })
        .collect();
    let format = layouts
        .first()
        .map_or_else(PageFormat::default, |l| PageFormat {
            size: PaperSize::A4,
            landscape: l.width > l.height,
            ..PageFormat::default()
        });
    write_sheets(sheets, format, title, None)
}

/// Writes laid-out sheets as one PDF with the shared page machinery: fonts,
/// bookmarks, deterministic output.
fn write_sheets(
    sheets: Vec<Sheet>,
    format: PageFormat,
    title: &str,
    footer: Option<&Footer<'_>>,
) -> Vec<u8> {
    let blank = format.size_mm();
    let count = sheets.len();

    let mut next = 1;
    let mut alloc = || {
        let r = Ref::new(next);
        next += 1;
        r
    };
    let catalog_id = alloc();
    let tree_id = alloc();
    let font_id = alloc();
    let info_id = alloc();
    let outline_id = alloc();
    let ids: Vec<(Ref, Ref)> = (0..count.max(1)).map(|_| (alloc(), alloc())).collect();

    let mut pdf = Pdf::new();
    let mut catalog = pdf.catalog(catalog_id);
    catalog.pages(tree_id);
    let has_marks = sheets.iter().any(|s| !s.bookmarks.is_empty());
    if has_marks {
        catalog.outlines(outline_id);
        catalog.page_mode(PageMode::UseOutlines);
    }
    catalog.finish();
    pdf.pages(tree_id)
        .kids(ids.iter().map(|p| p.0))
        .count(ids.len() as i32);
    pdf.type1_font(font_id)
        .base_font(Name(b"Helvetica"))
        .encoding_predefined(Name(b"WinAnsiEncoding"));
    let mut info = pdf.document_info(info_id);
    if !title.is_empty() {
        info.title(TextStr(title));
    }
    info.producer(TextStr("KoperCAD"));
    info.finish();

    let mut inter = inter::Inter::new();
    let mut inter_ids: std::collections::BTreeMap<usize, Ref> = std::collections::BTreeMap::new();
    let mut bold_id: Option<Ref> = None;
    let (page_w, page_h) = (blank.0 as f32, blank.1 as f32);
    for (i, (page_ref, content_ref)) in ids.iter().enumerate() {
        let h = sheets.get(i).map_or(page_h, |s| s.height);
        let mut writer = draw::PageWriter::new(h, &mut inter);
        if let Some(sheet) = sheets.get(i) {
            draw_layout(&mut writer, &sheet.layout);
            if let Some(footer) = footer {
                let y = h - 6.0;
                let line = |x: f32, text: String, anchor: Anchor| {
                    let mut l = Label::new(Vec2::new(x, y), text, 2.5);
                    l.anchor = anchor;
                    l
                };
                let right = sheet.layout.width as f32 - 15.0;
                let half = (sheet.layout.width as f32 - 30.0) / 2.0;
                writer.label(&line(
                    15.0,
                    fit(footer.title, half, 2.5, false),
                    Anchor::CenterLeft,
                ));
                writer.label(&line(
                    right,
                    format!(
                        "{}{}{}",
                        fit(footer.right, half - 30.0, 2.5, false),
                        if footer.right.is_empty() { "" } else { "   " },
                        footer
                            .language
                            .tr("page {page} / {pages}")
                            .replace("{page}", &(i + 1).to_string())
                            .replace("{pages}", &count.to_string())
                    ),
                    Anchor::CenterRight,
                ));
            }
        }
        let mut page = pdf.page(*page_ref);
        page.parent(tree_id)
            .media_box(Rect::new(
                0.0,
                0.0,
                sheets.get(i).map_or(page_w, |s| s.layout.width as f32) * PT_PER_MM,
                h * PT_PER_MM,
            ))
            .contents(*content_ref);
        let mut resources = page.resources();
        let mut fonts = resources.fonts();
        fonts.pair(Name(font::FONT_NAME), font_id);
        for face in writer.inter_faces() {
            let id = *inter_ids.entry(face).or_insert_with(&mut alloc);
            fonts.pair(Name(inter::font_name(face)), id);
        }
        if writer.uses_bold() {
            let id = *bold_id.get_or_insert_with(&mut alloc);
            fonts.pair(Name(font::BOLD_NAME), id);
        }
        fonts.finish();
        resources.finish();
        page.finish();
        let data = writer.finish();
        pdf.stream(*content_ref, &data);
    }
    for (face, id) in inter_ids {
        inter.write(&mut pdf, face, id, &mut alloc);
    }
    if let Some(id) = bold_id {
        pdf.type1_font(id)
            .base_font(Name(b"Helvetica-Bold"))
            .encoding_predefined(Name(b"WinAnsiEncoding"));
    }

    if has_marks {
        let marks: Vec<(usize, &str)> = sheets
            .iter()
            .enumerate()
            .flat_map(|(i, s)| s.bookmarks.iter().map(move |b| (i, b.as_str())))
            .collect();
        let items: Vec<Ref> = marks.iter().map(|_| alloc()).collect();
        pdf.outline(outline_id)
            .first(items[0])
            .last(items[items.len() - 1])
            .count(items.len() as i32);
        for (k, (page, title)) in marks.iter().enumerate() {
            let mut item = pdf.outline_item(items[k]);
            item.parent(outline_id).title(TextStr(title));
            if k > 0 {
                item.prev(items[k - 1]);
            }
            if k + 1 < items.len() {
                item.next(items[k + 1]);
            }
            item.dest().page(ids[*page].0).fit();
        }
    }
    pdf.finish()
}

/// A file format a single report can be written in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ReportFileFormat {
    Pdf,
    Csv(CsvOptions),
    Xlsx,
}

impl ReportFileFormat {
    /// The format a file name asks for (`.pdf`, `.csv`, `.xlsx`); `None` for
    /// anything else.
    pub fn from_path(path: &std::path::Path) -> Option<ReportFileFormat> {
        let ext = path.extension()?.to_string_lossy().to_ascii_lowercase();
        match ext.as_str() {
            "pdf" => Some(ReportFileFormat::Pdf),
            "csv" => Some(ReportFileFormat::Csv(CsvOptions::default())),
            "xlsx" => Some(ReportFileFormat::Xlsx),
            _ => None,
        }
    }
}

/// One report as the bytes of a file in `format`. PDF uses `options`; CSV
/// and Excel carry the same tables without the page layout.
pub fn report_bytes(
    report: &ReportOutput,
    format: ReportFileFormat,
    options: &ReportPdfOptions,
) -> Result<Vec<u8>, ExportError> {
    match format {
        ReportFileFormat::Pdf => Ok(export_report_pdf(&[report], options)),
        ReportFileFormat::Csv(csv) => {
            Ok(to_csv(&translate_output(report, &options.language), &csv).into_bytes())
        }
        ReportFileFormat::Xlsx => xlsx_bytes(&[&translate_output(report, &options.language)]),
    }
}

#[cfg(test)]
mod outline_tests {
    use super::*;
    use novo_reports::{Cell, Column, Section};

    fn report(sections: usize, rows: usize) -> ReportOutput {
        ReportOutput {
            report: "t".into(),
            title: "T".into(),
            revision: 0,
            sections: (0..sections)
                .map(|n| {
                    let mut s = Section::new(
                        &format!("s{n}"),
                        &format!("Part {n}"),
                        vec![Column::new("a", "A", 20.0)],
                    );
                    for r in 0..rows {
                        s.push(vec![Cell::Int(r as i64)], Vec::new());
                    }
                    s
                })
                .collect(),
        }
    }

    #[test]
    fn the_outline_gives_the_page_each_section_starts_on() {
        let long = report(1, 60);
        let short = report(2, 2);
        let options = ReportPdfOptions::default();
        let outline = report_outline(&[&long, &short], &options);
        assert_eq!(outline.len(), 3);
        assert_eq!(outline[0].1, 1);
        let first_pages = outline[1].1 - 1;
        assert!(first_pages >= 2, "60 rows take several pages: {outline:?}");
        assert_eq!(outline[2].1, outline[1].1 + 1, "each section starts a page");
        let pdf = export_report_pdf(&[&long, &short], &options);
        let doc = lopdf::Document::load_mem(&pdf).unwrap();
        assert_eq!(doc.get_pages().len(), outline[2].1);
    }
}
