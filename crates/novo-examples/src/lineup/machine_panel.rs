//! The interface panel of a bought-in machine (a filler, a labeller, a palletiser): the lockable
//! main switch and 24 V supply, the machine's protected and safety-switched supply, its emergency
//! stops and light curtain, and every signal to and from the site PLC through an interface relay.
//! What is inside the machine is its maker's and is not drawn. Sizes are planning values.

use super::conveyor::{Incomer, incomer_for};
use super::{
    Block, CabinetIntent, CableRow, Catalog, Draft, LineupError, Part, SpecTexts, field, hall,
    safety, sizing,
};

/// The machine's power inlet.
#[derive(Debug, Clone, PartialEq)]
pub struct MachineSupply {
    pub voltage_v: f64,
    pub phases: u8,
    pub current_a: f64,
    /// One-way length of the supply cable from the panel to the machine, m.
    pub cable_m: f64,
}

/// One hard-wired signal between the machine and the site PLC.
#[derive(Debug, Clone, PartialEq)]
pub struct MachineSignal {
    pub name: String,
    /// True for a status the machine reports; false for a command the PLC gives.
    pub from_machine: bool,
    /// True for a 4-20 mA or 0-10 V value: it runs straight through, never through a relay.
    pub analog: bool,
}

/// What the panel is drawn from.
#[derive(Debug, Clone, PartialEq)]
pub struct MachinePanel {
    pub id: String,
    /// The machine's name, as the user wrote it.
    pub name: String,
    /// What tells this machine from the others in the potential names (`CP1`).
    pub key: String,
    /// The plant tag with its equals sign (`=M`).
    pub plant: String,
    pub short_circuit_ka: f64,
    pub supply: MachineSupply,
    pub signals: Vec<MachineSignal>,
    pub emergency_stop: bool,
    pub light_curtain: bool,
    /// A two-channel guard door switch on its own safety relay, with a manual reset.
    pub guard_door: bool,
    /// What the machine asks for that the panel does not draw, in words.
    pub left_out: Vec<String>,
}

/// The most signals one panel takes.
pub const MAX_PANEL_SIGNALS: usize = 24;

const PER_PAGE: usize = 6;
/// Control and 24 V supply current added to the machine's, A (planning value).
const CONTROL_A: f64 = 1.0;
const MCB_A: &[f64] = &[6.0, 10.0, 16.0, 20.0, 25.0, 32.0, 40.0, 50.0, 63.0];

/// The breaker is at least this many times the supply current (planning value).
const BREAKER_MARGIN: f64 = 1.25;

struct Sized {
    breaker_a: f64,
    mm2: f64,
}

impl MachinePanel {
    fn sized(&self) -> Result<(Incomer, Sized), LineupError> {
        let s = &self.supply;
        if !(s.current_a.is_finite() && s.current_a > 0.0 && s.cable_m > 0.0) {
            return Err(LineupError(
                "the machine needs a supply current and a cable length above zero".into(),
            ));
        }
        if !matches!(s.phases, 1 | 3) {
            return Err(LineupError("the supply has 1 or 3 phases".into()));
        }
        let breaker_a = MCB_A
            .iter()
            .copied()
            .find(|a| *a >= BREAKER_MARGIN * s.current_a)
            .ok_or_else(|| {
                let largest = MCB_A[MCB_A.len() - 1];
                LineupError(format!(
                    "{:.1} A is more than the {:.1} A this panel takes: its breaker is sized at \
                     {BREAKER_MARGIN} times the current (planning value) and the largest here is \
                     {largest:.0} A. Use the MCC kit for this supply",
                    s.current_a,
                    largest / BREAKER_MARGIN
                ))
            })?;
        let mm2 = sizing::conductor_mm2(breaker_a)
            .ok_or_else(|| LineupError("no planning conductor for that breaker".into()))?;
        // The main switch carries at least what the breaker behind it lets through.
        let incomer = incomer_for((s.current_a + CONTROL_A).max(breaker_a))
            .ok_or_else(|| LineupError("the current is above the largest main switch".into()))?;
        Ok((incomer, Sized { breaker_a, mm2 }))
    }

