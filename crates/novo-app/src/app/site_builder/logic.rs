//! The Factory builder without any drawing: what the palette offers, how a machine is placed and
//! named, how two ports are linked, which findings the site has and what Generate writes. Pure
//! functions over `novo_site`, so the window stays thin and these are tested without a screen.

use std::collections::{BTreeMap, BTreeSet};

use novo_addons::AddonSet;
use novo_core::{
    AnyId, DeviceTag, Document, Page, PageId, Point, Result as CoreResult, TextContent,
    TextPlacement, Tx, Value,
};
use novo_site::interface::{CurrentKind, Direction, ModuleDescriptor, Port, PortSpec};
use novo_site::matcher::{Code, Verdict, connect};
use novo_site::model::regen::{Action, Desired, Generator, Owner, Plan};
use novo_site::model::{
    AreaId, AreaKind, DescriptorSnapshot, Finding, Instance, InstanceId, LinkId, NewInstance,
    Placement, PortKind, PortRef, PortSnapshot, Rect, Site,
};
use novo_site::plan::PlanData;
use novo_site::report::{Ratings, ratings_of};
use novo_site::standin::{catalog::core_descriptors, site_model::snapshot_of};
use novo_workflow::append::append_project;

use super::machine;
use super::replace;

/// One machine type the palette offers.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::app) struct Entry {
    pub name: String,
    /// `core` for the stand-ins, otherwise the id of the kit that ships it.
    pub kit: String,
    pub domain: String,
    pub snapshot: DescriptorSnapshot,
    /// The generator the descriptor names for this machine, if any.
    pub generator: Option<String>,
    /// The module's own answers for its generator.
    pub answers: Vec<(String, String)>,
}

/// The core stand-ins and every machine module of the running add-ons. A module that cannot be
/// read is left out and named in the second list, so the palette never lies about what it holds.
pub(in crate::app) fn palette(set: Option<&AddonSet>) -> (Vec<Entry>, Vec<String>) {
    let mut out: Vec<Entry> = core_descriptors().iter().map(entry_of).collect();
    let mut problems = Vec::new();
    if let Some(set) = set {
        for (addon, path) in set.contributions("machine-module") {
            let parsed = set
                .read_file(&addon, &path)
                .map_err(|e| e.to_string())
                .and_then(|b| String::from_utf8(b).map_err(|e| e.to_string()))
                .and_then(|t| ModuleDescriptor::from_toml(&t).map_err(|e| e.to_string()));
            match parsed {
                Ok(d) => {
                    let mut e = entry_of(&d);
                    e.snapshot.stub = false;
                    out.push(e);
                }
                Err(why) => problems.push(format!("{addon}: {path}: {why}")),
            }
        }
    }
    (out, problems)
}

/// The descriptors of every machine the palette can offer: what the site reports read their
/// ratings from. A kit's descriptor wins over a core one with the same id.
pub(in crate::app) fn ratings(set: Option<&AddonSet>) -> Ratings {
    let mut all: Vec<ModuleDescriptor> = core_descriptors();
    if let Some(set) = set {
        for (addon, path) in set.contributions("machine-module") {
            if let Some(d) = set
                .read_file(&addon, &path)
                .ok()
                .and_then(|b| String::from_utf8(b).ok())
                .and_then(|t| ModuleDescriptor::from_toml(&t).ok())
            {
                all.push(d);
            }
        }
    }
    ratings_of(all)
}

pub(super) fn entry_of(d: &ModuleDescriptor) -> Entry {
    Entry {
        name: d.module.name.clone(),
        kit: d.module.kit.clone(),
        domain: format!("{:?}", d.module.domain).to_lowercase(),
        snapshot: snapshot_of(d),
        generator: d.module.generator.clone(),
        answers: d
            .module
            .wizard_defaults
            .iter()
            .map(|(k, v)| {
                let text = v.as_str().map_or_else(|| v.to_string(), str::to_owned);
                (k.clone(), text)
            })
            .collect(),
    }
}

fn initials(module_id: &str) -> String {
    let last = module_id.rsplit('.').next().unwrap_or(module_id);
    let s: String = last
        .split(['-', '_'])
        .filter_map(|w| w.chars().next())
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if s.is_empty() { "M".into() } else { s }
}

