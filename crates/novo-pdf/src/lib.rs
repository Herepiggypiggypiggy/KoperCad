//! Vector PDF export (owned by WS-09): one PDF page per project page, with
//! bookmarks, page labels and clickable cross-reference links.
//!
//! A generated page (a [`PageKind::Generated`] record: bill of materials,
//! terminal diagram, ...) prints as one PDF page per sheet of its report,
//! each named like the sheet (`20`, or `20a`, `20b`, ...; see
//! [`novo_reports::sheet_names`]) in the page labels and bookmarks, with
//! the report's table drawn inside the page frame and the sheet's name and
//! "n of m" (counted within the generated page, DESIGN.md §8) in its title
//! block, through the same [`PageScene::set_sheet`] the canvas shows.
//!
//! The PDF is drawn from the same [`PageScene`] the canvas shows, so what
//! prints is exactly what is on screen (symbols, wires, junction glyphs,
//! tags, wire numbers, texts, the page frame and title block), restyled
//! black on white by [`print_style`]. The project is only read; nothing in
//! the model changes. Exports are never blocked by problems: whatever the
//! project holds is drawn.
//!
//! ```no_run
//! # fn demo(project: &novo_core::Project) -> Result<(), novo_pdf::PdfError> {
//! let bytes = novo_pdf::export_pdf(project, &novo_pdf::PdfOptions::default())?;
//! std::fs::write("project.pdf", bytes)?;
//! # Ok(()) }
//! ```
//!
//! Output is deterministic: the same project and options give the same
//! bytes (no dates, no random file id), so exports can be compared and
//! cached.

mod arabic;
mod cable_marks;
mod compared;
mod draw;
pub mod drill_plan;
mod font;
mod inter;
pub mod lineup;
mod links;
pub mod page_image;
mod stamp;
mod web;
pub use inter::set_fallback_fonts;
mod photo;
mod picture;
pub mod plate;
pub mod print;
mod report;
pub mod template;
pub mod template_cards;
pub mod wireit;
pub mod workpack;

use novo_canvas::model::{
    ModelStyle, PageScene, PlaceholderArt, SheetContent, SheetLine, SheetText, SymbolArt,
    TitleRevisions,
};
use novo_canvas::{Aabb, Anchor, Color, ItemId, Label, Primitive, Shape, Stroke, Vec2};
use novo_core::{AnyId, Page, PageId, PageKind, Project, SymbolId, SymbolRole, TextContent};
use novo_reports::{Align, GeneratedSheet, LiveReports, PageLayout};
use pdf_writer::types::{ActionType, AnnotationType, PageMode};
use pdf_writer::{Finish, Name, Pdf, Rect, Ref, TextStr};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

pub use compared::{ComparedSide, compared_pdf};
pub use draw::PT_PER_MM;
pub use novo_canvas::model::{NoteAnchor, NoteDensity, NoteGlyph, NoteRow, SymbolNote};
pub use picture::{CabinetPicture, ColourKey, PICTURE_PAGE_MM, RENDER_NOTE, picture_aspect};
pub use print::{Orientation, Placement, PrintPaper, PrintScale, PrintSetup};
pub use report::{
    ReportFileFormat, ReportPdfOptions, export_layouts_pdf, export_report_pdf, report_bytes,
    report_outline,
};

/// Which pages to export.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum PageSet {
    /// Every page, in the project's page order.
    #[default]
    All,
    /// These pages, in the project's page order (not the list's), each once.
    Pages(Vec<PageId>),
}

/// How to export.
#[derive(Clone, Debug, PartialEq)]
pub struct PdfOptions {
    pub pages: PageSet,
    /// Look of the drawing. [`print_style`] by default: black on white.
    pub style: ModelStyle,
    /// One bookmark per page (`1  Main circuit`), shown when the PDF opens.
    pub bookmarks: bool,
    /// With `bookmarks`: one more, folded, with every device by tag under it.
    pub device_bookmarks: bool,
    /// Clickable links from a device's parts to its other parts on other
    /// pages, between interruption points, from every printed cross
    /// reference and from the rows of generated lists to the drawing.
    pub links: bool,
    /// Document title; the project name when `None`.
    pub title: Option<String>,
    /// Text next to symbols, by page: the cross references the canvas
    /// shows (novo-xref's `labels_on_page`). Empty draws none.
    pub notes: BTreeMap<PageId, Vec<SymbolNote>>,
    /// The revision row of each page's title block (docs/DESIGN.md §7),
    /// worked out by the caller from the issued revisions. A page without
    /// an entry prints the project's revision properties.
    pub title_revisions: BTreeMap<PageId, TitleRevisions>,
    /// Pages with changes since the latest revision: their bookmark is
    /// marked with a dot (docs/DESIGN.md §5).
    pub changed_pages: BTreeSet<PageId>,
    /// Plain text pages printed after the drawing (design checks report).
    pub appendix: Option<Appendix>,
    /// Further text pages after `appendix` (the review notes), each starting
    /// on a page of its own.
    pub extra_appendices: Vec<Appendix>,
    /// Numbered markers printed on a page, over the drawing (review notes).
    pub markers: BTreeMap<PageId, Vec<PdfMarker>>,
    /// Paper, scale, margins and page numbers. `None` prints every sheet on
    /// a page of its own size at 100 %.
    pub print: Option<PrintSetup>,
    /// Rendered pictures of the cabinet, each on a page of its own, after the
    /// drawing and before the checks (the app renders them from the 3D view).
    pub cabinet_pictures: Vec<CabinetPicture>,
    /// The language of the texts typed in the drawing, in place of the one the project shows.
    pub language: Option<PrintLanguage>,
    /// Printed large and pale across every page, behind the drawing (`FOR APPROVAL`).
    pub stamp: Option<String>,
}

