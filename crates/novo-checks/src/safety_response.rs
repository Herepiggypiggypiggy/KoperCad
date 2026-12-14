//! Response time of a safety function, summed from its parts.
//!
//! Each part states its response time in milliseconds itself
//! ([`PartRef::response_ms`](crate::safety::PartRef)) or takes it from the
//! bound device's property [`RESPONSE_MS`](crate::safety::RESPONSE_MS) (a
//! device's own property, else the first of its parts that has it). Along the
//! chain from detection to action the times add: the parts of one channel in
//! series add up, a block with two channels takes the slower channel, and the
//! blocks (sensor, logic, actuator) add up. This is the worst case from the
//! makers' data. It is a calculation aid and not a measurement: the real
//! response time of the machine is measured when the function is validated.

use novo_core::Project;

use crate::safety::{PartRef, RESPONSE_MS, Role, SafetyFunction, device_number, find_device};

/// The response time of one block.
#[derive(Debug, Clone, PartialEq)]
pub struct BlockResponse {
    pub name: String,
    pub role: Role,
    /// `None` while a part of the block has no response time.
    pub ms: Option<f64>,
}

/// The summed response time of a function.
#[derive(Debug, Clone, PartialEq)]
pub struct Response {
    pub blocks: Vec<BlockResponse>,
    /// The total over all blocks; `None` while a part lacks data.
    pub total_ms: Option<f64>,
    /// What the known parts add up to, even when others lack data.
    pub known_ms: f64,
    /// One sentence per part without a response time.
    pub missing: Vec<String>,
}

/// One part's response time: its own value, else the device's.
fn part_ms(project: &Project, p: &PartRef) -> Option<f64> {
    if let Some(v) = p.response_ms {
        return (v.is_finite() && v > 0.0).then_some(v);
    }
    let id = p
        .device
        .as_deref()
        .filter(|t| !t.trim().is_empty())
        .and_then(|t| find_device(project, t))?;
    device_number(project, id, RESPONSE_MS)
}

/// A channel: the parts in series add up. `None` when a part has no value.
fn channel(
    project: &Project,
    parts: &[PartRef],
    missing: &mut Vec<String>,
    role: Role,
    known: &mut f64,
) -> Option<f64> {
    let mut sum = 0.0;
    let mut complete = true;
    for p in parts {
        match part_ms(project, p) {
            Some(ms) => {
                sum += ms;
                *known += ms;
            }
            None => {
                complete = false;
                missing.push(format!(
                    "{} part \"{}\" has no response time{}",
                    role.label(),
                    p.name,
                    p.device
                        .as_deref()
                        .filter(|t| !t.trim().is_empty())
                        .map(|t| format!(" on {t}"))
                        .unwrap_or_default()
                ));
            }
        }
    }
    complete.then_some(sum)
}

/// Sums the response time of `f` against the project.
pub fn sum(project: &Project, f: &SafetyFunction) -> Response {
    let mut missing = Vec::new();
    let mut known = 0.0;
    let mut blocks = Vec::new();
    for b in &f.blocks {
        let c1 = channel(project, &b.channel1, &mut missing, b.role, &mut known);
        // The slower channel decides; an empty second channel repeats the first.
        let ms = if b.channel2.is_empty() {
            c1
        } else {
            let c2 = channel(project, &b.channel2, &mut missing, b.role, &mut known);
            c1.zip(c2).map(|(a, b)| a.max(b))
        };
        blocks.push(BlockResponse {
            name: b.name.clone(),
            role: b.role,
            ms: ms.filter(|_| !b.channel1.is_empty()),
        });
    }
    let total_ms = (!blocks.is_empty())
        .then(|| blocks.iter().map(|b| b.ms).sum::<Option<f64>>())
        .flatten();
    Response {
        blocks,
        total_ms,
        known_ms: known,
        missing,
    }
}
