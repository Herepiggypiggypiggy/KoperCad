//! Drawing helpers the process generators share: rungs of a 24 V control page, field contacts on
//! a terminal strip, field actuators, the hand and automatic motor control column and the feeder
//! of a load that is not a motor.

use super::{CableRow, Draft, Part, sizing};

/// Counts the contacts of a tag so every contact of a relay gets its own pin numbers.
#[derive(Default)]
pub(super) struct Pins(Vec<(String, usize)>);

impl Pins {
    fn next(&mut self, tag: &str) -> usize {
        match self.0.iter_mut().find(|(t, _)| t == tag) {
            Some((_, n)) => {
                *n += 1;
                *n
            }
            None => {
                self.0.push((tag.to_owned(), 1));
                1
            }
        }
    }

    /// A make contact: `13`/`14`, then `23`/`24`.
    pub(super) fn no(&mut self, tag: &str) -> (String, String) {
        let n = self.next(tag);
        (format!("{n}3"), format!("{n}4"))
    }

    /// A break contact: `11`/`12`, then `21`/`22`.
    pub(super) fn nc(&mut self, tag: &str) -> (String, String) {
        let n = self.next(tag);
        (format!("{n}1"), format!("{n}2"))
    }
}

/// A contact in the field: its number (tag `-B<n>`, terminals `<n>A` and `<n>B`, cable
/// `-W<80 + n>`), what it is and what it is made of.
pub(super) struct FieldContact<'a> {
    pub n: usize,
    pub symbol: &'a str,
    pub pins: (&'a str, &'a str),
    pub what: String,
    pub article: &'a str,
}

/// The field side of a page: the strip its cables land on and their length.
#[derive(Clone, Copy)]
pub(super) struct FieldSide<'a> {
    pub strip: &'a str,
    pub cable_m: f64,
}

/// One rung being drawn from the 24 V feed down: the open end is `from`, the next symbol goes to `y`.
pub(super) struct Rung<'a> {
    page: &'a str,
    x: f64,
    y: f64,
    from: String,
}

impl<'a> Rung<'a> {
    pub(super) fn start(s: &mut Draft, page: &'a str, x: f64) -> Rung<'a> {
        let f = s.feed(page, "+24V", (x, 24.0), false);
        Rung {
            page,
            x,
            y: 40.0,
            from: format!("{f}:1"),
        }
    }

    fn wire(&self, s: &mut Draft, a: &str, b: &str, via: &[(f64, f64)]) {
        s.wire(self.page, a, b, 0.75, via, None);
    }

    /// A contact in series.
    pub(super) fn contact(
        mut self,
        s: &mut Draft,
        symbol: &str,
        tag: &str,
        pins: (&str, &str),
    ) -> Rung<'a> {
        let c = s.sym(self.page, symbol, (self.x, self.y), s.tag(tag));
        self.wire(s, &self.from.clone(), &format!("{c}:{}", pins.0), &[]);
        self.from = format!("{c}:{}", pins.1);
        self.y += 24.0;
        self
    }

