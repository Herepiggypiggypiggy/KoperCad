//! The lesson scorecard (docs/learning/PIPELINE.md): what every lesson holds,
//! measured from its files alone, and the ratchet that stops a change from
//! making a lesson worse.
//!
//! The checks that need the running program (replay of every step, the
//! command and anchor registry, the claims tests) stay in `novo-app`; they
//! gate the same lessons and a failing lesson there fails CI. This module
//! measures the parts that need no window: shape, teaching quality, the base
//! project and Dutch text. Cells are `done`, `partial`, `missing` or `n/a`.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::catalog::{Catalog, Entry};
use crate::lesson::{Lesson, Status, Step};

/// How complete one cell is. Ordered worst to best, so a ratchet compares them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Cell {
    Missing,
    Partial,
    Done,
    /// Does not apply (a retired lesson, a reading-only lesson without actions).
    NotApplicable,
}

impl Cell {
    pub fn word(self) -> &'static str {
        match self {
            Cell::Missing => "missing",
            Cell::Partial => "partial",
            Cell::Done => "done",
            Cell::NotApplicable => "n/a",
        }
    }

    pub fn parse(word: &str) -> Option<Cell> {
        Some(match word {
            "missing" => Cell::Missing,
            "partial" => Cell::Partial,
            "done" => Cell::Done,
            "n/a" => Cell::NotApplicable,
            _ => return None,
        })
    }

    /// 1 for done, 0 for missing, in between for partial; n/a does not count.
    fn rank(self) -> Option<u8> {
        match self {
            Cell::Missing => Some(0),
            Cell::Partial => Some(1),
            Cell::Done => Some(2),
            Cell::NotApplicable => None,
        }
    }
}

/// The quality dimensions, in column order. See PIPELINE.md section 3.
pub const COLUMNS: [&str; 9] = [
    "base",     // starts from a spec-built example or a project the build makes, not a frozen file
    "shape", // 5 to 14 steps, 12 minutes or less per ten steps, every step titled, last step reads
    "teaching", // each action step says how (`how`) and has a pointer, hints or a prediction
    "checks", // each action step has an `expect` the app can tick
    "scripted", // each action step has a `solve`, or says why not (`manual`)
    "finished", // a finished version to compare against, where the lesson builds something
    "dutch", // every title, text and how line has a Dutch twin
    "current", // status is ready (not early, draft, retired)
    "claims", // every quoted number with a unit or app string is backed by a claims test (<id>/claims.toml)
];

/// One lesson's measured row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub id: String,
    pub status: Status,
    pub steps: usize,
    pub cells: [Cell; 9],
}

impl Row {
    /// The lesson is fit to keep: nothing missing in the cells that matter most.
    pub fn keep(&self) -> bool {
        self.status == Status::Retired
            || (self.cells[3] != Cell::Missing && self.cells[1] != Cell::Missing)
    }

    /// A 0 to 100 grade over the cells that apply.
    pub fn grade(&self) -> u32 {
        let ranks: Vec<u32> = self
            .cells
            .iter()
            .filter_map(|c| c.rank())
            .map(u32::from)
            .collect();
        if ranks.is_empty() {
            return 100;
        }
        ranks.iter().sum::<u32>() * 100 / (2 * ranks.len() as u32)
    }
}

/// each lesson's `claims.toml`: which tests back the numbers and app strings a lesson quotes.
///
/// ```toml
/// [claims]
/// heat-and-sizing = ["crates/novo-app/src/app/lesson/claims_tests.rs::the_heat_lesson_losses"]
/// ```
///
/// Each value is `<path from the repository root>::<test function>`. A test in
/// `tests/repo_lessons.rs` fails when an entry names a lesson or test that does not exist.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Claims {
    pub tests: BTreeMap<String, Vec<String>>,
}

impl Claims {
    pub fn parse(text: &str) -> Result<Claims, String> {
        #[derive(serde::Deserialize)]
        struct File {
            #[serde(default)]
            claims: BTreeMap<String, Vec<String>>,
        }
        let file: File = toml::from_str(text).map_err(|e| e.to_string())?;
        Ok(Claims { tests: file.claims })
    }

    /// Reads the claims of every lesson folder (`<id>/claims.toml`, `tests = ["file::test"]`).
    /// A root `claims.toml` (the old shared list) is still read when a folder has one.
    pub fn from_dir(dir: &std::path::Path) -> Result<Claims, String> {
        let mut claims = match std::fs::read_to_string(dir.join("claims.toml")) {
            Ok(text) => Claims::parse(&text)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Claims::default(),
            Err(e) => return Err(e.to_string()),
        };
        for (id, text) in per_lesson_files(dir, "claims.toml")? {
            #[derive(serde::Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Own {
                tests: Vec<String>,
            }
            let own: Own = toml::from_str(&text).map_err(|e| format!("{id}/claims.toml: {e}"))?;
            claims.tests.entry(id).or_default().extend(own.tests);
        }
        Ok(claims)
    }

    pub fn backs(&self, lesson: &str) -> bool {
        self.tests.get(lesson).is_some_and(|t| !t.is_empty())
    }
}

