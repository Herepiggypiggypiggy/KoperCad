//! Lesson projects: the advanced end of the circuits track. Each one places
//! a starter macro of the program (`novo_parts::starter_macros`, the same
//! circuits a user places from the macro browser) on a page, feeds its open
//! points from potential feeds, and for a challenge takes one wire out.
//!
//! The circuits are the program's own macros, so a lesson cannot drift from
//! them and they pass the same checks as any placed macro.

use novo_core::{
    AnyId, BlockInstance, BlockInstanceId, DeviceId, Direction, Document, Endpoint, PageId, Pin,
    Placement, Point, PotentialId, PotentialKind, Project, Record, Result, Rotation, SymbolId,
    SymbolRole, Tx, WireId,
};
use novo_editor::edit::draw_wire;
use novo_editor::geometry::Target;
use novo_parts::{MacroFile, starter_macros};

use super::common::{assert_lint, check_file, check_file_up_to};

/// The conveyor-line lesson starts from the drawing without the contactors' contacts and draws them
/// itself (`wire_the_safe_stop`); the safety lessons use the starter macro as it is installed.
const ESTOP_COILS_ONLY: &str = "Emergency stop with safety relay (coils only)";

fn macro_named(name: &str) -> MacroFile {
    if name == ESTOP_COILS_ONLY {
        return novo_parts::estop_relay_lesson_drawing().expect("lesson drawing");
    }
    starter_macros()
        .into_iter()
        .map(|(_, f)| f)
        .find(|f| f.name == name)
        .unwrap_or_else(|| panic!("no starter macro `{name}`"))
}

/// One supply connection: a device (`-F1`) or a library key tail
/// (`terminal_pe`), its pin, and the potential that feeds it.
pub struct Feed {
    pub owner: &'static str,
    pub pin: &'static str,
    pub potential: &'static str,
}

pub const fn feed(owner: &'static str, pin: &'static str, potential: &'static str) -> Feed {
    Feed {
        owner,
        pin,
        potential,
    }
}

fn kind_of(name: &str) -> (PotentialKind, f64) {
    match name {
        "L1" | "L2" | "L3" => (PotentialKind::Line, 400.0),
        "L" => (PotentialKind::Line, 230.0),
        "N" => (PotentialKind::Neutral, 0.0),
        "PE" => (PotentialKind::ProtectiveEarth, 0.0),
        "+24V" => (PotentialKind::DcPositive, 24.0),
        "0V" => (PotentialKind::DcNegative, 0.0),
        other => panic!("no potential `{other}`"),
    }
}

fn potential(tx: &mut Tx<'_>, name: &str) -> Result<PotentialId> {
    if let Some(p) = tx.project().potentials().find(|p| p.name == name) {
        return Ok(p.id);
    }
    let (kind, volts) = kind_of(name);
    let id = tx.add_potential(name, kind)?;
    if volts > 0.0 {
        tx.update::<novo_core::Potential>(id, |p| p.voltage = Some(volts))?;
    }
    Ok(id)
}

/// Which placed macro a tag or key belongs to. `None` searches the project.
pub type Scope = Option<BlockInstanceId>;

/// The symbols that belong to `owner`: a device tag as the macro names it
/// (`-F1`), or the tail of a library key (`terminal_pe`).
fn owner_symbols(project: &Project, scope: Scope, owner: &str) -> Vec<SymbolId> {
    let members: Option<&BlockInstance> = scope.and_then(|i| project.block_instance(i));
    let in_scope = |id: AnyId| members.is_none_or(|m| m.members.iter().any(|x| x.actual == id));
    let devices: Vec<DeviceId> = if owner.starts_with('-') {
        match members {
            Some(m) => {
                let def = project
                    .block_definition(m.definition)
                    .expect("the definition is in the project");
                def.members
                    .iter()
                    .filter_map(|r| match r {
                        Record::Device(d) if d.tag.to_string() == owner => Some(d.id),
                        _ => None,
                    })
                    .filter_map(|template| {
                        m.members.iter().find_map(|x| match (x.template, x.actual) {
                            (AnyId::Device(t), AnyId::Device(a)) if t == template => Some(a),
                            _ => None,
                        })
                    })
                    .collect()
            }
            None => project
                .devices()
                .filter(|d| d.tag.to_string().ends_with(owner))
                .map(|d| d.id)
                .collect(),
        }
    } else {
        Vec::new()
    };
    project
        .symbols()
        .filter(|s| in_scope(AnyId::Symbol(s.id)))
        .filter(|s| {
            if owner.starts_with('-') {
                matches!(s.role, SymbolRole::Device { device, .. } if devices.contains(&device))
            } else {
                s.symbol.0.ends_with(owner)
            }
        })
        .map(|s| s.id)
        .collect()
}

