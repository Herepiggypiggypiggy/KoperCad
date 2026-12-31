//! A feeder list as a table (the rows the lineup configurator's wizard collects) turned into a
//! [`Lineup`]. Plain data in, plain data out: no wizard or UI types here.
//!
//! Columns: `name`, `count`, `power_kw`, `starter` (`dol`, `drive`), `control` (`local`),
//! `length_m`, `heater`, `spare`. The planning catalogue covers a few motor sizes only, so a row
//! outside it is refused with the sizes that exist rather than rounded to a neighbour.

use super::{
    CabinetIntent, FeederGroup, Incomer, Lineup, LineupError, SectionContent, SectionDef, Starter,
    dol_4, dol_22, drive_22, drive_75, hall, sizing, star_delta_11,
};

/// Most feeders one section's enclosure takes (more overfills its duct, see the site example).
const SECTION_MAX_FEEDERS: usize = 8;

/// A section holds this many places: eight for an ordinary feeder, so eight ordinary feeders.
const SECTION_PLACES: usize = 8 * SECTION_MAX_FEEDERS;

/// Most sections one incoming section feeds: with more, the 24 V and earth feeds fill the duct of
/// the incoming section past its limit (16 sections were clean, 24 drew a duct at 131 %).
const MAX_SECTIONS: usize = 16;

/// Places a feeder takes of a section's 64. Heavier feeders fill the ducts of the section faster:
/// motors from 22 kW take 18 (three per section), star-delta takes 24 up to 11 kW, 32 at 15 kW and
/// the whole section from 22 kW, a spare place 8. Found by building the sections in the product
/// walk (eight 37 kW feeders drew a duct at 110 % of its fill limit, four 11 kW star-delta
/// feeders at 102 %, a mix of one 37 kW, one star-delta and two drives at 102 %); planning
/// values, not a standard.
fn slots(row: &FeederRow) -> usize {
    if row.spare {
        return 8;
    }
    match (row.starter.as_str(), row.power_kw) {
        ("star-delta", kw) if kw >= 22.0 => SECTION_PLACES,
        ("star-delta", kw) if kw >= 15.0 => 32,
        ("star-delta", _) => 24,
        (_, kw) if kw >= 22.0 => 18,
        _ => 8,
    }
}

/// The planning busbar rating of a feeder section in A (the lineup's `busbar_a`).
const SECTION_BUSBAR_A: f64 = 250.0;

/// A section named in a sentence: a title that already says "Section 1" (the automatic names) is
/// not given a second "Section".
fn section_label(title: &str) -> String {
    if title.starts_with("Section ") {
        title.to_owned()
    } else {
        format!("Section {title}")
    }
}

/// One row of the feeder table.
#[derive(Debug, Clone, PartialEq)]
pub struct FeederRow {
    pub name: String,
    pub count: usize,
    pub power_kw: f64,
    /// `dol` or `drive`.
    pub starter: String,
    /// `local` or `remote`. Remote control is not drawn yet; the result says so.
    pub control: String,
    pub length_m: f64,
    /// Space heater feed. Not drawn yet.
    pub heater: bool,
    /// A reserved feeder place: no devices, no wires.
    pub spare: bool,
    /// The enclosure this feeder goes in (its title). Empty everywhere: one enclosure. Any title
    /// given: a lineup of sections, in order of first appearance, empty ones in `Main`.
    pub section: String,
}

/// The supply side of the request.
#[derive(Debug, Clone, PartialEq)]
pub struct SupplyInput {
    pub id: String,
    pub name: String,
    /// The plant tag with its equals sign (`=PHM`).
    pub plant: String,
    pub short_circuit_ka: f64,
    /// Share of the connected load that runs at once (0 to 1); sizes the incoming switch.
    pub diversity: f64,
}

/// The lineup and what was left out, in plain words.
#[derive(Debug, Clone, PartialEq)]
pub struct FromRows {
    pub lineup: Lineup,
    /// Estimated demand current in A (an estimate: 1.8 A per kW at 400 V times the diversity).
    pub demand_a_estimate: f64,
    pub notes: Vec<String>,
    /// What the lineup check needs later; the configurator keeps it in the project.
    pub config: LineupConfig,
}

/// A planning figure for a current size. The planning article of the lineup is not a product and has
/// no rating; the check uses our own figure of the same size and says it is an estimate.
pub struct Reference {
    /// Rated current of the reference, A (the lineup size it stands for).
    pub rated_a: f64,
    /// Planning short-time withstand current or short-circuit rating, kA.
    pub rating_ka: f64,
    /// What kind of rating it is.
    pub basis: &'static str,
    /// Where the figure comes from.
    pub source: &'static str,
}

