//! The pump station and motor control centre project templates
//! (File > Templates and examples > Pump station / Motor control centre). Like
//! the crane template they start a project with a plant-shaped structure
//! tree, drawing pages filed under it with a circuit from the standard
//! circuit library (docs/CIRCUIT-LIBRARY.md) on each, and the cover pages as
//! one generated "Front matter" page. The New project window picks the size:
//! pumps or feeders, and whether each pump gets a thermistor relay or each
//! feeder reverses. Generic knowledge only; ratings are left for the project.

use novo_core::{
    ChangeSet, DeviceTag, Document, Page, PageKind, Point, Result as ModelResult, Rotation, Tx,
    Value,
};
use novo_reports::{GeneratedPageSpec, add_generated_pages, front_keys};

use super::crane::Circuits;
use super::supply::{self, Mains, Page as Sheet};
use crate::gallery::kit::{End, Kit};

/// Which plant the template builds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plant {
    PumpStation,
    ControlCentre,
}

impl Plant {
    /// What a project from this template is called until it is renamed.
    pub fn project_name(self) -> &'static str {
        match self {
            Plant::PumpStation => "New pump station project",
            Plant::ControlCentre => "New motor control centre project",
        }
    }

    /// The window title and the heading of the count choice.
    pub fn window_title(self) -> &'static str {
        match self {
            // Short enough for a docked pane's header (PW-C-057).
            Plant::ControlCentre => "New MCC project",
            Plant::PumpStation => self.project_name(),
        }
    }

    pub fn count_label(self) -> &'static str {
        match self {
            Plant::PumpStation => "Pumps",
            Plant::ControlCentre => "Motor feeders",
        }
    }

    pub fn max_count(self) -> u8 {
        match self {
            Plant::PumpStation => 4,
            Plant::ControlCentre => 8,
        }
    }

    pub fn extra_label(self) -> &'static str {
        match self {
            Plant::PumpStation => "Thermistor relay on each pump motor",
            Plant::ControlCentre => "Reversing feeders (contactor pair)",
        }
    }

    /// The `project.kind` value the cover pages read.
    fn kind(self) -> &'static str {
        match self {
            Plant::PumpStation => "pump",
            Plant::ControlCentre => "mcc",
        }
    }

    fn root(self) -> &'static str {
        match self {
            Plant::PumpStation => "=PMP",
            Plant::ControlCentre => "=MCC",
        }
    }

    fn description(self) -> &'static str {
        match self {
            Plant::PumpStation => "Pump station: control cabinet, pump motors and field devices.",
            Plant::ControlCentre => {
                "Motor control centre: incoming section, control section and motor feeder sections."
            }
        }
    }
}

/// What the New project window asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlantOptions {
    pub plant: Plant,
    /// Pumps or feeders, 1 to [`Plant::max_count`].
    pub count: u8,
    /// Pump station: thermistor relay per pump. Control centre: reversing
    /// feeders.
    pub extra: bool,
    /// Pump station: each pump on a frequency drive instead of direct on
    /// line. Not used by the control centre.
    pub frequency: bool,
}

impl PlantOptions {
    pub fn new(plant: Plant) -> Self {
        PlantOptions {
            plant,
            count: match plant {
                Plant::PumpStation => 2,
                Plant::ControlCentre => 4,
            },
            extra: false,
            frequency: false,
        }
    }
}

const CONTROL_SUPPLY: &str = "Control supply 48 V AC and 24 V DC";
const PUMP_FEEDER_FREQUENCY: &str = "Pump feeder frequency controlled";
const PUMP_LEVEL_CONTROL: &str = "Pump level control with dry-run protection";
const FEEDER_DOL: &str = "Motor feeder DOL";
const FEEDER_REVERSING: &str = "Motor feeder reversing";
const THERMISTOR: &str = "Motor thermistor relay";

fn tag(text: &str) -> DeviceTag {
    DeviceTag::parse(text).expect("the template tags are valid")
}