/// The language of the drawing's own texts on paper.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PrintLanguage {
    AsTyped,
    /// A language of the project's table; with `both` the typed text stays beside it.
    Translated {
        code: String,
        both: bool,
    },
}

/// `project` with its drawings in `language`.
fn in_language(project: &Project, language: &PrintLanguage) -> Project {
    use novo_canvas::model::{DRAWING_BOTH_KEY, DRAWING_LANGUAGE_KEY};
    use novo_core::Value;
    let mut copy = novo_core::Document::new(project.clone());
    // Properties of the project can always be set.
    let _ = copy.transact("Language of the PDF", |tx| {
        tx.set_info(|info| {
            let own = &mut info.properties;
            own.remove(DRAWING_LANGUAGE_KEY);
            own.remove(DRAWING_BOTH_KEY);
            if let PrintLanguage::Translated { code, both } = language {
                own.insert(DRAWING_LANGUAGE_KEY.into(), Value::Text(code.clone()));
                own.insert(DRAWING_BOTH_KEY.into(), Value::Bool(*both));
            }
        })
    });
    copy.project().clone()
}

/// A numbered marker over the drawing, like a redline bubble: filled while
/// the matter it stands for is open, a ring once it is resolved.
#[derive(Debug, Clone, PartialEq)]
pub struct PdfMarker {
    /// The text in the bubble (`N3`).
    pub label: String,
    /// Centre on the page, mm.
    pub at: (f32, f32),
    pub resolved: bool,
}

/// Radius of a marker bubble, mm.
const MARKER_RADIUS_MM: f32 = 3.4;

/// The primitives and label of one marker.
fn marker_ops(marker: &PdfMarker) -> Vec<DrawOp> {
    let at = Vec2::new(marker.at.0, marker.at.1);
    let open = Color::rgb(200, 30, 30);
    let done = Color::rgb(110, 110, 110);
    let (ink, text) = if marker.resolved {
        (done, done)
    } else {
        (open, Color::WHITE)
    };
    let disc = Shape::circle(at, MARKER_RADIUS_MM);
    let bubble = if marker.resolved {
        Primitive::stroked(disc, Stroke::world(0.5, ink))
    } else {
        Primitive::filled(disc, ink)
    };
    vec![
        DrawOp::Primitive(bubble),
        DrawOp::Label(Label {
            pos: at,
            text: marker.label.clone(),
            height: 2.4,
            color: text,
            anchor: Anchor::Center,
            rotation: 0.0,
            keep_color: true,
            note: false,
            bold: true,
            priority: Default::default(),
            inside: false,
            fit_width: None,
            row_height: None,
            names_part: false,
            alt: None,
        }),
    ]
}

/// Text printed on A4 pages after the drawing: a title, then lines, wrapped
/// and continued on further pages as needed.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Appendix {
    /// The bookmark and page label.
    pub title: String,
    pub lines: Vec<AppendixLine>,
}

/// One line of an [`Appendix`].
#[derive(Debug, Clone, PartialEq)]
pub struct AppendixLine {
    pub text: String,
    pub bold: bool,
}

impl AppendixLine {
    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            bold: false,
        }
    }
    pub fn bold(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            bold: true,
        }
    }
}

const APPENDIX_PAGE_MM: (f32, f32) = (210.0, 297.0);
const APPENDIX_MARGIN_MM: f32 = 15.0;
const APPENDIX_TEXT_MM: f32 = 3.2;
const APPENDIX_LEADING_MM: f32 = 4.6;
const APPENDIX_WRAP_CHARS: usize = 95;

/// The appendix split into pages of (text, bold) lines. Long lines wrap at a
/// word; continuation lines are indented.
fn appendix_pages(appendix: &Appendix) -> Vec<Vec<(String, bool)>> {
    let mut lines: Vec<(String, bool)> = Vec::new();
    for line in &appendix.lines {
        let mut current = String::new();
        let mut first = true;
        for word in line.text.split(' ') {
            let limit = APPENDIX_WRAP_CHARS - if first { 0 } else { 4 };
            if !current.is_empty() && current.chars().count() + 1 + word.chars().count() > limit {
                lines.push((std::mem::take(&mut current), line.bold));
                first = false;
                current = "    ".into();
            }
            if !current.is_empty() && !current.ends_with(' ') {
                current.push(' ');
            }
            current.push_str(word);
        }
        lines.push((current, line.bold));
    }
    let per_page = ((APPENDIX_PAGE_MM.1 - 2.0 * APPENDIX_MARGIN_MM) / APPENDIX_LEADING_MM) as usize;
    lines.chunks(per_page).map(<[_]>::to_vec).collect()
}

impl Default for PdfOptions {
    fn default() -> Self {
        Self {
            pages: PageSet::All,
            style: print_style(),
            bookmarks: true,
            device_bookmarks: false,
            links: true,
            title: None,
            notes: BTreeMap::new(),
            title_revisions: BTreeMap::new(),
            changed_pages: BTreeSet::new(),
            appendix: None,
            extra_appendices: Vec::new(),
            markers: BTreeMap::new(),
            print: None,
            cabinet_pictures: Vec::new(),
            language: None,
            stamp: None,
        }
    }
}