    /// Writes the five spec files.
    pub fn generate(&self) -> Result<SpecTexts, LineupError> {
        if self.signals.len() > MAX_PANEL_SIGNALS {
            return Err(LineupError(format!(
                "a machine panel takes {MAX_PANEL_SIGNALS} signals at most, not {}",
                self.signals.len()
            )));
        }
        let (incomer, sized) = self.sized()?;
        let cur = format!("{}+CAB", self.plant);
        let mut s = Draft::new(self.plant.clone(), cur);
        articles(&mut s, &incomer, self.short_circuit_ka);

        let x0 = s.strip(0);
        if let Some(row) = s.strips.iter_mut().find(|(t, _)| *t == x0) {
            row.1 = 5;
        }
        let page = s.page("Incoming supply and 24 V");
        s.blocks.push(Block {
            page,
            strip: x0,
            mm2: incomer.supply_mm2,
            protection_a: None,
        });
        s.device(
            s.tag("Q0"),
            format!("Main switch {} A", incomer.rated_a),
            Part::Article(incomer.article.into()),
        );
        s.device(
            s.tag("Q10"),
            "Control supply breaker".into(),
            Part::Article(super::control_breaker(self.short_circuit_ka).0.into()),
        );
        s.device(
            s.tag("G1"),
            "24 V DC power supply".into(),
            Part::Catalog(("Phoenix Contact", "2904601") as Catalog),
        );
        s.cable_parts.push((
            format!("{}-W0", self.plant),
            Part::Article(incomer.cable.into()),
        ));

        if self.emergency_stop {
            let mirrors = [s.tag("K20"), s.tag("K21")];
            safety::safety_area_mirrored(
                &mut s,
                1,
                &self.name,
                &format!("-{}", self.key),
                &mirrors,
            );
        }
        if self.light_curtain {
            s.properties.push((
                "cog:safety-relay-ossd.cog.toml".into(),
                include_str!("safety-relay-ossd.cog.toml").into(),
            ));
            s.properties.push((
                "cog:safety-relay-ossd.cog.toml:st".into(),
                include_str!("safety-relay-2ch.cog.st").into(),
            ));
        }
        if self.emergency_stop || self.guard_door {
            s.properties.push((
                "cog:safety-relay-2ch.cog.toml".into(),
                include_str!("safety-relay-2ch.cog.toml").into(),
            ));
            s.properties.push((
                "cog:safety-relay-2ch.cog.toml:st".into(),
                include_str!("safety-relay-2ch.cog.st").into(),
            ));
        }
        self.supply_page(&mut s, &sized);
        if self.light_curtain {
            self.curtain_page(&mut s);
        }
        if self.guard_door {
            self.guard_page(&mut s);
        }
        self.signal_pages(&mut s);
        field::pilots_on_the_door(&mut s);

        let shell = super::Lineup {
            id: self.id.clone(),
            name: self.name.clone(),
            description: format!(
                "Interface panel for {}: main switch, 24 V supply, switched machine supply{}, signals to the PLC \
through interface relays (analog values straight through). \
The inside of the machine is its maker's. Sizes, ratings and the {} m supply cable are planning \
values (estimate), not a verified design.{}",
                self.name,
                [
                    (self.emergency_stop, "emergency stop"),
                    (self.light_curtain, "light curtain"),
                    (self.guard_door, "guard door"),
                ]
                .iter()
                .filter(|(drawn, _)| *drawn)
                .map(|(_, what)| format!(", {what}"))
                .collect::<String>(),
                self.supply.cable_m,
                self.left_out
                    .iter()
                    .map(|l| format!(" Not drawn: {l}."))
                    .collect::<String>()
            ),
            plant: self.plant.clone(),
            short_circuit_ka: self.short_circuit_ka,
            cabinet: CabinetIntent::default(),
            groups: Vec::new(),
            sections: Vec::new(),
            ..hall()
        };
        Ok(SpecTexts {
            example: shell.example_text(&s, "+CAB"),
            devices: super::devices_text(&s),
            drawing: super::drawing_text(&s),
            wiring: super::wiring_text(&s),
            cabinet: shell.cabinet_text(),
        })
    }

    /// Generates and parses in one step.
    pub fn build_spec(&self) -> Result<crate::spec::Spec, LineupError> {
        self.generate()?
            .parse()
            .map_err(|e| LineupError(format!("generated spec does not parse: {e}")))
    }

