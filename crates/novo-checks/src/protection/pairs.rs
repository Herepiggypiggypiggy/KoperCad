//! Maker pair-table data kept on the parts of the project.
//!
//! A selectivity or back-up table is a property of a pair of types, and the
//! makers print it per downstream breaker (rows) against upstream breakers
//! (columns). So the data lives on the part of the **downstream** device, and
//! the starter coordination on the part of the **contactor**, and travels with
//! the parts library instead of a file next to the program.
//!
//! | Key | On | Text |
//! | --- | --- | --- |
//! | `selectivity_pairs` | downstream device or part | `NSX100=T; NG125=6.0; iC60N=3` (upstream type = kA, or `T` for total) |
//! | `backup_pairs` | downstream device or part | same shape, kA or `T` |
//! | `coordination_pairs` | contactor or starter, device or part | `3RV2021=2@50; NSX100=1` (protective device = type `@` tested kA, kA optional) |
//!
//! Every entry may end in `@` and the voltage the maker tested it at,
//! `NSX100=6@400V; NSX100=4@690V`, `3RV2021=2@50kA@400V` (kA first when both
//! are given; a number ending in `V` is a voltage, the other is kA). A table
//! for a higher voltage than the circuit's holds for it; one for a lower
//! voltage does not.
//! | `type_designation` | device | name the pair tables use when no part is assigned |
//!
//! A device is known by its type designation: the property `type_designation`,
//! else the order number of its first part, else its tag. Entries are
//! separated by `;` or a new line; a bad entry is reported, never guessed.

use novo_core::{DeviceId, Project};

use super::devices::{CoordRow, Limit, MakerTables, PairRow, parse_limit, parse_volts};
use super::model::{lookup, text};

pub const SELECTIVITY_PAIRS: &str = "selectivity_pairs";
pub const BACKUP_PAIRS: &str = "backup_pairs";
pub const COORDINATION_PAIRS: &str = "coordination_pairs";
pub const TYPE_DESIGNATION: &str = "type_designation";

/// The name pair tables know a device by.
pub fn designation(project: &Project, device: DeviceId) -> Option<String> {
    if let Some(t) = lookup(project, device, |p| text(p, TYPE_DESIGNATION)) {
        return Some(t);
    }
    let d = project.device(device)?;
    d.parts
        .iter()
        .filter_map(|p| project.part(*p))
        .map(|p| p.order_number.trim().to_owned())
        .find(|n| !n.is_empty())
}

fn entries(text: &str) -> impl Iterator<Item = &str> {
    text.split([';', '\n'])
        .map(str::trim)
        .filter(|e| !e.is_empty())
}

/// One entry of a limit list: type, limit, tested voltage.
type LimitEntry = (String, Limit, Option<f64>);

fn limit_entry(e: &str) -> Result<LimitEntry, String> {
    let (up, rest) = e
        .split_once('=')
        .ok_or_else(|| format!("\"{e}\": write TYPE=kA or TYPE=T"))?;
    if up.trim().is_empty() {
        return Err(format!("\"{e}\": no type before ="));
    }
    let (limit, volts) = match rest.split_once('@') {
        Some((l, v)) => (
            l,
            Some(parse_volts(v).map_err(|m| format!("\"{e}\": {m}"))?),
        ),
        None => (rest, None),
    };
    Ok((
        up.trim().to_owned(),
        parse_limit(limit).map_err(|m| format!("\"{e}\": {m}"))?,
        volts,
    ))
}

/// `UP=LIMIT[@V]; UP=LIMIT`, all or the first bad entry.
pub fn parse_limits(text: &str) -> Result<Vec<LimitEntry>, String> {
    entries(text).map(limit_entry).collect()
}

/// One entry of a coordination list: protective device, type, tested kA,
/// tested voltage.
type CoordEntry = (String, u8, Option<f64>, Option<f64>);