/// Incoming switches.
pub const INCOMER_REFERENCES: &[Reference] = &[Reference {
    rated_a: 400.0,
    rating_ka: 12.0,
    basis: "Icw, 1 s",
    source: "our planning figure for a 400 A switch-disconnector, check the data sheet of yours",
}];

/// Incoming molded-case circuit breakers: what the configurator draws instead of the switch when
/// the supply's short-circuit current is above the switch's short-time withstand current.
pub const INCOMER_BREAKER_REFERENCES: &[Reference] = &[Reference {
    rated_a: 400.0,
    rating_ka: 36.0,
    basis: "Icu at 400 V",
    source: "our planning figure for a 400 A molded-case circuit breaker, check the data sheet of yours",
}];

/// Busbar systems.
pub const BUSBAR_REFERENCES: &[Reference] = &[Reference {
    rated_a: 360.0,
    rating_ka: 35.0,
    basis: "short-circuit rating",
    source: "our planning figure for a 360 A compact busbar (the sections here are planned with a 250 A busbar), check the data sheet of yours",
}];

/// What the lineup configurator kept about a lineup, enough for the lineup check to run later on
/// the open project: the supply, the incoming switch and the load of each section.
#[derive(Debug, Clone, PartialEq)]
pub struct LineupConfig {
    pub short_circuit_ka: f64,
    pub diversity: f64,
    /// Rated current of the incoming switch in A.
    pub incomer_a: f64,
    /// The incoming device is a molded-case circuit breaker (chosen when the supply is above what
    /// the planning switch withstands), not a switch-disconnector.
    pub incomer_breaker: bool,
    /// Planning busbar rating of a feeder section in A; `None` for a one-enclosure lineup.
    pub busbar_a: Option<f64>,
    /// `(title, feeders, connected kW)`; one `Main` entry for a one-enclosure lineup.
    pub sections: Vec<(String, usize, f64)>,
}

/// Current per kW at 400 V used for every estimate here (planning value).
const AMPS_PER_KW: f64 = 1.8;

impl LineupConfig {
    /// The answers as `(key, value)` text pairs; the project keeps them as `mcc.config.<key>`.
    pub fn to_pairs(&self) -> Vec<(String, String)> {
        let mut v = vec![
            (
                "short_circuit_ka".to_owned(),
                self.short_circuit_ka.to_string(),
            ),
            ("diversity".to_owned(), self.diversity.to_string()),
            ("incomer_a".to_owned(), self.incomer_a.to_string()),
            (
                "incomer_breaker".to_owned(),
                self.incomer_breaker.to_string(),
            ),
            (
                "busbar_a".to_owned(),
                self.busbar_a.map_or(String::new(), |b| b.to_string()),
            ),
        ];
        let lines: Vec<String> = self
            .sections
            .iter()
            .map(|(t, n, kw)| format!("{t}|{n}|{kw}"))
            .collect();
        v.push(("sections".to_owned(), lines.join("\n")));
        v
    }

