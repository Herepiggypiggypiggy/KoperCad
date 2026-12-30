//! End to end: answers -> drive design -> module instances -> pages -> terminal and cable lists.
//!
//! The assembler is pure data in, pure data out. It never invents a motor: a motion whose motor
//! data is missing gets no design and a problem line instead.

use super::condition::{Context, Val};
use super::module_set::ModuleSet;
use super::naming::cable_name;
use super::pages::{BuildError, Page, Report, build_pages};
use super::profile::StandardProfile;
use super::resolve::{Instance, ProjectInput, ResolveError, resolve};
use novo_drive::sizing::drive_design::{
    Catalogue, Decision, DesignError, DriveInput, DriveKind, ExternalKind, MotorData, Role,
    RuleSet, apply_cable_drop, drive_design, external_design, supply_design,
};
use std::collections::{BTreeMap, BTreeSet};

/// The answers of one crane: wizard values plus the chosen motor of each motion.
#[derive(Debug, Clone, Default)]
pub struct CraneAnswers {
    pub values: Context,
    /// Motor data by motion (`bridge`, `crab`, `hoist`), from the catalogue pick.
    pub motors: BTreeMap<String, MotorData>,
}

#[derive(Debug, Clone, Default)]
pub struct Answers {
    /// Project-wide values.
    pub values: Context,
    pub cranes: Vec<CraneAnswers>,
    /// Number of the first crane of this project (0 or 1: the first crane).
    pub first_crane: u32,
}

/// The design of one motion of one crane.
#[derive(Debug, Clone, PartialEq)]
pub struct MotionDecision {
    pub crane: u32,
    pub motion: String,
    pub decision: Decision,
}

/// One allocated terminal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalEntry {
    pub crane: u32,
    pub strip: String,
    pub number: u32,
    pub func: String,
    pub page: u32,
    pub proposed: bool,
}

/// One numbered cable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CableEntry {
    pub crane: u32,
    pub name: String,
    pub class: String,
    pub cores: String,
    pub from: String,
    pub to: String,
    pub page: u32,
    pub screened: bool,
}

/// Everything the generator makes before the drawing texts.
#[derive(Debug, Clone, Default)]
pub struct CraneProject {
    pub instances: Vec<Instance>,
    pub pages: Vec<Page>,
    pub report: Report,
    pub decisions: Vec<MotionDecision>,
    pub terminals: Vec<TerminalEntry>,
    pub cables: Vec<CableEntry>,
    /// Things the engineer must look at (missing motor data, designs flagged to check).
    pub problems: Vec<String>,
    /// The commissioning checklist as Markdown; empty when the kit's checklist module is off.
    pub checklist: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum GenerateError {
    Resolve(ResolveError),
    Build(BuildError),
}

impl std::fmt::Display for GenerateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Resolve(e) => write!(f, "{e}"),
            Self::Build(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for GenerateError {}

fn text<'a>(ctx: &'a Context, key: &str) -> &'a str {
    match ctx.get(key) {
        Some(Val::Text(t)) => t,
        _ => "",
    }
}

/// A length or other plain number of the answers: a whole number is an integer, a decimal is kept
/// as its text. 0 when not given.
fn metres(ctx: &Context, key: &str) -> f64 {
    match ctx.get(key) {
        Some(Val::Int(n)) if *n > 0 => *n as f64,
        Some(Val::Text(t)) => t
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|x| *x > 0.0)
            .unwrap_or(0.0),
        _ => 0.0,
    }
}

fn int(ctx: &Context, key: &str) -> u32 {
    match ctx.get(key) {
        Some(Val::Int(n)) if *n > 0 => *n as u32,
        _ => 0,
    }
}

/// Drive kind of a motion from the resolved context; `None` for a hoist with its own controller.
fn drive_kind(ctx: &Context, motion: &str, notes: &mut Vec<String>) -> Option<DriveKind> {
    match text(ctx, &format!("drive.{motion}.kind")) {
        "1speed" => Some(DriveKind::OneSpeed),
        "vfd" => Some(DriveKind::FrequencyDrive),
        "main_fine" => {
            notes.push(format!(
                "{motion}: main and fine-lift motors are sized as single-speed motors, to check"
            ));
            Some(DriveKind::OneSpeed)
        }
        "feed_only" => None,
        _ => Some(DriveKind::TwoSpeed {
            separate_windings: text(ctx, &format!("motor.{motion}.winding")) != "single",
        }),
    }
}

