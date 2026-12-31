//! What the board configurator keeps in the project (`board.config.*`) and the report the board
//! check writes from it. The report states which rule each line rests on and whether that rule is
//! `verified` (read in NEN 1010:2020+C1:2024) or `estimate` (device standards and tables not held).

use super::{DIVERSITY, Earthing, PLANNING_ICU_KA, Phases, Plan};

/// The answers the check needs later.
#[derive(Debug, Clone, PartialEq)]
pub struct BoardConfig {
    pub phases: Phases,
    pub earthing: Earthing,
    pub main_a: f64,
    pub short_circuit_ka: f64,
    pub rcd_policy: String,
    /// Per phase design current in A.
    pub phase_a: Vec<f64>,
    pub circuits: usize,
    /// Circuits whose 30 mA device is missing (always 0 for a generated board).
    pub unprotected: usize,
    pub groups: usize,
    pub spare_ways: usize,
    /// Breaking capacity the board was drawn with, kA.
    pub icu_ka: f64,
}

impl BoardConfig {
    pub fn of(plan: &Plan) -> BoardConfig {
        BoardConfig {
            phases: plan.input.phases,
            earthing: plan.input.earthing,
            main_a: plan.input.main_a,
            short_circuit_ka: plan.input.short_circuit_ka,
            rcd_policy: plan.input.rcd_policy.key().into(),
            phase_a: plan.phase_a.clone(),
            circuits: plan.circuits.len(),
            unprotected: plan
                .circuits
                .iter()
                .filter(|c| c.needs_rcd && c.own_rcd.is_none() && c.group.is_none())
                .count(),
            groups: plan.groups.len(),
            spare_ways: plan.spare_ways,
            icu_ka: plan.icu_ka,
        }
    }

    pub fn to_pairs(&self) -> Vec<(String, String)> {
        let phases = if self.phases == Phases::One { "1" } else { "3" };
        let a: Vec<String> = self.phase_a.iter().map(|v| format!("{v:.2}")).collect();
        vec![
            ("phases".into(), phases.into()),
            ("earthing".into(), self.earthing.key().into()),
            ("main_a".into(), format!("{}", self.main_a)),
            (
                "short_circuit_ka".into(),
                format!("{}", self.short_circuit_ka),
            ),
            ("rcd_policy".into(), self.rcd_policy.clone()),
            ("phase_a".into(), a.join(" ")),
            ("circuits".into(), self.circuits.to_string()),
            ("unprotected".into(), self.unprotected.to_string()),
            ("groups".into(), self.groups.to_string()),
            ("spare_ways".into(), self.spare_ways.to_string()),
            ("icu_ka".into(), format!("{}", self.icu_ka)),
        ]
    }

    pub fn from_pairs(get: impl Fn(&str) -> Option<String>) -> Option<BoardConfig> {
        let num = |k: &str| get(k)?.trim().parse::<f64>().ok();
        let count = |k: &str| get(k)?.trim().parse::<usize>().ok();
        Some(BoardConfig {
            phases: Phases::parse(&get("phases")?)?,
            earthing: Earthing::parse(&get("earthing")?)?,
            main_a: num("main_a")?,
            short_circuit_ka: num("short_circuit_ka")?,
            rcd_policy: get("rcd_policy")?,
            phase_a: get("phase_a")?
                .split_whitespace()
                .filter_map(|v| v.parse().ok())
                .collect(),
            circuits: count("circuits")?,
            unprotected: count("unprotected")?,
            groups: count("groups")?,
            spare_ways: count("spare_ways")?,
            icu_ka: num("icu_ka").unwrap_or(PLANNING_ICU_KA),
        })
    }

    /// The report text. `diversity` of 0 takes the planning value.
    pub fn report(&self, diversity: Option<f64>) -> String {
        report(self, diversity)
    }
}

