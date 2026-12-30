//! The site's switchboard: one motor feeder for each machine that has no generator of its own,
//! drawn by the lineup generator (main circuit, control circuit, cables and cabinet). Sizes are
//! the planning model's and the drawings are the user's once made.

use novo_core::Document;
use novo_examples::lineup::sizing::STANDARD_KW;
use novo_examples::lineup::{
    FeederRow, RemoteFeeder, SafetyArea, SectionContent, SectionDef, SignalGroup, SupplyInput,
    lineup_from_rows,
};
use novo_site::model::{Instance, Site};
use novo_site::report::Ratings;

use super::machine;

/// The stable name of the switchboard drawings in the site's ownership marks.
pub(super) const KEY: &str = "switchboard-project";

/// Planning current per kW at 400 V, the lineup generator's own figure.
const AMPS_PER_KW: f64 = 1.8;
/// Added to the plan distance for the runs up and down at both ends, m.
const RUN_ALLOWANCE_M: f64 = 5.0;
/// Below this voltage a supply is a control supply, not a motor feeder.
const MOTOR_VOLTS: f64 = 100.0;

/// The feeders the site asks for, and what was left out in plain words.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Feeders {
    pub rows: Vec<FeederRow>,
    /// The site has an emergency stop: the switchboard gets a safety relay section whose
    /// contactors drop the control supply of the feeders.
    pub safety: bool,
    /// Each row's machine name and tag (`B2`).
    pub tags: Vec<(String, String)>,
    /// The rows the PLC cabinet starts or reads.
    pub remote: Vec<RemoteFeeder>,
    pub notes: Vec<String>,
}

fn supply_port(site: &Site, ratings: &Ratings, inst: &Instance) -> Option<(f64, Vec<String>)> {
    use novo_site::interface::{Direction, PortSpec};
    let d = ratings.get(&inst.snapshot.module_id)?;
    let out = d
        .ports
        .iter()
        .any(|p| p.direction == Direction::Out && matches!(p.spec, PortSpec::Power(_)));
    if out {
        return None; // a board feeds others; it is not a motor
    }
    let _ = site;
    d.ports.iter().find_map(|p| match &p.spec {
        PortSpec::Power(s) if p.direction == Direction::In && s.voltage_v >= MOTOR_VOLTS => Some((
            s.rated_current_a,
            s.feeders
                .iter()
                .map(|f| format!("{f:?}").to_lowercase())
                .collect(),
        )),
        _ => None,
    })
}

/// The centre of the board that feeds `inst`, or of the first board on the site.
fn board_of<'a>(site: &'a Site, ratings: &Ratings, inst: &Instance) -> Option<&'a Instance> {
    let feeds_others = |i: &Instance| {
        ratings.get(&i.snapshot.module_id).is_some_and(|d| {
            d.ports.iter().any(|p| {
                p.direction == novo_site::interface::Direction::Out
                    && matches!(p.spec, novo_site::interface::PortSpec::Power(_))
            })
        })
    };
    site.links
        .values()
        .filter(|l| l.to.instance == inst.id)
        .filter_map(|l| site.instances.get(&l.from.instance))
        .find(|i| feeds_others(i))
        .or_else(|| site.instances.values().find(|i| feeds_others(i)))
}

pub(super) fn run_length(from: Option<&Instance>, to: &Instance) -> f64 {
    let Some(from) = from else {
        return 20.0;
    };
    let (a, b) = (from.footprint(), to.footprint());
    let dx = ((a.x + a.w / 2.0) - (b.x + b.w / 2.0)).abs();
    let dy = ((a.y + a.h / 2.0) - (b.y + b.h / 2.0)).abs();
    ((dx + dy) / 1000.0 + RUN_ALLOWANCE_M).ceil()
}

/// Feeders in one enclosure of a switchboard that has sections.
const PER_SECTION: usize = 8;

/// Whether the switchboard draws the feeder of `inst`: it draws none of its own and takes power.
pub(super) fn feeds(ratings: &Ratings, site: &Site, inst: &Instance) -> bool {
    !inst
        .wizard
        .get("generator")
        .is_some_and(|g| machine::runnable(g))
        && supply_port(site, ratings, inst).is_some()
}

/// The machine's tag as the continuation points name it.
pub(super) fn tag_of(inst: &Instance) -> String {
    inst.tag_prefix
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect()
}