    /// The planning figure of the incoming device, where we hold one of that size.
    pub fn incomer_reference(&self) -> Option<&'static Reference> {
        let table = if self.incomer_breaker {
            INCOMER_BREAKER_REFERENCES
        } else {
            INCOMER_REFERENCES
        };
        table.iter().find(|r| r.rated_a == self.incomer_a)
    }

    /// Estimated demand on the incoming switch, A (1.8 A per kW times the diversity).
    pub fn demand_a(&self) -> f64 {
        self.sections.iter().map(|(_, _, kw)| kw).sum::<f64>() * AMPS_PER_KW * self.diversity
    }

    /// What the incoming-supply check reads (`incoming.*`, see `novo_checks::incoming_supply`):
    /// the switch, the estimated demand and, where we hold a planning figure of that size, its
    /// short-circuit rating.
    pub fn incoming_pairs(&self) -> Vec<(String, novo_core::Value)> {
        use novo_core::Value;
        let mut v = vec![
            ("incoming.rated_a".to_owned(), Value::Float(self.incomer_a)),
            (
                "incoming.demand_a".to_owned(),
                Value::Float((self.demand_a() * 10.0).round() / 10.0),
            ),
            ("incoming.device".to_owned(), Value::Text("Q0".into())),
        ];
        if let Some(r) = self.incomer_reference() {
            v.push(("incoming.rating_ka".to_owned(), Value::Float(r.rating_ka)));
            v.push((
                "incoming.rating_basis".to_owned(),
                Value::Text(format!("{}, {}", r.basis, r.source)),
            ));
        }
        v
    }

    /// The inverse of [`to_pairs`](Self::to_pairs); `None` when a needed answer is missing.
    pub fn from_pairs(get: impl Fn(&str) -> Option<String>) -> Option<LineupConfig> {
        let num = |k: &str| get(k).and_then(|t| t.trim().parse::<f64>().ok());
        let mut sections = Vec::new();
        for line in get("sections")?.lines() {
            let mut p = line.split('|');
            let title = p.next()?.to_owned();
            let n: usize = p.next()?.trim().parse().ok()?;
            let kw: f64 = p.next()?.trim().parse().ok()?;
            sections.push((title, n, kw));
        }
        if sections.is_empty() {
            return None;
        }
        Some(LineupConfig {
            short_circuit_ka: num("short_circuit_ka")?,
            diversity: num("diversity")?,
            incomer_a: num("incomer_a")?,
            incomer_breaker: get("incomer_breaker").is_some_and(|v| v.trim() == "true"),
            busbar_a: num("busbar_a"),
            sections,
        })
    }

    /// Short-circuit lines of the report: the supply current against the short-time withstand
    /// current of the reference incoming switch and the reference busbar (values read from maker
    /// data sheets, see `INCOMER_REFERENCES` and `BUSBAR_REFERENCES`). Peak values are not
    /// compared: the sources read give no peak withstand current.
    fn short_circuit_lines(&self) -> String {
        let ik = self.short_circuit_ka;
        let mut out = String::new();
        let mut line = |what: String, r: Option<&Reference>| {
            match r {
            Some(r) => {
                let verdict = if ik <= r.rating_ka {
                    "within the rating"
                } else {
                    "ABOVE the rating"
                };
                out.push_str(&format!(
                    "{what}: {ik:.0} kA supply against {:.0} kA ({}) - {verdict}. Source: {}\n",
                    r.rating_ka, r.basis, r.source
                ));
            }
            None => out.push_str(&format!(
                "{what}: no planning figure for this size, compare the {ik:.0} kA of the supply with your own device data\n"
            )),
        }
        };
        line(
            format!(
                "Incoming {} {:.0} A",
                if self.incomer_breaker {
                    "breaker"
                } else {
                    "switch"
                },
                self.incomer_a
            ),
            self.incomer_reference(),
        );
        if let Some(bus) = self.busbar_a {
            line(
                format!("Section busbar {bus:.0} A"),
                BUSBAR_REFERENCES.iter().find(|r| bus <= r.rated_a),
            );
        }
        out
    }

    /// The lineup check as plain text. Every current is an estimate (1.8 A per kW at 400 V times
    /// the diversity); the ratings are planning values, so nothing here is an approval.
    pub fn report(&self, diversity: Option<f64>) -> String {
        let d = diversity.unwrap_or(self.diversity);
        let total_kw: f64 = self.sections.iter().map(|(_, _, kw)| kw).sum();
        let demand = total_kw * AMPS_PER_KW * d;
        let pct = |a: f64, of: f64| a / of * 100.0;
        let mut out = String::new();
        out.push_str(&format!(
            "Lineup check (estimate, planning values, not an approval)\nDiversity {d:.2}, supply short-circuit current {:.0} kA\n\n",
            self.short_circuit_ka
        ));
        out.push_str(&format!(
            "Incoming switch {:.0} A: estimated demand {demand:.0} A of {:.1} kW connected ({:.0} % of the switch rating){}\n",
            self.incomer_a,
            total_kw,
            pct(demand, self.incomer_a),
            if demand > self.incomer_a { " - ABOVE the rating" } else { "" }
        ));
        for (title, n, kw) in &self.sections {
            let amps = kw * AMPS_PER_KW * d;
            let feeders = if *n == 1 { "feeder" } else { "feeders" };
            match self.busbar_a {
                Some(bus) => out.push_str(&format!(
                    "{}: {n} {feeders}, {kw:.1} kW, about {amps:.0} A of the {bus:.0} A busbar ({:.0} %){}\n",
                    section_label(title),
                    pct(amps, bus),
                    if amps > bus { " - ABOVE the rating" } else { "" }
                )),
                None => out.push_str(&format!(
                    "{}: {n} {feeders}, {kw:.1} kW, about {amps:.0} A\n",
                    section_label(title)
                )),
            }
        }
        out.push_str("\nShort circuit (supply against planning figures)\n");
        out.push_str(&self.short_circuit_lines());
        out.push_str("Selectivity and heat are checked in their own windows.\n");
        out
    }
}