    /// Where the stop chain starts: the emergency stop's area supply, else 24 V.
    fn stop_supply(&self) -> String {
        if self.emergency_stop {
            format!("AREA1-{}.24V", self.key)
        } else {
            "+24V".to_owned()
        }
    }

    /// The chain behind the light curtain's relay.
    fn curtain_supply(&self) -> String {
        if self.light_curtain {
            format!("AREA9-{}.24V", self.key)
        } else {
            self.stop_supply()
        }
    }

    /// What the supply contactors' coils hang on: the end of the stop chain.
    fn coil_supply(&self) -> String {
        if self.guard_door {
            format!("AREA8-{}.24V", self.key)
        } else {
            self.curtain_supply()
        }
    }

    /// The number of each supply contactor's auxiliary contact on the supply page: they are
    /// numbered in the order drawn, and the emergency stop's relay page holds the first one.
    fn lamp_contact(&self) -> u8 {
        1 + u8::from(self.emergency_stop)
    }

    /// The reset loop of a stop relay: the mirror contacts of both supply contactors in series,
    /// from `from` to `to`.
    fn mirrors(s: &mut Draft, p: &str, x: f64, n: u8, from: String, to: String) {
        let mut last = from;
        for (i, k) in ["K20", "K21"].into_iter().enumerate() {
            let m = s.sym(p, "iec/contacts/nc", (x, 40.0 + 24.0 * i as f64), s.tag(k));
            s.wire(p, &last, &format!("{m}:{n}1"), 0.75, &[], None);
            last = format!("{m}:{n}2");
        }
        s.wire(p, &last, &to, 0.75, &[], None);
    }

