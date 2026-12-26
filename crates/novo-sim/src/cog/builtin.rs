//! Models the simulator brings itself: a device whose symbol has a known behaviour and that
//! names no cog of its own runs the built-in one. The built-ins are ordinary cogs (a
//! `.cog.toml` and a Structured Text program), so they run in the same sandbox as any other.

use novo_core::{DeviceId, Project, Value};

use super::engine::COG_KEY;
use super::model::Cog;

/// The name a built-in model is bound under.
pub const SAFETY_RELAY: &str = "builtin:safety-relay";

/// The symbol key of the two-channel safety relay.
const SAFETY_RELAY_SYMBOL: &str = "iec/safety/relay";

const SAFETY_RELAY_TOML: &str = include_str!("builtin/safety-relay.cog.toml");
const SAFETY_RELAY_ST: &str = include_str!("builtin/safety-relay.st");

/// The same relay as a module with the reset loop on its own terminals S33-S34, the symbol the
/// crane generator draws.
pub const SAFETY_RELAY_2CH: &str = "builtin:safety-relay-2ch";

const SAFETY_RELAY_2CH_SYMBOLS: [&str; 2] = [
    "iec/modules/safety_relay_2ch",
    "nfpa/modules/safety_relay_2ch",
];

const SAFETY_RELAY_2CH_TOML: &str = include_str!("builtin/safety-relay-2ch.cog.toml");
const SAFETY_RELAY_2CH_ST: &str = include_str!("builtin/safety-relay-2ch.st");

/// The built-in model of a device, when it has one and the device does not name a cog (a
/// `sim.cog` of `none` switches the built-in off).
pub fn builtin_name(project: &Project, device: DeviceId) -> Option<String> {
    let d = project.device(device)?;
    if matches!(d.properties.get(COG_KEY), Some(Value::Text(t)) if !t.trim().is_empty()) {
        return None;
    }
    project
        .symbols()
        .filter(|s| s.device() == Some(device))
        .find_map(|s| {
            let key = s.symbol.0.as_str();
            if key == SAFETY_RELAY_SYMBOL {
                Some(SAFETY_RELAY)
            } else if SAFETY_RELAY_2CH_SYMBOLS.contains(&key) {
                Some(SAFETY_RELAY_2CH)
            } else {
                None
            }
        })
        .map(str::to_owned)
}

/// A built-in model by its name.
pub fn builtin(name: &str) -> Option<Cog> {
    match name {
        SAFETY_RELAY => Cog::from_texts(name, SAFETY_RELAY_TOML, SAFETY_RELAY_ST).ok(),
        SAFETY_RELAY_2CH => Cog::from_texts(name, SAFETY_RELAY_2CH_TOML, SAFETY_RELAY_2CH_ST).ok(),
        _ => None,
    }
}

/// Whether a bound model name is a built-in one.
pub fn is_builtin(name: &str) -> bool {
    name.starts_with("builtin:")
}
