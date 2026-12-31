//! The generic example builder: turns a spec (`novo_examples::spec`) into a project through the
//! drawing [`Kit`], the same editor commands the hand-written examples use. Two builds of one spec
//! give the same project. The enclosure is not in the spec: it is the smallest standard size that
//! holds the placed parts (`novo_layout::sizing::recommend`).
//!
//! Where the user finds a spec-built example: Start centre, the example gallery (the roller door),
//! and `kopercad-cli example build <folder> --output <out.kopercad>`.

use std::collections::BTreeMap;

use crate::spec::{Block, Element, PotentialKind as SpecKind, RungItem, Spec};
use crate::spec_validate::{split_end, validate};
use novo_core::{
    Document, PotentialId, PotentialKind, Result as ModelResult, SymbolId, Tx, WireId,
};
use novo_layout::model::load;
use novo_layout::sizing::{EnclosureCatalog, SizingRequest, recommend};
use novo_layout::sizing_model::sizing_devices;

use crate::gallery::blocks::{self as b, Pots};
use crate::gallery::kit::{
    End, Kit, Parts, add_page, enclosure, fill_sections, size_strip, style_strip, tag,
};

/// Why a spec did not build.
#[derive(Debug)]
pub enum BuildError {
    /// The spec is not fit to build: every problem, one per line.
    Spec(Vec<String>),
    /// The model refused an edit.
    Model(novo_core::ModelError),
    /// No standard enclosure holds the parts.
    NoEnclosure(String),
}

impl std::fmt::Display for BuildError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BuildError::Spec(p) => write!(f, "the spec has problems:\n{}", p.join("\n")),
            BuildError::Model(e) => write!(f, "{e}"),
            BuildError::NoEnclosure(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for BuildError {}

impl From<novo_core::ModelError> for BuildError {
    fn from(e: novo_core::ModelError) -> Self {
        BuildError::Model(e)
    }
}

/// What was chosen for the cabinet, for the report line of the CLI and the gates.
#[derive(Debug, Clone, PartialEq)]
pub struct Built {
    pub changes: novo_core::ChangeSet,
    /// Name of the standard enclosure chosen.
    pub enclosure: String,
    /// Plate fill with that enclosure, 0..1.
    pub fill: Option<f64>,
    /// Every section, the first one included.
    pub sections: Vec<SectionBuilt>,
}

enum Ref {
    Symbol(SymbolId),
    Junction(novo_core::JunctionId),
}

fn kind(k: SpecKind) -> PotentialKind {
    match k {
        SpecKind::Line => PotentialKind::Line,
        SpecKind::Neutral => PotentialKind::Neutral,
        SpecKind::ProtectiveEarth => PotentialKind::ProtectiveEarth,
        SpecKind::DcPositive => PotentialKind::DcPositive,
        SpecKind::DcNegative => PotentialKind::DcNegative,
        SpecKind::Signal => PotentialKind::Signal,
    }
}

/// Builds `spec` into `doc`, which holds only its empty first page, as one undo step.
pub fn build_spec(doc: &mut Document, spec: &Spec) -> Result<Built, BuildError> {
    let problems = validate(spec);
    if !problems.is_empty() {
        return Err(BuildError::Spec(
            problems.iter().map(ToString::to_string).collect(),
        ));
    }
    let mut chosen = None;
    let (result, changes) = doc
        .transact("Open example", |tx: &mut Tx<'_>| {
            let empty: Vec<_> = tx.project().pages().map(|p| p.id).collect();
            for page in empty {
                tx.delete_page(page)?;
            }
            draw(tx, spec, false)?;
            novo_terminals::face_cabinet(tx)?;
            // Channels that show their address get it now that every card has its start.
            let library = novo_symbols::Library::shared(novo_symbols::Pack::Iec);
            novo_plc::sync_address_texts(tx, library)?;
            if spec.example.reports {
                // Feed-through terminals on an earthed net become protective-earth terminals, as the editor does.
                novo_terminals::mark_earthed(tx)?;
                let mut specs = novo_reports::default_generated_pages(tx.project());
                // The titles the crane documentation names its report pages by.
                for g in &mut specs {
                    match g.generator.as_str() {
                        "bom" => g.title = "Parts list".into(),
                        "cables" => g.title = "Cable overview".into(),
                        "plugs" => g.title = "Plug overview".into(),
                        _ => {}
                    }
                }
                // A documentation set in a page group of its own (a crane's) shows the plug overview
                // even without plugs, listing none; a distribution board has no such page to show.
                let documentation = spec
                    .example
                    .pages
                    .iter()
                    .any(|p| !p.structure.starts_with(&spec.example.plant));
                if documentation && !specs.iter().any(|g| g.generator == "plugs") {
                    let next = specs
                        .iter()
                        .filter_map(|g| g.name.parse::<u32>().ok())
                        .max()
                        .map_or(10, |n| (n / 10 + 1) * 10);
                    specs.push(novo_reports::GeneratedPageSpec {
                        generator: "plugs".into(),
                        name: next.to_string(),
                        title: "Plug overview".into(),
                    });
                }
                // A generated crane opens with its cover sheets: title, revisions, structure and
                // project data.
                if spec.example.split_fanouts {
                    specs.insert(
                        0,
                        novo_reports::GeneratedPageSpec {
                            generator: novo_core::FRONT_GENERATOR.into(),
                            name: "00".into(),
                            title: "Front matter".into(),
                        },
                    );
                }
                // The spec's own properties are written later, so it is the spec that is asked.
                if spec.example.split_fanouts
                    && spec
                        .example
                        .properties
                        .contains_key(novo_reports::DESIGN_REPORT_PROPERTY)
                {
                    let next = specs
                        .iter()
                        .filter_map(|g| g.name.parse::<u32>().ok())
                        .max()
                        .map_or(10, |n| (n / 10 + 1) * 10);
                    specs.push(novo_reports::GeneratedPageSpec {
                        generator: novo_reports::DesignReport::ID.into(),
                        name: next.to_string(),
                        title: "Design report".into(),
                    });
                }
                if spec.example.split_fanouts
                    && spec
                        .example
                        .properties
                        .contains_key(novo_reports::CHECKLIST_PROPERTY)
                {
                    let next = specs
                        .iter()
                        .filter_map(|g| g.name.parse::<u32>().ok())
                        .max()
                        .map_or(10, |n| (n / 10 + 1) * 10);
                    specs.push(novo_reports::GeneratedPageSpec {
                        generator: novo_reports::Checklist::ID.into(),
                        name: next.to_string(),
                        title: "Commissioning checklist".into(),
                    });
                }
                novo_reports::add_generated_pages(tx, &specs)?;
            }
            if let Some(mm2) = spec.example.default_mm2 {
                fill_sections(tx, mm2)?;
            }
            chosen = Some(finish_derived(tx, spec));
            Ok(())
        })
        .map_err(BuildError::Model)?;
    let () = result;
    let sections = chosen.expect("the closure ran")?;
    Ok(Built {
        changes,
        enclosure: sections[0].enclosure.clone(),
        fill: sections[0].fill,
        sections,
    })
}

/// [`append_spec`] inside a transaction of the caller, which can add its own edits to the same
/// undo step. `spec` must be valid (`spec_validate::validate`).
pub fn append_into(tx: &mut Tx<'_>, spec: &Spec) -> ModelResult<()> {
    // The width of every terminal strip before the new terminals: a strip that is wider after
    // them has grown.
    let strips_before = strip_widths(tx.project());
    // What the plate already shows, before the new terminals grow a strip: only a fault that the
    // addition itself makes refuses it.
    let faults_before = plate_faults(tx.project(), spec);
    draw(tx, spec, true)?;
    settle(tx)?;
    if let Some(mm2) = spec.example.default_mm2 {
        fill_sections(tx, mm2)?;
    }
    // The new circuits' cables need blocks that hold them, before the strips are placed.
    novo_checks::use_larger_blocks(tx)?;
    place_new_devices(tx, spec, &strips_before, &faults_before)
}

/// What [`append_spec`] added.
#[derive(Debug)]
pub struct Appended {
    pub changes: novo_core::ChangeSet,
    /// The new devices (breakers and loads), to be placed in the cabinet.
    pub devices: Vec<novo_core::DeviceId>,
}