/// Whether any of the additions on an existing control is switched on.
fn any_addition(ctx: &Context) -> bool {
    [
        "end_limits",
        "anticollision",
        "photocells",
        "lamps",
        "radio",
        "cable_reel",
        "estop_adapt",
        "load_display",
        "plc",
    ]
    .iter()
    .any(|k| matches!(ctx.get(&format!("addon.{k}")), Some(Val::Bool(true))))
}

/// Designs every motion of every crane.
fn design(
    resolved: &[Instance],
    answers: &Answers,
    rules: &RuleSet,
    cat: &Catalogue,
    problems: &mut Vec<String>,
) -> Vec<MotionDecision> {
    let mut out = Vec::new();
    for (i, crane) in answers.cranes.iter().enumerate() {
        let n = answers.first_crane.max(1) + i as u32;
        let Some(inst) = resolved.iter().find(|x| x.crane == n) else {
            continue;
        };
        // Additions on an existing control draw no drive of their own.
        if matches!(
            text(&inst.ctx, "crane.kind"),
            "addon" | "tandem_addon" | "extension"
        ) {
            if text(&inst.ctx, "crane.kind") == "addon" && !any_addition(&inst.ctx) {
                problems.push(format!(
                    "crane {n}: no addition chosen, the project would be empty"
                ));
            }
            continue;
        }
        for (motion, role) in [
            ("bridge", Role::BridgeTravel),
            ("crab", Role::CrabTravel),
            ("hoist", Role::Hoist),
        ] {
            let mut notes = Vec::new();
            let Some(kind) = drive_kind(&inst.ctx, motion, &mut notes) else {
                problems.push(format!(
                    "crane {n} {motion}: own controller, no design here"
                ));
                continue;
            };
            let Some(motor) = crane.motors.get(motion) else {
                problems.push(format!(
                    "crane {n} {motion}: motor data missing, not designed"
                ));
                continue;
            };
            let input = DriveInput {
                role,
                kind,
                motor: *motor,
                count: int(&inst.ctx, &format!("motors.{motion}.count")).max(1),
                prefer_large_frame: role == Role::Hoist || kind == DriveKind::FrequencyDrive,
                own_controller: false,
                brake_module: None,
                fixed: Vec::new(),
            };
            match drive_design(&input, rules, cat) {
                Ok(mut decision) => {
                    // The cable run of the motion: bridge and crab have their own, the hoist hangs
                    // on the crab cable plus the lift.
                    let length = match motion {
                        "bridge" => metres(&inst.ctx, "bridge.cable_m"),
                        "crab" => metres(&inst.ctx, "crab.cable_m"),
                        _ => {
                            let (c, l) = (
                                metres(&inst.ctx, "crab.cable_m"),
                                metres(&inst.ctx, "hoist.lift_m"),
                            );
                            if c > 0.0 && l > 0.0 { c + l } else { 0.0 }
                        }
                    };
                    let setting = decision
                        .get("protection_setting_a")
                        .or_else(|| decision.get("feed_breaker_setting_a"))
                        .and_then(|i| i.number)
                        .unwrap_or(0.0);
                    apply_cable_drop(&mut decision, setting, length, rules);
                    for item in decision.to_check() {
                        problems.push(format!(
                            "crane {n} {motion}: {} to check ({})",
                            item_label(item.key),
                            item.reason
                        ));
                    }
                    // Without it the slow winding has no protection figure: never "no problems".
                    if matches!(kind, DriveKind::TwoSpeed { .. })
                        && !motor.current_slow_a.is_some_and(|a| a > 0.0)
                    {
                        problems.push(format!(
                            "crane {n} {motion}: slow-speed current to check (not given, the slow winding is not sized)"
                        ));
                    }
                    out.push(MotionDecision {
                        crane: n,
                        motion: motion.to_owned(),
                        decision,
                    });
                }
                Err(DesignError::NoMotors | DesignError::UnknownMotorCurrent) => {
                    problems.push(format!(
                        "crane {n} {motion}: motor current unknown, not designed"
                    ));
                }
            }
            problems.extend(notes.into_iter().map(|t| format!("crane {n} {t}")));
        }
    }
    out
}

