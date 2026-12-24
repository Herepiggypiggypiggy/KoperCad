//! What kind of wire a wire is (EMC class). The EMC check judges by it, and the router
//! sends a wire through the hinge loop that states its class.

use std::fmt;

use novo_core::{Endpoint, NetId, Netlist, PinRef, PotentialKind, Project, SymbolRole, Value};

fn key_parts(key: &str) -> (&str, &str) {
    let mut it = key.rsplit('/');
    let name = it.next().unwrap_or_default();
    (it.next().unwrap_or_default(), name)
}

fn text<'a>(properties: &'a novo_core::Properties, key: &str) -> Option<&'a str> {
    match properties.get(key) {
        Some(Value::Text(t)) => Some(t.as_str()),
        _ => None,
    }
}

/// What a wire does to its neighbours and what its neighbours do to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum EmcClass {
    /// Drive output to a motor: steep edges, the loudest wire in a cabinet.
    Motor,
    /// Mains and other power wiring.
    Power,
    /// 24 V supply and digital control and I/O.
    Control,
    /// Analog and sensor signals.
    Analog,
    /// Fieldbus and Ethernet.
    Fieldbus,
    /// Safety circuits.
    Safety,
    /// Protective earth and bonding: neither judged nor judging here.
    Earth,
}

impl EmcClass {
    pub const ALL: [EmcClass; 7] = [
        EmcClass::Motor,
        EmcClass::Power,
        EmcClass::Control,
        EmcClass::Analog,
        EmcClass::Fieldbus,
        EmcClass::Safety,
        EmcClass::Earth,
    ];

    /// The id stored in the `emc.class` property.
    pub fn id(self) -> &'static str {
        match self {
            EmcClass::Motor => "motor",
            EmcClass::Power => "power",
            EmcClass::Control => "control",
            EmcClass::Analog => "analog",
            EmcClass::Fieldbus => "fieldbus",
            EmcClass::Safety => "safety",
            EmcClass::Earth => "earth",
        }
    }

    pub fn parse(text: &str) -> Option<EmcClass> {
        let t = text.trim().to_ascii_lowercase();
        EmcClass::ALL.into_iter().find(|c| c.id() == t)
    }

    /// A short name for chips and messages.
    pub fn label(self) -> &'static str {
        match self {
            EmcClass::Motor => "Motor (drive output)",
            EmcClass::Power => "Power",
            EmcClass::Control => "Control and 24 V",
            EmcClass::Analog => "Analog and sensor",
            EmcClass::Fieldbus => "Fieldbus",
            EmcClass::Safety => "Safety",
            EmcClass::Earth => "Earth",
        }
    }

    /// How hard the class disturbs others, 0 to 1.
    pub fn aggression(self) -> f64 {
        match self {
            EmcClass::Motor => 1.0,
            EmcClass::Power => 0.7,
            EmcClass::Control => 0.2,
            EmcClass::Fieldbus => 0.1,
            EmcClass::Analog | EmcClass::Safety => 0.05,
            EmcClass::Earth => 0.0,
        }
    }

    /// How easily the class is disturbed, 0 to 1.
    pub fn sensitivity(self) -> f64 {
        match self {
            EmcClass::Analog => 1.0,
            EmcClass::Fieldbus => 0.9,
            EmcClass::Safety => 0.8,
            EmcClass::Control => 0.4,
            EmcClass::Motor | EmcClass::Power => 0.1,
            EmcClass::Earth => 0.0,
        }
    }

    /// Whether the class is a noise source for the others.
    pub fn is_aggressor(self) -> bool {
        matches!(self, EmcClass::Motor | EmcClass::Power)
    }
}

impl fmt::Display for EmcClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// How a net was classed.
#[derive(Debug, Clone)]
pub struct NetClass {
    pub class: EmcClass,
    /// Nothing on the net says what it is: control was assumed.
    pub guessed: bool,
    pub why: String,
    /// The drive whose motor output the net is on.
    pub drive: Option<u64>,
}

fn is_drive_output(pin: &str) -> bool {
    matches!(
        pin.to_ascii_uppercase().as_str(),
        "U" | "V" | "W" | "U2" | "V2" | "W2" | "T1" | "T2" | "T3" | "2T1" | "4T2" | "6T3" | "MOTOR"
    )
}

