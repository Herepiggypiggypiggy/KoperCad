//! A feeder list as a table (the rows the lineup configurator's wizard collects) turned into a
//! [`Lineup`]. Plain data in, plain data out: no wizard or UI types here.
//!
//! Columns: `name`, `count`, `power_kw`, `starter` (`dol`, `drive`), `control` (`local`),
//! `length_m`, `heater`, `spare`. The planning catalogue covers a few motor sizes only, so a row
//! outside it is refused with the sizes that exist rather than rounded to a neighbour.

use super::{
    CabinetIntent, FeederGroup, Incomer, Lineup, LineupError, SectionContent, SectionDef, dol_4,
    dol_22, drive_22, drive_75, hall, star_delta_11,
};

/// Most feeders one section's enclosure takes (more overfills its duct, see the site example).
const SECTION_MAX_FEEDERS: usize = 8;
/// The planning busbar rating of a feeder section in A (the lineup's `busbar_a`).
const SECTION_BUSBAR_A: f64 = 250.0;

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
}

fn tag_ok(plant: &str) -> bool {
    plant.len() >= 3
        && plant.starts_with('=')
        && plant[1..]
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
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
    let mut notes = Vec::new();
    let mut groups: Vec<(String, FeederGroup)> = Vec::new();
    let mut section_kw: Vec<(String, f64)> = Vec::new();
    let mut kw_total = 0.0;
    let mut spares = 0;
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
            ("dol", _) => {
                return Err(LineupError(format!(
                    "{at}: no planning feeder for {} kW direct-on-line (sizes: 2.2 and 4 kW)",
                    r.power_kw
                )));
            }
            ("drive", _) => {
                return Err(LineupError(format!(
                    "{at}: no planning feeder for {} kW on a drive (sizes: 2.2 and 7.5 kW)",
                    r.power_kw
                )));
            }
            ("reversing" | "soft", _) => {
                return Err(LineupError(format!(
                    "{at}: the {} starter is not built yet (direct-on-line and drive are)",
                    r.starter
                )));
            }
            ("star-delta", 11.0) if sectioned => star_delta_11(),
            ("star-delta", _) if sectioned => {
                return Err(LineupError(format!(
                    "{at}: no planning feeder for {} kW star-delta (size: 11 kW)",
                    r.power_kw
                )));
            }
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
            "{spares} spare feeder place(s) are left out of the drawing; the cabinet is sized without them"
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
        let mut sections = Vec::new();
        for (n, title) in titles.iter().enumerate() {
            let mine: Vec<FeederGroup> = groups
                .iter()
                .filter(|(t, _)| t == title)
                .map(|(_, g)| g.clone())
                .collect();
            let feeders: usize = mine.iter().map(|g| g.count).sum();
            if feeders > SECTION_MAX_FEEDERS {
                return Err(LineupError(format!(
                    "section {title} has {feeders} feeders; the planning model fits at most {SECTION_MAX_FEEDERS} in one enclosure (a design limit of these lineups, not a standard value): \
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
                "Section {title} (+CAB{}): {feeders} {}, {kw:.1} kW connected, about {amps:.0} A of the {:.0} A section busbar at the diversity given (estimate)",
                n + 2,
                if feeders == 1 { "feeder" } else { "feeders" },
                SECTION_BUSBAR_A
            ));
            sections.push(SectionDef {
                location: format!("+CAB{}", n + 2),
                title: title.clone(),
                content: SectionContent::Feeders(mine),
            });
        }
        if demand > 320.0 {
            return Err(LineupError(format!(
                "the demand of about {demand:.0} A is above the planning 400 A incoming switch"
            )));
        }
        notes.push(format!(
            "{} sections: the incoming switch is the 400 A planning size, a design choice and not a sizing result (it is the only incomer the planning model has for a lineup with sections)",
            sections.len()
        ));
        return Ok(FromRows {
            lineup: Lineup {
                id: supply.id.clone(),
                name: supply.name.clone(),
                description: format!(
                    "Motor control centre of {} enclosures: an incoming section with the 400 A main switch and the 24 V \
supply, and {} feeder section(s) with {} motor feeders in all, each section its own enclosure (+CAB2 on), sized from its \
parts, heat-checked and given its own cable entries and busbar; one emergency stop per bay of three feeders drops the \
control circuits of that bay. Maker parts are from the starter catalogue; parts marked generic have planning values \
only. The 400 V / {} kA supply, ratings and cable lengths are planning values to replace with your own. Illustration \
only, not a verified design.",
                    sections.len() + 1,
                    sections.len(),
                    groups.iter().map(|(_, g)| g.count).sum::<usize>(),
                    supply.short_circuit_ka
                ),
                plant: supply.plant.clone(),
                short_circuit_ka: supply.short_circuit_ka,
                incomer: Incomer {
                    article: "SD-3P-400A",
                    rated_a: 400,
                    supply_mm2: 120.0,
                    cable: "CABLE-5G120",
                },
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
            },
            demand_a_estimate: demand,
            notes,
        });
    }
    let groups: Vec<FeederGroup> = groups.into_iter().map(|(_, g)| g).collect();
    let (article, rated_a, supply_mm2, cable) = if demand <= 32.0 {
        ("SD-3P-40A", 40, 10.0, "CABLE-5G10")
    } else if demand <= 50.0 {
        ("SD-3P-63A", 63, 16.0, "CABLE-5G16")
    } else if demand <= 100.0 {
        ("SD-3P-125A", 125, 35.0, "CABLE-5G35")
    } else {
        return Err(LineupError(format!(
            "the demand of about {demand:.0} A is above the largest planning incoming switch (125 A); \
split the lineup into sections"
        )));
    };
    let base = hall();
    Ok(FromRows {
        lineup: Lineup {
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
            incomer: Incomer {
                article,
                rated_a,
                supply_mm2,
                cable,
            },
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
        },
        demand_a_estimate: demand,
        notes,
    })
}
