//! The Gate 1 project: a direct-on-line motor starter drawn over two pages.
//!
//! Page 1 is the main circuit: L1/L2/L3 through fuses `-F1`, contactor main
//! contacts `-K1`, overload relay `-F2` and terminals `-X1` to motor `-M1`,
//! with cable `-W1` from the terminals to the motor. Page 2 is the control
//! circuit: `L` through `-F3`, stop `-S0`, start `-S1` in parallel with the
//! self-hold contact `-K1 13/14`, the overload contact `-F2 95/96` and the
//! coil `-K1 A1/A2` to `N`.
//!
//! Symbol keys, connection designations and offsets follow the WS-05 symbol
//! library (`iec/...` ids, 4 mm grid, y down), so the fixture can be checked
//! against it once that library is on main. Every device carries a part, as
//! the WS-07 done-criterion asks.

use novo_core::{
    CableCore, CableId, ChangeSet, Device, DeviceId, DeviceTag, Document, Endpoint, JunctionId,
    PageId, Pin, Placement, Point, PotentialId, PotentialKind, Result, Rotation, SymbolId,
    SymbolInstance, SymbolRole, Terminal, TerminalKind, Tx, Value, WireId,
};

/// Handles to the objects of the Gate 1 project.
#[derive(Debug, Clone)]
pub struct MotorStarter {
    pub main_page: PageId,
    pub control_page: PageId,

    pub l1: PotentialId,
    pub l2: PotentialId,
    pub l3: PotentialId,
    pub pe: PotentialId,
    pub l: PotentialId,
    pub n: PotentialId,

    pub f1: DeviceId,
    pub k1: DeviceId,
    pub f2: DeviceId,
    pub x1: DeviceId,
    pub m1: DeviceId,
    pub f3: DeviceId,
    pub s0: DeviceId,
    pub s1: DeviceId,

    pub f1_sym: SymbolId,
    pub k1_main: SymbolId,
    pub f2_main: SymbolId,
    /// `-X1:1`, `-X1:2`, `-X1:3`, `-X1:PE`.
    pub x1_syms: [SymbolId; 4],
    pub m1_sym: SymbolId,
    pub f3_sym: SymbolId,
    pub s0_sym: SymbolId,
    pub s1_sym: SymbolId,
    pub k1_aux: SymbolId,
    pub f2_aux: SymbolId,
    pub k1_coil: SymbolId,

    pub w1: CableId,
    /// The wires from `-X1` to `-M1` U1, V1, W1, PE (carried by `-W1`).
    pub motor_wires: [WireId; 4],
    pub hold_split: JunctionId,
    pub hold_join: JunctionId,
    /// The incoming supply strip `-X0` and its cable `-W0`, when drawn
    /// ([`motor_starter_with_supply_in`]).
    pub supply: Option<IncomingSupply>,
}

/// The incoming side of the starter: strip `-X0` with `L1 L2 L3 PE` on the
/// main page and the single-phase control supply `L N` on the control page,
/// and the cable `-W0` that brings the three phases and PE in.
#[derive(Debug, Clone)]
pub struct IncomingSupply {
    pub x0: DeviceId,
    /// `-X0:L1`, `-X0:L2`, `-X0:L3`, `-X0:PE` on the main page.
    pub main_syms: [SymbolId; 4],
    /// `-X0:L`, `-X0:N` on the control page.
    pub control_syms: [SymbolId; 2],
    /// The wires from the supply feeds to `-X0`: L1, L2, L3, PE (carried by `-W0`).
    pub supply_wires: [WireId; 4],
    pub w0: CableId,
}

/// Number of devices in the fixture (including the terminal strip).
pub const DEVICE_COUNT: usize = 8;

fn tag(text: &str) -> DeviceTag {
    DeviceTag::parse(text).expect("fixture tags are valid")
}

fn at(x: f64, y: f64) -> Placement {
    Placement::at(Point::new(x, y))
}

fn pins(list: &[(&str, f64, f64)]) -> Vec<Pin> {
    list.iter().map(|&(n, x, y)| Pin::new(n, x, y)).collect()
}

