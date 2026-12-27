//! Reads a project into an [`Input`], runs the engine, applies fixes.
//!
//! Facts the drawing cannot hold yet live in `Properties` (decision of the
//! EMC plan: properties first, typed fields later):
//!
//! | Key | On | Meaning |
//! | --- | --- | --- |
//! | `emc.check` | project | the EMC rules run with the design checks |
//! | `emc.class` | wire, cable | `motor`, `power`, `control`, `analog`, `fieldbus`, `safety`, `earth` |
//! | `emc.shield_a`, `emc.shield_b` | cable | shield end: `360`, `pigtail:<mm>`, `open` |
//! | `emc.twisted` | cable | the cores are twisted pairs |
//! | `emc.cable_pf_per_m` | cable | capacitance core to shield in pF per metre, from the maker's data sheet (EMC-21); the cable's own length is the cable length (`length_m`) |
//! | `emc.leaves` | wire | the wire leaves the cabinet |
//! | `emc.role` | device | `drive`, `filter`, `sensitive`, `noisy` |
//! | `emc.filter` | device, part | `built-in` or `external`: a drive's mains filter |
//! | `emc.filter_for` | filter device | tag of the drive it serves |
//! | `emc.bonded` | device | case bonded to the plate (false is flagged) |
//! | `emc.finish` | enclosure | `galvanised`, `bare`, `painted` |
//! | `emc.divider` | duct | a metal divider between classes |
//! | `emc.<limit>` | project | thresholds of [`Params`] (`emc.min_parallel_mm` ...) |
//! | `emc.current_a` | wire, cable | RMS current in amperes for the magnetic field estimate (else the rated current of a device at an end) |
//! | `emc.phase_deg` | wire | phase of that current in degrees (else read from the pin: U, V, W / L1, L2, L3, or the core order of a cable) |
//! | `emc.rating_ignored` | device | its rated current is an estimate and is not read as a wire current |
//! | `emc.field_hz`, `emc.field_slice_mm`, `emc.field_limit_ut`, `emc.induced_limit_mv`, `emc.twist_factor` | project | settings of [`FieldParams`]; `emc.plate_image` (`true` or `false`) says whether the plate counts as a conducting plane |

use std::collections::{BTreeMap, HashMap};

use novo_core::{
    CabinetPlacement, Cable, CableCore, Device, DeviceKind, DeviceTag, NetId, Netlist, PinRef,
    PotentialKind, Project, Properties, Rail, RailKind, Result, Structure, SymbolRole, Tx, Value,
};

use crate::class::{EmcClass, Shield, Termination};
use crate::field::{Current, FieldParams, FieldSetup};
use crate::input::{
    CableData, Device as EmcDevice, Duct, FilterState, Finish, HingeLoop, Input, Origin, Params,
    Plate, Role, Run,
};
use crate::report::{Fix, Report, Subject};
use novo_routing::wire_class::{NetClass, classify_net};

/// A device carrying this property has a rated current that the field model must not read as the
/// current in its wires: it is an estimate made for another calculation.
pub const NOT_A_WIRE_CURRENT: &str = "emc.rating_ignored";

/// Project property that turns the EMC rules on.
pub const CHECK_KEY: &str = "emc.check";

fn as_f64(v: &Value) -> Option<f64> {
    match v {
        Value::Int(i) => Some(*i as f64),
        Value::Float(f) => Some(*f),
        Value::Text(t) => t.trim().replace(',', ".").parse().ok(),
        Value::Bool(_) => None,
    }
}

fn as_bool(v: &Value) -> Option<bool> {
    match v {
        Value::Bool(b) => Some(*b),
        Value::Int(i) => Some(*i != 0),
        Value::Text(t) => match t.trim().to_ascii_lowercase().as_str() {
            "true" | "yes" | "1" | "ja" => Some(true),
            "false" | "no" | "0" | "nee" => Some(false),
            _ => None,
        },
        Value::Float(_) => None,
    }
}

fn text<'a>(props: &'a Properties, key: &str) -> Option<&'a str> {
    match props.get(key)? {
        Value::Text(t) => Some(t.trim()),
        _ => None,
    }
}

/// Whether the project asked for the EMC rules.
pub fn is_enabled(project: &Project) -> bool {
    project
        .info()
        .properties
        .get(CHECK_KEY)
        .and_then(as_bool)
        .unwrap_or(false)
}

/// Turns the EMC rules on or off (one undo step with the caller's transaction).
pub fn set_enabled(tx: &mut Tx<'_>, on: bool) -> Result<()> {
    tx.set_info(|info| {
        if on {
            info.properties
                .insert(CHECK_KEY.to_owned(), Value::Bool(true));
        } else {
            info.properties.remove(CHECK_KEY);
        }
    })
}

/// The thresholds, with the project's overrides.
pub fn params_of(project: &Project) -> Params {
    let props = &project.info().properties;
    let num = |name: &str, default: f64| {
        props
            .get(&format!("emc.{name}"))
            .and_then(as_f64)
            .filter(|v| v.is_finite() && *v > 0.0)
            .unwrap_or(default)
    };
    let d = Params::default();
    let mut user_set: Vec<&'static str> = Vec::new();
    for name in [
        "min_parallel_mm",
        "max_loop_cm2",
        "filter_max_mm",
        "sensitive_min_mm",
        "pigtail_max_mm",
        "frequency_hz",
        "didt_a_per_us",
        "wire_height_mm",
    ] {
        if props
            .get(&format!("emc.{name}"))
            .and_then(as_f64)
            .is_some_and(|v| v.is_finite() && v > 0.0)
        {
            user_set.push(name);
        }
    }
    let mut distance_override = Vec::new();
    for a in EmcClass::ALL {
        for b in EmcClass::ALL {
            let key = format!("emc.distance.{}.{}_mm", a.id(), b.id());
            if let Some(v) = props.get(&key).and_then(as_f64).filter(|v| *v >= 0.0) {
                distance_override.push((a, b, v));
            }
        }
    }
    Params {
        min_parallel_mm: num("min_parallel_mm", d.min_parallel_mm),
        max_loop_cm2: num("max_loop_cm2", d.max_loop_cm2),
        filter_max_mm: num("filter_max_mm", d.filter_max_mm),
        sensitive_min_mm: num("sensitive_min_mm", d.sensitive_min_mm),
        pigtail_max_mm: num("pigtail_max_mm", d.pigtail_max_mm),
        frequency_hz: num("frequency_hz", d.frequency_hz),
        didt_a_per_us: num("didt_a_per_us", d.didt_a_per_us),
        wire_height_mm: num("wire_height_mm", d.wire_height_mm),
        distance_override,
        user_set,
    }
}