/// Black on white, the way schematics are printed: everything in black,
/// the sheet left unfilled (paper white), the frame slightly heavier than
/// the canvas default so it survives photocopying.
pub fn print_style() -> ModelStyle {
    let ink = Color::BLACK;
    ModelStyle {
        symbol: Stroke::world(0.35, ink),
        wire: Stroke::world(0.35, ink),
        tag_color: ink,
        sheet_fill: None,
        frame_color: ink,
        sheet_text_color: ink,
        note_color: ink,
        note_warning_color: ink,
        // Grey survives a printer and a photocopier; thinner ink would not.
        note_dim_color: Color::rgb(130, 130, 130),
        joint_color: ink,
        cable_color: ink,
        cable_sheath: ink,
        pin_joint_color: ink,
        wire_end_color: ink,
        unconnected_color: ink,
        paper: true,
        corner_half: 0.0,
        // The screen-size dots of junctions and connected ends are canvas handles: none on paper.
        junction_min_px: 0.0,
        pin_joint_min_px: 0.0,
        wire_colors: false,
        // The terminal numbers of breakers and contacts: a drawing cannot be wired without them
        // (PC2-305). The app turns them off again when Preferences > Drawing says so.
        pin_numbers: true,
        pin_number_color: ink,
        ..ModelStyle::default()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum PdfError {
    #[error("{0} is not a page of the project")]
    UnknownPage(PageId),
    #[error("the 3D picture is empty or its pixels do not match its size")]
    BadPicture,
    #[error("cannot write the PDF: {0}")]
    Io(#[from] std::io::Error),
}

/// Size of the page shown when there is nothing to export (an empty
/// project or page set): A3 landscape, in mm.
/// Resource name of the cabinet picture on its page.
fn picture_name(i: usize) -> String {
    format!("Im3D{i}")
}

const BLANK_PAGE_MM: (f32, f32) = (420.0, 297.0);

/// Exports the project to PDF bytes, drawing symbols with placeholder art.
/// Use [`export_pdf_with_art`] to pass the symbol library.
pub fn export_pdf(project: &Project, options: &PdfOptions) -> Result<Vec<u8>, PdfError> {
    export_pdf_with_art(project, options, &PlaceholderArt)
}

/// Exports and writes the PDF to `path`.
pub fn write_pdf(
    project: &Project,
    options: &PdfOptions,
    art: &dyn SymbolArt,
    path: impl AsRef<Path>,
) -> Result<(), PdfError> {
    let bytes = export_pdf_with_art(project, options, art)?;
    std::fs::write(path, bytes)?;
    Ok(())
}

/// Exports the project to PDF bytes with the given symbol artwork.
///
/// A project or page set without pages gives a one-page blank A3 PDF, so
/// the result always opens in a reader. Generated pages are filled from a
/// fresh [`LiveReports::standard`]; use [`export_pdf_with_reports`] to
/// share the app's live reports instead.
pub fn export_pdf_with_art(
    project: &Project,
    options: &PdfOptions,
    art: &dyn SymbolArt,
) -> Result<Vec<u8>, PdfError> {
    export_pdf_with_reports(project, options, art, &mut LiveReports::standard())
}

/// One printed PDF page: a project page, or one sheet of a generated page.
struct Sheet<'a> {
    page: &'a Page,
    /// Page label and bookmark name: the page name, or the sheet name.
    name: String,
    /// The report sheet drawn inside the frame of a generated page.
    generated: Option<GeneratedSheet>,
    /// "n of m" within a generated page: `(1, 1)` for one that prints a
    /// single sheet (or an empty frame); `None` for schematic pages, whose
    /// title block counts schematic pages.
    number: Option<(usize, usize)>,
    /// What the sheet shows, for its bookmark: its report section's title
    /// (`=A1+CAB-X1`, `Devices without parts`), which one-table reports leave
    /// empty; empty for schematic pages.
    section: String,
}

/// The printed sheets of `page`: itself, or one per sheet of its report. A
/// generated page whose report is unknown prints its empty frame.
fn sheets_of<'a>(project: &Project, page: &'a Page, reports: &mut LiveReports) -> Vec<Sheet<'a>> {
    let generated = match page.kind {
        PageKind::Generated { .. } => reports.sheets_of_page(project, page.id),
        _ => Vec::new(),
    };
    if generated.is_empty() {
        let number = matches!(page.kind, PageKind::Generated { .. }).then_some((1, 1));
        return vec![Sheet {
            page,
            name: page.name.clone(),
            generated: None,
            number,
            section: String::new(),
        }];
    }
    let count = generated.len();
    generated
        .into_iter()
        .enumerate()
        .map(|(k, g)| {
            let section = reports
                .get(project, &g.report)
                .map(|o| g.sheet.shows(o))
                .unwrap_or_default();
            Sheet {
                page,
                name: g.name.clone(),
                generated: Some(g),
                number: Some((k + 1, count)),
                section,
            }
        })
        .collect()
}

/// One thing drawn on a sheet, in the order it is drawn.
#[derive(Clone, Debug)]
pub enum DrawOp {
    Primitive(Primitive),
    Label(Label),
    /// A picture on the page.
    Photo(novo_canvas::Photo),
}

/// Where one of the options' cabinet pictures is placed on a sheet (mm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SheetImage {
    /// Index into `PdfOptions::cabinet_pictures`.
    pub picture: usize,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// A clickable area of a sheet and where it leads.
