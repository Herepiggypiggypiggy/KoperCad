//! The crane project template (File > Templates and examples > Overhead crane):
//! a starting point instead of a blank project. It carries a crane-shaped
//! structure tree (girder, hoist units, operator station, cabinets, limit
//! switches, collision protection, load cell, motors), a few empty drawing
//! pages filed under it and the cover pages as one generated "Front matter"
//! page that fills itself from the project. The pages carry circuits from the
//! standard circuit library (docs/CIRCUIT-LIBRARY.md), chosen by the options
//! of the New crane project window: the number of hoist units and the drive
//! of the hoists and of the travel motions. Generic overhead-crane knowledge
//! only; ratings are left for the project to enter.

use std::collections::BTreeSet;

use novo_core::{
    ChangeSet, Device, DeviceTag, Document, ModelError, Page, PageKind, Point,
    Result as ModelResult, Tx, Value,
};
use novo_parts::circuit_library;
use novo_reports::{GeneratedPageSpec, add_generated_pages, front_keys};

use super::supply::{Mains, Page as Sheet};
use crate::gallery::kit::Kit;

/// What a project from this template is called until it is renamed.
pub const CRANE_TEMPLATE_NAME: &str = "New crane project";

const DESCRIPTION: &str =
    "Overhead crane: girder, hoist units, operator station and field devices.";

/// One node of the structure tree: tag, what it is, and whether it is a
/// cabinet or box (the internal side of a terminal strip faces it).
struct Node {
    tag: &'static str,
    description: &'static str,
    enclosure: bool,
}

const fn node(tag: &'static str, description: &'static str, enclosure: bool) -> Node {
    Node {
        tag,
        description,
        enclosure,
    }
}

/// The structure tree, in reading order. `+HU1` and `+HU2` are the same
/// shape: a crane has one or more hoist units, delete the one you do not
/// need.
const TREE: &[Node] = &[
    node("=CRN", "Overhead crane", false),
    node("=CRN+GIR", "Crane girder", false),
    node("=CRN+GIR+DST", "Supply distribution", true),
    node("=CRN+GIR+MCC", "Main control cabinet", true),
    node("=CRN+GIR+AUX", "Additional cabinet, girder", true),
    node("=CRN+OPS", "Operator station", false),
    node("=CRN+OPS+PLG", "Operator plug", true),
    node("=CRN+OPS+OP1", "Operator 1 (pendant or radio)", false),
    node("=CRN+OPS+OP2", "Operator 2 (pendant or radio)", false),
    node("=CRN+FLD", "Field devices", false),
    node("=CRN+FLD+LSB", "Limit switches, bridge travel", false),
    node("=CRN+FLD+CPB", "Collision protection, bridge", false),
    node("=CRN+FLD+LSC", "Limit switches, crab travel", false),
    node("=CRN+FLD+CPC", "Collision protection, crab", false),
    node("=CRN+FLD+LSH", "Limit switches, hoist", false),
    node(
        "=CRN+FLD+LCH",
        "Load cell, hoist (safe working load)",
        false,
    ),
    node("=CRN+FLD+SIG", "Signal column or beacon", false),
    node("=CRN+FLD+MB", "Bridge travel motors 1 to 4", false),
    node("=CRN+FLD+MC", "Crab travel motors 1 and 2", false),
    node("=CRN+FLD+MH", "Hoist motors (fine and coarse speed)", false),
    node(
        "=CRN+FLD+COM",
        "Communication module (radio or fieldbus)",
        false,
    ),
];

/// How a motion is driven; picks the circuit its page carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Drive {
    /// Pole-change motor on contactors, with a brake.
    #[default]
    TwoSpeed,
    /// Frequency drive, with a brake.
    Frequency,
}

/// What the New crane project window asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CraneOptions {
    /// Hoist units, 1 to [`MAX_HOIST_UNITS`].
    pub hoist_units: u8,
    pub hoist_drive: Drive,
    pub travel_drive: Drive,
}

pub const MAX_HOIST_UNITS: u8 = 4;

impl Default for CraneOptions {
    fn default() -> Self {
        CraneOptions {
            hoist_units: 1,
            hoist_drive: Drive::TwoSpeed,
            travel_drive: Drive::Frequency,
        }
    }
}

