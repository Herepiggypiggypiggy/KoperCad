//! A power supply or transformer with no output voltage: the nets it names
//! (`-T1:L+`) carry no voltage until the user types one on the device
//! (conversion data) or its part states one. An information finding, never
//! an error: nothing is assumed in its place.

use novo_core::{DeviceId, SymbolRole};
use novo_symbols::{Library, Pack};
use novo_wiring::sources;

use crate::{Context, Problem, ProblemKind};

/// One finding per source device that states no output voltage.
pub(crate) fn run(cx: &Context<'_>, out: &mut Vec<Problem>) {
    let project = cx.project;
    let mut devices: Vec<(&DeviceId, _)> = cx.by_device.iter().collect();
    devices.sort_by_key(|(id, _)| **id);
    for (&device, symbols) in devices {
        let found = symbols.iter().find_map(|s| {
            if !matches!(s.role, SymbolRole::Device { .. }) {
                return None;
            }
            let pack = Pack::of(&s.symbol.0)?;
            let def = Library::shared(pack).get(&s.symbol.0)?;
            sources::needs_output_voltage(def).then_some((def, s.id))
        });
        let Some((def, symbol)) = found else {
            continue;
        };
        if sources::voltage_of(project, device, def).is_some() {
            continue;
        }
        let Some(tag) = sources::tag_of(project, device) else {
            continue;
        };
        out.push(Problem::new(
            ProblemKind::PowerConverterVoltage,
            vec![symbol.into()],
            format!("Power converter {tag} has no output voltage assigned"),
        ));
    }
}
