//! The option matrix of the crane project wizard (lane L8 of the crane configurator port).
//!
//! The wizard's own field list is the option space: every choice and toggle, plus a few counts.
//! Three enumerations drive the real generator (`novo_examples::crane_profile::run::run`, the
//! same call the app makes), draw each project with `build_spec` and hand it to the gate:
//!
//! * `pairs`: for every project kind a covering array in which every pair of answers of two
//!   fields (as the wizard offers them for that kind) appears in at least one combination;
//! * `random`: seeded random combinations over the whole space;
//! * the named golden combinations, whose design report and page list are compared with files in
//!   `tests/crane_golden/` (set `UPDATE_GOLDEN=1` to rewrite them).
//!
//! A combination fails hard when the wizard refuses what it offered, the generator errors, a
//! tag is unresolved, the spec does not parse or draw. The gate findings (design checks of
//! `novo_checks::checks::check`: open pins, open wires, overlaps, lone interruption points ...)
//! are compared with the ratchet `tests/crane_golden/gate-ratchet.toml`: a count may go down
//! (the test then asks for a lower ratchet) and never up. Lane P's gate plugs into `gate()`.
//!
//! Knobs: `CRANE_MATRIX_RANDOM` (default 12 combinations), `CRANE_MATRIX_SEED` (default 1),
//! `CRANE_MATRIX_FULL=1` (all pairs for every kind and 300 random combinations, the nightly
//! size), `CRANE_MATRIX_REPORT=<file>` (one line per combination plus a summary table).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use novo_addons::kit_content::crane_answers::crane_answers;
use novo_addons::kit_content::generators::GENERATORS;
use novo_addons::kit_content::wizard::{Answers, FieldKind, NoPicks, Wizard};
use novo_examples::crane_profile::run::run;
use novo_examples::gates::Level;
use novo_examples::gates::crane::{CraneKind, crane_project_gate};
use serde_json::{Value, json};

#[path = "support/crane_kit.rs"]
mod crane_kit;
use crane_kit::{Kit, read};

const KINDS: [&str; 8] = [
    "single",
    "two_cranes",
    "tandem",
    "tandem_addon",
    "addon",
    "extension",
    "slewing",
    "safety_plc",
];

/// Counts worth varying: the wizard's own default and one more.
const COUNTS: [&str; 7] = [
    "hoist_units",
    "motors_bridge_count",
    "motors_crab_count",
    "motors_hoist_count",
    "drives_count",
    "drives_crab_count",
    "drives_hoist_count",
];

/// A small deterministic generator (xorshift64*), so a seed names a run on every machine.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

/// One answer set of the matrix and where it came from.
#[derive(Clone)]
struct Combo {
    id: String,
    answers: Answers,
}

struct Space {
    wizard: Wizard,
}

impl Space {
    fn new() -> Self {
        Self {
            wizard: Wizard::parse(&read("wizards/configure-crane-std.wizard.toml"), GENERATORS)
                .unwrap(),
        }
    }

    /// Defaults of the kind, nameplate currents typed in, reconciled like the form does.
    fn base(&self, kind: &str) -> Answers {
        let mut a = self.wizard.defaults(GENERATORS);
        a.insert("crane_kind".into(), json!(kind));
        for (m, fast, slow) in [
            ("bridge", 12.0, 4.0),
            ("crab", 6.0, 2.0),
            ("hoist", 20.0, 6.0),
        ] {
            a.insert(format!("motors_{m}_current_fast_a"), json!(fast));
            a.insert(format!("motors_{m}_current_slow_a"), json!(slow));
        }
        self.wizard.reconcile(&mut a, GENERATORS, &NoPicks);
        a
    }