#[derive(Clone, Debug)]
struct DrawnLink {
    /// The area on the sheet (mm).
    bounds: Aabb,
    /// Index of the target sheet and the point on it (mm).
    target: (usize, (f32, f32)),
}

/// One page of the PDF as drawn from the model, before it is placed on
/// paper: what the preview shows and what the writer prints.
#[derive(Clone, Debug)]
pub struct DrawnSheet {
    /// Page label: the page name, or the sheet name of a generated page,
    /// or the appendix title.
    pub name: String,
    /// The project page it shows; `None` for a picture or a text page.
    pub page: Option<PageId>,
    /// The bookmark text, with the change dot when the page has changed.
    pub bookmark: String,
    /// Size of the sheet in mm, before any print setup.
    pub size_mm: (f32, f32),
    /// Everything on the sheet, in drawing order.
    pub ops: Vec<DrawOp>,
    /// Where the options' cabinet picture is placed on this sheet (x, y,
    /// width, height, mm): set on the picture page only.
    pub image: Option<SheetImage>,
    links: Vec<DrawnLink>,
    /// The web addresses written on the sheet.
    web: Vec<(Aabb, String)>,
}

/// Draws every page `options` selects (and the appendix pages) from the
/// model, ready to be placed on paper by [`print::place`] and written by
/// [`export_pdf_with_reports`]. The preview window shows exactly this.
pub fn draw_sheets(
    project: &Project,
    options: &PdfOptions,
    art: &dyn SymbolArt,
    reports: &mut LiveReports,
) -> Result<Vec<DrawnSheet>, PdfError> {
    let translated = options
        .language
        .as_ref()
        .map(|language| in_language(project, language));
    let project = translated.as_ref().unwrap_or(project);
    let selected = select_pages(project, &options.pages)?;
    let pages: Vec<Sheet> = selected
        .iter()
        .flat_map(|page| sheets_of(project, page, reports))
        .collect();
    // A link to a generated page lands on its first sheet.
    let mut index_of: HashMap<PageId, usize> = HashMap::new();
    for (i, sheet) in pages.iter().enumerate() {
        index_of.entry(sheet.page.id).or_insert(i);
    }
    let mut out: Vec<DrawnSheet> = Vec::new();
    for sheet in &pages {
        let page = sheet.page;
        let mut scene = PageScene::new(project, page.id, art);
        // Paper shows a cable as a line across its cores, not as a sheath.
        let mut style = options.style;
        style.cable_sheath = Color::TRANSPARENT;
        scene.set_style(style, project, art);
        // The drawing under a floor plan is what the plan is about, so it
        // prints; other background drawings are for tracing and do not.
        if page.properties.contains_key("plan.scale") {
            scene.set_underlay(novo_interop::underlay::underlay_of(&page.properties));
        }
        if let Some(notes) = options.notes.get(&page.id) {
            scene.set_notes(project, notes.iter().cloned(), art);
        }
        if let Some(revisions) = options.title_revisions.get(&page.id) {
            scene.set_revisions(project, Some(revisions.clone()));
        }
        // The rows of a generated page lead to what they describe: a device, a wire, a page.
        let mut row_links: Vec<DrawnLink> = Vec::new();
        if let Some(number) = sheet.number {
            let layout = sheet
                .generated
                .as_ref()
                .and_then(|g| reports.layout_sheet(project, g))
                .unwrap_or_default();
            if options.links {
                for row in &layout.rows {
                    let Some(target) = row
                        .sources
                        .iter()
                        .find_map(|s| links::place_of(project, *s, &index_of))
                    else {
                        continue;
                    };
                    let (x, y) = (row.x as f32, row.y as f32);
                    row_links.push(DrawnLink {
                        bounds: Aabb {
                            min: Vec2::new(x, y),
                            max: Vec2::new(x + row.width as f32, y + row.height as f32),
                        },
                        target,
                    });
                }
            }
            scene.set_sheet(project, Some(sheet_content(&sheet.name, number, &layout)));
        }
        let s = scene.scene();
        // A report sheet shows its frame and table only: anything drawn on
        // a generated page by accident would repeat on every sheet.
        let frame = scene.layers().frame;
        let mut items: Vec<_> = s
            .iter()
            .filter(|(_, it)| s.layer(it.layer).is_none_or(|l| l.visible))
            .filter(|(_, it)| sheet.generated.is_none() || it.layer == frame)
            .collect();
        // Layer order, then id: independent of how the scene stores its
        // items, so exports are reproducible.
        items.sort_by_key(|(id, it)| (s.layer(it.layer).map_or(0, |l| l.order), *id));
        let mut ops = Vec::new();
        if let Some(text) = &options.stamp {
            let (w, h) = page.format.size_mm();
            ops.extend(stamp::op(text, (w as f32, h as f32)));
        }
        for (_, item) in &items {
            ops.extend(item.primitives.iter().cloned().map(DrawOp::Primitive));
            // Open-end rings are screen-size handles on the canvas; on
            // paper they print at the style's world radius.
            for h in item.handles.iter().filter(|h| h.ring) {
                ops.push(DrawOp::Primitive(Primitive::stroked(
                    Shape::circle(h.at, options.style.wire_end_radius),
                    Stroke::world(0.3, h.color),
                )));
            }
            ops.extend(item.photo.iter().cloned().map(DrawOp::Photo));
            ops.extend(item.labels.iter().cloned().map(DrawOp::Label));
        }
        if sheet.generated.is_none() {
            let (mut cores, mut others) = (Vec::new(), Vec::new());
            for (id, item) in &items {
                let Some(AnyId::Wire(wire)) = scene.model_id(*id) else {
                    continue;
                };
                let Some(Shape::Polyline { points, .. }) =
                    item.primitives.first().map(|p| &p.shape)
                else {
                    continue;
                };
                match project.cable_of_wire(wire) {
                    Some(cable) => cores.push((cable.0, points.clone())),
                    None => others.push(points.clone()),
                }
            }
            let texts: Vec<Aabb> = items
                .iter()
                .flat_map(|(_, item)| item.labels.iter().filter(|l| !l.text.is_empty()))
                .map(novo_canvas::Label::bounds)
                .collect();
            let marks =
                cable_marks::cable_marks(&cores, &others, &texts, options.style.cable_color);
            ops.extend(marks.into_iter().map(DrawOp::Primitive));
        }
        if sheet.generated.is_none()
            && let Some(markers) = options.markers.get(&page.id)
        {
            for marker in markers {
                ops.extend(marker_ops(marker));
            }
        }
        let mut links = Vec::new();
        if options.links {
            for (item, _) in &items {
                let Some(target) = link_target(project, &scene, *item, &index_of) else {
                    continue;
                };
                let Some(bounds) = s.item_bounds(*item).filter(|b| !b.is_empty()) else {
                    continue;
                };
                links.push(DrawnLink { bounds, target });
            }
            // After the symbols: the last link under the pointer wins, so a printed reference
            // goes to its own target and the rest of the symbol to the first one.
            for (id, item) in &items {
                let Some(model) = scene.model_id(*id) else {
                    continue;
                };
                links.extend(
                    links::reference_links(project, &scene, model, item, &index_of)
                        .into_iter()
                        .map(|(bounds, target)| DrawnLink { bounds, target }),
                );
            }
        }
        links.extend(row_links);
        let web = if options.links {
            web::addresses(&ops)
        } else {
            Vec::new()
        };
        let (w, h) = page.format.size_mm();
        out.push(DrawnSheet {
            page: Some(page.id),
            name: sheet.name.clone(),
            bookmark: bookmark_text(sheet, options),
            size_mm: (w as f32, h as f32),
            ops,
            image: None,
            links,
            web,
        });
    }
    for (n, picture) in options.cabinet_pictures.iter().enumerate() {
        picture.check()?;
        let (x, y, w, h) = picture.image_box();
        out.push(DrawnSheet {
            name: picture.name.clone(),
            bookmark: picture.title.clone(),
            page: None,
            size_mm: PICTURE_PAGE_MM,
            ops: picture.ops(),
            image: Some(SheetImage {
                picture: n,
                x,
                y,
                w,
                h,
            }),
            links: Vec::new(),
            web: Vec::new(),
        });
    }
    for appendix in options.appendix.iter().chain(&options.extra_appendices) {
        for lines in appendix_pages(appendix) {
            let ops = lines
                .iter()
                .enumerate()
                .map(|(k, (text, bold))| {
                    DrawOp::Label(Label {
                        pos: Vec2::new(
                            APPENDIX_MARGIN_MM,
                            APPENDIX_MARGIN_MM + k as f32 * APPENDIX_LEADING_MM,
                        ),
                        text: text.clone(),
                        height: APPENDIX_TEXT_MM,
                        color: Color::BLACK,
                        anchor: Anchor::TopLeft,
                        rotation: 0.0,
                        keep_color: false,
                        note: false,
                        bold: *bold,
                        priority: Default::default(),
                        inside: false,
                        fit_width: None,
                        row_height: None,
                        names_part: false,
                        alt: None,
                    })
                })
                .collect();
            out.push(DrawnSheet {
                name: appendix.title.clone(),
                bookmark: appendix.title.clone(),
                page: None,
                size_mm: APPENDIX_PAGE_MM,
                ops,
                image: None,
                links: Vec::new(),
                web: Vec::new(),
            });
        }
    }
    Ok(out)
}

