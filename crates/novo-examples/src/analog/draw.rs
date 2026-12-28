//! The drawn cabinet of a set of analog loops: supply and 24 V, the card, every loop with its
//! terminals, cable, screen, isolator and field device. It writes the five spec files of the
//! generic example builder, so every gate that runs on examples runs on a generated project.

use super::{
    AnalogCard, Isolator, Level, LoopResult, LoopSpec, Rtd, SIEMENS_AI_MANUAL, Setup, Signal, Tc,
    Wiring, evaluate, ohm_per_km,
};
use crate::lineup::{LineupError, SpecTexts};

const REASON: &str = "no maker part chosen; planning values only";
/// Most loops one cabinet takes.
const MAX_LOOPS: usize = 32;

/// A set of analog loops in one cabinet.
#[derive(Debug, Clone, PartialEq)]
pub struct AnalogProject {
    pub id: String,
    pub name: String,
    pub plant: String,
    pub short_circuit_ka: f64,
    pub setup: Setup,
    pub loops: Vec<LoopSpec>,
    /// Pages of text drawn before the schematic pages (instrument list, data sheets).
    pub sheets: Vec<TextPage>,
}

/// A page that holds only text.
#[derive(Debug, Clone, PartialEq)]
pub struct TextPage {
    pub title: String,
    /// Where each text starts, in millimetres, and what it says.
    pub texts: Vec<(f64, f64, String)>,
}

impl Default for AnalogProject {
    fn default() -> Self {
        AnalogProject {
            id: "analog-loops".into(),
            name: "Analog loops".into(),
            plant: "=ANA".into(),
            short_circuit_ka: 10.0,
            setup: Setup::default(),
            loops: Vec::new(),
            sheets: Vec::new(),
        }
    }
}