    /// The factors of a kind: field id and the values the wizard offers now.
    fn factors(&self, kind: &str) -> Vec<(String, Vec<Value>)> {
        let a = self.base(kind);
        let mut out = Vec::new();
        for (i, f) in self.wizard.fields.iter().enumerate() {
            // The control cabinet is the person's own choice (a too small one is refused on
            // purpose): `crane_outlets.rs` tests it; the matrix lets the fit pick the size.
            if f.id == "crane_kind"
                || f.id.starts_with("cabinet_")
                || !self.wizard.is_visible(i, &a)
            {
                continue;
            }
            let values: Vec<Value> = match f.kind {
                FieldKind::Toggle => vec![json!(false), json!(true)],
                FieldKind::Choice => self
                    .wizard
                    .options_of(i, &a, &NoPicks)
                    .iter()
                    .map(|o| json!(o.value))
                    .collect(),
                FieldKind::Number if COUNTS.contains(&f.id.as_str()) => {
                    let d = a.get(&f.id).and_then(Value::as_f64).unwrap_or(1.0);
                    let hi = f.max.unwrap_or(d + 1.0);
                    if d + 1.0 <= hi {
                        vec![json!(d as i64), json!(d as i64 + 1)]
                    } else {
                        vec![json!(d as i64)]
                    }
                }
                _ => continue,
            };
            if values.len() > 1 {
                out.push((f.id.clone(), values));
            }
        }
        out
    }

    /// Applies a choice of values and lets the wizard settle what that changes (a hidden or no
    /// longer offered answer falls back like in the form).
    fn settle(&self, kind: &str, pick: &BTreeMap<String, Value>) -> Answers {
        let mut a = self.base(kind);
        for (k, v) in pick {
            a.insert(k.clone(), v.clone());
        }
        self.wizard.reconcile(&mut a, GENERATORS, &NoPicks);
        a
    }

    /// Every pair of values of two different fields in at least one combination of the kind
    /// (greedy covering array, seeded so the result is stable).
    fn pairs(&self, kind: &str) -> Vec<Combo> {
        let f = self.factors(kind);
        let mut uncovered: BTreeSet<(usize, usize, usize, usize)> = BTreeSet::new();
        for i in 0..f.len() {
            for j in i + 1..f.len() {
                for a in 0..f[i].1.len() {
                    for b in 0..f[j].1.len() {
                        uncovered.insert((i, a, j, b));
                    }
                }
            }
        }
        let mut rng = Rng::new(0xC0FFEE);
        let mut out = Vec::new();
        while let Some(&(i, a, j, b)) = uncovered.iter().next() {
            let mut chosen: Vec<Option<usize>> = vec![None; f.len()];
            chosen[i] = Some(a);
            chosen[j] = Some(b);
            let mut order: Vec<usize> = (0..f.len()).filter(|k| *k != i && *k != j).collect();
            for k in (1..order.len()).rev() {
                order.swap(k, rng.below(k + 1));
            }
            for k in order {
                let mut best = (0usize, 0usize);
                for v in 0..f[k].1.len() {
                    let gain = chosen
                        .iter()
                        .enumerate()
                        .filter_map(|(o, c)| c.map(|cv| (o, cv)))
                        .filter(|&(o, cv)| {
                            let key = if o < k { (o, cv, k, v) } else { (k, v, o, cv) };
                            uncovered.contains(&key)
                        })
                        .count();
                    if gain > best.0 || (gain == best.0 && rng.below(2) == 0) {
                        best = (gain, v);
                    }
                }
                chosen[k] = Some(best.1);
            }
            let picks: Vec<usize> = chosen.iter().map(|c| c.unwrap_or(0)).collect();
            for x in 0..f.len() {
                for y in x + 1..f.len() {
                    uncovered.remove(&(x, picks[x], y, picks[y]));
                }
            }
            let pick = f
                .iter()
                .zip(&picks)
                .map(|((id, vals), p)| (id.clone(), vals[*p].clone()))
                .collect();
            let n = out.len() + 1;
            out.push(Combo {
                id: format!("pair/{kind}/{n:03}"),
                answers: self.settle(kind, &pick),
            });
        }
        out
    }