impl CraneOptions {
    fn hoist_circuit(self) -> &'static str {
        match self.hoist_drive {
            Drive::TwoSpeed => "Hoist two-speed with rectifier brake",
            Drive::Frequency => "Hoist frequency controlled with brake and braking resistor",
        }
    }

    fn travel_circuit(self) -> &'static str {
        match self.travel_drive {
            Drive::TwoSpeed => "Travel two-speed with brake motor",
            Drive::Frequency => "Travel drive frequency controlled with brake",
        }
    }
}

const SUPPLY_CIRCUIT: &str = "Control transformer 400 V to 48 V";
const ESTOP_CIRCUIT: &str = "Main contactor with emergency stop chain";

/// The structure nodes of hoist unit `n`.
fn hoist_nodes(n: u8) -> Vec<(String, String, bool)> {
    let t = |s: &str| format!("=CRN+HU{n}{s}");
    vec![
        (t(""), format!("Hoist unit {n}"), false),
        (t("+APP"), format!("Apparatus set, hoist unit {n}"), true),
        (t("+REL"), format!("Relay cabinet, hoist unit {n}"), true),
        (t("+CTL"), format!("Control cabinet, hoist unit {n}"), true),
    ]
}

fn tag(text: &str) -> DeviceTag {
    DeviceTag::parse(text).expect("the template tags are valid")
}

/// Builds the template into a project that has only its empty first page.
/// `today` is the issue date the cover pages start with.
pub fn build_crane_template_on(
    doc: &mut Document,
    today: &str,
    options: CraneOptions,
) -> ModelResult<ChangeSet> {
    build_crane_template_sized(doc, today, options, &MotorPowers::default())
}

/// The motor powers a sizing gives, in kW. A motion left `None` keeps the circuit's own default.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MotorPowers {
    pub bridge_kw: Option<f64>,
    pub crab_kw: Option<f64>,
    /// The power of one hoist unit.
    pub hoist_kw: Option<f64>,
}

/// Slow-speed power over fast-speed power of the two-speed circuits (their own defaults).
const HOIST_SLOW_RATIO: f64 = 1.4 / 5.5;
const TRAVEL_SLOW_RATIO: f64 = 0.2 / 0.8;

impl MotorPowers {
    /// The circuit parameters for a motion with `kw`: `power` for a frequency drive, the fast and
    /// slow power for a two-speed motor.
    fn values(&self, drive: Drive, kw: Option<f64>, slow_ratio: f64) -> Vec<(String, Value)> {
        let Some(kw) = kw else { return Vec::new() };
        match drive {
            Drive::Frequency => vec![("power".into(), Value::Float(kw))],
            Drive::TwoSpeed => vec![
                ("power_fast".into(), Value::Float(kw)),
                // One decimal: a nameplate reads "18.5 / 4.7 kW", not a long fraction.
                (
                    "power_slow".into(),
                    Value::Float(((kw * slow_ratio * 10.0).round() / 10.0).max(0.1)),
                ),
            ],
        }
    }
}

/// The tags of the motors and the kW each carries, in the order bridge, crab, hoist units.
pub fn motor_tags(options: CraneOptions) -> Vec<(&'static str, String)> {
    let mut out = vec![
        ("bridge", "=CRN+GIR+MCC-M1".to_owned()),
        ("crab", "=CRN+GIR+MCC-M2".to_owned()),
    ];
    for n in 1..=options.hoist_units.clamp(1, MAX_HOIST_UNITS) {
        out.push(("hoist", format!("=CRN+HU{n}+CTL-M1")));
    }
    out
}

/// The motor powers of a sizing: bridge and crab as sized, and each hoist unit takes its share
/// (`1 / units`) of the hoist power, rounded up to a standard motor.
pub fn motor_powers(
    sizing: &novo_drive::sizing::crane_config::CraneSizing,
    units: u8,
) -> MotorPowers {
    use novo_drive::sizing::crane_config::standard_motor_kw;
    let units = f64::from(units.clamp(1, MAX_HOIST_UNITS));
    MotorPowers {
        bridge_kw: sizing.value("bridge.motor_kw"),
        crab_kw: sizing.value("trolley.motor_kw"),
        hoist_kw: sizing
            .value("hoist.power_kw")
            .map(|kw| standard_motor_kw(kw / units)),
    }
}

