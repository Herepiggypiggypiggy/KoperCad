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
    Catalogue, Decision, DesignError, DriveInput, DriveKind, MotorData, Role, RuleSet, drive_design,
};
use novo_drive::sizing::outlet::{Outlet, OutletKind, Rcd, outlet_design};
use std::collections::BTreeMap;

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
        let additions_only = matches!(text(&inst.ctx, "crane.kind"), "addon" | "tandem_addon");
        if additions_only {
            if text(&inst.ctx, "crane.kind") == "addon" && !any_addition(&inst.ctx) {
                problems.push(format!(
                    "crane {n}: no addition chosen, the project would be empty"
                ));
            }
            outlets(inst, n, rules, cat, problems, &mut out);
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
                Ok(decision) => {
                    for item in decision.to_check() {
                        problems.push(format!(
                            "crane {n} {motion}: {} to check ({})",
                            item.key, item.reason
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
        outlets(inst, n, rules, cat, problems, &mut out);
    }
    out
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

fn float(ctx: &Context, key: &str) -> Option<f64> {
    match ctx.get(key) {
        Some(Val::Int(i)) => Some(*i as f64),
        Some(Val::Text(t)) => t.trim().replace(',', ".").parse().ok(),
        _ => None,
    }
}

/// Sizes the external devices (sockets on a cable reel) of one crane. Row `n` of the wizard table
/// arrives as `ext.<n>.kind`, `ext.<n>.power_kw` and `ext.<n>.rcd`. Only devices on this crane's
/// units are designed; the decision is stored under the motion name `ext<n>`.
fn outlets(
    inst: &Instance,
    n: u32,
    rules: &RuleSet,
    cat: &Catalogue,
    problems: &mut Vec<String>,
    out: &mut Vec<MotionDecision>,
) {
    for row in 1..=int(&inst.ctx, "ext.count") {
        let key = |c: &str| format!("ext.{row}.{c}");
        let Some(kind) = OutletKind::parse(text(&inst.ctx, &key("kind"))) else {
            problems.push(format!(
                "crane {n} external device {row}: kind not known, not designed"
            ));
            continue;
        };
        let power_kw = float(&inst.ctx, &key("power_kw")).unwrap_or(0.0);
        let outlet = Outlet {
            kind,
            power_kw,
            rcd: Rcd::parse(text(&inst.ctx, &key("rcd"))),
        };
        match outlet_design(&outlet, rules, cat) {
            Ok(decision) => {
                for item in decision.to_check() {
                    problems.push(format!(
                        "crane {n} external device {row}: {} to check ({})",
                        item.key, item.reason
                    ));
                }
                out.push(MotionDecision {
                    crane: n,
                    motion: format!("ext{row}"),
                    decision,
                });
            }
            Err(_) => problems.push(format!(
                "crane {n} external device {row}: power missing, not designed"
            )),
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
    let decisions = design(&instances, answers, rules, cat, &mut problems);
    let (pages, report) = build_pages(set, profile, &instances).map_err(GenerateError::Build)?;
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
    Ok(CraneProject {
        instances,
        pages,
        report,
        decisions,
        terminals,
        cables,
        problems,
    })
}