/// The settings of the magnetic field estimate, with the project's overrides.
pub fn field_params_of(project: &Project) -> FieldParams {
    let props = &project.info().properties;
    let d = FieldParams::default();
    let num = |name: &'static str, default: f64, user: &mut Vec<&'static str>| match props
        .get(&format!("emc.{name}"))
        .and_then(as_f64)
        .filter(|v| v.is_finite() && *v > 0.0)
    {
        Some(v) => {
            user.push(name);
            v
        }
        None => default,
    };
    let mut user_set = Vec::new();
    let plate_image = props.get("emc.plate_image").and_then(as_bool);
    if plate_image.is_some() {
        user_set.push("plate_image");
    }
    FieldParams {
        hz: num("field_hz", d.hz, &mut user_set),
        slice_mm: num("field_slice_mm", d.slice_mm, &mut user_set),
        limit_ut: num("field_limit_ut", d.limit_ut, &mut user_set),
        induced_limit_mv: num("induced_limit_mv", d.induced_limit_mv, &mut user_set),
        twist_factor: num("twist_factor", d.twist_factor, &mut user_set).min(1.0),
        plate_image,
        user_set,
    }
}

/// The phase in degrees a pin name says, for the three phases of a drive
/// output, a contactor pole or a mains terminal.
fn phase_of_pin(name: &str) -> Option<f64> {
    let n: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_uppercase();
    match n.as_str() {
        "U" | "U1" | "U2" | "L1" | "T1" | "1" | "2" | "1L1" | "2T1" => Some(0.0),
        "V" | "V1" | "V2" | "L2" | "T2" | "3" | "4" | "3L2" | "4T2" => Some(-120.0),
        "W" | "W1" | "W2" | "L3" | "T3" | "5" | "6" | "5L3" | "6T3" => Some(120.0),
        _ => None,
    }
}

/// The currents the magnetic field estimate uses: the user's `emc.current_a`
/// on a wire or its cable, else, for motor and power wires, the smaller
/// rated current of the devices at the two ends. Phases come from
/// `emc.phase_deg`, the pin names, a DC potential or the core order of a
/// cable; a wire with none of these is taken alone (worst case).
pub fn currents_of(project: &Project, netlist: &Netlist, input: &Input) -> Vec<Current> {
    let mut out: Vec<Current> = Vec::new();
    let mut cables: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
    for run in &input.runs {
        let Some(w) = project.wire(novo_core::WireId::from(run.id)) else {
            continue;
        };
        let cable = run
            .cable
            .and_then(|c| project.cable(novo_core::CableId::from(c)));
        let declared = w
            .properties
            .get("emc.current_a")
            .or_else(|| cable.and_then(|c| c.properties.get("emc.current_a")))
            .and_then(as_f64)
            .filter(|v| v.is_finite() && *v >= 0.0);
        let (amps, source, is_declared) = match declared {
            Some(a) => (a, "stated on the wire (emc.current_a)".to_owned(), true),
            None if matches!(run.class, EmcClass::Motor | EmcClass::Power) => {
                let ends: Vec<(f64, String)> = [run.from, run.to]
                    .into_iter()
                    .flatten()
                    .filter_map(|d| {
                        let id = novo_core::DeviceId::from(d);
                        let device = project.device(id)?;
                        if device.properties.contains_key(NOT_A_WIRE_CURRENT) {
                            return None;
                        }
                        let a = project.rated_current_a(id).filter(|a| *a > 0.0)?;
                        Some((a, device.tag.to_string()))
                    })
                    .collect();
                let Some((a, tag)) = ends.into_iter().min_by(|x, y| x.0.total_cmp(&y.0)) else {
                    continue;
                };
                (
                    a,
                    format!("rated current of {tag} (planning value: the smaller rated current)"),
                    false,
                )
            }
            None => continue,
        };
        let phase = w
            .properties
            .get("emc.phase_deg")
            .and_then(as_f64)
            .filter(|v| v.is_finite())
            .map(|p| (p, "stated on the wire (emc.phase_deg)"))
            .or_else(|| {
                [w.from.as_pin(), w.to.as_pin()]
                    .into_iter()
                    .flatten()
                    .find_map(|p| phase_of_pin(&pin_name(project, p)))
                    .map(|p| (p, "from the pin names"))
            })
            .or_else(|| {
                let n = run.net?;
                let potentials = &netlist.net(NetId(n)).potentials;
                potentials.iter().find_map(|pid| {
                    match project.get::<novo_core::Potential>(*pid)?.kind {
                        PotentialKind::DcPositive => Some((0.0, "DC positive")),
                        PotentialKind::DcNegative => Some((180.0, "DC negative: the return")),
                        _ => None,
                    }
                })
            });
        let idx = out.len();
        if let Some(c) = run.cable {
            cables.entry(c).or_default().push(idx);
        }
        out.push(Current {
            run: run.id,
            amps,
            phase_deg: phase.map_or(0.0, |p| p.0),
            source: match phase {
                Some((_, how)) => format!("{source}; phase {how}"),
                None => format!("{source}; phase not known, taken as a lone conductor"),
            },
            declared: is_declared,
            phase_known: phase.is_some(),
        });
    }
    // Cores of one cable with no phase of their own: go and return, or a
    // balanced three-phase set, in the order of the wires.
    for members in cables.values() {
        let open: Vec<usize> = members
            .iter()
            .copied()
            .filter(|i| !out[*i].phase_known)
            .collect();
        let set: &[f64] = match open.len() {
            2 => &[0.0, 180.0],
            3 => &[0.0, -120.0, 120.0],
            _ => continue,
        };
        for (i, ph) in open.iter().zip(set) {
            out[*i].phase_deg = *ph;
            out[*i].phase_known = true;
            out[*i].source = format!(
                "{}; phase assumed from the core order of the cable ({} cores)",
                out[*i].source.split("; phase").next().unwrap_or_default(),
                set.len()
            );
        }
    }
    out
}