    /// A relay's make contact in series.
    pub(super) fn no(self, s: &mut Draft, pins: &mut Pins, tag: &str) -> Rung<'a> {
        let (a, b) = pins.no(tag);
        self.contact(s, "iec/contacts/no", tag, (&a, &b))
    }

    /// A relay's break contact in series.
    pub(super) fn nc(self, s: &mut Draft, pins: &mut Pins, tag: &str) -> Rung<'a> {
        let (a, b) = pins.nc(tag);
        self.contact(s, "iec/contacts/nc", tag, (&a, &b))
    }

    /// A field contact in series, between its two terminals.
    pub(super) fn field(
        mut self,
        s: &mut Draft,
        side: FieldSide<'_>,
        c: FieldContact<'_>,
    ) -> Rung<'a> {
        let plant = s.plant.clone();
        let (x, y, n) = (self.x, self.y, c.n);
        let a = s.term(self.page, side.strip, &format!("{n}A"), (x, y), false);
        let b = s.term(
            self.page,
            side.strip,
            &format!("{n}B"),
            (x, y + 56.0),
            false,
        );
        let tag = format!("{plant}+FLD-B{n}");
        let f = s.sym(self.page, c.symbol, (x, y + 24.0), tag.clone());
        let cable = format!("{plant}-W{}", 80 + n);
        self.wire(s, &self.from.clone(), &format!("{a}:1"), &[]);
        for (from, to) in [
            (format!("{a}:2"), format!("{f}:{}", c.pins.0)),
            (format!("{f}:{}", c.pins.1), format!("{b}:1")),
        ] {
            s.wire(self.page, &from, &to, 0.75, &[], Some(&cable));
        }
        s.cables.push(CableRow {
            tag: cable.clone(),
            cores: vec!["BN", "BU"],
            mm2: 0.75,
            length_m: side.cable_m,
            description: format!("{} cable", c.what),
            shields: Vec::new(),
        });
        s.cable_parts
            .push((cable, Part::Article("CABLE-2X0.75".into())));
        s.device(tag, c.what, Part::Article(c.article.into()));
        self.from = format!("{b}:2");
        self.y += 72.0;
        self
    }

    /// Two contacts in parallel, the second 24 mm to the right.
    pub(super) fn either(
        mut self,
        s: &mut Draft,
        left: (&str, &str, (String, String)),
        right: (&str, &str, (String, String)),
    ) -> Rung<'a> {
        let (x, y) = (self.x, self.y);
        let j1 = s.junction(self.page, (x, y));
        let l = s.sym(self.page, left.0, (x, y + 16.0), s.tag(left.1));
        let r = s.sym(self.page, right.0, (x + 24.0, y + 16.0), s.tag(right.1));
        let j2 = s.junction(self.page, (x, y + 40.0));
        self.wire(s, &self.from.clone(), &j1, &[]);
        self.wire(s, &j1, &format!("{l}:{}", left.2.0), &[]);
        self.wire(s, &j1, &format!("{r}:{}", right.2.0), &[(x + 24.0, y)]);
        self.wire(s, &format!("{l}:{}", left.2.1), &j2, &[]);
        self.wire(
            s,
            &format!("{r}:{}", right.2.1),
            &j2,
            &[(x + 24.0, y + 40.0)],
        );
        self.from = j2;
        self.y += 56.0;
        self
    }

    /// The load that ends the rung: a coil or lamp and the 0 V feed below it.
    pub(super) fn load(self, s: &mut Draft, symbol: &str, tag: &str, pins: (&str, &str)) {
        let c = s.sym(self.page, symbol, (self.x, self.y), s.tag(tag));
        self.wire(s, &self.from, &format!("{c}:{}", pins.0), &[]);
        let z = s.feed_dir(self.page, "0V", (self.x, self.y + 24.0), false, true);
        self.wire(s, &format!("{c}:{}", pins.1), &format!("{z}:1"), &[]);
    }

    pub(super) fn relay(self, s: &mut Draft, tag: &str) {
        self.load(s, "iec/coils/relay", tag, ("A1", "A2"));
    }

    /// A 24 V open/close actuator in the field (`-Y<n>`, terminals `Y<n>:0V`, `:24`, `:Y`): supply
    /// and command together, so it opens while the rung is live and springs back without it.
    pub(super) fn actuator(self, s: &mut Draft, side: FieldSide<'_>, n: usize, what: &str) {
        let plant = s.plant.clone();
        let (x, y) = (self.x, self.y);
        let cable = format!("{plant}-W{}", 60 + n);
        let j = s.junction(self.page, (x, y));
        self.wire(s, &self.from, &j, &[]);
        let z = s.feed(self.page, "0V", (x - 16.0, y), false);
        let tag = format!("{plant}+FLD-Y{n}");
        let act = s.sym(
            self.page,
            "iec/loads/damper_actuator",
            (x - 16.0, y + 48.0),
            tag.clone(),
        );
        // The symbol's pins are 8 mm apart: 0 V, supply, command.
        for (i, (name, from, via)) in [
            ("Z", format!("{z}:1"), vec![]),
            ("P", j.clone(), vec![(x - 8.0, y)]),
            ("Y", j.clone(), vec![]),
        ]
        .into_iter()
        .enumerate()
        {
            let tx = x - 16.0 + 8.0 * i as f64;
            let t = s.term(
                self.page,
                side.strip,
                &format!("Y{n}{name}"),
                (tx, y + 16.0),
                false,
            );
            self.wire(s, &from, &format!("{t}:1"), &via);
            s.wire(
                self.page,
                &format!("{t}:2"),
                &format!("{act}:{}", i + 1),
                0.75,
                &[],
                Some(&cable),
            );
        }
        s.cables.push(CableRow {
            tag: cable.clone(),
            cores: vec!["BU", "BN", "BK"],
            mm2: 0.75,
            length_m: side.cable_m,
            description: format!("{what} cable"),
            shields: Vec::new(),
        });
        s.cable_parts
            .push((cable, Part::Article("CABLE-3X0.75".into())));
        s.device(tag, what.to_owned(), Part::Article("ACTUATOR-24V".into()));
    }
}