/// Units that make a number a claim about the engines (`34.5 W`, `600 mm`, `40 °C`, `20 %`).
const UNITS: [&str; 22] = [
    "W", "kW", "mW", "V", "kV", "mV", "A", "kA", "mA", "mm", "mm²", "m", "cm", "°C", "°", "%", "Ω",
    "Hz", "kHz", "VA", "kVA", "K",
];

/// The English text of a lesson that can carry a claim: step text, how lines, hints and the
/// prediction's reason.
fn claim_texts(lesson: &Lesson) -> Vec<&str> {
    let mut out = Vec::new();
    for s in &lesson.steps {
        out.push(s.text.as_str());
        out.extend(s.how.iter().map(String::as_str));
        out.extend(s.hints.iter().map(String::as_str));
        if let Some(p) = &s.predict {
            out.push(p.why.as_str());
        }
    }
    out
}

/// Every number-with-unit and every quoted app string in `text` (straight double quotes: the
/// toasts, legend words and messages the app prints; bold names of buttons are anchors and are
/// checked by the lint instead).
pub fn quoted_claims(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '"' {
            if let Some(end) = chars[i + 1..].iter().position(|&x| x == '"') {
                let inner: String = chars[i + 1..i + 1 + end].iter().collect();
                if inner.chars().count() >= 3 && inner.chars().any(|c| c.is_alphabetic()) {
                    out.push(format!("\"{inner}\""));
                }
                i += end + 2;
                continue;
            }
        } else if c.is_ascii_digit() && (i == 0 || !chars[i - 1].is_alphanumeric()) {
            let mut j = i;
            while j < chars.len() && (chars[j].is_ascii_digit() || chars[j] == '.') {
                j += 1;
            }
            let number: String = chars[i..j].iter().collect();
            let mut k = j;
            while k < chars.len() && chars[k] == ' ' {
                k += 1;
            }
            let mut m = k;
            while m < chars.len() && (chars[m].is_alphabetic() || "°%Ω²".contains(chars[m])) {
                m += 1;
            }
            let unit: String = chars[k..m].iter().collect();
            let unit = unit.as_str();
            // "5 %" and "40 °C" also appear without a letter run; "%" is not alphabetic.
            let unit = if m == k && k < chars.len() && chars[k] == '%' {
                "%"
            } else {
                unit
            };
            if !unit.is_empty() && UNITS.contains(&unit) {
                out.push(format!("{number} {unit}"));
            }
            i = j.max(i + 1);
            continue;
        }
        i += 1;
    }
    out
}

fn claims_cell(lesson: &Lesson, claims: &Claims) -> Cell {
    if claim_texts(lesson)
        .iter()
        .all(|t| quoted_claims(t).is_empty())
    {
        Cell::NotApplicable
    } else if claims.backs(&lesson.id) {
        Cell::Done
    } else {
        Cell::Missing
    }
}

fn is_action(step: &Step) -> bool {
    !step.how.is_empty() || !step.solve.is_empty() || step.predict.is_some()
}

fn ratio(have: usize, of: usize) -> Cell {
    if of == 0 {
        Cell::NotApplicable
    } else if have == of {
        Cell::Done
    } else if have * 2 >= of {
        Cell::Partial
    } else {
        Cell::Missing
    }
}

/// Measures one lesson.
pub fn measure(entry: &Entry, claims: &Claims) -> Row {
    let lesson = &*entry.lesson;
    let mut row = Row {
        id: lesson.id.clone(),
        status: lesson.status,
        steps: lesson.steps.len(),
        cells: [Cell::NotApplicable; 9],
    };
    if lesson.status == Status::Retired {
        return row;
    }
    let actions: Vec<&Step> = lesson.steps.iter().filter(|s| is_action(s)).collect();
    row.cells = [
        base(lesson),
        shape(lesson),
        ratio(
            actions
                .iter()
                .filter(|s| {
                    !s.how.is_empty()
                        && (!s.hints.is_empty() || s.point.is_some() || s.predict.is_some())
                })
                .count(),
            actions.len(),
        ),
        ratio(
            actions
                .iter()
                .filter(|s| s.expect.is_some() || s.predict.is_some())
                .count(),
            actions.len(),
        ),
        ratio(
            actions
                .iter()
                .filter(|s| !s.solve.is_empty() || s.manual.is_some() || s.predict.is_some())
                .count(),
            actions.len(),
        ),
        finished(lesson, actions.len()),
        dutch(lesson),
        match lesson.status {
            Status::Ready => Cell::Done,
            Status::Early => Cell::Partial,
            _ => Cell::Missing,
        },
        claims_cell(lesson, claims),
    ];
    row
}

