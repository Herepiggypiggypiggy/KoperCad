//! Draws a board [`Plan`](super::Plan) as the five spec files.
//!
//! One supply sheet (main switch, the selective RCD of a TT supply, the group RCDs) and then the
//! circuit sheets: one column per circuit, from its potential down through breaker, terminals and
//! cable to the load in the field. Everything is straight wires on a 4 mm grid. The potentials
//! after the main switch (`L.0`) and after each group RCD (`L.1`, `L.2`, ...) are defined by the
//! wire that leaves the device, so a circuit sheet needs no wire across sheets.

use std::collections::BTreeMap;

use super::{BoardError, Circuit, Earthing, Phases, Plan, internal_mm2};
use crate::spec::{
    ArticleSpec, CabinetFile, CablePartSpec, CableSpec, DeviceSpec, DevicesFile, DrawingFile,
    Element, ExampleFile, PageSpec, PotentialKind, PotentialSpec, Spec, StripSpec, WireSpec,
    WiringFile,
};

const PAGE_RIGHT: f64 = 392.0;
const X0: f64 = 44.0;
const FEED_Y: f64 = 28.0;
const DEVICE_Y: f64 = 52.0;

struct Sheet {
    plan_plant: String,
    cab: String,
    pot_kinds: Vec<(String, PotentialKind)>,
    pages: Vec<PageSpec>,
    strips: BTreeMap<String, usize>,
    elements: Vec<Element>,
    wires: Vec<WireSpec>,
    cables: Vec<CableSpec>,
    cable_parts: Vec<CablePartSpec>,
    articles: BTreeMap<String, ArticleSpec>,
    devices: Vec<DeviceSpec>,
    n: usize,
    /// Pages already in the project: the first page of this sheet is numbered after them.
    page_base: usize,
    /// Write each single-phase circuit's phase on its breaker (`circuit_phase`): done for added
    /// circuits, whose phase a fresh plan of all rows cannot reproduce.
    record_phase: bool,
}