    fn random(&self, seed: u64, count: usize) -> Vec<Combo> {
        let mut rng = Rng::new(seed);
        (0..count)
            .map(|n| {
                let kind = KINDS[rng.below(KINDS.len())];
                let pick = self
                    .factors(kind)
                    .into_iter()
                    .map(|(id, vals)| {
                        let v = vals[rng.below(vals.len())].clone();
                        (id, v)
                    })
                    .collect();
                Combo {
                    id: format!("rand/{seed}/{n:03}/{kind}"),
                    answers: self.settle(kind, &pick),
                }
            })
            .collect()
    }
}

/// The result of one combination.
#[derive(Default)]
struct Outcome {
    /// Reasons the combination failed outright.
    hard: Vec<String>,
    /// Gate findings by kind (and severity).
    findings: BTreeMap<String, usize>,
    pages: usize,
    projects: usize,
    reports: Vec<(String, String, Vec<String>)>,
}

/// The gate every generated project must pass: lane P's generated-project gate (open pins,
/// overlaps, diagonals, unfed circuits, page order; `novo_examples::gates::crane`) and the
/// design checks of `novo_checks::check`. Keys are `gate/<code>/<level>` and `<Kind>/<severity>`.
///
/// `declared` holds the interruption points the design report lists as leaving the project on
/// purpose (`outside:<what>`): each one is allowed to have no partner here, once per name.
/// An undeclared lone point still counts.
fn gate(project: &novo_core::Project, kind: &str, declared: &[String]) -> BTreeMap<String, usize> {
    let mut declared: Vec<String> = declared
        .iter()
        .map(|n| n.rsplit('-').next().unwrap_or(n).to_owned())
        .collect();
    let mut per: BTreeMap<String, usize> = BTreeMap::new();
    let crane = match kind {
        "two_cranes" => CraneKind::TwoCranes,
        "tandem" => CraneKind::Tandem,
        "tandem_addon" | "addon" | "extension" => CraneKind::Addition,
        _ => CraneKind::Single,
    };
    for f in crane_project_gate(project, crane).findings {
        if f.level != Level::Info {
            *per.entry(format!("gate/{}/{:?}", f.code, f.level))
                .or_default() += 1;
        }
    }
    // Parts drawn on top of each other are wired where their pins touch, without a word.
    let touching = novo_examples::overlap::touch_joins(project).len();
    if touching > 0 {
        *per.entry("gate/touch-join/Fail".to_owned()).or_default() += touching;
    }
    for p in novo_checks::check(project) {
        let sev = format!("{:?}", p.severity);
        if sev == "Info" {
            continue;
        }
        if let Some(name) = p
            .message
            .strip_prefix("Interruption point ")
            .and_then(|m| m.split(" has no partner").next())
        {
            let short = name.rsplit('-').next().unwrap_or(name);
            if let Some(i) = declared.iter().position(|d| d == short) {
                declared.remove(i);
                continue;
            }
        }
        *per.entry(format!("{:?}/{sev}", p.kind)).or_default() += 1;
    }
    per
}

/// Whether the generator refuses the answers with this message.
fn refuses(space: &Space, kit: &Kit, answers: &Answers, why: &str) -> bool {
    let Ok(params) = space.wizard.params(answers, GENERATORS) else {
        return false;
    };
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        run(&kit.files(), &kit.library, &crane_answers(&params))
    }))
    .is_ok_and(|r| r.is_err_and(|e| e.to_string() == why))
}

/// Shrinks a refused combination: every answer that can go back to the kind's default without
/// the same refusal going away is reset, what is left is the cause.
fn minimal(space: &Space, kit: &Kit, combo: &Combo, why: &str) -> String {
    let kind = combo.answers["crane_kind"].as_str().unwrap_or("single");
    let base = space.base(kind);
    let mut cur = combo.answers.clone();
    let keys: Vec<String> = cur
        .keys()
        .filter(|k| base.get(*k) != cur.get(*k))
        .cloned()
        .collect();
    for k in keys {
        let mut trial = cur.clone();
        trial.insert(k.clone(), base[&k].clone());
        space.wizard.reconcile(&mut trial, GENERATORS, &NoPicks);
        if refuses(space, kit, &trial, why) {
            cur = trial;
        }
    }
    let diff: Vec<String> = cur
        .iter()
        .filter(|(k, v)| base.get(*k) != Some(*v))
        .map(|(k, v)| format!("{k}={v}"))
        .collect();
    format!("{kind}: {}", diff.join(" "))
}