fn base(lesson: &Lesson) -> Cell {
    let p = lesson.project.as_str();
    if p == "@blank" || p.starts_with("@example") {
        Cell::Done
    } else {
        // A frozen project.json keeps the wiring, panels and layout of the day it was saved.
        Cell::Missing
    }
}

fn shape(lesson: &Lesson) -> Cell {
    let n = lesson.steps.len();
    let long = lesson
        .steps
        .iter()
        .filter(|s| s.text.chars().count() > crate::lesson::MAX_TEXT_CHARS * 4 / 5)
        .count();
    let ends_reading = lesson
        .steps
        .last()
        .is_some_and(|s| s.expect.is_none() || s.pause);
    let minutes_ok = lesson.minutes > 0 && lesson.minutes as usize <= n.max(1) * 3;
    if !(3..=14).contains(&n) {
        Cell::Missing
    } else if long == 0 && ends_reading && minutes_ok && (5..=12).contains(&n) {
        Cell::Done
    } else {
        Cell::Partial
    }
}

fn finished(lesson: &Lesson, actions: usize) -> Cell {
    // A fault-finding lesson works on a circuit that is faulted in the live view only: the
    // drawing at the end is the drawing at the start, so there is nothing to compare with.
    // Its proof of finishing is the `fault` check that ticks once the fault is repaired.
    let faulted = lesson.steps.iter().any(|s| !s.plant.is_empty());
    if actions < 3 || faulted || !lesson.drawing {
        Cell::NotApplicable
    } else if lesson.finished.is_some() {
        Cell::Done
    } else {
        Cell::Missing
    }
}

fn dutch(lesson: &Lesson) -> Cell {
    let mut have = 0;
    let mut of = 1;
    if lesson.title_nl.is_some() && lesson.summary_nl.is_some() {
        have += 1;
    }
    for s in &lesson.steps {
        of += 1;
        if s.title_nl.is_some()
            && s.text_nl.is_some()
            && (s.how.is_empty() || s.how_nl.len() == s.how.len())
        {
            have += 1;
        }
    }
    ratio(have, of)
}

/// The whole catalogue, in lesson order.
pub fn scorecard(catalog: &Catalog, claims: &Claims) -> Vec<Row> {
    let mut rows: Vec<Row> = catalog.entries.iter().map(|e| measure(e, claims)).collect();
    rows.sort_by(|a, b| a.id.cmp(&b.id));
    rows
}

/// The scorecard as a table, plus the order to rewrite in (worst first).
pub fn markdown(rows: &[Row]) -> String {
    let mut out = String::from("| lesson | status | steps |");
    for c in COLUMNS {
        let _ = write!(out, " {c} |");
    }
    out.push_str(" grade |\n|---|---|---|");
    out.push_str(&"---|".repeat(COLUMNS.len() + 1));
    out.push('\n');
    for r in rows {
        let _ = write!(out, "| {} | {:?} | {} |", r.id, r.status, r.steps);
        for c in r.cells {
            let _ = write!(out, " {} |", c.word());
        }
        let _ = writeln!(out, " {} |", r.grade());
    }
    out
}

/// `(lesson id, text)` of the file `name` in each lesson folder of `dir` that has one, by id.
pub fn per_lesson_files(
    dir: &std::path::Path,
    name: &str,
) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(out),
        Err(e) => return Err(e.to_string()),
    };
    for entry in entries.flatten() {
        let path = entry.path().join(name);
        if let Ok(text) = std::fs::read_to_string(&path) {
            out.push((entry.file_name().to_string_lossy().into_owned(), text));
        }
    }
    out.sort();
    Ok(out)
}

/// The baseline of every lesson: each lesson folder's own `baseline.txt` (one row), joined, plus
/// a root `baseline.txt` when there still is one.
pub fn read_baseline(dir: &std::path::Path) -> String {
    let mut text = std::fs::read_to_string(dir.join("baseline.txt")).unwrap_or_default();
    for (_, own) in per_lesson_files(dir, "baseline.txt").unwrap_or_default() {
        text.push_str(&own);
        if !own.ends_with('\n') {
            text.push('\n');
        }
    }
    text
}

/// Writes each lesson's row to its own folder (`<id>/baseline.txt`).
pub fn write_baseline(dir: &std::path::Path, rows: &[Row]) -> std::io::Result<usize> {
    let mut written = 0;
    for r in rows {
        let folder = dir.join(&r.id);
        if !folder.is_dir() {
            continue;
        }
        let text = baseline_text(std::slice::from_ref(r));
        let path = folder.join("baseline.txt");
        if std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
            std::fs::write(path, text)?;
            written += 1;
        }
    }
    Ok(written)
}