impl Rung<'_> {
    /// The 24 V coil of a valve in the field (`-Y<n>`, terminals `Y<n>P` and `Y<n>Z`), open while
    /// the rung is live and closed by its spring without it.
    pub(super) fn valve(self, s: &mut Draft, side: FieldSide<'_>, n: usize, what: &str) {
        let plant = s.plant.clone();
        let (x, y) = (self.x, self.y);
        let cable = format!("{plant}-W{}", 60 + n);
        let a = s.term(self.page, side.strip, &format!("Y{n}P"), (x, y), false);
        let b = s.term(
            self.page,
            side.strip,
            &format!("Y{n}Z"),
            (x, y + 56.0),
            false,
        );
        let tag = format!("{plant}+FLD-Y{n}");
        let v = s.sym(
            self.page,
            "iec/coils/solenoid_valve",
            (x, y + 24.0),
            tag.clone(),
        );
        let z = s.feed_dir(self.page, "0V", (x, y + 72.0), false, true);
        self.wire(s, &self.from, &format!("{a}:1"), &[]);
        self.wire(s, &format!("{b}:2"), &format!("{z}:1"), &[]);
        for (from, to) in [
            (format!("{a}:2"), format!("{v}:A1")),
            (format!("{v}:A2"), format!("{b}:1")),
        ] {
            s.wire(self.page, &from, &to, 0.75, &[], Some(&cable));
        }
        s.cables.push(CableRow {
            tag: cable.clone(),
            cores: vec!["BN", "BU"],
            mm2: 0.75,
            length_m: side.cable_m,
            description: format!("{what} cable"),
            shields: Vec::new(),
        });
        s.cable_parts
            .push((cable, Part::Article("CABLE-2X0.75".into())));
        if s.articles.iter().all(|a| a.id != "VALVE-24V") {
            s.article(
                "VALVE-24V",
                "Valve 24 V DC, open/close, closed by its spring",
                (100.0, 200.0, 100.0),
                0.0,
                &[],
            );
        }
        s.device(tag, what.to_owned(), Part::Article("VALVE-24V".into()));
    }
}