/// What the drawing must carry for `powers`: the motor tags with their kW, for the project
/// property that `novo_checks::sizing_mismatch` reads.
pub fn expected_motors(options: CraneOptions, powers: &MotorPowers) -> Vec<(String, f64)> {
    motor_tags(options)
        .into_iter()
        .filter_map(|(motion, tag)| {
            let kw = match motion {
                "bridge" => powers.bridge_kw,
                "crab" => powers.crab_kw,
                _ => powers.hoist_kw,
            }?;
            Some((tag, kw))
        })
        .collect()
}

/// [`build_crane_template_on`] with the motor powers of a sizing in the circuits.
pub fn build_crane_template_sized(
    doc: &mut Document,
    today: &str,
    options: CraneOptions,
    powers: &MotorPowers,
) -> ModelResult<ChangeSet> {
    let units = options.hoist_units.clamp(1, MAX_HOIST_UNITS);
    let ((), changes) = doc.transact("New from template", |tx: &mut Tx<'_>| {
        let empty: Vec<_> = tx.project().pages().map(|p| p.id).collect();
        for page in empty {
            tx.delete_page(page)?;
        }
        for n in TREE {
            tx.add_structure(tag(n.tag), n.description, n.enclosure)?;
        }
        for unit in 1..=units {
            for (t, description, enclosure) in hoist_nodes(unit) {
                tx.add_structure(tag(&t), description, enclosure)?;
            }
        }
        let mut circuits = Circuits::default();
        let mut add_with = |tx: &mut Tx<'_>,
                            name: &str,
                            title: &str,
                            structure: &str,
                            circuit: &str,
                            values: Vec<(String, Value)>| {
            let page = tx.add_page(name)?;
            tx.update::<Page>(page, |p| {
                p.title = title.into();
                p.structure = tag(structure);
            })?;
            // A motion page keeps its right edge for the restart chains.
            // The main page keeps room on its left for the phase names and their references.
            let left = if circuit == ESTOP_CIRCUIT {
                52.0
            } else if structure == "=CRN+GIR+DST" {
                20.0
            } else {
                4.0
            };
            circuits.place_with(tx, page, circuit, Point::new(left, 20.0), values)?;
            Ok::<_, ModelError>(page)
        };
        let mut add = |tx: &mut Tx<'_>, name: &str, title: &str, structure: &str, circuit: &str| {
            add_with(tx, name, title, structure, circuit, Vec::new())
        };
        let supply = add(
            tx,
            "1",
            "Incoming supply and control transformer",
            "=CRN+GIR+DST",
            SUPPLY_CIRCUIT,
        )?;
        let main = add(
            tx,
            "2",
            "Main contactor and emergency stop",
            "=CRN+GIR+MCC",
            ESTOP_CIRCUIT,
        )?;
        let mut motions = vec![(
            add_with(
                tx,
                "3",
                "Bridge travel",
                "=CRN+GIR+MCC",
                options.travel_circuit(),
                powers.values(options.travel_drive, powers.bridge_kw, TRAVEL_SLOW_RATIO),
            )?,
            options.travel_drive,
        )];
        motions.push((
            add_with(
                tx,
                "4",
                "Crab travel",
                "=CRN+GIR+MCC",
                options.travel_circuit(),
                powers.values(options.travel_drive, powers.crab_kw, TRAVEL_SLOW_RATIO),
            )?,
            options.travel_drive,
        ));
        for unit in 1..=units {
            motions.push((
                add_with(
                    tx,
                    &(4 + u32::from(unit)).to_string(),
                    &format!("Hoist unit {unit}"),
                    &format!("=CRN+HU{unit}+CTL"),
                    options.hoist_circuit(),
                    powers.values(options.hoist_drive, powers.hoist_kw, HOIST_SLOW_RATIO),
                )?,
                options.hoist_drive,
            ));
        }
        connect_supply(tx, supply, main, &motions)?;
        mount_in_the_field(tx)?;
        // The cover pages open the set (page 00, ahead of the drawing).
        add_generated_pages(
            tx,
            &[GeneratedPageSpec {
                generator: novo_core::FRONT_GENERATOR.into(),
                name: "00".into(),
                title: "Front matter".into(),
            }],
        )?;
        let front = tx
            .project()
            .pages()
            .find(|p| matches!(&p.kind, PageKind::Generated { generator } if generator == novo_core::FRONT_GENERATOR))
            .map(|p| p.id);
        if let Some(front) = front {
            tx.update::<Page>(front, |p| {
                p.properties
                    .insert(novo_core::PAGE_ORDER.into(), Value::Int(0));
            })?;
        }
        // The limit switches stand on the crane, not on a cabinet plate.
        let switches: Vec<_> = {
            let project = tx.project();
            project
                .devices()
                .filter(|d| {
                    project
                        .symbols_of_device(d.id)
                        .iter()
                        .any(|s| s.symbol.0.contains("/position_"))
                })
                .map(|d| d.id)
                .collect()
        };
        for id in switches {
            tx.set_property(
                id,
                novo_layout::site::SITE_KEY,
                Some(Value::Text("field".into())),
            )?;
        }
        tx.set_info(|info| {
            info.name = CRANE_TEMPLATE_NAME.into();
            info.description = DESCRIPTION.into();
            info.rules = novo_core::ProjectRules::recommended();
            let text = |v: &str| Value::Text(v.into());
            info.properties
                .insert(front_keys::ISSUE_DATE.into(), text(today));
            info.properties
                .insert(front_keys::KIND.into(), text("crane"));
            info.properties
                .insert(front_keys::CONTROL.into(), text("48 V AC"));
            info.properties.insert(
                novo_checks::calc_view::inputs::SUPPLY_VOLTAGE_V.into(),
                400.0.into(),
            );
        })
    })?;
    Ok(changes)
}

