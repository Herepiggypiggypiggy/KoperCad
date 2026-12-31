//! Rebalancing: spread the feeders of a lineup over its sections so that no section carries much
//! more connected motor power than the others (T14 of the MCC kit plan).
//!
//! The balance is on connected kW, the planning quantity the lineup check uses for the busbar of a
//! section. Heat is not computed here: the heat window checks the cabinet afterwards. The sections
//! and their titles stay as they are; only the feeders move. A feeder place holds at most
//! [`SECTION_FEEDERS`] feeders, the planning limit of the configurator.

use super::{FeederRow, LineupError};

/// Feeders per section the configurator allows.
pub const SECTION_FEEDERS: usize = 8;

/// A section's share before or after.
#[derive(Debug, Clone, PartialEq)]
pub struct SectionLoad {
    pub title: String,
    pub feeders: usize,
    pub kw: f64,
}

/// The result: rows with every feeder on its own row, in section order, and the loads.
#[derive(Debug, Clone, PartialEq)]
pub struct Rebalanced {
    pub rows: Vec<FeederRow>,
    pub before: Vec<SectionLoad>,
    pub after: Vec<SectionLoad>,
}

fn loads(titles: &[String], rows: &[FeederRow]) -> Vec<SectionLoad> {
    titles
        .iter()
        .map(|t| {
            let mine = rows.iter().filter(|r| &r.section == t);
            SectionLoad {
                title: t.clone(),
                feeders: mine.clone().map(|r| r.count).sum(),
                kw: mine.map(|r| r.power_kw * r.count as f64).sum(),
            }
        })
        .collect()
}

/// Moves feeders between the sections named in `rows` (at least two) to even out their kW.
/// Greedy: the biggest feeder first, each to the section with the least load that has room. The
/// result never has a section with a higher load than the input's highest one.
pub fn rebalance(rows: &[FeederRow]) -> Result<Rebalanced, LineupError> {
    let mut titles: Vec<String> = Vec::new();
    for r in rows.iter().filter(|r| !r.spare) {
        if r.section.trim().is_empty() {
            return Err(LineupError(
                "the lineup has one enclosure: rebalancing moves feeders between sections".into(),
            ));
        }
        if !titles.contains(&r.section) {
            titles.push(r.section.clone());
        }
    }
    if titles.len() < 2 {
        return Err(LineupError(
            "rebalancing needs at least two sections".into(),
        ));
    }
    let before = loads(&titles, rows);
    // One entry per feeder; numbered names keep their order inside a group.
    let mut singles: Vec<FeederRow> = Vec::new();
    for r in rows.iter().filter(|r| !r.spare) {
        for i in 1..=r.count {
            let mut one = r.clone();
            one.count = 1;
            if r.count > 1 {
                one.name = format!("{} {i}", r.name);
            }
            singles.push(one);
        }
    }
    let mut order: Vec<usize> = (0..singles.len()).collect();
    order.sort_by(|&a, &b| {
        singles[b]
            .power_kw
            .partial_cmp(&singles[a].power_kw)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.cmp(&b))
    });
    let mut kw = vec![0.0f64; titles.len()];
    let mut n = vec![0usize; titles.len()];
    let mut target = vec![0usize; singles.len()];
    for i in order {
        let best = (0..titles.len())
            .filter(|&s| n[s] < SECTION_FEEDERS)
            .min_by(|&a, &b| {
                kw[a]
                    .partial_cmp(&kw[b])
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .ok_or_else(|| LineupError("no section has room for another feeder".into()))?;
        kw[best] += singles[i].power_kw;
        n[best] += 1;
        target[i] = best;
    }
    let mut out: Vec<FeederRow> = Vec::new();
    for (s, title) in titles.iter().enumerate() {
        for (i, f) in singles.iter().enumerate() {
            if target[i] == s {
                let mut f = f.clone();
                f.section = title.clone();
                out.push(f);
            }
        }
    }
    let mut after = loads(&titles, &out);
    // Never worse than it was: if the input was already better balanced, keep it.
    let max = |l: &[SectionLoad]| l.iter().map(|s| s.kw).fold(0.0, f64::max);
    if max(&after) > max(&before) + 1e-9 {
        out = rows.iter().filter(|r| !r.spare).cloned().collect();
        after = before.clone();
    }
    Ok(Rebalanced {
        rows: out,
        before,
        after,
    })
}