    /// Breaker, two safety contactors in series, terminals, cable and the machine as one load; the
    /// coils with the stop chain in front of them and the supply-on lamp beside them.
    fn supply_page(&self, s: &mut Draft, z: &Sized) {
        let page = s.page("Machine supply");
        let p = page.as_str();
        let three = self.supply.phases == 3;
        let (live, breaker_symbol, contactor_symbol, load_symbol): (&[&str], _, _, _) = if three {
            (
                &["L1", "L2", "L3"],
                "iec/protection/mcb_3p",
                "iec/contactors/main_3p",
                "iec/loads/load_3ph",
            )
        } else {
            (
                &["L1"],
                "iec/protection/mcb_2p",
                "iec/contactors/main_2p",
                "iec/loads/load_1ph",
            )
        };
        let poles = if three { 3.0 } else { 2.0 };
        let x0 = 40.0;
        let strip = s.strip(4);
        let q = s.sym(p, breaker_symbol, (x0, 48.0), s.tag("Q1"));
        let k = s.sym(p, contactor_symbol, (x0, 76.0), s.tag("K20"));
        let k2 = s.sym(p, contactor_symbol, (x0, 104.0), s.tag("K21"));
        let load = s.sym(p, load_symbol, (x0, 180.0), format!("{}+FLD-E1", s.plant));
        let cable = format!("{}-W1", s.plant);
        let pots: Vec<&str> = if three {
            live.to_vec()
        } else {
            vec!["L1", "N"]
        };
        let names: &[&str] = if three { &["U", "V", "W"] } else { &["L", "N"] };
        let load_pins: &[&str] = if three {
            &["L1", "L2", "L3"]
        } else {
            &["L", "N"]
        };
        for (i, pot) in pots.iter().enumerate() {
            let x = x0 + 8.0 * i as f64;
            let feed = s.feed(p, pot, (x, 24.0), false);
            let t = s.term(p, &strip, names[i], (x, 140.0), false);
            if names[i] == "N"
                && let Some(e) = s.elements.last_mut()
            {
                e.symbol = Some("terminal_n".to_owned());
            }
            let (top, bottom) = (2 * i + 1, 2 * i + 2);
            for (a, b, c) in [
                (format!("{feed}:1"), format!("{q}:{top}"), None),
                (format!("{q}:{bottom}"), format!("{k}:{top}"), None),
                (format!("{k}:{bottom}"), format!("{k2}:{top}"), None),
                (format!("{k2}:{bottom}"), format!("{t}:1"), None),
                (
                    format!("{t}:2"),
                    format!("{load}:{}", load_pins[i]),
                    Some(cable.as_str()),
                ),
            ] {
                s.wire(p, &a, &b, z.mm2, &[], c);
            }
        }
        // Neutral (three-phase only) and protective earth go straight through the terminals.
        let mut straight = vec![("PE", "PE", "PE", true)];
        if three {
            straight.insert(0, ("N", "N", "N", false));
        }
        for (j, (pot, name, pin, pe)) in straight.into_iter().enumerate() {
            let x = x0 + 8.0 * (pots.len() + j) as f64;
            let feed = s.feed(p, pot, (x, 24.0), pe);
            let t = s.term(p, &strip, name, (x, 140.0), pe);
            if name == "N"
                && let Some(e) = s.elements.last_mut()
            {
                e.symbol = Some("terminal_n".to_owned());
            }
            s.wire(p, &format!("{feed}:1"), &format!("{t}:1"), z.mm2, &[], None);
            s.wire(
                p,
                &format!("{t}:2"),
                &format!("{load}:{pin}"),
                z.mm2,
                &[],
                Some(&cable),
            );
        }

        // Both coils, fed from the end of the stop chain.
        let pot = self.coil_supply();
        for (k, x) in [("K20", 120.0), ("K21", 150.0)] {
            let from = s.supply(p, &pot, (x, 24.0), false);
            let coil = s.sym(p, "iec/coils/contactor", (x, 80.0), s.tag(k));
            let f0 = s.feed_dir(p, "0V", (x, 104.0), false, true);
            s.wire(
                p,
                &format!("{from}:1"),
                &format!("{coil}:A1"),
                0.75,
                &[],
                None,
            );
            s.wire(
                p,
                &format!("{coil}:A2"),
                &format!("{f0}:1"),
                0.75,
                &[],
                None,
            );
        }
        let l24 = s.feed(p, "+24V", (180.0, 24.0), false);
        let aux = s.sym(p, "iec/contacts/no", (180.0, 40.0), s.tag("K20"));
        let aux2 = s.sym(p, "iec/contacts/no", (180.0, 62.0), s.tag("K21"));
        let lamp = s.sym(p, "iec/signalling/lamp_green", (180.0, 80.0), s.tag("H1"));
        let l0 = s.feed_dir(p, "0V", (180.0, 104.0), false, true);
        let n = self.lamp_contact();
        for (a, b) in [
            (format!("{l24}:1"), format!("{aux}:{n}3")),
            (format!("{aux}:{n}4"), format!("{aux2}:{n}3")),
            (format!("{aux2}:{n}4"), format!("{lamp}:X1")),
            (format!("{lamp}:X2"), format!("{l0}:1")),
        ] {
            s.wire(p, &a, &b, 0.75, &[], None);
        }

        let n_cores = pots.len() + if three { 2 } else { 1 };
        let cores = match (three, n_cores) {
            (true, _) => vec!["BN", "BK", "GY", "BU", "GNYE"],
            _ => vec!["BN", "BU", "GNYE"],
        };
        let cable_id = format!("CABLE-{n_cores}G{}-MACHINE", crate::lineup::num(z.mm2));
        s.article(
            &cable_id,
            &format!(
                "Machine supply cable {n_cores}G{} mm\u{b2} (planning value)",
                crate::lineup::num(z.mm2)
            ),
            (0.0, 0.0, 0.0),
            0.0,
            &[],
        );
        s.cables.push(CableRow {
            tag: cable.clone(),
            cores,
            mm2: z.mm2,
            length_m: self.supply.cable_m,
            // No machine name here: "6 x 1 l" in a cable text reads as its core count.
            description: "Machine supply cable, length assumed".into(),
            shields: vec![],
        });
        s.cable_parts.push((cable, Part::Article(cable_id)));

        let mcb = format!("MCB-{poles}P-C{}", z.breaker_a);
        s.article(
            &mcb,
            &format!(
                "Miniature circuit breaker {poles} pole, C {} A (planning value)",
                z.breaker_a
            ),
            (18.0 * poles, 90.0, 70.0),
            (0.12 * z.breaker_a * poles).max(2.0),
            &[
                ("max_ambient_c", 60.0),
                ("poles", poles),
                ("rated_current_a", z.breaker_a),
            ],
        );
        let contactor = format!("CONT-{poles}P-AC1-{}A-24VDC", z.breaker_a);
        s.article(
            &contactor,
            &format!(
                "Contactor {poles} pole, AC-1 {} A, coil 24 V DC (planning value)",
                z.breaker_a
            ),
            (45.0, 85.0, 93.0),
            0.2 * z.breaker_a,
            &[("max_ambient_c", 60.0), ("poles", poles)],
        );
        let kva = if three {
            self.supply.current_a * 3f64.sqrt() * self.supply.voltage_v / 1000.0
        } else {
            self.supply.current_a * self.supply.voltage_v / 1000.0
        };
        // The real power, with a power factor of 0.85 assumed.
        let kw = (kva * 0.85 * 10.0).round() / 10.0;
        let kva = (kva * 10.0).round() / 10.0;
        let machine = format!("MACHINE-{}VA-{poles}P", (kva * 1000.0).round());
        s.article(
            &machine,
            &format!(
                "Machine with its own control, about {kva} kVA, {kw} kW at power factor 0.85 \
(planning values)"
            ),
            (600.0, 600.0, 1200.0),
            0.0,
            &[("rated_current_a", self.supply.current_a)],
        );
        s.device(
            s.tag("Q1"),
            format!("{} supply protection", self.name),
            Part::Article(mcb),
        );
        for (tag, which) in [("K20", "A"), ("K21", "B")] {
            s.device(
                s.tag(tag),
                format!("{} supply contactor {which}", self.name),
                Part::Article(contactor.clone()),
            );
        }
        s.device(
            s.tag("H1"),
            format!("{} supply on", self.name),
            Part::Article("LAMP-22MM-GN-24V".into()),
        );
        s.device_num(
            format!("{}+FLD-E1", s.plant),
            self.name.clone(),
            Part::Article(machine),
            &[("power_kw", kw)],
        );
    }