/// A sentence for the result when the supply's short-circuit current is above what the maker
/// value read for the incoming switch allows (empty when it is within, or no value was read).
fn incomer_rating_note(config: &LineupConfig) -> Option<String> {
    let r = config.incomer_reference()?;
    (config.short_circuit_ka > r.rating_ka).then(|| {
        format!(
            "WARNING: the {:.0} A incoming device is rated {:.0} kA ({}), the supply gives {:.0} kA: it does not withstand the supply. Choose a switch with a higher rating or limit the fault current before it (Lineup check shows the source)",
            config.incomer_a, r.rating_ka, r.basis, config.short_circuit_ka
        )
    })
}

/// The rows with a section given to each feeder: as few sections as the feeder limit allows, the
/// largest loads placed first into the section with the least load (so the busbars share the
/// current). Rows of several feeders may be split over sections. Spare places take a place each.
fn auto_sections(rows: &[FeederRow], at_least: usize) -> Vec<FeederRow> {
    let live: Vec<(usize, &FeederRow)> = rows
        .iter()
        .enumerate()
        .filter(|(_, r)| r.count > 0)
        .collect();
    let places: usize = live.iter().map(|(_, r)| r.count * slots(r)).sum();
    let sections = places.div_ceil(SECTION_PLACES).max(at_least);
    let mut units: Vec<usize> = live
        .iter()
        .flat_map(|(i, r)| std::iter::repeat_n(*i, r.count))
        .collect();
    units.sort_by(|a, b| {
        rows[*b]
            .power_kw
            .total_cmp(&rows[*a].power_kw)
            .then(a.cmp(b))
    });
    // Fragmentation can leave a heavy feeder without a section that has room: one more section.
    let mut sections = sections;
    let (placed, sections) = loop {
        let mut load = vec![0.0_f64; sections];
        let mut count = vec![0usize; sections];
        // (row, section) -> feeders
        let mut placed: std::collections::BTreeMap<(usize, usize), usize> = Default::default();
        let mut fits = true;
        for &u in &units {
            let Some(k) = (0..sections)
                .filter(|k| count[*k] + slots(&rows[u]) <= SECTION_PLACES)
                .min_by(|a, b| load[*a].total_cmp(&load[*b]))
            else {
                fits = false;
                break;
            };
            if !rows[u].spare {
                load[k] += rows[u].power_kw;
            }
            count[k] += slots(&rows[u]);
            *placed.entry((u, k)).or_default() += 1;
        }
        if fits {
            break (placed, sections);
        }
        sections += 1;
    };
    let mut out = Vec::new();
    for k in 0..sections {
        for (i, r) in rows.iter().enumerate() {
            if let Some(n) = placed.get(&(i, k)) {
                out.push(FeederRow {
                    count: *n,
                    section: format!("Section {}", k + 1),
                    ..r.clone()
                });
            }
        }
    }
    out
}

fn tag_ok(plant: &str) -> bool {
    plant.len() >= 3
        && plant.starts_with('=')
        && plant[1..]
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
}

/// Planning ratings of the main switch of a lineup with sections, A. The first one that carries
/// the demand at 80 % is taken.
pub(super) const MAIN_SWITCH_A: [u32; 10] =
    [400, 630, 800, 1000, 1250, 1600, 2000, 2500, 3200, 4000];

/// Cables 5G150 mm2 in parallel above the 400 A switch (planning values, not read from an
/// installation standard: about 300 A per cable, to be checked). The page draws one line for all
/// of them; the property `parallel` on the cable and its phase wires carries the real count (the cable
/// list, the bill, the cable entry, the voltage drop, the cable rating and the fault-current
/// calculation read it: each cable carries its part of the current); the length stays that of one run.
pub(super) fn parallel_cables(rated_a: u32) -> u32 {
    // The cables bunched together carry less each (IEC 60364-5-52 grouping factor): the count is
    // the smallest whose derated total reaches the rating. The 300 A of one cable is a planning
    // figure: the built-in table stops at 120 mm2.
    (2..=MAX_PARALLEL_CABLES + 1)
        .find(|n| {
            f64::from(*n) * novo_checks::calc::cable::grouping_factor(*n) * 300.0 + 0.5
                >= f64::from(rated_a)
        })
        .unwrap_or(MAX_PARALLEL_CABLES + 1)
}

/// Most cables in parallel the planning ladder uses; a switch that needs more is fed by busbar
/// trunking (a planning choice: many parallel cables are not a sensible supply).
pub(super) const MAX_PARALLEL_CABLES: u32 = 4;