/// The name of the run command (`RUN`) or feedback (`FB`) points of a machine's feeder.
pub(super) fn link_name(inst: &Instance, what: &str) -> String {
    format!("PLC.{}.{what}", tag_of(inst))
}

/// One row per machine that needs a motor feeder and is not drawn by its own generator.
pub(super) fn plan(site: &Site, ratings: &Ratings) -> Feeders {
    let mut out = Feeders {
        safety: site
            .instances
            .values()
            .any(|i| i.snapshot.module_id == "core.e-stop"),
        ..Feeders::default()
    };
    for inst in site.instances.values() {
        if inst
            .wizard
            .get("generator")
            .is_some_and(|g| machine::runnable(g))
        {
            continue;
        }
        let Some((amps, feeders)) = supply_port(site, ratings, inst) else {
            continue;
        };
        let wanted = amps / AMPS_PER_KW;
        // Rounding up never undersizes; a hair over a size is that size.
        let Some(&kw) = STANDARD_KW.iter().find(|k| **k >= wanted * 0.95) else {
            out.notes.push(format!(
                "{}: {wanted:.0} kW is above the planning model's sizes; no feeder is drawn",
                inst.name
            ));
            continue;
        };
        let drive_only = !feeders.is_empty() && feeders.iter().all(|f| f.contains("drive"));
        out.tags.push((inst.name.clone(), tag_of(inst)));
        out.rows.push(FeederRow {
            name: inst.name.clone(),
            count: 1,
            power_kw: kw,
            starter: if drive_only { "drive" } else { "dol" }.to_owned(),
            control: "local".to_owned(),
            length_m: run_length(board_of(site, ratings, inst), inst),
            heater: false,
            spare: false,
            section: String::new(),
        });
    }
    out
}

impl Feeders {
    /// Connects the rows to the signals the PLC pages draw.
    pub(super) fn connect(&mut self, signals: &[SignalGroup]) {
        let has = |name: String| {
            signals
                .iter()
                .any(|g| g.link.as_ref() == Some(&name))
                .then_some(name)
        };
        self.remote = self
            .tags
            .iter()
            .filter_map(|(feeder, tag)| {
                let r = RemoteFeeder {
                    feeder: feeder.clone(),
                    run: has(format!("PLC.{tag}.RUN")),
                    feedback: has(format!("PLC.{tag}.FB")),
                };
                (r.run.is_some() || r.feedback.is_some()).then_some(r)
            })
            .collect();
    }
}

/// What makes the drawings different, for the ownership mark.
pub(super) fn hash_text(f: &Feeders) -> String {
    let rows = f
        .rows
        .iter()
        .map(|r| format!("{};{};{};{}", r.name, r.power_kw, r.starter, r.length_m))
        .collect::<Vec<_>>()
        .join("\n");
    let remote = f
        .remote
        .iter()
        .map(|r| format!("{};{:?};{:?}", r.feeder, r.run, r.feedback))
        .collect::<Vec<_>>()
        .join("\n");
    format!("{rows}\nsafety={}\n{remote}", f.safety)
}

/// The switchboard project.
pub(super) fn build(site: &Site, f: &Feeders) -> Result<Document, String> {
    let supply = SupplyInput {
        id: "site-switchboard".to_owned(),
        name: format!("{} switchboard", site.name),
        plant: "=SITE".to_owned(),
        short_circuit_ka: site.supply.short_circuit_ka.value,
        diversity: 0.8,
    };
    let mut rows = f.rows.clone();
    if f.safety {
        for (i, r) in rows.iter_mut().enumerate() {
            r.section = format!("Motor feeders {}", i / PER_SECTION + 1);
        }
    }
    let mut lineup = lineup_from_rows(&rows, &supply)
        .map_err(|e| e.to_string())?
        .lineup;
    lineup.remote = f.remote.clone();
    if f.safety {
        for section in &mut lineup.sections {
            section.area = Some(1);
        }
        lineup.sections.push(SectionDef {
            location: format!("+CAB{}", lineup.sections.len() + 2),
            title: "Safety relays".to_owned(),
            content: SectionContent::Safety(vec![SafetyArea {
                area: 1,
                title: "site emergency stop".to_owned(),
            }]),
            area: None,
            spares: 0,
        });
    }
    let spec = lineup.build_spec().map_err(|e| e.to_string())?;
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).map_err(|e| e.to_string())?;
    Ok(doc)
}