/// The symbol of `owner` that has a pin `pin` nobody else is using yet.
fn find_pin(
    project: &Project,
    scope: Scope,
    owner: &str,
    pin: &str,
    used: &[Endpoint],
) -> (SymbolId, u16) {
    for id in owner_symbols(project, scope, owner) {
        let s = project.symbol(id).expect("symbol");
        for (i, p) in s.pins.iter().enumerate() {
            let end = Endpoint::pin(s.id, i as u16);
            if p.name == pin && !used.contains(&end) {
                return (s.id, i as u16);
            }
        }
    }
    panic!("no free pin {owner}:{pin}");
}

/// The macro placed at `at`, with its open points fed. Returns the placed
/// instance, which scopes later lookups of its tags.
pub fn place_macro(
    tx: &mut Tx<'_>,
    page: PageId,
    name: &str,
    at: (f64, f64),
    feeds: &[Feed],
) -> Result<BlockInstanceId> {
    let file = macro_named(name);
    let placed = novo_workflow::macro_place::place_macro(
        tx,
        file.definition.clone(),
        page,
        Point::new(at.0, at.1),
        &novo_workflow::macro_place::PlaceOptions::default(),
    )?;
    let scope = Some(placed.instance);
    let mut used = Vec::new();
    for f in feeds {
        let (symbol, pin) = find_pin(tx.project(), scope, f.owner, f.pin, &used);
        let end = Endpoint::pin(symbol, pin);
        used.push(end);
        // A pin the macro already wires to a rail junction is fed at that junction: a feed
        // wired to the pin itself would run over the macro's own wire to the junction.
        let end = tx
            .project()
            .wires()
            .find_map(|w| match (w.from == end, w.to == end) {
                (true, _) if matches!(w.to, Endpoint::Junction { .. }) => Some(w.to),
                (_, true) if matches!(w.from, Endpoint::Junction { .. }) => Some(w.from),
                _ => None,
            })
            .unwrap_or(end);
        let pot = potential(tx, f.potential)?;
        let (p, dir) = {
            let s = tx.project().symbol(symbol).expect("symbol");
            (
                tx.project().endpoint_position(end).expect("position"),
                s.pins[usize::from(pin)].direction,
            )
        };
        // The feed sits beyond the pin, on the side the wire leaves.
        let down = matches!(dir, Some(Direction::Down))
            || (dir.is_none() && matches!(f.potential, "N" | "0V"));
        let origin = if down {
            Point::new(p.x, p.y + 6.0 - 8.0)
        } else {
            Point::new(p.x, p.y - 6.0 - 8.0)
        };
        let feed_symbol = tx.place_symbol(
            page,
            "iec/connectivity/potential_feed",
            Placement::at(origin),
            vec![Pin::new("1", 0.0, 8.0)],
            SymbolRole::PotentialFeed { potential: pot },
        )?;
        let from = Endpoint::pin(feed_symbol, 0);
        let a = tx.project().endpoint_position(from).expect("feed pin");
        draw_wire(
            tx,
            page,
            Target::Endpoint(from, a),
            &[],
            Target::Endpoint(end, p),
        )?;
    }
    Ok(placed.instance)
}

/// The macro on its own page, fed.
fn single(title: &str, name: &str, feeds: &[Feed]) -> (Document, BlockInstanceId) {
    let mut doc = Document::new(Project::new(""));
    let mut instance = None;
    doc.transact("place", |tx| {
        let page = tx.add_page("1")?;
        tx.update::<novo_core::Page>(page, |p| p.title = title.into())?;
        instance = Some(place_macro(tx, page, name, (20.0, 20.0), feeds)?);
        Ok(())
    })
    .expect("place");
    (doc, instance.expect("placed"))
}

/// A pin written `(owner, pin)` in a placed macro.
type PinRef<'a> = (&'a str, &'a str);

fn endpoint(project: &Project, scope: Scope, (owner, pin): PinRef<'_>) -> Endpoint {
    let (symbol, index) = find_pin(project, scope, owner, pin, &[]);
    Endpoint::pin(symbol, index)
}

/// The wire joining two pins, if any.
pub fn wire_between(
    project: &Project,
    scope: Scope,
    a: PinRef<'_>,
    b: PinRef<'_>,
) -> Option<WireId> {
    let (ea, eb) = (endpoint(project, scope, a), endpoint(project, scope, b));
    project
        .wires()
        .find(|w| (w.from == ea && w.to == eb) || (w.from == eb && w.to == ea))
        .map(|w| w.id)
}