/// Draws `spec` into the project that already holds a drawn example, as one undo step: the new
/// pages, devices, terminals, wires and cables are added to what is there (potentials and terminal
/// strips are found by name and tag). Nothing existing is deleted; devices stay where they are, except terminal strips that grew, which push the following strips along their rail, and new cable entries are added to the enclosure wall. The caller places the
/// new devices in the cabinet and routes them.
pub fn append_spec(doc: &mut Document, spec: &Spec) -> Result<Appended, BuildError> {
    let problems = validate(spec);
    if !problems.is_empty() {
        return Err(BuildError::Spec(
            problems.iter().map(ToString::to_string).collect(),
        ));
    }
    let before: std::collections::BTreeSet<_> = doc.project().devices().map(|d| d.id).collect();
    let (result, changes) = doc
        .transact("Add circuit", |tx: &mut Tx<'_>| append_into(tx, spec))
        .map_err(BuildError::Model)?;
    let () = result;
    let devices = doc
        .project()
        .devices()
        .map(|d| d.id)
        .filter(|id| !before.contains(id))
        .collect();
    Ok(Appended { changes, devices })
}

/// Places the devices that have no place yet in the free room of the plate, below what is there
/// (the planner of Place all, which keeps every placed device where it is), and checks that every
/// wire still has a way. When it does not fit the whole transaction is refused with the smallest
/// stock enclosure that would hold the parts.
fn place_new_devices(
    tx: &mut Tx<'_>,
    spec: &Spec,
    strips_before: &BTreeMap<u64, f64>,
    faults_before: &PlateFaults,
) -> ModelResult<()> {
    let wanted = novo_core::DeviceTag::parse(&spec.example.cabinet)?;
    let Some(cab) = tx
        .project()
        .structures()
        .find(|s| s.tag == wanted)
        .map(|s| s.id)
    else {
        // No cabinet drawn for this project: nothing to place.
        return Ok(());
    };
    // A strip that grew with the new terminals pushes the strips after it along its rail, so they
    // do not overlap; a rail that is then too short is made longer (PW-B-241). Nothing else moves.
    shift_strips_after_growth(tx, cab, strips_before)?;
    let Some(layout) = load(tx.project(), cab) else {
        return Ok(());
    };
    let rules = novo_layout::rules::RuleSet::standard();
    let (plan, _) = novo_layout::autoplan::plan(tx.project(), cab, &layout, &rules);
    if !plan.unplaced.is_empty() {
        let mut catalog = EnclosureCatalog::new();
        catalog.add_starter();
        let request = SizingRequest {
            free_space: spec.cabinet.free_space,
            duct_allowance: spec.cabinet.duct_allowance,
            ambient_max: spec.cabinet.ambient_max_c,
            inside_max: spec.cabinet.inside_max_c,
            ..SizingRequest::default()
        };
        let rec = recommend(&sizing_devices(tx.project(), cab), &catalog, &request);
        let reason = match rec.enclosure {
            Some(size) => format!(
                "the enclosure has no room left for the new devices. The smallest stock enclosure that holds all parts is {}; draw the board again to get it",
                size.name
            ),
            None => "the enclosure has no room left for the new devices and no stock enclosure holds all parts; use a sub-board".to_owned(),
        };
        return Err(novo_core::ModelError::Refused {
            what: "Circuit".into(),
            reason,
        });
    }
    novo_layout::model::apply_plan(tx, cab, &plan)?;
    // The new cables get a way out of the enclosure: entries that exist keep their cables, a new
    // gland is proposed for each cable that fits none (PW-B-274).
    add_entries(tx, cab)?;
    // A terminal strip that grew (or moved along its rail, on a rail made longer for it) must not
    // run into a device, a duct or off the plate: refused, as the plate would show a fault the
    // user did not make.
    let after = plate_faults_of(tx.project(), cab);
    if after
        .collisions
        .iter()
        .any(|c| !faults_before.collisions.contains(c))
    {
        return Err(novo_core::ModelError::Refused {
            what: "Circuit".into(),
            reason: "the terminal strip, longer with the new terminals, would overlap a device on the plate; draw the board again".into(),
        });
    }
    if after
        .outside
        .iter()
        .any(|c| !faults_before.outside.contains(c))
        || after.ducts.iter().any(|c| !faults_before.ducts.contains(c))
    {
        return Err(novo_core::ModelError::Refused {
            what: "Circuit".into(),
            reason: "the terminal strip, longer with the new terminals, would run over a duct or off the plate; draw the board again".into(),
        });
    }
    if !crate::gallery::routes_clean_for(tx.project(), cab) {
        return Err(novo_core::ModelError::Refused {
            what: "Circuit".into(),
            reason: "the wires of the new circuit have no clean way through the enclosure; draw the board again".into(),
        });
    }
    Ok(())
}

/// Plate faults of the cabinet of `spec`: device overlaps (as ordered pairs), devices off the
/// usable plate and duct overlaps (as text), compared before and after an addition.
#[derive(Default)]
struct PlateFaults {
    collisions: Vec<(u64, u64)>,
    outside: Vec<u64>,
    ducts: Vec<String>,
}

fn plate_faults(project: &novo_core::Project, spec: &Spec) -> PlateFaults {
    let Ok(wanted) = novo_core::DeviceTag::parse(&spec.example.cabinet) else {
        return PlateFaults::default();
    };
    project
        .structures()
        .find(|s| s.tag == wanted)
        .map(|s| plate_faults_of(project, s.id))
        .unwrap_or_default()
}

fn plate_faults_of(project: &novo_core::Project, cab: novo_core::StructureId) -> PlateFaults {
    let Some(layout) = load(project, cab) else {
        return PlateFaults::default();
    };
    let r = layout.report();
    PlateFaults {
        collisions: r
            .collisions
            .into_iter()
            .flat_map(|(a, b)| [(a, b), (b, a)])
            .collect(),
        outside: r.outside,
        ducts: r.duct_overlaps.iter().map(|d| format!("{d:?}")).collect(),
    }
}

/// The width of every terminal strip (device raw id), as it is drawn now.
fn strip_widths(project: &novo_core::Project) -> BTreeMap<u64, f64> {
    project
        .devices()
        .filter(|d| d.kind == novo_core::DeviceKind::TerminalStrip)
        .map(|d| {
            (
                d.id.raw(),
                novo_layout::model::device_size(project, d).width,
            )
        })
        .collect()
}

/// Moves terminal strips that now overlap the strip before them on the same rail to its end.
fn shift_strips_after_growth(
    tx: &mut Tx<'_>,
    cab: novo_core::StructureId,
    strips_before: &BTreeMap<u64, f64>,
) -> ModelResult<()> {
    // (placement x, y, rotated, device raw id, width) of every placed strip, per rail.
    type Placed = (f64, f64, bool, u64, f64);
    let mut per_rail: BTreeMap<u64, Vec<Placed>> = BTreeMap::new();
    for p in tx.project().all::<novo_core::CabinetPlacement>() {
        let (Some(rail), true) = (p.rail, p.structure == cab) else {
            continue;
        };
        let Some(d) = tx.project().get::<novo_core::Device>(p.device) else {
            continue;
        };
        if d.kind != novo_core::DeviceKind::TerminalStrip || p.rotated {
            continue;
        }
        let w = novo_layout::model::device_size(tx.project(), d).width;
        per_rail
            .entry(rail.raw())
            .or_default()
            .push((p.x, p.y, p.rotated, p.device.raw(), w));
    }
    // The side clearance each strip asks for (its part's own clearances), so the moved strip keeps
    // it from the one before (PW-B-274).
    let needs: BTreeMap<u64, (f64, f64)> = load(tx.project(), cab)
        .map(|l| {
            l.placements
                .iter()
                .map(|q| {
                    (
                        q.id,
                        (
                            q.need(novo_layout::Side::Left),
                            q.need(novo_layout::Side::Right),
                        ),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    for (rail_raw, strips) in per_rail.iter_mut() {
        strips.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut end = f64::MIN;
        let mut right_need = 0.0_f64;
        // The strip before this one grew or was pushed: only then does the clearance it asks for
        // move this one. Strips that merely stand closer than their clearance stay where they are.
        let mut pushed = false;
        for (x, y, rotated, device, w) in strips.iter() {
            let (left, right) = needs.get(device).copied().unwrap_or((0.0, 0.0));
            let gap = right_need.max(left);
            let grown = strips_before.get(device).is_some_and(|b| *w > *b + 1e-6);
            if *x < end - 1e-6 || (pushed && *x < end + gap - 1e-6) {
                let at = end + gap;
                // The strip stays on its rail: a rail that ends before the moved strip does is
                // made longer first, in the same step (placing the strip alone would leave it on
                // no rail, so it would never be pushed again).
                let rail_id = novo_core::RailId::from(*rail_raw);
                if let Some(r) = tx.project().get::<novo_core::Rail>(rail_id).cloned() {
                    let needed = at + w - r.x;
                    if !r.vertical && needed > r.length {
                        tx.execute(novo_core::Command::SetRailSize {
                            rail: rail_id,
                            length: needed.ceil(),
                            width: r.width,
                            height: r.height,
                        })?;
                    }
                }
                novo_layout::model::place_device(tx, cab, *device, at, *y, *rotated)?;
                end = at + w;
                pushed = true;
            } else {
                end = x + w;
                pushed = grown;
            }
            right_need = right;
        }
    }
    Ok(())
}

fn draw(tx: &mut Tx<'_>, spec: &Spec, append: bool) -> ModelResult<()> {
    let ex = &spec.example;
    let cab = format!("{}{}", ex.plant, ex.cabinet);

    let mut pots: BTreeMap<&str, PotentialId> = BTreeMap::new();
    for p in &ex.potentials {
        let existing = append
            .then(|| {
                tx.project()
                    .potentials()
                    .find(|x| x.name == p.name)
                    .map(|x| x.id)
            })
            .flatten();
        pots.insert(
            &p.name,
            match existing {
                Some(id) => id,
                None => tx.add_potential(p.name.as_str(), kind(p.kind))?,
            },
        );
    }
    let mut pages = BTreeMap::new();
    for p in &ex.pages {
        let id = add_page(tx, &p.name, &p.title, &p.structure)?;
        if !p.properties.is_empty() {
            tx.update::<novo_core::Page>(id, |x| {
                x.properties
                    .extend(p.properties.iter().map(|(k, v)| (k.clone(), v.clone())));
            })?;
        }
        pages.insert(p.name.as_str(), id);
    }
    let mut strips = BTreeMap::new();
    for s in &ex.strips {
        let existing = append
            .then(|| {
                let wanted = tag(&s.tag);
                tx.project()
                    .devices()
                    .find(|d| d.kind == novo_core::DeviceKind::TerminalStrip && d.tag == wanted)
                    .map(|d| d.id)
            })
            .flatten();
        strips.insert(
            s.tag.as_str(),
            match existing {
                Some(id) => id,
                None => tx.add_terminal_strip(tag(&s.tag))?,
            },
        );
    }
    // PLC cards come first so their channels can be drawn on the pages.
    let mut cards: BTreeMap<&str, novo_core::DeviceId> = BTreeMap::new();
    for c in &spec.devices.cards {
        let part = crate::gallery::plc::card_part(
            tx,
            &c.order,
            if c.part_description.is_empty() {
                &c.description
            } else {
                &c.part_description
            },
            &c.channels,
            c.loss_w,
        )?;
        let device = novo_plc::commands::add_card(
            tx,
            tag(&c.tag),
            &c.description,
            novo_plc::commands::NewCardLayout::Part(part),
            &c.station,
            c.slot,
        )?;
        for (space, start) in [
            (novo_plc::Space::Input, c.start_input),
            (novo_plc::Space::Output, c.start_output),
        ] {
            if let Some(start) = start {
                let key = novo_plc::card::start_key(space);
                tx.set_property(device, key, Some(novo_core::Value::Int(i64::from(start))))?;
            }
        }
        cards.insert(&c.tag, device);
    }
    let first = ex
        .pages
        .first()
        .map(|p| pages[p.name.as_str()])
        .expect("validated: at least a page is needed");
    // Terminals that name their own block: (strip, terminal name, order number).
    let mut own_blocks: Vec<(novo_core::DeviceId, String, String)> = Vec::new();
    let mut supply_blocks: Vec<(novo_core::DeviceId, String, String)> = Vec::new();
    let mut kit = Kit::new(tx, first);
    kit.detours = ex.route_detours;
    // `split_fanouts` marks the specs the crane generator writes.
    kit.stay_on_sheet = ex.split_fanouts;
    let mut refs: BTreeMap<&str, Ref> = BTreeMap::new();
    let mut cable_wires: BTreeMap<&str, Vec<WireId>> = BTreeMap::new();

    for page in &ex.pages {
        kit.on(pages[page.name.as_str()]);
        for block in spec
            .drawing
            .blocks
            .iter()
            .filter(|bl| bl.page() == page.name)
        {
            let named = |n: &str| pots.get(n).copied();
            let p = Pots {
                l1: named("L1").expect("a block needs L1"),
                l2: named("L2").expect("a block needs L2"),
                l3: named("L3").expect("a block needs L3"),
                n: named("N").expect("a block needs N"),
                pe: named("PE").expect("a block needs PE"),
                p24: named("+24V").expect("a block needs +24V"),
                p0: named("0V").expect("a block needs 0V"),
            };
            let at = |l: &Option<String>| match l {
                Some(l) => format!("{}{l}", ex.plant),
                None => cab.clone(),
            };
            match block {
                Block::Supply {
                    strip,
                    mm2,
                    location,
                    protection_a,
                    ..
                } => {
                    let made = b::supply_page(
                        &mut kit,
                        &p,
                        &at(location),
                        &ex.plant,
                        strips[strip.as_str()],
                        *mm2,
                        *protection_a,
                    )?;
                    for (name, order) in made {
                        supply_blocks.push((strips[strip.as_str()], name, order));
                    }
                }
                Block::Dol {
                    strip,
                    n,
                    x,
                    what,
                    kw,
                    cable_m,
                    mm2,
                    location,
                    field,
                    release_page,
                    release_x,
                    ..
                } => b::dol_feeder(
                    &mut kit,
                    &p,
                    &at(location),
                    &format!("{}{}", ex.plant, field.as_deref().unwrap_or("+FLD")),
                    &ex.plant,
                    strips[strip.as_str()],
                    &b::Dol {
                        n: *n,
                        x: *x,
                        what,
                        kw: *kw,
                        cable_m: *cable_m,
                        mm2: mm2.unwrap_or(1.5),
                        release: release_page
                            .as_deref()
                            .map(|p| (pages[p], release_x.unwrap_or(*x))),
                    },
                )?,
            }
        }
        for e in spec
            .drawing
            .elements
            .iter()
            .filter(|e| e.page() == page.name)
        {
            if let Element::Text {
                text,
                at,
                properties,
                ..
            } = e
            {
                let t = kit.tx.add_text(
                    pages[page.name.as_str()],
                    novo_core::TextContent::Literal { text: text.clone() },
                    novo_core::TextPlacement {
                        offset: novo_core::Point::new(at[0], at[1]),
                        ..Default::default()
                    },
                    None,
                )?;
                for (k, v) in properties {
                    kit.tx.set_property(t, k.as_str(), Some(v.clone()))?;
                }
                continue;
            }
            let r = match e {
                Element::Symbol {
                    symbol,
                    at,
                    tag,
                    pins,
                    ..
                } if !pins.is_empty() => {
                    Ref::Symbol(kit.put_child(symbol, (at[0], at[1]), tag, pins))
                }
                Element::Symbol {
                    symbol,
                    at,
                    tag,
                    channel,
                    signal,
                    optional_pins,
                    pass,
                    ..
                } => {
                    let placed = kit.put(symbol, (at[0], at[1]), tag);
                    if !pass.is_empty() {
                        kit.tx
                            .update::<novo_core::SymbolInstance>(placed, |sym| {
                                let at =
                                    |name: &String| sym.pins.iter().position(|p| p.name == *name);
                                let groups: Vec<Vec<u16>> = pass
                                    .iter()
                                    .map(|g| g.iter().filter_map(at).map(|i| i as u16).collect())
                                    .filter(|g: &Vec<u16>| g.len() >= 2)
                                    .collect();
                                sym.pass_through.extend(groups);
                            })
                            .expect("a symbol takes an update");
                    }
                    if !optional_pins.is_empty() {
                        kit.tx
                            .update::<novo_core::SymbolInstance>(placed, |sym| {
                                for pin in &mut sym.pins {
                                    if optional_pins.contains(&pin.name) {
                                        pin.optional = true;
                                    }
                                }
                            })
                            .expect("a symbol takes an update");
                    }
                    if !channel.is_empty() {
                        // A channel is drawn beside the card, never as its main symbol.
                        kit.tx
                            .update::<novo_core::SymbolInstance>(placed, |sym| {
                                if let novo_core::SymbolRole::Device { main, .. } = &mut sym.role {
                                    *main = false;
                                }
                            })
                            .expect("a symbol takes an update");
                        kit.tx
                            .set_property(
                                placed,
                                novo_plc::card::CHANNEL,
                                Some(channel.as_str().into()),
                            )
                            .expect("a symbol takes a property");
                    }
                    if !signal.is_empty() {
                        kit.tx
                            .set_property(
                                placed,
                                novo_plc::card::SIGNAL,
                                Some(signal.as_str().into()),
                            )
                            .expect("a symbol takes a property");
                    }
                    Ref::Symbol(placed)
                }
                Element::Feed {
                    potential,
                    at,
                    down,
                    pe,
                    ..
                } => {
                    let pot = pots[potential.as_str()];
                    Ref::Symbol(match (*down, *pe) {
                        (true, _) => kit.feed_down(pot, (at[0], at[1])),
                        (false, true) => kit.feed_pe(pot, (at[0], at[1])),
                        (false, false) => kit.feed(pot, (at[0], at[1])),
                    })
                }
                Element::Terminal {
                    strip,
                    name,
                    symbol,
                    at,
                    part,
                    ..
                } => {
                    if let Some(order) = part {
                        own_blocks.push((strips[strip.as_str()], name.clone(), order.clone()));
                    }
                    Ref::Symbol(kit.term(
                        strips[strip.as_str()],
                        name,
                        &format!("iec/terminals/{symbol}"),
                        (at[0], at[1]),
                    ))
                }
                Element::Text { .. } => unreachable!("a text is drawn above"),
                Element::Junction { at, .. } => Ref::Junction(kit.junction((at[0], at[1]))),
                Element::Interruption {
                    name,
                    at,
                    leaves_down,
                    ..
                } => Ref::Symbol(kit.ip(name, (at[0], at[1]), *leaves_down)),
                Element::Channel {
                    card,
                    channel,
                    symbol,
                    at,
                    rotation,
                    signal,
                    labelled,
                    ..
                } => {
                    let placed = crate::gallery::plc::place_card_channel(
                        kit.tx,
                        pages[page.name.as_str()],
                        cards[card.as_str()],
                        channel,
                        symbol,
                        (at[0], at[1]),
                        *rotation,
                    )?;
                    if !signal.is_empty() {
                        if *labelled {
                            label_channel(kit.tx, pages[page.name.as_str()], placed, signal)?;
                        } else {
                            kit.tx.set_property(
                                placed,
                                novo_plc::card::SIGNAL,
                                Some(novo_core::Value::from(signal.as_str())),
                            )?;
                        }
                    }
                    Ref::Symbol(placed)
                }
            };
            if !e.id().is_empty() {
                refs.insert(e.id(), r);
            }
        }
        for rung in spec.drawing.rungs.iter().filter(|r| r.page == page.name) {
            let mut c = if rung.from_interruption {
                kit.rung_from_interruption(&rung.from, rung.x)
            } else {
                kit.rung(pots[rung.from.as_str()], rung.x)
            };
            for item in &rung.items {
                match item {
                    RungItem::Series { symbol, tag } => {
                        kit.series(&mut c, symbol, tag);
                    }
                    RungItem::Hold {
                        symbol,
                        tag,
                        contactor,
                    } => kit.hold(&mut c, symbol, tag, contactor),
                    RungItem::Either {
                        a_symbol,
                        a_tag,
                        b_symbol,
                        b_tag,
                    } => kit.either(&mut c, a_symbol, a_tag, b_symbol, b_tag),
                }
            }
            kit.close(&c, pots[rung.to.as_str()]);
        }
        for w in spec.wiring.wires.iter().filter(|w| w.page == page.name) {
            let end = |text| wire_end(&refs, text);
            let corners: Vec<(f64, f64)> = w.via.iter().map(|v| (v[0], v[1])).collect();
            let wire = kit.link(end(&w.from), end(&w.to), &corners);
            if let Some(mm2) = w.mm2 {
                kit.set_mm2(wire, mm2);
            }
            if let Some(c) = &w.cable {
                cable_wires.entry(c.as_str()).or_default().push(wire);
            }
            if let Some(name) = &w.potential {
                let pot = *pots.get(name.as_str()).expect("validated");
                kit.tx
                    .update::<novo_core::Wire>(wire, |x| x.potential = Some(pot))?;
            }
        }
    }

    kit.square_up();
    if ex.split_fanouts {
        for page in &ex.pages {
            novo_wiring::edit::split_fanouts(kit.tx, pages[page.name.as_str()])?;
        }
    }

    // Cables, then the parts of devices and cables.
    for c in &spec.wiring.cables {
        let cores: Vec<&str> = c.cores.iter().map(String::as_str).collect();
        let wires = cable_wires.remove(c.tag.as_str()).unwrap_or_default();
        let id = kit.cable(&c.tag, &cores, &wires, c.mm2, c.length_m, &c.description)?;
        if !c.shields.is_empty() {
            kit.tx.update::<novo_core::Cable>(id, |cb| {
                for core in cb.cores.iter_mut().filter(|k| c.shields.contains(&k.name)) {
                    core.shield = true;
                }
            })?;
        }
    }
    let mut parts = Parts::default();
    let article_part =
        |tx: &mut Tx<'_>, parts: &mut Parts, id: &str| -> ModelResult<novo_core::PartId> {
            let a = spec
                .devices
                .articles
                .iter()
                .find(|a| a.id == id)
                .expect("validated");
            let props: Vec<(String, f64)> = a.props.iter().map(|(k, v)| (k.clone(), *v)).collect();
            let part = parts.generic_part_of(
                tx,
                &a.id,
                &a.description,
                (a.size[0], a.size[1], a.size[2]),
                a.loss_w,
                &props,
            )?;
            if !a.text_props.is_empty() {
                tx.update::<novo_core::Part>(part, |p| {
                    for (k, v) in &a.text_props {
                        p.properties
                            .insert(k.clone(), novo_core::Value::from(v.as_str()));
                    }
                })?;
            }
            Ok(part)
        };
    for d in &spec.devices.devices {
        // A reserved place has no symbol to create it: the device is added here, so it takes room
        // in the cabinet and shows in the lists.
        if d.text_props.get("reserved").is_some_and(|v| v == "yes")
            && kit
                .tx
                .project()
                .devices_by_tag(&crate::gallery::kit::tag(&d.tag))
                .is_empty()
        {
            kit.tx
                .add_device(crate::gallery::kit::tag(&d.tag), d.description.clone())?;
        }
        let id = kit.device(&d.tag);
        if !d.description.is_empty() {
            kit.describe(&d.tag, &d.description);
        }
        let props: Vec<(&str, f64)> = d.props.iter().map(|(k, v)| (k.as_str(), *v)).collect();
        if !props.is_empty() {
            kit.props(&d.tag, &props);
        }
        if !d.text_props.is_empty() || !d.flag_props.is_empty() {
            let device = kit.device(&d.tag);
            kit.tx.update::<novo_core::Device>(device, |dev| {
                for (k, v) in &d.text_props {
                    dev.properties
                        .insert(k.clone(), novo_core::Value::Text(v.clone()));
                }
                for (k, v) in &d.flag_props {
                    dev.properties.insert(k.clone(), novo_core::Value::Bool(*v));
                }
            })?;
        }
        if let Some(a) = &d.article {
            let part = article_part(kit.tx, &mut parts, a)?;
            kit.tx.assign_part(id, part)?;
        } else if let Some([maker, order]) = &d.catalog {
            parts.catalog(kit.tx, id, maker, order)?;
        }
        if d.connector {
            kit.tx.update::<novo_core::Device>(id, |dev| {
                dev.kind = novo_core::DeviceKind::Connector;
            })?;
        }
        if let Some(card) = &d.plc {
            use novo_plc::card as c;
            kit.tx.update::<novo_core::Device>(id, |dev| {
                dev.kind = novo_core::DeviceKind::Plc;
                let mut put = |k: &str, v: novo_core::Value| {
                    dev.properties.insert(k.into(), v);
                };
                if !card.station.is_empty() {
                    put(c::STATION, card.station.as_str().into());
                }
                for (key, n) in [
                    (c::SLOT, card.slot),
                    (c::START_INPUT, card.start_i),
                    (c::START_OUTPUT, card.start_q),
                ] {
                    if let Some(n) = n {
                        put(key, novo_core::Value::Int(n));
                    }
                }
                if let Some(ch) = &card.channels {
                    put(c::CHANNELS, ch.as_str().into());
                }
            })?;
        }
    }
    for s in &ex.strips {
        if append {
            // The strip keeps its parts and grows to hold every terminal it has now.
            let strip = strips[s.tag.as_str()];
            let total = kit
                .tx
                .project()
                .terminals()
                .filter(|t| t.strip == strip)
                .count();
            crate::gallery::kit::size_strip(kit.tx, strip, total, 5.2)?;
        } else {
            style_strip(
                kit.tx,
                &mut parts,
                strips[s.tag.as_str()],
                s.blocks,
                s.conductor_mm2,
                !s.direct,
            )?;
        }
    }
    for block in &spec.drawing.blocks {
        if let Block::Supply { strip, mm2, .. } = block
            && !append
            && let Some(s) = ex.strips.iter().find(|s| s.tag == *strip)
            && !s.direct
        {
            size_supply_strip(kit.tx, &mut parts, strips[strip.as_str()], s.blocks, *mm2)?;
        }
    }
    for (strip, name, order) in supply_blocks.iter().chain(&own_blocks) {
        let part = parts.catalog_part(kit.tx, "Phoenix Contact", order)?;
        let found = kit
            .tx
            .project()
            .terminals_of_strip(*strip)
            .into_iter()
            .find(|t| t.name == *name)
            .map(|t| t.id);
        if let Some(id) = found {
            kit.tx
                .update::<novo_core::Terminal>(id, |t| t.part = Some(part))?;
        }
    }
    let cables: Vec<_> = kit
        .tx
        .project()
        .cables()
        .map(|c| (c.id, c.tag.to_string()))
        .collect();
    for cp in &spec.devices.cable_parts {
        let Some((id, _)) = cables.iter().find(|(_, t)| *t == cp.tag) else {
            return Err(novo_core::ModelError::Refused {
                what: "Cable part".into(),
                reason: format!("the example has no cable {}", cp.tag),
            });
        };
        let part = match (&cp.article, &cp.catalog) {
            (Some(a), _) => article_part(kit.tx, &mut parts, a)?,
            (None, Some([maker, order])) => parts.catalog_part(kit.tx, maker, order)?,
            (None, None) => {
                unreachable!("validated: a cable part names an article or a catalog part")
            }
        };
        kit.tx
            .update::<novo_core::Cable>(*id, |cb| cb.part = Some(part))?;
    }
    Ok(())
}

/// The wire end `id:pin` (`#0` for the pin by position) or a junction `id`.
/// The supply strip takes the supply cable, so its blocks follow the cable's cross-section. A
/// cable no block of the ladder holds leaves the strip as it is, for the checks to report.
fn size_supply_strip(
    tx: &mut Tx<'_>,
    parts: &mut Parts,
    strip: novo_core::DeviceId,
    blocks: usize,
    mm2: f64,
) -> ModelResult<()> {
    let Some(size) = novo_parts::pick_terminal(mm2, None).filter(|s| s.nominal_mm2 > 2.5) else {
        return Ok(());
    };
    size_strip(tx, strip, blocks, size.width_mm)?;
    tx.set_property(strip, "max_ambient_c", Some(novo_core::Value::Float(110.0)))?;
    for kind in [
        novo_core::TerminalKind::Feedthrough,
        novo_core::TerminalKind::Neutral,
        novo_core::TerminalKind::ProtectiveEarth,
    ] {
        let Some(order) = size.order_number(kind) else {
            continue;
        };
        let part = parts.catalog_part(tx, "Phoenix Contact", order)?;
        tx.update::<novo_core::Device>(strip, |d| {
            d.properties.insert(
                novo_terminals::strip_part_key(kind),
                novo_core::Value::Int(i64::try_from(part.0).expect("small id")),
            );
        })?;
    }
    Ok(())
}

fn wire_end<'a>(refs: &BTreeMap<&str, Ref>, text: &'a str) -> End<'a> {
    let (id, pin) = split_end(text);
    match (&refs[id], pin) {
        (Ref::Junction(j), _) => End::Junction(*j),
        (Ref::Symbol(s), Some(p)) => match p.strip_prefix('#') {
            Some(n) => End::Idx(*s, n.parse().expect("a pin index like #0")),
            None => End::Pin((*s, p)),
        },
        (Ref::Symbol(_), None) => panic!("wire end {text} needs a pin"),
    }
}

/// One section of the cabinet as it was built.
#[derive(Debug, Clone, PartialEq)]
pub struct SectionBuilt {
    /// The section's location (`+CAB2`).
    pub location: String,
    /// Name of the standard enclosure chosen for it.
    pub enclosure: String,
    /// Plate fill with that enclosure, 0..1.
    pub fill: Option<f64>,
    /// Devices that belong to the section.
    pub devices: usize,
    /// Parts that do not fit the enclosure (only when an own, too small choice was kept).
    pub unplaced: usize,
}

impl SectionBuilt {
    /// One line on how the parts fit this enclosure, for the person and the report. `own` says the
    /// size was chosen by hand rather than picked as the smallest that fits.
    pub fn fit_text(&self, own: bool) -> String {
        let how = if own {
            "your choice"
        } else {
            "smallest that fits"
        };
        if self.unplaced != 0 {
            return format!(
                "{}: {} is too small, {} of {} parts do not fit ({how}). Choose a larger cabinet or let the program pick one.",
                self.location, self.enclosure, self.unplaced, self.devices
            );
        }
        match self.fill {
            Some(f) => format!(
                "{}: {}, plate {:.0} % full ({how}).",
                self.location,
                self.enclosure,
                f * 100.0
            ),
            None => format!("{}: {} ({how}).", self.location, self.enclosure),
        }
    }
}

/// The settings one section is derived with.
#[derive(Clone)]
struct Section<'a> {
    location: &'a str,
    description: &'a str,
    free_space: f64,
    auto_entries: bool,
    entries: &'a [crate::spec::EntrySpec],
    busbar_a: Option<f64>,
    /// An own choice of standard size (by name), and whether a too small one is kept.
    size: Option<&'a str>,
    allow_small: bool,
    /// Put the section back in the box it was built in once: no refusal for a duct that is over.
    restore: bool,
    standalone: bool,
}

/// The sections of the cabinet in order: the example's own cabinet, then `[[section]]`.
fn sections(spec: &Spec) -> Vec<Section<'_>> {
    let first = Section {
        location: &spec.example.cabinet,
        description: "Control cabinet",
        free_space: spec.cabinet.free_space,
        auto_entries: spec.cabinet.auto_entries && spec.cabinet.entries.is_empty(),
        entries: &spec.cabinet.entries,
        busbar_a: None,
        size: Some(spec.cabinet.size.as_str()).filter(|n| !n.is_empty()),
        allow_small: spec.cabinet.allow_small,
        restore: false,
        standalone: false,
    };
    let more = spec.cabinet.sections.iter().map(|s| Section {
        location: &s.location,
        description: if s.description.is_empty() {
            "Control cabinet section"
        } else {
            &s.description
        },
        free_space: s.free_space.unwrap_or(spec.cabinet.free_space),
        auto_entries: s.auto_entries && s.entries.is_empty(),
        entries: &s.entries,
        busbar_a: s.busbar_a,
        size: Some(s.size.as_str()).filter(|n| !n.is_empty()),
        allow_small: false,
        restore: false,
        standalone: s.standalone,
    });
    std::iter::once(first).chain(more).collect()
}

/// The part of the finish that differs from the hand-written examples: every section's enclosure
/// is the smallest standard size that holds its parts. Returns what was chosen per section.
fn finish_derived(tx: &mut Tx<'_>, spec: &Spec) -> ModelResult<Vec<SectionBuilt>> {
    settle(tx)?;
    let mut built = Vec::new();
    let all = sections(spec);
    // Every section gets its structure and a generous plate first, so devices of a section that is
    // not planned yet are not read as being in the field.
    let mut ids = Vec::new();
    for sec in &all {
        let (plate, mut enc) = enclosure((1100.0, 1100.0), (1200.0, 1200.0, 400.0));
        enc.front_clearance = Some(spec.cabinet.front_clearance_mm);
        let id = crate::gallery::prepare_cabinet(tx, sec.location, plate, &enc)?;
        tx.update::<novo_core::Structure>(id, |s| s.description = sec.description.into())?;
        ids.push(id);
    }
    for (sec, cab) in all.iter().zip(&ids) {
        built.push(finish_section(tx, spec, sec, *cab)?);
    }
    // Sections of one cabinet stand in a row, left to right: wires between them go through the
    // side walls (`novo_routing::lineup`).
    let bolted: Vec<_> = all
        .iter()
        .zip(&ids)
        .filter(|(sec, _)| !sec.standalone)
        .map(|(_, id)| id)
        .collect();
    if bolted.len() > 1 {
        for (i, cab) in bolted.into_iter().enumerate() {
            novo_routing::lineup::set_place(tx, *cab, Some(("Cabinet", i as i64)), None)?;
        }
    }
    deepen_overfull_ducts(tx)?;
    state_supply(tx, spec)?;
    state_extras(tx, spec)?;
    // Planning a later section raises wires of an earlier one (more circuits share the ducts), and
    // a larger terminal block makes its strip longer than the rail it was planned on: that section
    // is planned again, on the strip as it now is.
    for i in 0..all.len() {
        let overflows =
            load(tx.project(), ids[i]).is_some_and(|l| !l.report().rail_overflows.is_empty());
        if overflows {
            clear_entries(tx, ids[i])?;
            built[i] = finish_section(tx, spec, &all[i], ids[i])?;
        }
    }
    // While a section was planned the sections after it were not placed yet, and a duct could be
    // let through up to a small slack over its limit. With every section placed and bolted in their row the limit is exact:
    // a section whose duct is over it goes into the next larger standard box (wider ducts), as many
    // steps as it takes. Only sections whose size was not chosen by hand.
    let mut catalog = EnclosureCatalog::new();
    catalog.add_starter();
    let mut by_plate: Vec<_> = catalog.items.iter().collect();
    by_plate.sort_by(|a, b| {
        (a.plate_width * a.plate_height).total_cmp(&(b.plate_width * b.plate_height))
    });
    for i in 0..all.len() {
        if all[i].size.is_some() {
            continue;
        }
        for _ in 0..4 {
            let over = crate::gallery::ducts_overfull(tx.project(), ids[i]);
            if !over {
                break;
            }
            let Some(now) = by_plate.iter().position(|s| s.name == built[i].enclosure) else {
                break;
            };
            let Some(next) = by_plate[now + 1..].iter().find(|s| {
                s.plate_width * s.plate_height
                    > by_plate[now].plate_width * by_plate[now].plate_height
            }) else {
                break;
            };
            clear_entries(tx, ids[i])?;
            let previous = built[i].enclosure.clone();
            let mut again = all[i].clone();
            again.size = Some(next.name.as_str());
            match finish_section(tx, spec, &again, ids[i]) {
                Ok(bigger) => built[i] = bigger,
                // The next box does not route clean either: the section stays in the box that did
                // (its duct warning stays), it is not refused after it was built once.
                Err(_) => {
                    let mut old = all[i].clone();
                    old.size = Some(previous.as_str());
                    old.restore = true;
                    built[i] = finish_section(tx, spec, &old, ids[i])?;
                    break;
                }
            }
        }
    }
    if !spec.example.safety_functions.is_empty() {
        novo_checks::standards::set_info_property(
            tx,
            novo_checks::safety::FUNCTIONS_KEY,
            novo_checks::safety::encode(&spec.example.safety_functions),
        )?;
    }
    Ok(built)
}

/// Cable entries sit on the plate they were planned on: a section planned again proposes them anew.
fn clear_entries(tx: &mut Tx<'_>, cab: novo_core::StructureId) -> ModelResult<()> {
    let stale: Vec<String> = tx
        .project()
        .get::<novo_core::Structure>(cab)
        .map(|st| {
            st.properties
                .keys()
                .filter(|k| k.starts_with(novo_layout::entries::ENTRY_PREFIX))
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    for key in stale {
        tx.set_property(cab, &key, None)?;
    }
    Ok(())
}

/// The sections are planned one after the other, with a little slack on the duct fill for the
/// wires still to come. With the whole line-up in place no duct may be over its limit: one that
/// is gets the next duct depth that holds its wires (depth costs no plate area). A trunk that is
/// already at the deepest duct is widened instead, into the free edge of the plate beside it.
pub(crate) fn deepen_overfull_ducts(tx: &mut Tx<'_>) -> ModelResult<()> {
    const STEP_MM: f64 = 20.0;
    const DEEPEST_MM: f64 = 100.0;
    const WIDTHS_MM: [f64; 3] = [80.0, 100.0, 120.0];
    let routed = novo_routing::model::route_project(tx.project());
    for (cab, plan) in routed.plans {
        let margin = load(tx.project(), cab).map_or(0.0, |l| l.plate.margin);
        for fill in plan.fill.into_iter().filter(|f| f.ratio > 1.0) {
            tx.update::<novo_core::Rail>(novo_core::RailId::from(fill.duct), |duct| {
                let height =
                    ((duct.height * fill.ratio / STEP_MM).ceil() * STEP_MM).min(DEEPEST_MM);
                let short = duct.height * fill.ratio / height;
                duct.height = height;
                let wider = WIDTHS_MM
                    .into_iter()
                    .find(|w| *w >= duct.width * short && *w > duct.width);
                if let Some(width) = wider.filter(|w| {
                    short > 1.0
                        && duct.vertical
                        && duct.x - (w - duct.width) / 2.0 - w / 2.0 >= margin
                }) {
                    duct.x -= (width - duct.width) / 2.0;
                    duct.width = width;
                }
            })?;
        }
    }
    Ok(())
}

fn finish_section(
    tx: &mut Tx<'_>,
    spec: &Spec,
    sec: &Section<'_>,
    cab: novo_core::StructureId,
) -> ModelResult<SectionBuilt> {
    let mut catalog = EnclosureCatalog::new();
    catalog.add_starter();
    let request = SizingRequest {
        free_space: sec.free_space,
        duct_allowance: spec.cabinet.duct_allowance,
        ambient_max: spec.cabinet.ambient_max_c,
        inside_max: spec.cabinet.inside_max_c,
        ..SizingRequest::default()
    };
    let devices = sizing_devices(tx.project(), cab);
    let device_count = devices.len();
    let rec = recommend(&devices, &catalog, &request);
    let size = match (rec.enclosure, sec.size) {
        (Some(size), None) => size,
        // An own choice stands even when the parts do not fit it: the plan below says which.
        (_, Some(name)) => match catalog.items.iter().find(|s| s.name == name) {
            Some(size) => size.clone(),
            None => {
                return Err(novo_core::ModelError::Refused {
                    what: "Enclosure".into(),
                    reason: format!("`{name}` is not a standard enclosure size"),
                });
            }
        },
        (None, None) => {
            return Err(novo_core::ModelError::Refused {
                what: "Enclosure".into(),
                reason: format!(
                    "no standard enclosure holds the parts of section {}; split it in two sections",
                    sec.location
                ),
            });
        }
    };
    // The sizing pass that runs on the finished project raises thin conductors behind an
    // overload device. Raised here first, so the terminal blocks are picked for the wire they
    // will carry and the rails are planned with their width.
    let project = tx.project();
    for (wire, mm2) in novo_checks::sections_for_rating(project, &project.netlist()) {
        tx.update::<novo_core::Wire>(wire, |w| w.cross_section_mm2 = Some(mm2))?;
    }
    // The shared fit sizes the cabinet from its parts, places everything and keeps the smallest
    // standard size that routes clean (`gallery::plan_cabinet_with`).
    clear_plan(tx, cab)?;
    // The busbar goes in first, so the sizing and Place all plan around it and its keep-out.
    if let Some(amps) = sec.busbar_a {
        add_busbar(tx, cab, amps)?;
    }
    // The size the plan took. It is not always the recommendation above: the planner goes up a
    // size when the smaller box does not wire or cool.
    let taken =
        crate::gallery::plan_cabinet_choice(tx, cab, &request, sec.size, spec.cabinet.ducted_only)?;
    let left_out = unplaced(tx, cab);
    let kept_small = sec.size.is_some() && sec.allow_small && left_out != 0;
    if !kept_small
        && !sec.restore
        && (left_out != 0 || !crate::gallery::routes_clean_while_planning(tx.project(), cab))
    {
        return Err(novo_core::ModelError::Refused {
            what: "Enclosure".into(),
            reason: format!(
                "the rules planner cannot place and route the parts of section {} in any standard enclosure",
                sec.location
            ),
        });
    }
    if sec.auto_entries {
        add_entries(tx, cab)?;
        // A generated section's door is as wide as the box the planner chose, and the door needs
        // that much room in front to open: the front room follows the box (rounded up to 50 mm)
        // instead of leaving a door swing warning on a freshly generated section.
        if let Some(mut e) = load(tx.project(), cab).and_then(|l| l.enclosure)
            && let Some(swing) = e.swing()
            && e.front_clearance.is_none_or(|c| c < swing.front)
        {
            e.front_clearance = Some((swing.front / 50.0).ceil() * 50.0);
            novo_layout::model::set_enclosure(tx, cab, &e)?;
        }
    }
    let used = taken.unwrap_or_else(|| size.name.clone());
    let sizes: Vec<_> = catalog.items.iter().collect();
    if let Some(c) = sizes.iter().find(|s| s.name == used) {
        // The entries sit on the plate that was planned, not on the catalog's nominal plate of
        // that size (they differ): an entry off the real plate edge leaves wires ending in the air.
        let (w, h) = tx
            .project()
            .get::<novo_core::Structure>(cab)
            .and_then(|s| s.plate)
            .map_or((c.plate_width, c.plate_height), |p| (p.width, p.height));
        for e in sec.entries {
            tx.set_property(
                cab,
                novo_layout::entries::key(&e.name),
                Some(novo_core::Value::Text(e.text(w, h))),
            )?;
        }
    }
    let fill = sizes
        .iter()
        .find(|s| s.name == used)
        .and_then(|s| recommend(&devices, &one(s), &request).fill);
    Ok(SectionBuilt {
        location: sec.location.to_string(),
        enclosure: used,
        fill,
        devices: device_count,
        unplaced: if kept_small { left_out } else { 0 },
    })
}

/// Puts a channel's signal name and address beside its box, on the side that has no wire.
fn label_channel(
    tx: &mut Tx<'_>,
    page: novo_core::PageId,
    channel: novo_core::SymbolId,
    signal: &str,
) -> ModelResult<()> {
    use novo_core::{Point, Rotation, TextAnchor, TextContent, TextPlacement, Value};
    use novo_plc::card::{ADDRESS_TEXT, SIGNAL};
    tx.set_property(channel, SIGNAL, Some(Value::from(signal)))?;
    tx.set_property(channel, ADDRESS_TEXT, Some(Value::from(String::new())))?;
    // A box whose terminal points up hangs below it, so the words go under the box.
    let below = tx
        .project()
        .symbol(channel)
        .and_then(|s| s.pins.first())
        .is_some_and(|p| p.offset.y <= 0.0);
    let (first, step, anchor) = if below {
        (12.5, 3.5, TextAnchor::TopCenter)
    } else {
        (-2.5, -3.5, TextAnchor::BottomCenter)
    };
    for (n, key) in [ADDRESS_TEXT, SIGNAL].into_iter().enumerate() {
        tx.add_text(
            page,
            TextContent::Property { key: key.into() },
            TextPlacement {
                offset: Point::new(0.0, first + step * n as f64),
                rotation: Rotation::R0,
                anchor,
            },
            Some(channel.into()),
        )?;
    }
    Ok(())
}

/// The wiring opening between the plate and the door, where devices stand on the door (pilot
/// lamps, buttons): the wires of the door devices run through it, which is the hinge cable
/// passage of a real cabinet. Round, 40 mm, on the first free place of the plate; its far end is
/// below the middle of the door devices, clear of them. Without one the wires to door devices have no way across.
///
/// The opening goes on the free place nearest a duct. With `weigh`, a few places about as near a
/// duct are tried too and the one with the lowest wiring separation score is taken: the door loom
/// runs from the opening, so its place decides which wires it lies beside.
pub(crate) fn add_door_passage(
    tx: &mut Tx<'_>,
    cab: novo_core::StructureId,
    weigh: bool,
) -> ModelResult<()> {
    const DIA: f64 = 40.0;
    let Some(layout) = load(tx.project(), cab) else {
        return Ok(());
    };
    let mut surfaces: Vec<String> = layout.off_plate.values().cloned().collect();
    surfaces.sort();
    surfaces.dedup();
    let usable = layout.plate.usable();
    let on_plate = layout.on_plate();
    let reach = DIA / 2.0 + novo_layout::openings::DEFAULT_KEEP_MM + 5.0;
    let free = |r: novo_layout::Rect| {
        !on_plate.iter().any(|p| p.footprint().overlaps(&r))
            && !layout.ducts.iter().any(|d| d.footprint().overlaps(&r))
            && !layout.rails.iter().any(|x| {
                let band = novo_layout::RAIL_BAND_MM / 2.0;
                let b = if x.vertical {
                    novo_layout::Rect {
                        x: x.x - band,
                        y: x.y,
                        w: 2.0 * band,
                        h: x.length,
                    }
                } else {
                    novo_layout::Rect {
                        x: x.x,
                        y: x.y - band,
                        w: x.length,
                        h: 2.0 * band,
                    }
                };
                b.overlaps(&r)
            })
            && !layout.openings.iter().any(|o| o.keep_out().overlaps(&r))
    };
    for (n, surface) in surfaces.into_iter().enumerate() {
        // The middle of the devices on that surface.
        let at: Vec<(f64, f64)> = layout
            .placements
            .iter()
            .filter(|p| layout.off_plate.get(&p.id) == Some(&surface))
            .map(|p| (p.x + p.size.width / 2.0, p.y + p.size.height / 2.0))
            .collect();
        if at.is_empty() {
            continue;
        }
        let k = at.len() as f64;
        let (ex, mut ey) = (
            at.iter().map(|a| a.0).sum::<f64>() / k,
            at.iter().map(|a| a.1).sum::<f64>() / k,
        );
        // Not over a device on that surface: straight down until the opening is clear of all.
        while layout.placements.iter().any(|p| {
            layout.off_plate.get(&p.id) == Some(&surface)
                && p.footprint().overlaps(&novo_layout::Rect {
                    x: ex - DIA / 2.0 - 5.0,
                    y: ey - DIA / 2.0 - 5.0,
                    w: DIA + 10.0,
                    h: DIA + 10.0,
                })
        }) {
            ey += 5.0;
        }
        // The free place nearest a duct: the wires leave the ducts for the passage, and a
        // passage in open plate leaves them in free air.
        let to_duct = |x: f64, y: f64| {
            layout
                .ducts
                .iter()
                .map(|d| {
                    let f = d.footprint();
                    let dx = (f.x - x).max(x - f.right()).max(0.0);
                    let dy = (f.y - y).max(y - (f.y + f.h)).max(0.0);
                    dx.hypot(dy)
                })
                .fold(f64::INFINITY, f64::min)
        };
        let mut best: Option<(f64, f64, f64)> = None;
        let mut places: Vec<(f64, f64, f64)> = Vec::new();
        let mut y = usable.y + reach;
        while y <= usable.y + usable.h - reach {
            let mut x = usable.x + reach;
            while x <= usable.right() - reach {
                let r = novo_layout::Rect {
                    x: x - reach,
                    y: y - reach,
                    w: 2.0 * reach,
                    h: 2.0 * reach,
                };
                let d = to_duct(x, y);
                if weigh && free(r) {
                    places.push((d, x, y));
                }
                if free(r) && best.is_none_or(|(b, ..)| d < b) {
                    best = Some((d, x, y));
                }
                x += 5.0;
            }
            y += 5.0;
        }
        let Some((nearest, x, y)) = best else {
            continue;
        };
        let key = novo_layout::openings::key(&format!(
            "{surface}-passage{}",
            if n == 0 { String::new() } else { n.to_string() }
        ));
        let opening = |x: f64, y: f64| {
            Some(novo_core::Value::Text(format!(
                "plate round {DIA} {x:.0} {y:.0} to {surface} {ex:.0} {ey:.0}"
            )))
        };
        let mut chosen = (x, y);
        places.retain(|p| p.0 <= nearest + PASSAGE_SLACK_MM);
        if places.len() > 1 {
            let score = |tx: &mut Tx<'_>, at: (f64, f64)| -> ModelResult<(u32, u32)> {
                tx.set_property(cab, key.clone(), opening(at.0, at.1))?;
                let report = novo_emc::project::analyse_project(tx.project());
                Ok((
                    report.runs.iter().map(|r| r.points).sum(),
                    report.runs.iter().map(|r| r.points).max().unwrap_or(0),
                ))
            };
            let mut low = score(tx, chosen)?;
            for i in 0..PASSAGE_TRIES {
                let p = places[i * (places.len() - 1) / (PASSAGE_TRIES - 1)];
                let s = score(tx, (p.1, p.2))?;
                if s < low {
                    (low, chosen) = (s, (p.1, p.2));
                }
            }
        }
        tx.set_property(cab, key, opening(chosen.0, chosen.1))?;
    }
    if weigh {
        split_hinge_loops(tx, cab)?;
    }
    Ok(())
}

/// Takes the EMC check's offer of a second hinge loop until it has none left: a shipped example
/// does not cross classes that need separation in one loom. A door with no room for another loop
/// keeps the warning.
fn split_hinge_loops(tx: &mut Tx<'_>, cab: novo_core::StructureId) -> ModelResult<()> {
    for _ in 0..HINGE_LOOPS_MAX {
        let offer = novo_emc::project::analyse_project(tx.project())
            .findings
            .iter()
            .flat_map(|f| f.fixes.iter())
            .find(|f| matches!(f, novo_emc::Fix::AddHingeLoop { plate, .. } if *plate == cab.raw()))
            .cloned();
        let Some(fix) = offer else { break };
        if novo_emc::project::apply(tx, &fix).is_err() {
            break;
        }
    }
    Ok(())
}

/// How much farther from a duct than the nearest free place a weighed door opening may sit, mm.
const PASSAGE_SLACK_MM: f64 = 30.0;
/// How many places spread over the plate are weighed for a door opening.
const PASSAGE_TRIES: usize = 8;
/// More hinge loops than this on one door are not tried.
const HINGE_LOOPS_MAX: usize = 4;

/// The section's main busbar: copper, three bars of 30 x 10 mm, rated `amps`, on the first free
/// place of the plate (the place the Cabinet workspace's Add busbar picks). Sections that all carry
/// one are the inter-section busbar: the same potentials run through every one of them.
fn add_busbar(tx: &mut Tx<'_>, cab: novo_core::StructureId, amps: f64) -> ModelResult<()> {
    use novo_core::{RailKind, Value};
    let Some(layout) = load(tx.project(), cab) else {
        return Ok(());
    };
    let usable = layout.plate.usable();
    let (width, thickness) = (30.0, 10.0);
    let half = width / 2.0;
    let on_plate = layout.on_plate();
    let band = novo_layout::RAIL_BAND_MM / 2.0;
    let keep = novo_layout::BUSBAR_KEEPOUT_MM;
    let free = |r: novo_layout::Rect| {
        // No device on the bar or inside its keep-out, so the bar passes the busbar check.
        let clear = novo_layout::Rect {
            x: r.x - keep,
            y: r.y - keep,
            w: r.w + 2.0 * keep,
            h: r.h + 2.0 * keep,
        };
        !on_plate.iter().any(|p| p.footprint().overlaps(&clear))
            && !layout.ducts.iter().any(|d| d.footprint().overlaps(&r))
            && !layout.rails.iter().any(|x| {
                let b = if x.vertical {
                    novo_layout::Rect {
                        x: x.x - band,
                        y: x.y,
                        w: 2.0 * band,
                        h: x.length,
                    }
                } else {
                    novo_layout::Rect {
                        x: x.x,
                        y: x.y - band,
                        w: x.length,
                        h: 2.0 * band,
                    }
                };
                b.overlaps(&r)
            })
    };
    let length = (usable.w / 2.0).clamp(50.0, 400.0);
    let mut y = usable.y + half;
    while y <= usable.y + usable.h - half {
        let mut x = usable.x;
        while x + length <= usable.right() + 1e-9 {
            let rect = novo_layout::Rect {
                x,
                y: y - half,
                w: length,
                h: 2.0 * half,
            };
            if free(rect) {
                let id = tx.add_rail(cab, x, y, length, RailKind::Busbar)?;
                tx.update::<novo_core::Rail>(id, |r| {
                    r.width = width;
                    r.height = thickness;
                    r.properties
                        .insert("busbar.material".into(), Value::Text("copper".into()));
                    r.properties.insert("busbar.bars".into(), Value::Int(3));
                    r.properties
                        .insert("busbar.current_a".into(), Value::Float(amps));
                })?;
                return Ok(());
            }
            x += 25.0;
        }
        y += 5.0;
    }
    Err(novo_core::ModelError::Refused {
        what: "Busbar".into(),
        reason: "no free place on the plate for the busbar".into(),
    })
}

/// A catalog of one size, to read the plate fill of the size that was used.
/// One named entry per cable that leaves the enclosure, then the cables assigned to them: what the
/// Entries tab's Propose and Assign do.
fn add_entries(tx: &mut Tx<'_>, cab: novo_core::StructureId) -> ModelResult<()> {
    use novo_layout::entry_project as ep;
    // Cables that leave from a device inside, and the incoming supply cable (its outer end is
    // not a device of the project, so it is not "leaving" but still needs a gland).
    let leaving = ep::leaving(tx.project(), cab);
    let plate = tx
        .project()
        .get::<novo_core::Structure>(cab)
        .and_then(|s| s.plate);
    let bottom = plate.map_or((0.0, 0.0), |p| (p.width / 2.0, p.height));
    let mut needs = Vec::new();
    // The cables that reach this section: one end is a part of it.
    let mine = novo_layout::model::belonging(tx.project(), cab)
        .iter()
        .map(|d| d.id)
        .collect::<std::collections::BTreeSet<_>>();
    let all: Vec<_> = tx
        .project()
        .cables()
        .filter(|c| {
            c.cores.iter().filter_map(|k| k.wire).any(|w| {
                tx.project().wire(w).is_some_and(|w| {
                    [w.from, w.to].into_iter().any(|e| {
                        novo_layout::entry_project::owner(tx.project(), e)
                            .is_some_and(|d| mine.contains(&d))
                    })
                })
            })
        })
        .map(|c| c.id)
        .collect();
    for id in all {
        let (x, y) = leaving
            .iter()
            .find(|(c, _)| *c == id)
            .map_or(bottom, |(_, at)| *at);
        if let Some(n) =
            novo_routing::entry::cable_need(tx.project(), id, novo_routing::Point::new(x, y))
        {
            needs.push(n);
        }
    }
    for e in ep::propose_entries(tx.project(), cab, &needs) {
        ep::set_entry(tx, cab, &e)?;
    }
    let (mut list, _) = ep::read(tx.project(), cab);
    // A cabinet whose supply wires belong to no cable still needs a way in for them: one gland in
    // the middle of the bottom wall (the wires without a cable take the nearest entry).
    if list.is_empty()
        && let Some(p) = plate
    {
        tx.set_property(
            cab,
            novo_layout::entries::key("supply"),
            Some(novo_core::Value::Text(format!(
                "bottom {:.0} {:.0} M32",
                p.width / 2.0,
                p.height
            ))),
        )?;
        list = ep::read(tx.project(), cab).0;
    }
    let assignment = novo_layout::entries::assign(&list, &needs);
    ep::write_assignment(tx, cab, &assignment)?;
    Ok(())
}

fn one(size: &novo_layout::sizing::EnclosureSize) -> EnclosureCatalog {
    let mut c = EnclosureCatalog::new();
    c.upsert(size.clone());
    c
}

/// How many devices of the cabinet the planner left without a place.
pub(crate) fn unplaced(tx: &Tx<'_>, cab: novo_core::StructureId) -> usize {
    let project = tx.project();
    let Some(layout) = load(project, cab) else {
        return usize::MAX;
    };
    let placed: std::collections::BTreeSet<u64> = layout.placements.iter().map(|q| q.id).collect();
    let off = novo_layout::model::off_plate_devices(project, cab);
    novo_layout::model::belonging(project, cab)
        .into_iter()
        .filter(|d| !off.contains(&d.id.raw()) && !placed.contains(&d.id.raw()))
        .count()
}

/// Takes away the rails, ducts and placements of an earlier try, so the next size is planned from
/// the same empty plate.
pub fn clear_plan(tx: &mut Tx<'_>, cab: novo_core::StructureId) -> ModelResult<()> {
    let placements: Vec<_> = tx
        .project()
        .all::<novo_core::CabinetPlacement>()
        .filter(|p| p.structure == cab)
        .map(|p| p.id)
        .collect();
    for id in placements {
        tx.remove(id)?;
    }
    let rails: Vec<_> = tx
        .project()
        .all::<novo_core::Rail>()
        .filter(|r| r.structure == cab)
        .map(|r| r.id)
        .collect();
    for id in rails {
        tx.remove(id)?;
    }
    Ok(())
}

/// What the app's finishing step does before the cabinet, without filing the pages through the
/// outline (every spec page names its structure): declares the sources, numbers the wires and gives
/// the parts their catalog data.
fn settle(tx: &mut Tx<'_>) -> ModelResult<()> {
    let catalog = novo_editor::Catalog::builtin();
    novo_editor::sources::declare_all(tx, &catalog)?;
    novo_editor::sources::refresh(tx, &catalog)?;
    novo_numbering::number_new_wires(tx)?;
    crate::gallery::give_parts_their_data(tx)?;
    // The parts' data can state what a source gives (a power supply's output voltage): read it now,
    // so the example opens with the same derivation the app makes after its first edit.
    novo_editor::sources::refresh(tx, &catalog)?;
    give_strips_a_limit(tx)
}

/// Terminal blocks are rated for about 100 C around them (feed-through blocks list -40 to +110 C),
/// so the heat result can judge a strip like any other device. A planning value, not a part's
/// data sheet: a strip that states its own limit keeps it.
fn give_strips_a_limit(tx: &mut Tx<'_>) -> ModelResult<()> {
    let strips: Vec<_> = tx
        .project()
        .devices()
        .filter(|d| d.kind == novo_core::DeviceKind::TerminalStrip)
        .filter(|d| !d.properties.contains_key("max_ambient_c"))
        .map(|d| d.id)
        .collect();
    for id in strips {
        tx.update::<novo_core::Device>(id, |d| {
            d.properties
                .insert("max_ambient_c".into(), novo_core::Value::Float(100.0));
        })?;
    }
    Ok(())
}

/// Names the project and states its supply.
/// The further project properties and the add-on blocks of the spec.
fn state_extras(tx: &mut Tx<'_>, spec: &Spec) -> ModelResult<()> {
    let ex = &spec.example;
    if !ex.properties.is_empty() {
        tx.set_info(|info| {
            for (k, v) in &ex.properties {
                // The same bytes in a Windows checkout with CRLF line ends (cog programs).
                let v = match v {
                    novo_core::Value::Text(t) => novo_core::Value::Text(t.replace("\r\n", "\n")),
                    other => other.clone(),
                };
                info.properties.insert(k.clone(), v);
            }
        })?;
    }
    for b in &ex.addon_blocks {
        tx.set_addon_block(
            &b.addon,
            &b.block,
            novo_core::AddonBlock {
                format: b.format,
                text: b.text.replace("\r\n", "\n"),
            },
        )?;
    }
    Ok(())
}

fn state_supply(tx: &mut Tx<'_>, spec: &Spec) -> ModelResult<()> {
    let ex = &spec.example;
    tx.set_info(|info| {
        info.name = ex.name.clone();
        info.description = ex.description.clone();
        info.properties.insert(
            novo_checks::calc_view::inputs::SUPPLY_VOLTAGE_V.into(),
            ex.supply_v.into(),
        );
        info.properties.insert(
            novo_checks::standards::keys::SUPPLY_SHORT_CIRCUIT_KA.into(),
            ex.short_circuit_ka.into(),
        );
    })
}