/// Currents and settings of the magnetic field estimate for a project.
pub fn field_setup_of(project: &Project, netlist: &Netlist, input: &Input) -> FieldSetup {
    FieldSetup {
        currents: currents_of(project, netlist, input),
        params: field_params_of(project),
    }
}

/// The last two parts of a symbol library key: `("drives", "frequency_converter")`.
fn key_parts(key: &str) -> (&str, &str) {
    let mut it = key.rsplit('/');
    let name = it.next().unwrap_or_default();
    (it.next().unwrap_or_default(), name)
}

fn pin_name(project: &Project, pin: PinRef) -> String {
    project
        .symbol(pin.symbol)
        .and_then(|s| s.pins.get(usize::from(pin.pin)))
        .map(|p| p.name.clone())
        .unwrap_or_default()
}

fn pin_label(project: &Project, pin: PinRef) -> String {
    let device = novo_routing::model::device_of_pin(project, pin)
        .and_then(|d| project.device(d))
        .map(|d| d.tag.to_string())
        .unwrap_or_default();
    format!("{device}:{}", pin_name(project, pin))
}

fn device_prop<'a>(project: &'a Project, device: &'a Device, key: &str) -> Option<&'a Value> {
    device.properties.get(key).or_else(|| {
        device
            .parts
            .iter()
            .filter_map(|p| project.part(*p))
            .find_map(|p| p.properties.get(key))
    })
}

fn shield_end(cable: &Cable, key: &str) -> Termination {
    match text(&cable.properties, key) {
        Some(t) => {
            let t = t.to_ascii_lowercase();
            if matches!(t.as_str(), "360" | "full" | "all-round") {
                Termination::Full360
            } else if matches!(t.as_str(), "open" | "none") {
                Termination::Open
            } else if let Some(mm) = t
                .strip_prefix("pigtail:")
                .and_then(|n| n.trim().parse().ok())
            {
                Termination::Pigtail(mm)
            } else if t == "pigtail" {
                Termination::Pigtail(100.0)
            } else {
                Termination::Unknown
            }
        }
        None => Termination::Unknown,
    }
}

/// The chosen enclosure's shell; `None` when the structure has no record.
fn shell_of(s: &Structure) -> Option<crate::input::Shell> {
    let spec = novo_layout::spec::EnclosureSpec::read(&s.properties);
    if spec.is_empty() {
        return None;
    }
    let inside = spec
        .interior()
        .map(|i| ((i.width, i.height, i.depth), i.weakest.words()))
        .map_err(|m| m.to_string());
    Some(crate::input::Shell {
        article: spec.article.clone(),
        source: inside.as_ref().map_or("", |(_, w)| w),
        notice: spec.notice(),
        inside: inside.map(|(d, _)| d),
    })
}

fn finish_of(s: &Structure) -> Option<Finish> {
    match text(&s.properties, "emc.finish")?
        .to_ascii_lowercase()
        .as_str()
    {
        "painted" | "lacquered" | "powder" | "powder-coated" => Some(Finish::Painted),
        "galvanised" | "galvanized" | "bare" | "zinc" | "stainless" | "conductive" => {
            Some(Finish::Conductive)
        }
        _ => None,
    }
}

fn role_of(project: &Project, device: &Device) -> Role {
    if let Some(r) = text(&device.properties, "emc.role") {
        return match r.to_ascii_lowercase().as_str() {
            "drive" => Role::Drive,
            "filter" => Role::Filter,
            "sensitive" => Role::Sensitive,
            "noisy" => Role::Noisy,
            _ => Role::Other,
        };
    }
    if device.kind == DeviceKind::Plc {
        return Role::Sensitive;
    }
    for s in project.symbols() {
        let SymbolRole::Device { device: d, .. } = &s.role else {
            continue;
        };
        if *d != device.id {
            continue;
        }
        match key_parts(&s.symbol.0) {
            ("drives", "frequency_converter") => return Role::Drive,
            ("transformers", "emc_filter") => return Role::Filter,
            ("plc", name) if name.starts_with("analog") || name == "cpu" => return Role::Sensitive,
            ("supplies", _) => return Role::Noisy,
            _ => {}
        }
    }
    Role::Other
}