/// The wires that end on this pin.
fn wires_at(project: &Project, scope: Scope, pin: PinRef<'_>) -> Vec<WireId> {
    let end = endpoint(project, scope, pin);
    project
        .wires()
        .filter(|w| w.from == end || w.to == end)
        .map(|w| w.id)
        .collect()
}

pub fn remove_wire(doc: &mut Document, id: WireId) {
    doc.transact("fault", |tx| tx.remove(id)).expect("remove");
}

/// Draws a wire between two pins, as the wire tool does.
fn connect(doc: &mut Document, scope: Scope, a: PinRef<'_>, b: PinRef<'_>) {
    let (ea, eb) = (
        endpoint(doc.project(), scope, a),
        endpoint(doc.project(), scope, b),
    );
    let Endpoint::Pin { symbol, .. } = ea else {
        panic!("a pin");
    };
    let page = doc.project().symbol(symbol).expect("symbol").page;
    // A far pin the macro already wires to a rail junction is joined at the junction: a second wire
    // to the pin itself would run over the macro's own wire.
    let eb = doc
        .project()
        .wires()
        .find_map(|w| match (w.from == eb, w.to == eb) {
            (true, _) if matches!(w.to, Endpoint::Junction { .. }) => Some(w.to),
            (_, true) if matches!(w.from, Endpoint::Junction { .. }) => Some(w.from),
            _ => None,
        })
        .unwrap_or(eb);
    doc.transact("fix", |tx| {
        let (pa, pb) = (
            tx.project().endpoint_position(ea).expect("a"),
            tx.project().endpoint_position(eb).expect("b"),
        );
        draw_wire(
            tx,
            page,
            Target::Endpoint(ea, pa),
            &[],
            Target::Endpoint(eb, pb),
        )
        .map(|_| ())
    })
    .expect("connect");
}

fn three_phase_feeds() -> Vec<Feed> {
    vec![
        feed("-F1", "1", "L1"),
        feed("-F1", "3", "L2"),
        feed("-F1", "5", "L3"),
        feed("terminal_pe", "1", "PE"),
        feed("-F3", "1", "L"),
        feed("-K1", "A2", "N"),
    ]
}

// ---- Reversing starter -------------------------------------------------

const REVERSING: &str = "reversing-starter";
const REVERSING_WIRE: (PinRef<'static>, PinRef<'static>) = (("-K1", "22"), ("-K2", "A1"));

/// The reversing starter, fed, with the wire from the forward interlock
/// contact to the reverse coil taken out: reverse cannot pull in.
fn reversing_fault() -> Document {
    let (mut doc, scope) = single(
        "Reversing starter",
        "Motor starter reversing",
        &three_phase_feeds(),
    );
    let wire = wire_between(
        doc.project(),
        Some(scope),
        REVERSING_WIRE.0,
        REVERSING_WIRE.1,
    )
    .expect("the interlock wire exists");
    remove_wire(&mut doc, wire);
    doc
}

fn reversing_fixed() -> Document {
    let mut doc = reversing_fault();
    let scope = only_instance(&doc);
    connect(&mut doc, scope, REVERSING_WIRE.0, REVERSING_WIRE.1);
    doc
}

fn only_instance(doc: &Document) -> Scope {
    doc.project().block_instances().next().map(|i| i.id)
}

#[test]
fn reversing_files_are_current() {
    let start = reversing_fault();
    check_file(REVERSING, "project.json", start.project());
    check_file(REVERSING, "finished.json", reversing_fixed().project());
    assert_lint(&[(REVERSING, start.project())]);
}

#[test]
fn the_reversing_fault_is_one_missing_interlock_wire() {
    let (start, fixed) = (reversing_fault(), reversing_fixed());
    assert_eq!(
        start.project().wires().count() + 1,
        fixed.project().wires().count()
    );
    let (a, b) = REVERSING_WIRE;
    assert!(wire_between(start.project(), only_instance(&start), a, b).is_none());
    assert!(wire_between(fixed.project(), only_instance(&fixed), a, b).is_some());
}

// ---- Star-delta starter ------------------------------------------------

const STAR_DELTA: &str = "star-delta-starter";
const STAR_DELTA_WIRE: (PinRef<'static>, PinRef<'static>) = (("-K4", "18"), ("-K3", "21"));

