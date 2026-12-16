//! Generic emergency-stop chain: any pressed button opens the chain; it closes again only
//! after every button is released and a reset edge arrives.
//!
//! A stand-in for a safety relay: a planning model, not a certified safety function.

use super::Standin;
use super::signals::{Dir, PortMap, Signals, key, map};

/// Signals: in `button_1`..`button_n` (true = pressed), `reset`, `external_trip` (a safety input
/// from another machine); out `chain_ok` (true = machines may run), `safe_state` (inverse).
#[derive(Debug, Clone)]
pub struct EStopChain {
    name: String,
    buttons: usize,
    ok: bool,
    reset_prev: bool,
    /// Stop category of the stand-in (0 or 1), carried into documents; behaviour is immediate.
    pub stop_category: u8,
}

impl EStopChain {
    pub fn new(name: &str, buttons: usize) -> Self {
        Self {
            name: name.to_string(),
            buttons: buttons.clamp(1, 16),
            ok: false, // starts tripped: a reset is needed after power-up
            reset_prev: false,
            stop_category: 0,
        }
    }
}

impl Standin for EStopChain {
    fn name(&self) -> &str {
        &self.name
    }

    fn kind(&self) -> &'static str {
        "e-stop"
    }

    fn port_map(&self) -> Vec<PortMap> {
        // The buttons sit on the machine itself and are operator inputs, not site ports.
        vec![
            map("reset", "reset", Dir::In),
            map("trip", "external_trip", Dir::In),
            map("chain", "chain_ok", Dir::Out),
            map("status", "chain_ok", Dir::Out),
        ]
    }

    fn step(&mut self, _dt_s: f64, sig: &mut Signals) {
        let n = &self.name;
        let pressed = BUTTON_NAMES
            .iter()
            .take(self.buttons)
            .any(|b| sig.get_bool(&key(n, b)))
            || sig.get_bool(&key(n, "external_trip"));
        let reset = sig.get_bool(&key(n, "reset"));
        if pressed {
            self.ok = false;
        } else if reset && !self.reset_prev {
            self.ok = true;
        }
        self.reset_prev = reset;
        sig.set_bool(&key(n, "chain_ok"), self.ok);
        sig.set_bool(&key(n, "safe_state"), !self.ok);
    }
}

const BUTTON_NAMES: [&str; 16] = [
    "button_1",
    "button_2",
    "button_3",
    "button_4",
    "button_5",
    "button_6",
    "button_7",
    "button_8",
    "button_9",
    "button_10",
    "button_11",
    "button_12",
    "button_13",
    "button_14",
    "button_15",
    "button_16",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needs_a_reset_after_power_up_and_after_every_press() {
        let mut e = EStopChain::new("ES", 2);
        let mut s = Signals::new();
        e.step(0.01, &mut s);
        assert!(!s.get_bool("ES.chain_ok"));
        s.set_bool("ES.reset", true);
        e.step(0.01, &mut s);
        assert!(s.get_bool("ES.chain_ok"));
        s.set_bool("ES.reset", false);
        s.set_bool("ES.button_2", true);
        e.step(0.01, &mut s);
        assert!(!s.get_bool("ES.chain_ok"));
        assert!(s.get_bool("ES.safe_state"));
        // Releasing alone does not close the chain.
        s.set_bool("ES.button_2", false);
        e.step(0.01, &mut s);
        assert!(!s.get_bool("ES.chain_ok"));
        // Reset held while pressed does not close it, and a held reset is not an edge later.
        s.set_bool("ES.button_1", true);
        s.set_bool("ES.reset", true);
        e.step(0.01, &mut s);
        s.set_bool("ES.button_1", false);
        e.step(0.01, &mut s);
        assert!(
            !s.get_bool("ES.chain_ok"),
            "a reset held down is not a new edge"
        );
        s.set_bool("ES.reset", false);
        e.step(0.01, &mut s);
        s.set_bool("ES.reset", true);
        e.step(0.01, &mut s);
        assert!(s.get_bool("ES.chain_ok"));
    }

    #[test]
    fn an_external_trip_opens_the_chain() {
        let mut e = EStopChain::new("ES", 1);
        let mut s = Signals::new();
        s.set_bool("ES.reset", true);
        e.step(0.01, &mut s);
        assert!(s.get_bool("ES.chain_ok"));
        s.set_bool("ES.external_trip", true);
        e.step(0.01, &mut s);
        assert!(!s.get_bool("ES.chain_ok"));
    }
}
