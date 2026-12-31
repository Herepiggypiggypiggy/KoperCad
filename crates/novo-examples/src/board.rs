//! The distribution board generator (Building kit): a room and load list in, a complete board
//! project out. Plain data in, plain data out, no wizard or UI types.
//!
//! [`plan`] decides what every circuit is made of (protective device, cable, phase, residual
//! current device and group) and [`draw::spec_texts`] draws it through the spec path every shipped
//! example uses, so the same gates apply.
//!
//! What is read and what is not. The rules that decide *which* circuits need a 30 mA residual
//! current device (general sockets up to 32 A, every lighting circuit of a dwelling, an own device
//! for a vehicle charger), the design condition `IB <= In <= IZ`, the minimum conductor size and
//! the 5 % voltage drop limit come from our own-words readings of NEN 1010:2020+C1:2024
//! (`handoff/norms/nen-1010-*.md`) and carry the status `verified`. The device standards
//! (IEC 60898-1, 61008, 61009) and the ampacity tables are not held: the table values below are
//! typical planning values and every figure that depends on them is `estimate`. Nothing here is a
//! verified design.

use std::fmt;

pub mod addition;
pub mod charging;
pub mod check;
mod draw;
pub mod inspection;
pub mod kept;
mod rules;

pub use check::{BoardConfig, report as check_report};
pub use draw::{spec, spec_addition, spec_texts};
pub use rules::{
    CABLE_SECTIONS, Class, STANDARD_RATINGS_A, cable_current, class_of, internal_mm2, kinds,
    standard_rating,
};

/// Single or three phase board.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phases {
    One,
    Three,
}

impl Phases {
    pub fn count(self) -> usize {
        match self {
            Phases::One => 1,
            Phases::Three => 3,
        }
    }
    pub fn parse(s: &str) -> Option<Phases> {
        match s.trim() {
            "1" | "1-ph" | "one" => Some(Phases::One),
            "3" | "3-ph" | "three" => Some(Phases::Three),
            _ => None,
        }
    }
}

/// The earthing system of the supply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Earthing {
    TnS,
    TnCs,
    Tt,
}

impl Earthing {
    pub fn parse(s: &str) -> Option<Earthing> {
        match s.trim() {
            "tn-s" => Some(Earthing::TnS),
            "tn-c-s" => Some(Earthing::TnCs),
            "tt" => Some(Earthing::Tt),
            _ => None,
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Earthing::TnS => "tn-s",
            Earthing::TnCs => "tn-c-s",
            Earthing::Tt => "tt",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Earthing::TnS => "TN-S",
            Earthing::TnCs => "TN-C-S",
            Earthing::Tt => "TT",
        }
    }
}

/// How residual current devices are laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RcdPolicy {
    /// Group RCDs of a few circuits each; vehicle charger and heat pump get their own RCBO.
    Group,
    /// An RCBO on every circuit that needs a 30 mA device.
    Rcbo,
    /// Group RCDs for lighting and sockets, an RCBO on every appliance circuit.
    Mixed,
}

impl RcdPolicy {
    pub fn parse(s: &str) -> Option<RcdPolicy> {
        match s.trim() {
            "group" => Some(RcdPolicy::Group),
            "rcbo" => Some(RcdPolicy::Rcbo),
            "mixed" => Some(RcdPolicy::Mixed),
            _ => None,
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            RcdPolicy::Group => "group",
            RcdPolicy::Rcbo => "rcbo",
            RcdPolicy::Mixed => "mixed",
        }
    }
}

