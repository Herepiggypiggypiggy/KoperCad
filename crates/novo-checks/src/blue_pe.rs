//! Protective earth terminals made of the blue feed-through block.
//!
//! Projects generated before this check ordered Phoenix Contact 3044089 for
//! their PE terminals. That number is UT 2,5 BU, the blue feed-through block:
//! it has no earth connection to the rail. UT 2,5-PE is 3044092.
//!
//! Where the user finds it: the Check list, kind "PE terminal block", with the
//! repair on the row's right-click menu.

use std::collections::BTreeMap;

use novo_core::{AnyId, DeviceId, PartId, Project, Result, TerminalId, TerminalKind, Tx, Value};

use crate::{Context, Problem, ProblemKind};

const MAKER: &str = "Phoenix Contact";
const BLUE_BLOCK: &str = "3044089";
const PE_BLOCK: &str = "3044092";

fn is_blue(project: &Project, part: PartId) -> bool {
    project
        .part(part)
        .is_some_and(|p| p.manufacturer == MAKER && p.order_number == BLUE_BLOCK)
}

/// The PE terminals built with the blue block, strip by strip.
fn wrong(project: &Project) -> BTreeMap<DeviceId, Vec<TerminalId>> {
    let mut found: BTreeMap<DeviceId, Vec<TerminalId>> = BTreeMap::new();
    for t in project.terminals() {
        if t.kind == TerminalKind::ProtectiveEarth
            && novo_terminals::terminal_part(project, t.id).is_some_and(|p| is_blue(project, p))
        {
            found.entry(t.strip).or_default().push(t.id);
        }
    }
    found
}

pub(crate) fn problems(cx: &Context<'_>, out: &mut Vec<Problem>) {
    let project = cx.project;
    for (strip, terminals) in wrong(project) {
        let Some(device) = project.device(strip) else {
            continue;
        };
        let mut at: Vec<AnyId> = project
            .symbols()
            .filter(|s| {
                (0..s.pins.len()).any(|pin| {
                    u16::try_from(pin)
                        .ok()
                        .and_then(|pin| s.terminal_of_pin(pin))
                        .is_some_and(|t| terminals.contains(&t))
                })
            })
            .map(|s| AnyId::from(s.id))
            .collect();
        at.push(AnyId::from(strip));
        out.push(Problem::new(
            ProblemKind::PeBlock,
            at,
            format!(
                "The PE terminals of {} are {MAKER} {BLUE_BLOCK}, the blue feed-through block UT 2,5 BU with no earth connection to the rail; order {PE_BLOCK} (UT 2,5-PE)",
                device.tag
            ),
        ));
    }
}

/// Puts `3044092` on every PE terminal that has the blue block. Returns how
/// many terminals changed. Neutral terminals keep the blue block.
pub fn use_pe_block(tx: &mut Tx<'_>) -> Result<usize> {
    let found = wrong(tx.project());
    if found.is_empty() {
        return Ok(0);
    }
    let existing = tx
        .project()
        .parts()
        .find(|p| p.manufacturer == MAKER && p.order_number == PE_BLOCK)
        .map(|p| p.id);
    let pe = match existing {
        Some(id) => id,
        None => tx.add_part(MAKER, PE_BLOCK)?,
    };
    let value = Value::Int(i64::try_from(pe.0).expect("small id"));
    let key = novo_terminals::strip_part_key(TerminalKind::ProtectiveEarth);
    let mut changed = 0;
    for (strip, terminals) in found {
        let mut by_strip = false;
        for id in terminals {
            changed += 1;
            if tx.project().terminal(id).is_some_and(|t| t.part.is_some()) {
                tx.update::<novo_core::Terminal>(id, |t| t.part = Some(pe))?;
            } else {
                by_strip = true;
            }
        }
        if by_strip {
            tx.update::<novo_core::Device>(strip, |d| {
                d.properties.insert(key.clone(), value.clone());
            })?;
        }
    }
    Ok(changed)
}