/// Busbar trunking articles by the rated current of the main switch (planning choices).
const TRUNKING: [(u32, &str); 8] = [
    (800, "BUSDUCT-800A"),
    (1000, "BUSDUCT-1000A"),
    (1250, "BUSDUCT-1250A"),
    (1600, "BUSDUCT-1600A"),
    (2000, "BUSDUCT-2000A"),
    (2500, "BUSDUCT-2500A"),
    (3200, "BUSDUCT-3200A"),
    (4000, "BUSDUCT-4000A"),
];
/// Main switch articles by rated current.
const SWITCHES: [(u32, &str); 9] = [
    (630, "SD-3P-630A"),
    (800, "SD-3P-800A"),
    (1000, "SD-3P-1000A"),
    (1250, "SD-3P-1250A"),
    (1600, "SD-3P-1600A"),
    (2000, "SD-3P-2000A"),
    (2500, "SD-3P-2500A"),
    (3200, "SD-3P-3200A"),
    (4000, "SD-3P-4000A"),
];

/// The main switch and supply cable of a lineup with sections for an estimated demand in A and a
/// supply short-circuit current in kA; `None` above the largest planning size. A 400 A incomer
/// becomes a molded-case circuit breaker when the supply is above what our planning figure for the
/// 400 A switch withstands (the figure of a breaker is its breaking capacity). Above 400 A the supply
/// run is the planning article and the cross-section the drawn line stands for: cables 5G150 in
/// parallel up to `MAX_PARALLEL_CABLES`, busbar trunking above (its equivalent copper, 2 A per mm2,
/// is only for the checks that compare a section).
pub(super) fn main_incomer_at(demand_a: f64, short_circuit_ka: f64) -> Option<Incomer> {
    let rated_a = MAIN_SWITCH_A
        .into_iter()
        .find(|a| demand_a <= 0.8 * f64::from(*a))?;
    if rated_a == 400 {
        let switch_ka = INCOMER_REFERENCES[0].rating_ka;
        return Some(Incomer {
            article: if short_circuit_ka > switch_ka {
                "MCCB-3P-400A"
            } else {
                "SD-3P-400A"
            },
            rated_a: 400,
            supply_mm2: 120.0,
            cable: "CABLE-5G120",
        });
    }
    let article = SWITCHES.iter().find(|(a, _)| *a == rated_a)?.1;
    if parallel_cables(rated_a) > MAX_PARALLEL_CABLES {
        let cable = TRUNKING.iter().find(|(a, _)| *a == rated_a)?.1;
        return Some(Incomer {
            article,
            rated_a,
            supply_mm2: f64::from(rated_a) / 2.0,
            cable,
        });
    }
    Some(Incomer {
        article,
        rated_a,
        supply_mm2: 150.0,
        cable: "CABLE-5G150",
    })
}

/// The 125 A switch and 5G35 cable a lineup of sections may use for its incoming section when the
/// whole plant is small (the production hall's preset).
pub(super) fn small_section_incomer() -> Option<Incomer> {
    Some(Incomer {
        article: "SD-3P-125A",
        rated_a: 125,
        supply_mm2: 35.0,
        cable: "CABLE-5G35",
    })
}

/// The incoming switch and supply cable of one enclosure for an estimated demand in A; `None` above
/// the largest planning size.
pub(super) fn incomer_for(demand_a: f64) -> Option<Incomer> {
    let (article, rated_a, supply_mm2, cable) = if demand_a <= 32.0 {
        ("SD-3P-40A", 40, 10.0, "CABLE-5G10")
    } else if demand_a <= 50.0 {
        ("SD-3P-63A", 63, 16.0, "CABLE-5G16")
    } else if demand_a <= 100.0 {
        ("SD-3P-125A", 125, 35.0, "CABLE-5G35")
    } else {
        return None;
    };
    Some(Incomer {
        article,
        rated_a,
        supply_mm2,
        cable,
    })
}