/// The supply and board answers of the wizard.
#[derive(Debug, Clone, PartialEq)]
pub struct BoardInput {
    /// Folder and example id.
    pub id: String,
    pub name: String,
    /// Plant tag with its equals sign (`=HOUSE`).
    pub plant: String,
    pub phases: Phases,
    pub earthing: Earthing,
    /// The supply protection ahead of the board in A (the main fuse or breaker).
    pub main_a: f64,
    /// Prospective short-circuit current at the board in kA.
    pub short_circuit_ka: f64,
    pub rcd_policy: RcdPolicy,
    /// Share of spare ways kept free in the enclosure (0.2 is 20 %).
    pub spare_share: f64,
    /// The installation is a dwelling (every lighting circuit gets a 30 mA device).
    pub dwelling: bool,
    /// Loop impedance of the supply at the board (Ze), ohm. A planning value until measured.
    pub ze_ohm: f64,
    /// Earth electrode resistance (RA) for a TT supply, ohm. A planning value until measured.
    pub electrode_ohm: f64,
    /// Breakers read from the parts library (the maker-parts add-on). Empty: only the planning
    /// breakers of [`PLANNING_ICU_KA`] exist and a board above that is refused.
    pub breaker_parts: Vec<BreakerPart>,
}

/// A breaker or RCBO row of the parts library, as far as the board needs it.
#[derive(Debug, Clone, PartialEq)]
pub struct BreakerPart {
    pub manufacturer: String,
    pub order_number: String,
    pub rated_current_a: f64,
    /// Poles as the catalogue counts them: 2 is one phase and neutral, 4 is three phases and neutral.
    pub poles: usize,
    pub curve: String,
    /// Breaking capacity Icu in kA (a circuit-breaker value, not a short-circuit condition rating).
    pub icu_ka: f64,
    /// Residual current rating in mA and type letter for an RCBO.
    pub rcd: Option<(f64, String)>,
    /// A second reader has checked the values against the maker's data.
    pub confirmed: bool,
}

/// One row of the room list: a circuit, or several identical ones.
#[derive(Debug, Clone, PartialEq)]
pub struct CircuitRow {
    /// Room or purpose (`Living room`).
    pub name: String,
    /// One of [`kinds`].
    pub kind: String,
    /// Design load of one circuit in W (what runs at the same time on it).
    pub power_w: f64,
    /// How many identical circuits.
    pub count: usize,
    /// Cable length from the board in m.
    pub length_m: f64,
    /// A reserved way: no device, no wires.
    pub spare: bool,
}

/// A problem with the input, in plain words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardError(pub String);

impl fmt::Display for BoardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for BoardError {}

/// What the protective device of a circuit is.
#[derive(Debug, Clone, PartialEq)]
pub struct Rcd {
    /// Type letter: `A`, `F`, `B` (an AC device is not planned).
    pub kind: &'static str,
    pub ma: f64,
    /// Selective (delayed) device.
    pub selective: bool,
}

/// One circuit, decided.
#[derive(Debug, Clone, PartialEq)]
pub struct Circuit {
    /// Running number, 1-based (`-F1`, cable `-W1`).
    pub n: usize,
    pub name: String,
    pub kind: String,
    /// `L1`, `L2`, `L3`; empty for a three-phase circuit.
    pub phase: usize,
    pub three_phase: bool,
    pub power_w: f64,
    /// Design current IB in A.
    pub ib_a: f64,
    /// Device rating In in A and curve letter.
    pub in_a: f64,
    pub curve: &'static str,
    pub mm2: f64,
    pub length_m: f64,
    /// Voltage drop of the circuit at IB in percent (estimate).
    pub drop_percent: f64,
    /// A residual current device is required for this circuit (rule B09, B10, B28).
    pub needs_rcd: bool,
    /// The device sits on its own in the circuit (RCBO) instead of in a group.
    pub own_rcd: Option<Rcd>,
    /// The group RCD (index into [`Plan::groups`]) the circuit hangs on.
    pub group: Option<usize>,
    /// The part chosen from the parts library for a fault level above the planning class.
    pub breaker: Option<BreakerPart>,
}

