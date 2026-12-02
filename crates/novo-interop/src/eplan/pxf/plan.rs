//! Previewing and applying a PXF import.
//!
//! [`plan_pxf`] compares a [`PxfFile`] with the project and says what would
//! be created, what is already there and what is not carried; nothing changes
//! until [`PxfPlan::apply`], which creates everything as one undo step. An
//! import only adds: a device whose tag exists keeps what the project says.
//!
//! What is created: plant sections (`=A1`) and locations (`+CAB1`), one
//! page per EPLAN page (named by its label and title; generated report
//! pages are left out), one device per tag (EPLAN draws a device many times;
//! KoperCAD has one device with many drawings), terminal strips with their
//! terminals, cables with their cores, and the parts behind part numbers.
//! When the file embeds its symbol library, the circuit-diagram pages are
//! drawn too (see `draw`): symbols, interruption points and wires. Free
//! texts are not carried yet and are counted in the report.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

use novo_core::{
    Cable, CableCore, ChangeSet, DeviceId, DeviceKind, DeviceTag, Document, Endpoint, Part, PartId,
    Placement, Point, Project, Rotation, SymbolInstance, SymbolRole, TerminalId, TextAnchor,
    TextContent, TextPlacement, Value, Wire,
};

use super::draw::{Drawing, DrawnEnd, Role, draw};
use super::graphics::{self, PageGraphics};
use super::layout::{LayoutSheet, read_sheets};
use super::model::*;
use super::text::MlText;
use crate::eplan::nets::{NetComparison, compare};
use crate::eplan::symbols::SymbolMapper;
use crate::report::Report;
use crate::sheets::ApplyError;

/// Choices for reading the file.
#[derive(Debug, Clone)]
pub struct PxfOptions {
    /// Language of titles and type texts (`en_US`); another language is used
    /// when this one is missing.
    pub lang: String,
    /// Draw the circuit-diagram pages (symbols and wires) as well as
    /// creating the devices. On unless the person asks for the data only.
    pub draw: bool,
}