/// Places `entry` with its footprint centred on `(x, y)` mm, snapped to `grid` mm. The name is
/// the module's name and a number; the tag prefix its initials and the same number.
pub(in crate::app) fn place(
    site: &mut Site,
    entry: &Entry,
    x: f64,
    y: f64,
    grid: f64,
) -> Result<InstanceId, String> {
    let snap = |v: f64| (v / grid).round() * grid;
    let (px, py) = (
        snap(x - entry.snapshot.width_mm / 2.0),
        snap(y - entry.snapshot.depth_mm / 2.0),
    );
    let same = site
        .instances
        .values()
        .filter(|i| i.snapshot.module_id == entry.snapshot.module_id)
        .count();
    let base = initials(&entry.snapshot.module_id);
    let mut n = same + 1;
    let prefix = loop {
        let p = format!("-{base}{n}");
        if !site.instances.values().any(|i| i.tag_prefix == p) {
            break p;
        }
        n += 1;
    };
    let area = site
        .areas
        .values()
        .find(|a| {
            a.outline.is_some_and(|o| {
                Rect::new(px, py, entry.snapshot.width_mm, entry.snapshot.depth_mm).overlaps(&o)
                    && o.contains(&Rect::new(
                        px,
                        py,
                        entry.snapshot.width_mm,
                        entry.snapshot.depth_mm,
                    ))
            })
        })
        .map(|a| a.id);
    let id = site
        .add_instance(NewInstance {
            name: format!("{} {n}", entry.name),
            tag_prefix: prefix,
            area,
            placement: Placement::at(px, py),
            wizard: entry
                .answers
                .iter()
                .cloned()
                .chain(
                    entry
                        .generator
                        .iter()
                        .map(|g| ("generator".to_string(), g.clone())),
                )
                .collect(),
            snapshot: entry.snapshot.clone(),
        })
        .map_err(|e| e.to_string())?;
    let inst = site.instance_mut(id).map_err(|e| e.to_string())?;
    inst.needs_estop = takes_estop(&inst.snapshot);
    Ok(id)
}

/// Whether a new machine asks for an emergency stop: only where its kit can deliver one, which
/// is a safety port. The core pump, belt and motor stand-ins have none but do move; the core
/// E-stop is the stop itself. Boards, PLCs and tanks start without the requirement.
pub(in crate::app) fn takes_estop(snapshot: &novo_site::model::DescriptorSnapshot) -> bool {
    match snapshot.module_id.as_str() {
        "core.pump" | "core.belt" | "core.motor-load" => true,
        "core.e-stop" => false,
        _ => snapshot.ports.iter().any(|p| p.kind == PortKind::Safety),
    }
}

/// Gives machines saved before the module's answers were kept those answers.
pub(in crate::app) fn fill_answers(site: &mut Site, palette: &[Entry]) {
    let ids: Vec<InstanceId> = site.instances.keys().copied().collect();
    for id in ids {
        let Ok(inst) = site.instance_mut(id) else {
            continue;
        };
        let Some(entry) = palette
            .iter()
            .find(|e| e.snapshot.module_id == inst.snapshot.module_id)
        else {
            continue;
        };
        for (key, value) in &entry.answers {
            inst.wizard
                .entry(key.clone())
                .or_insert_with(|| value.clone());
        }
    }
}

/// Adds a rectangular area of 8 m by 6 m with its top-left corner at `(x, y)` mm.
pub(in crate::app) fn add_area(site: &mut Site, x: f64, y: f64) -> Result<AreaId, String> {
    let mut n = site.areas.len() + 1;
    let code = loop {
        let c = format!("A{n}");
        if !site.areas.values().any(|a| a.code == c) {
            break c;
        }
        n += 1;
    };
    site.add_area(
        &format!("Area {n}"),
        &code,
        AreaKind::Other,
        None,
        Some(Rect::new(x, y, 8000.0, 6000.0)),
    )
    .map_err(|e| e.to_string())
}

/// Links two ports whichever one the user clicked first: an input is swapped to the end it
/// belongs at. The refusal is a plain sentence.
pub(in crate::app) fn link(site: &mut Site, a: PortRef, b: PortRef) -> Result<LinkId, String> {
    let kind_of = |site: &Site, r: &PortRef| site.port(r).map(|(_, p)| p.kind);
    let (ka, kb) = (
        kind_of(site, &a).map_err(|e| e.to_string())?,
        kind_of(site, &b).map_err(|e| e.to_string())?,
    );
    let a_is_input = matches!(
        ka,
        PortKind::PowerIn | PortKind::SignalIn | PortKind::ProcessIn
    );
    let b_is_output = matches!(
        kb,
        PortKind::PowerOut | PortKind::SignalOut | PortKind::ProcessOut
    );
    let (from, to) = if a_is_input && b_is_output {
        (b, a)
    } else {
        (a, b)
    };
    site.add_link(from, to).map_err(|e| e.to_string())
}