    /// The light curtain on its own safety relay with a monitored reset; the relay's two contacts
    /// sit in front of the supply contactors' coils.
    fn curtain_page(&self, s: &mut Draft) {
        let page = s.page("Light curtain");
        let p = page.as_str();
        let k = s.tag("K5");
        let plant = s.plant.clone();
        let tx = s.sym(
            p,
            "iec/safety/light_curtain_tx",
            (60.0, 40.0),
            format!("{plant}+FLD-B1"),
        );
        let rx = s.sym(
            p,
            "iec/safety/light_curtain_rx",
            (120.0, 40.0),
            format!("{plant}+FLD-B2"),
        );
        let kr = s.sym(p, "iec/safety/relay", (40.0, 120.0), k.clone());
        for (at, pin) in [(&tx, "L+"), (&rx, "L+")] {
            let x = if at == &tx { 60.0 } else { 120.0 };
            let f = s.feed(p, "+24V", (x, 24.0), false);
            s.wire(
                p,
                &format!("{f}:1"),
                &format!("{at}:{pin}"),
                0.75,
                &[],
                None,
            );
        }
        for (at, x) in [(&tx, 68.0), (&rx, 128.0)] {
            let z = s.feed(p, "0V", (x, 24.0), false);
            s.wire(p, &format!("{z}:1"), &format!("{at}:M"), 0.75, &[], None);
        }
        let res = s.feed(p, "+24V", (136.0, 24.0), false);
        let reset_feed = s.feed(p, "+24V", (192.0, 24.0), false);
        let button = s.sym(
            p,
            "iec/operators/pushbutton_no",
            (192.0, 88.0),
            s.tag("S62"),
        );
        let a1 = s.feed(p, "+24V", (24.0, 96.0), false);
        let a2 = s.feed_dir(p, "0V", (24.0, 150.0), false, true);
        for (a, b) in [
            (format!("{a1}:1"), format!("{kr}:A1")),
            (format!("{kr}:A2"), format!("{a2}:1")),
            (format!("{rx}:OSSD1"), format!("{kr}:S12")),
            (format!("{rx}:OSSD2"), format!("{kr}:S22")),
            (format!("{rx}:RES"), format!("{res}:1")),
            (format!("{button}:14"), format!("{kr}:S34")),
        ] {
            s.wire(p, &a, &b, 0.75, &[], None);
        }
        let n = self.lamp_contact() + 1;
        Self::mirrors(
            s,
            p,
            192.0,
            n,
            format!("{reset_feed}:1"),
            format!("{button}:13"),
        );
        // Both relay contacts in series in front of the supply contactors, and a lamp on the
        // relay's signalling contact while the curtain is not clear.
        let from = s.supply(p, &self.stop_supply(), (150.0, 130.0), false);
        let out = s.supply(p, &format!("AREA9-{}.24V", self.key), (120.0, 176.0), true);
        // Beside the lamp, so that the wire to 41 does not run through its pin.
        let lamp_feed = s.feed(p, "+24V", (216.0, 96.0), false);
        let lamp = s.sym(p, "iec/signalling/lamp_amber", (230.0, 150.0), s.tag("H2"));
        let lamp_0v = s.feed_dir(p, "0V", (230.0, 176.0), false, true);
        s.text(
            p,
            "Clearing the curtain starts nothing: press Reset, from where the whole zone is in view.",
            (40.0, 205.0),
        );
        for (a, b) in [
            (format!("{from}:1"), format!("{kr}:13")),
            (format!("{kr}:14"), format!("{kr}:23")),
            (format!("{kr}:24"), format!("{out}:1")),
            (format!("{lamp_feed}:1"), format!("{kr}:41")),
            (format!("{kr}:42"), format!("{lamp}:X1")),
            (format!("{lamp}:X2"), format!("{lamp_0v}:1")),
        ] {
            s.wire(p, &a, &b, 0.75, &[], None);
        }
        s.device(
            s.tag("H2"),
            "Light curtain not clear".into(),
            Part::Article("LAMP-22MM-YE-24V".into()),
        );
        s.device_with(
            k,
            "Light curtain safety relay".into(),
            Part::Article("RELAY-OSSD-24V".into()),
            &[("sim.cog", "safety-relay-ossd.cog.toml")],
        );
        s.device(
            s.tag("S62"),
            "Reset light curtain".into(),
            Part::Catalog(super::cat("start").expect("start button part")),
        );
        for (n, d) in [
            ("B1", "Light curtain transmitter"),
            ("B2", "Light curtain receiver"),
        ] {
            s.device(
                format!("{plant}+FLD-{n}"),
                d.into(),
                Part::Article("LIGHT-CURTAIN-HEAD".into()),
            );
        }
    }