/// The structure nodes: (tag, description, enclosure).
fn nodes(options: PlantOptions) -> Vec<(String, String, bool)> {
    let n = |t: &str, d: &str, e: bool| (t.to_owned(), d.to_owned(), e);
    let mut out = Vec::new();
    match options.plant {
        Plant::PumpStation => {
            out.push(n("=PMP", "Pump station", false));
            out.push(n("=PMP+CAB", "Pump control cabinet", true));
            for i in 1..=options.count {
                out.push((format!("=PMP+PM{i}"), format!("Pump {i}"), false));
            }
            out.push(n("=PMP+FLD", "Field devices", false));
            out.push(n("=PMP+FLD+LVL", "Level and float switches", false));
            out.push(n("=PMP+FLD+PRS", "Pressure transmitter", false));
            out.push(n("=PMP+FLD+FLW", "Flow meter", false));
        }
        Plant::ControlCentre => {
            out.push(n("=MCC", "Motor control centre", false));
            out.push(n("=MCC+INC", "Incoming section", true));
            out.push(n("=MCC+CTL", "Control section", true));
            for i in 1..=options.count {
                out.push((format!("=MCC+F{i}"), format!("Feeder section {i}"), true));
            }
            out.push(n("=MCC+FLD", "Motors and field devices", false));
            for i in 1..=options.count {
                out.push((format!("=MCC+FLD+M{i}"), format!("Motor {i}"), false));
            }
        }
    }
    out
}

/// The mains into the plant and the connections between its pages. The control supply takes two
/// phases and gives 24 V DC to the controls; each feeder takes all three. A pump is run by the
/// level relays; a motor control centre feeder gets a stop and a start button with a holding
/// contact.
fn connect_supply(
    tx: &mut Tx<'_>,
    options: PlantOptions,
    supply: novo_core::PageId,
    levels: Option<novo_core::PageId>,
    feeders: &[novo_core::PageId],
) -> ModelResult<()> {
    const CONTROL: &str = "PLANT-24V";
    const RETURN: &str = "PLANT-0V";
    let mains = Mains::add(tx)?;
    let mut kit = Kit::new(tx, supply);
    let mut sheet = Sheet {
        kit: &mut kit,
        page: supply,
    };
    sheet.phase(&mains, 0, "-F1", "fuse_2p", "1")?;
    sheet.phase(&mains, 1, "-F1", "fuse_2p", "3")?;
    sheet.earth(&mains, "", "terminal_pe", "1")?;
    // Aside: the breaker under the supply's other pole is where the name would go.
    sheet.take_aside(RETURN, "-G1", "power_supply_dc", "L-", 20.0)?;
    let psu = sheet.pin("-G1", "power_supply_dc", "L-")?.0;
    let psu = sheet
        .kit
        .tx()
        .project()
        .symbol(psu)
        .and_then(|s| s.device());
    if let Some(psu) = psu {
        sheet.kit.current_limited_device(psu);
    }
    sheet.take_down(CONTROL, "-F3", "mcb_1p", "2")?;
    if let Some(page) = levels {
        kit.on(page);
        let mut sheet = Sheet {
            kit: &mut kit,
            page,
        };
        sheet.bring_down(CONTROL, "", "mcb_1p", "1")?;
        for relay in ["-K1", "-K2"] {
            sheet.take_down(RETURN, relay, "coils/relay", "A2")?;
        }
    }
    for (index, &page) in feeders.iter().enumerate() {
        kit.on(page);
        let mut sheet = Sheet {
            kit: &mut kit,
            page,
        };
        for (i, name) in ["1", "3", "5"].into_iter().enumerate() {
            sheet.phase(&mains, i, "", "motor_protection_breaker", name)?;
        }
        sheet.earth(&mains, "", "terminal_pe", "1")?;
        match options.plant {
            Plant::PumpStation => {
                let coil = if options.frequency {
                    "coils/relay"
                } else {
                    "coils/contactor"
                };
                let zero =
                    pump_run_contact(&mut sheet, index, coil, options.extra, CONTROL, RETURN)?;
                if options.frequency {
                    drive_fault_lamp(&mut sheet, index, zero)?;
                }
                if options.extra {
                    sheet.bring_down(CONTROL, "", "mcb_1p", "1")?;
                    sheet.take_down(RETURN, "", "coils/relay", "A2")?;
                }
            }
            Plant::ControlCentre => {
                let cabinet = format!("{}+F{}", options.plant.root(), index + 1);
                if options.extra {
                    start_stop(&mut sheet, &cabinet, 1, "21", "coils/contactor", CONTROL)?;
                    start_stop(&mut sheet, &cabinet, 2, "21", "coils/contactor", CONTROL)?;
                } else {
                    start_stop(&mut sheet, &cabinet, 1, "A1", "coils/contactor", CONTROL)?;
                }
                // Each contactor coil and its release relay share one return point.
                let pairs = [("-K1", "-K3"), ("-K2", "-K4")];
                for (coil, relay) in pairs.into_iter().take(if options.extra { 2 } else { 1 }) {
                    let k = sheet.pin(coil, "coils/contactor", "A2")?;
                    let r = sheet.pin(relay, "coils/relay", "A2")?;
                    let down = k.2.y + 12.0;
                    let ip = sheet.kit.ip(RETURN, (k.2.x, down), false);
                    sheet.kit.wire((k.0, "A2"), (ip, "1"));
                    sheet.kit.wire_via((r.0, "A2"), (ip, "1"), &[(r.2.x, down)]);
                }
            }
        }
    }
    for node in [CONTROL, RETURN] {
        supply::pair_up(&mut kit, supply, node)?;
    }
    novo_numbering::number_new_wires(tx)?;
    Ok(())
}