/// A link drawn by hand. One that carries the emergency stop also puts the machine under the
/// site's stop function, so the check counts it.
pub(in crate::app) fn link_by_hand(
    site: &mut Site,
    ratings: &Ratings,
    a: PortRef,
    b: PortRef,
) -> Result<LinkId, String> {
    refuse_two_ends_alike(site, ratings, &a, &b)?;
    let id = link(site, a.clone(), b.clone())?;
    novo_site::report::autowire::stop_linked(site, ratings, &a, &b);
    Ok(id)
}

/// A safety or interlock signal goes from an output to an input: two inputs cannot drive each
/// other, nor two outputs. A port whose descriptor is not at hand is left to the model.
fn refuse_two_ends_alike(
    site: &Site,
    ratings: &Ratings,
    a: &PortRef,
    b: &PortRef,
) -> Result<(), String> {
    match two_ends_alike(site, ratings, a, b) {
        Some(both) => Err(format!("{both}: link an output to an input")),
        None => Ok(()),
    }
}

/// Which way a safety or interlock port of this machine goes; `None` for other ports and where
/// the descriptor is not at hand.
pub(in crate::app) fn signal_direction(
    ratings: &Ratings,
    module_id: &str,
    port: &PortSnapshot,
) -> Option<Direction> {
    if !matches!(port.kind, PortKind::Safety | PortKind::Interlock) {
        return None;
    }
    let d = ratings.get(module_id)?;
    Some(d.ports.iter().find(|p| p.id.as_str() == port.id)?.direction)
}

fn two_ends_alike(site: &Site, ratings: &Ratings, a: &PortRef, b: &PortRef) -> Option<String> {
    let end = |r: &PortRef| {
        let (inst, port) = site.port(r).ok()?;
        let direction = signal_direction(ratings, &inst.snapshot.module_id, port)?;
        Some((format!("{} {}", inst.name, port.shown()), direction))
    };
    let ((a, da), (b, db)) = (end(a)?, end(b)?);
    let word = match (da, db) {
        (Direction::In, Direction::In) => "inputs",
        (Direction::Out, Direction::Out) => "outputs",
        _ => return None,
    };
    Some(format!("{a} and {b} are both {word}"))
}

/// Removes a link, and with a stop link the machine's place under the stop function.
pub(in crate::app) fn unlink(
    site: &mut Site,
    ratings: &Ratings,
    id: LinkId,
) -> novo_site::model::SiteResult<()> {
    let ends = site.links.get(&id).map(|l| (l.from.clone(), l.to.clone()));
    site.remove_link(id)?;
    if let Some((a, b)) = ends {
        novo_site::report::autowire::stop_unlinked(site, ratings, &a, &b);
    }
    Ok(())
}

/// The edge of a machine a port sits on: 0 left (inputs), 1 right (outputs), 2 bottom.
pub(in crate::app) fn port_side(kind: PortKind) -> usize {
    match kind {
        PortKind::PowerIn | PortKind::SignalIn | PortKind::ProcessIn => 0,
        PortKind::PowerOut | PortKind::SignalOut | PortKind::ProcessOut => 1,
        _ => 2,
    }
}

/// Where the ports of an instance sit on the plan (mm): inputs down the left edge, outputs down
/// the right edge, interlock, safety and bus along the bottom edge.
pub(in crate::app) fn port_spots(inst: &Instance) -> Vec<(String, PortKind, (f64, f64))> {
    let r = inst.footprint();
    let side = port_side;
    let mut count = [0usize; 3];
    for p in &inst.snapshot.ports {
        count[side(p.kind)] += 1;
    }
    let mut seen = [0usize; 3];
    inst.snapshot
        .ports
        .iter()
        .map(|p| {
            let s = side(p.kind);
            let t = (seen[s] as f64 + 1.0) / (count[s] as f64 + 1.0);
            seen[s] += 1;
            let at = match s {
                0 => (r.x, r.y + r.h * t),
                1 => (r.x + r.w, r.y + r.h * t),
                _ => (r.x + r.w * t, r.y + r.h),
            };
            (p.id.clone(), p.kind, at)
        })
        .collect()
}