    /// The guard door on its own two-channel safety relay with a manual reset; the relay's two
    /// contacts sit in front of the supply contactors' coils.
    fn guard_page(&self, s: &mut Draft) {
        let page = s.page("Guard door");
        let p = page.as_str();
        let k = s.tag("K6");
        let plant = s.plant.clone();
        let door = s.sym(
            p,
            "iec/safety/door_switch_nc",
            (100.0, 40.0),
            format!("{plant}+FLD-S60"),
        );
        let kr = s.sym(p, "iec/safety/relay", (40.0, 100.0), k.clone());
        let a1 = s.feed(p, "+24V", (40.0, 70.0), false);
        let a2 = s.feed_dir(p, "0V", (40.0, 150.0), false, true);
        let reset_feed = s.feed(p, "+24V", (180.0, 24.0), false);
        let button = s.sym(
            p,
            "iec/operators/pushbutton_no",
            (180.0, 88.0),
            s.tag("S61"),
        );
        let from = s.supply(p, &self.curtain_supply(), (120.0, 100.0), false);
        let out = s.supply(p, &format!("AREA8-{}.24V", self.key), (120.0, 176.0), true);
        for (a, b) in [
            (format!("{a1}:1"), format!("{kr}:A1")),
            (format!("{kr}:A2"), format!("{a2}:1")),
            (format!("{kr}:S11"), format!("{door}:11")),
            (format!("{door}:12"), format!("{kr}:S12")),
            (format!("{kr}:S21"), format!("{door}:21")),
            (format!("{door}:22"), format!("{kr}:S22")),
            (format!("{button}:14"), format!("{kr}:S34")),
            (format!("{from}:1"), format!("{kr}:13")),
            (format!("{kr}:14"), format!("{kr}:23")),
            (format!("{kr}:24"), format!("{out}:1")),
        ] {
            s.wire(p, &a, &b, 0.75, &[], None);
        }
        let n = self.lamp_contact() + 1 + u8::from(self.light_curtain);
        // A lamp on the relay's signalling contact while the door is not closed.
        let lamp_feed = s.feed(p, "+24V", (150.0, 96.0), false);
        let lamp = s.sym(p, "iec/signalling/lamp_amber", (150.0, 150.0), s.tag("H3"));
        let lamp_0v = s.feed_dir(p, "0V", (150.0, 176.0), false, true);
        for (a, b) in [
            (format!("{lamp_feed}:1"), format!("{kr}:41")),
            (format!("{kr}:42"), format!("{lamp}:X1")),
            (format!("{lamp}:X2"), format!("{lamp_0v}:1")),
        ] {
            s.wire(p, &a, &b, 0.75, &[], None);
        }
        s.device(
            s.tag("H3"),
            "Guard door not closed".into(),
            Part::Article("LAMP-22MM-YE-24V".into()),
        );
        Self::mirrors(
            s,
            p,
            220.0,
            n,
            format!("{reset_feed}:1"),
            format!("{button}:13"),
        );
        s.device_with(
            k,
            "Guard door safety relay".into(),
            Part::Catalog(("Pilz", "777313")),
            &[("sim.cog", "safety-relay-2ch.cog.toml")],
        );
        s.device(
            format!("{plant}+FLD-S60"),
            "Guard door switch".into(),
            Part::Article("GUARD-SWITCH-2NC".into()),
        );
        s.device(
            s.tag("S61"),
            "Reset guard door".into(),
            Part::Catalog(super::cat("start").expect("start button part")),
        );
    }