fn q(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The spec text being written.
struct Out {
    plant: String,
    cab: String,
    n: usize,
    drawing: String,
    wiring: String,
    devices: String,
    pages: Vec<String>,
    potentials: Vec<(&'static str, &'static str)>,
    x1: usize,
}

impl Out {
    fn tag(&self, s: &str) -> String {
        format!("{}-{s}", self.cab)
    }

    fn page(&mut self, title: &str) -> String {
        self.pages.push(title.to_owned());
        self.pages.len().to_string()
    }

    fn element(&mut self, kind: &str, page: &str, at: (f64, f64), extra: &str) -> String {
        self.n += 1;
        let id = format!("e{}", self.n);
        self.drawing.push_str(&format!(
            "[[element]]\nkind = {}\npage = {}\nid = {}\n{extra}at = [{:?}, {:?}]\n\n",
            q(kind),
            q(page),
            q(&id),
            at.0,
            at.1
        ));
        id
    }

    fn feed(&mut self, page: &str, pot: &str, at: (f64, f64)) -> String {
        let pe = if pot == "PE" { "pe = true\n" } else { "" };
        let id = self.element("feed", page, at, &format!("potential = {}\n{pe}", q(pot)));
        format!("{id}:1")
    }

    fn feed_down(&mut self, page: &str, pot: &str, at: (f64, f64)) -> String {
        let id = self.element(
            "feed",
            page,
            at,
            &format!("potential = {}\ndown = true\n", q(pot)),
        );
        format!("{id}:1")
    }

    fn sym(&mut self, page: &str, symbol: &str, at: (f64, f64), tag: &str) -> String {
        self.element(
            "symbol",
            page,
            at,
            &format!("symbol = {}\ntag = {}\n", q(symbol), q(tag)),
        )
    }

    /// A terminal of strip X1; `:1` is the cabinet side, `:2` the field side.
    /// An input channel with both of its terminals.
    fn pair(&mut self, page: &str, card: &str, ch: usize, signal: &str, at: (f64, f64)) -> String {
        self.element(
            "channel",
            page,
            at,
            &format!(
                "card = {}\nchannel = {}\nsymbol = \"iec/plc/analog_input_pair\"\nrotation = 0\nsignal = {}\n",
                q(card),
                q(&format!("AI {ch}")),
                q(signal)
            ),
        )
    }

    fn term(&mut self, page: &str, at: (f64, f64), pe: bool) -> String {
        self.x1 += 1;
        let name = self.x1.to_string();
        let strip = self.tag("X1");
        let symbol = if pe { "symbol = \"terminal_pe\"\n" } else { "" };
        self.element(
            "terminal",
            page,
            at,
            &format!("{symbol}strip = {}\nname = {}\n", q(&strip), q(&name)),
        )
    }

    fn channel(
        &mut self,
        page: &str,
        card: &str,
        ch: usize,
        signal: &str,
        at: (f64, f64),
    ) -> String {
        let id = self.element(
            "channel",
            page,
            at,
            &format!(
                "card = {}\nchannel = {}\nsymbol = \"iec/plc/analog_input\"\nrotation = 0\nsignal = {}\n",
                q(card),
                q(&format!("AI {ch}")),
                q(signal)
            ),
        );
        format!("{id}:1")
    }

    fn wire(&mut self, page: &str, a: &str, b: &str, mm2: f64, via: &[(f64, f64)], cable: &str) {
        let mut t = format!(
            "[[wire]]\npage = {}\nfrom = {}\nto = {}\nmm2 = {mm2:?}\n",
            q(page),
            q(a),
            q(b)
        );
        if !via.is_empty() {
            let pts: Vec<String> = via.iter().map(|(x, y)| format!("[{x:?}, {y:?}]")).collect();
            t.push_str(&format!("via = [{}]\n", pts.join(", ")));
        }
        if !cable.is_empty() {
            t.push_str(&format!("cable = {}\n", q(cable)));
        }
        t.push('\n');
        self.wiring.push_str(&t);
    }

    fn article(
        &mut self,
        id: &str,
        description: &str,
        size: (f64, f64, f64),
        loss_w: f64,
        props: &[(&str, f64)],
    ) {
        self.devices.push_str(&format!(
            "[[article]]\nid = {}\ndescription = {}\nsize = [{:?}, {:?}, {:?}]\nloss_w = {loss_w:?}\ngeneric = true\nreason = {}\n\n",
            q(id),
            q(description),
            size.0,
            size.1,
            size.2,
            q(REASON)
        ));
        if !props.is_empty() {
            self.devices.push_str("[article.props]\n");
            for (k, v) in props {
                self.devices.push_str(&format!("{k} = {v:?}\n"));
            }
            self.devices.push('\n');
        }
    }

    fn device(&mut self, tag: &str, description: &str, part: &str) {
        self.devices.push_str(&format!(
            "[[device]]\ntag = {}\ndescription = {}\n{part}\n\n",
            q(tag),
            q(description)
        ));
    }

    fn part(&mut self, tag: &str, description: &str, article: &str) {
        let line = format!("article = {}", q(article));
        self.device(tag, description, &line);
    }

    fn catalog(&mut self, tag: &str, description: &str, maker: &str, order: &str) {
        let line = format!("catalog = [{}, {}]", q(maker), q(order));
        self.device(tag, description, &line);
    }
}

fn isolator_article(l: &LoopSpec, s: &Setup) -> (String, String) {
    let d = s.isolator.data(l.signal);
    let id = if d.source.is_some() {
        "ISOL-PXC-2902014"
    } else {
        "ISOL-PLANNING"
    };
    let kind = match l.signal {
        Signal::Current => "4-20 mA",
        _ => "0-10 V",
    };
    let desc = match d.source {
        Some(url) => format!("Signal isolator {kind}, {} (data sheet {url})", d.name),
        None => format!("Signal isolator {kind}, {} (estimate)", d.name),
    };
    (id.to_owned(), desc)
}

fn transmitter(signal: Signal, w: Wiring) -> (&'static str, &'static str, &'static str) {
    match (signal, w) {
        (Signal::Thermocouple(_), _) => ("iec/sensors/thermocouple", "TC-SENSOR", "thermocouple"),
        (Signal::Rtd(_), Wiring::Two) => (
            "iec/sensors/rtd_2wire",
            "RTD-2WIRE",
            "2-wire resistance thermometer",
        ),
        (Signal::Rtd(_), Wiring::Three) => (
            "iec/sensors/rtd_3wire",
            "RTD-3WIRE",
            "3-wire resistance thermometer",
        ),
        (Signal::Rtd(_), Wiring::Four) => (
            "iec/sensors/rtd_4wire",
            "RTD-4WIRE",
            "4-wire resistance thermometer",
        ),
        (_, Wiring::Two) => ("iec/sensors/transmitter", "TX-2WIRE", "2-wire transmitter"),
        (_, Wiring::Three) => (
            "iec/sensors/transmitter_3wire",
            "TX-3WIRE",
            "3-wire transmitter",
        ),
        (_, Wiring::Four) => (
            "iec/sensors/transmitter_4wire",
            "TX-4WIRE",
            "4-wire transmitter",
        ),
    }
}

/// Card channels a loop takes: a 3 or 4-wire resistance thermometer uses a channel pair.
fn width(l: &LoopSpec) -> usize {
    match (l.signal, l.wiring) {
        (Signal::Rtd(_), Wiring::Three | Wiring::Four) => 2,
        _ => 1,
    }
}

/// (card, first channel) of every loop, a pair starting on an even channel.
pub(super) fn channels(loops: &[LoopSpec], per_card: usize) -> Vec<(usize, usize)> {
    let mut used: Vec<Vec<bool>> = Vec::new();
    loops
        .iter()
        .map(|l| {
            let w = width(l);
            for (c, card) in used.iter_mut().enumerate() {
                if let Some(at) = (0..per_card)
                    .step_by(w)
                    .find(|&at| at + w <= per_card && card[at..at + w].iter().all(|u| !u))
                {
                    card[at..at + w].fill(true);
                    return (c, at);
                }
            }
            let mut card = vec![false; per_card];
            card[..w].fill(true);
            used.push(card);
            (used.len() - 1, 0)
        })
        .collect()
}

impl AnalogProject {
    /// The budget of every loop, or the reason the input cannot be used.
    pub fn check(&self) -> Result<Vec<LoopResult>, LineupError> {
        if self.loops.is_empty() {
            return Err(LineupError("add at least one loop".into()));
        }
        if self.loops.len() > MAX_LOOPS {
            return Err(LineupError(format!(
                "one cabinet takes {MAX_LOOPS} loops; split the plant"
            )));
        }
        let mut twice: Vec<&str> = Vec::new();
        for (i, l) in self.loops.iter().enumerate() {
            if self.loops[..i].iter().any(|o| o.name == l.name) && !twice.contains(&l.name.as_str())
            {
                twice.push(&l.name);
            }
        }
        if !twice.is_empty() {
            return Err(LineupError(format!(
                "each loop needs its own name; used twice or more: {}",
                twice.join(", ")
            )));
        }
        let s = &self.setup;
        if !(12.0..=30.0).contains(&s.supply_v) || !(0.0..=30.0).contains(&s.tolerance_pct) {
            return Err(LineupError(
                "the supply is 12 to 30 V with a tolerance of 0 to 30 %".into(),
            ));
        }
        if !(3.8..=25.0).contains(&s.loop_max_ma) {
            return Err(LineupError(
                "the highest loop current is 3.8 to 25 mA".into(),
            ));
        }
        if s.wire_break_ma != 0.0 && !(0.5..=4.0).contains(&s.wire_break_ma) {
            return Err(LineupError(
                "the wire break limit is 0.5 to 4 mA, or 0 for the card's figure".into(),
            ));
        }
        if ohm_per_km(s.panel_mm2).is_none() {
            return Err(LineupError("no such panel wire cross section".into()));
        }
        let mut results = Vec::new();
        let mut bad = Vec::new();
        for l in &self.loops {
            match evaluate(l, s) {
                Ok(r) => results.push(r),
                Err(e) => bad.push(e.0),
            }
        }
        if bad.is_empty() {
            Ok(results)
        } else {
            Err(LineupError(bad.join("; ")))
        }
    }

    /// The whole budget as text: every loop, then where the figures come from.
    pub fn report(&self) -> Result<String, LineupError> {
        let results = self.check()?;
        let bad = results.iter().filter(|r| r.worst() == Level::Fail).count();
        let warn = results.iter().filter(|r| r.worst() == Level::Warn).count();
        let mut out = format!(
            "Analog loop budget: {} loops, {bad} not OK, {warn} to check\n",
            results.len()
        );
        for r in &results {
            out.push('\n');
            out.push_str(&r.report());
        }
        let s = &self.setup;
        out.push_str(&format!(
            "\nScreens are earthed {}.\n",
            if s.shield_both_ends {
                "at both ends; the two ends need equipotential bonding"
            } else {
                "at the cabinet end only"
            }
        ));
        out.push_str("Planning calculation, not a proof. Sources:\n");
        let mut sources = Vec::new();
        if let Some(url) = s.card.data().source {
            sources.push(format!("  {}: {url}", s.card.data().name));
        }
        if s.card == AnalogCard::SiemensAi8UiHf && s.wire_break_ma == 0.0 {
            sources.push(format!(
                "  {} wire break limit (manual): {SIEMENS_AI_MANUAL}",
                s.card.data().name
            ));
        }
        for l in self.loops.iter().filter(|l| l.isolated) {
            let d = s.isolator.data(l.signal);
            if let Some(url) = d.source {
                let line = format!("  {}: {url}", d.name);
                if !sources.contains(&line) {
                    sources.push(line);
                }
            }
        }
        sources.push("  every other figure (transmitter, supply, planning card and isolator) is an estimate you can change".into());
        out.push_str(&sources.join("\n"));
        Ok(out)
    }

    /// Generates the five spec files.
    pub fn generate(&self) -> Result<SpecTexts, LineupError> {
        self.check()?;
        let s = &self.setup;
        let cab = format!("{}+CAB", self.plant);
        let mut o = Out {
            plant: self.plant.clone(),
            cab,
            n: 0,
            drawing: String::new(),
            wiring: String::new(),
            devices: String::new(),
            pages: Vec::new(),
            potentials: vec![
                ("L1", "line"),
                ("L2", "line"),
                ("L3", "line"),
                ("N", "neutral"),
                ("PE", "protective_earth"),
                ("+24V", "dc_positive"),
                ("0V", "dc_negative"),
                ("+24V.AI", "dc_positive"),
            ],
            x1: 0,
        };
        let card = s.card.data();
        self.articles(&mut o);

        for sheet in &self.sheets {
            let page = o.page(&sheet.title);
            for (x, y, text) in &sheet.texts {
                o.element("text", &page, (*x, *y), &format!("text = {}\n", q(text)));
            }
        }

        // incoming supply and the 24 V power supply
        let page = o.page("Incoming supply and 24 V");
        o.drawing.push_str(&format!(
            "[[block]]\nkind = \"supply\"\npage = {}\nstrip = {}\nmm2 = 10.0\n\n",
            q(&page),
            q(&o.tag("X0"))
        ));
        o.part(&o.tag("Q0"), "Main switch 40 A", "SD-3P-40A");
        o.part(&o.tag("Q10"), "Control supply breaker", "MCB-2P-C6");
        o.catalog(
            &o.tag("G1"),
            "24 V DC power supply",
            "Phoenix Contact",
            "2904601",
        );
        o.devices
            .push_str("[device.text_props]\ncurrent_limited = \"true\"\n\n");
        o.devices.push_str(&format!(
            "[[cable_part]]\ntag = {}\narticle = \"CABLE-5G10\"\n\n",
            q(&format!("{}-W0", o.plant))
        ));

        let page = o.page("24 V for the analog loops");
        let f = o.feed(&page, "+24V", (40.0, 24.0));
        let br = o.sym(&page, "iec/protection/mcb_1p", (40.0, 52.0), &o.tag("Q101"));
        let d = o.feed_down(&page, "+24V.AI", (40.0, 92.0));
        o.wire(&page, &f, &format!("{br}:1"), 1.5, &[], "");
        o.wire(&page, &format!("{br}:2"), &d, 1.5, &[], "");
        o.part(&o.tag("Q101"), "24 V branch: analog loops", "MCB-1P-C2-DC");

        // cards, then their supplies
        let places = channels(&self.loops, card.channels);
        let n_cards = places.iter().map(|p| p.0 + 1).max().unwrap_or(0);
        let cards: Vec<String> = (0..n_cards)
            .map(|i| o.tag(&format!("A{}", i + 2)))
            .collect();
        for (i, tag) in cards.iter().enumerate() {
            o.devices.push_str(&format!(
                "[[card]]\ntag = {}\ndescription = {}\nchannels = \"AI{}\"\norder = {}\npart_description = {}\nloss_w = {:?}\nstation = \"\"\nslot = {}\n\n",
                q(tag),
                q(&format!("Analog input card {}", i + 1)),
                card.channels,
                q(card.order),
                q(&match card.source {
                    Some(url) => format!("Analog input card, {} (data sheet {url})", card.name),
                    None => "Analog input card, 4 channels, current and voltage (estimate)".to_owned(),
                }),
                if card.source.is_some() { 1.9 } else { 2.0 },
                i + 1
            ));
        }
        let page = o.page("Card supplies");
        for (i, tag) in cards.iter().enumerate() {
            let x = 40.0 + 40.0 * i as f64;
            let a = o.feed(&page, "+24V.AI", (x, 24.0));
            let b = o.feed(&page, "0V", (x + 8.0, 24.0));
            let ps = o.sym(&page, "iec/plc/power_supply", (x, 56.0), tag);
            o.wire(&page, &a, &format!("{ps}:L+"), 1.0, &[], "");
            o.wire(&page, &b, &format!("{ps}:M"), 1.0, &[], "");
        }

        let mut cables = String::new();
        let mut isolators = 0;
        for (pi, chunk) in self.loops.chunks(2).enumerate() {
            let page = o.page(&format!(
                "Analog loops {} to {}",
                pi * 2 + 1,
                pi * 2 + chunk.len()
            ));
            for (j, l) in chunk.iter().enumerate() {
                let i = pi * 2 + j;
                let iso = l.isolated.then(|| {
                    isolators += 1;
                    o.tag(&format!("T{isolators}"))
                });
                let at = Column {
                    page: &page,
                    x: 40.0 + 176.0 * j as f64,
                    card: &cards[places[i].0],
                    channel: places[i].1,
                    number: i + 1,
                    iso: iso.as_deref(),
                };
                cables.push_str(&self.loop_column(&mut o, l, &at));
            }
        }
        o.wiring.push_str(&cables);

        let mut example = format!(
            "schema = 1\nid = {}\nname = {}\ndescription = {}\nplant = {}\ncabinet = \"+CAB\"\nsupply_v = 400.0\nshort_circuit_ka = {:?}\ndefault_mm2 = 0.75\n\n",
            q(&self.id),
            q(&self.name),
            q(
                "Analog input loops with their terminals, cables, screens and isolators, a 24 V supply and a sized cabinet. Planning values (estimate) unless a data sheet is named."
            ),
            q(&self.plant),
            self.short_circuit_ka
        );
        for (name, kind) in &o.potentials {
            example.push_str(&format!(
                "[[potential]]\nname = {}\nkind = {}\n\n",
                q(name),
                q(kind)
            ));
        }
        for (i, title) in o.pages.iter().enumerate() {
            example.push_str(&format!(
                "[[page]]\nname = {}\ntitle = {}\nstructure = {}\n\n",
                q(&(i + 1).to_string()),
                q(title),
                q(&o.cab)
            ));
        }
        for (strip, blocks) in [(o.tag("X0"), 5), (o.tag("X1"), o.x1)] {
            example.push_str(&format!(
                "[[strip]]\ntag = {}\nblocks = {blocks}\n\n",
                q(&strip)
            ));
        }
        Ok(SpecTexts {
            example,
            devices: o.devices,
            drawing: o.drawing,
            wiring: o.wiring,
            cabinet: "free_space = 0.25\nduct_allowance = 0.2\nambient_max_c = 35.0\ninside_max_c = 40.0\nfront_clearance_mm = 1000.0\nauto_entries = true\n".into(),
        })
    }

    /// Generates and parses in one step.
    pub fn build_spec(&self) -> Result<crate::spec::Spec, LineupError> {
        self.generate()?
            .parse()
            .map_err(|e| LineupError(format!("generated spec does not parse: {e}")))
    }

    fn articles(&self, o: &mut Out) {
        let limit = [("max_ambient_c", 60.0)];
        let breaker = |a: f64, p: f64| {
            [
                ("max_ambient_c", 60.0),
                ("poles", p),
                ("rated_current_a", a),
            ]
        };
        o.article(
            "SD-3P-40A",
            "Switch-disconnector 3 pole, 40 A, lockable handle",
            (54.0, 90.0, 70.0),
            6.0,
            &breaker(40.0, 3.0),
        );
        o.article(
            "MCB-2P-C6",
            "Miniature circuit breaker 2 pole, C 6 A, 10 kA",
            (36.0, 90.0, 70.0),
            3.0,
            &breaker(6.0, 2.0),
        );
        o.article(
            "MCB-1P-C2-DC",
            "Miniature circuit breaker 1 pole, C 2 A, 24 V DC",
            (18.0, 90.0, 70.0),
            1.0,
            &breaker(2.0, 1.0),
        );
        o.article(
            "CABLE-5G10",
            "Power cable 5G10 mm\u{b2}",
            (0.0, 0.0, 0.0),
            0.0,
            &[],
        );
        let mut seen: Vec<String> = Vec::new();
        for l in &self.loops {
            let (_, id, desc) = transmitter(l.signal, l.wiring);
            if !seen.iter().any(|x| x == id) {
                seen.push(id.to_owned());
                o.article(
                    id,
                    &format!("Field {desc}"),
                    (30.0, 80.0, 60.0),
                    0.0,
                    &limit,
                );
            }
            if l.isolated {
                let (id, desc) = isolator_article(l, &self.setup);
                if !seen.contains(&id) {
                    // Size of the maker isolator from its data sheet; the planning one alike.
                    o.article(&id, &desc, (6.2, 110.5, 120.5), 0.8, &limit);
                    seen.push(id);
                }
            }
        }
    }

    /// One loop, from the 24 V at the top to the field device at the bottom. Returns its cable.
    fn loop_column(&self, o: &mut Out, l: &LoopSpec, c: &Column<'_>) -> String {
        const FIELD_Y: f64 = 128.0;
        const TERM_Y: f64 = 100.0;
        let page = c.page;
        let x = c.x;
        let n = c.number;
        let cable = format!("{}-W{n}", o.plant);
        let field = format!("{}+FLD-B{n}", o.plant);
        if matches!(l.signal, Signal::Rtd(_) | Signal::Thermocouple(_)) {
            return self.temperature_column(o, l, c);
        }
        let (symbol, article, kind) = transmitter(l.signal, l.wiring);
        let pins: &[&str] = match l.wiring {
            Wiring::Two => &["+", "-"],
            Wiring::Three => &["L+", "M", "OUT"],
            Wiring::Four => &["L+", "M", "OUT+", "OUT-"],
        };
        let tx = o.sym(page, symbol, (x, FIELD_Y), &field);
        let t: Vec<String> = (0..pins.len())
            .map(|k| o.term(page, (x + 8.0 * k as f64, TERM_Y), false))
            .collect();
        for (term, pin) in t.iter().zip(pins) {
            o.wire(
                page,
                &format!("{term}:2"),
                &format!("{tx}:{pin}"),
                l.mm2,
                &[],
                &cable,
            );
        }
        o.part(&field, &format!("{} ({kind})", l.name), article);

        // The terminals that carry the signal into the cabinet, and the ones that carry 24 V.
        let (out, ret) = match l.wiring {
            Wiring::Two => (1, None),
            Wiring::Three => (2, None),
            Wiring::Four => (2, Some(3)),
        };
        // Which terminal the card or the isolator input takes.
        let signal_term = format!("{}:1", t[out]);
        let chan_x = x + 80.0;
        let supply_from = |o: &mut Out, k: usize, pot: &str| {
            let at = (x + 8.0 * k as f64, 24.0);
            let f = o.feed(page, pot, at);
            o.wire(page, &f, &format!("{}:1", t[k]), 0.75, &[], "");
        };
        match l.wiring {
            // 2-wire with an isolator is powered by the isolator itself.
            Wiring::Two => {
                if c.iso.is_none() {
                    supply_from(o, 0, "+24V.AI");
                }
            }
            Wiring::Three | Wiring::Four => {
                supply_from(o, 0, "+24V.AI");
                supply_from(o, 1, "0V");
            }
        }
        if let Some(tag) = c.iso {
            // The isolator sits above the terminals it reads.
            let ix = match l.wiring {
                Wiring::Two => x,
                _ => x + 16.0,
            };
            let iso = o.sym(page, "iec/supplies/signal_isolator", (ix, 48.0), tag);
            let (_, desc) = isolator_article(l, &self.setup);
            let (art, _) = isolator_article(l, &self.setup);
            o.part(tag, &desc, &art);
            match l.wiring {
                Wiring::Two => {
                    o.wire(
                        page,
                        &format!("{iso}:IN+"),
                        &format!("{}:1", t[0]),
                        0.75,
                        &[],
                        "",
                    );
                    o.wire(page, &format!("{iso}:IN-"), &signal_term, 0.75, &[], "");
                }
                Wiring::Three | Wiring::Four => {
                    o.wire(page, &format!("{iso}:IN+"), &signal_term, 0.75, &[], "");
                    let low = match ret {
                        Some(k) => format!("{}:1", t[k]),
                        None => o.feed_down(page, "0V", (ix + 8.0, 88.0)),
                    };
                    o.wire(page, &format!("{iso}:IN-"), &low, 0.75, &[], "");
                }
            }
            for (pin, pot, dx) in [("L+", "+24V.AI", 16.0), ("M", "0V", 24.0)] {
                let f = o.feed(page, pot, (ix + dx, 24.0));
                o.wire(page, &f, &format!("{iso}:{pin}"), 0.75, &[], "");
            }
            let z = o.feed(page, "0V", (ix + 8.0, 36.0));
            o.wire(page, &z, &format!("{iso}:OUT-"), 0.75, &[], "");
            let ch = o.channel(page, c.card, c.channel, &l.name, (chan_x, 56.0));
            o.wire(
                page,
                &format!("{iso}:OUT+"),
                &ch,
                0.75,
                &[(ix, 16.0), (chan_x, 16.0)],
                "",
            );
        } else {
            let ch = o.channel(page, c.card, c.channel, &l.name, (chan_x, 56.0));
            let sx = x + 8.0 * out as f64;
            o.wire(
                page,
                &signal_term,
                &ch,
                0.75,
                &[(sx, 44.0), (chan_x, 44.0)],
                "",
            );
            if let Some(k) = ret {
                let z = o.feed(page, "0V", (x + 8.0 * k as f64, 72.0));
                o.wire(page, &z, &format!("{}:1", t[k]), 0.75, &[], "");
            }
        }

        self.screen(o, c, &field, &cable);

        let cores: Vec<&str> = match l.wiring {
            Wiring::Two => vec!["BN", "WH"],
            Wiring::Three => vec!["BN", "BU", "BK"],
            Wiring::Four => vec!["BN", "WH", "BU", "BK"],
        };
        debug_assert_eq!(cores.len(), l.wiring.cores());
        cable_block(l, &cable, cores)
    }

    /// A resistance thermometer or thermocouple: its leads run through terminals straight to the
    /// card channel (a pair for a 3 or 4-wire thermometer).
    fn temperature_column(&self, o: &mut Out, l: &LoopSpec, c: &Column<'_>) -> String {
        const FIELD_Y: f64 = 128.0;
        const TERM_Y: f64 = 100.0;
        let page = c.page;
        let x = c.x;
        let cable = format!("{}-W{}", o.plant, c.number);
        let field = format!("{}+FLD-B{}", o.plant, c.number);
        let (symbol, article, kind) = transmitter(l.signal, l.wiring);
        let pins: &[&str] = match (l.signal, l.wiring) {
            (Signal::Thermocouple(_), _) => &["+", "-"],
            (_, Wiring::Two) => &["1", "2"],
            (_, Wiring::Three) => &["1", "2", "3"],
            (_, Wiring::Four) => &["1", "2", "3", "4"],
        };
        let sensor = o.sym(page, symbol, (x, FIELD_Y), &field);
        let t: Vec<String> = (0..pins.len())
            .map(|k| o.term(page, (x + 8.0 * k as f64, TERM_Y), false))
            .collect();
        for (term, pin) in t.iter().zip(pins) {
            o.wire(
                page,
                &format!("{term}:2"),
                &format!("{sensor}:{pin}"),
                l.mm2,
                &[],
                &cable,
            );
        }
        let element = match l.signal {
            Signal::Rtd(Rtd::Pt100) => "Pt100",
            Signal::Rtd(Rtd::Pt1000) => "Pt1000",
            Signal::Thermocouple(Tc::J) => "type J",
            Signal::Thermocouple(Tc::K) => "type K",
            Signal::Thermocouple(Tc::N) => "type N",
            _ => "type T",
        };
        o.part(&field, &format!("{} ({element} {kind})", l.name), article);

        // Each channel takes two leads; the second channel of a pair takes the rest. A channel
        // that takes one lead is drawn with one terminal, so no pin is left open.
        for (p, leads) in (0..pins.len()).collect::<Vec<_>>().chunks(2).enumerate() {
            let cx = x + 88.0 + 24.0 * p as f64;
            let signal = match p {
                0 => l.name.clone(),
                _ => format!("{}, second channel", l.name),
            };
            let ch = if leads.len() == 2 {
                let ch = o.pair(page, c.card, c.channel + p, &signal, (cx, 56.0));
                [format!("{ch}:1"), format!("{ch}:2")]
            } else {
                let ch = o.channel(page, c.card, c.channel + p, &signal, (cx, 56.0));
                [ch.clone(), ch]
            };
            for (n, &k) in leads.iter().enumerate() {
                let sx = x + 8.0 * k as f64;
                let y = 24.0 + 8.0 * k as f64;
                let px = cx + 8.0 * n as f64;
                o.wire(
                    page,
                    &format!("{}:1", t[k]),
                    &ch[n],
                    l.mm2,
                    &[(sx, y), (px, y)],
                    "",
                );
            }
        }
        self.screen(o, c, &field, &cable);
        let cores: Vec<&str> = match (l.signal, l.wiring) {
            (Signal::Thermocouple(_), _) => vec!["TC+", "TC-"],
            (_, Wiring::Two) => vec!["BN", "WH"],
            (_, Wiring::Three) => vec!["BN", "BU", "BK"],
            (_, Wiring::Four) => vec!["BN", "WH", "BU", "BK"],
        };
        cable_block(l, &cable, cores)
    }

    /// The screen: earthed in the cabinet, and at the field end when asked.
    fn screen(&self, o: &mut Out, c: &Column<'_>, field: &str, cable: &str) {
        const FIELD_Y: f64 = 128.0;
        const TERM_Y: f64 = 100.0;
        let page = c.page;
        let x = c.x;
        let sh_x = x + 64.0;
        let sh = o.term(page, (sh_x, TERM_Y), true);
        let earth = o.feed(page, "PE", (sh_x, 72.0));
        o.wire(page, &earth, &format!("{sh}:1"), 0.75, &[], "");
        let far = if self.setup.shield_both_ends {
            o.feed_down(page, "PE", (sh_x, FIELD_Y + 16.0))
        } else {
            // The screen is cut back and insulated at the field end.
            let end = o.sym(
                page,
                "iec/connectivity/wire_end_insulated",
                (sh_x, FIELD_Y),
                field,
            );
            format!("{end}:1")
        };
        o.wire(page, &format!("{sh}:2"), &far, 0.75, &[], cable);
    }
}

/// The cable of one loop, its cores then the screen.
fn cable_block(l: &LoopSpec, cable: &str, mut cores: Vec<&str>) -> String {
    cores.push("SH");
    let cores: Vec<String> = cores.into_iter().map(q).collect();
    format!(
        "[[cable]]\ntag = {}\ncores = [{}]\nmm2 = {:?}\nlength_m = {:?}\ndescription = {}\nshields = [\"SH\"]\n\n",
        q(cable),
        cores.join(", "),
        l.mm2,
        l.length_m,
        q(&format!("{} signal cable, screened", l.name))
    )
}

/// Where one loop is drawn.
struct Column<'a> {
    page: &'a str,
    x: f64,
    card: &'a str,
    channel: usize,
    number: usize,
    iso: Option<&'a str>,
}

