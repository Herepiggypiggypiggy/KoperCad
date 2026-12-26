//! The catalogue of core stand-ins: their module descriptors and the factory that builds the
//! behaviour a descriptor names in `sim.stand_in`.
//!
//! A descriptor written by a kit may say `stand_in = "core.pump"`-style ids of these. When the kit is
//! missing the site builds the stand-in from the descriptor snapshot's `sim.stand_in` and
//! `sim.params`, so the machine keeps its ports and its declared simple behaviour.

use super::{Belt, EStopChain, MotorLoad, PlcStandin, Rule, Standin, Tank};
use crate::interface::ModuleDescriptor;

/// Ids a descriptor may name in `sim.stand_in`.
pub const STANDIN_IDS: [&str; 8] = [
    "core.board",
    "core.motor-load",
    "core.tank",
    "core.belt",
    "core.e-stop",
    "core.plc",
    "core.hmi",
    "core.remote-io",
];

const DESCRIPTORS: [(&str, &str); 9] = [
    (
        "board",
        include_str!("../../modules/core/board.module.toml"),
    ),
    (
        "motor-load",
        include_str!("../../modules/core/motor-load.module.toml"),
    ),
    ("pump", include_str!("../../modules/core/pump.module.toml")),
    ("tank", include_str!("../../modules/core/tank.module.toml")),
    ("belt", include_str!("../../modules/core/belt.module.toml")),
    (
        "e-stop",
        include_str!("../../modules/core/e-stop.module.toml"),
    ),
    ("plc", include_str!("../../modules/core/plc.module.toml")),
    ("hmi", include_str!("../../modules/core/hmi.module.toml")),
    (
        "remote-io",
        include_str!("../../modules/core/remote-io.module.toml"),
    ),
];

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum StandinError {
    #[error("there is no stand-in called {0}")]
    Unknown(String),
    #[error("the settings of stand-in {id} are not usable: {reason}")]
    Params { id: String, reason: String },
}

/// The descriptors of the core stand-in modules, parsed from the files shipped in the crate.
pub fn core_descriptors() -> Vec<ModuleDescriptor> {
    DESCRIPTORS
        .iter()
        .map(|(name, text)| {
            toml::from_str(text)
                .unwrap_or_else(|e| panic!("shipped descriptor {name} does not parse: {e}"))
        })
        .collect()
}

/// The descriptor of one core module by id (for example `core.pump`).
pub fn core_descriptor(id: &str) -> Option<ModuleDescriptor> {
    core_descriptors()
        .into_iter()
        .find(|d| d.id().as_str() == id)
}

fn parse<T: serde::de::DeserializeOwned>(
    id: &str,
    params: &toml::Table,
) -> Result<T, StandinError> {
    toml::Value::Table(params.clone())
        .try_into()
        .map_err(|e: toml::de::Error| StandinError::Params {
            id: id.to_string(),
            reason: e.to_string(),
        })
}

#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct EStopParams {
    buttons: usize,
    stop_category: u8,
}

#[derive(serde::Deserialize)]
#[serde(default)]
struct PlcParams {
    scan_s: f64,
    rule: Vec<Rule>,
}

impl Default for PlcParams {
    fn default() -> Self {
        Self {
            scan_s: 0.01,
            rule: Vec::new(),
        }
    }
}