/// A group RCD.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    /// Running number, 1-based (`-F101`).
    pub n: usize,
    pub rcd: Rcd,
    pub in_a: f64,
    /// Sum of the design currents of its circuits in A.
    pub sum_ib_a: f64,
    pub circuits: Vec<usize>,
}

/// The decisions for a whole board.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub input: BoardInput,
    pub circuits: Vec<Circuit>,
    pub groups: Vec<Group>,
    /// Design current per phase in A (all circuits, no diversity).
    pub phase_a: Vec<f64>,
    /// Estimated demand per phase in A (the diversity of [`DIVERSITY`]).
    pub demand_a: f64,
    /// Main switch rating in A.
    pub main_switch_a: f64,
    /// Ways kept free in the enclosure (in modules of one pole).
    pub spare_ways: usize,
    /// Main RCD of a TT supply (selective, 100 mA).
    pub main_rcd: bool,
    /// Breaking capacity the board's breakers are drawn with, in kA: the planning class, or the
    /// lowest of the parts chosen from the parts library.
    pub icu_ka: f64,
    pub notes: Vec<String>,
}

/// Share of the connected design current taken as demand (a planning figure, `estimate`: the
/// diversity table of the standard is not held).
pub const DIVERSITY: f64 = 0.6;
/// Most circuits behind one group RCD.
pub const GROUP_MAX: usize = 5;
/// Planning breaking capacity of a modular breaker in kA (the lowest class made; estimate).
pub const PLANNING_ICU_KA: f64 = 6.0;
/// Most circuits on one board (the planner draws every way).
pub const MAX_CIRCUITS: usize = 60;

fn tag_ok(plant: &str) -> bool {
    plant.len() >= 3
        && plant.starts_with('=')
        && plant[1..]
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
}