/// The contact of the level relay that runs pump `index`: the duty relay for the odd pumps, the
/// high level relay for the even ones. With a thermistor relay, its contact stands in the run
/// command too, so a hot winding stops the pump and lights the trip lamp.
fn pump_run_contact(
    sheet: &mut Sheet<'_, '_, '_>,
    index: usize,
    symbol: &str,
    thermistor: bool,
    control: &str,
    ret: &str,
) -> ModelResult<(novo_core::SymbolId, Point)> {
    let coil = sheet.pin("", symbol, "A1")?;
    let (x, y) = (coil.2.x, coil.2.y);
    let relay = if index.is_multiple_of(2) {
        "-K1"
    } else {
        "-K2"
    };
    let first = 2 + index / 2;
    let names = [format!("{first}3"), format!("{first}4")];
    let device = format!("=PMP+CAB{relay}");
    // With the thermistor contact in the column, the run contact stands higher and to its left.
    let (cx, cy) = if thermistor {
        (x - 4.0, y - 68.0)
    } else {
        (x, y - 40.0)
    };
    let contact = sheet
        .kit
        .put_child("iec/contacts/no", (cx, cy), &device, &names);
    let ip = sheet.kit.ip(control, (cx, cy - 8.0), true);
    sheet.kit.wire((ip, "1"), (contact, &names[0]));
    // The coil's own 0 V point: the thermistor relay on this page has an A2 too.
    let a2 = sheet
        .kit
        .tx()
        .project()
        .symbol(coil.0)
        .and_then(|s| s.pins.iter().position(|p| p.name == "A2"))
        .and_then(|i| {
            let end = novo_core::Endpoint::pin(coil.0, i as u16);
            sheet.kit.tx().project().endpoint_position(end)
        })
        .ok_or_else(|| refused("the pump's coil has no A2"))?;
    let zero = Point::new(a2.x, a2.y + 12.0);
    let point = sheet.kit.ip(ret, (zero.x, zero.y), false);
    sheet.kit.wire((point, "1"), (coil.0, "A2"));
    if !thermistor {
        sheet.kit.wire((contact, &names[1]), (coil.0, "A1"));
        return Ok((point, zero));
    }
    // The evaluation relay's change-over moves from beside the relay into the run command.
    let (placed, relay) = thermistor_contact(sheet)?;
    sheet.kit.tx.remove(placed)?;
    let points = ["11", "12", "14"].map(str::to_owned);
    let trip = sheet.kit.put_child(
        "iec/contacts/changeover",
        (x - 4.0, y - 20.0),
        &relay,
        &points,
    );
    sheet
        .kit
        .tx
        .update::<novo_core::SymbolInstance>(trip, |s| {
            s.placement.rotation = Rotation::R180;
        })?;
    sheet.kit.wire((contact, &names[1]), (trip, "11"));
    sheet.kit.wire((trip, "14"), (coil.0, "A1"));
    let lamp = sheet.kit.put(
        "iec/signalling/lamp_red",
        (x + 16.0, y - 8.0),
        &format!("=PMP+CAB-H{}", index * 2 + 1),
    );
    sheet.kit.wire_via(
        (trip, "12"),
        (lamp, "X1"),
        &[(x - 8.0, y - 12.0), (x + 16.0, y - 12.0)],
    );
    lamp_return(sheet, lamp, x + 16.0, (point, zero));
    Ok((point, zero))
}

