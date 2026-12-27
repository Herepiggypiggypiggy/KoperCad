//! Terminal blocks that hold what lands on them: every terminal the design
//! checks call too small gets the block the shared ladder picks, and its strip
//! takes that much more rail.

use novo_core::{Device, Result as ModelResult, Terminal, TerminalKind, Tx, Value};
use novo_parts::{PE_STUD, pick_terminal};

use crate::gallery::kit::Parts;

/// Puts a block large enough on every terminal that has a smaller one. A
/// conductor larger than any block of the ladder leaves the terminal as it is,
/// for the checks to report. Run it before the cabinet is sized and laid out.
pub fn fit_terminal_blocks(tx: &mut Tx<'_>) -> ModelResult<()> {
    let needs = novo_checks::undersized_blocks(tx.project());
    let mut parts = Parts::default();
    for (id, need) in needs {
        let Some(terminal) = tx.project().terminal(id) else {
            continue;
        };
        let (strip, kind) = (terminal.strip, terminal.kind);
        let pe = kind == TerminalKind::ProtectiveEarth;
        // The PE conductor carries no protected current of its own.
        let Some(size) = pick_terminal(need.conductor_mm2, need.protection_a.filter(|_| !pe))
        else {
            continue;
        };
        let (maker, order) = match size.order_number(kind) {
            Some(order) => ("Phoenix Contact", order),
            None if pe => PE_STUD,
            None => continue,
        };
        let old_width = novo_terminals::terminal_part(tx.project(), id)
            .and_then(|p| tx.project().part(p))
            .and_then(|p| novo_parts::ladder_width_mm(&p.manufacturer, &p.order_number));
        let held = tx
            .project()
            .parts()
            .find(|p| p.manufacturer == maker && p.order_number == order)
            .map(|p| p.id);
        let part = match held {
            Some(part) => part,
            None => parts.catalog_part(tx, maker, order)?,
        };
        tx.update::<Terminal>(id, |t| t.part = Some(part))?;
        let width = novo_parts::ladder_width_mm(maker, order);
        if let (Some(old), Some(new)) = (old_width, width) {
            tx.update::<Device>(strip, |d| {
                if let Some(Value::Float(w)) = d.properties.get_mut("width_mm") {
                    *w += new - old;
                }
            })?;
        }
    }
    Ok(())
}