/// Decides the board.
pub fn plan(rows: &[CircuitRow], input: &BoardInput) -> Result<Plan, BoardError> {
    if !tag_ok(&input.plant) {
        return Err(BoardError(format!(
            "the plant tag {} must look like =PLANT (capitals and digits)",
            input.plant
        )));
    }
    if !(input.main_a >= 10.0 && input.main_a <= 125.0) {
        return Err(BoardError("the main fuse is between 10 A and 125 A".into()));
    }
    if !(input.spare_share >= 0.0 && input.spare_share <= 0.9) {
        return Err(BoardError("spare ways are a share from 0 to 0.9".into()));
    }
    let mut notes = Vec::new();
    let mut circuits: Vec<Circuit> = Vec::new();
    let mut spares = 0usize;
    for (i, r) in rows.iter().enumerate() {
        let at = format!("row {} ({})", i + 1, r.name);
        if r.name.trim().is_empty() {
            return Err(BoardError(format!("row {} has no name", i + 1)));
        }
        if r.count == 0 {
            return Err(BoardError(format!("{at}: count must be at least 1")));
        }
        if r.spare {
            spares += r.count;
            continue;
        }
        let Some(class) = class_of(&r.kind) else {
            return Err(BoardError(format!(
                "{at}: unknown kind {} (kinds: {})",
                r.kind,
                kinds().join(", ")
            )));
        };
        if !(r.power_w > 0.0 && r.power_w <= 50_000.0) {
            return Err(BoardError(format!(
                "{at}: the load must be above 0 W and at most 50000 W"
            )));
        }
        if !(r.length_m > 0.0 && r.length_m <= 200.0) {
            return Err(BoardError(format!(
                "{at}: the cable length must be above 0 m and at most 200 m"
            )));
        }
        for k in 0..r.count {
            let name = if r.count == 1 {
                r.name.trim().to_owned()
            } else {
                format!("{} {}", r.name.trim(), k + 1)
            };
            let c = rules::circuit(class, &name, r, input, &mut notes)?;
            circuits.push(c);
        }
    }
    if circuits.is_empty() {
        return Err(BoardError("the room list has no circuit".into()));
    }
    if circuits.len() + spares > MAX_CIRCUITS {
        return Err(BoardError(format!(
            "{} circuits are more than one board takes (most {MAX_CIRCUITS})",
            circuits.len() + spares
        )));
    }
    for (i, c) in circuits.iter_mut().enumerate() {
        c.n = i + 1;
    }
    rules::assign_phases(&mut circuits, input.phases);
    let groups = rules::assign_groups(&mut circuits, input, &mut notes);
    let phase_a = rules::phase_currents(&circuits, input.phases);
    let total: f64 = circuits.iter().map(|c| c.ib_a).sum();
    let demand_a = rules::demand_a(&circuits, input.phases);
    if demand_a > input.main_a {
        notes.push(format!(
            "The estimated demand of {demand_a:.0} A is above the main fuse of {:.0} A: raise the supply or lower the load (estimate, diversity {DIVERSITY}).",
            input.main_a
        ));
    }
    if input.phases == Phases::Three {
        let max = phase_a.iter().cloned().fold(0.0, f64::max);
        let min = phase_a.iter().cloned().fold(f64::MAX, f64::min);
        if max > 0.0 && (max - min) / max > 0.25 {
            notes.push(format!(
                "The phases carry {:.1}, {:.1} and {:.1} A: more than a quarter apart. Move a single-phase circuit or split a load (estimate).",
                phase_a[0], phase_a[1], phase_a[2]
            ));
        }
    }
    let feed_in_w: f64 = circuits
        .iter()
        .filter(|c| rules::is_generation(c))
        .map(|c| c.power_w)
        .sum();
    if feed_in_w > 0.0 {
        notes.push(format!(
            "The inverters can feed in up to {:.1} kW. Their current is not counted as demand. Whether the network accepts that feed-in, and the voltage rise it causes, depend on the network operator's rules, which the program does not hold (estimate).",
            feed_in_w / 1000.0
        ));
    }
    let mut icu_ka = PLANNING_ICU_KA;
    if input.short_circuit_ka > PLANNING_ICU_KA {
        icu_ka = choose_breakers(&mut circuits, &groups, input, &mut notes)?;
    }
    if input.earthing == Earthing::Tt {
        notes.push(
            "TT supply: a selective 100 mA residual current device sits ahead of the 30 mA devices, and the earth electrode must give RA of at most 166 ohm with it (NEN 1010 411.5, Dutch addition). Measure RA on site."
                .into(),
        );
    }
    let main_switch_a = rules::standard_rating(input.main_a).unwrap_or(input.main_a);
    match rules::internal_mm2(main_switch_a) {
        None => {
            return Err(BoardError(format!(
                "no wire in the cabinet table carries the {main_switch_a:.0} A main switch (the table ends at 70 mm2); choose a smaller main fuse or split the board"
            )));
        }
        Some(mm2) if mm2 > 35.0 => notes.push(format!(
            "The wire from the main switch is {mm2:.0} mm2. Its rating comes from a row that we calculated: our table of IEC 60204-1 goes to 35 mm2 and the rows above it are our own calculation, not values of the standard. The articles of the drawing carry no terminal capacity: check that the terminals of the main switch and of the devices behind it take {mm2:.0} mm2."
        )),
        Some(_) => {}
    }
    if let Some(g) = groups.iter().find(|g| g.in_a + 1e-9 < main_switch_a) {
        notes.push(format!(
            "The residual current devices (up to {:.0} A) are rated below the main switch ({main_switch_a:.0} A). They may need overload and short-circuit protection ahead of them. That is not judged here: the device standard (IEC 61008/61009) is not held, so see the maker's data sheet for the back-up protection.",
            groups.iter().map(|g| g.in_a).fold(g.in_a, f64::max)
        ));
    }
    let ways = circuits.len() + groups.len();
    let spare_ways = ((ways as f64) * input.spare_share).ceil() as usize + spares;
    let _ = total;
    Ok(Plan {
        main_rcd: input.earthing == Earthing::Tt,
        icu_ka,
        input: input.clone(),
        circuits,
        groups,
        phase_a,
        demand_a,
        main_switch_a,
        spare_ways,
        notes,
    })
}