/// The thermistor relay's change-over contact on the sheet, and the relay's tag.
fn thermistor_contact(sheet: &Sheet<'_, '_, '_>) -> ModelResult<(novo_core::SymbolId, String)> {
    let project = sheet.kit.tx().project();
    project
        .symbols()
        .filter(|s| s.page == sheet.page && s.symbol.0.ends_with("contacts/changeover"))
        .find_map(|s| {
            let device = project.device(s.device()?)?;
            Some((s.id, device.tag.to_string()))
        })
        .ok_or_else(|| refused("the thermistor relay has no change-over contact on the page"))
}

fn refused(reason: &str) -> novo_core::ModelError {
    novo_core::ModelError::Refused {
        what: "New from template".into(),
        reason: reason.into(),
    }
}

/// The drive's fault relay lights a lamp: fed from the run command's supply point, back to 0 V
/// at the coil's.
fn drive_fault_lamp(
    sheet: &mut Sheet<'_, '_, '_>,
    index: usize,
    zero: (novo_core::SymbolId, Point),
) -> ModelResult<()> {
    let ra = sheet.pin("", "device_pin", "RA")?;
    let rc = sheet.pin("", "device_pin", "RC")?;
    let supply = sheet.pin("", "interruption_point", "1")?;
    sheet
        .kit
        .wire_via((supply.0, "1"), (ra.0, "RA"), &[(ra.2.x, supply.2.y)]);
    // Beside the fault contact, level with the trip lamp, clear of the 0 V run below.
    let at = Point::new(rc.2.x + 16.0, zero.1.y - 36.0);
    let lamp = sheet.kit.put(
        "iec/signalling/lamp_red",
        (at.x, at.y),
        &format!("=PMP+CAB-H{}", index * 2 + 2),
    );
    sheet.kit.wire_via(
        (rc.0, "RC"),
        (lamp, "X1"),
        &[(rc.2.x, at.y - 4.0), (at.x, at.y - 4.0)],
    );
    lamp_return(sheet, lamp, at.x, zero);
    Ok(())
}

/// From a lamp at `x` down to the 0 V point under the pump's coil.
fn lamp_return(
    sheet: &mut Sheet<'_, '_, '_>,
    lamp: novo_core::SymbolId,
    x: f64,
    (point, zero): (novo_core::SymbolId, Point),
) {
    sheet
        .kit
        .wire_via((lamp, "X2"), (point, "1"), &[(x, zero.y)]);
}

