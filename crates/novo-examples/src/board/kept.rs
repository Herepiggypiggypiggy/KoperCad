//! The whole answer set of the board wizard, kept in the project (`board.input.*` and
//! `board.rows`) so that the circuit wizard can add a circuit to a board later: it reads these,
//! appends the new rows and draws a new project. The open project is never changed.

use super::{BoardInput, CircuitRow, Earthing, Phases, RcdPolicy};

fn clean(s: &str) -> String {
    s.replace([';', '\n', '\r'], " ")
}

/// The pairs to keep, key and value (the keys get the prefix `board.` by the caller's convention:
/// `input.<name>` and `rows`).
pub fn to_pairs(input: &BoardInput, rows: &[CircuitRow]) -> Vec<(String, String)> {
    let mut out = vec![
        ("input.id".to_owned(), input.id.clone()),
        ("input.name".into(), input.name.clone()),
        ("input.plant".into(), input.plant.clone()),
        (
            "input.phases".into(),
            if input.phases == Phases::One {
                "1"
            } else {
                "3"
            }
            .into(),
        ),
        ("input.earthing".into(), input.earthing.key().into()),
        ("input.main_a".into(), input.main_a.to_string()),
        (
            "input.short_circuit_ka".into(),
            input.short_circuit_ka.to_string(),
        ),
        ("input.rcd_policy".into(), input.rcd_policy.key().into()),
        ("input.spare_share".into(), input.spare_share.to_string()),
        ("input.dwelling".into(), input.dwelling.to_string()),
        ("input.ze_ohm".into(), input.ze_ohm.to_string()),
        (
            "input.electrode_ohm".into(),
            input.electrode_ohm.to_string(),
        ),
    ];
    let lines: Vec<String> = rows
        .iter()
        .map(|r| {
            format!(
                "{};{};{};{};{};{}",
                clean(&r.name),
                clean(&r.kind),
                r.power_w,
                r.count,
                r.length_m,
                r.spare
            )
        })
        .collect();
    out.push(("rows".into(), lines.join("\n")));
    out
}

/// Reads the pairs back; `None` when the project keeps no (complete) answer set.
pub fn from_pairs(get: impl Fn(&str) -> Option<String>) -> Option<(BoardInput, Vec<CircuitRow>)> {
    let num = |k: &str| get(&format!("input.{k}"))?.trim().parse::<f64>().ok();
    let input = BoardInput {
        id: get("input.id")?,
        name: get("input.name")?,
        plant: get("input.plant")?,
        phases: Phases::parse(&get("input.phases")?)?,
        earthing: Earthing::parse(&get("input.earthing")?)?,
        main_a: num("main_a")?,
        short_circuit_ka: num("short_circuit_ka")?,
        rcd_policy: RcdPolicy::parse(&get("input.rcd_policy")?)?,
        spare_share: num("spare_share")?,
        dwelling: get("input.dwelling")?.trim() == "true",
        ze_ohm: num("ze_ohm")?,
        electrode_ohm: num("electrode_ohm")?,
        breaker_parts: Vec::new(),
    };
    let mut rows = Vec::new();
    for line in get("rows")?.lines().filter(|l| !l.trim().is_empty()) {
        let f: Vec<&str> = line.split(';').collect();
        if f.len() != 6 {
            return None;
        }
        rows.push(CircuitRow {
            name: f[0].to_owned(),
            kind: f[1].to_owned(),
            power_w: f[2].parse().ok()?,
            count: f[3].parse().ok()?,
            length_m: f[4].parse().ok()?,
            spare: f[5] == "true",
        });
    }
    Some((input, rows))
}

/// A fingerprint of what is drawn in the project (pages, devices, symbols, junctions, wires,
/// texts, terminals, cables), kept when the board is drawn. The circuit wizard compares it with
/// the open project: a different value means the user changed the drawing by hand (also in an
/// earlier session, when the undo history is gone), so the board must not be drawn over.
/// FNV-1a over the debug text, stable between runs and program versions of the same model.
pub fn drawing_fingerprint(project: &novo_core::Project) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut feed = |text: String| {
        for b in text.bytes() {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    for page in project.pages() {
        feed(format!("{page:?}"));
    }
    for d in project.devices() {
        feed(format!("{d:?}"));
    }
    for s in project.symbols() {
        feed(format!("{s:?}"));
    }
    for j in project.junctions() {
        feed(format!("{j:?}"));
    }
    for w in project.wires() {
        feed(format!("{w:?}"));
    }
    for t in project.texts() {
        feed(format!("{t:?}"));
    }
    for t in project.terminals() {
        feed(format!("{t:?}"));
    }
    for c in project.cables() {
        feed(format!("{c:?}"));
    }
    format!("{hash:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_kept_reads_back_the_same() {
        let (input, rows) = crate::board::presets::house_ev();
        let pairs = to_pairs(&input, &rows);
        let got = from_pairs(|k| pairs.iter().find(|(p, _)| p == k).map(|(_, v)| v.clone()));
        assert_eq!(got, Some((input, rows)));
    }
}