/// The labels of the strip under a placed sheet (name, scale, `Page n of
/// N`), in paper millimetres. Empty when the setup has no page numbers.
pub fn footer_labels(
    setup: &PrintSetup,
    name: &str,
    placement: &Placement,
    number: usize,
    total: usize,
) -> Vec<Label> {
    if !setup.page_numbers {
        return Vec::new();
    }
    let (left, middle, right) = print::footer_text(name, placement, number, total);
    let (x, _, w, _) = placement.printable;
    let y = placement.paper.1 - print::FOOTER_STRIP_MM / 2.0;
    let label = |text: String, x: f32, anchor: Anchor| Label {
        pos: Vec2::new(x, y),
        text,
        height: print::FOOTER_TEXT_MM,
        color: Color::BLACK,
        anchor,
        rotation: 0.0,
        keep_color: false,
        note: false,
        bold: false,
        priority: Default::default(),
        inside: false,
        fit_width: None,
        row_height: None,
        names_part: false,
        alt: None,
    };
    vec![
        label(left, x, Anchor::CenterLeft),
        label(middle, x + w / 2.0, Anchor::Center),
        label(right, x + w, Anchor::CenterRight),
    ]
}

/// Exports the project to PDF bytes, filling generated pages from
/// `reports` (the app's one [`LiveReports`] per document, kept current
/// with every change set).
pub fn export_pdf_with_reports(
    project: &Project,
    options: &PdfOptions,
    art: &dyn SymbolArt,
    reports: &mut LiveReports,
) -> Result<Vec<u8>, PdfError> {
    let sheets = draw_sheets(project, options, art, reports)?;
    Ok(write_sheets(project, options, sheets))
}

