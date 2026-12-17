//! Device tags, page columns, cable numbers and the facing rule of two cranes.

use super::profile::{Frame, StandardProfile};

/// Page ruler column (1-based) of an x position: left of the origin counts as column 1.
pub fn column(x_mm: f64, frame: &Frame) -> u32 {
    if x_mm < frame.origin_mm {
        return 1;
    }
    let c = ((x_mm - frame.origin_mm) / frame.column_width_mm).floor() as u32 + 1;
    c.min(frame.ruler_columns)
}

/// A device slot to tag: letters, page number (after any page moves) and ruler column (1-based).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagSlot {
    pub letters: String,
    pub page: u32,
    pub col: u32,
}

/// `-{letters}{page:02}{column letter}`; a later device in the same page and column gets a number
/// suffix from `duplicate_start` (top one first, so slots must come in that order). Returns `None`
/// for a letter that the profile does not list or a column outside the ruler.
pub fn device_tags(slots: &[TagSlot], profile: &StandardProfile) -> Vec<Option<String>> {
    let mut seen = std::collections::HashMap::<String, u32>::new();
    slots
        .iter()
        .map(|d| {
            if !profile.letters.iter().any(|(l, _)| *l == d.letters)
                || d.col == 0
                || d.col > profile.frame.ruler_columns
            {
                return None;
            }
            let base = format!(
                "-{}{:02}{}",
                d.letters,
                d.page,
                (b'a' + (d.col - 1) as u8) as char
            );
            let k = seen.entry(base.clone()).or_insert(0);
            *k += 1;
            Some(if *k == 1 {
                base
            } else {
                format!("{base}{}", *k - 1 + profile.duplicate_start - 1)
            })
        })
        .collect()
}

/// `-W{class}{index:02}`; `None` for a class the profile does not list or index 0.
pub fn cable_name(class: &str, index: u32, profile: &StandardProfile) -> Option<String> {
    (index > 0 && profile.cable_classes.iter().any(|c| c.letter == class))
        .then(|| format!("{}{class}{index:02}", profile.cable_prefix))
}

/// Location code of a crane (and hoist unit when `unit > 0`) from the profile's location tokens
/// (`A{n}` and `A{n}H{u}` in the neutral profile). `None` when the profile has no such token.
pub fn location(crane: u32, unit: u32, profile: &StandardProfile) -> Option<String> {
    let want = if unit > 0 { "{u}" } else { "{n}" };
    let token = profile
        .location_tokens
        .iter()
        .filter(|t| {
            !t.contains("P{") && !t.ends_with('O') && !t.ends_with('F') && !t.contains("OP{")
        })
        .find(|t| t.ends_with(want) && (unit > 0) == t.contains("{u}"))?;
    Some(format!(
        "{}{}",
        profile.location_prefix,
        token
            .replace("{n}", &crane.to_string())
            .replace("{u}", &unit.to_string())
    ))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Ahead,
    Astern,
}

/// Which way the anti-collision and the end limits face on a crane of a two-crane runway.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Facing {
    pub collision: Side,
    pub end_limits: Side,
}

/// Anti-collision faces the other crane, end limits face the rail ends. Crane 1 is the front crane.
pub fn facing(crane: u32) -> Facing {
    if crane <= 1 {
        Facing {
            collision: Side::Ahead,
            end_limits: Side::Astern,
        }
    } else {
        Facing {
            collision: Side::Astern,
            end_limits: Side::Ahead,
        }
    }
}