/// Builds the engine's input from the project.
pub fn input_of(project: &Project, netlist: &Netlist) -> Input {
    let params = params_of(project);
    let placements: HashMap<_, _> = project
        .all::<CabinetPlacement>()
        .map(|p| (p.device, p))
        .collect();
    let started = !placements.is_empty();

    // Plates and ducts.
    let mut plates = Vec::new();
    let mut ducts: Vec<Duct> = Vec::new();
    let mut tag_of: HashMap<u64, DeviceTag> = HashMap::new();
    for s in project.structures().filter(|s| s.enclosure) {
        tag_of.insert(s.id.raw(), s.tag.clone());
        plates.push(Plate {
            id: s.id.raw(),
            tag: s.tag.to_string(),
            finish: finish_of(s),
            door_bonded: s.properties.get("emc.door_bonded").and_then(as_bool),
            shell: shell_of(s),
        });
    }
    if started {
        let dividers: HashMap<u64, bool> = project
            .all::<Rail>()
            .filter(|r| r.kind == RailKind::Duct)
            .map(|r| {
                (
                    r.id.raw(),
                    r.properties
                        .get("emc.divider")
                        .and_then(as_bool)
                        .unwrap_or(false),
                )
            })
            .collect();
        for p in &plates {
            let structure = novo_core::StructureId::from(p.id);
            for d in novo_routing::model::ducts(project, structure) {
                ducts.push(Duct {
                    id: d.id,
                    a: (d.a.x, d.a.y),
                    b: (d.b.x, d.b.y),
                    width_mm: d.width,
                    divider: dividers.get(&d.id).copied().unwrap_or(false),
                });
            }
        }
    }
    let routed = started.then(|| novo_routing::model::route_project(project));

    // Devices on the door, and on other surfaces: their positions are in
    // that surface's millimetres, not the plate's.
    let mut on_door: std::collections::HashSet<u64> = std::collections::HashSet::new();
    let mut off_plate: std::collections::HashSet<u64> = std::collections::HashSet::new();
    for p in &plates {
        if let Some(layout) = novo_layout::model::load(project, novo_core::StructureId::from(p.id))
        {
            on_door.extend(layout.door_devices.iter().map(|d| d.id));
            off_plate.extend(layout.off_plate.keys().copied());
        }
    }

    // The pins that carry a wire, by device: a filter counts only when it is
    // drawn and wired (a line side and a load side).
    let mut wired_pins: HashMap<u64, std::collections::HashSet<PinRef>> = HashMap::new();
    for w in project.wires() {
        for pin in [w.from.as_pin(), w.to.as_pin()].into_iter().flatten() {
            if let Some(dev) = novo_routing::model::device_of_pin(project, pin) {
                wired_pins.entry(dev.raw()).or_default().insert(pin);
            }
        }
    }

    // Devices that matter for EMC.
    let mut devices = Vec::new();
    for d in project.devices() {
        let role = role_of(project, d);
        let door = on_door.contains(&d.id.raw());
        if role == Role::Other && !door {
            continue;
        }
        let place = placements.get(&d.id);
        let rect = place
            .filter(|_| !off_plate.contains(&d.id.raw()))
            .map(|pl| {
                let size = novo_layout::model::device_size(project, d);
                let (w, h) = if pl.rotated {
                    (size.height, size.width)
                } else {
                    (size.width, size.height)
                };
                (pl.x, pl.y, w, h)
            });
        let filter = match device_prop(project, d, "emc.filter") {
            Some(Value::Text(t)) => {
                let t = t.trim().to_ascii_lowercase();
                if matches!(
                    t.as_str(),
                    "built-in" | "builtin" | "internal" | "c1" | "c2"
                ) {
                    FilterState::Built
                } else if matches!(t.as_str(), "external" | "fitted" | "yes" | "true") {
                    FilterState::Declared
                } else {
                    FilterState::Unknown
                }
            }
            Some(Value::Bool(true)) => FilterState::Built,
            _ => FilterState::Unknown,
        };
        devices.push(EmcDevice {
            id: d.id.raw(),
            tag: d.tag.to_string(),
            role,
            plate: place.map(|pl| pl.structure.raw()),
            rect,
            filter,
            filter_for: text(&d.properties, "emc.filter_for").map(str::to_owned),
            wired: wired_pins.get(&d.id.raw()).is_some_and(|p| p.len() >= 2),
            bonded: d.properties.get("emc.bonded").and_then(as_bool),
            height_mm: novo_layout::model::device_depth(project, d).filter(|h| *h > 0.0),
            on_door: door,
        });
    }

    // Runs.
    let mut net_class: HashMap<NetId, NetClass> = HashMap::new();
    let mut runs = Vec::new();
    for w in project.wires() {
        let net = netlist.net_of_wire(w);
        let pins = (w.from.as_pin(), w.to.as_pin());
        let name = match (&w.number, pins) {
            (Some(n), _) if !n.is_empty() => n.clone(),
            (_, (Some(a), Some(b))) => {
                format!("{} to {}", pin_label(project, a), pin_label(project, b))
            }
            (_, (Some(p), None)) | (_, (None, Some(p))) => pin_label(project, p),
            _ => format!("wire {}", w.id.raw()),
        };
        let cable_id = project.cable_of_wire(w.id);
        let cable = cable_id.and_then(|c| project.cable(c));
        let declared = text(&w.properties, "emc.class")
            .or_else(|| cable.and_then(|c| text(&c.properties, "emc.class")))
            .and_then(EmcClass::parse);
        let nc = net
            .map(|n| {
                net_class
                    .entry(n)
                    .or_insert_with(|| classify_net(project, netlist, n))
                    .clone()
            })
            .unwrap_or(NetClass {
                class: EmcClass::Control,
                guessed: true,
                why: "open at both ends: assumed control".to_owned(),
                drive: None,
            });
        let (class, origin, why) = match declared {
            Some(c) => (c, Origin::Declared, "set by the user".to_owned()),
            None => {
                let origin = if nc.guessed {
                    Origin::Guessed
                } else {
                    Origin::Derived
                };
                (nc.class, origin, nc.why.clone())
            }
        };
        let shield = cable
            .filter(|c| c.cores.iter().any(|k| k.shield))
            .map(|c| Shield {
                a: shield_end(c, "emc.shield_a"),
                b: shield_end(c, "emc.shield_b"),
            });
        let device_of =
            |p: Option<PinRef>| p.and_then(|p| novo_routing::model::device_of_pin(project, p));
        let (da, db) = (device_of(pins.0), device_of(pins.1));
        let plate = [da, db]
            .into_iter()
            .flatten()
            .find_map(|d| placements.get(&d))
            .map(|pl| pl.structure);
        let route = routed.as_ref().and_then(|r| r.routes.get(&w.id.raw()));
        let diameter = novo_routing::model::wire_diameter_mm(
            novo_routing::model::wire_section_mm2(project, w),
        )
        .unwrap_or(novo_routing::DEFAULT_WIRE_DIAMETER_MM);
        let leaves = w
            .properties
            .get("emc.leaves")
            .and_then(as_bool)
            .unwrap_or_else(|| {
                let Some(pl) = plate.and_then(|s| tag_of.get(&s.raw())) else {
                    return false;
                };
                [da, db]
                    .into_iter()
                    .flatten()
                    .filter_map(|d| project.device(d))
                    .any(|d| {
                        !d.tag.location.is_empty()
                            && !pl.location.is_empty()
                            && d.tag.location != pl.location
                    })
            });
        runs.push(Run {
            id: w.id.raw(),
            name,
            class,
            origin,
            class_reason: why,
            cable: cable_id.map(|c| c.raw()),
            shield,
            twisted: cable
                .and_then(|c| c.properties.get("emc.twisted"))
                .and_then(as_bool)
                .unwrap_or(false),
            net: net.map(|n| n.0),
            from: da.map(|d| d.raw()),
            to: db.map(|d| d.raw()),
            plate: plate.map(|s| s.raw()),
            path: route
                .map(|r| r.points.iter().map(|p| (p.x, p.y)).collect())
                .unwrap_or_default(),
            ducts: route.map(|r| r.ducts.clone()).unwrap_or_default(),
            diameter_mm: diameter,
            drive: nc
                .drive
                .filter(|_| declared.is_none() || class == EmcClass::Motor),
            leaves_cabinet: leaves,
        });
    }
    let mut cables: Vec<CableData> = Vec::new();
    for r in &runs {
        let Some(id) = r.cable else { continue };
        if cables.iter().any(|c| c.id == id) {
            continue;
        }
        let Some(c) = project.cables().find(|c| c.id.raw() == id) else {
            continue;
        };
        cables.push(CableData {
            id,
            tag: c.tag.to_string(),
            length_m: c.length_m.filter(|l| l.is_finite() && *l > 0.0),
            core_shield_pf_per_m: c
                .properties
                .get("emc.cable_pf_per_m")
                .and_then(as_f64)
                .filter(|v| v.is_finite() && *v > 0.0),
        });
    }
    let mut loops: Vec<HingeLoop> = Vec::new();
    for plate in &plates {
        let id = novo_core::StructureId::from(plate.id);
        let Some(layout) = novo_layout::model::load(project, id) else {
            continue;
        };
        for o in &layout.openings {
            let Some(exit) = o
                .exit
                .as_ref()
                .filter(|e| o.surface == novo_layout::surfaces::MAIN_PLATE && e.surface == "door")
            else {
                continue;
            };
            let wires = routed.as_ref().map(|r| {
                r.surface_legs
                    .iter()
                    .filter(|(wire, leg)| {
                        leg.opening.as_deref() == Some(o.name.as_str())
                            && runs
                                .iter()
                                .any(|x| x.id == **wire && x.plate == Some(plate.id))
                    })
                    .map(|(wire, _)| *wire)
                    .collect()
            });
            loops.push(HingeLoop {
                plate: plate.id,
                name: o.name.clone(),
                at_plate: (o.x, o.y),
                at_door: (exit.x, exit.y),
                dia_mm: match o.shape {
                    novo_layout::openings::OpeningShape::Round { dia } => dia,
                    novo_layout::openings::OpeningShape::Rect { w, h } => w.max(h),
                },
                wires: wires.unwrap_or_default(),
            });
        }
    }

    Input {
        runs,
        ducts,
        devices,
        plates,
        cables,
        params,
        loops,
    }
}