/// The class of a net, from the devices on it and its potentials.
pub fn classify_net(project: &Project, netlist: &Netlist, net: NetId) -> NetClass {
    let n = netlist.net(net);
    let mut motor_drive: Option<u64> = None;
    let mut safety = false;
    let mut fieldbus = false;
    let mut analog = false;
    let mut power_device = false;
    for e in &n.endpoints {
        let Endpoint::Pin { symbol, pin } = e else {
            continue;
        };
        let Some(sym) = project.symbol(*symbol) else {
            continue;
        };
        let (group, name) = key_parts(&sym.symbol.0);
        let pname = sym
            .pins
            .get(usize::from(*pin))
            .map(|p| p.name.as_str())
            .unwrap_or("");
        match group {
            "drives" if name == "frequency_converter" && is_drive_output(pname) => {
                motor_drive = crate::model::device_of_pin(project, PinRef::new(*symbol, *pin))
                    .map(|d| d.raw())
                    .or(Some(0));
            }
            "safety" => safety = true,
            "operators" if name.starts_with("emergency_stop") || name.starts_with("pullcord") => {
                safety = true
            }
            "network" => fieldbus = true,
            "plc" if name.starts_with("analog") => analog = true,
            "sensors" if matches!(name, "pt100" | "transmitter" | "encoder") => analog = true,
            "motors" => power_device = true,
            "passive" if name.starts_with("heater") => power_device = true,
            "contactors"
                if matches!(
                    pname,
                    "1" | "2" | "3" | "4" | "5" | "6" | "L1" | "L2" | "L3" | "T1" | "T2" | "T3"
                ) =>
            {
                power_device = true
            }
            _ => {}
        }
        if let SymbolRole::Device { device, .. } = &sym.role
            && let Some(d) = project.device(*device)
            && let Some(sig) = text(&d.properties, "signal").or_else(|| {
                d.parts
                    .iter()
                    .filter_map(|p| project.part(*p))
                    .find_map(|p| text(&p.properties, "signal"))
            })
            && sig.eq_ignore_ascii_case("analog")
        {
            analog = true;
        }
    }
    let mk = |class, guessed, why: &str| NetClass {
        class,
        guessed,
        why: why.to_owned(),
        drive: None,
    };
    if let Some(d) = motor_drive {
        return NetClass {
            drive: (d != 0).then_some(d),
            ..mk(EmcClass::Motor, false, "on a drive's motor output")
        };
    }
    if safety {
        return mk(EmcClass::Safety, false, "on a safety device");
    }
    if fieldbus {
        return mk(EmcClass::Fieldbus, false, "on a network port");
    }
    if analog {
        return mk(EmcClass::Analog, false, "on an analog channel or sensor");
    }
    let mut max_v: Option<f64> = None;
    let mut kinds: Vec<PotentialKind> = Vec::new();
    for pid in &n.potentials {
        if let Some(p) = project.get::<novo_core::Potential>(*pid) {
            kinds.push(p.kind);
            if let Some(v) = p.voltage {
                max_v = Some(max_v.map_or(v, |m: f64| m.max(v)));
            }
        }
    }
    if !kinds.is_empty() && kinds.iter().all(|k| *k == PotentialKind::ProtectiveEarth) {
        return mk(EmcClass::Earth, false, "protective earth");
    }
    if let Some(v) = max_v {
        return if v >= 50.0 {
            mk(EmcClass::Power, false, "a potential of 50 V or more")
        } else {
            mk(EmcClass::Control, false, "a potential under 50 V")
        };
    }
    if kinds.iter().any(|k| {
        matches!(
            k,
            PotentialKind::Line | PotentialKind::Pen | PotentialKind::Neutral
        )
    }) {
        return mk(EmcClass::Power, false, "a mains potential");
    }
    if power_device {
        return mk(
            EmcClass::Power,
            false,
            "on a motor, heater or contactor power pole",
        );
    }
    mk(
        EmcClass::Control,
        true,
        "no voltage and no power device on it: assumed control",
    )
}

/// The class of a wire: what the user stated on the wire or its cable (`emc.class`), else
/// what its net says.
pub fn wire_class(project: &Project, netlist: &Netlist, wire: &novo_core::Wire) -> EmcClass {
    let cable = project
        .cable_of_wire(wire.id)
        .and_then(|c| project.cable(c));
    text(&wire.properties, "emc.class")
        .or_else(|| cable.and_then(|c| text(&c.properties, "emc.class")))
        .and_then(EmcClass::parse)
        .or_else(|| {
            netlist
                .net_of_wire(wire)
                .map(|n| classify_net(project, netlist, n).class)
        })
        .unwrap_or(EmcClass::Control)
}