/// In words, that a machine gets only its summary page and no schematics (`None` when its
/// descriptor names no generator, or names one the builder runs).
pub(in crate::app) fn generator_note(inst: &Instance) -> Option<String> {
    let g = inst.wizard.get("generator")?;
    if machine::draws(inst) {
        return None;
    }
    if machine::runnable(g) {
        return Some(
            "There is no design for this kind of machine yet: Generate makes only a summary page for it."
                .into(),
        );
    }
    Some(
        "No schematics are drawn for this machine yet: Generate makes only a summary page for it."
            .into(),
    )
}

/// Every finding of the site: the model, the site-level safety model and the plan checks.
pub(in crate::app) fn findings(site: &Site, plan: &PlanData) -> Vec<Finding> {
    let mut out = novo_site::model::validate(site);
    out.extend(novo_site::model::safety::check(site));
    out.extend(novo_site::plan::checks::run(site, plan));
    for i in site.instances.values() {
        if let Some(why) = generator_note(i) {
            out.push(Finding {
                code: "SB-01",
                severity: novo_site::model::Severity::Warning,
                message: format!("{}: {why}", i.name),
                basis: "The kit's descriptor names a generator; the program decides whether it can run it",
            });
        }
    }
    out.sort_by(|a, b| b.severity.cmp(&a.severity).then(a.code.cmp(b.code)));
    out
}

/// Machines on the site that no installed kit offers any more.
pub(in crate::app) fn missing_kit_findings(site: &Site, palette: &[Entry]) -> Vec<Finding> {
    site.instances
        .values()
        .filter(|i| {
            !palette
                .iter()
                .any(|e| e.snapshot.module_id == i.snapshot.module_id)
        })
        .map(|i| Finding {
            code: "SB-05",
            severity: novo_site::model::Severity::Warning,
            message: format!(
                "{}: the kit with this machine is not installed; add it again from Add-ons",
                i.name
            ),
            basis: "The machine is kept as it was placed",
        })
        .collect()
}

/// [`findings`] and what the ratings say about each supply and signal link.
pub(in crate::app) fn all_findings(
    site: &Site,
    plan: &PlanData,
    ratings: &Ratings,
) -> Vec<Finding> {
    let mut out = findings(site, plan);
    out.extend(link_findings(site, ratings));
    out.extend(open_signal_findings(site, plan, ratings));
    out.sort_by(|a, b| b.severity.cmp(&a.severity).then(a.code.cmp(b.code)));
    out
}

/// PLC signals Generate draws without connecting them to the machine they are meant for.
fn open_signal_findings(site: &Site, plan: &PlanData, ratings: &Ratings) -> Vec<Finding> {
    super::plc_pages::plan(site, plan, ratings)
        .open
        .into_iter()
        .map(|(signal, output)| {
            let what = if output {
                "the PLC cabinet draws its relay, but the contact is not wired into the machine's circuit, so the PLC does not start it"
            } else {
                "the PLC input is not wired to the machine's contactor, so the PLC does not read it"
            };
            Finding {
                code: "SB-06",
                severity: novo_site::model::Severity::Warning,
                message: format!("{signal}: {what} as drawn; wire it by hand"),
                basis: "Generate does not yet wire into a machine's own drawing",
            }
        })
        .collect()
}

/// A single-phase AC load taken between one phase and neutral of a three-phase source (230 V
/// from 400 V): the matcher wants equal phase counts, the site does not.
fn phase_to_neutral(a: &Port, b: &Port) -> bool {
    let (src, load) = match (&a.spec, &b.spec) {
        (PortSpec::Power(a_spec), PortSpec::Power(b_spec)) if a.direction == Direction::Out => {
            (a_spec, b_spec)
        }
        (PortSpec::Power(a_spec), PortSpec::Power(b_spec)) => (b_spec, a_spec),
        _ => return false,
    };
    let phase_v = src.voltage_v / 3f64.sqrt();
    src.current == CurrentKind::Ac
        && load.current == CurrentKind::Ac
        && (src.phases, load.phases) == (3, 1)
        && (load.voltage_v - phase_v).abs() <= 0.10 * phase_v
}