fn q(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

impl Sheet {
    fn id(&mut self, p: char) -> String {
        self.n += 1;
        format!("{p}{}", self.n)
    }
    fn tag(&self, s: &str) -> String {
        format!("{}{}-{s}", self.plan_plant, self.cab)
    }
    fn potential(&mut self, name: &str, kind: PotentialKind) {
        if self.pot_kinds.iter().all(|(n, _)| n != name) {
            self.pot_kinds.push((name.to_owned(), kind));
        }
    }
    fn feed(&mut self, page: &str, pot: &str, at: (f64, f64), pe: bool) -> String {
        let id = self.id('f');
        self.elements.push(Element::Feed {
            page: page.into(),
            id: id.clone(),
            potential: pot.into(),
            at: [q(at.0), q(at.1)],
            down: false,
            pe,
        });
        id
    }
    fn sym(&mut self, page: &str, symbol: &str, at: (f64, f64), tag: String) -> String {
        let id = self.id('s');
        self.elements.push(Element::Symbol {
            page: page.into(),
            id: id.clone(),
            symbol: symbol.into(),
            at: [q(at.0), q(at.1)],
            tag,
            pins: Vec::new(),
            channel: String::new(),
            signal: String::new(),
            optional_pins: Vec::new(),
            pass: Vec::new(),
        });
        id
    }
    fn term(&mut self, page: &str, strip: &str, name: &str, at: (f64, f64), pe: bool) -> String {
        let id = self.id('t');
        *self.strips.entry(strip.to_owned()).or_insert(0) += 1;
        self.elements.push(Element::Terminal {
            page: page.into(),
            id: id.clone(),
            strip: strip.into(),
            name: name.into(),
            symbol: if pe { "terminal_pe" } else { "terminal" }.into(),
            at: [q(at.0), q(at.1)],
            part: None,
        });
        id
    }
    fn junction(&mut self, page: &str, at: (f64, f64)) -> String {
        let id = self.id('j');
        self.elements.push(Element::Junction {
            page: page.into(),
            id: id.clone(),
            at: [q(at.0), q(at.1)],
        });
        id
    }
    fn text(&mut self, page: &str, text: String, at: (f64, f64)) {
        let id = self.id('x');
        self.elements.push(Element::Text {
            page: page.into(),
            id,
            text,
            at: [q(at.0), q(at.1)],
            properties: BTreeMap::new(),
        });
    }
    #[allow(clippy::too_many_arguments)]
    fn wire(
        &mut self,
        page: &str,
        from: &str,
        to: &str,
        mm2: f64,
        cable: Option<&str>,
        potential: Option<&str>,
    ) {
        self.wires.push(WireSpec {
            page: page.into(),
            from: from.into(),
            to: to.into(),
            mm2: Some(mm2),
            via: Vec::new(),
            cable: cable.map(str::to_owned),
            potential: potential.map(str::to_owned),
        });
    }
    fn page(&mut self, title: &str) -> String {
        let name = (self.page_base + self.pages.len() + 1).to_string();
        self.pages.push(PageSpec {
            properties: Default::default(),
            name: name.clone(),
            title: title.into(),
            structure: format!("{}{}", self.plan_plant, self.cab),
        });
        name
    }
    #[allow(clippy::too_many_arguments)]
    fn article(
        &mut self,
        id: &str,
        description: &str,
        size: [f64; 3],
        loss_w: f64,
        props: &[(&str, f64)],
    ) {
        self.articles
            .entry(id.to_owned())
            .or_insert_with(|| ArticleSpec {
                id: id.into(),
                description: description.into(),
                size,
                loss_w,
                props: props.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect(),
                text_props: BTreeMap::new(),
                generic: true,
                reason: "planning article of the Building kit, no maker part chosen; no let-through energy is stated: take it from the data sheet of the breaker you choose".into(),
            });
    }
    fn device(
        &mut self,
        tag: String,
        description: String,
        article: &str,
        props: &[(&str, f64)],
        text: &[(&str, &str)],
    ) {
        self.devices.push(DeviceSpec {
            tag,
            description,
            props: props.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect(),
            text_props: text
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
            flag_props: BTreeMap::new(),
            article: Some(article.to_owned()),
            catalog: None,
            plc: None,
            connector: false,
        });
    }
}

fn kind_of(name: &str) -> PotentialKind {
    match name.split('.').next().unwrap_or(name) {
        "N" => PotentialKind::Neutral,
        "PE" => PotentialKind::ProtectiveEarth,
        _ => PotentialKind::Line,
    }
}

/// The potential name of phase conductor `p` (1-based) at stage `k` (0: after the main switch).
fn lname(phases: Phases, p: usize, k: usize) -> String {
    match phases {
        Phases::One => format!("L.{k}"),
        Phases::Three => format!("L{p}.{k}"),
    }
}

fn pot_pair(phases: Phases, k: usize) -> Vec<String> {
    let mut v: Vec<String> = (1..=phases.count()).map(|p| lname(phases, p, k)).collect();
    v.push(format!("N.{k}"));
    v
}

fn supply_names(phases: Phases) -> Vec<String> {
    match phases {
        Phases::One => vec!["L".into(), "N".into()],
        Phases::Three => vec!["L1".into(), "L2".into(), "L3".into(), "N".into()],
    }
}

/// The wire inside the board for `rated_a`, or a refusal when the table has no row that carries it.
fn internal_wire(rated_a: f64) -> Result<f64, BoardError> {
    internal_mm2(rated_a).ok_or_else(|| {
        BoardError(format!(
            "no wire in the cabinet table carries {rated_a:.0} A (the table ends at 70 mm2); choose a smaller main fuse or split the board"
        ))
    })
}

/// Draws the plan as a [`Spec`].
pub fn spec(plan: &Plan) -> Result<Spec, BoardError> {
    let inp = &plan.input;
    let ph = inp.phases;
    let np = ph.count();
    let mut s = Sheet {
        plan_plant: inp.plant.clone(),
        cab: "+CAB".into(),
        pot_kinds: Vec::new(),
        pages: Vec::new(),
        strips: BTreeMap::new(),
        elements: Vec::new(),
        wires: Vec::new(),
        cables: Vec::new(),
        cable_parts: Vec::new(),
        articles: BTreeMap::new(),
        devices: Vec::new(),
        n: 0,
        page_base: 0,
        record_phase: false,
    };
    let strip = format!("{}{}-X1", inp.plant, s.cab);
    let strip3 = format!("{}{}-X2", inp.plant, s.cab);
    for n in supply_names(ph) {
        let k = kind_of(&n);
        s.potential(&n, k);
    }
    s.potential("PE", PotentialKind::ProtectiveEarth);

    // Supply sheet.
    let p1 = s.page("Supply, main switch and residual current devices");
    let main_mm2 = internal_wire(plan.main_switch_a)?;
    let w = if ph == Phases::One { 40.0 } else { 56.0 };
    let (sw_sym, sw_poles) = if ph == Phases::One {
        ("iec/switches/switch_disconnector_2p", 2)
    } else {
        ("iec/switches/switch_disconnector_4p", 4)
    };
    let mut x = X0;
    // Main switch.
    let feeds: Vec<String> = supply_names(ph)
        .iter()
        .enumerate()
        .map(|(i, n)| s.feed(&p1, n, (x + 8.0 * i as f64, FEED_Y), false))
        .collect();
    let q1 = s.sym(&p1, sw_sym, (x, DEVICE_Y), s.tag("Q1"));
    for (i, f) in feeds.iter().enumerate() {
        s.wire(
            &p1,
            &format!("{f}:1"),
            &format!("{q1}:{}", 2 * i + 1),
            main_mm2,
            None,
            None,
        );
    }
    let sw_article = format!("SWD-{sw_poles}P-{:.0}A", plan.main_switch_a);
    s.article(
        &sw_article,
        &format!(
            "Switch-disconnector {sw_poles} pole, {:.0} A",
            plan.main_switch_a
        ),
        [18.0 * sw_poles as f64, 90.0, 70.0],
        0.5 * sw_poles as f64,
        &[
            ("rated_current_a", plan.main_switch_a),
            ("poles", sw_poles as f64),
        ],
    );
    s.device(s.tag("Q1"), "Main switch".into(), &sw_article, &[], &[]);
    // Outputs of the main switch (and the TT main RCD) define the potentials after it.
    let mut out_y = DEVICE_Y + 16.0;
    let mut out_pins: Vec<String> = (0..=np).map(|i| format!("{q1}:{}", 2 * i + 2)).collect();
    let mut rcd_out_mm2 = main_mm2;
    if plan.main_rcd {
        let rcd_a = [25.0, 40.0, 63.0, 80.0, 100.0, 125.0]
            .into_iter()
            .find(|&a| a >= inp.main_a)
            .ok_or_else(|| {
                BoardError(format!(
                    "no main residual current device is large enough for a {:.0} A main fuse (the list ends at 125 A)",
                    inp.main_a
                ))
            })?;
        let rcd_mm2 = internal_wire(rcd_a)?;
        let r = s.sym(
            &p1,
            if ph == Phases::One {
                "iec/protection/rcd_2p"
            } else {
                "iec/protection/rcd_4p"
            },
            (x, DEVICE_Y + 40.0),
            s.tag("F100"),
        );
        let mut pins = rcd_in(ph);
        for (o, i) in out_pins.iter().zip(pins.drain(..)) {
            s.wire(&p1, o, &format!("{r}:{i}"), rcd_mm2, None, None);
        }
        out_y = DEVICE_Y + 40.0 + 24.0;
        out_pins = rcd_out(ph)
            .into_iter()
            .map(|p| format!("{r}:{p}"))
            .collect();
        let poles = if ph == Phases::One { 2 } else { 4 };
        let a = format!("RCD-{poles}P-{rcd_a:.0}A-100MA-S");
        let a = a.as_str();
        s.article(
            a,
            &format!("Residual current device {poles} pole, {rcd_a:.0} A, 100 mA, selective"),
            [if ph == Phases::One { 36.0 } else { 72.0 }, 90.0, 70.0],
            2.0,
            &[("rated_current_a", rcd_a)],
        );
        s.device(
            s.tag("F100"),
            "Main residual current device, selective (TT)".into(),
            a,
            &[("rcd_ma", 100.0)],
            &[("rcd_type", "A"), ("rcd_selective", "yes")],
        );
        rcd_out_mm2 = rcd_mm2;
    }
    // A junction under every output carries the potential after the main device.
    let after = pot_pair(ph, 0);
    for (i, (pin, pname)) in out_pins.iter().zip(after.iter()).enumerate() {
        let j = s.junction(&p1, (x + 8.0 * i as f64, out_y + 16.0));
        s.wire(&p1, pin, &j, rcd_out_mm2, None, Some(pname));
        s.potential(pname, kind_of(pname));
    }
    x += w;
    // Group RCDs.
    let mut page = p1.clone();
    for g in &plan.groups {
        if x + w > PAGE_RIGHT {
            page = s.page("Residual current devices (continued)");
            x = X0;
        }
        let r = s.sym(
            &page,
            if ph == Phases::One {
                "iec/protection/rcd_2p"
            } else {
                "iec/protection/rcd_4p"
            },
            (x, DEVICE_Y),
            s.tag(&format!("F{}", 100 + g.n)),
        );
        let gm = internal_wire(g.in_a)?;
        let top = pot_pair(ph, 0);
        for (i, (name, pin)) in top.iter().zip(rcd_in(ph)).enumerate() {
            let f = s.feed(&page, name, (x + 8.0 * i as f64, FEED_Y), false);
            s.wire(
                &page,
                &format!("{f}:1"),
                &format!("{r}:{pin}"),
                gm,
                None,
                None,
            );
        }
        let down = pot_pair(ph, g.n);
        for (i, (name, pin)) in down.iter().zip(rcd_out(ph)).enumerate() {
            let j = s.junction(&page, (x + 8.0 * i as f64, DEVICE_Y + 40.0));
            s.wire(&page, &format!("{r}:{pin}"), &j, gm, None, Some(name));
            s.potential(name, kind_of(name));
        }
        let a = format!(
            "RCD-{}P-{:.0}A-30MA-{}",
            if ph == Phases::One { 2 } else { 4 },
            g.in_a,
            g.rcd.kind
        );
        s.article(
            &a,
            &format!(
                "Residual current device {} pole, {:.0} A, 30 mA, type {}",
                if ph == Phases::One { 2 } else { 4 },
                g.in_a,
                g.rcd.kind
            ),
            [if ph == Phases::One { 36.0 } else { 72.0 }, 90.0, 70.0],
            2.0,
            &[("rated_current_a", g.in_a)],
        );
        let names: Vec<&str> = g
            .circuits
            .iter()
            .map(|&i| plan.circuits[i].name.as_str())
            .collect();
        // The cabinet layout keeps a residual current device and the breakers it feeds together.
        let group_key = format!("F{}", 100 + g.n);
        s.device(
            s.tag(&format!("F{}", 100 + g.n)),
            format!("Group {} RCD: {}", g.n, names.join(", ")),
            &a,
            &[("rcd_ma", g.rcd.ma)],
            &[("rcd_type", g.rcd.kind), ("layout.group", &group_key)],
        );
        x += w;
    }

    // Circuit sheets.
    let mut page = String::new();
    let mut x = X0;
    let mut first_page = true;
    for c in &plan.circuits {
        let width = if c.three_phase { 56.0 } else { 40.0 };
        if page.is_empty() || x + width > PAGE_RIGHT {
            page = s.page(if first_page {
                "Circuits"
            } else {
                "Circuits (continued)"
            });
            first_page = false;
            x = X0;
        }
        draw_circuit(
            &mut s,
            plan,
            c,
            &page,
            x,
            if c.three_phase { &strip3 } else { &strip },
        )?;
        x += width;
    }
    for p in &s.pages {
        let _ = p;
    }
    let n_pages = s.pages.len();
    let _ = n_pages;
    if plan.spare_ways > 0 {
        let last = s.pages.last().map(|p| p.name.clone()).unwrap_or(p1.clone());
        s.text(
            &last,
            format!(
                "{} spare way(s) kept free in the enclosure",
                plan.spare_ways
            ),
            (X0, 276.0),
        );
    }

    let supply_v = if ph == Phases::One { 230.0 } else { 400.0 };
    let description = format!(
        "{} distribution board: {} supply, {} circuits, {} residual current device group(s), planned from your room list ({} policy). \
Ratings, cable sizes and voltage drops are planning values (estimate): the ampacity tables and the device standards are not held; the 30 mA rules, IB <= In <= IZ and the 5 % voltage drop limit follow our own-words readings of NEN 1010:2020+C1:2024. \
Illustration only, not a verified design.",
        if ph == Phases::One {
            "Single-phase"
        } else {
            "Three-phase"
        },
        inp.earthing.label(),
        plan.circuits.len(),
        plan.groups.len(),
        inp.rcd_policy.key()
    );
    let free = (inp.spare_share.max(0.2) * 100.0).round() / 100.0;
    let example = ExampleFile {
        schema: 1,
        id: inp.id.clone(),
        name: inp.name.clone(),
        description,
        plant: inp.plant.clone(),
        cabinet: s.cab.clone(),
        supply_v,
        short_circuit_ka: inp.short_circuit_ka,
        default_mm2: Some(2.5),
        potentials: s
            .pot_kinds
            .iter()
            .map(|(name, kind)| PotentialSpec {
                name: name.clone(),
                kind: *kind,
            })
            .collect(),
        pages: s.pages.clone(),
        strips: s
            .strips
            .iter()
            .map(|(tag, blocks)| StripSpec {
                tag: tag.clone(),
                blocks: *blocks,
                direct: false,
                conductor_mm2: None,
            })
            .collect(),
        safety_functions: Vec::new(),
        properties: {
            // What the project check compares: the estimated demand of the busiest phase against the
            // main fuse, both in A, and the same figures for the incoming-supply check. The switch's
            // own short-circuit rating is not stated (see below); the 6 kA of the breakers behind it
            // is our planning figure, not a data sheet value, and is kept under its own key.
            let mut p: BTreeMap<String, novo_core::Value> = BTreeMap::new();
            let demand = novo_core::Value::Float((plan.demand_a * 10.0).round() / 10.0);
            p.insert("board.demand_a".into(), demand.clone());
            p.insert("board.main_a".into(), novo_core::Value::Float(inp.main_a));
            // The answers the kit's tools read later (Board check, Add a circuit, Charging
            // points), so a board that was built from a file and not from the wizard has them too
            // (PW-B-247).
            for (k, v) in super::check::BoardConfig::of(plan).to_pairs() {
                p.insert(format!("board.config.{k}"), novo_core::Value::Text(v));
            }
            for (k, v) in super::kept::to_pairs(&plan.input, &plan.rows) {
                p.insert(format!("board.{k}"), novo_core::Value::Text(v));
            }
            p.insert(
                "incoming.rated_a".into(),
                novo_core::Value::Float(inp.main_a),
            );
            p.insert("incoming.demand_a".into(), demand);
            // The incoming switch is a switch-disconnector: its article states no short-circuit
            // withstand (Icw) and no conditional rating with a named fuse or breaker, so no
            // `incoming.rating_ka` is kept and the check says "not stated" (RR-4329-1). The 6 kA
            // is what the breakers behind it break, and is kept apart from the switch.
            p.insert(
                "board.breaker_rating_ka".into(),
                novo_core::Value::Float(super::PLANNING_ICU_KA),
            );
            p.insert(
                "incoming.rating_basis".into(),
                novo_core::Value::Text(
                    "the main switch article states no short-circuit withstand or conditional rating; the breakers behind it are planned at 6 kA (planning value)".into(),
                ),
            );
            p.insert(
                "incoming.device".into(),
                novo_core::Value::Text("Q1".into()),
            );
            // What the earth-fault calculations of the program read (docs/design/earth-fault.md).
            // Ze and RA are planning values until the user measures them.
            p.insert("plant.earthing".into(), inp.earthing.label().into());
            p.insert("supply.ze_ohm".into(), novo_core::Value::Float(inp.ze_ohm));
            if inp.earthing == Earthing::Tt {
                p.insert(
                    "plant.earth_electrode_ohm".into(),
                    novo_core::Value::Float(inp.electrode_ohm),
                );
            }
            p.insert(
                "building.function".into(),
                if inp.dwelling { "dwelling" } else { "other" }.into(),
            );
            p
        },
        reports: true,
        split_fanouts: true,
        route_detours: false,
        addon_blocks: Vec::new(),
    };
    let _ = Earthing::Tt;
    let cabinet = CabinetFile {
        free_space: free,
        duct_allowance: 0.2,
        ambient_max_c: 30.0,
        inside_max_c: 40.0,
        front_clearance_mm: 800.0,
        note: String::new(),
        auto_entries: false,
        entries: entries(&s.cables),
        size: String::new(),
        allow_small: false,
        ducted_only: false,
        sections: Vec::new(),
    };
    Ok(Spec {
        example,
        devices: DevicesFile {
            articles: s.articles.into_values().collect(),
            devices: s.devices,
            cable_parts: s.cable_parts,
            cards: Vec::new(),
        },
        drawing: DrawingFile {
            elements: s.elements,
            rungs: Vec::new(),
            blocks: Vec::new(),
        },
        wiring: WiringFile {
            wires: s.wires,
            cables: s.cables,
        },
        cabinet,
    })
}

fn rcd_in(ph: Phases) -> Vec<&'static str> {
    match ph {
        Phases::One => vec!["1", "N"],
        Phases::Three => vec!["1", "3", "5", "N"],
    }
}