/// A stop button, a start button and the contactor's holding contact, from the control node to the
/// contactor `number` of a feeder: to its coil, or (reversing) to the interlock contact before it.
fn start_stop(
    sheet: &mut Sheet<'_, '_, '_>,
    cabinet: &str,
    number: u32,
    entry: &str,
    symbol: &str,
    control: &str,
) -> ModelResult<()> {
    let k = format!("-K{number}");
    // The reversing circuit's interlock contacts belong to the other contactor.
    let to = if entry == "21" {
        let other = format!("-K{}", 3 - number);
        sheet.pin(&other, "contacts/nc", "21")?
    } else {
        sheet.pin(&k, symbol, entry)?
    };
    let x = to.2.x + if number == 2 { 16.0 } else { 0.0 };
    let top = to.2.y - 56.0;
    let stop = sheet.kit.put(
        "iec/operators/pushbutton_nc",
        (x, top + 6.0),
        &format!("{cabinet}-S{}", number * 2 - 1),
    );
    let start = sheet.kit.put(
        "iec/operators/pushbutton_no",
        (x, top + 26.0),
        &format!("{cabinet}-S{}", number * 2),
    );
    let hold_names = if number == 1 {
        ["13".to_owned(), "14".to_owned()]
    } else {
        ["43".to_owned(), "44".to_owned()]
    };
    let hold = sheet.kit.put_child(
        "iec/contacts/no",
        (x + 12.0, top + 26.0),
        &format!("{cabinet}{k}"),
        &hold_names,
    );
    // The start release relay: it comes in only while the start button is up, and the control rung
    // runs through its make contact. A trip, a lost supply or the stop button (its second contact)
    // drops it, so a button kept pressed or stuck starts nothing.
    let ready = format!("{cabinet}-K{}", number + 2);
    // Reversing: clear of the other direction's holding contact.
    let aside = if entry == "21" { 68.0 } else { 56.0 };
    let release_x = to.2.x + aside + 40.0 * f64::from(number - 1);
    let coil = sheet
        .kit
        .put("iec/coils/relay", (release_x, top + 56.0), &ready);
    let run_names = ["13".to_owned(), "14".to_owned()];
    let run = sheet
        .kit
        .put_child("iec/contacts/no", (x, top - 14.0), &ready, &run_names);
    let ip = sheet.kit.ip(control, (x, top - 16.0), true);
    sheet.kit.wire((ip, "1"), (run, &run_names[0]));
    sheet.kit.wire((run, &run_names[1]), (stop, "11"));
    let breaker = sheet.breaker_tag()?;
    let aux_names = [format!("{number}3"), format!("{number}4")];
    let aux = sheet.kit.put_child(
        "iec/contacts/no",
        (release_x, top - 12.0),
        &breaker,
        &aux_names,
    );
    let stopping_names = ["21".to_owned(), "22".to_owned()];
    let stopping = sheet.kit.put_child(
        "iec/contacts/nc",
        (release_x, top + 8.0),
        &format!("{cabinet}-S{}", number * 2 - 1),
        &stopping_names,
    );
    let released_names = ["21".to_owned(), "22".to_owned()];
    let released = sheet.kit.put_child(
        "iec/contacts/nc",
        (release_x, top + 32.0),
        &format!("{cabinet}-S{}", number * 2),
        &released_names,
    );
    let own_names = ["23".to_owned(), "24".to_owned()];
    let own = sheet.kit.put_child(
        "iec/contacts/no",
        (release_x + 20.0, top + 32.0),
        &ready,
        &own_names,
    );
    // Both rungs leave the one control point of the page.
    sheet
        .kit
        .wire_via((ip, "1"), (aux, &aux_names[0]), &[(release_x, top - 16.0)]);
    let fork = sheet.kit.junction((release_x, top + 28.0));
    let join = sheet.kit.junction((release_x, top + 50.0));
    sheet
        .kit
        .wire((aux, &aux_names[1]), (stopping, &stopping_names[0]));
    sheet.kit.link(
        End::Pin((stopping, &stopping_names[1])),
        End::Junction(fork),
        &[],
    );
    sheet.kit.link(
        End::Junction(fork),
        End::Pin((released, &released_names[0])),
        &[],
    );
    sheet.kit.link(
        End::Junction(fork),
        End::Pin((own, &own_names[0])),
        &[(release_x + 20.0, top + 28.0)],
    );
    sheet.kit.link(
        End::Pin((released, &released_names[1])),
        End::Junction(join),
        &[],
    );
    sheet.kit.link(
        End::Pin((own, &own_names[1])),
        End::Junction(join),
        &[(release_x + 20.0, top + 50.0)],
    );
    sheet
        .kit
        .link(End::Junction(join), End::Pin((coil, "A1")), &[]);
    // The holding contact stands beside the start button, joined to it above and below.
    let (above, below) = (top + 24.0, top + 46.0);
    let fork = sheet.kit.junction((x, above));
    let join = sheet.kit.junction((x, below));
    sheet
        .kit
        .link(End::Pin((stop, "12")), End::Junction(fork), &[]);
    sheet
        .kit
        .link(End::Junction(fork), End::Pin((start, "13")), &[]);
    sheet.kit.link(
        End::Junction(fork),
        End::Pin((hold, &hold_names[0])),
        &[(x + 12.0, above)],
    );
    sheet
        .kit
        .link(End::Pin((start, "14")), End::Junction(join), &[]);
    sheet.kit.link(
        End::Pin((hold, &hold_names[1])),
        End::Junction(join),
        &[(x + 12.0, below)],
    );
    sheet
        .kit
        .link(End::Junction(join), End::Pin((to.0, &to.1)), &[]);
    Ok(())
}