    /// Every signal through its own interface relay: the coil on the source side, a
    /// potential-free contact on the other.
    fn signal_pages(&self, s: &mut Draft) {
        for (pi, chunk) in self.signals.chunks(PER_PAGE).enumerate() {
            let page = s.page(&format!("Signals to and from the PLC {}", pi + 1));
            let p = page.as_str();
            let x2 = s.strip(2);
            let x3 = s.strip(3);
            // The common returns of both sides, and 24 V for a side that gives a dry contact.
            for (i, (strip, side)) in [(&x2, "machine"), (&x3, "PLC")].into_iter().enumerate() {
                for (k, pot) in ["+24V", "0V"].into_iter().enumerate() {
                    let x = 360.0 + 16.0 * k as f64;
                    let y = 24.0 + 88.0 * i as f64;
                    let feed = s.feed(p, pot, (x, y), false);
                    let t = s.term(p, strip, pot.trim_start_matches('+'), (x, y + 20.0), false);
                    s.wire(p, &format!("{feed}:1"), &format!("{t}:1"), 0.75, &[], None);
                }
                s.text(
                    p,
                    &format!("To the {side}"),
                    (352.0, 58.0 + 88.0 * i as f64),
                );
            }
            for (j, sig) in chunk.iter().enumerate() {
                let n = pi * PER_PAGE + j + 1;
                let x = 30.0 + 55.0 * j as f64;
                // The signal's name under its column, every other one lower so that they clear.
                s.text(p, &sig.name, (x - 8.0, 210.0 + 8.0 * (j % 2) as f64));
                if sig.analog {
                    let (near, far) = if sig.from_machine {
                        (&x2, &x3)
                    } else {
                        (&x3, &x2)
                    };
                    for (dx, pole) in [(0.0, "+"), (16.0, "-")] {
                        // One conductor, so one potential name at both ends.
                        let pa = format!("AN.{}.{n}{pole}", self.key);
                        s.potential(&pa, "signal");
                        let fa = s.feed(p, &pa, (x + dx, 24.0), false);
                        let ta = s.term(p, near, &format!("{n}{pole}"), (x + dx, 44.0), false);
                        let tb = s.term(p, far, &format!("{n}{pole}"), (x + dx, 176.0), false);
                        let fb = s.feed_dir(p, &pa, (x + dx, 196.0), false, true);
                        for (a, b) in [
                            (format!("{fa}:1"), format!("{ta}:1")),
                            (format!("{ta}:2"), format!("{tb}:1")),
                            (format!("{tb}:2"), format!("{fb}:1")),
                        ] {
                            s.wire(p, &a, &b, 0.75, &[], None);
                        }
                    }
                    continue;
                }
                let (src, src_strip, dst, dst_strip) = if sig.from_machine {
                    ("M", &x2, "PLC", &x3)
                } else {
                    ("PLC", &x3, "M", &x2)
                };
                let source = format!("{src}.{}.{n}", self.key);
                s.potential(&source, "signal");
                let feed = s.feed(p, &source, (x, 24.0), false);
                let t = s.term(p, src_strip, &n.to_string(), (x, 44.0), false);
                let tag = s.tag(&format!("K{}", 100 + n));
                let coil = s.sym(p, "iec/coils/relay", (x, 68.0), tag.clone());
                let f0 = s.feed_dir(p, "0V", (x, 88.0), false, true);
                s.wire(p, &format!("{feed}:1"), &format!("{t}:1"), 0.75, &[], None);
                s.wire(p, &format!("{t}:2"), &format!("{coil}:A1"), 0.75, &[], None);
                s.wire(
                    p,
                    &format!("{coil}:A2"),
                    &format!("{f0}:1"),
                    0.75,
                    &[],
                    None,
                );
                // The contact between its two terminals, one above the other.
                let (pa, pb) = (
                    format!("{dst}.{}.{n}a", self.key),
                    format!("{dst}.{}.{n}b", self.key),
                );
                s.potential(&pa, "signal");
                s.potential(&pb, "signal");
                let fa = s.feed(p, &pa, (x, 112.0), false);
                let ta = s.term(p, dst_strip, &format!("{n}a"), (x, 132.0), false);
                let contact = s.sym(p, "iec/contacts/no", (x, 148.0), tag.clone());
                let tb = s.term(p, dst_strip, &format!("{n}b"), (x, 176.0), false);
                let fb = s.feed_dir(p, &pb, (x, 196.0), false, true);
                for (a, b) in [
                    (format!("{fa}:1"), format!("{ta}:1")),
                    (format!("{ta}:2"), format!("{contact}:13")),
                    (format!("{contact}:14"), format!("{tb}:1")),
                    (format!("{tb}:2"), format!("{fb}:1")),
                ] {
                    s.wire(p, &a, &b, 0.75, &[], None);
                }
                s.device(
                    tag,
                    format!(
                        "{}: {}",
                        sig.name,
                        if sig.from_machine {
                            "status to the PLC"
                        } else {
                            "command from the PLC"
                        }
                    ),
                    Part::Article("RELAY-1CO-24VDC".into()),
                );
            }
        }
    }
}