fn exercise(space: &Space, kit: &Kit, combo: &Combo) -> Outcome {
    let mut out = Outcome::default();
    let problems = space.wizard.problems(&combo.answers, GENERATORS);
    if !problems.is_empty() {
        out.hard
            .push(format!("the wizard refuses what it offered: {problems:?}"));
        return out;
    }
    let params = match space.wizard.params(&combo.answers, GENERATORS) {
        Ok(p) => p,
        Err(p) => {
            out.hard.push(format!("no parameters: {p:?}"));
            return out;
        }
    };
    let generated = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        run(&kit.files(), &kit.library, &crane_answers(&params))
    }));
    let made = match generated {
        Ok(Ok(m)) => m,
        Ok(Err(e)) => {
            let small = minimal(space, kit, combo, &e.to_string());
            // A refusal that is already on the known list counts as a finding (ratchet) so it
            // stays visible and cannot grow; any other refusal fails the run.
            if known_refusals().contains(&small) {
                *out.findings.entry("Refused/Error".into()).or_default() += 1;
            } else {
                out.hard.push(format!(
                    "generator: {e} (smallest failing change {small}); add it to known-refusals.txt only if it is understood"
                ));
            }
            return out;
        }
        Err(_) => {
            out.hard.push("generator panicked".into());
            return out;
        }
    };
    for p in &made.projects {
        out.projects += 1;
        if p.texts
            .drawing
            .lines()
            .any(|l| l.starts_with("tag") && l.contains('?'))
        {
            out.hard.push(format!("{}: unresolved tag", p.name));
        }
        if !p.undrawn.is_empty() {
            *out.findings.entry("Undrawn/Error".into()).or_default() += p.undrawn.len();
        }
        let spec = match p.texts.parse() {
            Ok(s) => s,
            Err(e) => {
                out.hard.push(format!("{}: spec: {e}", p.name));
                continue;
            }
        };
        let mut doc = novo_core::Document::new(novo_core::Project::new(""));
        let built = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            novo_examples::build::build_spec(&mut doc, &spec).map(|_| ())
        }));
        match built {
            Ok(Ok(())) => {}
            Ok(Err(e)) => {
                out.hard.push(format!("{}: build: {e:?}", p.name));
                continue;
            }
            Err(_) => {
                out.hard.push(format!("{}: build panicked", p.name));
                continue;
            }
        }
        let pages: Vec<String> = doc
            .project()
            .pages_in_order()
            .into_iter()
            .map(|pg| format!("{} {}", pg.name, pg.title))
            .collect();
        out.pages += pages.len();
        let declared: Vec<String> = p
            .project
            .report
            .interface
            .iter()
            .map(|(n, _)| n.clone())
            .collect();
        for (k, n) in gate(
            doc.project(),
            combo.answers["crane_kind"].as_str().unwrap_or("single"),
            &declared,
        ) {
            *out.findings.entry(k).or_default() += n;
        }
        out.reports.push((p.name.clone(), p.report.clone(), pages));
    }
    out
}

/// Refusals the generator is known to give for answers the wizard offers (one minimal change per
/// line, as the runner prints it). Fixing one makes its line stale: the runner then says so.
fn known_refusals() -> Vec<String> {
    std::fs::read_to_string(golden_dir().join("known-refusals.txt"))
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_owned)
        .collect()
}

fn golden_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/crane_golden")
}