/// Writes drawn sheets as the PDF `options` describe.
fn write_sheets(project: &Project, options: &PdfOptions, sheets: Vec<DrawnSheet>) -> Vec<u8> {
    let total = sheets.len();
    let sizes: Vec<(f32, f32)> = sheets.iter().map(|s| s.size_mm).collect();
    let places: Vec<Placement> = match &options.print {
        Some(setup) => print::place_all(&sizes, setup),
        None => sizes.into_iter().map(Placement::identity).collect(),
    };
    // Sheet `n` is on paper `n / per`.
    let per = options
        .print
        .as_ref()
        .map_or(1, print::PrintSetup::sheets_per_paper);
    let papers = total.div_ceil(per);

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

    struct Out {
        page: Ref,
        content: Ref,
    }
    // An empty selection still gives one blank page, so the result opens.
    let out: Vec<Out> = (0..papers.max(1))
        .map(|_| Out {
            page: alloc(),
            content: alloc(),
        })
        .collect();

    let mut pdf = Pdf::new();

    let mut catalog = pdf.catalog(catalog_id);
    catalog.pages(tree_id);
    if options.bookmarks && total > 0 {
        catalog.outlines(outline_id);
        catalog.page_mode(PageMode::UseOutlines);
    }
    let label_ids: Vec<Ref> = (0..papers).map(|_| alloc()).collect();
    if !label_ids.is_empty() {
        let mut labels = catalog.page_labels();
        let mut nums = labels.nums();
        for (i, id) in label_ids.iter().enumerate() {
            nums.insert(i as i32, *id);
        }
    }
    catalog.finish();
    for (i, id) in label_ids.iter().enumerate() {
        pdf.indirect(*id)
            .start::<pdf_writer::writers::PageLabel>()
            .prefix(TextStr(&names_of(
                &sheets[i * per..total.min((i + 1) * per)],
            )));
    }

    pdf.pages(tree_id)
        .kids(out.iter().map(|o| o.page))
        .count(out.len() as i32);

    pdf.type1_font(font_id)
        .base_font(Name(b"Helvetica"))
        .encoding_predefined(Name(b"WinAnsiEncoding"));

    let title = options
        .title
        .clone()
        .unwrap_or_else(|| project.info().name.clone());
    let mut info = pdf.document_info(info_id);
    if !title.is_empty() {
        info.title(TextStr(&title));
    }
    info.producer(TextStr("KoperCAD"));
    info.finish();

    // Embedded only when some line needs it (see `inter`).
    let mut inter = inter::Inter::new();
    let mut inter_ids: std::collections::BTreeMap<usize, Ref> = std::collections::BTreeMap::new();
    // Helvetica-Bold, written only when a page uses it.
    let mut bold_id: Option<Ref> = None;
    // The pictures drawn on the pages, each written once.
    let mut photos: BTreeMap<u64, Option<(Ref, photo::PdfPhoto)>> = BTreeMap::new();
    let mut picture_ids: Vec<Option<Ref>> = vec![None; options.cabinet_pictures.len()];
    for (i, o) in out.iter().enumerate() {
        let on_paper = (i * per).min(total)..((i + 1) * per).min(total);
        let paper = places.get(i * per).map_or(BLANK_PAGE_MM, |p| p.paper);
        let (w, h) = paper;
        let mut writer = draw::PageWriter::new(h, &mut inter);
        let mut annotations = Vec::new();
        let mut uses_pictures: BTreeSet<usize> = BTreeSet::new();
        let mut page_photos: BTreeSet<u64> = BTreeSet::new();
        for (sheet, place) in sheets[on_paper.clone()]
            .iter()
            .zip(places[on_paper.clone()].iter().copied())
        {
            let printing = options.print.is_some();
            if printing {
                writer.begin_placed(&place);
            }
            for op in &sheet.ops {
                match op {
                    DrawOp::Primitive(p) => writer.primitive(p),
                    DrawOp::Label(l) => writer.label(l),
                    DrawOp::Photo(p) => {
                        let photo = photos
                            .entry(p.key)
                            .or_insert_with(|| Some((alloc(), photo::PdfPhoto::read(p)?)));
                        if photo.is_some() {
                            let (min, size) = (p.area.min, p.area.size());
                            let name = photo::name(p.key);
                            writer.image(Name(name.as_bytes()), min.x, min.y, size.x, size.y);
                            page_photos.insert(p.key);
                        }
                    }
                }
            }
            if let Some(img) = sheet.image.filter(|i| i.picture < picture_ids.len()) {
                writer.image(
                    Name(picture_name(img.picture).as_bytes()),
                    img.x,
                    img.y,
                    img.w,
                    img.h,
                );
                uses_pictures.insert(img.picture);
            }
            if printing {
                writer.end_placed();
            }
            for link in &sheet.links {
                let (ti, to) = link.target;
                let (min, max) = (
                    place.to_paper((link.bounds.min.x, link.bounds.min.y)),
                    place.to_paper((link.bounds.max.x, link.bounds.max.y)),
                );
                let (x, y) = landing(&places[ti], to);
                let id = alloc();
                let mut a = pdf.annotation(id);
                a.subtype(AnnotationType::Link)
                    .rect(Rect::new(
                        min.0 * PT_PER_MM,
                        (h - max.1) * PT_PER_MM,
                        max.0 * PT_PER_MM,
                        (h - min.1) * PT_PER_MM,
                    ))
                    .border(0.0, 0.0, 0.0, None)
                    .contents(TextStr(&format!("Go to page {}", sheets[ti].name)));
                a.action()
                    .action_type(ActionType::GoTo)
                    .destination()
                    .page(out[ti / per].page)
                    .xyz(x, y, None);
                a.finish();
                annotations.push(id);
            }
            for (bounds, address) in &sheet.web {
                let min = place.to_paper((bounds.min.x, bounds.min.y));
                let max = place.to_paper((bounds.max.x, bounds.max.y));
                let id = alloc();
                let mut a = pdf.annotation(id);
                a.subtype(AnnotationType::Link)
                    .rect(Rect::new(
                        min.0 * PT_PER_MM,
                        (h - max.1) * PT_PER_MM,
                        max.0 * PT_PER_MM,
                        (h - min.1) * PT_PER_MM,
                    ))
                    .border(0.0, 0.0, 0.0, None)
                    .contents(TextStr(address));
                a.action()
                    .action_type(ActionType::Uri)
                    .uri(pdf_writer::Str(address.as_bytes()));
                a.finish();
                annotations.push(id);
            }
        }
        if let Some(setup) = &options.print
            && let Some(whole) = print::paper_of(&places[on_paper.clone()], setup)
        {
            let names = names_of(&sheets[on_paper]);
            for l in footer_labels(setup, &names, &whole, i + 1, papers) {
                writer.label(&l);
            }
        }
        let mut page = pdf.page(o.page);
        page.parent(tree_id)
            .media_box(Rect::new(0.0, 0.0, w * PT_PER_MM, h * PT_PER_MM))
            .contents(o.content);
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
        if !uses_pictures.is_empty() || !page_photos.is_empty() {
            let mut objects = resources.x_objects();
            for n in uses_pictures {
                let id = *picture_ids[n].get_or_insert_with(&mut alloc);
                objects.pair(Name(picture_name(n).as_bytes()), id);
            }
            for key in &page_photos {
                if let Some(Some((id, _))) = photos.get(key) {
                    objects.pair(Name(photo::name(*key).as_bytes()), *id);
                }
            }
        }
        resources.finish();
        if !annotations.is_empty() {
            page.annotations(annotations);
        }
        page.finish();
        let data = writer.finish();
        pdf.stream(o.content, &data);
    }

    for (face, id) in inter_ids {
        inter.write(&mut pdf, face, id, &mut alloc);
    }
    for (id, picture) in picture_ids.iter().zip(&options.cabinet_pictures) {
        let Some(id) = *id else { continue };
        let data = picture.compressed();
        let mut image = pdf.image_xobject(id, &data);
        image.filter(pdf_writer::Filter::FlateDecode);
        image.width(picture.width as i32);
        image.height(picture.height as i32);
        image.color_space().device_rgb();
        image.bits_per_component(8);
        image.finish();
    }
    for (id, photo) in photos.values().flatten() {
        photo.write(&mut pdf, *id);
    }
    if let Some(id) = bold_id {
        pdf.type1_font(id)
            .base_font(Name(b"Helvetica-Bold"))
            .encoding_predefined(Name(b"WinAnsiEncoding"));
    }

    if options.bookmarks && !label_ids.is_empty() {
        let mut index_of: HashMap<PageId, usize> = HashMap::new();
        for (i, sheet) in sheets.iter().enumerate() {
            if let Some(page) = sheet.page {
                index_of.entry(page).or_insert(i);
            }
        }
        let devices = if options.device_bookmarks {
            links::device_bookmarks(project, &index_of)
        } else {
            Vec::new()
        };
        let mut items: Vec<Ref> = sheets.iter().map(|_| alloc()).collect();
        let group = (!devices.is_empty()).then(&mut alloc);
        items.extend(group);
        pdf.outline(outline_id)
            .first(items[0])
            .last(items[items.len() - 1])
            .count(items.len() as i32);
        let device_ids: Vec<Ref> = devices.iter().map(|_| alloc()).collect();
        for (i, id) in items.iter().enumerate() {
            let mut item = pdf.outline_item(*id);
            item.parent(outline_id);
            if i > 0 {
                item.prev(items[i - 1]);
            }
            if let Some(next) = items.get(i + 1) {
                item.next(*next);
            }
            if let Some(sheet) = sheets.get(i) {
                item.title(TextStr(&sheet.bookmark));
                let dest = item.dest().page(out[i / per].page);
                if per == 1 {
                    dest.fit();
                } else {
                    let (x, y) = landing(&places[i], (0.0, 0.0));
                    dest.xyz(x, y, None);
                }
            } else {
                // Folded (a negative count), so the pages stay in sight.
                item.title(TextStr("Devices"))
                    .first(device_ids[0])
                    .last(device_ids[device_ids.len() - 1])
                    .count(-(device_ids.len() as i32));
            }
        }
        for (i, ((tag, to), id)) in devices.iter().zip(&device_ids).enumerate() {
            let mut item = pdf.outline_item(*id);
            item.parent(group.unwrap_or(outline_id)).title(TextStr(tag));
            if i > 0 {
                item.prev(device_ids[i - 1]);
            }
            if let Some(next) = device_ids.get(i + 1) {
                item.next(*next);
            }
            let (x, y) = landing(&places[to.0], to.1);
            item.dest().page(out[to.0 / per].page).xyz(x, y, None);
        }
    }

    pdf.finish()
}