/// The star-delta starter, fed, with the wire from the timer's closing
/// contact to the star contactor's interlock taken out: the delta contactor
/// can never pull in, so the motor stays in star.
fn star_delta_fault() -> Document {
    let (mut doc, scope) = single(
        "Star-delta starter",
        "Star-delta starter",
        &three_phase_feeds(),
    );
    let wire = wire_between(
        doc.project(),
        Some(scope),
        STAR_DELTA_WIRE.0,
        STAR_DELTA_WIRE.1,
    )
    .expect("the delta path wire exists");
    remove_wire(&mut doc, wire);
    doc
}

fn star_delta_fixed() -> Document {
    let mut doc = star_delta_fault();
    let scope = only_instance(&doc);
    connect(&mut doc, scope, STAR_DELTA_WIRE.0, STAR_DELTA_WIRE.1);
    doc
}

#[test]
fn star_delta_files_are_current() {
    let start = star_delta_fault();
    check_file(STAR_DELTA, "project.json", start.project());
    check_file(STAR_DELTA, "finished.json", star_delta_fixed().project());
    assert_lint(&[(STAR_DELTA, start.project())]);
}

#[test]
fn the_star_delta_fault_is_the_delta_path() {
    let (start, fixed) = (star_delta_fault(), star_delta_fixed());
    let (a, b) = STAR_DELTA_WIRE;
    assert!(wire_between(start.project(), only_instance(&start), a, b).is_none());
    assert!(wire_between(fixed.project(), only_instance(&fixed), a, b).is_some());
}

// ---- Emergency stop ----------------------------------------------------

const SAFETY: &str = "safety-circuit";
const SAFETY_WIRE: (PinRef<'static>, PinRef<'static>) = (("-K1", "S21"), ("-S1", "21"));

/// The supply of the safety lessons: the reset loop (the contactors' break contacts, then the reset
/// button) is fed at the first break contact of -K2.
fn safety_feeds() -> Vec<Feed> {
    vec![
        feed("-K1", "A1", "+24V"),
        feed("-K1", "13", "+24V"),
        feed("-K1", "23", "+24V"),
        feed("-K2", "21", "+24V"),
        feed("-K1", "A2", "0V"),
        feed("-K2", "A2", "0V"),
        feed("-K3", "A2", "0V"),
    ]
}

/// The supply of the drawing without the contactors' contacts (the conveyor-line lesson). The
/// reset button's feed is left out there: it is fed through the feedback contacts.
fn safety_feeds_coils_only() -> Vec<Feed> {
    vec![
        feed("-K1", "A1", "+24V"),
        feed("-K1", "13", "+24V"),
        feed("-K1", "23", "+24V"),
        feed("-S2", "13", "+24V"),
        feed("-K1", "A2", "0V"),
        feed("-K2", "A2", "0V"),
        feed("-K3", "A2", "0V"),
    ]
}

/// The two-channel emergency stop on a safety relay, fed with 24 V DC, with
/// channel 2 cut between the relay's S21 and the button's contact 21.
fn safety_fault() -> Document {
    let (mut doc, scope) = single(
        "Emergency stop",
        "Emergency stop with safety relay",
        &safety_feeds(),
    );
    let wire = wire_between(doc.project(), Some(scope), SAFETY_WIRE.0, SAFETY_WIRE.1)
        .expect("the channel 2 wire exists");
    remove_wire(&mut doc, wire);
    doc
}

fn safety_fixed() -> Document {
    let mut doc = safety_fault();
    let scope = only_instance(&doc);
    connect(&mut doc, scope, SAFETY_WIRE.0, SAFETY_WIRE.1);
    doc
}

#[test]
fn safety_files_are_current() {
    let start = safety_fault();
    check_file(SAFETY, "project.json", start.project());
    check_file(SAFETY, "finished.json", safety_fixed().project());
    assert_lint(&[(SAFETY, start.project())]);
}

#[test]
fn the_safety_fault_cuts_channel_two() {
    let (start, fixed) = (safety_fault(), safety_fixed());
    let (a, b) = SAFETY_WIRE;
    assert!(wire_between(start.project(), only_instance(&start), a, b).is_none());
    assert!(wire_between(fixed.project(), only_instance(&fixed), a, b).is_some());
}

// ---- Crane hoist -------------------------------------------------------

const CRANE: &str = "crane-hoist";

/// The crane hoist, fed, with the wire from the up contactor's auxiliary
/// contact to the brake taken out: going up, the brake stays locked.
fn crane_fault() -> Document {
    let (mut doc, scope) = single("Crane hoist", "Crane hoist up/down", &three_phase_feeds());
    let wires = wires_at(doc.project(), Some(scope), ("-K1", "14"));
    assert_eq!(wires.len(), 1, "one wire leaves the up auxiliary contact");
    remove_wire(&mut doc, wires[0]);
    doc
}

