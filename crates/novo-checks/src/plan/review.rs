//! What to look at on a floor plan before the walls are closed: a cable too
//! thin for its breaker, too much voltage drop, a light nothing switches.
//!
//! The two rules are NEN 1010 433.1 (breaker rating no higher than what the
//! cable carries) and 525 (5 % drop from the origin). What the cable carries
//! is the built-in planning value, and every note says so with the numbers it
//! used.

use novo_core::{Project, SymbolId};

use super::{cable, circuits, route, switching, wet};
use crate::calc::Insulation;
use crate::calc::cable::{Loaded, Method, ampacity};

#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    /// The points it is about, to select.
    pub points: Vec<SymbolId>,
    /// Reads on its own: `F1: has lights but no switch`.
    pub text: String,
}

/// Multicore cable in conduit, the lower-rated of the ways a house is wired.
const METHOD: Method = Method::B2;

/// The notes of every circuit that has points on a plan, in tag order.
pub fn notes(project: &Project) -> Vec<Note> {
    let runs = route::runs(project);
    let mut out = Vec::new();
    for c in circuits(project).iter().filter(|c| !c.points.is_empty()) {
        let fitted = cable::of(project, c.device, runs.get(&c.device));
        let tag = c.tag.trim_start_matches('-');
        let mut note = |text: String| {
            out.push(Note {
                points: c.points.clone(),
                text: format!("{tag}: {text}"),
            });
        };
        match (fitted.rated_a, fitted.section_mm2) {
            (Some(rated), Some(section)) => {
                let carries = ampacity(section, Insulation::Pvc, METHOD, Loaded::Two);
                if let Some(carries) = carries.filter(|&a| rated > a) {
                    note(format!(
                        "{rated} A breaker on {section} mm², which carries {carries} A in the \
                         planning table (PVC, two cores in conduit, 30 °C; not checked against \
                         a standard). NEN 1010 433.1: the breaker may not be rated higher."
                    ));
                }
                if let (true, Some(drop), Some(length)) = (
                    fitted.drop_too_high(),
                    fitted.drop_percent,
                    runs.get(&c.device).and_then(|r| r.farthest_m),
                ) {
                    note(format!(
                        "voltage drop about {drop:.1} % ({rated} A, {length:.0} m, {section} mm², \
                         230 V). NEN 1010 525 allows {} % for the whole installation.",
                        fitted.limit_percent
                    ));
                }
            }
            _ => note("choose its breaker and cable to check them".into()),
        }
        if c.lights > 0 && c.switches == 0 {
            note("has lights but no switch".into());
        }
        if c.switches > 0 && c.lights == 0 && c.other == 0 {
            note("has a switch but nothing for it to switch".into());
        }
    }
    out.extend(
        switching::problems(project)
            .into_iter()
            .chain(wet::problems(project))
            .map(|(text, points)| Note { points, text }),
    );
    out
}