fn articles(s: &mut Draft, incomer: &Incomer, supply_ka: f64) {
    let ambient = ("max_ambient_c", 60.0);
    s.article(
        incomer.article,
        incomer.description,
        incomer.size,
        incomer.loss_w,
        &[
            ambient,
            ("poles", 3.0),
            ("rated_current_a", incomer.rated_a),
        ],
    );
    for (id, description, size, loss) in [
        (
            incomer.cable,
            incomer.cable_description,
            (0.0, 0.0, 0.0),
            0.0,
        ),
        (
            "ESTOP-22MM-2NC",
            "Emergency stop mushroom 22 mm, twist release, 2 NC",
            (40.0, 60.0, 60.0),
            0.0,
        ),
        (
            "RELAY-1CO-24VDC",
            "Interface relay 1 changeover, 24 V DC coil",
            (15.0, 78.0, 70.0),
            0.5,
        ),
        (
            "LAMP-22MM-GN-24V",
            "Pilot light 22 mm, green, LED, 24 V",
            (30.0, 30.0, 40.0),
            0.1,
        ),
        (
            "LAMP-22MM-YE-24V",
            "Pilot light 22 mm, amber, LED, 24 V",
            (30.0, 30.0, 40.0),
            0.1,
        ),
        (
            "GUARD-SWITCH-2NC",
            "Guard door safety switch, 2 NC positively opened (planning article)",
            (40.0, 120.0, 45.0),
            0.0,
        ),
        (
            "RELAY-OSSD-24V",
            "Safety relay for two OSSD inputs, 24 V DC, monitored start (planning article)",
            (22.5, 100.0, 120.0),
            2.0,
        ),
        (
            "LIGHT-CURTAIN-HEAD",
            "Safety light curtain, one head (planning article)",
            (40.0, 900.0, 40.0),
            0.0,
        ),
    ] {
        s.article(id, description, size, loss, &[ambient]);
    }
    let (breaker, description) = super::control_breaker(supply_ka);
    s.article(
        breaker,
        &description,
        (36.0, 90.0, 70.0),
        3.0,
        &[ambient, ("poles", 2.0), ("rated_current_a", 6.0)],
    );
}
