//! The way back from Excel: a feeder schedule table (the one `novo_reports::lineup_docs` writes, or a
//! hand-made one with the same headers) becomes the rows of the lineup configurator.
//!
//! Columns are found by header, in any order: `Section`, `Feeder` (or `Name`), `Starter`,
//! `Motor kW` (or `kW`), `Cable m`. Feeders that differ only by a trailing number and have the same
//! starter, power, cable and section are folded into one row with a count, so a schedule that was
//! exported from a lineup comes back as the compact table it was made from. Control, heater and
//! spare are not in the schedule: rows come back local, without heater, not spare.

use super::{FeederRow, LineupError};

fn starter_key(text: &str) -> Option<&'static str> {
    let t = text.trim().to_lowercase().replace([' ', '_'], "-");
    match t.as_str() {
        "direct-on-line" | "dol" => Some("dol"),
        "frequency-drive" | "drive" | "vfd" => Some("drive"),
        "star-delta" | "stardelta" => Some("star-delta"),
        "reversing" | "reverser" => Some("reversing"),
        "soft-starter" | "soft" | "softstarter" => Some("soft"),
        _ => None,
    }
}

/// `Pump 12` gives `Pump`: the name without its trailing number.
fn base_name(name: &str) -> &str {
    let t = name.trim_end_matches(|c: char| c.is_ascii_digit());
    if t.len() < name.len() && t.ends_with(' ') {
        t.trim_end()
    } else {
        name
    }
}

/// Reads the table (header row first). Refuses what it cannot read in plain words.
pub fn feeder_rows_from_table(table: &[Vec<String>]) -> Result<Vec<FeederRow>, LineupError> {
    let header = table
        .first()
        .ok_or_else(|| LineupError("the file has no rows".into()))?;
    let find = |names: &[&str]| {
        header
            .iter()
            .position(|h| names.contains(&h.trim().to_lowercase().as_str()))
    };
    let name_col = find(&["feeder", "name"])
        .ok_or_else(|| LineupError("no Feeder column in the header row".into()))?;
    let starter_col = find(&["starter"])
        .ok_or_else(|| LineupError("no Starter column in the header row".into()))?;
    let kw_col = find(&["motor kw", "kw"])
        .ok_or_else(|| LineupError("no Motor kW column in the header row".into()))?;
    let cable_col = find(&["cable m", "cable length m"]);
    let section_col = find(&["section"]);
    let title_col = find(&["section title"]);
    let cell = |row: &Vec<String>, c: usize| row.get(c).map_or("", |s| s.trim()).to_owned();
    let mut rows: Vec<FeederRow> = Vec::new();
    let mut last_base = String::new();
    for (i, row) in table.iter().enumerate().skip(1) {
        if row.iter().all(|c| c.trim().is_empty()) || cell(row, 0).eq_ignore_ascii_case("total") {
            continue;
        }
        let at = i + 1;
        let name = cell(row, name_col);
        // A caption row under the table ("Feeder schedule") has no feeder, starter or kW.
        if name.is_empty() && cell(row, starter_col).is_empty() && cell(row, kw_col).is_empty() {
            continue;
        }
        if name.is_empty() {
            return Err(LineupError(format!("row {at} has no feeder name")));
        }
        let starter_text = cell(row, starter_col);
        let starter = starter_key(&starter_text).ok_or_else(|| {
            LineupError(format!(
                "row {at} ({name}): unknown starter \"{starter_text}\""
            ))
        })?;
        let power_kw: f64 = cell(row, kw_col)
            .replace(',', ".")
            .parse()
            .map_err(|_| LineupError(format!("row {at} ({name}): the motor kW is not a number")))?;
        let length_m: f64 = match cable_col {
            Some(c) => cell(row, c).replace(',', ".").parse().unwrap_or(0.0),
            None => 0.0,
        };
        let tag = section_col.map_or(String::new(), |c| cell(row, c));
        let title = title_col.map_or(String::new(), |c| cell(row, c));
        let section = if title.is_empty() { tag } else { title };
        let base = base_name(&name).to_owned();
        if let Some(prev) = rows.last_mut().filter(|prev| {
            base != name
                && last_base == base
                && prev.starter == starter
                && prev.power_kw == power_kw
                && prev.length_m == length_m
                && prev.section == section
        }) {
            prev.count += 1;
            continue;
        }
        last_base = base.clone();
        rows.push(FeederRow {
            name: if base != name { base } else { name },
            count: 1,
            power_kw,
            starter: starter.to_owned(),
            control: "local".into(),
            length_m,
            heater: false,
            spare: false,
            section,
        });
    }
    if rows.is_empty() {
        return Err(LineupError("the file lists no feeder".into()));
    }
    // One section only (a one-enclosure lineup exports its one cabinet tag): back to one enclosure.
    if rows.iter().all(|r| r.section == rows[0].section) {
        for r in &mut rows {
            r.section.clear();
        }
    }
    Ok(rows)
}