/// Runs the engine on a project.
pub fn analyse_project(project: &Project) -> Report {
    analyse_with(project, &project.netlist())
}

/// Runs the engine with a netlist that is current for the project.
pub fn analyse_with(project: &Project, netlist: &Netlist) -> Report {
    let input = input_of(project, netlist);
    let field = field_setup_of(project, netlist, &input);
    crate::analyse_with_field(&input, Some(&field))
}

/// The picture of a project: classes, ribbons, loop sheets, zones and
/// hotspots, ready to draw.
pub fn picture_of(project: &Project) -> crate::Picture {
    let netlist = project.netlist();
    let input = input_of(project, &netlist);
    let field = field_setup_of(project, &netlist, &input);
    let report = crate::analyse_with_field(&input, Some(&field));
    crate::picture(&input, &report)
}

/// The classes of all runs, for a legend or a view.
pub fn class_counts(input: &Input) -> BTreeMap<EmcClass, usize> {
    let mut m = BTreeMap::new();
    for r in &input.runs {
        *m.entry(r.class).or_default() += 1;
    }
    m
}

/// Applies a fix as one command in the caller's transaction. Returns a
/// sentence saying what was done. Fixes that are done by hand return an error.
pub fn apply(tx: &mut Tx<'_>, fix: &Fix) -> Result<String> {
    use novo_core::ModelError;
    match fix {
        Fix::DeclareClass { wire, class } => {
            let id = novo_core::WireId::from(*wire);
            tx.set_property(id, "emc.class", Some(Value::Text(class.id().to_owned())))?;
            Ok(format!("Wire marked as {}", class.label()))
        }
        Fix::AddShield { cable } => {
            let id = novo_core::CableId::from(*cable);
            let before = tx
                .project()
                .get::<Cable>(id)
                .ok_or(ModelError::NotFound(id.into()))?
                .clone();
            tx.update::<Cable>(id, |c| {
                if !c.cores.iter().any(|k| k.shield) {
                    let mut core = CableCore::new("SH");
                    core.shield = true;
                    c.cores.push(core);
                }
            })?;
            // One complete fix: a shield end the project has not stated is
            // stated as all round, so the next check has nothing left to ask.
            // An end already stated (a pigtail, open) is left as it is.
            let mut stated = 0;
            for key in ["emc.shield_a", "emc.shield_b"] {
                if matches!(shield_end(&before, key), Termination::Unknown) {
                    tx.set_property(id, key, Some(Value::Text("360".to_owned())))?;
                    stated += 1;
                }
            }
            Ok(match stated {
                0 => "Shield core added to the cable; its shield ends were already stated".to_owned(),
                _ => "Shield core added and the unstated shield ends set to all round (a requirement for the build: bond the shield all round at the gland or a shield bar at each end)".to_owned(),
            })
        }
        Fix::Terminate360 { cable } => {
            let id = novo_core::CableId::from(*cable);
            for key in ["emc.shield_a", "emc.shield_b"] {
                tx.set_property(id, key, Some(Value::Text("360".to_owned())))?;
            }
            Ok("Both shield ends set to all round (a requirement for the build)".to_owned())
        }
        Fix::AddFilter { drive } => {
            let drive_id = novo_core::DeviceId::from(*drive);
            let d = tx
                .project()
                .device(drive_id)
                .ok_or(ModelError::NotFound(drive_id.into()))?
                .clone();
            let n = tx.project().next_tag_number(&d.tag, "Z");
            let tag = DeviceTag {
                function: d.tag.function.clone(),
                location: d.tag.location.clone(),
                product: vec![format!("Z{n}")],
            };
            let filter = tx.add_device(tag.clone(), format!("EMC filter for {}", d.tag))?;
            tx.set_property(filter, "emc.role", Some(Value::Text("filter".to_owned())))?;
            tx.set_property(
                filter,
                "emc.filter_for",
                Some(Value::Text(d.tag.to_string())),
            )?;
            Ok(format!(
                "Filter {tag} added to the device list for {}. It is not drawn yet and filters nothing: draw it on a page, wire it in series between the supply and the drive, and place it next to the drive. The finding stays until it is wired.",
                d.tag
            ))
        }
        Fix::BarePlate { plate } => {
            let id = novo_core::StructureId::from(*plate);
            tx.set_property(id, "emc.finish", Some(Value::Text("bare".to_owned())))?;
            Ok("Plate finish stated as bare: scrape the mounting area bare or use a galvanised plate (a requirement for the build)".to_owned())
        }
        Fix::AddHingeLoop { plate, class } => add_hinge_loop(tx, *plate, *class),
        Fix::BondDoor { plate } => {
            let id = novo_core::StructureId::from(*plate);
            tx.set_property(id, "emc.door_bonded", Some(Value::Bool(true)))?;
            Ok("Door stated as bonded to the frame: fit a short strap (flat braid, as short as the hinge allows) between door and frame, a requirement for the build".to_owned())
        }
        Fix::BondDevice { device } => {
            let id = novo_core::DeviceId::from(*device);
            tx.set_property(id, "emc.bonded", Some(Value::Bool(true)))?;
            Ok("Device stated as bonded to the plate: fit the strap or make metal contact (a requirement for the build)".to_owned())
        }
        Fix::AvoidDuct { wire, duct } => {
            let id = novo_core::WireId::from(*wire);
            let w = tx
                .project()
                .get::<novo_core::Wire>(id)
                .ok_or(ModelError::NotFound(id.into()))?
                .clone();
            let mut ducts = novo_routing::model::avoided_ducts(&w.properties);
            if !ducts.contains(duct) {
                ducts.push(*duct);
            }
            let list: Vec<String> = ducts.iter().map(u64::to_string).collect();
            tx.set_property(
                id,
                novo_routing::model::AVOID_DUCTS,
                Some(Value::Text(list.join(","))),
            )?;
            Ok("Wire asked to stay out of the duct: it takes another duct only if one reaches both of its ends (the router never leaves a wire unrouted for it). Its route and cut length can change: print the wire list and cut list again".to_owned())
        }
        Fix::MoveCloser { device, to, max_mm } => {
            move_device(tx, *device, Some(*to), crate::mover::Goal::Within(*max_mm))
        }
        Fix::MoveAway {
            device,
            from,
            min_mm,
        } => move_device(tx, *device, Some(*from), crate::mover::Goal::Away(*min_mm)),
        Fix::MoveOutOfField { device, below_ut } => {
            move_device(tx, *device, None, crate::mover::Goal::Field(*below_ut))
        }
        Fix::KeepClear { wire, other, to_mm } => {
            let id = novo_core::WireId::from(*wire);
            let w = tx
                .project()
                .get::<novo_core::Wire>(id)
                .ok_or(ModelError::NotFound(id.into()))?
                .clone();
            let mut list = novo_routing::model::keep_clear(&w.properties);
            list.retain(|(o, _)| o != other);
            list.push((*other, to_mm.max(1.0)));
            let text: Vec<String> = list.iter().map(|(o, mm)| format!("{o}:{mm}")).collect();
            tx.set_property(
                id,
                novo_routing::model::KEEP_CLEAR,
                Some(Value::Text(text.join(","))),
            )?;
            // The router keeps the clearance only when ducts allow it: say so
            // instead of storing a request that changes nothing.
            let routed = novo_routing::model::route_project(tx.project());
            let unmet = routed.plans.iter().flat_map(|(_, p)| &p.problems).any(|p| {
                matches!(
                    p,
                    novo_routing::Problem::ClearanceUnmet { job, other: o, .. }
                        if (*job == *wire && o == other) || (*job == *other && o == wire)
                )
            });
            if unmet {
                // The most the plate's ducts can be apart, so the designer sees what is possible.
                let mut best = 0.0_f64;
                for (structure, _) in &routed.plans {
                    let ducts = novo_routing::model::ducts(tx.project(), *structure);
                    let net = novo_routing::model::network(tx.project(), *structure);
                    for x in &ducts {
                        for y in &ducts {
                            best = best.max(net.duct_gap(x.id, y.id).unwrap_or(0.0));
                        }
                    }
                }
                return Err(ModelError::Format(format!(
                    "No ducts keep the two wires {} mm apart: the ducts of the plate are at most {} mm apart edge to edge, and the stubs to the terminals are not counted. Move a duct or the devices by hand",
                    to_mm.round() as i64,
                    best.round() as i64
                )));
            }
            Ok(format!(
                "Wires asked to run in ducts at least {} mm apart, measured edge to edge between ducts (the stubs to the terminals are not counted). Their routes and cut lengths can change: print the wire list and cut list again",
                to_mm.round() as i64
            ))
        }
        Fix::ShortenPigtail { cable, to_mm } => {
            let id = novo_core::CableId::from(*cable);
            let c = tx
                .project()
                .get::<Cable>(id)
                .ok_or(ModelError::NotFound(id.into()))?
                .clone();
            let mut done = 0;
            for key in ["emc.shield_a", "emc.shield_b"] {
                if matches!(shield_end(&c, key), Termination::Pigtail(len) if len > *to_mm) {
                    tx.set_property(
                        id,
                        key,
                        Some(Value::Text(format!("pigtail:{}", to_mm.round() as i64))),
                    )?;
                    done += 1;
                }
            }
            if done == 0 {
                return Err(ModelError::Format(
                    "no shield end is a long pigtail".to_owned(),
                ));
            }
            Ok(format!(
                "{done} shield end{} set to a pigtail of {} mm at most (a requirement for the build)",
                if done == 1 { "" } else { "s" },
                to_mm.round() as i64
            ))
        }
        other => Err(ModelError::Format(format!("{other:?} is done by hand"))),
    }
}