/// Pins of a three-pole device (`iec/protection/fuse_3p`,
/// `iec/contactors/main_3p`, `iec/protection/overload_relay`).
fn three_pole() -> Vec<Pin> {
    pins(&[
        ("1", 0.0, 0.0),
        ("2", 0.0, 16.0),
        ("3", 8.0, 0.0),
        ("4", 8.0, 16.0),
        ("5", 16.0, 0.0),
        ("6", 16.0, 16.0),
    ])
}

/// A two-pin vertical symbol 16 mm long (contacts, coils, 1-pole breakers).
fn two_pin(a: &str, b: &str) -> Vec<Pin> {
    pins(&[(a, 0.0, 0.0), (b, 0.0, 16.0)])
}

fn device(tx: &mut Tx<'_>, tag_text: &str, description: &str) -> Result<DeviceId> {
    tx.add_device(tag(tag_text), description)
}

fn role(device: DeviceId, main: bool) -> SymbolRole {
    SymbolRole::Device { device, main }
}

/// Builds the Gate 1 project as one undo step and returns its handles.
pub fn motor_starter(doc: &mut Document) -> Result<MotorStarter> {
    Ok(motor_starter_with_changes(doc)?.0)
}

/// [`motor_starter`], also returning the transaction's `ChangeSet`, as the
/// app hands it to the storage session.
pub fn motor_starter_with_changes(doc: &mut Document) -> Result<(MotorStarter, ChangeSet)> {
    doc.transact("Draw Gate 1 motor starter", |tx| build(tx, false))
}

/// [`motor_starter`] inside a transaction the caller owns, so it can be one
/// undo step together with other edits (the app's example project).
pub fn motor_starter_in(tx: &mut Tx<'_>) -> Result<MotorStarter> {
    build(tx, false)
}

/// [`motor_starter_in`] with the incoming supply drawn as a panel builder
/// would: terminal strip `-X0` (L1, L2, L3, PE on the main page, L and N for
/// the control supply on the control page) between the supply feeds and the
/// fuses `-F1` and breaker `-F3`, and the supply cable `-W0` (IEC 60204-1
/// 13.1: the supply is connected at terminals, protective earth first
/// numbered and marked PE). The Gate 1 fixture the tests count stays
/// without it.
pub fn motor_starter_with_supply_in(tx: &mut Tx<'_>) -> Result<MotorStarter> {
    build(tx, true)
}