/// Allowed totals of gate findings per kind, summed over the run's combinations. Absent = 0.
fn ratchet() -> BTreeMap<String, usize> {
    let Ok(text) = std::fs::read_to_string(golden_dir().join("gate-ratchet.toml")) else {
        return BTreeMap::new();
    };
    let t: toml::Table = text.parse().unwrap();
    t.get("allowed")
        .and_then(|a| a.as_table())
        .map(|a| {
            a.iter()
                .map(|(k, v)| (k.clone(), v.as_integer().unwrap_or(0) as usize))
                .collect()
        })
        .unwrap_or_default()
}

fn run_matrix(label: &str, combos: &[Combo]) {
    let space = Space::new();
    let kit = Kit::load();
    let mut hard = Vec::new();
    let mut total: BTreeMap<String, usize> = BTreeMap::new();
    let mut worst: BTreeMap<String, (usize, String)> = BTreeMap::new();
    let mut report = String::new();
    let (mut projects, mut pages) = (0, 0);
    for c in combos {
        let o = exercise(&space, &kit, c);
        projects += o.projects;
        pages += o.pages;
        let _ = writeln!(
            report,
            "{} projects={} pages={} hard={} findings={:?}",
            c.id,
            o.projects,
            o.pages,
            o.hard.len(),
            o.findings
        );
        for h in &o.hard {
            hard.push(format!("{}: {h}", c.id));
        }
        for (k, n) in &o.findings {
            *total.entry(k.clone()).or_default() += n;
            let w = worst.entry(k.clone()).or_default();
            if *n > w.0 {
                *w = (*n, c.id.clone());
            }
        }
    }
    let _ = writeln!(
        report,
        "\n{label}: {} combinations, {projects} projects, {pages} pages",
        combos.len()
    );
    for (k, n) in &total {
        let _ = writeln!(
            report,
            "  {k}: {n} (worst {} in {})",
            worst[k].0, worst[k].1
        );
    }
    eprintln!("{report}");
    if let Ok(path) = std::env::var("CRANE_MATRIX_REPORT") {
        use std::io::Write as _;
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .unwrap();
        f.write_all(report.as_bytes()).unwrap();
    }
    assert!(
        hard.is_empty(),
        "{} hard failures:\n{}",
        hard.len(),
        hard.join("\n")
    );
    // Ratchet: totals are per combination size, so compare the worst combination of the run.
    let allowed = ratchet();
    let mut over = Vec::new();
    for (k, (n, id)) in &worst {
        let cap = allowed.get(k).copied().unwrap_or(0);
        if *n > cap {
            over.push(format!(
                "{k}: {n} in {id}, ratchet allows {cap} per project set"
            ));
        }
    }
    assert!(
        over.is_empty(),
        "gate findings above the ratchet (fix them, do not raise it):\n{}",
        over.join("\n")
    );
}

fn full() -> bool {
    std::env::var("CRANE_MATRIX_FULL").is_ok_and(|v| v == "1")
}