/// How much farther from a duct than the nearest free place a new hinge loop is still tried.
const LOOP_SLACK_MM: f64 = 60.0;
const LOOP_TRIES: usize = 12;
const LOOP_DIA_MM: f64 = 40.0;

/// A second (or third) hinge loop for `class`, at least the planning distance from the loops
/// the door has, both on the plate and on the door.
fn add_hinge_loop(tx: &mut Tx<'_>, plate: u64, class: EmcClass) -> Result<String> {
    use novo_core::ModelError;
    use novo_layout::openings::{DEFAULT_KEEP_MM, Exit, Opening, OpeningShape};
    let refuse = |why: String| ModelError::Format(why);
    let report = input_of(tx.project(), &tx.project().netlist());
    let params = &report.params;
    let id = novo_core::StructureId::from(plate);
    let layout = novo_layout::model::load(tx.project(), id)
        .ok_or_else(|| refuse("the cabinet has no mounting plate".to_owned()))?;
    let loops: Vec<&HingeLoop> = report.loops.iter().filter(|l| l.plate == plate).collect();
    // The door's first loop takes every class: it is a plain way across.
    let first = loops.is_empty();
    // Far enough from every loop for every class that will not be in the new one.
    let need = EmcClass::ALL
        .into_iter()
        .filter(|other| {
            report
                .runs
                .iter()
                .any(|r| r.class == *other && loops.iter().any(|l| l.wires.contains(&r.id)))
        })
        .map(|other| params.distance_mm(class, other))
        .fold(0.0, f64::max);
    let dia = loops.first().map_or(LOOP_DIA_MM, |l| l.dia_mm);
    let apart = |x: f64, y: f64, door: bool| {
        loops.iter().all(|l| {
            let at = if door { l.at_door } else { l.at_plate };
            (at.0 - x).hypot(at.1 - y) - (dia + l.dia_mm) / 2.0 >= need
        })
    };
    let mut places: Vec<(f64, f64, f64)> = novo_layout::openings::free_spots(&layout, dia)
        .into_iter()
        .filter(|(_, x, y)| apart(*x, *y, false))
        .collect();
    places.sort_by(|a, b| a.0.total_cmp(&b.0));
    if places.is_empty() {
        return Err(refuse(format!(
            "no free place on the plate is {} mm from the loop the door has: make room on the plate, or bring these signals to the door through a separate terminal block",
            need.round() as i64
        )));
    }
    // A few places about as near a duct as the nearest, spread over the plate, are weighed below.
    let near = places[0].0 + LOOP_SLACK_MM;
    places.retain(|p| p.0 <= near);
    let step = places.len().div_ceil(LOOP_TRIES).max(1);
    let places: Vec<(f64, f64)> = places
        .into_iter()
        .step_by(step)
        .map(|(_, x, y)| (x, y))
        .collect();

    // The door end: the free point nearest the door devices whose wires move to this loop.
    let movers: Vec<u64> = report
        .runs
        .iter()
        .filter(|r| r.class == class && loops.iter().any(|l| l.wires.contains(&r.id)))
        .flat_map(|r| [r.from, r.to])
        .flatten()
        .collect();
    let on_door: Vec<(f64, f64)> = layout
        .placements
        .iter()
        .filter(|p| {
            (first || movers.contains(&p.id))
                && layout.off_plate.get(&p.id).is_some_and(|s| s == "door")
        })
        .map(|p| (p.x + p.size.width / 2.0, p.y + p.size.height / 2.0))
        .collect();
    let k = on_door.len().max(1) as f64;
    let (tx_, ty) = (
        on_door.iter().map(|p| p.0).sum::<f64>() / k,
        on_door.iter().map(|p| p.1).sum::<f64>() / k,
    );
    let usable = layout.plate.usable();
    let mut door: Option<(f64, f64, f64)> = None;
    let mut dy = usable.y + dia / 2.0;
    while dy <= usable.y + usable.h - dia / 2.0 {
        let mut dx = usable.x + dia / 2.0;
        while dx <= usable.right() - dia / 2.0 {
            let d = (dx - tx_).hypot(dy - ty);
            if apart(dx, dy, true) && door.is_none_or(|(b, ..)| d < b) {
                door = Some((d, dx, dy));
            }
            dx += 5.0;
        }
        dy += 5.0;
    }
    let Some((_, ex, ey)) = door else {
        return Err(refuse(format!(
            "the door is too small for a second loop {} mm from the first",
            need.round() as i64
        )));
    };

    // The new loop takes the class; no other loop to this door keeps claiming it.
    for o in &layout.openings {
        if o.carries.iter().any(|w| w == class.id()) {
            let mut o = o.clone();
            o.carries.retain(|w| w != class.id());
            tx.set_property(
                id,
                novo_layout::openings::key(&o.name),
                Some(Value::Text(o.text())),
            )?;
        }
    }
    let stem = if first {
        "hinge".to_owned()
    } else {
        format!("loop-{}", class.id())
    };
    let mut name = stem.clone();
    let mut n = 2;
    while layout.openings.iter().any(|o| o.name == name) {
        name = format!("{stem}-{n}");
        n += 1;
    }
    let mut new = Opening {
        name,
        surface: novo_layout::surfaces::MAIN_PLATE.to_owned(),
        shape: OpeningShape::Round { dia },
        x: places[0].0,
        y: places[0].1,
        keep: DEFAULT_KEEP_MM,
        exit: Some(Exit {
            surface: "door".to_owned(),
            x: ex,
            y: ey,
        }),
        carries: Vec::new(),
    };
    if !first {
        new.carries.push(class.id().to_owned());
    }
    let key = novo_layout::openings::key(&new.name);
    // The loom runs from the opening, so its place decides which wires it lies beside: the one
    // with the lowest wiring separation score is taken.
    let mut best: Option<(u32, (f64, f64))> = None;
    for (x, y) in places {
        (new.x, new.y) = (x, y);
        tx.set_property(id, key.clone(), Some(Value::Text(new.text())))?;
        let score = analyse_project(tx.project())
            .runs
            .iter()
            .map(|r| r.points)
            .sum();
        if best.is_none_or(|(b, _)| score < b) {
            best = Some((score, (x, y)));
        }
    }
    if let Some((_, at)) = best {
        (new.x, new.y) = at;
    }
    tx.set_property(id, key, Some(Value::Text(new.text())))?;
    if first {
        return Ok("Added the hinge loop to the door: the wires to the door devices run through it. Print the wire list, cut list and drilling plan again".to_owned());
    }
    Ok(format!(
        "Added the hinge loop {} for {} wires, at least {} mm from the other. The wires are routed again, so cut lengths change, and the opening is drilled anew: print the wire list, cut list and drilling plan again",
        new.name,
        class.label(),
        need.round() as i64
    ))
}