/// The baseline file: one line per lesson, `id status cell cell ...`.
pub fn baseline_text(rows: &[Row]) -> String {
    let mut out = String::from(
        "# Lesson scorecard baseline (kopercad-cli lesson baseline --update).\n# Columns: ",
    );
    out.push_str(&COLUMNS.join(" "));
    out.push('\n');
    for r in rows {
        let _ = write!(out, "{} {}", r.id, status_word(r.status));
        for c in r.cells {
            let _ = write!(out, " {}", c.word());
        }
        out.push('\n');
    }
    out
}

fn status_word(s: Status) -> &'static str {
    match s {
        Status::Ready => "ready",
        Status::Early => "early",
        Status::Draft => "draft",
        Status::Retired => "retired",
    }
}

/// What got worse against the baseline. A lesson missing from the baseline is
/// reported too, so a new lesson is recorded on purpose. A retired lesson is
/// never "worse".
pub fn regressions(baseline: &str, rows: &[Row]) -> Vec<String> {
    let mut old: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for line in baseline
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
    {
        let mut it = line.split_whitespace();
        if let Some(id) = it.next() {
            old.insert(id, it.collect());
        }
    }
    let mut out = Vec::new();
    for r in rows {
        let Some(words) = old.get(r.id.as_str()) else {
            out.push(format!(
                "{}: not in the baseline (run `kopercad-cli lesson baseline --update`)",
                r.id
            ));
            continue;
        };
        if r.status == Status::Retired {
            continue;
        }
        for (i, name) in COLUMNS.iter().enumerate() {
            let was = words.get(i + 1).and_then(|w| Cell::parse(w));
            if let Some(was) = was
                && was != Cell::NotApplicable
                && r.cells[i] < was
            {
                out.push(format!(
                    "{}: {name} went from {} to {}",
                    r.id,
                    was.word(),
                    r.cells[i].word()
                ));
            }
        }
    }
    out
}

/// The rewrite queue: lessons ranked worst first, with what to fix.
pub fn rewrite_queue(rows: &[Row]) -> Vec<(String, u32, Vec<&'static str>)> {
    let mut q: Vec<_> = rows
        .iter()
        .filter(|r| r.status != Status::Retired)
        .map(|r| {
            let gaps = COLUMNS
                .iter()
                .zip(r.cells)
                .filter(|(_, c)| matches!(c, Cell::Missing | Cell::Partial))
                .map(|(n, _)| *n)
                .collect();
            (r.id.clone(), r.grade(), gaps)
        })
        .collect();
    q.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
    q
}

#[cfg(test)]
mod claims_tests {
    use super::*;

    #[test]
    fn numbers_with_units_and_quoted_strings_are_claims() {
        assert_eq!(
            quoted_claims("-T1 20 W, a room of 40 °C and 5% free; 2 pins"),
            ["20 W", "40 °C", "5 %"]
        );
        assert_eq!(
            quoted_claims("the legend says \"Preview, not a solver result\" at 600 mm"),
            ["\"Preview, not a solver result\"", "600 mm"]
        );
        assert!(quoted_claims("Step 3 of 5, press **Next**, tag K12 and X1:3").is_empty());
    }

    #[test]
    fn a_fault_lesson_needs_no_finished_drawing() {
        let steps = |plant: &str| {
            let mut text = String::from(
                "format = 1\nid = \"f\"\nversion = 1\ntitle = \"F\"\nsummary = \"s\"\ntrack = \"fault-finding\"\n\
                 order = 1\nlevel = \"beginner\"\nminutes = 6\ntopics = []\nneeds = []\nproject = \"@example\"\npage = \"P\"\n",
            );
            for i in 0..3 {
                text.push_str(&format!(
                    "[[step]]\nid = \"s{i}\"\ntitle = \"S\"\ntext = \"t\"\nexpect = {{ tool = \"wire\" }}\n{}",
                    if i == 0 { plant } else { "" }
                ));
            }
            Lesson::parse(&text).unwrap()
        };
        let plain = steps("");
        assert_eq!(
            finished(&plain, 3),
            Cell::Missing,
            "three actions and no finished drawing"
        );
        let faulted = steps("plant = [ { defect = \"coil_open\", device = \"-K1\" } ]\n");
        assert_eq!(finished(&faulted, 3), Cell::NotApplicable);
    }

    #[test]
    fn the_registry_parses() {
        let c = Claims::parse("[claims]\nheat = [\"a.rs::t\"]\n").unwrap();
        assert!(c.backs("heat") && !c.backs("other"));
        assert!(Claims::parse("[claims\n").is_err());
    }
}