/// The highest fault current in kA a board with these answers can be drawn for: the planning
/// class without parts, and with parts only a board that has an RCBO on every circuit and no group
/// or main residual current device goes higher, up to the best RCBO of the right poles. A caller
/// that refuses a site (the Factory builder) reads its limit here.
pub fn max_fault_ka(
    policy: RcdPolicy,
    earthing: Earthing,
    phases: Phases,
    parts: &[BreakerPart],
) -> f64 {
    if policy != RcdPolicy::Rcbo || earthing == Earthing::Tt {
        return PLANNING_ICU_KA;
    }
    let poles = if phases == Phases::One { 2 } else { 4 };
    parts
        .iter()
        .filter(|p| p.rcd.is_some() && p.poles == poles)
        .map(|p| p.icu_ka)
        .fold(PLANNING_ICU_KA, f64::max)
}

/// The part of the parts library that breaks the board's fault level for one circuit: the
/// smallest breaking capacity of the right current, poles, curve and residual current rating. The
/// error names the circuit and what the library best has.
pub(crate) fn pick_breaker(c: &Circuit, input: &BoardInput) -> Result<BreakerPart, String> {
    let fault = input.short_circuit_ka;
    let poles = if c.three_phase { 4 } else { 2 };
    let rcd = c.own_rcd.as_ref().map(|r| (r.ma, r.kind));
    let fits = |p: &&BreakerPart| {
        (p.rated_current_a - c.in_a).abs() < 1e-9
            && p.poles == poles
            && p.curve == c.curve
            && match (&p.rcd, rcd) {
                (None, None) => true,
                (Some((ma, t)), Some((rma, rt))) => (ma - rma).abs() < 1e-9 && t == rt,
                _ => false,
            }
    };
    let best = input
        .breaker_parts
        .iter()
        .filter(fits)
        .filter(|p| p.icu_ka >= fault)
        .min_by(|a, b| {
            a.icu_ka
                .total_cmp(&b.icu_ka)
                .then_with(|| a.order_number.cmp(&b.order_number))
        });
    best.cloned().ok_or_else(|| {
        let top = input
            .breaker_parts
            .iter()
            .filter(fits)
            .map(|p| p.icu_ka)
            .fold(0.0, f64::max);
        let kind = if rcd.is_some() { "RCBO" } else { "breaker" };
        let have = if top > 0.0 {
            format!("the parts library's best breaks {top:.0} kA")
        } else {
            "the parts library holds none of that kind".to_owned()
        };
        format!(
            "circuit {} (-F{}), a {} pole {kind} {} {:.0} A: {have}.",
            c.name, c.n, poles, c.curve, c.in_a
        )
    })
}