fn crane_fixed() -> Document {
    let mut doc = crane_fault();
    let scope = only_instance(&doc);
    connect(&mut doc, scope, ("-K1", "14"), ("-K2", "14"));
    doc
}

#[test]
fn crane_files_are_current() {
    let start = crane_fault();
    check_file(CRANE, "project.json", start.project());
    check_file(CRANE, "finished.json", crane_fixed().project());
    assert_lint(&[(CRANE, start.project())]);
}

#[test]
fn the_crane_fault_leaves_the_up_contact_open() {
    let (start, fixed) = (crane_fault(), crane_fixed());
    assert!(wires_at(start.project(), only_instance(&start), ("-K1", "14")).is_empty());
    assert_eq!(
        wires_at(fixed.project(), only_instance(&fixed), ("-K1", "14")).len(),
        1
    );
}

// ---- The whole machine -------------------------------------------------

const MACHINE: &str = "conveyor-line";

/// A conveyor with a reversing drive, a mixer on a star-delta starter, a
/// two-channel emergency stop and a PLC input card: four macros on four
/// pages, each fed from potentials. Returns the document and the four
/// instances in page order.
fn machine() -> (Document, [Scope; 4]) {
    let mut doc = Document::new(Project::new(""));
    let mut scopes = [None; 4];
    doc.transact("machine", |tx| {
        let plan: [(&str, &str, Vec<Feed>); 4] = [
            ("Conveyor", "Motor starter reversing", switched_feeds()),
            ("Mixer", "Star-delta starter", switched_feeds()),
            // The reset button is fed through the feedback contacts, added below.
            (
                "Safety",
                ESTOP_COILS_ONLY,
                safety_feeds_coils_only()
                    .into_iter()
                    .filter(|f| f.owner != "-S2")
                    .collect(),
            ),
            (
                "PLC inputs",
                "PLC input card",
                vec![feed("-A1", "L+", "+24V"), feed("-A1", "M", "0V")],
            ),
        ];
        for (n, (title, name, feeds)) in plan.into_iter().enumerate() {
            let page = tx.add_page(format!("{}", n + 1))?;
            tx.update::<novo_core::Page>(page, |p| p.title = title.into())?;
            scopes[n] = Some(place_macro(tx, page, name, (20.0, 20.0), &feeds)?);
        }
        make_input_card(tx)?;
        wire_the_safe_stop(tx, scopes)?;
        Ok(())
    })
    .expect("machine");
    (doc, scopes)
}

/// The motor pages are fed only from behind the safety contactors, so these feeds leave out
/// the phases and the control supply.
fn switched_feeds() -> Vec<Feed> {
    three_phase_feeds()
        .into_iter()
        .filter(|f| matches!(f.potential, "N" | "PE"))
        .collect()
}