/// Builds the template into a project that has only its empty first page.
/// `today` is the issue date the cover pages start with.
pub fn build_plant_template_on(
    doc: &mut Document,
    today: &str,
    options: PlantOptions,
) -> ModelResult<ChangeSet> {
    let options = PlantOptions {
        count: options.count.clamp(1, options.plant.max_count()),
        ..options
    };
    let root = options.plant.root();
    let ((), changes) = doc.transact("New from template", |tx: &mut Tx<'_>| {
        let empty: Vec<_> = tx.project().pages().map(|p| p.id).collect();
        for page in empty {
            tx.delete_page(page)?;
        }
        for (t, description, enclosure) in nodes(options) {
            tx.add_structure(tag(&t), description, enclosure)?;
        }
        let mut circuits = Circuits::default();
        let page_of = |tx: &mut Tx<'_>, name: u32, title: &str, structure: &str| {
            let page = tx.add_page(name.to_string())?;
            tx.update::<Page>(page, |p| {
                p.title = title.into();
                p.structure = tag(structure);
            })?;
            Ok::<_, novo_core::ModelError>(page)
        };
        let control = match options.plant {
            Plant::PumpStation => format!("{root}+CAB"),
            Plant::ControlCentre => format!("{root}+CTL"),
        };
        let page = page_of(tx, 1, "Control supply", &control)?;
        // High enough that the rows of 0 V and 24 V points stay above the title block.
        circuits.place_at(tx, page, CONTROL_SUPPLY, Point::new(20.0, 4.0))?;
        let supply = page;
        let mut levels = None;
        let mut feeders = Vec::new();
        // The pumps' run requests come from the level control: one page for
        // the float switches and the duty and standby relays.
        let mut next = 2;
        if options.plant == Plant::PumpStation {
            let page = page_of(tx, next, "Level control", &control)?;
            circuits.place(tx, page, PUMP_LEVEL_CONTROL)?;
            levels = Some(page);
            next += 1;
        }
        for i in 1..=options.count {
            let name = next + u32::from(i) - 1;
            match options.plant {
                Plant::PumpStation => {
                    let page = page_of(
                        tx,
                        name,
                        &format!("Pump {i} feeder and motor protection"),
                        &format!("{root}+CAB"),
                    )?;
                    let feeder = if options.frequency {
                        PUMP_FEEDER_FREQUENCY
                    } else {
                        FEEDER_DOL
                    };
                    // Low enough for the run command's contacts above the coil.
                    circuits.place_at(tx, page, feeder, Point::new(20.0, 60.0))?;
                    feeders.push(page);
                    if options.extra {
                        circuits.place_at(tx, page, THERMISTOR, Point::new(260.0, 60.0))?;
                    }
                }
                Plant::ControlCentre => {
                    let page = page_of(
                        tx,
                        name,
                        &format!("Feeder {i}"),
                        &format!("{root}+F{i}"),
                    )?;
                    let circuit = if options.extra {
                        FEEDER_REVERSING
                    } else {
                        FEEDER_DOL
                    };
                    // The reversing coils sit higher than the direct-on-line one, and the rungs
                    // above them (release relay, stop, start) need the room below the frame.
                    let top = if options.extra { 40.0 } else { 20.0 };
                    circuits.place_at(tx, page, circuit, Point::new(20.0, top))?;
                    feeders.push(page);
                }
            }
        }
        connect_supply(tx, options, supply, levels, &feeders)?;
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
        tx.set_info(|info| {
            info.name = options.plant.project_name().into();
            info.description = options.plant.description().into();
            info.rules = novo_core::ProjectRules::recommended();
            let text = |v: &str| Value::Text(v.into());
            info.properties
                .insert(front_keys::ISSUE_DATE.into(), text(today));
            info.properties
                .insert(front_keys::KIND.into(), text(options.plant.kind()));
            info.properties
                .insert(front_keys::CONTROL.into(), text("48 V AC / 24 V DC"));
            info.properties.insert(
                novo_checks::calc_view::inputs::SUPPLY_VOLTAGE_V.into(),
                400.0.into(),
            );
        })
    })?;
    Ok(changes)
}