fn rcd_out(ph: Phases) -> Vec<&'static str> {
    match ph {
        Phases::One => vec!["2", "N'"],
        Phases::Three => vec!["2", "4", "6", "N'"],
    }
}

fn draw_circuit(
    s: &mut Sheet,
    plan: &Plan,
    c: &Circuit,
    page: &str,
    x: f64,
    strip: &str,
) -> Result<(), BoardError> {
    let ph = plan.input.phases;
    let stage = match c.group {
        Some(g) => plan.groups[g].n,
        None => 0,
    };
    let own = c.own_rcd.is_some();
    // Device symbol, article and pins.
    let (symbol, h, poles, pins_up, pins_down): (&str, f64, usize, Vec<&str>, Vec<&str>) =
        match (c.three_phase, own) {
            (false, false) => (
                "iec/protection/mcb_1p_n",
                16.0,
                2,
                vec!["1", "N"],
                vec!["2", "N'"],
            ),
            (false, true) => (
                "iec/protection/rcbo_2p",
                24.0,
                2,
                vec!["1", "N"],
                vec!["2", "N'"],
            ),
            (true, false) => (
                "iec/protection/mcb_3p_n",
                16.0,
                4,
                vec!["1", "3", "5", "N"],
                vec!["2", "4", "6", "N'"],
            ),
            (true, true) => (
                "iec/protection/rcbo_4p",
                24.0,
                4,
                vec!["1", "3", "5", "N"],
                vec!["2", "4", "6", "N'"],
            ),
        };
    let wm = internal_wire(c.in_a)?;
    let tag = s.tag(&format!("F{}", c.n));
    let dev = s.sym(page, symbol, (x, DEVICE_Y), tag.clone());
    // Potential names this circuit hangs from.
    let tops: Vec<String> = if c.three_phase {
        let mut v: Vec<String> = (1..=3).map(|p| lname(ph, p, stage)).collect();
        v.push(format!("N.{stage}"));
        v
    } else {
        vec![lname(ph, c.phase, stage), format!("N.{stage}")]
    };
    for (i, (name, pin)) in tops.iter().zip(&pins_up).enumerate() {
        let f = s.feed(page, name, (x + 8.0 * i as f64, FEED_Y), false);
        s.wire(
            page,
            &format!("{f}:1"),
            &format!("{dev}:{pin}"),
            wm,
            None,
            None,
        );
    }
    // The room or load the way feeds, so the page can be read without the device list.
    // Two rows, so the names of neighbouring columns (40 mm apart) do not touch, and clear of the
    // frame line at 10.
    let row = if c.n % 2 == 1 { 17.0 } else { 23.0 };
    s.text(page, c.name.clone(), (x, row));
    let ncond = tops.len();
    let pe_x = x + 8.0 * ncond as f64;
    let fpe = s.feed(page, "PE", (pe_x, FEED_Y), true);
    // Terminals.
    let ty = DEVICE_Y + h + 32.0;
    let names: Vec<String> = if c.three_phase {
        vec!["L1".into(), "L2".into(), "L3".into(), "N".into()]
    } else {
        vec!["L".into(), "N".into()]
    };
    let mut terms = Vec::new();
    for (i, nm) in names.iter().enumerate() {
        terms.push(s.term(
            page,
            strip,
            &format!("{}{nm}", c.n),
            (x + 8.0 * i as f64, ty),
            false,
        ));
    }
    let pe_strip = format!("{}{}-X0", s.plan_plant, s.cab);
    let tpe = s.term(page, &pe_strip, &format!("{}PE", c.n), (pe_x, ty), true);
    for (i, pin) in pins_down.iter().enumerate() {
        s.wire(
            page,
            &format!("{dev}:{pin}"),
            &format!("{}:1", terms[i]),
            wm,
            None,
            None,
        );
    }
    s.wire(
        page,
        &format!("{fpe}:1"),
        &format!("{tpe}:1"),
        c.mm2,
        None,
        None,
    );
    // Load in the field and the cable.
    let load = s.sym(
        page,
        if c.three_phase {
            "iec/loads/load_3ph"
        } else {
            "iec/loads/load_1ph"
        },
        (x, ty + 40.0),
        format!("{}+FLD-E{}", s.plan_plant, c.n),
    );
    let cable = format!("{}-W{}", s.plan_plant, c.n);
    let load_pins: Vec<&str> = if c.three_phase {
        vec!["L1", "L2", "L3", "N", "PE"]
    } else {
        vec!["L", "N", "PE"]
    };
    let mut cores: Vec<String> = Vec::new();
    let core_names: &[&str] = if c.three_phase {
        &["BK", "BN", "GY", "BU", "GNYE"]
    } else {
        &["BN", "BU", "GNYE"]
    };
    let all_terms: Vec<&String> = terms.iter().chain(std::iter::once(&tpe)).collect();
    for (i, lp) in load_pins.iter().enumerate() {
        s.wire(
            page,
            &format!("{}:2", all_terms[i]),
            &format!("{load}:{lp}"),
            c.mm2,
            Some(&cable),
            None,
        );
        cores.push(core_names[i].to_owned());
    }
    s.cables.push(CableSpec {
        tag: cable.clone(),
        cores,
        mm2: c.mm2,
        length_m: c.length_m,
        description: format!("{} cable", c.name),
        shields: Vec::new(),
    });
    let cable_article = format!(
        "CABLE-{}G{}",
        if c.three_phase { 5 } else { 3 },
        trim(c.mm2)
    );
    s.article(
        &cable_article,
        &format!(
            "Installation cable {}G{} mm\u{b2} copper, PVC",
            if c.three_phase { 5 } else { 3 },
            trim(c.mm2)
        ),
        [0.0, 0.0, 0.0],
        0.0,
        &[],
    );
    s.cable_parts.push(CablePartSpec {
        tag: cable,
        article: Some(cable_article),
        catalog: None,
    });
    // Device article and data.
    let (a, desc, loss) = if let Some(r) = &c.own_rcd {
        (
            format!(
                "RCBO-{}-{}{:.0}-{:.0}MA-{}",
                poles_name(poles),
                c.curve,
                c.in_a,
                r.ma,
                r.kind
            ),
            format!(
                "RCBO {}, {} {:.0} A, {:.0} mA, type {}, {:.0} kA",
                poles_name(poles),
                c.curve,
                c.in_a,
                r.ma,
                r.kind,
                super::PLANNING_ICU_KA
            ),
            2.5 + 0.6 * poles as f64,
        )
    } else {
        (
            format!("MCB-{}-{}{:.0}", poles_name(poles), c.curve, c.in_a),
            format!(
                "Miniature circuit breaker {}, {} {:.0} A, {:.0} kA",
                poles_name(poles),
                c.curve,
                c.in_a,
                super::PLANNING_ICU_KA
            ),
            1.0 + 0.6 * poles as f64,
        )
    };
    let article_props = vec![
        ("rated_current_a", c.in_a),
        ("poles", poles as f64),
        ("breaking_capacity_ka", super::PLANNING_ICU_KA),
    ];
    s.article(
        &a,
        &desc,
        [18.0 * poles as f64, 90.0, 70.0],
        loss,
        &article_props,
    );
    let mut props: Vec<(&str, f64)> = Vec::new();
    let group_key = c.group.map(|g| format!("F{}", 100 + plan.groups[g].n));
    if s.record_phase && plan.input.phases == Phases::Three && !c.three_phase {
        props.push(("circuit_phase", c.phase as f64));
    }
    if c.length_m > 0.0 {
        // The one-way cable length the earth-fault study reads (docs/design/earth-fault.md).
        props.push(("circuit_length_m", c.length_m));
    }
    let mut text: Vec<(&str, &str)> = vec![("trip_curve", c.curve)];
    if let Some(k) = &group_key {
        text.push(("layout.group", k));
    }
    if let Some(r) = &c.own_rcd {
        props.push(("rcd_ma", r.ma));
        text.push(("rcd_type", r.kind));
    }
    s.device(tag, c.name.clone(), &a, &props, &text);
    // Load device data.
    let load_tag = format!("{}+FLD-E{}", s.plan_plant, c.n);
    let load_art = load_article(s, c);
    s.devices.push(DeviceSpec {
        tag: load_tag,
        description: format!("{} ({})", c.name, c.kind),
        props: [("power_w".to_owned(), c.power_w)].into_iter().collect(),
        text_props: BTreeMap::new(),
        // A load in the field is not part of the bill of materials (PW-B-248).
        flag_props: [("bom.skip".to_owned(), true)].into_iter().collect(),
        article: Some(load_art),
        catalog: None,
        plc: None,
        connector: false,
    });
    Ok(())
}