/// Links whose two ports do not go together (24 V DC into a 400 V motor supply), and water
/// links whose pressure does not fit.
fn link_findings(site: &Site, ratings: &Ratings) -> Vec<Finding> {
    let mut out = Vec::new();
    for l in site.links.values() {
        let (Ok((fi, fp)), Ok((ti, tp))) = (site.port(&l.from), site.port(&l.to)) else {
            continue;
        };
        // A link made before two inputs or two outputs were refused is still in the site.
        if let Some(both) = two_ends_alike(site, ratings, &l.from, &l.to) {
            out.push(Finding {
                code: "SB-02",
                severity: novo_site::model::Severity::Warning,
                message: format!("{both}: delete the link and link an output to an input"),
                basis: "The directions of the two ports in the machine descriptions",
            });
        }
        if !matches!(
            fp.kind,
            PortKind::PowerOut | PortKind::SignalOut | PortKind::ProcessOut
        ) {
            continue;
        }
        let port = |i: &Instance, id: &str| ratings.get(&i.snapshot.module_id)?.port(id);
        let (Some(a), Some(b)) = (port(fi, &fp.id), port(ti, &tp.id)) else {
            continue;
        };
        let proposal = connect(a, b);
        let label = |p: &Port, id: &str| {
            if p.name.is_empty() {
                id.to_owned()
            } else {
                p.name.clone()
            }
        };
        let what = format!(
            "{} {} to {} {}",
            fi.name,
            label(a, &fp.id),
            ti.name,
            label(b, &tp.id)
        );
        // Of a water link only the pressure is judged, as a warning: a booster pump may be the
        // answer.
        if fp.kind == PortKind::ProcessOut {
            for f in proposal.errors().filter(|f| f.code == Code::Pressure) {
                out.push(Finding {
                    code: "SB-04",
                    severity: novo_site::model::Severity::Warning,
                    message: format!("{what}: {}", f.detail),
                    basis: "The two ports' ratings in the machine descriptions; planning values",
                });
            }
            continue;
        }
        let neutral = phase_to_neutral(a, b);
        // The first reason says enough: the later ones follow from it.
        if let Some(f) = proposal
            .errors()
            .find(|f| !(neutral && f.code == Code::PhaseCount))
        {
            out.push(Finding {
                code: "SB-02",
                severity: novo_site::model::Severity::Error,
                message: format!("{what}: {}", f.detail),
                basis: "The two ports' ratings in the machine descriptions; planning values",
            });
        }
        if proposal.verdict == Verdict::Converter && fp.kind == PortKind::PowerOut {
            out.push(Finding {
                code: "SB-03",
                severity: novo_site::model::Severity::Info,
                message: format!(
                    "{what}: the voltages differ, so a transformer or power supply is needed between them; Generate does not draw one"
                ),
                basis: "The two ports' ratings in the machine descriptions; planning values",
            });
        }
    }
    out
}

/// The key of the drawings a machine's generator adds, beside its summary page.
pub(in crate::app) const PROJECT_KEY: &str = "machine-project";

/// One page Generate writes: its name, title and the lines drawn on it.
#[derive(Debug, Clone, Default, PartialEq)]
pub(in crate::app) struct PageText {
    pub name: String,
    pub title: String,
    pub lines: Vec<String>,
}

impl PageText {
    fn hash_text(&self) -> String {
        format!("{}\n{}", self.title, self.lines.join("\n"))
    }
}

/// What Generate wants in the project: one overview page for the site, one summary page for each
/// machine, and the schematics of each machine whose generator the builder runs. Those are made
/// once and are then the user's: a later Generate leaves them as they are.
pub(in crate::app) fn desired(site: &Site) -> (Vec<Desired>, BTreeMap<String, PageText>) {
    let mut want = Vec::new();
    let mut pages = BTreeMap::new();
    let key = "site-overview".to_string();
    let overview = overview_page(site);
    want.push(Desired::new(
        Owner::Site,
        &key,
        "site",
        &overview.hash_text(),
    ));
    pages.insert(key, overview);
    for i in site.instances.values() {
        let mut page = machine_page(site, i);
        page.lines.extend(super::board_feed::page_lines(site, i));
        let key = "machine-page".to_string();
        want.push(Desired::new(
            Owner::Instance(i.id),
            &key,
            "machines",
            &page.hash_text(),
        ));
        pages.insert(format!("{}:{}", i.id, key), page);
        if let Some(g) = i.wizard.get("generator").filter(|_| machine::draws(i))
            && !super::board_feed::undrawn(site, i)
        {
            want.push(Desired::new(
                Owner::Instance(i.id),
                PROJECT_KEY,
                "machines",
                &machine::answers(g, &machine::wizard(site, i)),
            ));
        }
    }
    (want, pages)
}

