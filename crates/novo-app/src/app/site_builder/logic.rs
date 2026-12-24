//! The Factory builder without any drawing: what the palette offers, how a machine is placed and
//! named, how two ports are linked, which findings the site has and what Generate writes. Pure
//! functions over `novo_site`, so the window stays thin and these are tested without a screen.

use std::collections::{BTreeMap, BTreeSet};

use novo_addons::AddonSet;
use novo_core::{AnyId, DeviceTag, Document, Result as CoreResult, Tx, Value};
use novo_site::interface::ModuleDescriptor;
use novo_site::model::regen::{Action, Desired, Generator, Owner, Plan};
use novo_site::model::{
    AreaId, AreaKind, DescriptorSnapshot, Finding, Instance, InstanceId, LinkId, NewInstance,
    Placement, PortKind, PortRef, Rect, Site,
};
use novo_site::plan::PlanData;
use novo_site::standin::{catalog::core_descriptors, site_model::snapshot_of};
use novo_workflow::append::append_project;

use super::machine;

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

pub(super) fn entry_of(d: &ModuleDescriptor) -> Entry {
    Entry {
        name: d.module.name.clone(),
        kit: d.module.kit.clone(),
        domain: format!("{:?}", d.module.domain).to_lowercase(),
        snapshot: snapshot_of(d),
        generator: d.module.generator.clone(),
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
    site.add_instance(NewInstance {
        name: format!("{} {n}", entry.name),
        tag_prefix: prefix,
        area,
        placement: Placement::at(px, py),
        wizard: entry
            .generator
            .iter()
            .map(|g| ("generator".to_string(), g.clone()))
            .collect(),
        snapshot: entry.snapshot.clone(),
    })
    .map_err(|e| e.to_string())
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

/// Where the ports of an instance sit on the plan (mm): inputs down the left edge, outputs down
/// the right edge, interlock, safety and bus along the bottom edge.
pub(in crate::app) fn port_spots(inst: &Instance) -> Vec<(String, PortKind, (f64, f64))> {
    let r = inst.footprint();
    let side = |k: PortKind| match k {
        PortKind::PowerIn | PortKind::SignalIn | PortKind::ProcessIn => 0,
        PortKind::PowerOut | PortKind::SignalOut | PortKind::ProcessOut => 1,
        _ => 2,
    };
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

/// In words, why a machine gets only its summary page and no schematics (`None` when its
/// descriptor names no generator, or names one the builder runs). The sentence says whether the
/// program even has the generator the descriptor names.
pub(in crate::app) fn generator_note(inst: &Instance) -> Option<String> {
    let g = inst.wizard.get("generator")?;
    if machine::runnable(g) {
        return None;
    }
    Some(
        if novo_addons::kit_content::generators::generator(g).is_some() {
            format!(
                "Its generator {g} exists, but the Factory builder does not run it yet: Generate makes a placeholder page for this machine."
            )
        } else {
            format!(
                "Its generator {g} is not in this program version: Generate makes a placeholder page for this machine, with no schematics."
            )
        },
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

/// The text of a generated page: what a reader needs to find the machine again.
fn describe(site: &Site, inst: &Instance) -> String {
    let area = inst
        .area
        .and_then(|a| site.areas.get(&a))
        .map_or("outside every area".to_string(), |a| {
            format!("+{} {}", a.code, a.name)
        });
    let mut links: Vec<String> = site
        .links_of(inst.id)
        .map(|l| {
            let other = if l.from.instance == inst.id {
                &l.to
            } else {
                &l.from
            };
            let o = site.instances.get(&other.instance).map_or("?", |i| &i.name);
            format!("{:?} to {o}.{}", l.kind, other.port)
        })
        .collect();
    links.sort();
    let kit = if inst.snapshot.stub {
        "core stand-in (placeholder)".to_string()
    } else {
        format!("{} {}", inst.snapshot.kit_id, inst.snapshot.kit_version)
    };
    let note = generator_note(inst).map_or(String::new(), |n| format!(" Note: {n}"));
    format!(
        "{} {}: {}, {} x {} mm, {area}, {kit}. Links: {}.{note}",
        inst.tag_prefix,
        inst.name,
        inst.snapshot.module_id,
        inst.snapshot.width_mm,
        inst.snapshot.depth_mm,
        if links.is_empty() {
            "none".to_string()
        } else {
            links.join("; ")
        }
    )
}

/// The key of the drawings a machine's generator adds, beside its summary page.
pub(in crate::app) const PROJECT_KEY: &str = "machine-project";

/// What Generate wants in the project: one overview page for the site, one summary page for each
/// machine, and the schematics of each machine whose generator the builder runs. Those are made
/// once and are then the user's: a later Generate leaves them as they are.
pub(in crate::app) fn desired(site: &Site) -> (Vec<Desired>, BTreeMap<String, (String, String)>) {
    let mut want = Vec::new();
    let mut pages = BTreeMap::new();
    let mut overview = format!(
        "Site {}: {} machines, {} links.",
        site.name,
        site.instances.len(),
        site.links.len()
    );
    for i in site.instances.values() {
        overview.push(' ');
        overview.push_str(&format!("{} {};", i.tag_prefix, i.name));
    }
    let key = "site-overview".to_string();
    want.push(Desired::new(Owner::Site, &key, "site", &overview));
    pages.insert(key, (format!("Site {}", site.name), overview));
    for i in site.instances.values() {
        let text = describe(site, i);
        let key = "machine-page".to_string();
        want.push(Desired::new(Owner::Instance(i.id), &key, "machines", &text));
        pages.insert(
            format!("{}:{}", i.id, key),
            (format!("{} {}", i.tag_prefix, i.name), text),
        );
        if let Some(g) = i.wizard.get("generator").filter(|g| machine::runnable(g)) {
            want.push(Desired::new(
                Owner::Instance(i.id),
                PROJECT_KEY,
                "machines",
                g,
            ));
        }
    }
    (want, pages)
}

/// Writes the pages `desired` asked for. `pages` maps the generator key to the page name and
/// title, and for an instance the key is `<instance id>:<key>`.
pub(in crate::app) struct PageGen {
    pub pages: BTreeMap<String, (String, String)>,
    /// What each new machine's generator built, and the structure it goes under.
    pub projects: BTreeMap<InstanceId, (Document, DeviceTag)>,
}

/// The generated projects `plan` will create, built before anything is changed, so a generator
/// that fails leaves the project untouched.
pub(in crate::app) fn build_projects(
    site: &Site,
    plan: &Plan,
) -> Result<BTreeMap<InstanceId, (Document, DeviceTag)>, String> {
    let mut out = BTreeMap::new();
    for e in &plan.entries {
        let (Owner::Instance(id), PROJECT_KEY, Action::Create) =
            (e.key.0, e.key.1.as_str(), e.action)
        else {
            continue;
        };
        let Some(inst) = site.instances.get(&id) else {
            continue;
        };
        let Some(g) = inst.wizard.get("generator") else {
            continue;
        };
        let doc = machine::build(g).map_err(|why| format!("{}: {why}", inst.name))?;
        out.insert(id, (doc, machine::structure(site, inst)));
    }
    Ok(out)
}

impl PageGen {
    fn find(&self, d: &Desired) -> (String, String) {
        let k = match d.owner {
            Owner::Instance(id) => format!("{id}:{}", d.key),
            _ => d.key.clone(),
        };
        self.pages.get(&k).cloned().unwrap_or_default()
    }
}

impl Generator for PageGen {
    fn create(&mut self, tx: &mut Tx<'_>, d: &Desired) -> CoreResult<AnyId> {
        if d.key == PROJECT_KEY
            && let Owner::Instance(id) = d.owner
            && let Some((doc, structure)) = self.projects.get(&id)
        {
            let done = append_project(tx, doc.project(), structure)?;
            // The first page it added stands for the machine's drawings.
            if let Some(page) = done.ids.iter().find(|i| matches!(i, AnyId::Page(_))) {
                return Ok(*page);
            }
        }
        let (name, title) = self.find(d);
        let p = tx.add_page(name)?;
        tx.set_property(p, "title", Some(Value::Text(title)))?;
        Ok(p.into())
    }
    fn update(&mut self, tx: &mut Tx<'_>, id: AnyId, d: &Desired) -> CoreResult<()> {
        if d.key == PROJECT_KEY {
            return Ok(());
        }
        let (_, title) = self.find(d);
        tx.set_property(id, "title", Some(Value::Text(title)))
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