/// Builds a one-enclosure lineup from a feeder table.
pub fn lineup_from_rows(rows: &[FeederRow], supply: &SupplyInput) -> Result<FromRows, LineupError> {
    if !tag_ok(&supply.plant) {
        return Err(LineupError(format!(
            "the plant tag {} must look like =PLANT (capitals and digits)",
            supply.plant
        )));
    }
    if supply.diversity.is_nan() || supply.diversity <= 0.0 || supply.diversity > 1.0 {
        return Err(LineupError("diversity is a share between 0 and 1".into()));
    }
    let sectioned = rows.iter().any(|r| !r.section.trim().is_empty());
    // Star-delta and reversing feeders have a page of their own and live in sections: a table
    // with one and no section is split into sections by itself, as an over-large one is.
    if !sectioned
        && rows
            .iter()
            .any(|r| !r.spare && matches!(r.starter.as_str(), "star-delta" | "reversing"))
    {
        let mut built = lineup_from_rows(&auto_sections(rows, 1), supply)?;
        built.notes.insert(
            0,
            "star-delta and reversing feeders have a page of their own and go in enclosures with sections, so the feeders were split into sections (8 feeders at most each, loads balanced); rename or move the sections in the table if you want them elsewhere".to_owned(),
        );
        return Ok(built);
    }
    let mut notes = Vec::new();
    let mut groups: Vec<(String, FeederGroup)> = Vec::new();
    let mut section_kw: Vec<(String, f64)> = Vec::new();
    let mut kw_total = 0.0;
    let mut spares = 0;
    let mut spare_in: Vec<(String, usize)> = Vec::new();
    for (i, r) in rows.iter().enumerate() {
        let at = format!("row {} ({})", i + 1, r.name);
        if r.name.trim().is_empty() {
            return Err(LineupError(format!("row {} has no name", i + 1)));
        }
        if r.count == 0 {
            return Err(LineupError(format!("{at}: count must be at least 1")));
        }
        if r.spare {
            spares += r.count;
            let title = if r.section.trim().is_empty() {
                "Main".to_owned()
            } else {
                r.section.trim().to_owned()
            };
            spare_in.push((title, r.count));
            continue;
        }
        if r.length_m <= 0.0 || r.length_m.is_nan() {
            return Err(LineupError(format!(
                "{at}: the motor cable length must be above 0 m"
            )));
        }
        let kind = match (r.starter.as_str(), r.power_kw) {
            ("dol", 2.2) => dol_22(),
            ("dol", 4.0) => dol_4(),
            ("drive", 2.2) => drive_22(),
            ("drive", 7.5) => drive_75(),
            ("dol" | "drive", kw) => {
                let starter = if r.starter == "dol" {
                    Starter::Dol
                } else {
                    Starter::Drive
                };
                match sizing::kind(starter, kw) {
                    Some(kind) => kind,
                    None => {
                        return Err(LineupError(format!(
                            "{at}: {} kW is not a standard motor size; the planning model sizes {} kW",
                            r.power_kw,
                            sizing::sizes_text()
                        )));
                    }
                }
            }
            ("soft", kw) => match sizing::kind(Starter::Soft, kw) {
                Some(kind) => kind,
                None => {
                    return Err(LineupError(format!(
                        "{at}: {kw} kW is not a standard motor size; the planning model sizes {} kW",
                        sizing::sizes_text()
                    )));
                }
            },
            ("reversing", kw) => match sizing::kind(Starter::Reversing, kw) {
                Some(kind) => kind,
                None => {
                    return Err(LineupError(format!(
                        "{at}: {kw} kW is not a standard motor size; the planning model sizes {} kW",
                        sizing::sizes_text()
                    )));
                }
            },
            ("star-delta", 11.0) if sectioned => star_delta_11(),
            ("star-delta", kw) if sectioned => match sizing::kind(Starter::StarDelta, kw) {
                Some(kind) => kind,
                None => {
                    return Err(LineupError(format!(
                        "{at}: {} kW is not a standard motor size; the planning model sizes {} kW",
                        r.power_kw,
                        sizing::sizes_text()
                    )));
                }
            },
            ("star-delta", _) => {
                return Err(LineupError(format!(
                    "{at}: star-delta feeders go in a lineup with sections: give the rows a section"
                )));
            }
            (other, _) => {
                return Err(LineupError(format!("{at}: unknown starter {other}")));
            }
        };
        if r.control == "remote" {
            notes.push(format!(
                "{}: remote control is not drawn yet; local push buttons are",
                r.name
            ));
        } else if r.control != "local" {
            return Err(LineupError(format!("{at}: unknown control {}", r.control)));
        }
        if r.heater {
            notes.push(format!(
                "{}: the space heater feed is not drawn yet",
                r.name
            ));
        }
        kw_total += r.power_kw * r.count as f64;
        let title = if r.section.trim().is_empty() {
            "Main".to_owned()
        } else {
            r.section.trim().to_owned()
        };
        section_kw.push((title.clone(), r.power_kw * r.count as f64));
        groups.push((
            title,
            FeederGroup {
                count: r.count,
                name: r.name.clone(),
                kind,
                cable_length_m: r.length_m,
            },
        ));
    }
    if groups.is_empty() {
        return Err(LineupError(
            "a lineup needs at least one feeder that is not a spare".into(),
        ));
    }
    if spares > 0 {
        notes.push(format!(
            "{spares} spare feeder place(s) are drawn as blank modules (no wires) in {}, and the cabinet is sized with them",
            if sectioned { "their sections (as listed, or spread by load when the sections are automatic)" } else { "the enclosure" }
        ));
    }
    let demand = kw_total * 1.8 * supply.diversity;
    if sectioned {
        // Sections in order of first appearance; the incomer stays in +CAB1, each section is +CAB2 on.
        let mut titles: Vec<String> = Vec::new();
        for (t, _) in &groups {
            if !titles.contains(t) {
                titles.push(t.clone());
            }
        }
        if titles.len() > MAX_SECTIONS {
            return Err(LineupError(format!(
                "the lineup has {} sections; one incoming section feeds {MAX_SECTIONS} at most (a design limit of these lineups, found by building them): split the feeders into two lineups",
                titles.len()
            )));
        }
        let mut sections = Vec::new();
        let mut cfg_sections: Vec<(String, usize, f64)> = Vec::new();
        for (n, title) in titles.iter().enumerate() {
            let mine: Vec<FeederGroup> = groups
                .iter()
                .filter(|(t, _)| t == title)
                .map(|(_, g)| g.clone())
                .collect();
            let feeders: usize = mine.iter().map(|g| g.count).sum();
            let places: usize = feeders
                + spare_in
                    .iter()
                    .filter(|(t, _)| t == title)
                    .map(|(_, c)| c)
                    .sum::<usize>();
            if places > SECTION_MAX_FEEDERS {
                return Err(LineupError(format!(
                    "section {title} has {places} feeders and spare places; the planning model fits at most {SECTION_MAX_FEEDERS} in one enclosure (a design limit of these lineups, not a standard value): \
give some of its rows another section"
                )));
            }
            let kw: f64 = section_kw
                .iter()
                .filter(|(t, _)| t == title)
                .map(|(_, k)| k)
                .sum();
            let amps = kw * 1.8 * supply.diversity;
            notes.push(format!(
                "{} (+CAB{}): {feeders} {}, {kw:.1} kW connected, about {amps:.0} A of the {:.0} A section busbar at the diversity given (estimate)",
                section_label(title),
                n + 2,
                if feeders == 1 { "feeder" } else { "feeders" },
                SECTION_BUSBAR_A
            ));
            cfg_sections.push((title.clone(), feeders, kw));
            sections.push(SectionDef {
                location: format!("+CAB{}", n + 2),
                title: title.clone(),
                content: SectionContent::Feeders(mine),
                area: None,
                spares: spare_in
                    .iter()
                    .filter(|(t, _)| t == title)
                    .map(|(_, c)| c)
                    .sum(),
            });
        }
        let Some(main) = main_incomer_at(demand, supply.short_circuit_ka) else {
            return Err(LineupError(format!(
                "the demand of about {demand:.0} A is above the largest planning main switch (4000 A, loaded to 80 %)"
            )));
        };
        notes.push(format!(
            "{} {}: main switch {} A, the first planning size that carries the demand of about {demand:.0} A at 80 % (planning ladder 400 to 4000 A, an estimate and not a sizing result){}",
            sections.len(),
            if sections.len() == 1 { "section" } else { "sections" },
            main.rated_a,
            if main.rated_a > 400 && main.cable.starts_with("BUSDUCT") {
                format!("; the supply is busbar trunking {} A (planning: more than {MAX_PARALLEL_CABLES} cables in parallel are not a sensible supply)", main.rated_a)
            } else if main.rated_a > 400 {
                format!("; the supply is {} cables 5G150 mm2 in parallel (planning), drawn as one line; the cable list and the bill of materials carry all {}; each cable is too thick for a wiring duct, so it is planned beside the ducts and the duct fill check does not count it", parallel_cables(main.rated_a), parallel_cables(main.rated_a))
            } else {
                String::new()
            }
        ));
        let config = LineupConfig {
            short_circuit_ka: supply.short_circuit_ka,
            diversity: supply.diversity,
            incomer_a: f64::from(main.rated_a),
            incomer_breaker: main.article.starts_with("MCCB"),
            busbar_a: Some(SECTION_BUSBAR_A),
            sections: cfg_sections,
        };
        if let Some(note) = incomer_rating_note(&config) {
            notes.insert(0, note);
        }
        return Ok(FromRows {
            lineup: Lineup {
                remote: Vec::new(),
                id: supply.id.clone(),
                name: supply.name.clone(),
                description: format!(
                    "Motor control centre of {} enclosures: an incoming section with the {} A main switch and the 24 V \
supply, and {} feeder section(s) with {} motor feeders in all, each section its own enclosure (+CAB2 on), sized from its \
parts, heat-checked and given its own cable entries and busbar; one emergency stop per bay of three feeders drops the \
control circuits of that bay. Maker parts are from the starter catalogue; parts marked generic have planning values \
only. The 400 V / {} kA supply, ratings and cable lengths are planning values to replace with your own. Illustration \
only, not a verified design.",
                    sections.len() + 1,
                    main.rated_a,
                    sections.len(),
                    groups.iter().map(|(_, g)| g.count).sum::<usize>(),
                    supply.short_circuit_ka
                ),
                plant: supply.plant.clone(),
                short_circuit_ka: supply.short_circuit_ka,
                incomer: main.clone(),
                psu: Some(("Generic", "GEN-PSU-24V20A")),
                cabinet: CabinetIntent {
                    duct_allowance: 0.3,
                    front_clearance_mm: 1800.0,
                    ..CabinetIntent::default()
                },
                groups: Vec::new(),
                sections,
                busbar_a: SECTION_BUSBAR_A,
                power_per_page: 3,
                plan: Vec::new(),
                spares: 0,
            },
            demand_a_estimate: demand,
            notes,
            config,
        });
    }
    let groups: Vec<FeederGroup> = groups.into_iter().map(|(_, g)| g).collect();
    let feeder_total: usize = groups.iter().map(|g| g.count).sum();
    let Some(incomer) = incomer_for(demand) else {
        // More than the one-enclosure incomer carries: split the table into sections of its own
        // accord, and say so, instead of sending the user to add section names by hand.
        let split = auto_sections(rows, 2);
        let mut built = lineup_from_rows(&split, supply)?;
        built.notes.insert(
            0,
            format!(
                "the demand of about {demand:.0} A is above the largest one-enclosure incoming switch, so the feeders were split into sections ({} feeders at most each, loads balanced) and a main switch sized for the demand; rename or move the sections in the table if you want them elsewhere",
                SECTION_MAX_FEEDERS
            ),
        );
        return Ok(built);
    };
    let rated_a = incomer.rated_a;
    let base = hall();
    let config = LineupConfig {
        short_circuit_ka: supply.short_circuit_ka,
        diversity: supply.diversity,
        incomer_a: f64::from(rated_a),
        incomer_breaker: false,
        busbar_a: None,
        sections: vec![("Main".to_owned(), feeder_total, kw_total)],
    };
    if let Some(note) = incomer_rating_note(&config) {
        notes.insert(0, note);
    }
    Ok(FromRows {
        lineup: Lineup {
            remote: Vec::new(),
            id: supply.id.clone(),
            name: supply.name.clone(),
            description: format!(
                "Motor control centre in one enclosure: {rated_a} A incoming switch, 24 V DC control, {} motor feeders, \
one emergency stop per bay of three feeders. Maker parts are from the starter catalogue; parts marked generic have \
planning values only. The 400 V / {} kA supply, ratings and cable lengths are planning values to replace with your own. \
Illustration only, not a verified design.",
                groups.iter().map(|g| g.count).sum::<usize>(),
                supply.short_circuit_ka
            ),
            plant: supply.plant.clone(),
            short_circuit_ka: supply.short_circuit_ka,
            incomer,
            psu: base.psu,
            cabinet: CabinetIntent {
                duct_allowance: 0.3,
                front_clearance_mm: 1800.0,
                ..CabinetIntent::default()
            },
            groups,
            sections: Vec::new(),
            busbar_a: 250.0,
            power_per_page: 3,
            plan: Vec::new(),
            spares,
        },
        demand_a_estimate: demand,
        notes,
        config,
    })
}