fn move_device(
    tx: &mut Tx<'_>,
    device: u64,
    other: Option<u64>,
    goal: crate::mover::Goal,
) -> Result<String> {
    let spot = crate::mover::find_spot(tx.project(), device, other, goal)?;
    let rotated = tx
        .project()
        .all::<CabinetPlacement>()
        .find(|p| p.device.raw() == device)
        .is_some_and(|p| p.rotated);
    let rail_of = |project: &Project| {
        novo_layout::model::load(project, spot.structure).and_then(|l| {
            l.placements
                .iter()
                .find(|p| p.id == device)
                .and_then(|p| p.rail)
        })
    };
    let was_on_rail = rail_of(tx.project());
    novo_layout::model::place_device(tx, spot.structure, device, spot.x, spot.y, rotated)?;
    let rail_note = match (was_on_rail, rail_of(tx.project())) {
        (Some(_), None) => ". The device no longer stands on its DIN rail: check how it is fixed",
        _ => "",
    };
    let there = match (goal, spot.field_ut) {
        (crate::mover::Goal::Field(limit), Some(f)) => format!(
            "the modelled field there is about {f:.1} \u{b5}T, the planning value {limit:.1} \u{b5}T"
        ),
        _ => format!("gap {} mm there", spot.gap_mm.round() as i64),
    };
    Ok(format!(
        "New position: the nearest free spot that meets the rule, {} mm from where the device stands ({there}). Only the plate layout rules and the EMC rules were checked: not heat, airflow, the door swing or the length of the wires to the new spot. Wires are routed again, so cut lengths change, and the mounting holes are drilled anew: print the cut list and drilling plan again{rail_note}",
        spot.moved_mm.round() as i64
    ))
}