/// The articles the helpers above and [`motor_column`] use.
pub(super) fn articles(s: &mut Draft) {
    let warm: &[(&'static str, f64)] = &[("max_ambient_c", 60.0)];
    s.article(
        "RELAY-4CO-24VDC",
        "Control relay 4 changeover, 24 V DC coil",
        (27.0, 78.0, 70.0),
        1.0,
        warm,
    );
    for (id, text) in [
        (
            "SEL-22MM-HAND",
            "Selector switch 22 mm, 2 position, 1 make contact",
        ),
        ("PB-22MM-RESET", "Push button 22 mm, blue, 1 make contact"),
    ] {
        s.article(id, text, (40.0, 60.0, 60.0), 0.0, warm);
    }
    for (id, text) in [
        ("CABLE-2X0.75", "Sensor cable 2x0.75 mm\u{b2}"),
        ("CABLE-3X0.75", "Actuator cable 3x0.75 mm\u{b2}"),
    ] {
        s.article(id, text, (0.0, 0.0, 0.0), 0.0, &[]);
    }
    s.article(
        "ACTUATOR-24V",
        "Damper actuator 24 V DC, open/close, spring return",
        (100.0, 200.0, 80.0),
        0.0,
        &[],
    );
}

/// A relay of the cabinet.
pub(super) fn relay_device(s: &mut Draft, tag: &str, what: &str) {
    s.device(
        s.tag(tag),
        what.into(),
        Part::Article("RELAY-4CO-24VDC".into()),
    );
}

/// The relay contacts that let motor `n` run: `release` in every mode, `call` on automatic. Without
/// a call relay the motor has one service switch and runs whenever it is released.
pub(super) struct MotorControl<'a> {
    pub n: usize,
    /// Position on the page; the first one draws the emergency stop button itself.
    pub j: usize,
    pub zone: &'a str,
    pub release: &'a str,
    pub call: Option<&'a str>,
    /// A relay whose make contact also has to hold in every mode: the protection of this motor alone.
    pub guard: Option<&'a str>,
}

/// Control of motor `n`: emergency stop and release relay, then hand or automatic (the call
/// relay), the trip contact and the contactor coil, with a running lamp beside it.
pub(super) fn motor_column(s: &mut Draft, page: &str, m: &MotorControl<'_>, pins: &mut Pins) {
    let n = m.n;
    let x0 = 40.0 + 110.0 * m.j as f64;
    let w =
        |s: &mut Draft, a: &str, b: &str, via: &[(f64, f64)]| s.wire(page, a, b, 0.75, via, None);
    let f24 = s.feed(page, "+24V", (x0, 24.0), false);
    let (e1, e2) = pins.nc(m.zone);
    let estop = if m.j == 0 {
        "iec/operators/emergency_stop"
    } else {
        "iec/contacts/nc"
    };
    let s0 = s.sym(page, estop, (x0, 40.0), s.tag(m.zone));
    let (d1, d2) = pins.no(m.release);
    let dry = s.sym(page, "iec/contacts/no", (x0, 64.0), s.tag(m.release));
    w(s, &format!("{f24}:1"), &format!("{s0}:{e1}"), &[]);
    w(s, &format!("{s0}:{e2}"), &format!("{dry}:{d1}"), &[]);
    let from = format!("{dry}:{d2}");
    // The end of the selector part, at the breaker's auxiliary contact.
    let from = if let Some(call) = m.call {
        hand_auto(s, page, x0, n, call, &from, pins)
    } else {
        let on = s.sym(
            page,
            "iec/operators/selector_no",
            (x0, 104.0),
            s.tag(&format!("S{n}1")),
        );
        w(s, &from, &format!("{on}:13"), &[]);
        format!("{on}:14")
    };
    // A guard contact comes first, and the rest one row lower.
    let (from, y) = match m.guard {
        Some(guard) => {
            let (g1, g2) = pins.no(guard);
            let g = s.sym(page, "iec/contacts/no", (x0, 160.0), s.tag(guard));
            w(s, &from, &format!("{g}:{g1}"), &[]);
            (format!("{g}:{g2}"), 184.0)
        }
        None => (from, 160.0),
    };
    let trip = format!("Q{n}");
    let (q1, q2) = pins.nc(&trip);
    let qa = s.sym(page, "iec/contacts/nc", (x0, y), s.tag(&trip));
    let coil = s.sym(
        page,
        "iec/coils/contactor",
        (x0, y + 24.0),
        s.tag(&format!("K{n}")),
    );
    let z = s.feed_dir(page, "0V", (x0, y + 48.0), false, true);
    w(s, &from, &format!("{qa}:{q1}"), &[]);
    w(s, &format!("{qa}:{q2}"), &format!("{coil}:A1"), &[]);
    w(s, &format!("{coil}:A2"), &format!("{z}:1"), &[]);

    running_lamp(s, page, x0 + 56.0, n, pins);
}

/// The hand selector in parallel with the automatic selector and the call relay's contact, from
/// `from` to the junction it returns.
fn hand_auto(
    s: &mut Draft,
    page: &str,
    x0: f64,
    n: usize,
    call_tag: &str,
    from: &str,
    pins: &mut Pins,
) -> String {
    let w =
        |s: &mut Draft, a: &str, b: &str, via: &[(f64, f64)]| s.wire(page, a, b, 0.75, via, None);
    let j1 = s.junction(page, (x0, 88.0));
    let hand = s.sym(
        page,
        "iec/operators/selector_no",
        (x0, 104.0),
        s.tag(&format!("S{n}1")),
    );
    let auto = s.sym(
        page,
        "iec/operators/selector_no",
        (x0 + 24.0, 96.0),
        s.tag(&format!("S{n}2")),
    );
    let (c1, c2) = pins.no(call_tag);
    let call = s.sym(page, "iec/contacts/no", (x0 + 24.0, 120.0), s.tag(call_tag));
    let j2 = s.junction(page, (x0, 144.0));
    w(s, from, &j1, &[]);
    w(s, &j1, &format!("{hand}:13"), &[]);
    w(s, &j1, &format!("{auto}:13"), &[(x0 + 24.0, 88.0)]);
    w(s, &format!("{auto}:14"), &format!("{call}:{c1}"), &[]);
    w(s, &format!("{hand}:14"), &j2, &[]);
    w(s, &format!("{call}:{c2}"), &j2, &[(x0 + 24.0, 144.0)]);
    j2
}

/// The running lamp of contactor `n`.
pub(super) fn running_lamp(s: &mut Draft, page: &str, x: f64, n: usize, pins: &mut Pins) {
    let w = |s: &mut Draft, a: &str, b: &str| s.wire(page, a, b, 0.75, &[], None);
    let l24 = s.feed(page, "+24V", (x, 24.0), false);
    let ktag = format!("K{n}");
    let (l1, l2) = pins.no(&ktag);
    let lk = s.sym(page, "iec/contacts/no", (x, 48.0), s.tag(&ktag));
    let lamp = s.sym(
        page,
        "iec/signalling/lamp_green",
        (x, 80.0),
        s.tag(&format!("H{n}")),
    );
    let l0 = s.feed_dir(page, "0V", (x, 112.0), false, true);
    w(s, &format!("{l24}:1"), &format!("{lk}:{l1}"));
    w(s, &format!("{lk}:{l2}"), &format!("{lamp}:X1"));
    w(s, &format!("{lamp}:X2"), &format!("{l0}:1"));
}

/// The selectors and the running lamp of motor `n` (`auto`: hand and automatic, else one service
/// switch), in place of the stop and start buttons the feeder drawing listed.
pub(super) fn selector_devices(s: &mut Draft, n: usize, name: &str, auto: bool) {
    let old = [format!("S{n}1"), format!("S{n}2"), format!("H{n}")].map(|t| s.tag(&t));
    s.devices.retain(|d| !old.contains(&d.tag));
    let modes: &[&str] = if auto {
        &["hand", "auto"]
    } else {
        &["service switch"]
    };
    for (i, what) in modes.iter().enumerate() {
        let tag = format!("S{n}{}", i + 1);
        s.device(
            s.tag(&tag),
            format!("{name} {what}"),
            Part::Article("SEL-22MM-HAND".into()),
        );
    }
    s.device(
        s.tag(&format!("H{n}")),
        format!("{name} running"),
        Part::Catalog(("Generic", "GEN-LAMP-22-G")),
    );
}

/// A fault or warning lamp.
pub(super) fn lamp_device(s: &mut Draft, tag: &str, what: &str) {
    s.device(
        s.tag(tag),
        what.into(),
        Part::Catalog(("Generic", "GEN-LAMP-22-R")),
    );
}

/// A yellow lamp: something wants attention, nothing stops.
pub(super) fn warning_lamp_device(s: &mut Draft, tag: &str, what: &str) {
    s.device(
        s.tag(tag),
        what.into(),
        Part::Catalog(("Generic", "GEN-LAMP-22-A")),
    );
}

/// Lamps, selectors, buttons and the emergency stop go on the door; the planner keeps pilot
/// devices on the plate unless they say so.
pub(super) fn pilots_on_the_door(s: &mut Draft) {
    let cab = format!("{}-", s.cur);
    for d in &mut s.devices {
        let Some(code) = d.tag.strip_prefix(&cab) else {
            continue;
        };
        if code.starts_with('H') || code.starts_with('S') {
            d.text_props.push(("mounting_site", "door"));
        }
    }
}

/// A load that is not a motor, on a circuit breaker and a contactor.
pub(super) struct LoadFeeder {
    pub n: usize,
    pub name: String,
    pub kw: f64,
    /// Three-phase 400 V; else one phase and neutral, 230 V.
    pub three_phase: bool,
    pub cable_m: f64,
}

const MCB_A: &[f64] = &[6.0, 10.0, 16.0, 20.0, 25.0, 32.0, 40.0, 50.0, 63.0];

impl LoadFeeder {
    /// Current of the resistive load, A (formula, power factor 1).
    pub(super) fn amps(&self) -> f64 {
        if self.three_phase {
            self.kw * 1000.0 / (3f64.sqrt() * 400.0)
        } else {
            self.kw * 1000.0 / 230.0
        }
    }

    /// The breaker for 1.25 times the current and the planning conductor for that breaker; `None`
    /// above 63 A.
    pub(super) fn sizes(&self) -> Option<(f64, f64)> {
        let breaker = MCB_A.iter().copied().find(|a| *a >= 1.25 * self.amps())?;
        Some((breaker, sizing::conductor_mm2(breaker)?))
    }
}

/// Draws a [`LoadFeeder`] on a power page at `x0`: breaker, contactor, terminals, cable and load.
pub(super) fn load_feeder(
    s: &mut Draft,
    page: &str,
    x0: f64,
    strip: &str,
    f: &LoadFeeder,
) -> Option<()> {
    let n = f.n;
    let (breaker, mm2) = f.sizes()?;
    let (pots, breaker_symbol, contactor_symbol, load_symbol): (&[&str], _, _, _) = if f.three_phase
    {
        (
            &["L1", "L2", "L3"],
            "iec/protection/mcb_3p",
            "iec/contactors/main_3p",
            "iec/passive/heater_3ph",
        )
    } else {
        (
            &["L1", "N"],
            "iec/protection/mcb_2p",
            "iec/contactors/main_2p",
            "iec/loads/load_1ph",
        )
    };
    let q = s.sym(page, breaker_symbol, (x0, 48.0), s.tag(&format!("Q{n}")));
    let k = s.sym(page, contactor_symbol, (x0, 84.0), s.tag(&format!("K{n}")));
    let tag = format!("{}+FLD-E{n}", s.plant);
    let load = s.sym(page, load_symbol, (x0, 160.0), tag.clone());
    let cable = format!("{}-W{n}", s.plant);
    let names: &[&str] = if f.three_phase {
        &["U", "V", "W"]
    } else {
        &["L", "N"]
    };
    let load_pins: &[&str] = if f.three_phase {
        &["1", "2", "3"]
    } else {
        &["L", "N"]
    };
    for (i, pot) in pots.iter().enumerate() {
        let x = x0 + 8.0 * i as f64;
        let feed = s.feed(page, pot, (x, 24.0), false);
        let t = s.term(page, strip, &format!("{n}{}", names[i]), (x, 124.0), false);
        let (top, bottom) = (2 * i + 1, 2 * i + 2);
        for (a, b, c) in [
            (format!("{feed}:1"), format!("{q}:{top}"), None),
            (format!("{q}:{bottom}"), format!("{k}:{top}"), None),
            (format!("{k}:{bottom}"), format!("{t}:1"), None),
            (
                format!("{t}:2"),
                format!("{load}:{}", load_pins[i]),
                Some(cable.as_str()),
            ),
        ] {
            s.wire(page, &a, &b, mm2, &[], c);
        }
    }
    // The heating element symbol has no earth pin: the earth core ends on a PE mark beside it.
    let (xp, frame) = if f.three_phase {
        let mark = s.feed_dir(page, "PE", (x0 + 32.0, 160.0), true, true);
        (x0 + 32.0, format!("{mark}:1"))
    } else {
        (x0 + 16.0, format!("{load}:PE"))
    };
    let pe = s.feed(page, "PE", (xp, 24.0), true);
    let t = s.term(page, strip, &format!("{n}PE"), (xp, 124.0), true);
    s.wire(page, &format!("{pe}:1"), &format!("{t}:1"), mm2, &[], None);
    s.wire(page, &format!("{t}:2"), &frame, mm2, &[], Some(&cable));

    let poles = pots.len() as f64;
    let planning = "(planning value, to be checked)";
    let amps = format!("{breaker}");
    let mcb = format!("MCB-{poles}P-C{amps}");
    if s.articles.iter().all(|a| a.id != mcb) {
        s.article(
            &mcb,
            &format!("Miniature circuit breaker {poles} pole, C {amps} A {planning}"),
            (18.0 * poles, 90.0, 70.0),
            (0.12 * breaker * poles).max(2.0),
            &[
                ("max_ambient_c", 60.0),
                ("poles", poles),
                ("rated_current_a", breaker),
            ],
        );
    }
    let contactor = format!("CONT-{poles}P-AC1-{amps}A-24VDC");
    if s.articles.iter().all(|a| a.id != contactor) {
        s.article(
            &contactor,
            &format!("Contactor {poles} pole, AC-1 {amps} A, coil 24 V DC {planning}"),
            (45.0, 85.0, 93.0),
            0.2 * breaker,
            &[("max_ambient_c", 60.0), ("poles", poles)],
        );
    }
    let cores = if f.three_phase {
        vec!["BN", "BK", "GY", "GNYE"]
    } else {
        vec!["BN", "BU", "GNYE"]
    };
    let cable_id = format!("CABLE-{}G{mm2}-LOAD", cores.len());
    if s.articles.iter().all(|a| a.id != cable_id) {
        s.article(
            &cable_id,
            &format!("Cable {}G{mm2} mm\u{b2} {planning}", cores.len()),
            (0.0, 0.0, 0.0),
            0.0,
            &[],
        );
    }
    let kw = crate::lineup::num(f.kw);
    let load_id = format!("LOAD-{kw}KW-{poles}P");
    if s.articles.iter().all(|a| a.id != load_id) {
        s.article(
            &load_id,
            &format!("{} {kw} kW {planning}", f.name),
            (300.0, 300.0, 200.0),
            0.0,
            &[],
        );
    }
    s.cables.push(CableRow {
        tag: cable.clone(),
        cores,
        mm2,
        length_m: f.cable_m,
        description: format!("{} cable", f.name),
        shields: Vec::new(),
    });
    s.cable_parts.push((cable, Part::Article(cable_id)));
    s.device(
        s.tag(&format!("Q{n}")),
        format!("{} breaker", f.name),
        Part::Article(mcb),
    );
    s.device(
        s.tag(&format!("K{n}")),
        format!("{} contactor", f.name),
        Part::Article(contactor),
    );
    s.device_num(
        tag,
        f.name.clone(),
        Part::Article(load_id),
        &[("power_kw", f.kw)],
    );
    Some(())
}

/// A 2-wire transmitter in the field whose signal the drives follow.
pub(super) struct Loop<'a> {
    pub page: &'a str,
    pub article: &'static str,
    pub article_text: &'static str,
    pub device: &'a str,
    pub cable: &'a str,
    pub cable_m: f64,
}