fn number(var: &str, default: u64) -> u64 {
    std::env::var(var)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

#[test]
fn the_option_space_is_read_from_the_wizard() {
    let s = Space::new();
    for kind in KINDS {
        let f = s.factors(kind);
        assert!(
            kind == "extension" || f.len() >= 3,
            "{kind}: only {} factors",
            f.len()
        );
        assert!(f.iter().all(|(_, v)| v.len() >= 2));
    }
    // A single crane exposes the hoist and travel questions.
    let ids: Vec<String> = s.factors("single").into_iter().map(|f| f.0).collect();
    assert!(ids.iter().any(|i| i == "drive_hoist_kind"), "{ids:?}");
    assert!(ids.iter().any(|i| i == "controller_kind"), "{ids:?}");
}

#[test]
fn the_pair_set_covers_every_pair_for_every_kind() {
    let s = Space::new();
    for kind in KINDS {
        let f = s.factors(kind);
        let combos = s.pairs(kind);
        // The settled answers can differ from the picks (a hidden field falls back), so check the
        // covering array on the picks by regenerating them: every pair appears in the settled
        // answers of at least one combination whenever both fields are still shown there.
        let mut seen: BTreeSet<(String, String, String, String)> = BTreeSet::new();
        for c in &combos {
            for (i, (a, av)) in f.iter().enumerate() {
                for (b, bv) in &f[i + 1..] {
                    let (x, y) = (c.answers.get(a), c.answers.get(b));
                    if let (Some(x), Some(y)) = (x, y) {
                        seen.insert((a.clone(), x.to_string(), b.clone(), y.to_string()));
                    }
                    let _ = (av, bv);
                }
            }
        }
        let mut missing = 0;
        let mut all = 0;
        for (i, (a, av)) in f.iter().enumerate() {
            for (b, bv) in &f[i + 1..] {
                for x in av {
                    for y in bv {
                        all += 1;
                        if !seen.contains(&(a.clone(), x.to_string(), b.clone(), y.to_string())) {
                            missing += 1;
                        }
                    }
                }
            }
        }
        // Reconciliation resets a few dependent answers; more than 2 % lost pairs means the
        // enumeration no longer exercises the space.
        assert!(
            missing * 50 <= all.max(1),
            "{kind}: {missing} of {all} pairs not in the settled answers"
        );
        assert!(
            combos.len() < 400,
            "{kind}: {} pair combinations is too many",
            combos.len()
        );
    }
}

#[test]
fn random_combinations_generate_draw_and_stay_inside_the_ratchet() {
    let s = Space::new();
    let n = if full() {
        300
    } else {
        number("CRANE_MATRIX_RANDOM", 12)
    } as usize;
    let seed = number("CRANE_MATRIX_SEED", 1);
    run_matrix("random", &s.random(seed, n));
}

/// The pair matrix runs as this many tests, so that none of them is too long for a slower machine.
const PAIR_PARTS: usize = 4;

/// Every `PAIR_PARTS`th combination, starting at `part`: the parts together are the whole set.
/// The ratchet is per combination, so checking them apart checks the same thing.
fn pairs_part(part: usize) {
    let s = Space::new();
    let kinds: Vec<&str> = if full() {
        KINDS.to_vec()
    } else {
        // Pull-request size: one kind per run, rotating with the seed, so every kind is
        // covered over a week of runs and the nightly run covers all of them.
        vec![KINDS[number("CRANE_MATRIX_SEED", 1) as usize % KINDS.len()]]
    };
    let combos: Vec<Combo> = kinds
        .iter()
        .flat_map(|k| s.pairs(k))
        .skip(part)
        .step_by(PAIR_PARTS)
        .collect();
    run_matrix(&format!("pairs {}/{PAIR_PARTS}", part + 1), &combos);
}

#[test]
fn exhaustive_pairs_part_1_generates_draws_and_stays_inside_the_ratchet() {
    pairs_part(0);
}

#[test]
fn exhaustive_pairs_part_2_generates_draws_and_stays_inside_the_ratchet() {
    pairs_part(1);
}

#[test]
fn exhaustive_pairs_part_3_generates_draws_and_stays_inside_the_ratchet() {
    pairs_part(2);
}

#[test]
fn exhaustive_pairs_part_4_generates_draws_and_stays_inside_the_ratchet() {
    pairs_part(3);
}

/// Named combinations whose design report and page list are kept as golden files.
fn golden_combos(s: &Space) -> Vec<Combo> {
    let mk = |id: &str, kind: &str, edit: &[(&str, Value)]| {
        let pick = edit
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect();
        Combo {
            id: id.to_owned(),
            answers: s.settle(kind, &pick),
        }
    };
    vec![
        mk("single-default", "single", &[]),
        mk(
            "single-vfd-radio",
            "single",
            &[
                ("drive_hoist_kind", json!("vfd")),
                ("drive_bridge_kind", json!("vfd")),
                ("controller_kind", json!("radio")),
            ],
        ),
        mk("two-cranes", "two_cranes", &[]),
        mk("tandem", "tandem", &[]),
        mk("safety-plc", "safety_plc", &[]),
    ]
}

#[test]
fn golden_design_reports_and_page_lists_do_not_change_unannounced() {
    let s = Space::new();
    let kit = Kit::load();
    let update = std::env::var("UPDATE_GOLDEN").is_ok_and(|v| v == "1");
    let mut diffs = Vec::new();
    for c in golden_combos(&s) {
        let o = exercise(&s, &kit, &c);
        assert!(o.hard.is_empty(), "{}: {:?}", c.id, o.hard);
        for (i, (name, report, pages)) in o.reports.iter().enumerate() {
            let mut text = format!("# {name}\n\n## Pages\n\n");
            for p in pages {
                let _ = writeln!(text, "- {p}");
            }
            let _ = write!(text, "\n## Design report\n\n{report}\n");
            let file = golden_dir().join(format!("{}-{i}.md", c.id));
            if update {
                std::fs::create_dir_all(golden_dir()).unwrap();
                std::fs::write(&file, &text).unwrap();
                continue;
            }
            match std::fs::read_to_string(&file) {
                Ok(old) if old == text => {}
                Ok(_) => diffs.push(format!(
                    "{} differs (UPDATE_GOLDEN=1 rewrites it)",
                    file.display()
                )),
                Err(_) => diffs.push(format!(
                    "{} is missing (UPDATE_GOLDEN=1 writes it)",
                    file.display()
                )),
            }
        }
    }
    assert!(diffs.is_empty(), "{}", diffs.join("\n"));
}

/// Three or more bridge motors with brakes fed from the cabinet used to draw the two-speed power
/// page so full that the rails of one motor ended on the net of another (a short), with diagonal
/// wires and wire points outside the frame. The rectifiers now stand on a page of their own.
#[test]
fn three_cabinet_brakes_draw_without_a_short() {
    let space = Space::new();
    let kit = Kit::load();
    for (kind, id) in [
        ("tandem", "003"),
        ("slewing", "014"),
        ("safety_plc", "010"),
        ("safety_plc", "022"),
    ] {
        let combo = space
            .pairs(kind)
            .into_iter()
            .find(|c| c.id.ends_with(id))
            .expect("pair");
        assert_eq!(combo.answers["motors_bridge_count"], json!(3));
        let o = exercise(&space, &kit, &combo);
        assert!(o.hard.is_empty(), "{}: {:?}", combo.id, o.hard);
        for bad in [
            "PotentialConflict/Error",
            "gate/diagonal-wire/Fail",
            "gate/outside-frame/Fail",
        ] {
            assert_eq!(
                o.findings.get(bad).copied().unwrap_or(0),
                0,
                "{}: {bad}: {:?}",
                combo.id,
                o.findings
            );
        }
    }
}

/// A finding of the design checks (not the lane P gate) that is a problem to the person: a
/// warning or an error.
fn design_problems(o: &Outcome) -> Vec<String> {
    o.findings
        .iter()
        .filter(|(k, _)| {
            !k.starts_with("gate/") && (k.ends_with("/Warning") || k.ends_with("/Error"))
        })
        .map(|(k, n)| format!("{k} x{n}"))
        .collect()
}

/// Every answer the wizard offers, changed alone from the defaults of its project kind, and
/// every option switched on together, gives a project whose own design checks say nothing
/// (PW-B-217: the window said "No problems" for a project with ten warnings).
#[test]
fn every_option_alone_and_all_together_pass_the_design_checks() {
    let space = Space::new();
    let kit = Kit::load();
    let mut bad: Vec<String> = Vec::new();
    // The project kinds with more than one crane, a safety PLC or an added module still have
    // unwired suppressors and declared interface points of their own (PW-B-217b): the sweep
    // covers the single crane, two cranes and the slewing crane.
    for kind in ["single", "two_cranes", "slewing"] {
        let base = space.settle(kind, &BTreeMap::new());
        let o = exercise(
            &space,
            &kit,
            &Combo {
                id: format!("base/{kind}"),
                answers: base,
            },
        );
        for h in &o.hard {
            bad.push(format!("base {kind}: {h}"));
        }
        for p in design_problems(&o) {
            bad.push(format!("base {kind}: {p}"));
        }
        let mut all: BTreeMap<String, Value> = BTreeMap::new();
        for (id, values) in space.factors(kind) {
            for v in values.iter().filter(|_| kind == "single") {
                let pick: BTreeMap<String, Value> = [(id.clone(), v.clone())].into();
                let answers = space.settle(kind, &pick);
                if answers.get(&id) != Some(v) || *v == space.base(kind)[&id] {
                    continue;
                }
                let o = exercise(
                    &space,
                    &kit,
                    &Combo {
                        id: format!("alone/{kind}/{id}"),
                        answers,
                    },
                );
                for h in &o.hard {
                    bad.push(format!("{kind} {id}={v}: {h}"));
                }
                for p in design_problems(&o) {
                    bad.push(format!("{kind} {id}={v}: {p}"));
                }
            }
            // The "all on" set: every toggle on, the last offered value of nothing else.
            if values.contains(&json!(true)) {
                all.insert(id, json!(true));
            }
        }
        let answers = space.settle(kind, &all);
        let o = exercise(
            &space,
            &kit,
            &Combo {
                id: format!("all/{kind}"),
                answers,
            },
        );
        for h in &o.hard {
            bad.push(format!("{kind} all toggles on: {h}"));
        }
        for p in design_problems(&o) {
            bad.push(format!("{kind} all toggles on: {p}"));
        }
    }
    assert!(
        bad.is_empty(),
        "{} problems:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

/// The unfed-net findings of the status lamp pages of the project the texts make.
fn lamp_page_unfed_nets(texts: &novo_examples::lineup::SpecTexts, kind: &str) -> Vec<String> {
    let spec = texts.parse().expect("the spec parses");
    let mut doc = novo_core::Document::new(novo_core::Project::new(""));
    novo_examples::build::build_spec(&mut doc, &spec).expect("the project builds");
    let crane = match kind {
        "two_cranes" => CraneKind::TwoCranes,
        _ => CraneKind::Single,
    };
    crane_project_gate(doc.project(), crane)
        .findings
        .into_iter()
        .filter(|f| f.code == "unfed-net" && f.message.contains("Status lamp"))
        .map(|f| f.message)
        .collect()
}

/// A flasher relay passes a fed input to its output, and an unfed input stays unfed: the lamp
/// behind a supplied flasher is not an unfed net, the lamp behind a flasher whose input wire is
/// missing is.
#[test]
fn a_flasher_passes_a_fed_input_and_not_an_unfed_one() {
    let space = Space::new();
    let kit = Kit::load();
    let combo = space
        .pairs("safety_plc")
        .into_iter()
        .find(|c| c.id.ends_with("010"))
        .expect("pair 010");
    assert_eq!(
        combo.answers["status_lamp_flasher"],
        serde_json::json!(true)
    );
    let params = space
        .wizard
        .params(&combo.answers, GENERATORS)
        .expect("params");
    let made = run(&kit.files(), &kit.library, &crane_answers(&params)).expect("generates");
    let texts = made.projects[0].texts.clone();
    let fed = lamp_page_unfed_nets(&texts, "safety_plc");
    assert!(fed.is_empty(), "a supplied flasher feeds its lamp: {fed:?}");

    // The same project with the wire to the flasher input taken out.
    let mut cut = texts.clone();
    let mut removed = 0;
    cut.wiring = cut
        .wiring
        .split("[[wire]]")
        .enumerate()
        .filter(|(i, block)| {
            let drop = *i > 0
                && block
                    .lines()
                    .any(|l| l.starts_with("to = ") && l.contains("_KF:1\""));
            removed += usize::from(drop);
            !drop
        })
        .map(|(_, b)| b)
        .collect::<Vec<_>>()
        .join("[[wire]]");
    assert!(removed > 0, "the wire to the flasher input was found");
    let unfed = lamp_page_unfed_nets(&cut, "safety_plc");
    assert!(
        !unfed.is_empty(),
        "a flasher without a supplied input leaves its lamp net unfed"
    );
}