/// `SCPD=TYPE[@KA][@V]`.
fn coordination_entry(e: &str) -> Result<CoordEntry, String> {
    let (scpd, rest) = e
        .split_once('=')
        .ok_or_else(|| format!("\"{e}\": write TYPE=1 or TYPE=2@kA"))?;
    let mut parts = rest.split('@');
    let kind: u8 = parts
        .next()
        .unwrap_or("")
        .trim()
        .parse()
        .ok()
        .filter(|k| (1..=2).contains(k))
        .ok_or_else(|| format!("\"{e}\": the coordination type is 1 or 2"))?;
    let (mut ka, mut volts) = (None, None);
    for part in parts {
        let part = part.trim();
        if part.to_ascii_lowercase().ends_with('v') {
            volts = Some(parse_volts(part).map_err(|m| format!("\"{e}\": {m}"))?);
        } else {
            ka = Some(
                part.trim_end_matches(['k', 'K', 'a', 'A'])
                    .trim()
                    .replace(',', ".")
                    .parse::<f64>()
                    .ok()
                    .filter(|k| k.is_finite() && *k > 0.0 && *k <= 1000.0)
                    .ok_or_else(|| format!("\"{e}\": the tested current is kA"))?,
            );
        }
    }
    Ok((scpd.trim().to_owned(), kind, ka, volts))
}

/// `SCPD=TYPE@KA@V; SCPD=TYPE`, all or the first bad entry.
pub fn parse_coordination(text: &str) -> Result<Vec<CoordEntry>, String> {
    entries(text).map(coordination_entry).collect()
}

/// The tables the parts of the project carry, and what could not be read.
pub fn project_tables(project: &Project) -> (MakerTables, Vec<String>) {
    let mut tables = MakerTables::default();
    let mut notes = Vec::new();
    for d in project.devices() {
        let name = designation(project, d.id).unwrap_or_else(|| d.tag.to_string());
        let sel = lookup(project, d.id, |p| text(p, SELECTIVITY_PAIRS));
        let bak = lookup(project, d.id, |p| text(p, BACKUP_PAIRS));
        for (key, value) in [(SELECTIVITY_PAIRS, sel), (BACKUP_PAIRS, bak)] {
            let Some(value) = value else { continue };
            // A bad entry is reported; the good ones are kept.
            let mut list = Vec::new();
            for e in entries(&value) {
                match limit_entry(e) {
                    Ok(x) => list.push(x),
                    Err(m) => notes.push(format!("{} {key}: {m}", d.tag)),
                }
            }
            {
                {
                    for (up, limit, volts) in list {
                        let i = tables.rows.iter().position(|r| {
                            r.upstream.eq_ignore_ascii_case(&up)
                                && r.downstream.eq_ignore_ascii_case(&name)
                                && r.volts == volts
                        });
                        let i = i.unwrap_or_else(|| {
                            tables.rows.push(PairRow {
                                upstream: up,
                                downstream: name.clone(),
                                selectivity: None,
                                backup: None,
                                volts,
                            });
                            tables.rows.len() - 1
                        });
                        if key == SELECTIVITY_PAIRS {
                            tables.rows[i].selectivity = Some(limit);
                        } else {
                            tables.rows[i].backup = Some(limit);
                        }
                    }
                }
            }
        }
        if let Some(value) = lookup(project, d.id, |p| text(p, COORDINATION_PAIRS)) {
            let mut list = Vec::new();
            for e in entries(&value) {
                match coordination_entry(e) {
                    Ok(x) => list.push(x),
                    Err(m) => notes.push(format!("{} {COORDINATION_PAIRS}: {m}", d.tag)),
                }
            }
            {
                {
                    for (scpd, kind, ka, volts) in list {
                        tables.coordination.retain(|r| {
                            !(r.scpd.eq_ignore_ascii_case(&scpd)
                                && r.contactor.eq_ignore_ascii_case(&name)
                                && r.volts == volts)
                        });
                        tables.coordination.push(CoordRow {
                            scpd,
                            contactor: name.clone(),
                            kind,
                            ka,
                            volts,
                        });
                    }
                }
            }
        }
    }
    (tables, notes)
}