/// What the macros leave open: the emergency stop has to stop something. Contactors -K8 and
/// -K9 get their main contacts in series in the one supply of both motors, a normally open
/// contact each in series in the control supply (so the motors' holding circuits drop and
/// nothing restarts at reset), and a normally closed contact each in series before the reset
/// button (a welded contactor then blocks the reset).
fn wire_the_safe_stop(tx: &mut Tx<'_>, scopes: [Scope; 4]) -> Result<()> {
    let [conveyor, mixer, safety, _] = scopes;
    let page_of = |tx: &Tx<'_>, scope: Scope, pin: PinRef<'_>| {
        let Endpoint::Pin { symbol, .. } = endpoint(tx.project(), scope, pin) else {
            panic!("a pin");
        };
        tx.project().symbol(symbol).expect("symbol").page
    };
    let safety_page = page_of(tx, safety, ("-K2", "A1"));
    // The contactors, as the safety page's coils name them (-K2 and -K3 in the macro).
    let contactors: Vec<DeviceId> = ["-K2", "-K3"]
        .into_iter()
        .map(|tag| {
            let coil = endpoint(tx.project(), safety, (tag, "A1"));
            let Endpoint::Pin { symbol, .. } = coil else {
                panic!("a pin");
            };
            match tx.project().symbol(symbol).expect("coil").role {
                SymbolRole::Device { device, .. } => device,
                _ => panic!("a device"),
            }
        })
        .collect();
    // The pins of a contact are those the program's own symbols have.
    let pins_of = |tx: &Tx<'_>, id: &str| {
        tx.project()
            .symbols()
            .find(|s| s.symbol.0 == id)
            .unwrap_or_else(|| panic!("a {id} in the macros"))
            .pins
            .clone()
    };
    let contact = |tx: &mut Tx<'_>, k: usize, id: &str, at: (f64, f64), names: &[&str]| {
        let mut pins = pins_of(tx, id);
        for (pin, name) in pins.iter_mut().zip(names) {
            pin.name = (*name).to_owned();
        }
        // Which pins the closed contact joins: without it the live view sees an open circuit.
        let through = tx
            .project()
            .symbols()
            .find(|s| s.symbol.0 == id)
            .expect("as above")
            .pass_through
            .clone();
        let placed = tx.place_symbol(
            safety_page,
            id,
            Placement::at(Point::new(at.0, at.1)),
            pins,
            SymbolRole::Device {
                device: contactors[k],
                main: false,
            },
        )?;
        tx.update::<novo_core::SymbolInstance>(placed, |s| s.pass_through = through)?;
        Result::<SymbolId>::Ok(placed)
    };
    // Main contacts, three poles of -K8 then three of -K9, and the control supply beside them.
    let poles = ["1", "2", "3", "4", "5", "6"];
    let k8 = contact(tx, 0, "iec/contactors/main_3p", (240.0, 72.0), &poles)?;
    let k9 = contact(tx, 1, "iec/contactors/main_3p", (240.0, 112.0), &poles)?;
    let k8_control = contact(tx, 0, "iec/contacts/no", (292.0, 72.0), &["13", "14"])?;
    let k9_control = contact(tx, 1, "iec/contacts/no", (292.0, 112.0), &["13", "14"])?;
    for (i, name) in ["L1", "L2", "L3"].into_iter().enumerate() {
        let (top, bottom) = (2 * i as u16, 2 * i as u16 + 1);
        feed_at(tx, safety_page, Endpoint::pin(k8, top), name)?;
        wire_pins(
            tx,
            safety_page,
            Endpoint::pin(k8, bottom),
            Endpoint::pin(k9, top),
        )?;
        let x = 240.0 + 8.0 * i as f64;
        let out = interruption(
            tx,
            safety_page,
            &format!("{name}S"),
            (x, 148.0 + 8.0 * i as f64),
            false,
        )?;
        let down = wire_pins(tx, safety_page, Endpoint::pin(k9, bottom), out)?;
        // A name per motor page: interruption points are read in pairs.
        branch_to(
            tx,
            safety_page,
            down,
            Endpoint::pin(k9, bottom),
            &format!("{name}M"),
            (268.0 + 8.0 * i as f64, 148.0 + 8.0 * i as f64),
            136.0 + 4.0 * i as f64,
        )?;
    }
    // The switched control supply has its breaker ahead of the two contacts.
    let breaker = tx.add_device("-F7".parse().expect("tag"), "Control circuit breaker")?;
    let (pins, through) = tx
        .project()
        .symbols()
        .find(|s| s.symbol.0 == "iec/protection/mcb_1p")
        .map(|s| (s.pins.clone(), s.pass_through.clone()))
        .expect("the motor pages have control breakers");
    let f7 = tx.place_symbol(
        safety_page,
        "iec/protection/mcb_1p",
        Placement::at(Point::new(292.0, 40.0)),
        pins,
        SymbolRole::Device {
            device: breaker,
            main: true,
        },
    )?;
    tx.update::<novo_core::SymbolInstance>(f7, |s| s.pass_through = through)?;
    feed_at(tx, safety_page, Endpoint::pin(f7, 0), "L")?;
    wire_pins(
        tx,
        safety_page,
        Endpoint::pin(f7, 1),
        Endpoint::pin(k8_control, 0),
    )?;
    wire_pins(
        tx,
        safety_page,
        Endpoint::pin(k8_control, 1),
        Endpoint::pin(k9_control, 0),
    )?;
    let out = interruption(tx, safety_page, "LS", (292.0, 148.0), false)?;
    let down = wire_pins(tx, safety_page, Endpoint::pin(k9_control, 1), out)?;
    branch_to(
        tx,
        safety_page,
        down,
        Endpoint::pin(k9_control, 1),
        "LM",
        (308.0, 148.0),
        136.0,
    )?;

    // Feedback: +24 V, -K8 NC, -K9 NC, then the reset button.
    let k8_back = contact(tx, 0, "iec/contacts/nc", (60.0, 56.0), &["21", "22"])?;
    let k9_back = contact(tx, 1, "iec/contacts/nc", (60.0, 88.0), &["21", "22"])?;
    feed_at(tx, safety_page, Endpoint::pin(k8_back, 0), "+24V")?;
    wire_pins(
        tx,
        safety_page,
        Endpoint::pin(k8_back, 1),
        Endpoint::pin(k9_back, 0),
    )?;
    let reset = endpoint(tx.project(), safety, ("-S2", "13"));
    wire_pins(tx, safety_page, Endpoint::pin(k9_back, 1), reset)?;

    // Both motor pages take their phases and control supply from behind the contactors.
    for (scope, names) in [
        (conveyor, ["L1S", "L2S", "L3S", "LS"]),
        (mixer, ["L1M", "L2M", "L3M", "LM"]),
    ] {
        let page = page_of(tx, scope, ("-F1", "1"));
        for ((tag, pin), name) in [("-F1", "1"), ("-F1", "3"), ("-F1", "5"), ("-F3", "1")]
            .into_iter()
            .zip(names)
        {
            let to = endpoint(tx.project(), scope, (tag, pin));
            let at = tx.project().endpoint_position(to).expect("pin");
            // The three phase names stand a step apart, so none sits on the next wire.
            let rise = match pin {
                "1" if tag == "-F1" => 36.0,
                "3" => 28.0,
                "5" => 20.0,
                _ => 6.0,
            };
            let from = interruption(tx, page, name, (at.x, at.y - rise), true)?;
            wire_pins(tx, page, from, to)?;
        }
    }
    Ok(())
}