fn load_article(s: &mut Sheet, c: &Circuit) -> String {
    let id = format!("LOAD-{}", c.kind.to_uppercase());
    s.article(
        &id,
        &format!("Load of kind {}", c.kind),
        [100.0, 100.0, 100.0],
        0.0,
        &[],
    );
    id
}

fn poles_name(poles: usize) -> &'static str {
    match poles {
        2 => "1PN",
        _ => "3PN",
    }
}

fn trim(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 {
        format!("{v:.0}")
    } else {
        format!("{v}")
    }
}

/// The five spec files as text (what a kit example folder holds).
pub fn spec_texts(plan: &Plan) -> Result<crate::lineup::SpecTexts, BoardError> {
    let sp = spec(plan)?;
    let ser = |r: Result<String, toml::ser::Error>| {
        r.map_err(|e| BoardError(format!("the board could not be written: {e}")))
    };
    Ok(crate::lineup::SpecTexts {
        example: ser(toml::to_string(&sp.example))?,
        devices: ser(toml::to_string(&sp.devices))?,
        drawing: ser(toml::to_string(&sp.drawing))?,
        wiring: ser(toml::to_string(&sp.wiring))?,
        cabinet: ser(toml::to_string(&sp.cabinet))?,
    })
}

/// Cable entries of the board: one 90 mm opening (a cable entry plate) per twelve cables, on the
/// bottom wall first, then the top, left and right. Twelve single glands do not fit on the wall
/// of a small board, and installation cables usually enter together.
fn entries(cables: &[CableSpec]) -> Vec<crate::spec::EntrySpec> {
    let walls = ["bottom", "top", "left", "right"];
    let chunks: Vec<&[CableSpec]> = cables.chunks(12).collect();
    let mut per_wall = [0usize; 4];
    for i in 0..chunks.len() {
        per_wall[i % 4] += 1;
    }
    let mut seen = [0usize; 4];
    chunks
        .iter()
        .enumerate()
        .map(|(i, chunk)| {
            let w = i % 4;
            seen[w] += 1;
            crate::spec::EntrySpec {
                name: format!("e{}", i + 1),
                wall: walls[w].into(),
                along: seen[w] as f64 / (per_wall[w] as f64 + 1.0),
                size: "hole 90".into(),
                part: None,
                shield: false,
                cables: chunk.iter().map(|c| c.tag.clone()).collect(),
            }
        })
        .collect()
}

