//! The parts of a sized crane circuit: breaker setting, contactor rating and wire section follow
//! the drawn motor, with the same design rules as the other generators (`novo_drive::sizing::
//! drive_design`). The result goes on the devices and wires as the properties the checks read, and
//! is kept as one list in the project so `novo_checks::sizing_mismatch` can compare the drawing
//! with it. A part that no row of the ladders covers is listed as `none` and left unrated: the
//! project says so instead of keeping a small part.

use novo_checks::calc::starter::{MotorSpec, motor_current};
use novo_core::{Document, Endpoint, Result as ModelResult, Value};
use novo_drive::sizing::drive_design::{
    Catalogue, DriveInput, DriveKind, DriveRow, MotorData, Role, Rotor, RuleSet, drive_design,
};

use super::crane::{CraneOptions, Drive, MotorPowers};

/// The standard breaker ratings a motor feeder steps through, A.
const BREAKER_RATINGS_A: [f64; 16] = [
    6.0, 10.0, 16.0, 20.0, 25.0, 32.0, 40.0, 50.0, 63.0, 80.0, 100.0, 125.0, 160.0, 200.0, 250.0,
    315.0,
];

/// One part the design rates: device tag, property and the value (`None`: no part covers it).
pub type PartRow = (String, &'static str, Option<f64>);

fn motor_data(kw: f64, drive: Drive, slow_ratio: f64) -> Option<MotorData> {
    let spec = |kw: f64| MotorSpec {
        power_kw: kw,
        voltage: 400.0,
        rated_current_a: None,
        efficiency: None,
        cos_phi: None,
        start_time_s: None,
    };
    let (fast, _) = motor_current(&spec(kw))?;
    let slow = match drive {
        Drive::Frequency => None,
        Drive::TwoSpeed => motor_current(&spec(kw * slow_ratio)).map(|(a, _)| a),
    };
    Some(MotorData {
        current_fast_a: fast,
        current_slow_a: slow,
        rotor: Rotor::Conical,
    })
}

/// Rates the parts of every movement page of a crane built with `options` for `powers`, writes
/// the ratings on the devices and wires, and returns what it wrote.
pub fn rate_parts(
    doc: &mut Document,
    options: CraneOptions,
    powers: &MotorPowers,
) -> ModelResult<Vec<PartRow>> {
    let mut rules = RuleSet::default();
    // The planning table stops at 63 A; the large hoists of this drawing need the rows above it.
    rules.wire_by_breaker.extend([
        (80.0, 35.0),
        (100.0, 35.0),
        (125.0, 50.0),
        (160.0, 70.0),
        (200.0, 95.0),
        (250.0, 120.0),
    ]);
    let mut cat = Catalogue::from_ladders(&rules);
    // A drive of each standard motor size, rated for the typical IE3 current of that size: a
    // planning ladder, not a maker's row. Above the largest size no drive is chosen.
    for kw in novo_drive::sizing::crane_config::MOTOR_KW {
        if let Some(a) = motor_data(kw, Drive::Frequency, 1.0).map(|m| m.current_fast_a) {
            cat.drives.push(DriveRow {
                name: format!("{kw} kW drive (planning ladder)"),
                rated_output_a: a,
                max_input_a: a,
                source: None,
            });
        }
    }
    // (page name, role, drive, kW, slow ratio) in drawing order.
    let mut motions = vec![
        (
            "3".to_owned(),
            Role::BridgeTravel,
            options.travel_drive,
            powers.bridge_kw,
            0.25,
        ),
        (
            "4".to_owned(),
            Role::CrabTravel,
            options.travel_drive,
            powers.crab_kw,
            0.25,
        ),
    ];
    for n in 1..=options.hoist_units.clamp(1, super::crane::MAX_HOIST_UNITS) {
        motions.push((
            (4 + u32::from(n)).to_string(),
            Role::Hoist,
            options.hoist_drive,
            powers.hoist_kw,
            1.4 / 5.5,
        ));
    }
    let mut rows: Vec<PartRow> = Vec::new();
    // What the supply wiring ahead of the motion breakers has to carry.
    let (mut total_a, mut largest_a) = (0.0_f64, 0.0_f64);
    let mut breakers: Vec<novo_core::DeviceId> = Vec::new();
    for (page_name, role, drive, kw, ratio) in motions {
        let Some(kw) = kw else { continue };
        let Some(motor) = motor_data(kw, drive, ratio) else {
            continue;
        };
        let kind = match drive {
            Drive::Frequency => DriveKind::FrequencyDrive,
            Drive::TwoSpeed => DriveKind::TwoSpeed {
                separate_windings: true,
            },
        };
        let Ok(design) = drive_design(
            &DriveInput {
                role,
                kind,
                motor,
                count: 1,
                prefer_large_frame: role == Role::Hoist,
                own_controller: false,
                brake_module: None,
                fixed: Vec::new(),
            },
            &rules,
            &cat,
        ) else {
            continue;
        };
        let number = |key: &str| design.get(key).and_then(|i| i.number);
        let setting = number("protection_setting_a").or_else(|| number("feed_breaker_setting_a"));
        // The breaker is the first standard size that carries its setting, and the wire behind
        // it is chosen for that size.
        let rating = setting.and_then(|s| BREAKER_RATINGS_A.iter().copied().find(|a| *a >= s));
        let contactor = number("contactor").or_else(|| number("line_contactor"));
        let wire = rating
            .and_then(|a| rules.wire_by_breaker.iter().find(|(up_to, _)| a <= *up_to))
            .map(|(_, mm2)| *mm2)
            .into_iter()
            .chain(number("wire_mm2"))
            .reduce(f64::max);
        let page = doc
            .project()
            .pages()
            .find(|p| p.name == page_name)
            .map(|p| p.id);
        let Some(page) = page else { continue };
        total_a += motor.current_fast_a;
        largest_a = largest_a.max(rating.unwrap_or(0.0));
        let on_page: Vec<(novo_core::DeviceId, String, String)> = {
            let project = doc.project();
            let mut seen = std::collections::BTreeSet::new();
            project
                .symbols()
                .filter(|s| s.page == page)
                .filter_map(|s| s.device())
                .filter(|d| seen.insert(*d))
                .filter_map(|d| {
                    let dev = project.device(d)?;
                    Some((d, dev.tag.to_string(), dev.description.clone()))
                })
                .collect()
        };
        // The motors are the devices drawn as one; a "motor thermal contact" is not, and a motor
        // current on it would be read as the current of the control wire it sits on.
        let motors: std::collections::BTreeSet<novo_core::DeviceId> = doc
            .project()
            .symbols()
            .filter(|s| s.page == page && s.symbol.0.contains("/motors/"))
            .filter_map(|s| s.device())
            .collect();
        let mut writes: Vec<(novo_core::DeviceId, String, &'static str, Option<f64>)> = Vec::new();
        for (id, tag, description) in &on_page {
            let d = description.to_lowercase();
            if d.contains("breaker") && !d.contains("control") {
                writes.push((*id, tag.clone(), "setting_max_a", setting));
                writes.push((*id, tag.clone(), "rated_current_a", rating));
            } else if d.contains("contactor") && !d.contains("brake") && !d.contains("speed") {
                writes.push((*id, tag.clone(), "ac3_current_a", contactor));
            } else if d.contains("slow speed contactor") {
                writes.push((
                    *id,
                    tag.clone(),
                    "ac3_current_a",
                    number("contactor_slow").or(contactor),
                ));
            } else if d.contains("fast speed contactor") {
                writes.push((*id, tag.clone(), "ac3_current_a", contactor));
            } else if motors.contains(id) {
                writes.push((
                    *id,
                    tag.clone(),
                    "rated_current_a",
                    Some(motor.current_fast_a),
                ));
            }
        }
        breakers.extend(
            on_page
                .iter()
                .filter(|(_, _, d)| {
                    let d = d.to_lowercase();
                    d.contains("breaker") && !d.contains("control")
                })
                .map(|(id, _, _)| *id),
        );
        // The power wires: both ends on a rated part or on the motor or converter.
        let power: std::collections::BTreeSet<novo_core::DeviceId> = on_page
            .iter()
            .filter(|(_, _, d)| {
                let d = d.to_lowercase();
                (d.contains("breaker") && !d.contains("control"))
                    || (d.contains("contactor") && !d.contains("brake"))
                    || d.contains("frequency converter")
            })
            .map(|(id, _, _)| *id)
            .chain(motors.iter().copied())
            .collect();
        let wires = power_wires(doc.project(), page, &power);
        doc.transact("Rate crane parts", |tx| {
            if let Some(mm2) = wire {
                for id in &wires {
                    tx.update::<novo_core::Wire>(*id, |w| w.cross_section_mm2 = Some(mm2))?;
                }
            }
            for (id, _, prop, value) in &writes {
                if let Some(v) = value {
                    tx.update::<novo_core::Device>(*id, |d| {
                        d.properties.insert((*prop).to_owned(), Value::Float(*v));
                    })?;
                }
            }
            Ok(())
        })?;
        for (_, tag, prop, value) in writes {
            // The list calls a "rated_current_a" the motor's current; a breaker's own rating is
            // judged by the cable and motor checks instead.
            let of_breaker = prop == "rated_current_a"
                && on_page.iter().any(|(_, t, d)| {
                    let d = d.to_lowercase();
                    *t == tag && d.contains("breaker") && !d.contains("control")
                });
            if !of_breaker {
                rows.push((tag, prop, value));
            }
        }
        if let Some(first) = on_page.iter().find(|(id, _, _)| motors.contains(id)) {
            rows.push((first.1.clone(), "wire_mm2", wire));
        }
    }
    // No protection in the crane stands ahead of the motion breakers, so the wires from the
    // incoming supply to them take what every motion draws together, and at least what the
    // largest of the breakers lets through.
    let feed_rating = BREAKER_RATINGS_A
        .iter()
        .copied()
        .find(|a| *a >= total_a)
        .map(|a| a.max(largest_a));
    if let Some((_, mm2)) =
        feed_rating.and_then(|a| rules.wire_by_breaker.iter().find(|(up_to, _)| a <= *up_to))
    {
        let feed: Vec<(novo_core::WireId, f64)> = feed_wires(doc.project(), &breakers)
            .into_iter()
            .map(|id| (id, *mm2))
            .collect();
        set_sections(doc, &feed)?;
    }
    section_every_wire(doc)?;
    thicken_to_protection(doc, &rules.section_ladder_mm2)?;
    enlarge_transformer(doc)?;
    Ok(rows)
}

/// Gives the wires no motion rated (the supply, control and protective wiring) a section of
/// 1.5 mm², then thickens every wire the sizing finds too thin. A thicker wire can show that the
/// one before it on the same run is too thin as well, so this goes on until none is.
fn section_every_wire(doc: &mut Document) -> ModelResult<()> {
    use novo_checks::wire_size::Verdict;
    const CONTROL_MM2: f64 = 1.5;
    let bare: Vec<(novo_core::WireId, f64)> = doc
        .project()
        .wires()
        .filter(|w| w.cross_section_mm2.is_none())
        .map(|w| (w.id, CONTROL_MM2))
        .collect();
    set_sections(doc, &bare)?;
    let tables = novo_checks::calc::tables::TableSet::builtin();
    // A run is a few wires long: far fewer rounds than this are ever needed.
    for _ in 0..8 {
        let project = doc.project();
        let sizes = novo_checks::wire_size::size_wires(project, &project.netlist(), &tables);
        let thicker: Vec<(novo_core::WireId, f64)> = sizes
            .undersized()
            .filter_map(|s| Some((s.wire, s.required_mm2?)))
            .chain(
                sizes
                    .conductors
                    .iter()
                    .filter(|(_, c)| c.verdict == Verdict::Undersized)
                    .map(|(id, c)| (*id, c.required_mm2)),
            )
            .collect();
        if thicker.is_empty() {
            break;
        }
        set_sections(doc, &thicker)?;
    }
    Ok(())
}

/// A breaker rated above what a wire on it carries in the basic table: the wire goes up one
/// size at a time until the check is content.
fn thicken_to_protection(doc: &mut Document, ladder_mm2: &[f64]) -> ModelResult<()> {
    for _ in 0..ladder_mm2.len() {
        let project = doc.project();
        let marked: std::collections::BTreeSet<novo_core::WireId> = novo_checks::check(project)
            .into_iter()
            .filter(|p| p.kind == novo_checks::ProblemKind::UndersizedWire)
            .flat_map(|p| p.at)
            .filter_map(|id| match id {
                novo_core::AnyId::Wire(w) => Some(w),
                _ => None,
            })
            .collect();
        let thicker: Vec<(novo_core::WireId, f64)> = marked
            .into_iter()
            .filter_map(|id| {
                let now = project.wire(id)?.cross_section_mm2?;
                let next = ladder_mm2.iter().copied().find(|s| *s > now)?;
                Some((id, next))
            })
            .collect();
        if thicker.is_empty() {
            break;
        }
        set_sections(doc, &thicker)?;
    }
    Ok(())
}

/// More hoist units switch more coils in one command: the control transformer takes the next
/// standard power until its secondary holds them.
fn enlarge_transformer(doc: &mut Document) -> ModelResult<()> {
    const POWERS_VA: [i64; 4] = [400, 630, 1000, 1600];
    for va in POWERS_VA {
        let sags = novo_checks::check(doc.project())
            .iter()
            .any(|p| p.kind == novo_checks::ProblemKind::TransformerRegulation);
        if !sags {
            break;
        }
        let transformers: Vec<(novo_core::DeviceId, String)> = doc
            .project()
            .devices()
            .filter_map(|d| {
                let now = match d.properties.get("power_va")? {
                    Value::Text(t) => t.parse::<f64>().ok()?,
                    Value::Float(f) => *f,
                    Value::Int(i) => *i as f64,
                    _ => return None,
                };
                (now < va as f64).then(|| {
                    let text = d
                        .description
                        .replace(&format!("{now} VA"), &format!("{va} VA"));
                    (d.id, text)
                })
            })
            .collect();
        doc.transact("Crane control transformer", |tx| {
            for (id, description) in &transformers {
                tx.update::<novo_core::Device>(*id, |d| {
                    d.properties.insert("power_va".to_owned(), Value::Int(va));
                    d.description.clone_from(description);
                })?;
            }
            Ok(())
        })?;
    }
    Ok(())
}

fn set_sections(doc: &mut Document, sections: &[(novo_core::WireId, f64)]) -> ModelResult<()> {
    doc.transact("Crane wire sections", |tx| {
        for (id, mm2) in sections {
            tx.update::<novo_core::Wire>(*id, |w| w.cross_section_mm2 = Some(*mm2))?;
        }
        Ok(())
    })?;
    Ok(())
}

/// The wires of the phases from the incoming supply up to the line side of `breakers`: the nets
/// on their pins 1, 3 and 5, and the nets on the other side of every switching pole on the way.
fn feed_wires(
    project: &novo_core::Project,
    breakers: &[novo_core::DeviceId],
) -> Vec<novo_core::WireId> {
    let netlist = project.netlist();
    let line_side = |name: &str| matches!(name, "1" | "3" | "5");
    let mut nets = std::collections::BTreeSet::new();
    for s in project.symbols() {
        if !s.device().is_some_and(|d| breakers.contains(&d)) {
            continue;
        }
        for (i, pin) in s.pins.iter().enumerate() {
            if line_side(&pin.name) {
                nets.extend(netlist.net_of(Endpoint::pin(s.id, i as u16)));
            }
        }
    }
    // A pole's load side on a feeding net makes its line side feed too: the main contactor
    // and the main switch.
    loop {
        let before = nets.len();
        for s in project.symbols() {
            for (i, pin) in s.pins.iter().enumerate() {
                let line = match pin.name.as_str() {
                    "2" => "1",
                    "4" => "3",
                    "6" => "5",
                    _ => continue,
                };
                let on_feed = netlist
                    .net_of(Endpoint::pin(s.id, i as u16))
                    .is_some_and(|n| nets.contains(&n));
                if !on_feed {
                    continue;
                }
                let other = s.pins.iter().position(|p| p.name == line);
                nets.extend(other.and_then(|j| netlist.net_of(Endpoint::pin(s.id, j as u16))));
            }
        }
        if nets.len() == before {
            break;
        }
    }
    project
        .wires()
        .filter(|w| netlist.net_of_wire(w).is_some_and(|n| nets.contains(&n)))
        .map(|w| w.id)
        .collect()
}

/// The wires of `page` between the main circuits of two different `power` devices, with every
/// wire of a branch: what one junction joins is one conductor and takes one section. Coils,
/// auxiliary contacts, sensors and control terminals of those devices do not count.
fn power_wires(
    project: &novo_core::Project,
    page: novo_core::PageId,
    power: &std::collections::BTreeSet<novo_core::DeviceId>,
) -> Vec<novo_core::WireId> {
    let main_circuit = |e: Endpoint| match e {
        Endpoint::Pin { symbol, .. } => project
            .symbol(symbol)
            .filter(|s| {
                let key = &s.symbol.0;
                // A converter's control terminals are drawn one by one; so are sensors.
                !["/coils/", "/contacts/", "/sensors/", "/connectivity/"]
                    .iter()
                    .any(|part| key.contains(part))
            })
            .and_then(|s| s.device())
            .filter(|d| power.contains(d)),
        _ => None,
    };
    let mut left: Vec<&novo_core::Wire> = project.wires().filter(|w| w.page == page).collect();
    let mut wires = Vec::new();
    while let Some(first) = left.pop() {
        let mut branch = vec![first];
        let mut done = 0;
        while done < branch.len() {
            let ends = [branch[done].from, branch[done].to];
            done += 1;
            let (joined, rest): (Vec<_>, Vec<_>) = left.into_iter().partition(|w| {
                ends.iter()
                    .any(|e| matches!(e, Endpoint::Junction { .. }) && (w.from == *e || w.to == *e))
            });
            branch.extend(joined);
            left = rest;
        }
        let devices: std::collections::BTreeSet<_> = branch
            .iter()
            .flat_map(|w| [main_circuit(w.from), main_circuit(w.to)])
            .flatten()
            .collect();
        if devices.len() > 1 {
            wires.extend(branch.iter().map(|w| w.id));
        }
    }
    wires
}

/// The project property text of the rows: `tag|property|value;...`, `none` for no part.
pub fn rows_text(rows: &[PartRow]) -> String {
    rows.iter()
        .map(|(tag, prop, value)| match value {
            Some(v) => format!("{tag}|{prop}|{v}"),
            None => format!("{tag}|{prop}|none"),
        })
        .collect::<Vec<_>>()
        .join(";")
}