/// The names of the sheets on one paper: `4, 5`.
fn names_of(sheets: &[DrawnSheet]) -> String {
    let names: Vec<&str> = sheets.iter().map(|s| s.name.as_str()).collect();
    names.join(", ")
}

/// The top left of the view (points) that shows the point `to` of a placed sheet with some of the
/// drawing round it.
fn landing(place: &Placement, to: (f32, f32)) -> (f32, f32) {
    let at = place.to_paper(((to.0 - 40.0).max(0.0), (to.1 - 40.0).max(0.0)));
    (at.0 * PT_PER_MM, (place.paper.1 - at.1) * PT_PER_MM)
}

/// The pages to export, in project order.
fn select_pages<'a>(project: &'a Project, set: &PageSet) -> Result<Vec<&'a Page>, PdfError> {
    let all = project.pages_in_order();
    match set {
        PageSet::All => Ok(all),
        PageSet::Pages(ids) => {
            if let Some(missing) = ids.iter().find(|id| project.page(**id).is_none()) {
                return Err(PdfError::UnknownPage(*missing));
            }
            let wanted: BTreeSet<PageId> = ids.iter().copied().collect();
            Ok(all.into_iter().filter(|p| wanted.contains(&p.id)).collect())
        }
    }
}

/// One sheet of a generated page as the canvas draws it inside the page
/// frame: the report's table, the sheet `name` and `number` ("n of m"
/// within its page) for the title block. Screen and PDF share this, so a
/// sheet prints as it shows.
pub fn sheet_content(name: &str, number: (usize, usize), layout: &PageLayout) -> SheetContent {
    let at = |x: f64, y: f64| Vec2::new(x as f32, y as f32);
    SheetContent {
        name: name.to_owned(),
        number: Some(number),
        texts: layout
            .texts
            .iter()
            .map(|t| SheetText {
                min: at(t.x, t.y),
                size: at(t.width, t.height),
                // A table cell never wraps.
                text: t.text.lines().next().unwrap_or_default().to_owned(),
                height: t.text_mm as f32,
                align: match t.align {
                    Align::Left => Anchor::CenterLeft,
                    Align::Center => Anchor::Center,
                    Align::Right => Anchor::CenterRight,
                },
                bold: t.bold,
            })
            .collect(),
        lines: layout
            .lines
            .iter()
            .map(|l| SheetLine {
                from: at(l.from.0, l.from.1),
                to: at(l.to.0, l.to.1),
                heavy: l.heavy,
            })
            .collect(),
    }
}

