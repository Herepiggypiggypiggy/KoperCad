//! The scorecard baseline: `examples/baseline.txt` lists every example's gates and component groups
//! with their status, one `id<TAB>name<TAB>status` per line. CI fails a change that makes any cell
//! worse than the baseline (a ratchet); a change that improves cells passes, and
//! `kopercad-cli example baseline --update` records the better state so it cannot slip back.

use std::collections::BTreeMap;

use super::{ExampleReport, Status};

/// The baseline text for `reports`, sorted by example order then gates then groups.
pub fn render(reports: &[ExampleReport]) -> String {
    let mut out = String::from(
        "# Example scorecard baseline: id, gate or group, status. A change must not make a cell worse.\n\
         # Update with: kopercad-cli example baseline --update\n",
    );
    for r in reports {
        for (g, c) in &r.gates {
            out.push_str(&format!("{}\t{}\t{}\n", r.id, g.name(), c.status.word()));
        }
        for (g, c) in &r.groups {
            out.push_str(&format!("{}\t{}\t{}\n", r.id, g.title(), c.status.word()));
        }
    }
    out
}

fn rank(word: &str) -> u8 {
    match word {
        "done" | "n/a" => 3,
        "partial" => 2,
        _ => 1,
    }
}

/// Cells that are worse now than in `baseline` (`example`, `cell`, from, to). A cell or example the
/// baseline does not know yet is new, not worse. Text that is not a baseline line is ignored.
pub fn regressions(baseline: &str, reports: &[ExampleReport]) -> Vec<String> {
    let old: BTreeMap<(&str, &str), &str> = baseline
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let mut p = l.split('\t');
            Some(((p.next()?, p.next()?), p.next()?))
        })
        .collect();
    let mut out = Vec::new();
    let mut check = |id: &str, cell: String, now: Status| {
        if let Some(was) = old.get(&(id, cell.as_str()))
            && rank(now.word()) < rank(was)
        {
            out.push(format!("{id}: {cell} was {was}, is now {}", now.word()));
        }
    };
    for r in reports {
        for (g, c) in &r.gates {
            check(r.id, g.name().to_owned(), c.status);
        }
        for (g, c) in &r.groups {
            check(r.id, g.title().to_owned(), c.status);
        }
    }
    out
}