/// Picks, for a fault level above the planning class, the smallest-rated part of the parts library
/// that breaks it for every circuit. The board is refused, naming the weakest device, when a
/// device has none: a group or main residual current device (its library figure is a short-circuit
/// condition rating that depends on the maker's back-up, not a breaking capacity) or a circuit
/// without a part of the right current, poles, curve and residual current rating.
fn choose_breakers(
    circuits: &mut [Circuit],
    groups: &[Group],
    input: &BoardInput,
    notes: &mut Vec<String>,
) -> Result<f64, BoardError> {
    let fault = input.short_circuit_ka;
    let advice = if input.rcd_policy == RcdPolicy::Rcbo {
        "Enter the real fault current at the board (a feeder cable lowers the value at the supply). The fault level is never lowered to make a board fit (NEN 1010 434.5.1)."
    } else {
        "Enter the real fault current at the board (a feeder cable lowers the value at the supply), or choose RCBOs, which the parts library holds up to 10 kA. The fault level is never lowered to make a board fit (NEN 1010 434.5.1)."
    };
    let refuse = |weak: String| {
        BoardError(format!(
            "the prospective short-circuit current at this board is {fault:.1} kA. The weakest device: {weak} {advice}"
        ))
    };
    if !groups.is_empty() || input.earthing == Earthing::Tt {
        let what = if groups.is_empty() {
            "the main residual current device of the TT supply"
        } else {
            "the group residual current devices"
        };
        return Err(refuse(format!(
            "{what} have no breaking capacity in the parts library: the 10 kA of the Chint rows is a short-circuit condition rating that holds only with the back-up device the maker names, and that table is not read yet."
        )));
    }
    if input.breaker_parts.is_empty() {
        return Err(refuse(format!(
            "the breakers of the planning class break {PLANNING_ICU_KA:.0} kA, and no breaker with more is in the parts library (install the maker-parts add-on for the Chint rows up to 10 kA)."
        )));
    }
    let mut icu = f64::MAX;
    for c in circuits.iter_mut() {
        let part = pick_breaker(c, input).map_err(refuse)?;
        icu = icu.min(part.icu_ka);
        c.breaker = Some(part);
    }
    let makers: std::collections::BTreeSet<&str> = circuits
        .iter()
        .filter_map(|c| c.breaker.as_ref())
        .map(|b| b.manufacturer.as_str())
        .collect();
    notes.push(format!(
        "Breakers for {fault:.1} kA are taken from the parts library ({}): the smallest breaking capacity that covers the fault level, {icu:.0} kA at the lowest.{}",
        makers.into_iter().collect::<Vec<_>>().join(", "),
        if circuits
            .iter()
            .filter_map(|c| c.breaker.as_ref())
            .any(|b| !b.confirmed)
        {
            " The part values are not confirmed yet (no second reader has checked them against the data sheet): check them there before ordering."
        } else {
            ""
        }
    ));
    notes.push(format!(
        "The main switch -Q1 is a switch-disconnector whose article states no short-circuit withstand: whether it stands a {fault:.1} kA fault is not known. Ask the maker for its Icw, or its conditional rating with the main fuse ahead."
    ));
    Ok(icu)
}

/// The two boards the kit ships as examples: the answers and the room list.
pub mod presets {
    use super::{BoardInput, CircuitRow, Earthing, Phases, RcdPolicy};

    fn row(name: &str, kind: &str, power_w: f64, count: usize, length_m: f64) -> CircuitRow {
        CircuitRow {
            name: name.into(),
            kind: kind.into(),
            power_w,
            count,
            length_m,
            spare: false,
        }
    }

    /// A one-phase apartment board: group RCDs, no vehicle charger.
    pub fn apartment() -> (BoardInput, Vec<CircuitRow>) {
        (
            BoardInput {
                id: "apartment-board".into(),
                name: "Apartment board, one phase (example)".into(),
                plant: "=APT".into(),
                phases: Phases::One,
                earthing: Earthing::TnCs,
                main_a: 63.0,
                short_circuit_ka: 6.0,
                rcd_policy: RcdPolicy::Group,
                spare_share: 0.2,
                dwelling: true,
                ze_ohm: 0.35,
                electrode_ohm: 30.0,
                breaker_parts: Vec::new(),
            },
            vec![
                row("Lighting living and kitchen", "lighting", 700.0, 1, 18.0),
                row("Lighting bedrooms and hall", "lighting", 500.0, 1, 22.0),
                row("Sockets living room", "sockets", 2300.0, 1, 16.0),
                row("Sockets bedrooms", "sockets", 2300.0, 1, 20.0),
                row("Sockets kitchen", "kitchen", 3000.0, 1, 12.0),
                row("Induction hob", "cooking", 3700.0, 1, 10.0),
                row("Washing machine", "appliance", 2300.0, 1, 8.0),
                row("Dishwasher", "appliance", 2000.0, 1, 9.0),
                row("Bathroom sockets", "sockets", 2300.0, 1, 11.0),
            ],
        )
    }

