//! A test bench for PLC programs: scripted cases that drive the inputs over time and check the
//! outputs, with the coverage the cases reach and a report for the handover pack.
//!
//! ```text
//! PERIOD 10 ms                       (* the scan period of every case; default 10 ms *)
//!
//! TEST "start seals in until stop"
//!     SET %IX0.0 = TRUE              (* an input address, or a variable bound to one *)
//!     RUN 50 ms
//!     EXPECT %QX0.0 = TRUE
//!     SET %IX0.0 = FALSE
//!     RUN 50 ms
//!     EXPECT motor = TRUE            (* a variable, or a block field such as t1.Q *)
//!     EXPECT lamp = TRUE WITHIN 2 s  (* polled every scan until it holds or the time is up *)
//! END_TEST
//! ```
//!
//! Commands: `SET x = v`, `RUN d`, `EXPECT x op v [WITHIN d]` with `=`, `<>`, `<`, `<=`, `>`, `>=`,
//! `RESTART COLD|WARM`. A duration is a number and `us`, `ms`, `s` or `min`. Every case starts
//! from a cold program. A runtime fault fails the case with its line. Text after `#`, `//` or
//! inside `(* *)` is a comment.

use std::fmt::Write as _;

use super::address::{Address, Space};
use super::coverage::{Coverage, CoverageReport, CoverageTargets};
use super::lexer::ParseError;
use super::model::Program;
use super::value::{Value, format_time};
use super::vm::Runtime;

const DEFAULT_PERIOD_US: i64 = 10_000;
/// The most scans one `RUN` or `WITHIN` may take: a typo in a unit must not hang the bench.
const MAX_SCANS: i64 = 5_000_000;

#[derive(Debug, Clone, PartialEq)]
enum Cmp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