fn area_name(site: &Site, inst: &Instance) -> String {
    inst.area
        .and_then(|a| site.areas.get(&a))
        .map_or("outside every area".to_string(), |a| {
            format!("+{} {}", a.code, a.name)
        })
}

/// `-B1 Infeed belt`, or `?` for a machine that is gone.
fn machine_name(site: &Site, id: InstanceId) -> String {
    site.instances
        .get(&id)
        .map_or("?".into(), |i| format!("{} {}", i.tag_prefix, i.name))
}

/// The name a person reads for a port of a machine on the site.
fn port_name<'a>(site: &'a Site, id: InstanceId, port: &'a str) -> &'a str {
    site.instances
        .get(&id)
        .and_then(|i| i.snapshot.port(port))
        .map_or(port, |p| p.shown())
}

/// Where a machine comes from, in words.
pub(in crate::app) fn source_of(inst: &Instance) -> String {
    if inst.snapshot.stub {
        "Simple stand-in machine".to_string()
    } else {
        format!(
            "From the {} add-on, version {}",
            inst.snapshot.kit_id, inst.snapshot.kit_version
        )
    }
}

fn overview_page(site: &Site) -> PageText {
    let mut lines = vec![
        format!(
            "Site {}: {} machines, {} links.",
            site.name,
            site.instances.len(),
            site.links.len()
        ),
        String::new(),
        "Machines".into(),
    ];
    for i in site.instances.values() {
        lines.push(format!(
            "{} {}: {}",
            i.tag_prefix,
            i.name,
            area_name(site, i)
        ));
    }
    let mut links: Vec<String> = site
        .links
        .values()
        .map(|l| {
            format!(
                "{}, {} to {}, {} ({:?})",
                machine_name(site, l.from.instance),
                port_name(site, l.from.instance, &l.from.port),
                machine_name(site, l.to.instance),
                port_name(site, l.to.instance, &l.to.port),
                l.kind
            )
        })
        .collect();
    links.sort();
    if !links.is_empty() {
        lines.push(String::new());
        lines.push("Links".into());
        lines.append(&mut links);
    }
    PageText {
        name: format!("Site {}", site.name),
        title: "Machines and links of the site".into(),
        lines,
    }
}

fn machine_page(site: &Site, inst: &Instance) -> PageText {
    let mut lines = vec![
        format!("{} {}", inst.tag_prefix, inst.name),
        source_of(inst),
        format!(
            "Footprint {} x {} mm, {}",
            inst.snapshot.width_mm,
            inst.snapshot.depth_mm,
            area_name(site, inst)
        ),
        String::new(),
        "Connections".into(),
    ];
    let mut links: Vec<String> = site
        .links_of(inst.id)
        .map(|l| {
            let (own, other) = if l.from.instance == inst.id {
                (&l.from, &l.to)
            } else {
                (&l.to, &l.from)
            };
            format!(
                "{} to {}, {} ({:?})",
                port_name(site, inst.id, &own.port),
                machine_name(site, other.instance),
                port_name(site, other.instance, &other.port),
                l.kind
            )
        })
        .collect();
    links.sort();
    if links.is_empty() {
        links.push("none".into());
    }
    lines.append(&mut links);
    if let Some(note) = generator_note(inst) {
        lines.push(String::new());
        lines.extend(wrap(&format!("Note: {note}"), 90));
    }
    PageText {
        name: format!("{} {}", inst.tag_prefix, inst.name),
        title: inst.name.clone(),
        lines,
    }
}

pub(super) fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut out = vec![String::new()];
    for word in text.split_whitespace() {
        let line = out.last_mut().expect("never empty");
        if !line.is_empty() && line.len() + word.len() >= width {
            out.push(word.into());
        } else {
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
    }
    out
}

/// The property that marks a text Generate wrote, holding what it wrote.
const GENERATED_TEXT: &str = "site.text";

