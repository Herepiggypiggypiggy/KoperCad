//! Part of the former single-file `shared.rs`; no behaviour change.

use super::*;

/// The machine data a nameplate carries is stated in the project.
pub(in crate::standards) fn nameplate(
    e: &Env<'_>,
    s: &mut Sink,
    id: &'static str,
    with_sccr: bool,
) {
    let has_machine = e.project.symbols().any(|x| class_of(x).is_power_load());
    if !has_machine {
        return;
    }
    let mut needed: Vec<(&str, &str)> = vec![
        (keys::RATED_VOLTAGE_V, "rated voltage"),
        (keys::PHASES, "number of phases"),
        (keys::FREQUENCY_HZ, "frequency"),
        (keys::FULL_LOAD_CURRENT_A, "full-load current"),
    ];
    if with_sccr {
        needed.push((keys::PANEL_SCCR_KA, "short-circuit current rating"));
    }
    let missing: Vec<&str> = needed
        .iter()
        .filter(|(key, _)| e.params.value(key).is_none())
        .map(|(_, name)| *name)
        .collect();
    if missing.is_empty() {
        s.pass(id);
    } else {
        s.fail(
            id,
            e.anchor(),
            format!(
                "The nameplate data is incomplete; not stated: {}",
                missing.join(", ")
            ),
        );
    }
}