/// `20b  Terminal diagram · =A1+CAB-X1`: the sheet name, the page title,
/// then what the sheet shows, so a reflowed sheet is found by name
/// (docs/DESIGN.md, generated pages under pinned flow).
/// The bookmark of a sheet: its title, with a dot in front when its page
/// has changes since the latest revision.
fn bookmark_text(sheet: &Sheet, options: &PdfOptions) -> String {
    let title = sheet_bookmark(sheet);
    if options.changed_pages.contains(&sheet.page.id) {
        format!("● {title}")
    } else {
        title
    }
}

fn sheet_bookmark(sheet: &Sheet) -> String {
    let mut title = sheet.name.clone();
    let what: Vec<&str> = [sheet.page.title.as_str(), sheet.section.as_str()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect();
    if !what.is_empty() {
        title.push_str("  ");
        title.push_str(&what.join(" · "));
    }
    title
}

/// Where a click on a canvas item should go: the index of the target page
/// in the export and the point on it (mm).
///
/// A device's parts link to each other across pages: a contact to its main
/// symbol (the coil), the main symbol to its first part on another page.
/// Interruption points link to their first partner on another page. A
/// device tag text links like the symbol it belongs to. Targets outside the
/// exported pages are left out.
/// Each printed reference has a link of its own on top ([`links::reference_links`]).
fn link_target(
    project: &Project,
    scene: &PageScene,
    item: ItemId,
    index_of: &HashMap<PageId, usize>,
) -> Option<(usize, (f32, f32))> {
    let symbol = match scene.model_id(item)? {
        AnyId::Symbol(s) => s,
        AnyId::Text(t) => {
            let text = project.text(t)?;
            match (text.attached_to?, &text.content) {
                (AnyId::Symbol(s), TextContent::DeviceTag) => s,
                _ => return None,
            }
        }
        _ => return None,
    };
    let here = project.symbol(symbol)?.page;
    let target = symbol_target(project, symbol, here, index_of)?;
    let sym = project.symbol(target)?;
    let index = *index_of.get(&sym.page)?;
    let o = sym.placement.origin;
    Some((index, (o.x as f32, o.y as f32)))
}

fn symbol_target(
    project: &Project,
    symbol: SymbolId,
    here: PageId,
    index_of: &HashMap<PageId, usize>,
) -> Option<SymbolId> {
    let elsewhere = |page: PageId| page != here && index_of.contains_key(&page);
    match &project.symbol(symbol)?.role {
        SymbolRole::Device { device, main } => project
            .cross_references(*device)
            .into_iter()
            .find(|r| r.main != *main && elsewhere(r.location.page))
            .map(|r| r.symbol),
        SymbolRole::Interruption { .. } => project
            .interruption_partners(symbol)
            .into_iter()
            .find(|r| elsewhere(r.location.page))
            .map(|r| r.symbol),
        _ => None,
    }
}