#[cfg(test)]
mod supply_run_tests {
    use super::*;

    #[test]
    fn the_whole_ladder_has_a_real_supply() {
        for rated in MAIN_SWITCH_A {
            let demand = 0.8 * f64::from(rated);
            let m = main_incomer_at(demand, 10.0).expect("every planning size has an incomer");
            assert_eq!(m.rated_a, rated);
            if rated <= 400 {
                assert_eq!(m.parallel(), 1);
                continue;
            }
            if parallel_cables(rated) > MAX_PARALLEL_CABLES {
                // Busbar trunking of the rating itself, never one 150 mm2 cable.
                assert_eq!(m.cable, format!("BUSDUCT-{rated}A"));
                assert_eq!(m.parallel(), 1);
            } else {
                assert_eq!(m.cable, "CABLE-5G150");
                assert_eq!(m.parallel(), parallel_cables(rated));
                // The cables carry the current at about 300 A each.
                assert!(f64::from(m.parallel()) * 300.0 >= f64::from(rated));
            }
        }
    }

    #[test]
    fn a_4000_a_switch_is_trunking_and_a_500_a_demand_is_three_cables() {
        let big = main_incomer_at(3200.0, 10.0).unwrap();
        assert_eq!((big.rated_a, big.cable), (4000, "BUSDUCT-4000A"));
        let mid = main_incomer_at(500.0, 10.0).unwrap();
        assert_eq!((mid.rated_a, mid.parallel()), (630, 3));
    }
}