impl Isolator {
    /// The word the wizard uses.
    pub fn from_word(word: &str) -> Option<Isolator> {
        match word {
            "generic" => Some(Isolator::Generic),
            "phoenix_rpss" => Some(Isolator::PhoenixRpss),
            _ => None,
        }
    }
}

impl LoopSpec {
    /// A loop from the words of a wizard row: signal `ma`, `v`, `pt100`, `pt1000`, `tc_j`, `tc_k`,
    /// `tc_n` or `tc_t`, wiring `2`, `3` or `4`.
    pub fn words(signal: &str, wiring: &str) -> Option<(Signal, Wiring)> {
        let signal = match signal {
            "ma" => Signal::Current,
            "v" => Signal::Voltage,
            "pt100" => Signal::Rtd(Rtd::Pt100),
            "pt1000" => Signal::Rtd(Rtd::Pt1000),
            "tc_j" => Signal::Thermocouple(Tc::J),
            "tc_k" => Signal::Thermocouple(Tc::K),
            "tc_n" => Signal::Thermocouple(Tc::N),
            "tc_t" => Signal::Thermocouple(Tc::T),
            _ => return None,
        };
        let wiring = match wiring {
            "2" => Wiring::Two,
            "3" => Wiring::Three,
            "4" => Wiring::Four,
            _ => return None,
        };
        Some((signal, wiring))
    }
}

impl AnalogCard {
    /// The word the wizard uses.
    pub fn from_word(word: &str) -> Option<AnalogCard> {
        match word {
            "generic" => Some(AnalogCard::Generic),
            "siemens_ai8_hf" => Some(AnalogCard::SiemensAi8UiHf),
            "siemens_ai8_rtd_tc" => Some(AnalogCard::SiemensAi8RtdTc),
            _ => None,
        }
    }
}