/// The load power of external device `n`: a whole number, or the decimal text of a fractional kW.
fn power_kw(ctx: &Context, n: u32) -> Option<f64> {
    match ctx.get(&format!("ext.{n}.power_kw")) {
        Some(Val::Int(i)) => Some(*i as f64),
        Some(Val::Text(t)) => t.trim().parse().ok(),
        _ => None,
    }
}

/// Designs the external devices of every crane (one decision per device, motion `ext<n>`) and
/// says what the engineer has to look at: a device on a hoist unit the crane does not have,
/// devices beyond the most a crane carries, a current above what the socket carries.
fn design_external(
    resolved: &[Instance],
    rules: &RuleSet,
    cat: &Catalogue,
    problems: &mut Vec<String>,
) -> Vec<MotionDecision> {
    let mut out = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for inst in resolved {
        if !seen.insert(inst.crane) {
            continue;
        }
        let ctx = &inst.ctx;
        let crane = inst.crane;
        let dropped = int(ctx, "ext.dropped");
        if dropped > 0 {
            problems.push(format!(
                "crane {crane}: {dropped} external device(s) beyond the most a crane carries are not drawn"
            ));
        }
        let units = int(ctx, "hoist_units").max(1);
        for n in 1..=int(ctx, "ext.count") {
            let unit = int(ctx, &format!("ext.{n}.unit")).max(1);
            if unit > units {
                problems.push(format!(
                    "crane {crane} external device {n}: hoist unit {unit}, the crane has {units}: not drawn"
                ));
                continue;
            }
            let Some(kind) = ExternalKind::from_row(text(ctx, &format!("ext.{n}.kind"))) else {
                problems.push(format!(
                    "crane {crane} external device {n}: kind not known, not designed"
                ));
                continue;
            };
            let Some(kw) = power_kw(ctx, n) else {
                problems.push(format!(
                    "crane {crane} external device {n}: power missing, not designed"
                ));
                continue;
            };
            match external_design(kind, kw, rules, cat) {
                Ok(decision) => {
                    for item in decision.to_check() {
                        problems.push(format!(
                            "crane {crane} external device {n}: {} to check ({})",
                            item_label(item.key),
                            item.reason
                        ));
                    }
                    if kind == ExternalKind::Socket230
                        && text(ctx, &format!("ext.{n}.rcd")) == "none"
                    {
                        problems.push(format!(
                            "crane {crane} external device {n}: a 230 V socket without a 30 mA residual-current device"
                        ));
                    }
                    out.push(MotionDecision {
                        crane,
                        motion: format!("ext{n}"),
                        decision,
                    });
                }
                Err(_) => problems.push(format!(
                    "crane {crane} external device {n}: power must be above zero, not designed"
                )),
            }
        }
    }
    out
}

/// Writes the designed ratings into the notes of the breakers of the external-device pages.
fn annotate_external(pages: &mut [Page], decisions: &[MotionDecision]) {
    for page in pages.iter_mut().filter(|p| p.module.starts_with("ext.")) {
        let Some(d) = decisions
            .iter()
            .find(|d| d.crane == page.crane && d.motion == format!("ext{}", page.n))
        else {
            continue;
        };
        let num = |k: &str| d.decision.get(k).and_then(|i| i.number);
        let wire = num("wire_mm2")
            .map(|w| format!(", wire {w} mm2"))
            .unwrap_or_default();
        let load = d
            .decision
            .get("load_current_a")
            .map(|i| format!("load {}", i.text))
            .unwrap_or_default();
        for dev in &mut page.devices {
            let note = match dev.id.as_str() {
                "Q16" | "QF" | "QG" => d
                    .decision
                    .get("breaker")
                    .map(|b| format!("{}, {load}{wire}", b.text)),
                "Q32" => {
                    num("cabinet_breaker_a").map(|a| format!("cabinet breaker {a} A, {load}{wire}"))
                }
                "QR32" => num("socket_box_breaker_a")
                    .map(|a| format!("socket-box breaker {a} A with 30 mA device")),
                "QM2" => d.decision.get("primary_breaker").map(|b| {
                    format!(
                        "{}, set to {}",
                        b.text,
                        d.decision
                            .get("primary_setting_a")
                            .map_or("", |i| i.text.as_str())
                    )
                }),
                "TR" => d
                    .decision
                    .get("transformer_va")
                    .map(|t| format!("at least {}", t.text)),
                "QS2" => d
                    .decision
                    .get("secondary_breaker")
                    .map(|b| format!("{}, {load}", b.text)),
                _ => None,
            };
            if let Some(note) = note {
                dev.note = note;
            }
        }
    }
}