/// Draws `lines` in two columns, small enough that all of them fit the sheet.
pub(super) fn write_lines(tx: &mut Tx<'_>, page: PageId, lines: &[String]) -> CoreResult<()> {
    let (width, height) = tx
        .project()
        .page(page)
        .map_or((420.0, 297.0), |p| p.format.size_mm());
    let per_column = lines.len().div_ceil(2).max(1);
    let step = ((height - 70.0) / per_column as f64).min(6.0);
    for (n, line) in lines.iter().enumerate() {
        if line.is_empty() {
            continue;
        }
        let (column, row) = (n / per_column, n % per_column);
        let id = tx.add_text(
            page,
            TextContent::Literal { text: line.clone() },
            TextPlacement {
                offset: Point::new(20.0 + column as f64 * width / 2.0, 20.0 + row as f64 * step),
                ..Default::default()
            },
            None,
        )?;
        tx.set_property(id, GENERATED_TEXT, Some(Value::Text(line.clone())))?;
        let size = (step * 0.6).min(3.5);
        tx.set_text(id, None, Some(size))?;
    }
    Ok(())
}

/// Removes the texts Generate wrote on `page` that nobody changed since.
fn clear_lines(tx: &mut Tx<'_>, page: PageId) -> CoreResult<()> {
    let ours: Vec<AnyId> = tx
        .project()
        .texts()
        .filter(|t| {
            t.page == page
                && matches!(
                    (&t.content, t.properties.get(GENERATED_TEXT)),
                    (TextContent::Literal { text }, Some(Value::Text(was))) if text == was
                )
        })
        .map(|t| t.id.into())
        .collect();
    for id in ours {
        tx.remove(id)?;
    }
    Ok(())
}

/// Writes the pages `desired` asked for. `pages` maps the generator key to the page name and
/// title, and for an instance the key is `<instance id>:<key>`.
pub(in crate::app) struct PageGen {
    pub pages: BTreeMap<String, PageText>,
    /// What each new machine's generator built, and the structure it goes under.
    pub projects: Built,
    /// Drawings of the site as a whole (switchboard, PLC cabinet) by their mark's name, with
    /// the function tag they go under.
    pub cabinets: BTreeMap<&'static str, (Document, &'static str)>,
}

/// One machine whose project Generate has to draw.
pub(in crate::app) struct MachineWork {
    id: InstanceId,
    pub name: String,
    pub(super) generator: String,
    wizard: BTreeMap<String, String>,
    structure: DeviceTag,
}

/// Each drawn machine's project and the structure it goes under.
pub(in crate::app) type Built = BTreeMap<InstanceId, (Document, DeviceTag)>;

/// The machines `plan` creates drawings for, with all that drawing them needs, so it can be done
/// away from the site (on a worker thread).
pub(in crate::app) fn machine_work(
    site: &Site,
    plan: &Plan,
    redrawn: &[(Owner, String)],
) -> Vec<MachineWork> {
    plan.entries
        .iter()
        .filter_map(|e| {
            let (Owner::Instance(id), PROJECT_KEY) = (e.key.0, e.key.1.as_str()) else {
                return None;
            };
            if e.action != Action::Create && !redrawn.contains(&e.key) {
                return None;
            }
            let inst = site.instances.get(&id)?;
            Some(MachineWork {
                id,
                name: inst.name.clone(),
                generator: inst.wizard.get("generator")?.clone(),
                wizard: machine::wizard(site, inst),
                structure: machine::structure(site, inst),
            })
        })
        .collect()
}

/// Draws every machine's project. `go_on` is told how many are done and the next one's name;
/// answering false stops the work.
pub(in crate::app) fn draw(
    work: &[MachineWork],
    mut go_on: impl FnMut(usize, &str) -> bool,
) -> Result<Built, String> {
    let mut out = BTreeMap::new();
    for (done, w) in work.iter().enumerate() {
        if !go_on(done, &w.name) {
            return Err("Cancelled".into());
        }
        let doc =
            machine::build(&w.generator, &w.wizard).map_err(|why| format!("{}: {why}", w.name))?;
        out.insert(w.id, (doc, w.structure.clone()));
    }
    Ok(out)
}

/// The generated projects `plan` will create, built before anything is changed, so a generator
/// that fails leaves the project untouched.
#[cfg(test)]
pub(in crate::app) fn build_projects(site: &Site, plan: &Plan) -> Result<Built, String> {
    draw(&machine_work(site, plan, &[]), |_, _| true)
}