/// Limit switches sit on the machine and push buttons on the pendant, so neither takes room on a
/// cabinet's mounting plate.
fn mount_in_the_field(tx: &mut Tx<'_>) -> ModelResult<()> {
    let project = tx.project();
    let field: BTreeSet<_> = project
        .symbols()
        .filter(|s| {
            s.symbol.0.starts_with("iec/operators/")
                || s.symbol.0.starts_with("iec/contacts/position_")
        })
        .filter_map(|s| s.device())
        .collect();
    for device in field {
        tx.update::<Device>(device, |d| {
            d.properties
                .insert("mounting_site".into(), Value::Text("field".into()));
        })?;
    }
    Ok(())
}

/// The mains into the crane and the connections between its pages: the transformer on two
/// phases behind the main switch, the main switch on all three, and behind the main contactor the motion pages. Their
/// control is fed through the main contactor's contact, so the emergency stop takes it too.
fn connect_supply(
    tx: &mut Tx<'_>,
    supply: novo_core::PageId,
    main: novo_core::PageId,
    motions: &[(novo_core::PageId, Drive)],
) -> ModelResult<()> {
    const CONTROL: &str = "CRANE-48V";
    const RETURN: &str = "CRANE-0V";
    const RELEASED: &str = "CRANE-48V-MAIN";
    const BEHIND: [&str; 3] = ["CRANE-L1", "CRANE-L2", "CRANE-L3"];
    const SWITCHED: [&str; 2] = ["CRANE-SW-L1", "CRANE-SW-L3"];
    let mains = Mains::add(tx)?;
    let mut kit = Kit::new(tx, supply);
    let mut sheet = Sheet {
        kit: &mut kit,
        page: supply,
    };
    // Behind the main switch: with the switch off the control circuit is dead.
    sheet.bring_down_from(SWITCHED[0], "", "fuse_2p", "1", 20.0)?;
    sheet.bring_down(SWITCHED[1], "", "fuse_2p", "3")?;
    sheet.take_down(RETURN, "", "transformer_1ph_coil", "L-")?;
    sheet.take_down(CONTROL, "", "mcb_1p", "2")?;

    kit.on(main);
    let mut sheet = Sheet {
        kit: &mut kit,
        page: main,
    };
    for (i, (up, down)) in [("1", "2"), ("3", "4"), ("5", "6")].into_iter().enumerate() {
        sheet.phase(&mains, i, "", "main_switch_3p", up)?;
        // Each name stands left of its point, so it runs under the shorter wires left of it.
        sheet.take_down_to(BEHIND[i], "", "main_3p", down, 12.0 + 8.0 * i as f64)?;
    }
    // The transformer's two phases, tapped on the outer poles so the taps clear the other wires.
    // The second name stands left of its point: far enough right to clear the three poles.
    for (name, pin, aside) in [(SWITCHED[0], "2", -8.0), (SWITCHED[1], "6", 24.0)] {
        sheet.take_aside(name, "", "main_switch_3p", pin, aside)?;
    }
    sheet.bring_down(CONTROL, "", "mcb_1p", "1")?;
    sheet.take_down(RETURN, "", "coils/contactor", "A2")?;
    sheet.take_down(RETURN, "", "lamp_green", "X2")?;
    // Behind the main contactor's auxiliary contact 23-24, beside the lamp it also feeds: the node is
    // live exactly while the contactor is in.
    let contact = sheet.pin("", "contacts/no", "24")?;
    let released = sheet
        .kit
        .ip(RELEASED, (contact.2.x + 40.0, contact.2.y + 12.0), false);
    sheet.kit.wire_via(
        (released, "1"),
        (contact.0, "24"),
        &[(contact.2.x + 40.0, contact.2.y)],
    );

    for &(page, drive) in motions {
        kit.on(page);
        let mut sheet = Sheet {
            kit: &mut kit,
            page,
        };
        for (i, name) in ["1", "3", "5"].into_iter().enumerate() {
            // The phases start at three heights, the first highest, so their names stay apart.
            let rise = 28.0 - 8.0 * i as f64;
            sheet
                .bring_down_from(BEHIND[i], "", "protection/mcb_3p", name, rise)
                .or_else(|_| {
                    sheet.bring_down_from(BEHIND[i], "", "motor_protection_breaker", name, rise)
                })?;
        }
        sheet.earth(&mains, "", "terminal_pe", "1")?;
        match drive {
            Drive::Frequency => {
                // The brake breaker's supply, the converter's ready contact and the two coils.
                sheet.bring_down_from(BEHIND[0], "", "protection/mcb_2p", "1", 20.0)?;
                sheet.bring_down(BEHIND[1], "", "protection/mcb_2p", "3")?;
                sheet.bring_down(RELEASED, "", "device_pin", "RA")?;
                let project = sheet.kit.tx().project();
                let coils: Vec<(String, Vec<String>)> = project
                    .symbols()
                    .filter(|s| s.page == page && s.symbol.0.ends_with("coils/contactor"))
                    .filter_map(|s| {
                        let tag = project.device(s.device()?)?.tag.to_string();
                        let open = s
                            .pins
                            .iter()
                            .enumerate()
                            .filter(|(i, _)| {
                                let e = novo_core::Endpoint::pin(s.id, *i as u16);
                                !project.wires().any(|w| w.from == e || w.to == e)
                            })
                            .map(|(_, p)| p.name.clone())
                            .collect();
                        Some((tag, open))
                    })
                    .collect();
                for (tag, open) in coils {
                    for name in open {
                        if name == "A1" {
                            sheet.bring_down(RELEASED, &tag, "coils/contactor", &name)?;
                        } else {
                            sheet.take_down(RETURN, &tag, "coils/contactor", &name)?;
                        }
                    }
                }
            }
            Drive::TwoSpeed => {
                sheet.bring_down(RELEASED, "", "mcb_1p", "1")?;
                sheet.bring_down(RETURN, "", "terminal_n", "1")?;
            }
        }
    }
    let pages: Vec<novo_core::PageId> = motions.iter().map(|m| m.0).collect();
    super::restart::add(&mut kit, main, &pages)?;
    novo_numbering::number_new_wires(tx)?;
    Ok(())
}

