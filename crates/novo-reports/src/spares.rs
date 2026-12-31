//! A spare parts list to hand over with the machine: for every part in the project, how many to
//! keep on the shelf.
//!
//! The numbers are a rule of thumb by the device's letter code, said on every line so the person
//! can change them: fuses are used up, switching devices wear, one of each supply or drive keeps
//! a breakdown short. They are not a maker's recommendation.

use std::collections::BTreeMap;

use novo_core::{DeviceId, PartId, Project, natural_cmp};
use novo_util::csv::{field, guard, needs_guard};

/// One part and what to keep of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpareLine {
    pub maker: String,
    pub order_number: String,
    pub description: String,
    /// Devices that carry the part.
    pub used: usize,
    pub keep: usize,
    /// The rule the number came from.
    pub basis: &'static str,
}

/// The rule for a part, from the letter code of a device that carries it and the part's text.
fn rule(
    letter: char,
    description: &str,
    used: usize,
    links: usize,
) -> Option<(usize, &'static str)> {
    let tenth = used.div_ceil(10);
    let text = description.to_lowercase();
    let holder = text.contains("holder") || text.contains("fuse base");
    // A fused switch is a switch: its fuse links are what is used up.
    let holder = holder || (text.contains("fuse") && text.contains("switch"));
    let fuse = text.contains("fuse") && !holder;
    Some(match letter.to_ascii_uppercase() {
        'F' if holder => (
            tenth.max(1),
            "Fuse holders, bases and fused switches: 1 in 10. Their links are not in the project",
        ),
        'F' if fuse => (links.max(3), "Fuses are used up: one each, at least 3"),
        'F' | 'Q' | 'K' => (tenth.max(1), "Switching parts wear: 1 in 10, at least 1"),
        'P' => (tenth.max(2), "Lamps and indicators: 1 in 10, at least 2"),
        'T' | 'G' | 'A' | 'U' => (1, "Supplies, drives and electronics: one of each type"),
        'B' | 'S' => (tenth.max(1), "Sensors and switches: 1 in 10, at least 1"),
        // Motors, terminals, plugs and the like are not kept by default.
        _ => return None,
    })
}

/// The fuses a device holds: one for each pole of its fuse symbols, one when none is drawn.
fn fuses_in(project: &Project, device: DeviceId) -> usize {
    project
        .symbols_of_device(device)
        .iter()
        .filter(|s| s.symbol.0.contains("fuse"))
        .map(|s| s.pass_through.len().max(1))
        .sum::<usize>()
        .max(1)
}

/// The list, by maker and order number. Parts no rule keeps are left out.
pub fn spare_parts(project: &Project) -> Vec<SpareLine> {
    // Per part: the devices, the fuses in them, and their letter codes.
    let mut used: BTreeMap<PartId, (usize, usize, Vec<char>)> = BTreeMap::new();
    for device in project.devices() {
        let Some(letter) = device
            .tag
            .product
            .last()
            .and_then(|level| level.chars().next())
        else {
            continue;
        };
        let fuses = fuses_in(project, device.id);
        for part in &device.parts {
            let entry = used.entry(*part).or_default();
            entry.0 += 1;
            entry.1 += fuses;
            entry.2.push(letter);
        }
    }
    let mut lines: Vec<SpareLine> = used
        .into_iter()
        .filter_map(|(id, (count, links, letters))| {
            let part = project.part(id)?;
            // A part used under several letters gets the rule that keeps the most.
            let (keep, basis) = letters
                .iter()
                .filter_map(|&letter| rule(letter, &part.description, count, links))
                .max_by_key(|r| r.0)?;
            Some(SpareLine {
                maker: part.manufacturer.clone(),
                order_number: part.order_number.clone(),
                description: part.description.clone(),
                used: count,
                keep,
                basis,
            })
        })
        .collect();
    lines.sort_by(|a, b| {
        natural_cmp(&a.maker, &b.maker).then_with(|| natural_cmp(&a.order_number, &b.order_number))
    });
    lines
}

/// The list as a CSV file. Text a spreadsheet would read as a formula is neutralised.
pub fn spare_parts_csv(lines: &[SpareLine]) -> String {
    let cell = |text: &str| {
        let text = if needs_guard(text) {
            guard(text, false)
        } else {
            text.to_owned()
        };
        field(&text, ',')
    };
    let mut out = String::from("Maker,Order number,Description,Used,Keep,Basis\r\n");
    for l in lines {
        out.push_str(&format!(
            "{},{},{},{},{},{}\r\n",
            cell(&l.maker),
            cell(&l.order_number),
            cell(&l.description),
            l.used,
            l.keep,
            cell(l.basis),
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rule_follows_the_letter_code() {
        assert_eq!(rule('F', "Fuse 10 A gG", 6, 6).map(|r| r.0), Some(6));
        assert_eq!(rule('F', "Fuse 2 A", 1, 1).map(|r| r.0), Some(3));
        let holder = rule('F', "Cylindrical fuse holder 10 x 38 mm, 3 pole", 1, 1).unwrap();
        assert_eq!(holder.0, 1);
        assert!(holder.1.contains("links are not"), "{}", holder.1);
        assert_eq!(
            rule('Q', "Fuse switch disconnector 63 A", 1, 1).map(|r| r.0),
            Some(1)
        );
        assert_eq!(rule('F', "Fused switch 32 A", 1, 1).map(|r| r.0), Some(1));
        assert_eq!(rule('K', "Contactor", 25, 25).map(|r| r.0), Some(3));
        assert_eq!(rule('P', "Lamp", 4, 4).map(|r| r.0), Some(2));
        assert_eq!(rule('T', "Power supply", 2, 2).map(|r| r.0), Some(1));
        assert_eq!(rule('M', "Motor", 2, 2), None);
        assert_eq!(rule('X', "Terminal", 40, 40), None);
    }
}