fn wire_pins(tx: &mut Tx<'_>, page: PageId, a: Endpoint, b: Endpoint) -> Result<novo_core::WireId> {
    let (pa, pb) = (
        tx.project().endpoint_position(a).expect("a"),
        tx.project().endpoint_position(b).expect("b"),
    );
    draw_wire(
        tx,
        page,
        Target::Endpoint(a, pa),
        &[],
        Target::Endpoint(b, pb),
    )
}

/// A branch off the wire below `from`, turning off at height `y` to an interruption point
/// at `at`.
fn branch_to(
    tx: &mut Tx<'_>,
    page: PageId,
    wire: novo_core::WireId,
    from: Endpoint,
    name: &str,
    at: (f64, f64),
    y: f64,
) -> Result<()> {
    let to = interruption(tx, page, name, at, false)?;
    let (pa, pb) = (
        tx.project().endpoint_position(from).expect("pin"),
        tx.project().endpoint_position(to).expect("point"),
    );
    draw_wire(
        tx,
        page,
        Target::Wire(wire, Point::new(pa.x, y)),
        &[Point::new(pb.x, y)],
        Target::Endpoint(to, pb),
    )?;
    Ok(())
}

/// A potential definition point above the pin, wired to it.
fn feed_at(tx: &mut Tx<'_>, page: PageId, to: Endpoint, name: &str) -> Result<()> {
    let pot = potential(tx, name)?;
    let p = tx.project().endpoint_position(to).expect("pin");
    let feed = tx.place_symbol(
        page,
        "iec/connectivity/potential_feed",
        Placement::at(Point::new(p.x, p.y - 14.0)),
        vec![Pin::new("1", 0.0, 8.0)],
        SymbolRole::PotentialFeed { potential: pot },
    )?;
    wire_pins(tx, page, Endpoint::pin(feed, 0), to)?;
    Ok(())
}

/// An interruption point with its pin at `at`: every point of one name is one node, and none
/// is a source. `leaves_down` is for the start of a circuit.
fn interruption(
    tx: &mut Tx<'_>,
    page: PageId,
    name: &str,
    at: (f64, f64),
    leaves_down: bool,
) -> Result<Endpoint> {
    let catalog = novo_editor::catalog::Catalog::builtin();
    let symbol = catalog
        .get("iec/connectivity/interruption_point")
        .expect("interruption point");
    let pins = novo_editor::catalog::model_pins(symbol);
    let offset = pins[0].offset;
    let (origin, rotation) = if leaves_down {
        (Point::new(at.0 + offset.x, at.1 + offset.y), Rotation::R180)
    } else {
        (Point::new(at.0 - offset.x, at.1 - offset.y), Rotation::R0)
    };
    let id = tx.place_symbol(
        page,
        "iec/connectivity/interruption_point",
        Placement {
            origin,
            rotation,
            mirrored: false,
        },
        pins,
        SymbolRole::Interruption {
            name: name.to_owned(),
        },
    )?;
    Ok(Endpoint::pin(id, 0))
}