/// The check report in plain words.
pub fn report(cfg: &BoardConfig, diversity: Option<f64>) -> String {
    let div = diversity
        .filter(|d| *d > 0.0 && *d <= 1.0)
        .unwrap_or(DIVERSITY);
    let mut out = String::new();
    let worst = cfg.phase_a.iter().cloned().fold(0.0, f64::max);
    let demand = worst * div;
    out.push_str(&format!(
        "Board check ({} circuits, {} supply, {} phase(s)).\n\n",
        cfg.circuits,
        cfg.earthing.label(),
        cfg.phases.count()
    ));
    out.push_str(&format!(
        "Demand: busiest phase {worst:.1} A connected, {demand:.1} A at a diversity of {div:.2} (estimate, the diversity table is not held) against a main fuse of {:.0} A: {}.\n",
        cfg.main_a,
        if demand <= cfg.main_a { "within the fuse" } else { "ABOVE the fuse" }
    ));
    if cfg.phases == Phases::Three && worst > 0.0 {
        let min = cfg.phase_a.iter().cloned().fold(f64::MAX, f64::min);
        let spread = (worst - min) / worst * 100.0;
        out.push_str(&format!(
            "Phase balance: {} A; the lightest phase is {spread:.0} % below the heaviest (estimate).\n",
            cfg.phase_a
                .iter()
                .map(|v| format!("{v:.1}"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    out.push_str(&format!(
        "Short circuit: {:.1} kA at the board against a {:.0} kA rating of the breakers ({}): {} (NEN 1010 434.5.1, verified rule; the rating is an estimate).\n",
        cfg.short_circuit_ka,
        cfg.icu_ka,
        if cfg.icu_ka > PLANNING_ICU_KA { "parts library, values not confirmed" } else { "planning class" },
        if cfg.short_circuit_ka <= cfg.icu_ka { "within it" } else { "ABOVE it, choose devices with a higher rating or check back-up with maker data" }
    ));
    out.push_str(&format!(
        "30 mA protection (NEN 1010 411.3.3 and 411.3.4, verified rule): {} group device(s); {} circuit(s) that need one and have none.\n",
        cfg.groups, cfg.unprotected
    ));
    if cfg.icu_ka > PLANNING_ICU_KA {
        out.push_str("The main switch -Q1 is a switch-disconnector whose article states no short-circuit withstand: whether it stands this fault is not known (ask the maker for its Icw, or its conditional rating with the main fuse ahead).\n");
    }
    if cfg.groups > 0 {
        out.push_str("Residual current devices rated below the main switch may need overload and short-circuit protection ahead of them, from the main fuse or the breakers behind them. Not judged: the device standard (IEC 61008/61009) is not held, so see the maker's data sheet for the back-up protection.\n");
    }
    if cfg.earthing == Earthing::Tt {
        out.push_str("TT supply: earth electrode RA must be at most 166 ohm with the RCD (NEN 1010 411.5, Dutch addition, verified rule). Measure RA on site; the board cannot know it.\n");
    }
    out.push_str(&format!(
        "Spare ways kept free: {}.\n\nWhat is not checked: selectivity between the devices (device standards not held), and the bonding of pipes and structure (a site check). Disconnection times and the residual current rules are read from the drawing: see below.",
        cfg.spare_ways
    ));
    out
}

/// What the program's earth-fault calculations say about the drawn board: disconnection time per
/// circuit (Zs from the supply loop impedance and the cable lengths on the drawing) and the
/// residual current rules. Works on any open project, not only one the wizard made.
pub fn drawing_report(project: &novo_core::Project) -> String {
    use novo_checks::calc::circuit::Status;
    use novo_checks::protection::earth_fault::{rcd_findings, study};
    let netlist = project.netlist();
    let circuits = study(project, &netlist);
    if circuits.is_empty() {
        return "Drawing check: no circuit with a rated protective device was found, so nothing was judged.".into();
    }
    let count = |s: Status| circuits.iter().filter(|c| c.status == s).count();
    let (pass, fail, unknown) = (
        count(Status::Pass),
        count(Status::Fail),
        count(Status::Unknown),
    );
    let mut out = format!(
        "Drawing check (disconnection time, NEN 1010 table 41.1 and 411.3.2 readings; breaker and RCD times are estimates): {} circuit(s), {pass} pass, {fail} fail, {unknown} not judged.\n",
        circuits.len()
    );
    for c in circuits.iter().filter(|c| c.status != Status::Pass) {
        out.push_str(&format!(
            "- {} {}: {}\n",
            c.tag,
            if c.status == Status::Fail {
                "FAILS"
            } else {
                "not judged"
            },
            c.text
        ));
    }
    let findings = rcd_findings(project, &circuits);
    if findings.is_empty() {
        out.push_str("Residual current rules: nothing found.\n");
    } else {
        for f in &findings {
            out.push_str(&format!(
                "- Residual current: {}{}\n",
                if f.error { "RULE BROKEN: " } else { "" },
                f.text
            ));
        }
    }
    out.push_str("The supply loop impedance Ze and the earth electrode RA are planning values until you measure them (Check > Electrical inputs).");
    out
}
