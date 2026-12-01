//! Hand-typed numbers: set on a whole net, locked against the engine.

use novo_core::{ModelError, PotentialKind, Result, Tx, Value, Wire, WireId};

use crate::group::{LOCKED, groups};
use crate::scheme::Scheme;

/// Gives the net of `wire` the number `number` and locks it, so no fill or
/// renumber changes it. An empty number clears the net's number and the
/// lock. Refused when another net already carries the number (a bare PE or N
/// name excepted). Returns the wires changed.
pub fn set_number(tx: &mut Tx<'_>, wire: WireId, number: &str) -> Result<Vec<WireId>> {
    let number = number.trim();
    let scheme = Scheme::load(tx.project());
    let netlist = tx.project().netlist();
    let all = groups(tx.project(), &netlist);
    let Some(own) = all.iter().position(|g| g.wires.contains(&wire)) else {
        return Err(ModelError::NotFound(wire.into()));
    };
    if !number.is_empty() {
        check_typed(number, all[own].potential.as_ref().map(|(_, k)| *k))?;
        let clash = all.iter().enumerate().any(|(i, g)| {
            i != own
                && g.numbers.iter().any(|(n, _)| n == number)
                && !(g.shares(number, &scheme) && all[own].shares(number, &scheme))
        });
        if clash {
            return Err(ModelError::Refused {
                what: "Wire number".into(),
                reason: format!("{number} is already used on another net"),
            });
        }
    }
    let wires = all[own].wires.clone();
    for &id in &wires {
        tx.update::<Wire>(id, |w| {
            if number.is_empty() {
                w.number = None;
                w.properties.remove(LOCKED);
            } else {
                w.number = Some(number.to_owned());
                w.properties.insert(LOCKED.into(), Value::Bool(true));
            }
        })?;
    }
    Ok(wires)
}

/// Releases the lock on the net of `wire`; the number stays until the next
/// renumber.
pub fn unlock(tx: &mut Tx<'_>, wire: WireId) -> Result<()> {
    let netlist = tx.project().netlist();
    let all = groups(tx.project(), &netlist);
    let Some(g) = all.iter().find(|g| g.wires.contains(&wire)) else {
        return Err(ModelError::NotFound(wire.into()));
    };
    for &id in &g.wires.clone() {
        tx.update::<Wire>(id, |w| {
            w.properties.remove(LOCKED);
        })?;
    }
    Ok(())
}

/// Whether the wire's net holds a hand-typed number.
pub fn is_locked(project: &novo_core::Project, wire: WireId) -> bool {
    project
        .wire(wire)
        .is_some_and(|w| matches!(w.properties.get(LOCKED), Some(Value::Bool(true))))
}

/// The longest number a person may type: wire marks are read on a ferrule or
/// a label, never a paragraph.
pub const MAX_TYPED_LEN: usize = 24;

/// Refuses a typed number that cannot be a wire mark: too long, with control
/// characters, as a bare sign, or a bare PE, N or PEN on a net that
/// carries another potential.
fn check_typed(number: &str, potential: Option<PotentialKind>) -> Result<()> {
    let refuse = |reason: String| {
        Err(ModelError::Refused {
            what: "Wire number".into(),
            reason,
        })
    };
    if number.chars().count() > MAX_TYPED_LEN {
        return refuse(format!("at most {MAX_TYPED_LEN} characters"));
    }
    if number.chars().any(char::is_control) {
        return refuse("no control characters".into());
    }
    // A scheme prefix may be -W or +, so -W1 and +1 are numbers; a bare sign is not.
    if number.chars().all(|c| matches!(c, '-' | '+')) {
        return refuse("a wire number needs more than a sign".into());
    }
    let wants = match number.to_ascii_uppercase().as_str() {
        "PE" => Some(&[PotentialKind::ProtectiveEarth, PotentialKind::Pen][..]),
        "N" => Some(&[PotentialKind::Neutral, PotentialKind::Pen][..]),
        "PEN" => Some(&[PotentialKind::Pen][..]),
        _ => None,
    };
    if let (Some(wants), Some(kind)) = (wants, potential)
        && !wants.contains(&kind)
    {
        return refuse(format!(
            "{number} is a protective or neutral name, but this net carries another potential"
        ));
    }
    Ok(())
}

#[cfg(test)]
mod typed_tests {
    use super::*;

    #[test]
    fn hostile_numbers_are_refused() {
        assert!(check_typed("105", None).is_ok());
        assert!(check_typed("L1.1", Some(PotentialKind::Line)).is_ok());
        assert!(check_typed("PE", Some(PotentialKind::ProtectiveEarth)).is_ok());
        assert!(check_typed("PE", None).is_ok());
        assert!(check_typed("PE", Some(PotentialKind::Line)).is_err());
        assert!(check_typed("n", Some(PotentialKind::DcPositive)).is_err());
        assert!(check_typed("-1", None).is_ok());
        assert!(check_typed("+W1", None).is_ok());
        assert!(check_typed("-", None).is_err());
        assert!(check_typed(&"x".repeat(300), None).is_err());
        assert!(check_typed("a\tb", None).is_err());
    }
}