/// Numbers the terminals of each strip per crane in page order, and the cables per class.
fn lists(pages: &[Page], profile: &StandardProfile) -> (Vec<TerminalEntry>, Vec<CableEntry>) {
    let mut terms = Vec::new();
    let mut cables = Vec::new();
    let mut tn: BTreeMap<(u32, String), u32> = BTreeMap::new();
    let mut cn: BTreeMap<(u32, String), u32> = BTreeMap::new();
    for p in pages {
        for t in &p.terminals {
            let strip = format!("-{}", t.strip.trim_start_matches('-'));
            let k = tn.entry((p.crane, strip.clone())).or_insert(0);
            *k += 1;
            terms.push(TerminalEntry {
                crane: p.crane,
                strip,
                number: *k,
                func: t.func.clone(),
                page: p.number,
                proposed: t.proposed,
            });
        }
        for c in &p.cables {
            let k = cn.entry((p.crane, c.class.clone())).or_insert(0);
            *k += 1;
            cables.push(CableEntry {
                crane: p.crane,
                name: cable_name(&c.class, *k, profile).unwrap_or_default(),
                class: c.class.clone(),
                cores: c.cores.clone(),
                from: c.from.clone(),
                to: c.to.clone(),
                page: p.number,
                screened: c.screened,
            });
        }
    }
    (terms, cables)
}

/// Runs the whole chain for the answers.
pub fn generate(
    set: &ModuleSet,
    profile: &StandardProfile,
    rules: &RuleSet,
    cat: &Catalogue,
    answers: &Answers,
) -> Result<CraneProject, GenerateError> {
    let input = ProjectInput {
        values: answers.values.clone(),
        cranes: answers.cranes.iter().map(|c| c.values.clone()).collect(),
        first_crane: answers.first_crane,
    };
    let instances = resolve(set, &input).map_err(GenerateError::Resolve)?;
    let mut problems = Vec::new();
    let mut decisions = design(&instances, answers, rules, cat, &mut problems);
    decisions.extend(design_external(&instances, rules, cat, &mut problems));
    // The supply side carries every motion of a crane at once.
    let mut supply = Vec::new();
    for crane in decisions.iter().map(|d| d.crane).collect::<BTreeSet<_>>() {
        let settings: Vec<f64> = decisions
            .iter()
            .filter(|d| {
                d.crane == crane && matches!(d.motion.as_str(), "bridge" | "crab" | "hoist")
            })
            .filter_map(|d| {
                d.decision
                    .get("protection_setting_a")
                    .or_else(|| d.decision.get("feed_breaker_setting_a"))
                    .and_then(|i| i.number)
            })
            .collect();
        if !settings.is_empty() {
            supply.push(MotionDecision {
                crane,
                motion: "supply".to_owned(),
                decision: supply_design(
                    &settings,
                    instances
                        .iter()
                        .find(|x| x.crane == crane)
                        .map_or(0.0, |x| metres(&x.ctx, "supply.cable_m")),
                    rules,
                ),
            });
        }
    }
    decisions.extend(supply);
    let (mut pages, report) =
        build_pages(set, profile, &instances).map_err(GenerateError::Build)?;
    annotate_external(&mut pages, &decisions);
    for (name, page) in &report.unpaired {
        problems.push(format!(
            "interruption point {name} on page {page} has no partner"
        ));
    }
    for (name, page) in &report.same_page {
        problems.push(format!(
            "interruption pair {name} sits on one page ({page})"
        ));
    }
    let (terminals, cables) = lists(&pages, profile);
    let mut project = CraneProject {
        checklist: String::new(),
        instances,
        pages,
        report,
        decisions,
        terminals,
        cables,
        problems,
    };
    project.checklist = super::report::checklist_markdown(set, &project);
    Ok(project)
}

/// A decision's key in words, for a message a person reads.
fn item_label(key: &str) -> String {
    match key {
        "protection_type" => "motor protection".to_owned(),
        "wire_mm2" => "wire section".to_owned(),
        _ => key
            .trim_end_matches("_mm2")
            .trim_end_matches("_a")
            .replace('_', " "),
    }
}