/// The macro draws the input card as symbols only. In this machine -A2 is a real four-channel
/// digital input card (generic, `DI4`) with a station, a slot and start addresses, and each
/// channel symbol names its channel, so the I/O list has addresses and the checks have nothing
/// to say about the card.
fn make_input_card(tx: &mut Tx<'_>) -> Result<()> {
    use novo_core::SymbolRole;
    let card = tx
        .project()
        .devices()
        .find(|d| d.tag.to_string().ends_with("-A2"))
        .map(|d| d.id)
        .expect("the PLC input macro has its card -A2");
    tx.update::<novo_core::Device>(card, |d| d.kind = novo_core::DeviceKind::Plc)?;
    tx.set_property(card, novo_plc::card::STATION, Some("PLC1".into()))?;
    tx.set_property(card, novo_plc::card::SLOT, Some(novo_core::Value::Int(1)))?;
    tx.set_property(card, novo_plc::card::CHANNELS, Some("DI4".into()))?;
    let layout: novo_plc::layout::CardLayout = "DI4".parse().expect("layout");
    for (key, value) in novo_plc::card::allocate(tx.project(), "PLC1", &layout, Some(card)) {
        tx.set_property(card, key, Some(value))?;
    }
    let mut channels: Vec<(f64, novo_core::SymbolId)> = tx
        .project()
        .symbols()
        .filter(|s| matches!(s.role, SymbolRole::Device { device, .. } if device == card))
        .filter(|s| s.symbol.0.ends_with("digital_input"))
        .map(|s| (s.placement.origin.x, s.id))
        .collect();
    channels.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (i, (_, id)) in channels.into_iter().enumerate() {
        tx.set_property(id, novo_plc::card::CHANNEL, Some(format!("DI {i}").into()))?;
        // The macro draws the library box, terminal "1": each channel gets its own.
        let number = u16::try_from(i).expect("four channels");
        tx.update::<novo_core::SymbolInstance>(id, |s| {
            let kind = novo_plc::ChannelType::DigitalInput;
            novo_plc::card::name_terminals(&layout, kind, number, &mut s.pins);
        })?;
    }
    Ok(())
}

/// The three faults, as macro-tagged pins and the page they are on.
const MACHINE_FAULTS: [(usize, PinRef<'static>, PinRef<'static>); 3] = [
    // Conveyor: stop button to the overload contact, so no control supply.
    (0, ("-S0", "12"), ("-F2", "95")),
    // Mixer: the delta contactor's interlock to the star coil.
    (1, ("-K2", "22"), ("-K3", "A1")),
    // Safety: reset button to the relay's reset input.
    (2, ("-S2", "14"), ("-K1", "S34")),
];

fn machine_fault() -> Document {
    let (mut doc, scopes) = machine();
    for (page, a, b) in MACHINE_FAULTS {
        let wire = wire_between(doc.project(), scopes[page], a, b)
            .unwrap_or_else(|| panic!("wire {a:?} {b:?} exists"));
        remove_wire(&mut doc, wire);
    }
    doc
}

fn machine_fixed() -> Document {
    let (mut doc, scopes) = machine();
    // Same project, nothing removed: scopes are the same instances.
    let _ = (&mut doc, scopes);
    doc
}

#[test]
fn conveyor_line_files_are_current() {
    let start = machine_fault();
    check_file_up_to(MACHINE, "project.json", start.project(), 400);
    check_file_up_to(MACHINE, "finished.json", machine_fixed().project(), 400);
    assert_lint(&[(MACHINE, start.project())]);
}

#[test]
fn the_machine_has_three_faults_across_three_pages() {
    let (start, fixed) = (machine_fault(), machine_fixed());
    assert_eq!(
        start.project().wires().count() + 3,
        fixed.project().wires().count()
    );
    let open = |d: &Document| {
        novo_checks::check(d.project())
            .into_iter()
            .filter(|p| p.kind == novo_checks::ProblemKind::UnconnectedPin)
            .count()
    };
    assert!(open(&start) > open(&fixed));
}

#[test]
fn the_machine_input_card_is_a_real_card_without_plc_problems() {
    let (doc, _) = machine();
    let project = doc.project();
    let plc: Vec<String> = novo_checks::check(project)
        .into_iter()
        .filter(|p| p.kind == novo_checks::ProblemKind::Plc)
        .map(|p| p.message)
        .collect();
    assert!(plc.is_empty(), "{plc:?}");
    let card = novo_plc::card::cards(project)
        .into_iter()
        .find(|c| c.layout.is_ok())
        .expect("a card");
    assert_eq!(card.layout.unwrap().to_string(), "DI4");
}