/// The drawing of the circuits from `first_new` on, for a board that is already drawn: one new
/// sheet with the circuits, wired to the potentials, terminal strips and groups that exist.
/// `page_number` is the name of the new sheet. The old circuits are not drawn again.
pub fn spec_addition(
    plan: &Plan,
    first_new: usize,
    page_number: usize,
) -> Result<Spec, BoardError> {
    let inp = &plan.input;
    let ph = inp.phases;
    let mut s = Sheet {
        plan_plant: inp.plant.clone(),
        cab: "+CAB".into(),
        pot_kinds: Vec::new(),
        pages: Vec::new(),
        strips: BTreeMap::new(),
        elements: Vec::new(),
        wires: Vec::new(),
        cables: Vec::new(),
        cable_parts: Vec::new(),
        articles: BTreeMap::new(),
        devices: Vec::new(),
        n: 0,
        page_base: page_number.saturating_sub(1),
        record_phase: true,
    };
    let strip = format!("{}{}-X1", inp.plant, s.cab);
    let strip3 = format!("{}{}-X2", inp.plant, s.cab);
    // The potentials the new circuits hang from; they exist already and are found by name.
    for n in supply_names(ph) {
        let k = kind_of(&n);
        s.potential(&n, k);
    }
    s.potential("PE", PotentialKind::ProtectiveEarth);
    for c in &plan.circuits[first_new..] {
        let stage = c.group.map_or(0, |g| plan.groups[g].n);
        let names: Vec<String> = if c.three_phase {
            let mut v: Vec<String> = (1..=3).map(|p| lname(ph, p, stage)).collect();
            v.push(format!("N.{stage}"));
            v
        } else {
            vec![lname(ph, c.phase, stage), format!("N.{stage}")]
        };
        for n in names {
            let k = kind_of(&n);
            s.potential(&n, k);
        }
    }
    let page = s.page("Circuits (added)");
    let mut x = X0;
    for c in &plan.circuits[first_new..] {
        let width = if c.three_phase { 56.0 } else { 40.0 };
        if x + width > PAGE_RIGHT {
            return Err(BoardError(
                "too many circuits for one added sheet; add them in two steps".into(),
            ));
        }
        draw_circuit(
            &mut s,
            plan,
            c,
            &page,
            x,
            if c.three_phase { &strip3 } else { &strip },
        )?;
        x += width;
    }
    let example = ExampleFile {
        schema: 1,
        id: inp.id.clone(),
        name: inp.name.clone(),
        description: String::new(),
        plant: inp.plant.clone(),
        cabinet: s.cab.clone(),
        supply_v: if ph == Phases::One { 230.0 } else { 400.0 },
        short_circuit_ka: inp.short_circuit_ka,
        default_mm2: Some(2.5),
        potentials: s
            .pot_kinds
            .iter()
            .map(|(name, kind)| PotentialSpec {
                name: name.clone(),
                kind: *kind,
            })
            .collect(),
        pages: s.pages.clone(),
        strips: s
            .strips
            .iter()
            .map(|(tag, blocks)| StripSpec {
                tag: tag.clone(),
                blocks: *blocks,
                direct: false,
                conductor_mm2: None,
            })
            .collect(),
        safety_functions: Vec::new(),
        properties: BTreeMap::new(),
        reports: false,
        split_fanouts: true,
        route_detours: false,
        addon_blocks: Vec::new(),
    };
    let cab_entries = entries(&s.cables);
    Ok(Spec {
        example,
        devices: DevicesFile {
            articles: s.articles.into_values().collect(),
            devices: s.devices,
            cable_parts: s.cable_parts,
            cards: Vec::new(),
        },
        drawing: DrawingFile {
            elements: s.elements,
            rungs: Vec::new(),
            blocks: Vec::new(),
        },
        wiring: WiringFile {
            wires: s.wires,
            cables: s.cables,
        },
        cabinet: CabinetFile {
            free_space: 0.2,
            duct_allowance: 0.2,
            ambient_max_c: 30.0,
            inside_max_c: 40.0,
            front_clearance_mm: 800.0,
            note: String::new(),
            auto_entries: false,
            entries: cab_entries,
            size: String::new(),
            allow_small: false,
            sections: Vec::new(),
            ducted_only: false,
        },
    })
}