/// The circuits of the standard library by name, each adopted into the
/// project once and then placed on as many pages as needed.
#[derive(Default)]
pub(super) struct Circuits {
    adopted: Vec<(String, novo_core::BlockDefinitionId)>,
    /// The library, built on the first circuit asked for.
    library: Option<Vec<(String, novo_parts::MacroFile)>>,
}

impl Circuits {
    /// Places circuit `name` at the top left of `page`.
    pub(super) fn place(
        &mut self,
        tx: &mut Tx<'_>,
        page: novo_core::PageId,
        name: &str,
    ) -> ModelResult<()> {
        self.place_at(tx, page, name, Point::new(20.0, 20.0))
    }

    /// Places circuit `name` with its origin at `at` on `page`.
    pub(super) fn place_at(
        &mut self,
        tx: &mut Tx<'_>,
        page: novo_core::PageId,
        name: &str,
        at: Point,
    ) -> ModelResult<()> {
        self.place_with(tx, page, name, at, Vec::new())
    }

    /// [`Circuits::place_at`] with parameter values that replace the circuit's defaults.
    pub(super) fn place_with(
        &mut self,
        tx: &mut Tx<'_>,
        page: novo_core::PageId,
        name: &str,
        at: Point,
        values: Vec<(String, Value)>,
    ) -> ModelResult<()> {
        let id = match self.adopted.iter().find(|(n, _)| n == name) {
            Some((_, id)) => *id,
            None => {
                if self.library.is_none() {
                    self.library = Some(circuit_library().map_err(|e| ModelError::Refused {
                        what: "Circuit library".into(),
                        reason: e.to_string(),
                    })?);
                }
                let file = self
                    .library
                    .iter()
                    .flatten()
                    .find(|(_, f)| f.name == name)
                    .map(|(_, f)| f.clone())
                    .ok_or_else(|| ModelError::Refused {
                        what: "Circuit library".into(),
                        reason: format!("no circuit named \"{name}\""),
                    })?;
                let id = tx.adopt_block_definition(file.definition)?;
                self.adopted.push((name.to_owned(), id));
                id
            }
        };
        let instance = tx.place_block(id, page, at, values)?;
        // Whatever the circuit was drawn on, it lands on the grid.
        let members: Vec<novo_core::AnyId> = tx
            .project()
            .block_instance(instance)
            .map(|i| i.members.iter().map(|m| m.actual).collect())
            .unwrap_or_default();
        novo_editor::edit::snap_to_grid(tx, &members, novo_symbols::GRID)?;
        // A supply or transformer of the circuit names its outputs like one drawn by hand.
        let symbols: Vec<novo_core::SymbolId> = members
            .iter()
            .filter_map(|m| match m {
                novo_core::AnyId::Symbol(s) => Some(*s),
                _ => None,
            })
            .collect();
        let catalog = novo_editor::Catalog::builtin();
        novo_editor::sources::declare_symbols(tx, &catalog, &symbols)?;
        novo_editor::sources::refresh(tx, &catalog)?;
        // The circuit's wires carry numbers from the project's scheme, like wires drawn by hand.
        novo_numbering::number_new_wires(tx)?;
        Ok(())
    }
}

