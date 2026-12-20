//! Terminal strip allocation from a profile strip.

use super::profile::Strip;

/// Replaces `{key}` placeholders.
fn fill(t: &str, pairs: &[(&str, String)]) -> String {
    pairs
        .iter()
        .fold(t.to_owned(), |t, (k, v)| t.replace(&format!("{{{k}}}"), v))
}

/// The base terminals of a strip block; optional ones only when `with_optional` is true.
fn block(strip: &Strip, with_optional: bool) -> impl Iterator<Item = &String> {
    strip
        .terminals
        .iter()
        .filter(move |t| with_optional || !strip.optional_terminals.contains(t))
}

/// Terminal labels of a per-direction strip: for every direction of the motion, the terminal kinds
/// of each chosen option (`chosen` names such as `end limit` or `anti-collision`; every kind that
/// starts with `<chosen> {direction}` is allocated).
pub fn limits_labels(strip: &Strip, motion: &str, chosen: &[&str]) -> Vec<String> {
    let dirs = strip
        .directions_by_motion
        .get(motion)
        .unwrap_or(&strip.directions);
    let mut out = Vec::new();
    for d in dirs {
        for c in chosen {
            let prefix = format!("{c} {{direction}}");
            out.extend(
                strip
                    .kinds
                    .iter()
                    .filter(|k| k.starts_with(&prefix))
                    .map(|k| fill(k, &[("direction", d.clone())])),
            );
        }
    }
    out
}

/// Labels of a per-signal strip: every terminal template once per signal.
pub fn signal_labels(strip: &Strip, signals: &[&str]) -> Vec<String> {
    signals
        .iter()
        .flat_map(|s| {
            strip
                .terminals
                .iter()
                .map(move |t| fill(t, &[("signal", (*s).to_owned())]))
        })
        .collect()
}

/// Numbers labels from 1; a label flagged double takes two positions.
pub fn allocate(labels: &[(String, bool)]) -> Vec<(String, Vec<u32>)> {
    let mut n = 1;
    labels
        .iter()
        .map(|(l, dbl)| {
            let pos = if *dbl { vec![n, n + 1] } else { vec![n] };
            n += pos.len() as u32;
            (l.clone(), pos)
        })
        .collect()
}

/// Labels of a feeder strip for the given feeder kinds, flagging the strip's double-position ones.
pub fn feeder_labels(strip: &Strip, feeders: &[&str], with_optional: bool) -> Vec<(String, bool)> {
    feeders
        .iter()
        .flat_map(|f| {
            let dbl = strip.duplicate_positions.iter().any(|d| d == f);
            block(strip, with_optional).map(move |t| (t.clone(), dbl))
        })
        .collect()
}

/// Terminal labels of a strip repeated per motor (one block of `terminals` per motor).
pub fn per_motor_labels(strip: &Strip, motors: u32, with_optional: bool) -> Vec<String> {
    (0..motors)
        .flat_map(|_| block(strip, with_optional).cloned())
        .collect()
}

/// Labels of a strip whose terminals repeat per motor and carry `{motion}` and `{n}` placeholders.
pub fn motor_template_labels(strip: &Strip, motors: u32, motion: &str) -> Vec<String> {
    (1..=motors)
        .flat_map(|n| {
            strip
                .terminals
                .iter()
                .map(move |t| fill(t, &[("motion", motion.to_owned()), ("n", n.to_string())]))
        })
        .collect()
}