/// Builds the stand-in a descriptor names: `stand_in` is its `sim.stand_in`, `params` its
/// `sim.params` (missing keys take the defaults), `instance` the name on the site.
pub fn build_standin(
    stand_in: &str,
    instance: &str,
    params: &toml::Table,
) -> Result<Box<dyn Standin>, StandinError> {
    Ok(match stand_in {
        "core.motor-load" => Box::new(MotorLoad::new(instance, parse(stand_in, params)?)),
        // A board only hands on the supply; nothing to simulate.
        // A board hands on the supply, a panel and an I/O head pass messages: nothing to
        // simulate in them.
        "core.board" | "core.hmi" | "core.remote-io" => Box::new(super::Source::new(instance, &[])),
        "core.tank" => Box::new(Tank::new(instance, parse(stand_in, params)?)),
        "core.belt" => Box::new(Belt::new(instance, parse(stand_in, params)?)),
        "core.e-stop" => {
            let p: EStopParams = parse(stand_in, params)?;
            let mut e = EStopChain::new(instance, p.buttons.max(1));
            e.stop_category = p.stop_category;
            Box::new(e)
        }
        "core.plc" => {
            let p: PlcParams = parse(stand_in, params)?;
            Box::new(PlcStandin::new(instance, p.scan_s, p.rule))
        }
        other => return Err(StandinError::Unknown(other.to_string())),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::standin::signals::Dir;

    #[test]
    fn every_shipped_descriptor_parses_and_names_a_known_stand_in() {
        let all = core_descriptors();
        assert_eq!(all.len(), 9);
        for d in &all {
            assert_eq!(d.schema, 1);
            assert_eq!(d.module.kit, "core");
            let id = d.sim.stand_in.as_deref().expect("stand_in");
            assert!(STANDIN_IDS.contains(&id), "{id}");
            build_standin(id, "X", &d.sim.params).unwrap_or_else(|e| panic!("{}: {e}", d.id()));
        }
    }

    #[test]
    fn mapped_ports_exist_in_the_descriptor_with_the_same_direction() {
        for d in core_descriptors() {
            let id = d.sim.stand_in.clone().unwrap();
            let s = build_standin(&id, "X", &d.sim.params).unwrap();
            for m in s.port_map() {
                let p = d
                    .port(m.port)
                    .unwrap_or_else(|| panic!("{}: no port {}", d.id(), m.port));
                use crate::interface::Direction as D;
                // Telemetry-style mappings: a power port reports the load current (out).
                let is_power = p.kind() == crate::interface::PortKind::Power;
                let expect = if is_power { D::In } else { p.direction };
                assert_eq!(p.direction, expect, "{}.{}", d.id(), m.port);
                if !is_power {
                    let same =
                        matches!((p.direction, m.dir), (D::In, Dir::In) | (D::Out, Dir::Out));
                    assert!(same, "{}.{} direction", d.id(), m.port);
                }
            }
        }
    }

    #[test]
    fn a_pump_descriptor_builds_a_pump_that_delivers_its_flow() {
        let d = core_descriptor("core.pump").unwrap();
        let mut s = build_standin(d.sim.stand_in.as_deref().unwrap(), "P1", &d.sim.params).unwrap();
        let mut sig = crate::standin::Signals::new();
        sig.set_bool("P1.run_cmd", true);
        for _ in 0..300 {
            s.step(0.01, &mut sig);
        }
        assert!((sig.get("P1.flow_out") - 20.0).abs() < 1e-9);
        assert!(s.port_map().iter().any(|m| m.port == "discharge"));
    }

    #[test]
    fn unknown_stand_ins_and_bad_settings_are_refused_with_a_reason() {
        let none = toml::Table::new();
        assert_eq!(
            build_standin("core.nope", "X", &none).err(),
            Some(StandinError::Unknown("core.nope".into()))
        );
        let bad: toml::Table = toml::from_str("rated_kw = \"lots\"").unwrap();
        let e = build_standin("core.motor-load", "X", &bad).err().unwrap();
        assert!(matches!(e, StandinError::Params { .. }), "{e}");
    }

    #[test]
    fn plc_rules_come_from_the_settings() {
        let p: toml::Table = toml::from_str(
            r#"scan_s = 0.02
[[rule]]
kind = "pass"
input = "di0"
output = "do0"
"#,
        )
        .unwrap();
        let mut s = build_standin("core.plc", "C", &p).unwrap();
        let mut sig = crate::standin::Signals::new();
        sig.set_bool("C.di0", true);
        s.step(0.02, &mut sig);
        assert!(sig.get_bool("C.do0"));
    }

    #[test]
    fn every_core_descriptor_passes_the_matcher_self_test() {
        for d in core_descriptors() {
            let f = crate::matcher::self_test(&d);
            assert!(f.is_empty(), "{}: {f:?}", d.id());
        }
    }

    #[test]
    fn the_mini_site_links_are_accepted_by_the_matcher() {
        use crate::matcher::{Verdict, connect_ports};
        let spec = crate::standin::mini::mini_site_spec();
        let module_of = |instance: &str| {
            let m = &spec.instances.iter().find(|i| i.name == instance)?.module;
            core_descriptor(m)
        };
        let mut checked = 0;
        for l in &spec.links {
            let (fi, fp) = l.from.split_once('.').unwrap();
            let (ti, tp) = l.to.split_once('.').unwrap();
            // Operator and outside-world signals have no module; plc channels are generic.
            let (Some(a), Some(b)) = (module_of(fi), module_of(ti)) else {
                continue;
            };
            let (Some(pa), Some(pb)) = (a.port(fp), b.port(tp)) else {
                continue; // an unmapped measurement such as the tank draw
            };
            let r = connect_ports(&a, fp, &b, tp).unwrap();
            // Generic PLC channels pair with any role; everything else must pair exactly.
            assert!(
                r.verdict != Verdict::Mismatch,
                "{} -> {}: {:?} ({:?} -> {:?})",
                l.from,
                l.to,
                r.findings,
                pa.kind(),
                pb.kind()
            );
            checked += 1;
        }
        assert!(checked >= 4, "{checked}");
    }
}