impl Cmp {
    fn text(&self) -> &'static str {
        match self {
            Cmp::Eq => "=",
            Cmp::Ne => "<>",
            Cmp::Lt => "<",
            Cmp::Le => "<=",
            Cmp::Gt => ">",
            Cmp::Ge => ">=",
        }
    }

    fn holds(&self, a: f64, b: f64) -> bool {
        match self {
            Cmp::Eq => (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0),
            Cmp::Ne => !Cmp::Eq.holds(a, b),
            Cmp::Lt => a < b,
            Cmp::Le => a <= b || Cmp::Eq.holds(a, b),
            Cmp::Gt => a > b,
            Cmp::Ge => a >= b || Cmp::Eq.holds(a, b),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Command {
    Set(String, Value),
    Run(i64),
    Expect {
        what: String,
        cmp: Cmp,
        value: Value,
        within_us: Option<i64>,
    },
    Restart {
        cold: bool,
    },
}

#[derive(Debug, Clone, PartialEq)]
struct Step {
    line: u32,
    command: Command,
}

/// One scripted case.
#[derive(Debug, Clone, PartialEq)]
pub struct TestCase {
    pub name: String,
    pub line: u32,
    steps: Vec<Step>,
}

/// A parsed script: the scan period and the cases.
#[derive(Debug, Clone, PartialEq)]
pub struct Suite {
    pub period_us: i64,
    pub cases: Vec<TestCase>,
}

/// Why a case failed, and where in the script.
#[derive(Debug, Clone, PartialEq)]
pub struct Failure {
    pub line: u32,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CaseResult {
    pub name: String,
    pub failure: Option<Failure>,
    pub scans: u64,
    /// Controller time the case ran, in microseconds.
    pub time_us: i64,
    pub coverage: Coverage,
}

impl CaseResult {
    pub fn passed(&self) -> bool {
        self.failure.is_none()
    }
}

/// The outcome of a whole script against one program.
#[derive(Debug, Clone, PartialEq)]
pub struct SuiteReport {
    pub program: String,
    pub results: Vec<CaseResult>,
    pub coverage: Coverage,
    pub coverage_report: CoverageReport,
}

impl SuiteReport {
    pub fn all_passed(&self) -> bool {
        self.results.iter().all(CaseResult::passed)
    }

    pub fn passed(&self) -> usize {
        self.results.iter().filter(|r| r.passed()).count()
    }

    /// Plain text for a console or a log.
    pub fn to_text(&self) -> String {
        let mut s = format!(
            "Test bench for {}: {} of {} cases passed\n",
            self.program,
            self.passed(),
            self.results.len()
        );
        for r in &self.results {
            match &r.failure {
                None => {
                    let _ = writeln!(s, "  PASS  {}  ({} scans)", r.name, r.scans);
                }
                Some(f) => {
                    let _ = writeln!(s, "  FAIL  {}  line {}: {}", r.name, f.line, f.message);
                }
            }
        }
        let _ = writeln!(s, "Coverage: {}", self.coverage_report.summary());
        if !self.coverage_report.missed_lines.is_empty() {
            let _ = writeln!(
                s,
                "Lines never run: {}",
                join(&self.coverage_report.missed_lines)
            );
        }
        s
    }

    /// The page for the handover pack.
    pub fn to_markdown(&self) -> String {
        let mut s = format!("# Test bench report: {}\n\n", self.program);
        let _ = writeln!(
            s,
            "{} of {} cases passed. The cases run against a model of the controller (scan time is a\nsimulation, not a measurement of the real CPU).\n",
            self.passed(),
            self.results.len()
        );
        s.push_str("| Case | Result | Scans | Simulated time | Detail |\n|---|---|---|---|---|\n");
        for r in &self.results {
            let (result, detail) = match &r.failure {
                None => ("pass", String::new()),
                Some(f) => ("**FAIL**", format!("line {}: {}", f.line, f.message)),
            };
            let _ = writeln!(
                s,
                "| {} | {result} | {} | {} | {detail} |",
                r.name,
                r.scans,
                format_time(r.time_us)
            );
        }
        let c = &self.coverage_report;
        let _ = writeln!(s, "\n## Coverage\n\n{}\n", c.summary());
        if !c.missed_lines.is_empty() {
            let _ = writeln!(s, "Lines never run: {}\n", join(&c.missed_lines));
        }
        if !c.missed_branches.is_empty() {
            let list: Vec<String> = c
                .missed_branches
                .iter()
                .map(|(l, a)| format!("{l}/arm {}", a + 1))
                .collect();
            let _ = writeln!(s, "Branches never taken (line/arm): {}\n", list.join(", "));
        }
        s
    }
}

fn join(lines: &[u32]) -> String {
    lines
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

// ---- reading a script -------------------------------------------------

fn bad(line: u32, message: impl Into<String>) -> ParseError {
    ParseError::new(line, 1, message)
}

fn strip_comments(text: &str) -> Vec<(u32, String)> {
    let mut out = Vec::new();
    let mut in_block = false;
    for (i, raw) in text.lines().enumerate() {
        let mut line = String::new();
        let mut rest = raw;
        loop {
            if in_block {
                match rest.find("*)") {
                    Some(p) => {
                        rest = &rest[p + 2..];
                        in_block = false;
                    }
                    None => break,
                }
            } else {
                // `#` starts a comment unless it is the one in `T#5s`.
                let hash = rest.char_indices().find_map(|(i, c)| {
                    let before = rest[..i].chars().next_back();
                    (c == '#' && before.is_none_or(|b| b.is_whitespace())).then_some(i)
                });
                let cut = [rest.find("(*"), rest.find("//"), hash]
                    .into_iter()
                    .flatten()
                    .min();
                match cut {
                    Some(p) if rest[p..].starts_with("(*") => {
                        line.push_str(&rest[..p]);
                        rest = &rest[p + 2..];
                        in_block = true;
                    }
                    Some(p) => {
                        line.push_str(&rest[..p]);
                        break;
                    }
                    None => {
                        line.push_str(rest);
                        break;
                    }
                }
            }
        }
        let line = line.trim();
        if !line.is_empty() {
            out.push((i as u32 + 1, line.to_string()));
        }
    }
    out
}

/// `100 ms`, `2 s`, `1.5 min`, `250us`: microseconds.
fn duration(text: &str, line: u32) -> Result<i64, ParseError> {
    let t = text.trim();
    let split = t
        .find(|c: char| c.is_ascii_alphabetic())
        .ok_or_else(|| bad(line, format!("`{t}` needs a unit: us, ms, s or min")))?;
    let (n, unit) = t.split_at(split);
    let n: f64 = n
        .trim()
        .parse()
        .map_err(|_| bad(line, format!("`{t}` is not a duration such as 100 ms")))?;
    let factor = match unit.trim().to_ascii_lowercase().as_str() {
        "us" => 1.0,
        "ms" => 1e3,
        "s" => 1e6,
        "min" => 60e6,
        other => {
            return Err(bad(
                line,
                format!("unknown time unit `{other}`: use us, ms, s or min"),
            ));
        }
    };
    let us = n * factor;
    if !(0.0..=3.6e12).contains(&us) {
        return Err(bad(line, format!("`{t}` is out of range")));
    }
    Ok(us.round() as i64)
}

fn value(text: &str, line: u32) -> Result<Value, ParseError> {
    let t = text.trim();
    match t.to_ascii_uppercase().as_str() {
        "TRUE" => return Ok(Value::Bool(true)),
        "FALSE" => return Ok(Value::Bool(false)),
        _ => {}
    }
    if let Some(rest) = t
        .strip_prefix("T#")
        .or_else(|| t.strip_prefix("t#"))
        .or_else(|| t.strip_prefix("TIME#"))
    {
        // T#5s, T#250ms
        let split = rest
            .find(|c: char| c.is_ascii_alphabetic())
            .ok_or_else(|| bad(line, format!("`{t}` needs a unit")))?;
        let us = duration(&format!("{} {}", &rest[..split], &rest[split..]), line)?;
        return Ok(Value::Time(us));
    }
    if let Some(inner) = t.strip_prefix('\'').and_then(|r| r.strip_suffix('\'')) {
        return Ok(Value::Str(super::value::Str::new(inner)));
    }
    if let Ok(i) = t.parse::<i64>() {
        return Ok(Value::Int(i));
    }
    if let Ok(r) = t.parse::<f64>()
        && r.is_finite()
    {
        return Ok(Value::Real(r));
    }
    Err(bad(
        line,
        format!("`{t}` is not a value: use TRUE, FALSE, a number, T#5s or a 'text'"),
    ))
}

fn expect(rest: &str, line: u32) -> Result<Command, ParseError> {
    let upper = rest.to_ascii_uppercase();
    let (body, within) = match upper.find(" WITHIN ") {
        Some(p) => (&rest[..p], Some(duration(&rest[p + 8..], line)?)),
        None => (rest, None),
    };
    for (op, cmp) in [
        ("<>", Cmp::Ne),
        ("<=", Cmp::Le),
        (">=", Cmp::Ge),
        ("=", Cmp::Eq),
        ("<", Cmp::Lt),
        (">", Cmp::Gt),
    ] {
        if let Some(p) = body.find(op) {
            let what = body[..p].trim().to_string();
            if what.is_empty() {
                return Err(bad(
                    line,
                    "EXPECT needs something to read before the comparison",
                ));
            }
            let v = value(&body[p + op.len()..], line)?;
            return Ok(Command::Expect {
                what,
                cmp,
                value: v,
                within_us: within,
            });
        }
    }
    Err(bad(line, "EXPECT needs a comparison: EXPECT x = TRUE"))
}

impl Suite {
    pub fn parse(text: &str) -> Result<Suite, ParseError> {
        let mut suite = Suite {
            period_us: DEFAULT_PERIOD_US,
            cases: Vec::new(),
        };
        let mut current: Option<TestCase> = None;
        for (line, src) in strip_comments(text) {
            let (word, rest) = match src.split_once(char::is_whitespace) {
                Some((w, r)) => (w.to_ascii_uppercase(), r.trim()),
                None => (src.to_ascii_uppercase(), ""),
            };
            let word = word.trim_end_matches(';').to_string();
            let rest = rest.trim_end_matches(';').trim();
            match (word.as_str(), current.as_mut()) {
                ("PERIOD", None) => {
                    suite.period_us = duration(rest, line)?;
                    if suite.period_us <= 0 {
                        return Err(bad(line, "the scan period must be above zero"));
                    }
                }
                ("TEST", None) => {
                    let name = rest.trim_matches('"').trim();
                    if name.is_empty() {
                        return Err(bad(line, "TEST needs a name: TEST \"motor starts\""));
                    }
                    current = Some(TestCase {
                        name: name.to_string(),
                        line,
                        steps: Vec::new(),
                    });
                }
                ("END_TEST", Some(_)) => suite.cases.push(current.take().unwrap()),
                ("END_TEST", None) => return Err(bad(line, "END_TEST without TEST")),
                ("TEST", Some(_)) => {
                    return Err(bad(line, "TEST inside a TEST: close it with END_TEST"));
                }
                ("SET", Some(case)) => {
                    let (name, v) = rest
                        .split_once('=')
                        .ok_or_else(|| bad(line, "SET needs a value: SET %IX0.0 = TRUE"))?;
                    case.steps.push(Step {
                        line,
                        command: Command::Set(name.trim().to_string(), value(v, line)?),
                    });
                }
                ("RUN", Some(case)) => case.steps.push(Step {
                    line,
                    command: Command::Run(duration(rest, line)?),
                }),
                ("EXPECT", Some(case)) => case.steps.push(Step {
                    line,
                    command: expect(rest, line)?,
                }),
                ("RESTART", Some(case)) => {
                    let cold = match rest.to_ascii_uppercase().as_str() {
                        "COLD" => true,
                        "WARM" => false,
                        _ => return Err(bad(line, "RESTART is COLD or WARM")),
                    };
                    case.steps.push(Step {
                        line,
                        command: Command::Restart { cold },
                    });
                }
                (w, Some(_)) => {
                    return Err(bad(
                        line,
                        format!("unknown command `{w}`: SET, RUN, EXPECT or RESTART"),
                    ));
                }
                (w, None) => {
                    return Err(bad(
                        line,
                        format!("`{w}` outside a case: start one with TEST \"name\""),
                    ));
                }
            }
        }
        if let Some(c) = current {
            return Err(bad(
                c.line,
                format!("case \"{}\" is never closed with END_TEST", c.name),
            ));
        }
        if suite.cases.is_empty() {
            return Err(bad(1, "the script has no test cases"));
        }
        Ok(suite)
    }

    /// Runs every case on a cold copy of `program` and reports.
    pub fn run(&self, program: &Program) -> SuiteReport {
        let shared = std::sync::Arc::new(program.clone());
        let mut results = Vec::new();
        let mut all = Coverage::default();
        for case in &self.cases {
            let r = self.run_case(case, &shared);
            all.merge(&r.coverage);
            results.push(r);
        }
        let targets = CoverageTargets::of(program);
        SuiteReport {
            program: program.name.clone(),
            results,
            coverage_report: CoverageReport::new(&targets, &all),
            coverage: all,
        }
    }

    fn run_case(&self, case: &TestCase, program: &std::sync::Arc<Program>) -> CaseResult {
        let mut rt = Runtime::from_shared(std::sync::Arc::clone(program));
        rt.record_coverage();
        let mut failure = None;
        for step in &case.steps {
            if let Err(message) = self.step(&mut rt, step) {
                failure = Some(Failure {
                    line: step.line,
                    message,
                });
                break;
            }
        }
        CaseResult {
            name: case.name.clone(),
            failure,
            scans: rt.scans(),
            time_us: rt.time_us(),
            coverage: rt.coverage().cloned().unwrap_or_default(),
        }
    }

    fn scan(&self, rt: &mut Runtime) -> Result<(), String> {
        rt.scan(self.period_us)
            .map_err(|e| format!("the program faulted at line {}: {}", e.line, e.message))
    }

    fn step(&self, rt: &mut Runtime, step: &Step) -> Result<(), String> {
        match &step.command {
            Command::Set(name, v) => {
                let address = input_address(rt.program(), name)?;
                rt.set_input(address, *v);
                Ok(())
            }
            Command::Run(us) => {
                let scans = scans_for(*us, self.period_us)?;
                for _ in 0..scans {
                    self.scan(rt)?;
                }
                Ok(())
            }
            Command::Restart { cold } => {
                if *cold {
                    rt.reset();
                } else {
                    rt.warm_reset();
                }
                Ok(())
            }
            Command::Expect {
                what,
                cmp,
                value,
                within_us,
            } => {
                let limit = match within_us {
                    Some(us) => scans_for(*us, self.period_us)?,
                    None => 0,
                };
                let mut seen = read(rt, what)?;
                for _ in 0..=limit {
                    if compare(&seen, cmp, value)? {
                        return Ok(());
                    }
                    if limit == 0 {
                        break;
                    }
                    self.scan(rt)?;
                    seen = read(rt, what)?;
                }
                let waited = match within_us {
                    Some(us) => format!(" within {}", format_time(*us)),
                    None => String::new(),
                };
                Err(format!(
                    "expected {what} {} {}{waited}, it is {}",
                    cmp.text(),
                    show(value),
                    show(&seen)
                ))
            }
        }
    }
}

fn scans_for(us: i64, period_us: i64) -> Result<i64, String> {
    let n = (us + period_us - 1) / period_us;
    if n > MAX_SCANS {
        return Err(format!(
            "{} is {n} scans at this period, above the limit of {MAX_SCANS}",
            format_time(us)
        ));
    }
    Ok(n)
}

fn show(v: &Value) -> String {
    match v {
        Value::Bool(b) => b.to_string().to_uppercase(),
        other => other.to_string(),
    }
}

fn input_address(program: &Program, name: &str) -> Result<Address, String> {
    let a = match Address::parse(name) {
        Some(a) => Some(a),
        None => program.slot(name).and_then(|s| program.vars[s].address),
    };
    match a {
        Some(a) if a.space == Space::Input => Ok(a),
        Some(_) => Err(format!("`{name}` is not an input; SET writes inputs only")),
        None => Err(format!(
            "`{name}` is not an input: name an input address (%IX0.0) or a variable bound to one"
        )),
    }
}

/// The current value of an address or a variable (or `block.field`).
fn read(rt: &Runtime, what: &str) -> Result<Value, String> {
    if let Some(a) = Address::parse(what) {
        return Ok(match a.space {
            Space::Input => rt.input(a),
            Space::Output => rt.output(a),
            Space::Memory => rt.memory_value(a),
        });
    }
    if let Some(v) = rt.value_of(what) {
        return Ok(v);
    }
    Err(format!("the program has no variable `{what}`"))
}

fn as_number(v: &Value) -> f64 {
    match v {
        Value::Time(t) => *t as f64 / 1e6,
        v => v.as_real(),
    }
}

fn compare(seen: &Value, cmp: &Cmp, want: &Value) -> Result<bool, String> {
    if let (Value::Str(a), Value::Str(b)) = (seen, want) {
        return match cmp {
            Cmp::Eq => Ok(a == b),
            Cmp::Ne => Ok(a != b),
            _ => Err("a text can be tested with = and <> only".into()),
        };
    }
    if matches!(seen, Value::Str(_)) != matches!(want, Value::Str(_)) {
        return Err("a text can only be compared with a text in 'single quotes'".into());
    }
    Ok(cmp.holds(as_number(seen), as_number(want)))
}