/// The page of a transmitter `-B20` and its 4-20 mA loop through the analog input of every drive.
pub(super) fn loop_page(s: &mut Draft, total: usize, l: &Loop<'_>) {
    s.article(l.article, l.article_text, (40.0, 100.0, 40.0), 0.0, &[]);
    let page = s.page(l.page);
    let page = page.as_str();
    let strip = s.strip(2);
    let tag = format!("{}+FLD-B20", s.plant);
    let cable = format!("{}-W100", s.plant);
    let f = s.feed(page, "+24V", (64.0, 24.0), false);
    let a = s.term(page, &strip, "20A", (64.0, 48.0), false);
    let tx = s.sym(page, "iec/sensors/transmitter", (64.0, 88.0), tag.clone());
    let b = s.term(page, &strip, "20B", (112.0, 104.0), false);
    s.wire(page, &format!("{f}:1"), &format!("{a}:1"), 0.75, &[], None);
    let run = Some(cable.as_str());
    s.wire(page, &format!("{a}:2"), &format!("{tx}:+"), 0.75, &[], run);
    s.wire(
        page,
        &format!("{tx}:-"),
        &format!("{b}:1"),
        0.75,
        &[(72.0, 76.0), (112.0, 76.0)],
        run,
    );
    let mut from = format!("{b}:2");
    let mut corners: Vec<(f64, f64)> = Vec::new();
    const TOP: f64 = 136.0;
    const STEP: f64 = 64.0;
    for i in 0..total {
        let x = 112.0 + STEP * i as f64;
        let input = s.sym(
            page,
            "iec/drives/analog_input",
            (x, TOP),
            s.tag(&format!("U{}", i + 11)),
        );
        s.wire(page, &from, &format!("{input}:AI+"), 0.75, &corners, None);
        from = format!("{input}:AI-");
        let between = x + STEP / 2.0;
        corners = vec![
            (x, TOP + 28.0),
            (between, TOP + 28.0),
            (between, TOP - 12.0),
            (x + STEP, TOP - 12.0),
        ];
    }
    let x = 112.0 + STEP * (total - 1) as f64;
    let z = s.feed_dir(page, "0V", (x, TOP + 48.0), false, true);
    s.wire(page, &from, &format!("{z}:1"), 0.75, &[], None);
    s.cables.push(CableRow {
        tag: cable.clone(),
        cores: vec!["BN", "BU"],
        mm2: 0.75,
        length_m: l.cable_m,
        description: l.cable.into(),
        shields: Vec::new(),
    });
    s.cable_parts
        .push((cable, Part::Article("CABLE-2X0.75".into())));
    s.device_with(tag, l.device.into(), Part::Article(l.article.into()), &[]);
}