impl Default for PxfOptions {
    fn default() -> Self {
        Self {
            lang: "en_US".to_string(),
            draw: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct NewPage {
    /// The page number with its suffix (`1`, `12a`); the structure and the
    /// title are kept apart from it.
    name: String,
    title: String,
    structure: DeviceTag,
    /// Index in the file's pages.
    source: usize,
}

/// A location without a plant section: the panel the devices sit in.
fn is_panel_tag(tag: &DeviceTag) -> bool {
    !tag.location.is_empty() && tag.function.is_empty()
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct NewStructure {
    tag: DeviceTag,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct NewDevice {
    tag: DeviceTag,
    description: String,
    kind: DeviceKind,
    manufacturer: String,
    order_number: String,
    type_number: String,
    /// Terminal names, for a strip.
    terminals: Vec<String>,
    /// The name as EPLAN writes it, when KoperCAD's tag had to differ.
    eplan_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct NewCable {
    tag: DeviceTag,
    description: String,
    cores: Vec<String>,
    eplan_name: Option<String>,
}

/// A free text on a drawn page.
#[derive(Debug, Clone)]
struct NewText {
    page: usize,
    text: String,
    at: Point,
    height: Option<f64>,
    rotation: Rotation,
}

/// What an import would do.
#[derive(Debug, Clone)]
pub struct PxfPlan {
    structures: Vec<NewStructure>,
    pages: Vec<NewPage>,
    drawing: Drawing,
    /// Free texts of the drawn pages.
    texts: Vec<NewText>,
    /// Lines, boxes and arcs, as the background drawing of each page.
    graphics: BTreeMap<usize, PageGraphics>,
    /// Mounting plate sheets: the cabinet layout.
    layouts: Vec<LayoutSheet>,
    devices: Vec<NewDevice>,
    cables: Vec<NewCable>,
    /// Tags the file has that the project already holds.
    pub existing: Vec<String>,
    /// Name and description for a project that is still empty.
    project_info: Option<(String, String)>,
    report: Report,
    revision: u64,
}

/// EPLAN's text angle (radians, counter-clockwise) as the nearest quarter turn.
fn quarter_turns(angle: f64) -> Rotation {
    match (angle / std::f64::consts::FRAC_PI_2)
        .round()
        .rem_euclid(4.0) as u8
    {
        1 => Rotation::R90,
        2 => Rotation::R180,
        3 => Rotation::R270,
        _ => Rotation::R0,
    }
}

/// Property that keeps the name EPLAN gave a device or cable when KoperCAD's
/// tag had to differ (`-K12/3` is `-K12_3`). The device list shows it.
pub const EPLAN_NAME_KEY: &str = "eplan.name";

fn parse_tag(s: &str) -> Option<DeviceTag> {
    DeviceTag::parse(s).ok().filter(|t| !t.product.is_empty())
}

/// Which EPLAN names became which KoperCAD tag. Two different EPLAN names that
/// end up as one tag (`-K12/3` and `-K12_3`) would merge silently, so every
/// device is checked against the original names, renamed or not.
#[derive(Default)]
struct RenameLog {
    first: BTreeMap<String, String>,
    /// Original names that had to change.
    renamed: BTreeSet<String>,
    /// Original names that met a different original under the same tag.
    clashes: BTreeSet<String>,
}

impl RenameLog {
    fn record(&mut self, tag: &str, original: String, renamed: bool) {
        if renamed {
            self.renamed.insert(original.clone());
        }
        let first = self
            .first
            .entry(tag.to_string())
            .or_insert_with(|| original.clone());
        if *first != original {
            self.clashes.insert(original);
        }
    }
}

/// Core numbers: numbers first in numeric order, then text. A total order even
/// when one cable mixes both (a plain number-or-text compare is not
/// transitive and panics the sort).
fn core_order(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    match (a.parse::<u64>(), b.parse::<u64>()) {
        (Ok(x), Ok(y)) => x.cmp(&y).then_with(|| a.cmp(b)),
        (Ok(_), Err(_)) => Ordering::Less,
        (Err(_), Ok(_)) => Ordering::Greater,
        (Err(_), Err(_)) => a.cmp(b),
    }
}

/// A tag written the way [`DeviceTag`] writes it, so a cable and its cores
/// meet under one spelling.
fn canonical(full: &str) -> String {
    parse_tag(full).map_or_else(|| full.to_string(), |t| t.to_string())
}

/// Compares `file` with `project`.
pub fn plan_pxf(project: &Project, file: &PxfFile, opts: &PxfOptions) -> PxfPlan {
    let have_structure: BTreeSet<String> =
        project.structures().map(|s| s.tag.to_string()).collect();
    let have_device: BTreeSet<String> = project
        .devices()
        .map(|d| d.tag.to_string())
        .chain(project.cables().map(|c| c.tag.to_string()))
        .collect();
    let have_page: BTreeSet<(String, String)> = project
        .pages()
        .map(|p| (p.structure.to_string(), p.name.clone()))
        .collect();

    let structures = plan_structures(file, &have_structure);
    let pages = plan_pages(file, opts, &have_page);
    let mut found = plan_devices(file, opts, &have_device);
    let cores = attach_cores(file, &have_device, &mut found);

    // The report: what this plan carries, then what the format part leaves.
    let mut report = Report::default();
    let terminals: usize = found.devices.iter().map(|d| d.terminals.len()).sum();
    let strips = found
        .devices
        .iter()
        .filter(|d| d.kind == DeviceKind::TerminalStrip)
        .count();
    report.moved("sections and locations", structures.len());
    let created: BTreeSet<usize> = pages.pages.iter().map(|p| p.source).collect();
    let drawn = draw_parts(file, opts, &created);
    report_counts(&mut report, &pages, &found, (terminals, strips));
    let file_report = file.report();
    report.lossy.extend(
        file_report
            .lossy
            .iter()
            .filter(|l| l.what != "other objects")
            .cloned(),
    );
    if opts.draw {
        report_drawn(&mut report, project, file, &found.devices, &drawn);
    } else {
        report_undrawn(&mut report, file, found.placements);
    }
    report_tail(
        &mut report,
        file,
        &file_report,
        (&found, &cores, pages.existing),
    );

    let project_info = project_info_of(project, file, opts);
    if let Some((n, _)) = &project_info {
        report.note(format!("Project name set from the file: {n}."));
    }

    let mut plan = PxfPlan {
        structures,
        pages: pages.pages,
        drawing: drawn.drawing,
        texts: drawn.texts,
        graphics: drawn.graphics,
        layouts: drawn.layouts,
        devices: found.devices,
        cables: found.cables,
        existing: found.existing,
        project_info,
        report,
        revision: project.revision(),
    };
    add_net_check(&mut plan, project);
    plan
}

/// What the sections and locations of the file add to the project.
fn plan_structures(file: &PxfFile, have_structure: &BTreeSet<String>) -> Vec<NewStructure> {
    // Sections and locations, from the pages and from every tag.
    let mut wanted: BTreeSet<String> = BTreeSet::new();
    let mut note_structure = |function: &str, location: &str| {
        let f = function.trim_start_matches('=');
        let l = location.trim_start_matches('+');
        if !f.is_empty() {
            wanted.insert(format!("={f}"));
        }
        if !l.is_empty() {
            wanted.insert(format!("+{l}"));
        }
    };
    for p in &file.pages {
        note_structure(&p.function, &p.location);
    }
    for d in &file.devices {
        note_structure(&d.tag.function, &d.tag.location);
    }
    wanted
        .into_iter()
        .filter(|s| !have_structure.contains(s))
        .filter_map(|s| DeviceTag::parse(&s).ok())
        .map(|tag| NewStructure { tag })
        .collect()
}

/// The pages the import would add, and how many it leaves out.
struct PagePlan {
    pages: Vec<NewPage>,
    /// Pages whose name the project already has.
    existing: usize,
    /// Generated report pages, which are not carried.
    report_pages: usize,
}

/// Pages: one empty page per EPLAN page.
fn plan_pages(
    file: &PxfFile,
    opts: &PxfOptions,
    have_page: &BTreeSet<(String, String)>,
) -> PagePlan {
    let mut pages = Vec::new();
    let mut page_names: BTreeSet<(String, String)> = BTreeSet::new();
    let mut pages_existing = 0usize;
    let mut report_pages = 0usize;
    for (pi, p) in file.pages.iter().enumerate() {
        if p.class() == PageClass::Report {
            report_pages += 1;
            continue;
        }
        let function = p.function.trim_start_matches('=');
        let location = p.location.trim_start_matches('+');
        let mut structure = String::new();
        if !function.is_empty() {
            structure.push('=');
            structure.push_str(function);
        }
        if !location.is_empty() {
            structure.push('+');
            structure.push_str(location);
        }
        let structure = DeviceTag::parse(&structure).unwrap_or_default();
        let name = format!("{}{}", p.number, p.suffix);
        let key = (structure.to_string(), name.clone());
        if have_page.contains(&key) || !page_names.insert(key) {
            pages_existing += 1;
        } else {
            pages.push(NewPage {
                name,
                title: p.title.get(&opts.lang).to_string(),
                structure,
                source: pi,
            });
        }
    }
    PagePlan {
        pages,
        existing: pages_existing,
        report_pages,
    }
}

/// The devices and cables the import would add, in file order, with what it counted on the way.
struct DevicePlan {
    devices: Vec<NewDevice>,
    cables: Vec<NewCable>,
    cable_at: BTreeMap<String, usize>,
    cable_of_id: BTreeMap<ObjId, usize>,
    /// Tags the project already holds, left as they are.
    existing: Vec<String>,
    unreadable: usize,
    placements: usize,
    repeats: usize,
    renames: RenameLog,
}

/// One logical device per tag, in file order.
fn plan_devices(file: &PxfFile, opts: &PxfOptions, have_device: &BTreeSet<String>) -> DevicePlan {
    let mut existing = Vec::new();
    let mut unreadable = 0usize;
    let mut devices: Vec<NewDevice> = Vec::new();
    let mut strip_at: BTreeMap<String, usize> = BTreeMap::new();
    let mut device_at: BTreeMap<String, usize> = BTreeMap::new();
    let mut cable_at: BTreeMap<String, usize> = BTreeMap::new();
    let mut cable_of_id: BTreeMap<ObjId, usize> = BTreeMap::new();
    let mut cables: Vec<NewCable> = Vec::new();
    let mut seen_existing: BTreeSet<String> = BTreeSet::new();
    let mut placements = 0usize;
    let mut repeats = 0usize;
    let mut renames = RenameLog::default();

    for d in &file.devices {
        let full = d.tag.full();
        let Some(tag) = parse_tag(&full) else {
            unreadable += 1;
            continue;
        };
        let text = tag.to_string();
        renames.record(&text, d.tag.original(), d.tag.is_renamed());
        if have_device.contains(&text) {
            if seen_existing.insert(text.clone()) {
                existing.push(text);
            }
            continue;
        }
        placements += 1;
        match d.role {
            DeviceRole::Terminal => {
                // A device whose connection points carry terminal texts is one
                // device with terminals, not a second object with the same tag.
                let idx = *device_at.get(&text).unwrap_or(&usize::MAX);
                let idx = if idx != usize::MAX {
                    idx
                } else {
                    *strip_at.entry(text.clone()).or_insert_with(|| {
                        let (manufacturer, type_number) = split_part_number(&d.part_number);
                        devices.push(NewDevice {
                            tag,
                            description: String::new(),
                            kind: DeviceKind::TerminalStrip,
                            manufacturer: manufacturer.to_string(),
                            order_number: String::new(),
                            type_number: type_number.to_string(),
                            terminals: Vec::new(),
                            eplan_name: d.tag.is_renamed().then(|| d.tag.original()),
                        });
                        devices.len() - 1
                    })
                };
                // Only a terminal strip holds terminals in KoperCAD.
                devices[idx].kind = DeviceKind::TerminalStrip;
                let name = d.terminal_text.trim().to_string();
                if !name.is_empty() && !devices[idx].terminals.contains(&name) {
                    devices[idx].terminals.push(name);
                }
            }
            DeviceRole::Cable => {
                if let Entry::Vacant(slot) = cable_at.entry(text) {
                    slot.insert(cables.len());
                    if let Some(id) = d.id {
                        cable_of_id.insert(id, cables.len());
                    }
                    cables.push(NewCable {
                        tag,
                        description: MlText::parse(&d.cable_text).get(&opts.lang).to_string(),
                        cores: Vec::new(),
                        eplan_name: d.tag.is_renamed().then(|| d.tag.original()),
                    });
                } else {
                    repeats += 1;
                }
            }
            DeviceRole::Device => {
                if let Some(&i) = strip_at.get(&text) {
                    // The terminals of this tag came first: same device.
                    let (manufacturer, type_number) = split_part_number(&d.part_number);
                    let dev = &mut devices[i];
                    if dev.description.is_empty() {
                        dev.description = d.type_text.get(&opts.lang).to_string();
                    }
                    if dev.order_number.is_empty() {
                        dev.order_number = type_number.to_string();
                        if dev.manufacturer.is_empty() {
                            dev.manufacturer = manufacturer.to_string();
                        }
                    }
                    device_at.entry(text).or_insert(i);
                    repeats += 1;
                } else if let Entry::Vacant(slot) = device_at.entry(text) {
                    slot.insert(devices.len());
                    let (manufacturer, type_number) = split_part_number(&d.part_number);
                    devices.push(NewDevice {
                        tag,
                        description: d.type_text.get(&opts.lang).to_string(),
                        kind: DeviceKind::General,
                        manufacturer: manufacturer.to_string(),
                        order_number: type_number.to_string(),
                        type_number: type_number.to_string(),
                        terminals: Vec::new(),
                        eplan_name: d.tag.is_renamed().then(|| d.tag.original()),
                    });
                } else {
                    repeats += 1;
                }
            }
        }
    }
    DevicePlan {
        devices,
        cables,
        cable_at,
        cable_of_id,
        existing,
        unreadable,
        placements,
        repeats,
        renames,
    }
}

/// How the cores found their cable.
struct CoreCounts {
    orphan: usize,
    of_existing: usize,
    by_id: usize,
}

/// Cores go to their cable by tag, in core-number order.
fn attach_cores(
    file: &PxfFile,
    have_device: &BTreeSet<String>,
    found: &mut DevicePlan,
) -> CoreCounts {
    let DevicePlan {
        cable_at,
        cable_of_id,
        cables,
        ..
    } = found;
    let mut orphan_cores = 0usize;
    let mut cores_of_existing = 0usize;
    let mut core_numbers: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    let mut cores_by_id = 0usize;
    for c in &file.cores {
        // The core's own reference to its cable beats the tag, which a core
        // may carry without the function level.
        let by_id = c.cable_ref.and_then(|r| cable_of_id.get(&r)).copied();
        let found = by_id.or_else(|| cable_at.get(&canonical(&c.cable.full())).copied());
        if by_id.is_some() {
            cores_by_id += 1;
        }
        match found {
            Some(i) => {
                let n = c.number.trim().to_string();
                let list = core_numbers.entry(i).or_default();
                if !n.is_empty() && !list.contains(&n) {
                    list.push(n);
                }
            }
            None if have_device.contains(&canonical(&c.cable.full())) => cores_of_existing += 1,
            None => orphan_cores += 1,
        }
    }
    for (i, mut list) in core_numbers {
        list.sort_by(|a, b| core_order(a, b));
        cables[i].cores = list;
    }
    CoreCounts {
        orphan: orphan_cores,
        of_existing: cores_of_existing,
        by_id: cores_by_id,
    }
}

/// What drawing the circuit-diagram pages makes.
struct Drawn {
    drawing: Drawing,
    texts: Vec<NewText>,
    graphics: BTreeMap<usize, PageGraphics>,
    gstats: graphics::GraphicsStats,
    layouts: Vec<LayoutSheet>,
    /// Mounting plate sheets that show a cabinet already placed.
    layout_options: usize,
    layout_skipped: Vec<String>,
}

/// The drawings, free texts, background graphics and cabinet sheets of the pages that are created.
fn draw_parts(file: &PxfFile, opts: &PxfOptions, created: &BTreeSet<usize>) -> Drawn {
    let drawing = if opts.draw {
        draw(file, &SymbolMapper::new(novo_symbols::Pack::Iec), created)
    } else {
        Drawing::default()
    };
    let texts: Vec<NewText> = if opts.draw {
        file.texts
            .iter()
            .filter_map(|t| {
                let (page, (x, y)) = (t.page?, t.position?);
                let text = t.text.get(&opts.lang).trim().to_string();
                (created.contains(&page) && !text.is_empty()).then(|| NewText {
                    page,
                    text,
                    at: Point::new(x, super::draw::PAGE_HEIGHT - y),
                    height: t.height,
                    rotation: quarter_turns(t.angle),
                })
            })
            .collect()
    } else {
        Vec::new()
    };
    let (graphics, gstats) = if opts.draw {
        graphics::build(&file.shapes, created)
    } else {
        Default::default()
    };
    let mut layout_options = 0usize;
    let mut layout_skipped: Vec<String> = Vec::new();
    let layouts: Vec<LayoutSheet> = if opts.draw {
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        let (sheets, skipped) = read_sheets(file);
        layout_skipped = skipped;
        for l in sheets.into_iter().filter(|l| created.contains(&l.page)) {
            // Layout options A, B and C show the same cabinet: the first is placed.
            if seen.insert(l.location.clone()) {
                out.push(l);
            } else {
                layout_options += 1;
            }
        }
        out
    } else {
        Vec::new()
    };
    Drawn {
        drawing,
        texts,
        graphics,
        gstats,
        layouts,
        layout_options,
        layout_skipped,
    }
}

/// The report lines for what the plan carries.
fn report_counts(
    report: &mut Report,
    pages: &PagePlan,
    found: &DevicePlan,
    (terminals, strips): (usize, usize),
) {
    report.moved("pages", pages.pages.len());
    report.lost(
        "generated report pages",
        pages.report_pages,
        "contents, parts and terminal lists EPLAN generated; KoperCAD generates its own from the data",
    );
    report.moved("devices", found.devices.len() - strips);
    report.moved("terminal strips", strips);
    report.moved("terminals", terminals);
    report.moved("cables", found.cables.len());
    report.moved(
        "cable cores",
        found.cables.iter().map(|c| c.cores.len()).sum::<usize>(),
    );
}

/// The report lines of the drawn pages: symbols, wires, texts, graphics, cabinet sheets.
fn report_drawn(
    report: &mut Report,
    project: &Project,
    file: &PxfFile,
    devices: &[NewDevice],
    drawn: &Drawn,
) {
    let Drawn {
        drawing,
        texts,
        graphics,
        gstats,
        layouts,
        layout_options,
        layout_skipped,
    } = drawn;
    let layout_options = *layout_options;
    let st = &drawing.stats;
    report.moved("symbols drawn", drawing.symbols.len());
    report.moved("wires", st.wires);
    report.lost(
        "symbol drawings",
        st.unplaced,
        "the file's library does not explain them, so they are not placed",
    );
    report.moved("free texts", texts.len());
    let shown: usize = graphics.values().map(|g| g.shapes).sum();
    report.moved("lines, rectangles, arcs and location boxes", shown);
    report.lost(
        "lines outside the sheet",
        gstats.outside,
        "the height index marks at the sheet edge; KoperCAD draws its own frame",
    );
    report.lost(
        "page drawings that are too large",
        gstats.too_large.len(),
        "more geometry than a page background can hold",
    );
    if shown > 0 {
        report.note(format!(
                "Lines, rectangles, arcs and {} location boxes sit in the background drawing of {} pages (View > Show or hide the DXF background), grey and thin: positions and sizes are exact, pen widths and dash patterns are not carried.",
                gstats.location_boxes, gstats.pages
            ));
    }
    if layout_options > 0 {
        report.note(format!(
                "{layout_options} more mounting plate sheets show a cabinet that is already placed (layout options); they stay as drawings and are not placed a second time."
            ));
    }
    for n in layout_skipped {
        report.note(n.clone());
    }
    // Devices the project already holds are placed too (see layout_apply).
    let device_tags: Vec<DeviceTag> = devices
        .iter()
        .map(|d| d.tag.clone())
        .chain(project.devices().map(|d| d.tag.clone()))
        .collect();
    // Devices with neither a footprint from a mounting plate sheet nor a
    // part that has a size: the cabinet view uses its default for them.
    let catalog_size: std::collections::BTreeSet<(String, String)> = project
        .parts()
        .filter(|p| {
            ["width_mm", "height_mm"]
                .iter()
                .all(|k| p.properties.contains_key(*k))
        })
        .map(|p| (p.manufacturer.clone(), p.order_number.clone()))
        .collect();
    let no_footprint = devices
        .iter()
        .filter(|d| d.kind != DeviceKind::TerminalStrip)
        .filter(|d| {
            !layouts
                .iter()
                .any(|l| super::layout_apply::covers(l, &d.tag))
        })
        .filter(|d| {
            d.order_number.is_empty()
                || !catalog_size.contains(&(d.manufacturer.clone(), d.order_number.clone()))
        })
        .count();
    report.guess(
            "devices without a footprint",
            no_footprint,
            "neither the export nor the catalog gives a size, so the cabinet view uses its default footprint until a parts import fills it in",
        );
    for l in layouts {
        let missing = super::layout_apply::unmatched(l, &device_tags);
        report.note(format!(
                "Cabinet +{}: {} {:.0} x {:.0} mm plate from the mounting plate sheet, {} rails, {} ducts, {} devices placed.",
                l.location, l.cabinet, l.width, l.height, l.rails.len(), l.ducts.len(), l.devices.len() - missing
            ));
        report.guess(
            format!("device footprints on +{}", l.location),
            l.devices.len() - missing,
            "the outlines drawn on the mounting plate sheet, not the parts' own data",
        );
        report.guess(
            format!("rails and ducts on +{}", l.location),
            l.rails.len() + l.ducts.len(),
            "read from the rectangles drawn on the sheet",
        );
        if missing > 0 {
            report.note(format!(
                    "Cabinet +{}: {missing} {} drawn on the mounting plate sheet could not be placed because the project has no device with that name in this location.",
                    l.location,
                    if missing == 1 { "device" } else { "devices" }
                ));
        }
        for n in &l.notes {
            report.note(n.clone());
        }
    }
    report.lost(
        "free texts",
        file.texts.len() - texts.len(),
        "empty, or on a page that is not drawn",
    );
    let mut drawn = vec![format!("{} circuit-diagram pages", st.pages)];
    for (n, what) in [
        (st.art_symbols, "symbols drawn with EPLAN's own artwork"),
        (
            st.library_symbols,
            "symbols meaning a KoperCAD library symbol",
        ),
        (st.box_symbols, "devices drawn as labelled boxes"),
        (
            st.interruptions,
            "interruption points (links between pages)",
        ),
        (st.wires, "wires"),
    ] {
        if n > 0 {
            drawn.push(format!("{n} {what}"));
        }
    }
    report.note(format!(
            "Drawn: {}. Symbols the export draws keep EPLAN's artwork and pin positions; the others are KoperCAD's nearest match (a box where none fits); positions, pin counts, tags and which points are one net come from the file, so the nets are the ones EPLAN has. Wires and junctions are the runs and nodes of the file.",
            drawn.join(", ")
        ));
    report.note(format!(
        "Connection points checked against the file: {} of {} are where the file has them.",
        st.pins_checked - st.pins_off,
        st.pins_checked
    ));
    if !st.no_art_functions.is_empty() {
        let list: Vec<String> = st
            .no_art_functions
            .iter()
            .map(|(f, n)| format!("{f} x{n}"))
            .collect();
        report.note(format!(
            "No drawing for these in the export, so KoperCAD's symbol or a box stands in: {}.",
            list.join(", ")
        ));
    }
    if !st.box_functions.is_empty() {
        let list: Vec<String> = st
            .box_functions
            .iter()
            .map(|(f, n)| format!("{f} x{n}"))
            .collect();
        report.note(format!("Drawn as boxes: {}.", list.join(", ")));
    }
    for ((function, letters, pins, ports), n) in &st.box_kinds {
        report.note(format!(
                "Box kind: function \"{function}\"; tag letters \"{letters}\"; pins [{}]; {ports} connection points in the library symbol; x{n}.",
                pins.join("|")
            ));
    }
    report.guess(
        "symbols drawn as labelled boxes",
        st.box_symbols,
        "no KoperCAD symbol has that function and pin count; the pins are where EPLAN has them",
    );
    let loose: Vec<String> = st
        .loose_functions
        .iter()
        .map(|(f, n)| format!("{f} x{n}"))
        .collect();
    report.guess(
            "symbols matched loosely",
            st.loose,
            format!(
                "same function, another variant of the library symbol, so the connection points may be off: {}",
                loose.join(", ")
            ),
        );
    report.note(format!(
            "{} wires run along the runs and nodes the file implies: corners at its nodes, {} junctions where three or more runs meet.",
            st.wires, st.junctions
        ));
    report.lost(
            "connection dots without a third run",
            st.dots_dropped,
            "a node that only one or two runs reach is a corner or a stub, not a junction; a dot there would be a connection with nothing on it",
        );
    report.guess(
            "busbar rails",
            st.busbar_rails,
            "the file holds no line between the connection points of a busbar; the points of one potential inside the busbar frame (L1.1, L1.4, ...) are joined left to right, as EPLAN shows them",
        );
    for (what, n) in &st.issues {
        report.note(format!("Net check: {n} {what}."));
    }
}

/// The report lines when drawing was switched off.
fn report_undrawn(report: &mut Report, file: &PxfFile, placements: usize) {
    report.lost(
        "symbol drawings",
        placements,
        "drawing was switched off; pages are created empty",
    );
    report.lost(
        "texts",
        file.texts.len(),
        "free texts need a place on a drawn page",
    );
    report.lost(
        "interruption points",
        file.interruptions.len(),
        "they become cross references once the pages are drawn",
    );
}

/// The report lines about renames, cores, repeats and what the project already holds.
fn report_tail(
    report: &mut Report,
    file: &PxfFile,
    file_report: &Report,
    (found, cores, pages_existing): (&DevicePlan, &CoreCounts, usize),
) {
    let (unreadable, repeats) = (found.unreadable, found.repeats);
    let (orphan_cores, cores_by_id, cores_of_existing) =
        (cores.orphan, cores.by_id, cores.of_existing);
    let (renames, existing) = (&found.renames, &found.existing);
    if let Some(l) = file_report.lossy.iter().find(|l| l.what == "other objects") {
        report.lossy.push(l.clone());
    }
    report.guess(
        "tags renamed",
        renames.renamed.len(),
        "EPLAN names such as -K12/3 hold a character KoperCAD tags do not allow; it is written as _ (-K12_3), the same everywhere",
    );
    report.lost(
        "devices whose renamed tag meets another",
        renames.clashes.len(),
        "two different EPLAN tags became the same KoperCAD tag after renaming",
    );
    report.lost(
        "devices with a tag KoperCAD cannot read",
        unreadable,
        "the tag has characters or levels KoperCAD tags do not allow",
    );
    report.lost(
        "cable cores without a cable",
        orphan_cores,
        "the core names a cable that is not in the file",
    );
    if cores_by_id > 0 {
        report.note(format!(
            "{cores_by_id} cable cores were tied to their cable by the reference the file stores (exact), not by tag."
        ));
    }
    if cores_of_existing > 0 {
        report.note(format!(
            "{cores_of_existing} cable cores belong to cables that already exist and were skipped."
        ));
    }
    if repeats > 0 {
        report.note(format!(
            "{repeats} repeated drawings of the same tag became one device each."
        ));
    }
    if pages_existing > 0 {
        report.note(format!(
            "{pages_existing} pages have the name of a page that exists and were skipped."
        ));
    }
    if !existing.is_empty() {
        report.note(format!(
            "Already in the project and left as they are: {}.",
            existing.join(", ")
        ));
    }
    for n in &file.notes {
        report.note(n.clone());
    }
    if file.header.kind == PxfKind::PageMacro {
        report.note("A page macro: its pages are added to the project like a project's.");
    }
}

/// The project name from the file, only for a project that holds no device yet.
fn project_info_of(
    project: &Project,
    file: &PxfFile,
    opts: &PxfOptions,
) -> Option<(String, String)> {
    project
        .devices()
        .next()
        .is_none()
        .then(|| {
            let t = file.project.title.get(&opts.lang);
            let n = file.project.number.trim();
            let name = match (n.is_empty(), t.is_empty()) {
                (false, false) => format!("{n} {t}"),
                (false, true) => n.to_string(),
                (true, false) => t.to_string(),
                (true, true) => String::new(),
            };
            (name, t.to_string())
        })
        .filter(|(n, _)| !n.is_empty())
}

/// Draws the pages on a copy of the project and says whether its nets equal EPLAN's.
fn add_net_check(plan: &mut PxfPlan, project: &Project) {
    if !plan.drawing.symbols.is_empty()
        && let Ok(Some((_, _, Some(c)))) = plan.apply_checked(&mut Document::new(project.clone()))
    {
        let agree = c
            .compared
            .saturating_sub(c.import_only.len() + c.project_only.len());
        plan.report.note(if c.agrees() {
            format!(
                "Net check: KoperCAD's own nets of the drawn pages equal the nets EPLAN's rules give, over {} connection points.",
                c.compared
            )
        } else {
            format!(
                "Net check: KoperCAD's own nets agree with EPLAN's rules over {agree} of {} connection points; {} pairs EPLAN joins are apart and {} pairs KoperCAD joins (same-name terminals, names used more than twice) EPLAN keeps apart.",
                c.compared,
                c.import_only.len(),
                c.project_only.len()
            )
        });
    }
}

impl PxfPlan {
    /// How many records the import would create (terminals and cores included).
    pub fn creates(&self) -> usize {
        self.structures.len()
            + self.pages.len()
            + self.drawing.symbols.len()
            + self.drawing.wires.len()
            + self.texts.len()
            + self.graphics.len()
            + self.layouts.len()
            + self.drawing.junctions.len()
            + self.drawing.stats.box_symbols
            + self
                .devices
                .iter()
                .map(|d| 1 + d.terminals.len())
                .sum::<usize>()
            + self.cables.len()
    }

    pub fn is_empty(&self) -> bool {
        self.creates() == 0
    }

    /// The nets EPLAN's rules give for what is drawn (the reference that
    /// verification compares KoperCAD's own nets with).
    pub fn recon(&self) -> &crate::eplan::nets::ReconNets {
        &self.drawing.recon
    }

    /// Which drawn pin each file point became: `(symbol index, pin index)`,
    /// the symbol index counting in drawing order.
    pub fn drawn_pins(
        &self,
    ) -> impl Iterator<Item = (&crate::eplan::nets::PinKey, usize, u16)> + '_ {
        self.drawing.keys.iter().map(|(k, &(si, pin))| (k, si, pin))
    }

    /// The index in the file's pages of each page the import creates, in the
    /// order the pages are created (so the nth new page of a fresh project is
    /// `page_sources()[n]`; the file's page index is also its PDF page).
    pub fn page_sources(&self) -> Vec<usize> {
        self.pages.iter().map(|p| p.source).collect()
    }

    /// Where the file has the point `key`, in page millimetres with y down:
    /// compare with where the drawn symbol's pin ended up.
    pub fn file_position(&self, key: &crate::eplan::nets::PinKey) -> Option<(f64, f64)> {
        self.drawing.file_at.get(key).map(|p| (p.x, p.y))
    }

    /// The library key of the `index`th drawn symbol, and how many there are.
    pub fn drawn_symbol_key(&self, index: usize) -> Option<&str> {
        self.drawing.symbols.get(index).map(|s| s.key.as_str())
    }

    pub fn drawn_symbol_count(&self) -> usize {
        self.drawing.symbols.len()
    }

    pub fn report(&self) -> &Report {
        &self.report
    }

    pub fn summary(&self) -> String {
        self.report.summary()
    }

    /// Adds a note to the report the person reads before applying.
    pub fn note(&mut self, text: impl Into<String>) {
        self.report.note(text);
    }

    /// Creates everything as one undo step; returns how many records.
    pub fn apply(&self, doc: &mut Document) -> Result<usize, ApplyError> {
        Ok(self.apply_with_changes(doc)?.map_or(0, |(n, _)| n))
    }

    /// Like [`apply`](Self::apply), and hands back the changes so the app can
    /// refresh what it draws. `None` when there was nothing to add.
    pub fn apply_with_changes(
        &self,
        doc: &mut Document,
    ) -> Result<Option<(usize, ChangeSet)>, ApplyError> {
        Ok(self.apply_checked(doc)?.map(|(n, c, _)| (n, c)))
    }

    /// Like [`apply_with_changes`](Self::apply_with_changes), and also says
    /// whether KoperCAD's own nets of what was drawn agree with the nets
    /// EPLAN's rules gave (`None` when nothing was drawn).
    pub fn apply_checked(
        &self,
        doc: &mut Document,
    ) -> Result<Option<(usize, ChangeSet, Option<NetComparison>)>, ApplyError> {
        if doc.project().revision() != self.revision {
            return Err(ApplyError::Outdated);
        }
        if self.is_empty() {
            return Ok(None);
        }
        let mut check = None;
        let (created, changes) = doc.transact("Import EPLAN project", |tx| {
            let mut created = 0usize;
            if let Some((name, description)) = &self.project_info {
                tx.set_info(|i| {
                    i.name = name.clone();
                    i.description = description.clone();
                })?;
            }
            for s in &self.structures {
                // A location that holds pages or devices is a panel.
                tx.add_structure(s.tag.clone(), "", is_panel_tag(&s.tag))?;
                created += 1;
            }
            let mut page_ids = BTreeMap::new();
            for p in &self.pages {
                let id = tx.add_page(p.name.clone())?;
                tx.update::<novo_core::Page>(id, |page| {
                    page.title = p.title.clone();
                    page.structure = p.structure.clone();
                })?;
                page_ids.insert(p.source, id);
                created += 1;
                if let Some(g) = self.graphics.get(&p.source) {
                    tx.update::<novo_core::Page>(id, |page| {
                        for (k, v) in &g.properties {
                            page.properties.insert((*k).to_string(), v.clone());
                        }
                    })?;
                    created += g.shapes;
                }
            }
            let mut device_ids: BTreeMap<String, DeviceId> = BTreeMap::new();
            let mut terminal_ids: BTreeMap<(String, String), TerminalId> = BTreeMap::new();
            let mut parts: BTreeMap<(String, String), PartId> = tx
                .project()
                .parts()
                .map(|p| ((p.manufacturer.clone(), p.order_number.clone()), p.id))
                .collect();
            for d in &self.devices {
                let id = tx.add_device_of_kind(d.tag.clone(), d.description.clone(), d.kind)?;
                device_ids.insert(d.tag.to_string(), id);
                created += 1;
                if let Some(name) = &d.eplan_name {
                    tx.set_property(id, EPLAN_NAME_KEY, Some(Value::from(name.clone())))?;
                }
                if !d.order_number.is_empty() {
                    let key = (d.manufacturer.clone(), d.order_number.clone());
                    let part = match parts.get(&key) {
                        Some(p) => *p,
                        None => {
                            let p = tx.add_part(&d.manufacturer, &d.order_number)?;
                            if !d.type_number.is_empty() {
                                tx.update::<Part>(p, |part| {
                                    part.type_number = d.type_number.clone()
                                })?;
                            }
                            parts.insert(key, p);
                            p
                        }
                    };
                    tx.assign_part(id, part)?;
                }
                for name in &d.terminals {
                    let t = tx.add_terminal(id, name.clone())?;
                    terminal_ids.insert((d.tag.to_string(), name.clone()), t);
                    created += 1;
                }
            }
            for c in &self.cables {
                let cores = c.cores.iter().map(|n| CableCore::new(n.clone())).collect();
                let id = tx.add_cable(c.tag.clone(), cores)?;
                tx.update::<Cable>(id, |x| x.description = c.description.clone())?;
                if let Some(name) = &c.eplan_name {
                    tx.set_property(id, EPLAN_NAME_KEY, Some(Value::from(name.clone())))?;
                }
                created += 1;
            }
            created += self.draw_pages(tx, &page_ids, &device_ids, &terminal_ids, &mut check)?;
            created += super::layout_apply::place_sheets(tx, &self.layouts, &device_ids)?;
            Ok(created)
        })?;
        Ok(Some((created, changes, check)))
    }

    /// Places the drawn symbols and their wires; returns how many records.
    fn draw_pages(
        &self,
        tx: &mut novo_core::Tx<'_>,
        page_ids: &BTreeMap<usize, novo_core::PageId>,
        device_ids: &BTreeMap<String, DeviceId>,
        terminal_ids: &BTreeMap<(String, String), TerminalId>,
        check: &mut Option<NetComparison>,
    ) -> Result<usize, novo_core::ModelError> {
        let mut created = 0usize;
        // The main function of each device: its best-ranked body, the first
        // on a tie (a coil beats the main contacts of the same device).
        let mut best: BTreeMap<String, (u8, usize)> = BTreeMap::new();
        for (i, s) in self.drawing.symbols.iter().enumerate() {
            if let Role::Device { tag, rank } = &s.role
                && *rank > 0
                && page_ids.contains_key(&s.page)
            {
                let e = best.entry(canonical(tag)).or_insert((0, i));
                if *rank > e.0 {
                    *e = (*rank, i);
                }
            }
        }
        let mut placed: Vec<Option<novo_core::SymbolId>> = Vec::new();
        for (si, s) in self.drawing.symbols.iter().enumerate() {
            let Some(&page) = page_ids.get(&s.page) else {
                placed.push(None);
                continue;
            };
            let role = match &s.role {
                Role::Device { tag, .. } => {
                    let tag = canonical(tag);
                    let is_best = best.get(&tag).is_some_and(|b| b.1 == si);
                    let id = device_ids.get(&tag).copied().or_else(|| {
                        let t = DeviceTag::parse(&tag).ok()?;
                        tx.project().devices_by_tag(&t).first().copied()
                    });
                    match id {
                        Some(device) => SymbolRole::Device {
                            device,
                            main: is_best,
                        },
                        None => SymbolRole::Unassigned,
                    }
                }
                Role::Terminal { strip, name } => {
                    match terminal_ids.get(&(canonical(strip), name.clone())) {
                        Some(&t) => SymbolRole::Terminal { terminals: vec![t] },
                        None => SymbolRole::Unassigned,
                    }
                }
                Role::Interruption(name) => SymbolRole::Interruption { name: name.clone() },
                Role::Plain => SymbolRole::Unassigned,
            };
            let id = tx.place_symbol(
                page,
                s.key.as_str(),
                Placement::at(s.origin),
                s.pins.clone(),
                role,
            )?;
            if !s.bridges.is_empty() || !s.pass_through.is_empty() {
                tx.update::<SymbolInstance>(id, |x| {
                    x.bridges = s.bridges.clone();
                    x.pass_through = s.pass_through.clone();
                })?;
            }
            if let Some(f) = &s.frame {
                tx.update::<SymbolInstance>(id, |x| {
                    let mut set = |k: &str, v: f64| {
                        x.properties
                            .insert(k.to_string(), novo_core::Value::Float(v));
                    };
                    set("box.x0", f.min.x);
                    set("box.y0", f.min.y);
                    set("box.x1", f.max.x);
                    set("box.y1", f.max.y);
                    x.properties
                        .insert("box.dashed".to_string(), novo_core::Value::Bool(f.dashed));
                })?;
            }
            if let Some(art) = &s.art {
                tx.update::<SymbolInstance>(id, |x| {
                    x.properties.insert(
                        novo_symbols::drawn::ART_PROPERTY.to_string(),
                        Value::Text(art.clone()),
                    );
                })?;
            }
            if !s.label.is_empty() {
                // Boxes carry no artwork of their own: name the function inside.
                tx.add_text(
                    page,
                    TextContent::Literal {
                        text: s.label.clone(),
                    },
                    // The placeholder body is centred on the origin.
                    TextPlacement {
                        anchor: TextAnchor::MiddleCenter,
                        offset: s.frame.map_or(Point::new(0.0, 0.0), |f| f.centre()),
                        ..Default::default()
                    },
                    Some(id.into()),
                )?;
                created += 1;
            }
            placed.push(Some(id));
            created += 1;
        }
        let mut junction_ids = Vec::with_capacity(self.drawing.junctions.len());
        for (pg, at) in &self.drawing.junctions {
            junction_ids.push(match page_ids.get(pg) {
                Some(&page) => {
                    created += 1;
                    Some(tx.add_junction(page, *at)?)
                }
                None => None,
            });
        }
        for t in &self.texts {
            let Some(&page) = page_ids.get(&t.page) else {
                continue;
            };
            let id = tx.add_text(
                page,
                TextContent::Literal {
                    text: t.text.clone(),
                },
                TextPlacement {
                    offset: t.at,
                    rotation: t.rotation,
                    ..Default::default()
                },
                None,
            )?;
            if let Some(h) = t.height {
                tx.set_text(id, None, Some(h))?;
            }
            created += 1;
        }
        let endpoint = |e: DrawnEnd| match e {
            DrawnEnd::Pin(si, pin) => placed
                .get(si)
                .copied()
                .flatten()
                .map(|s| Endpoint::pin(s, pin)),
            DrawnEnd::Junction(j) => junction_ids
                .get(j)
                .copied()
                .flatten()
                .map(|j| Endpoint::Junction { junction: j }),
        };
        for w in &self.drawing.wires {
            let (Some(a), Some(b)) = (endpoint(w.from), endpoint(w.to)) else {
                continue;
            };
            let id = tx.connect(a, b)?;
            if !w.route.is_empty() {
                tx.update::<Wire>(id, |x| x.route = w.route.clone())?;
            }
            created += 1;
        }
        if !placed.is_empty() {
            let netlist = tx.project().netlist();
            *check = Some(compare(&self.drawing.recon, &netlist, |k| {
                let &(si, pin) = self.drawing.keys.get(k)?;
                Some(Endpoint::pin((*placed.get(si)?)?, pin))
            }));
        }
        Ok(created)
    }
}

#[cfg(test)]
mod core_order_tests {
    use super::core_order;

    #[test]
    fn a_renamed_tag_meeting_a_plain_one_is_a_clash() {
        let mut log = super::RenameLog::default();
        log.record("-K12_3", "-K12_3".into(), false);
        log.record("-K12_3", "-K12/3".into(), true);
        // The same EPLAN name drawn again is no clash.
        log.record("-K12_3", "-K12/3".into(), true);
        log.record("-K1", "-K1".into(), false);
        assert_eq!(log.renamed.len(), 1);
        assert_eq!(log.clashes.len(), 1);
        assert!(log.clashes.contains("-K12/3"));
        // Order does not matter: the plain name arriving second clashes too.
        let mut log = super::RenameLog::default();
        log.record("-K12_3", "-K12/3".into(), true);
        log.record("-K12_3", "-K12_3".into(), false);
        assert_eq!(log.clashes.len(), 1);
    }

    #[test]
    fn mixed_core_numbers_sort_without_panic() {
        let mut v: Vec<String> = ["10", "9a", "9", "BK", "2", "PE", "09", "A1", "100", "1"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        for _ in 0..50 {
            v.extend(["7", "7b", "70", "x"].map(String::from));
        }
        v.sort_by(|a, b| core_order(a, b));
        assert_eq!(&v[..3], ["1", "2", "7"]);
        assert!(v.windows(2).all(|w| core_order(&w[0], &w[1]).is_le()));
    }
}
