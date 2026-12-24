//! What to look at on a floor plan before the walls are closed: a cable too
//! thin for its breaker, too much voltage drop, a light nothing switches.
//! No limit here is a building rule we do not hold; the cable's rating is
//! the planning value of the built-in tables.

use novo_core::{DeviceId, Project};

use super::{Circuit, cable, circuits, route};
use crate::Severity;
use crate::calc::Insulation;
use crate::calc::cable::{Loaded, Method, check_overload};

#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    pub circuit: DeviceId,
    /// Starts with the breaker's tag, `F2: ...`.
    pub text: String,
}

/// Multicore cable in conduit, the lower-rated of the ways a house is wired.
const METHOD: Method = Method::B2;

/// The notes of every circuit that has points on a plan, in tag order.
pub fn notes(project: &Project) -> Vec<Note> {
    let runs = route::runs(project);
    let mut out = Vec::new();
    for c in circuits(project).iter().filter(|c| !c.points.is_empty()) {
        let fitted = cable::of(project, c.device, runs.get(&c.device), c.lights_only());
        let tag = c.tag.trim_start_matches('-');
        let mut note = |text: String| {
            out.push(Note {
                circuit: c.device,
                text: format!("{tag}: {text}"),
            });
        };
        match (fitted.rated_a, fitted.section_mm2) {
            (Some(rated), Some(section)) => {
                let mut installed =
                    crate::calc::cable::Circuit::new(0.0, rated, section, Loaded::Two);
                installed.insulation = Insulation::Pvc;
                installed.method = METHOD;
                for finding in check_overload(&installed) {
                    if finding.severity == Severity::Error {
                        note(finding.message);
                    }
                }
            }
            _ => note("choose its breaker and cable to check them".into()),
        }
        if let (true, Some(drop)) = (fitted.drop_too_high(), fitted.drop_percent) {
            note(format!(
                "voltage drop about {drop:.1} %, over {} %",
                fitted.limit_percent
            ));
        }
        if c.lights > 0 && c.switches == 0 {
            note("has lights but no switch".into());
        }
        if c.switches > 0 && c.lights == 0 && c.other == 0 {
            note("has a switch but nothing for it to switch".into());
        }
    }
    out
}

impl Circuit {
    /// Only lights and their switches: the tighter drop limit applies.
    pub fn lights_only(&self) -> bool {
        self.lights > 0 && self.sockets == 0 && self.other == 0
    }
}