fn build(tx: &mut Tx<'_>, with_supply: bool) -> Result<MotorStarter> {
    tx.set_info(|i| i.name = "Gate 1 DOL starter".into())?;
    let main_page = tx.add_page("1")?;
    let control_page = tx.add_page("2")?;
    tx.update::<novo_core::Page>(main_page, |p| p.title = "Main circuit".into())?;
    tx.update::<novo_core::Page>(control_page, |p| p.title = "Control circuit".into())?;

    let l1 = tx.add_potential("L1", PotentialKind::Line)?;
    let l2 = tx.add_potential("L2", PotentialKind::Line)?;
    let l3 = tx.add_potential("L3", PotentialKind::Line)?;
    let pe = tx.add_potential("PE", PotentialKind::ProtectiveEarth)?;
    let l = tx.add_potential("L", PotentialKind::Line)?;
    let n = tx.add_potential("N", PotentialKind::Neutral)?;

    let f1 = device(tx, "=A1+CAB-F1", "Main circuit fuses")?;
    let k1 = device(tx, "=A1+CAB-K1", "Motor contactor")?;
    let f2 = device(tx, "=A1+CAB-F2", "Overload relay")?;
    let x1 = tx.add_terminal_strip(tag("=A1+CAB-X1"))?;
    let m1 = device(tx, "=A1+FLD-M1", "Pump motor 2.2 kW")?;
    let f3 = device(tx, "=A1+CAB-F3", "Control circuit breaker")?;
    let s0 = device(tx, "=A1+CAB-S0", "Stop")?;
    let s1 = device(tx, "=A1+CAB-S1", "Start")?;

    // ----- page 1: main circuit ------------------------------------------
    // With the incoming strip the devices sit 24 mm lower: the feeds clear the sheet frame and the
    // feed arrows, their names and the supply cable core have room above the strip.
    let shift = if with_supply { 24.0 } else { 0.0 };
    // With the incoming strip the feeds sit higher to make room for it.
    let feed_y = if with_supply { 24.0 } else { 20.0 };
    let feed = |tx: &mut Tx<'_>, page, potential, x| {
        tx.place_symbol(
            page,
            "iec/connectivity/potential_feed",
            at(x, feed_y),
            pins(&[("1", 0.0, 8.0)]),
            SymbolRole::PotentialFeed { potential },
        )
    };
    let feeds = [
        feed(tx, main_page, l1, 40.0)?,
        feed(tx, main_page, l2, 48.0)?,
        feed(tx, main_page, l3, 56.0)?,
    ];
    let feed_pe = feed(tx, main_page, pe, 72.0)?;

    let f1_sym = tx.place_symbol(
        main_page,
        "iec/protection/fuse_3p",
        at(40.0, 40.0 + shift),
        three_pole(),
        role(f1, true),
    )?;
    let k1_main = tx.place_symbol(
        main_page,
        "iec/contactors/main_3p",
        at(40.0, 72.0 + shift),
        three_pole(),
        role(k1, false),
    )?;
    let f2_main = tx.place_symbol(
        main_page,
        "iec/protection/overload_relay",
        at(40.0, 104.0 + shift),
        three_pole(),
        role(f2, true),
    )?;
    // The overload relay's heaters conduct; only its auxiliary contact is a
    // switching element.
    tx.update::<SymbolInstance>(f2_main, |s| {
        s.bridges = vec![vec![0, 1], vec![2, 3], vec![4, 5]]
    })?;

    let mut x1_syms = Vec::new();
    for (i, (name, x)) in [("1", 40.0), ("2", 48.0), ("3", 56.0), ("PE", 72.0)]
        .into_iter()
        .enumerate()
    {
        let terminal = tx.add_terminal(x1, name)?;
        if i == 3 {
            tx.update::<Terminal>(terminal, |t| t.kind = TerminalKind::ProtectiveEarth)?;
        }
        let key = if i == 3 {
            "iec/terminals/terminal_pe"
        } else {
            "iec/terminals/terminal"
        };
        x1_syms.push(tx.place_symbol(
            main_page,
            key,
            at(x, 136.0 + shift),
            pins(&[("1", 0.0, 0.0), ("2", 0.0, 8.0)]),
            SymbolRole::Terminal {
                terminals: vec![terminal],
            },
        )?);
    }
    let x1_syms: [SymbolId; 4] = x1_syms.try_into().expect("four terminals");

    let m1_sym = tx.place_symbol(
        main_page,
        "iec/motors/motor_3ph",
        at(40.0, 180.0 + shift),
        pins(&[
            ("U1", 0.0, 0.0),
            ("V1", 8.0, 0.0),
            ("W1", 16.0, 0.0),
            ("PE", 24.0, 0.0),
        ]),
        role(m1, true),
    )?;

    // The incoming strip -X0: L1, L2, L3 and PE on the main page.
    let mut x0_main: Vec<SymbolId> = Vec::new();
    let mut supply_wires: Vec<WireId> = Vec::new();
    let mut x0_dev = None;
    if with_supply {
        let x0 = tx.add_terminal_strip(tag("=A1+CAB-X0"))?;
        x0_dev = Some(x0);
        for (name, x) in [("L1", 40.0), ("L2", 48.0), ("L3", 56.0), ("PE", 72.0)] {
            let terminal = tx.add_terminal(x0, name)?;
            let pe_terminal = name == "PE";
            if pe_terminal {
                tx.update::<Terminal>(terminal, |t| t.kind = TerminalKind::ProtectiveEarth)?;
            }
            x0_main.push(tx.place_symbol(
                main_page,
                if pe_terminal {
                    "iec/terminals/terminal_pe"
                } else {
                    "iec/terminals/terminal"
                },
                at(x, 24.0 + shift),
                pins(&[("1", 0.0, 0.0), ("2", 0.0, 8.0)]),
                SymbolRole::Terminal {
                    terminals: vec![terminal],
                },
            )?);
        }
        let feed_syms = [feeds[0], feeds[1], feeds[2], feed_pe];
        for (feed_sym, terminal) in feed_syms.iter().zip(&x0_main) {
            supply_wires
                .push(tx.connect(Endpoint::pin(*feed_sym, 0), Endpoint::pin(*terminal, 0))?);
        }
    }

    for phase in 0..3u16 {
        let top = phase * 2;
        let bottom = top + 1;
        let source = if with_supply {
            Endpoint::pin(x0_main[usize::from(phase)], 1)
        } else {
            Endpoint::pin(feeds[usize::from(phase)], 0)
        };
        tx.connect(source, Endpoint::pin(f1_sym, top))?;
        tx.connect(Endpoint::pin(f1_sym, bottom), Endpoint::pin(k1_main, top))?;
        tx.connect(Endpoint::pin(k1_main, bottom), Endpoint::pin(f2_main, top))?;
        tx.connect(
            Endpoint::pin(f2_main, bottom),
            Endpoint::pin(x1_syms[usize::from(phase)], 0),
        )?;
    }
    if with_supply {
        tx.connect(Endpoint::pin(x0_main[3], 1), Endpoint::pin(x1_syms[3], 0))?;
    } else {
        tx.connect(Endpoint::pin(feed_pe, 0), Endpoint::pin(x1_syms[3], 0))?;
    }
    let mut motor_wires = Vec::new();
    for (i, terminal) in x1_syms.iter().enumerate() {
        let pin = u16::try_from(i).expect("four motor pins");
        motor_wires.push(tx.connect(Endpoint::pin(*terminal, 1), Endpoint::pin(m1_sym, pin))?);
    }
    let motor_wires: [WireId; 4] = motor_wires.try_into().expect("four motor wires");

    let mut cores = Vec::new();
    for name in ["BK", "BN", "GY", "GNYE"] {
        let mut core = CableCore::new(name);
        core.cross_section_mm2 = Some(1.5);
        cores.push(core);
    }
    let w1 = tx.add_cable(tag("=A1-W1"), cores)?;
    for (core, wire) in motor_wires.iter().enumerate() {
        tx.assign_core(w1, core, Some(*wire))?;
    }

    // The supply cable -W0 brings the phases and PE to -X0.
    let mut w0 = None;
    if with_supply {
        let mut cores = Vec::new();
        for name in ["BN", "BK", "GY", "GNYE"] {
            let mut core = CableCore::new(name);
            core.cross_section_mm2 = Some(4.0);
            cores.push(core);
        }
        let id = tx.add_cable(tag("=A1-W0"), cores)?;
        for (core, wire) in supply_wires.iter().enumerate() {
            tx.assign_core(id, core, Some(*wire))?;
        }
        tx.update::<novo_core::Cable>(id, |c| {
            c.length_m = Some(25.0);
            c.description = "Supply cable 4G4".into();
        })?;
        w0 = Some(id);
    }

    // ----- page 2: control circuit ---------------------------------------
    let feed_l = feed(tx, control_page, l, 40.0)?;
    let f3_sym = tx.place_symbol(
        control_page,
        "iec/protection/mcb_1p",
        at(40.0, 40.0 + shift),
        two_pin("1", "2"),
        role(f3, true),
    )?;
    let s0_sym = tx.place_symbol(
        control_page,
        "iec/operators/pushbutton_nc",
        at(40.0, 72.0 + shift),
        two_pin("11", "12"),
        role(s0, true),
    )?;
    let s1_sym = tx.place_symbol(
        control_page,
        "iec/operators/pushbutton_no",
        at(40.0, 104.0 + shift),
        two_pin("13", "14"),
        role(s1, true),
    )?;
    let k1_aux = tx.place_symbol(
        control_page,
        "iec/contacts/no",
        at(56.0, 104.0 + shift),
        two_pin("13", "14"),
        role(k1, false),
    )?;
    let f2_aux = tx.place_symbol(
        control_page,
        "iec/contacts/thermal_nc",
        at(40.0, 136.0 + shift),
        two_pin("95", "96"),
        role(f2, false),
    )?;
    let k1_coil = tx.place_symbol(
        control_page,
        "iec/coils/relay",
        at(40.0, 168.0 + shift),
        two_pin("A1", "A2"),
        role(k1, true),
    )?;
    let feed_n_y = if with_supply { 204.0 + shift } else { 192.0 };
    let feed_n = tx.place_symbol(
        control_page,
        "iec/connectivity/potential_feed",
        // The wire comes down from above, so with the strip the feed is turned round: it ends
        // the wire instead of the wire running through its arrow (F20-3). The pin stays put.
        if with_supply {
            Placement {
                rotation: Rotation::R180,
                ..at(40.0, feed_n_y + 16.0)
            }
        } else {
            at(40.0, feed_n_y)
        },
        pins(&[("1", 0.0, 8.0)]),
        SymbolRole::PotentialFeed { potential: n },
    )?;

    // The control supply L and N enters at -X0 as well.
    let mut x0_control: Vec<SymbolId> = Vec::new();
    if let Some(x0) = x0_dev {
        for (name, y) in [("L", 24.0 + shift), ("N", 188.0 + shift)] {
            let terminal = tx.add_terminal(x0, name)?;
            let neutral = name == "N";
            if neutral {
                tx.update::<Terminal>(terminal, |t| t.kind = TerminalKind::Neutral)?;
            }
            x0_control.push(tx.place_symbol(
                control_page,
                if neutral {
                    "iec/terminals/terminal_n"
                } else {
                    "iec/terminals/terminal"
                },
                at(40.0, y),
                pins(&[("1", 0.0, 0.0), ("2", 0.0, 8.0)]),
                SymbolRole::Terminal {
                    terminals: vec![terminal],
                },
            )?);
        }
        tx.connect(Endpoint::pin(feed_l, 0), Endpoint::pin(x0_control[0], 0))?;
        tx.connect(Endpoint::pin(x0_control[0], 1), Endpoint::pin(f3_sym, 0))?;
    } else {
        tx.connect(Endpoint::pin(feed_l, 0), Endpoint::pin(f3_sym, 0))?;
    }
    tx.connect(Endpoint::pin(f3_sym, 1), Endpoint::pin(s0_sym, 0))?;
    let hold_split = tx.add_junction(control_page, Point::new(40.0, 96.0 + shift))?;
    tx.connect(Endpoint::pin(s0_sym, 1), Endpoint::junction(hold_split))?;
    tx.connect(Endpoint::junction(hold_split), Endpoint::pin(s1_sym, 0))?;
    // The self-hold branch leaves each junction sideways and runs square to the contact, so the
    // branch is a rectangle beside the start button and shares no stretch with the main column.
    let hold_top = tx.connect(Endpoint::junction(hold_split), Endpoint::pin(k1_aux, 0))?;
    // (The plain Gate 1 fixture stays as it was drawn: its saved JSON is a golden file.)
    if with_supply {
        tx.update::<novo_core::Wire>(hold_top, |w| w.route = vec![Point::new(56.0, 96.0 + shift)])?;
    }
    let hold_join = tx.add_junction(control_page, Point::new(40.0, 128.0 + shift))?;
    tx.connect(Endpoint::pin(s1_sym, 1), Endpoint::junction(hold_join))?;
    let hold_bottom = tx.connect(Endpoint::pin(k1_aux, 1), Endpoint::junction(hold_join))?;
    if with_supply {
        tx.update::<novo_core::Wire>(hold_bottom, |w| {
            w.route = vec![Point::new(56.0, 128.0 + shift)]
        })?;
    }
    tx.connect(Endpoint::junction(hold_join), Endpoint::pin(f2_aux, 0))?;
    tx.connect(Endpoint::pin(f2_aux, 1), Endpoint::pin(k1_coil, 0))?;
    if x0_control.is_empty() {
        tx.connect(Endpoint::pin(k1_coil, 1), Endpoint::pin(feed_n, 0))?;
    } else {
        tx.connect(Endpoint::pin(k1_coil, 1), Endpoint::pin(x0_control[1], 0))?;
        tx.connect(Endpoint::pin(x0_control[1], 1), Endpoint::pin(feed_n, 0))?;
    }

    // Potentials pass through switched poles (fuses, breakers, contacts) as
    // the library's `Symbol::pass_through()` says; loads end them.
    let single = vec![vec![0, 1]];
    let three = vec![vec![0, 1], vec![2, 3], vec![4, 5]];
    for (symbol, groups) in [
        (f1_sym, &three),
        (k1_main, &three),
        (f3_sym, &single),
        (s0_sym, &single),
        (s1_sym, &single),
        (k1_aux, &single),
        (f2_aux, &single),
    ] {
        tx.update::<SymbolInstance>(symbol, |s| s.pass_through = groups.clone())?;
    }

    if with_supply {
        square_up_wires(tx)?;
    }

    // ----- parts ----------------------------------------------------------
    // Fixture data: plausible catalogue entries, not a verified parts list.
    // The terminal strip -X1 carries no part itself: its terminal blocks are
    // the strip's style per terminal kind (novo-terminals stores the style
    // as the `terminal_part.<kind>` property, holding the part id).
    let parts: [(DeviceId, &str, &str); DEVICE_COUNT - 1] = [
        (f1, "Siemens", "3NW7033"),
        (k1, "Siemens", "3RT2016-1AP01"),
        (f2, "Siemens", "3RU2116-1FB0"),
        (m1, "Siemens", "1LE1003-0EB42-2AA4"),
        (f3, "Siemens", "5SY6106-7"),
        (s0, "Siemens", "3SU1100-0AB20-1CA0"),
        (s1, "Siemens", "3SU1100-0AB40-1BA0"),
    ];
    for (device, manufacturer, order_number) in parts {
        let part = tx.add_part(manufacturer, order_number)?;
        tx.assign_part(device, part)?;
    }
    for (kind, order_number) in [("feedthrough", "3044076"), ("protective_earth", "3044092")] {
        let part = tx.add_part("Phoenix Contact", order_number)?;
        for strip in std::iter::once(x1).chain(x0_dev) {
            tx.update::<Device>(strip, |d| {
                d.properties.insert(
                    format!("terminal_part.{kind}"),
                    Value::Int(i64::try_from(part.0).expect("small id")),
                );
            })?;
        }
    }
    let cable_part = tx.add_part("Lapp", "1119304")?;
    tx.update::<novo_core::Cable>(w1, |c| {
        c.part = Some(cable_part);
        c.length_m = Some(12.0);
        c.description = "Motor cable 4G1.5".into();
    })?;
    tx.update::<Device>(m1, |d| {
        d.properties.insert("power_kw".into(), 2.2.into());
    })?;
    // The fuse links in the -F1 holder, gG 16 A: the motor circuit's short-circuit protection.
    // The shipped example only; the bare Gate 1 starter stays as it was drawn.
    if with_supply {
        tx.update::<Device>(f1, |d| {
            d.properties.insert("rated_current_a".into(), 16.0.into());
        })?;
    }

    Ok(MotorStarter {
        main_page,
        control_page,
        l1,
        l2,
        l3,
        pe,
        l,
        n,
        f1,
        k1,
        f2,
        x1,
        m1,
        f3,
        s0,
        s1,
        f1_sym,
        k1_main,
        f2_main,
        x1_syms,
        m1_sym,
        f3_sym,
        s0_sym,
        s1_sym,
        k1_aux,
        f2_aux,
        k1_coil,
        w1,
        motor_wires,
        hold_split,
        hold_join,
        supply: x0_dev.zip(w0).map(|(x0, w0)| IncomingSupply {
            x0,
            main_syms: x0_main.clone().try_into().expect("four terminals"),
            control_syms: x0_control.clone().try_into().expect("two terminals"),
            supply_wires: supply_wires.clone().try_into().expect("four wires"),
            w0,
        }),
    })
}

/// Gives every wire that would be drawn on a slant (its ends are not aligned and it has no bends
/// that make it square) a right-angle route, the way the app's auto-wire routes it. A shipped
/// drawing is square everywhere; the guard is `tests/example_drawings.rs`. Returns how many wires
/// were routed.
pub fn square_up_wires(tx: &mut Tx<'_>) -> Result<usize> {
    let slanted: Vec<WireId> = tx
        .project()
        .wires()
        .filter(|w| {
            novo_wiring::geometry::wire_points(tx.project(), w.id).is_some_and(|pts| {
                pts.windows(2)
                    .any(|s| (s[0].x - s[1].x).abs() > 1e-6 && (s[0].y - s[1].y).abs() > 1e-6)
            })
        })
        .map(|w| w.id)
        .collect();
    for wire in &slanted {
        novo_wiring::edit::reroute(tx, *wire)?;
    }
    Ok(slanted.len())
}