/// A finding that stays after the fix but is less severe.
#[derive(Debug, Clone, PartialEq)]
pub struct Eased {
    pub rule: &'static str,
    pub from: crate::report::Severity,
    pub to: crate::report::Severity,
    /// The finding's message after the fix.
    pub after: String,
}

/// What a fix would change, worked out on a copy of the project: the
/// findings it clears, any it brings, and the risk score of each wire it
/// moves. The project itself is not touched.
#[derive(Debug, Clone, PartialEq)]
pub struct Preview {
    /// What applying it does, in a sentence (as `apply` returns it).
    pub said: String,
    pub findings_before: usize,
    pub findings_after: usize,
    /// Rule and message of each finding the fix clears.
    pub cleared: Vec<(&'static str, String)>,
    /// Rule and message of each finding that is new after it.
    pub added: Vec<(&'static str, String)>,
    /// Each finding that stays but is less severe after the fix, such as a
    /// warning that becomes a note.
    pub eased: Vec<Eased>,
    /// Wires and devices whose score changes: subject, name, before, after.
    pub scores: Vec<(Subject, String, u32, u32)>,
}

fn finding_key(f: &crate::report::Finding) -> String {
    format!("{}{:?}", f.rule, f.subjects)
}

/// Previews `fix` on `project`. Errors when the fix is done by hand.
pub fn preview(project: &Project, fix: &Fix) -> Result<Preview> {
    preview_on(project, fix).map(|(p, _)| p)
}

/// Like [`preview`], also returning the copy with the fix applied, so a
/// view can draw the project as it would be.
pub fn preview_on(project: &Project, fix: &Fix) -> Result<(Preview, Project)> {
    let before = analyse_project(project);
    let mut copy = project.clone();
    let mut said = String::new();
    copy.transact("EMC preview", |tx| {
        said = apply(tx, fix)?;
        Ok(())
    })?;
    let after = analyse_project(&copy);
    let keys = |r: &Report| -> BTreeMap<String, (&'static str, String)> {
        r.findings
            .iter()
            .map(|f| (finding_key(f), (f.rule, f.message.clone())))
            .collect()
    };
    let (kb, ka) = (keys(&before), keys(&after));
    let severity = |r: &Report| -> BTreeMap<String, crate::report::Severity> {
        r.findings
            .iter()
            .map(|f| (finding_key(f), f.severity))
            .collect()
    };
    let (sb, sa) = (severity(&before), severity(&after));
    let eased: Vec<Eased> = sb
        .iter()
        .filter_map(|(k, v)| {
            let a = *sa.get(k).filter(|a| *a > v)?;
            let (rule, _) = kb.get(k)?;
            let (_, after) = ka.get(k)?;
            Some(Eased {
                rule,
                from: *v,
                to: a,
                after: after.clone(),
            })
        })
        .collect();
    let cleared = kb
        .iter()
        .filter(|(k, _)| !ka.contains_key(*k))
        .map(|(_, v)| v.clone())
        .collect();
    let added = ka
        .iter()
        .filter(|(k, _)| !kb.contains_key(*k))
        .map(|(_, v)| v.clone())
        .collect();
    let name_of = |input: &Input, s: Subject| match s {
        Subject::Run(id) => input
            .runs
            .iter()
            .find(|r| r.id == id)
            .map(|r| r.name.clone()),
        Subject::Device(id) => input
            .devices
            .iter()
            .find(|d| d.id == id)
            .map(|d| d.tag.clone()),
        _ => None,
    };
    let input = input_of(&copy, &copy.netlist());
    let mut scores = Vec::new();
    let all = before.runs.iter().chain(before.devices.iter());
    for b in all {
        let a = after
            .runs
            .iter()
            .chain(after.devices.iter())
            .find(|s| s.subject == b.subject)
            .map_or(0, |s| s.points);
        if a != b.points
            && let Some(name) = name_of(&input, b.subject)
        {
            scores.push((b.subject, name, b.points, a));
        }
    }
    let preview = Preview {
        said,
        findings_before: before.findings.len(),
        findings_after: after.findings.len(),
        cleared,
        added,
        eased,
        scores,
    };
    Ok((preview, copy))
}