#[cfg(test)]
mod title_block {
    use super::*;

    /// The standard title block of an A3 sheet in mm, left and top edge (140 by 36 inside a 10 mm
    /// frame margin).
    const LEFT: f64 = 270.0;
    const TOP: f64 = 251.0;

    /// Every symbol origin and wire end or bend of every page that lies under the title block.
    fn under(options: CraneOptions) -> Vec<String> {
        let mut doc = Document::default();
        build_crane_template_on(&mut doc, "2026-01-02", options).unwrap();
        let project = doc.project();
        let page = |id| project.page(id).map_or(String::new(), |p| p.title.clone());
        let mut out = Vec::new();
        for s in project.symbols() {
            let at = s.placement.origin;
            if at.x >= LEFT && at.y >= TOP {
                out.push(format!(
                    "{}: symbol {} at {},{}",
                    page(s.page),
                    s.symbol.0,
                    at.x,
                    at.y
                ));
            }
        }
        for w in project.wires() {
            let ends = [w.from, w.to].map(|e| project.endpoint_position(e));
            for at in ends.into_iter().flatten().chain(w.route.iter().copied()) {
                if at.x >= LEFT && at.y >= TOP {
                    out.push(format!("{}: wire at {},{}", page(w.page), at.x, at.y));
                }
            }
        }
        out
    }

    #[test]
    fn no_crane_template_page_is_drawn_under_the_title_block() {
        let mut found = BTreeSet::new();
        for hoist_drive in [Drive::TwoSpeed, Drive::Frequency] {
            for travel_drive in [Drive::TwoSpeed, Drive::Frequency] {
                let options = CraneOptions {
                    hoist_units: 1,
                    hoist_drive,
                    travel_drive,
                };
                found.extend(under(options));
            }
        }
        assert_eq!(found, BTreeSet::new());
    }
}