impl PageGen {
    fn find(&self, d: &Desired) -> PageText {
        let k = match d.owner {
            Owner::Instance(id) => format!("{id}:{}", d.key),
            _ => d.key.clone(),
        };
        self.pages.get(&k).cloned().unwrap_or_default()
    }
}

/// Puts `doc` under `structure`, taking the place of the drawings stamped for `d` when they
/// are untouched. The first page it added stands for the drawings.
fn append_stamped(
    tx: &mut Tx<'_>,
    d: &Desired,
    doc: &Document,
    structure: &DeviceTag,
) -> CoreResult<Option<AnyId>> {
    if let Some(old) = replace::untouched(tx.project(), d.owner, &d.key) {
        replace::remove(tx, &old)?;
    }
    let done = append_project(tx, doc.project(), structure)?;
    replace::stamp(tx, d.owner, &d.key, &done.ids)?;
    Ok(done
        .ids
        .iter()
        .find(|i| matches!(i, AnyId::Page(_)))
        .copied())
}

impl Generator for PageGen {
    fn create(&mut self, tx: &mut Tx<'_>, d: &Desired) -> CoreResult<AnyId> {
        if d.owner == Owner::Site
            && let Some((doc, function)) = self.cabinets.get(d.key.as_str())
        {
            let structure = DeviceTag {
                function: Some((*function).to_owned())
                    .filter(|f| !f.is_empty())
                    .into_iter()
                    .collect(),
                location: Vec::new(),
                product: Vec::new(),
            };
            if let Some(page) = append_stamped(tx, d, doc, &structure)? {
                return Ok(page);
            }
        }
        if d.key == PROJECT_KEY
            && let Owner::Instance(id) = d.owner
            && let Some((doc, structure)) = self.projects.get(&id)
            && let Some(page) = append_stamped(tx, d, doc, structure)?
        {
            return Ok(page);
        }
        let page = self.find(d);
        let p = tx.add_page(page.name)?;
        tx.update::<Page>(p, |x| x.title = page.title)?;
        write_lines(tx, p, &page.lines)?;
        Ok(p.into())
    }
    fn update(&mut self, tx: &mut Tx<'_>, id: AnyId, d: &Desired) -> CoreResult<()> {
        // Generated drawings are the user's once made.
        if d.key == PROJECT_KEY || self.cabinets.contains_key(d.key.as_str()) {
            return Ok(());
        }
        let page = self.find(d);
        if let AnyId::Page(p) = id {
            tx.update::<Page>(p, |x| x.title = page.title)?;
            clear_lines(tx, p)?;
            write_lines(tx, p, &page.lines)?;
        }
        Ok(())
    }
    fn remove(&mut self, tx: &mut Tx<'_>, id: AnyId) -> CoreResult<()> {
        // A removed machine's summary page goes; its drawings are the user's and stay.
        // Summary pages belong to no structure; a machine's drawings are under its own.
        if let AnyId::Page(p) = id
            && tx
                .project()
                .page(p)
                .is_some_and(|p| !p.structure.is_empty())
        {
            return Ok(());
        }
        tx.remove(id)
    }
}

/// The owners one Generate covers: the site and every machine on it.
pub(in crate::app) fn scope(site: &Site) -> BTreeSet<Owner> {
    let mut s: BTreeSet<Owner> = site.instances.keys().map(|i| Owner::Instance(*i)).collect();
    s.insert(Owner::Site);
    s
}

/// Why Generate is greyed out: the first error, what to do about a missing emergency stop, and
/// how many more there are. `None` when nothing blocks it.
pub(in crate::app) fn blocked_reason(findings: &[Finding]) -> Option<String> {
    let mut errors = findings
        .iter()
        .filter(|f| f.severity == novo_site::model::Severity::Error);
    let first = errors.next()?;
    let mut why = format!("Cannot generate yet. {}.", first.message);
    if first.code == "SAF-03" {
        why.push_str(
            " Place an E-stop chain and link it to the machine's stop input, or use Site report > \
             Wire the gaps, or select the machine and untick \"Emergency stop must \
             reach this machine\".",
        );
    }
    let more = errors.count();
    if more > 0 {
        why.push_str(&format!(" {more} more in Findings."));
    }
    Some(why)
}