    /// A three-phase house with a vehicle charger and a heat pump: an RCBO on every appliance.
    pub fn house_ev() -> (BoardInput, Vec<CircuitRow>) {
        (
            BoardInput {
                id: "house-board-ev".into(),
                name: "House board with charger and heat pump, three phases (example)".into(),
                plant: "=HSE".into(),
                phases: Phases::Three,
                earthing: Earthing::TnCs,
                main_a: 40.0,
                short_circuit_ka: 6.0,
                rcd_policy: RcdPolicy::Mixed,
                spare_share: 0.4,
                dwelling: true,
                ze_ohm: 0.35,
                electrode_ohm: 30.0,
                breaker_parts: Vec::new(),
            },
            vec![
                row("Lighting ground floor", "lighting", 800.0, 1, 24.0),
                row("Lighting first floor", "lighting", 700.0, 1, 28.0),
                row("Sockets living room", "sockets", 2300.0, 1, 18.0),
                row("Sockets first floor", "sockets", 2300.0, 2, 24.0),
                row("Sockets kitchen", "kitchen", 3000.0, 1, 14.0),
                row("Oven", "cooking", 3500.0, 1, 10.0),
                row("Induction hob", "cooking", 7400.0, 1, 10.0),
                row("Washing machine and dryer", "appliance", 2300.0, 2, 12.0),
                row("Garden sockets", "outdoor", 2300.0, 1, 30.0),
                row("Heat pump", "heatpump", 4000.0, 1, 14.0),
                row("Vehicle charger", "charger", 11000.0, 1, 16.0),
            ],
        )
    }
}

/// A board that was drawn and checked: the plan, the spec and the share of spare room it needed.
#[derive(Debug, Clone, PartialEq)]
pub struct Built {
    pub plan: Plan,
    pub spec: crate::spec::Spec,
    /// The spare share the board was drawn with (the asked one, or the first larger one that
    /// gave an enclosure the cabinet router can wire).
    pub spare_share: f64,
    /// The asked share was too tight: the router found no way round a device.
    pub grown: bool,
}

/// How many wires the cabinet router cannot lead round a device in the built spec.
pub fn router_findings(spec: &crate::spec::Spec) -> Result<usize, BoardError> {
    let mut doc = novo_core::Document::default();
    crate::build::build_spec(&mut doc, spec).map_err(|e| BoardError(e.to_string()))?;
    Ok(novo_checks::check(doc.project())
        .iter()
        .filter(|p| {
            matches!(
                p.kind,
                novo_checks::ProblemKind::WireThroughDevice
                    | novo_checks::ProblemKind::OverfullDuct
            )
        })
        .count())
}

/// Plans and draws the board, and when the enclosure that follows from the asked spare room is so
/// tight that the cabinet router cannot wire it (a wire through a device), draws it again with
/// more spare room until it can. The enclosure size follows the spare share (`free_space`), and the
/// router is the program's own check, so a user never gets a board that opens with that warning.
pub fn build_clean(rows: &[CircuitRow], input: &BoardInput) -> Result<Built, BoardError> {
    let mut shares = vec![input.spare_share];
    for s in [0.3, 0.4, 0.5, 0.6] {
        if s > input.spare_share + 1e-9 {
            shares.push(s);
        }
    }
    let mut last = None;
    for (i, share) in shares.iter().enumerate() {
        let mut inp = input.clone();
        inp.spare_share = *share;
        let plan = plan(rows, &inp)?;
        let spec = spec(&plan)?;
        let bad = router_findings(&spec)?;
        last = Some(Built {
            plan,
            spec,
            spare_share: *share,
            grown: i > 0,
        });
        if bad == 0 {
            break;
        }
    }
    last.ok_or_else(|| BoardError("no board".into()))
}
