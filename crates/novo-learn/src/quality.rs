//! Lesson quality checks (docs/learning/PIPELINE.md, "Quality checks").
//!
//! The lint proves a lesson is well formed and the replay proves its `solve` works through the
//! command path. Neither looks at what a literal learner meets: rings that do not agree with the
//! step, text that says click where the app needs a hold, steps that tick before the learner acted,
//! a done card with no summary. Each check here is static (it reads the lesson files only), runs in
//! `kopercad-cli lesson quality`, and names the rule in brackets at the start of its message:
//!
//! - `[rings]` the rings of a step agree with the parts its `solve` places, one ring per part, at
//!   the same spot, labelled with the right kind of part, and the text names no ring that is absent;
//! - `[hold]` a push button only reacts to a held press, so a step that holds must say hold and a
//!   step must not tell the learner to click a push button's badge;
//! - `[names]` the potentials a step's text names are the ones its feed row draws;
//! - `[ticks]` a "look, read, find, browse" step must not tick on a bare trigger;
//! - `[done]` the done card has a real summary (both languages) and the last step says what was
//!   learned.
//!
//! Findings are all errors; the ratchet (each lesson's `quality-allow.txt`) lists the ones
//! older lessons are allowed to keep so that none may be added.

use std::collections::{BTreeMap, BTreeSet};

use novo_core::Project;

use crate::catalog::{Catalog, Files, ProjectRef};
use crate::check::Check;
use crate::lesson::{Lesson, SolveOp, Status, Step, Target};
use crate::lint::{Finding, Severity};

/// How near (in millimetres) a ring must be to the part it marks.
const RING_REACH: f64 = 4.0;

/// Every quality finding of every visible lesson.
///
/// `files` and `example` give the sample projects (`files` also holds shipped examples under
/// `@example:<id>`), so a tag's kind is read from the drawing.
pub fn quality(catalog: &Catalog, files: &Files, example: Option<&Project>) -> Vec<Finding> {
    let mut found = Vec::new();
    for entry in &catalog.entries {
        let lesson = &*entry.lesson;
        if lesson.status == Status::Retired {
            continue;
        }
        let project = match &entry.project {
            Some(ProjectRef::Example) => example.cloned(),
            Some(ProjectRef::File(path)) => files
                .get(path)
                .and_then(|text| Project::from_json(text).ok()),
            // A shipped example the caller built from its spec and put in `files` under
            // `@example:<id>` (the lesson tool does), so a tag's kind is read from its drawing.
            Some(ProjectRef::Gallery(id)) => files
                .get(&format!("@example:{id}"))
                .and_then(|text| Project::from_json(text).ok()),
            _ => None,
        };
        found.extend(lesson_quality(lesson, &Buttons::of(project.as_ref())));
        found.extend(next_lesson(catalog, lesson));
    }
    found
}

/// Which device tags of a lesson's sample project are push buttons, by the symbol that draws them.
/// A tag the project does not have (a part the lesson has the learner place, or an example built
/// at run time) is a push button when its letter is S, the letter a placed push button is given;
/// B is also the letter of sensors (level switches, proximity), so it counts only when the
/// project says the device is a push button.
#[derive(Debug, Default)]
pub struct Buttons {
    known: BTreeMap<String, bool>,
}

impl Buttons {
    pub fn of(project: Option<&Project>) -> Buttons {
        let mut known = BTreeMap::new();
        if let Some(project) = project {
            for device in project.devices() {
                let button = project.symbols_of_device(device.id).iter().any(|s| {
                    let key = s.symbol.0.as_str();
                    key.contains("pushbutton") || key.contains("push_button")
                });
                known.insert(plain_tag(&device.tag.to_string()), button);
            }
        }
        Buttons { known }
    }

    /// Whether `tag` (`-S1`, `=A1+CAB-S1`, any case) is a push button.
    pub fn is_button(&self, tag: &str) -> bool {
        let tag = plain_tag(tag);
        match self.known.get(&tag) {
            Some(button) => *button,
            None => tag.starts_with('S'),
        }
    }
}

/// `=A1+CAB-s1` is `S1`.
fn plain_tag(tag: &str) -> String {
    tag.rsplit('-').next().unwrap_or(tag).to_uppercase()
}

/// `[next]`: the done card offers a next lesson. A lesson without `next` ends the learner in a dead
/// end, unless it is the last lesson of a learning path (a course) or ends a programme.
fn next_lesson(catalog: &Catalog, lesson: &Lesson) -> Option<Finding> {
    if !lesson.next.is_empty() || lesson.status != Status::Ready {
        return None;
    }
    let ends_a_path = catalog
        .paths
        .iter()
        .any(|p| p.lessons.last().is_some_and(|l| *l == lesson.id));
    if ends_a_path || lesson.kind.is_graded() {
        return None;
    }
    Some(Finding {
        severity: Severity::Error,
        lesson: lesson.id.clone(),
        step: None,
        message: "[next] the lesson has no `next` and is not the last lesson of a learning path: the done card ends in a dead end; name the next lesson, or put the lesson last in its path".to_owned(),
    })
}

/// The findings of one lesson.
pub fn lesson_quality(lesson: &Lesson, buttons: &Buttons) -> Vec<Finding> {
    let mut sink = Sink {
        lesson,
        out: Vec::new(),
    };
    for step in &lesson.steps {
        rings(&mut sink, step);
        hold(&mut sink, step, buttons);
        names(&mut sink, step);
        ticks(&mut sink, step);
        switch(&mut sink, step);
        find(&mut sink, step);
        unticked(&mut sink, step);
        answer(&mut sink, step);
        answer_nl(&mut sink, step);
    }
    answer_order(&mut sink);
    done(&mut sink);
    sink.out
}

/// One line per finding, the form the ratchet file stores: `lesson/step [rule]`
/// (`lesson [rule]` for a finding about the whole lesson).
pub fn key(f: &Finding) -> String {
    let rule = f
        .message
        .split_once(']')
        .map_or("", |(r, _)| r.trim_start_matches('['));
    match &f.step {
        Some(step) => format!("{}/{step} [{rule}]", f.lesson),
        None => format!("{} [{rule}]", f.lesson),
    }
}

/// The findings the ratchet file does not allow.
pub fn new_findings<'a>(found: &'a [Finding], allowed: &BTreeSet<String>) -> Vec<&'a Finding> {
    found
        .iter()
        .filter(|f| !allowed.contains(&key(f)))
        .collect()
}

/// The lesson a ratchet key belongs to: the text before the first `/` or space.
pub fn key_lesson(key: &str) -> &str {
    key.split(['/', ' ']).next().unwrap_or(key)
}

/// Everything the ratchet allows: each lesson folder's own `quality-allow.txt`, joined, plus a
/// root `quality-baseline.txt` when there still is one.
pub fn read_baseline_dir(dir: &std::path::Path) -> String {
    let mut text = std::fs::read_to_string(dir.join("quality-baseline.txt")).unwrap_or_default();
    for (_, own) in crate::scorecard::per_lesson_files(dir, "quality-allow.txt").unwrap_or_default()
    {
        text.push('\n');
        text.push_str(&own);
    }
    text
}

/// Records `keys` in each lesson's own `quality-allow.txt`; a lesson with none has no file.
/// Only the lessons in `only` are touched when it is given.
pub fn write_baseline_dir(
    dir: &std::path::Path,
    keys: &[String],
    only: Option<&str>,
) -> std::io::Result<()> {
    let mut by: std::collections::BTreeMap<&str, Vec<&str>> = std::collections::BTreeMap::new();
    for k in keys {
        by.entry(key_lesson(k)).or_default().push(k);
    }
    for entry in std::fs::read_dir(dir)?.flatten() {
        let id = entry.file_name().to_string_lossy().into_owned();
        if !entry.path().is_dir() || only.is_some_and(|o| o != id) {
            continue;
        }
        let file = entry.path().join("quality-allow.txt");
        match by.get(id.as_str()) {
            Some(own) => std::fs::write(
                file,
                format!(
                    "# Findings of `kopercad-cli lesson quality` this older lesson may keep. Remove a line when it is fixed; never add one for a new lesson.\n{}\n",
                    own.join("\n")
                ),
            )?,
            None => {
                let _ = std::fs::remove_file(file);
            }
        }
    }
    Ok(())
}

/// The ratchet file: one key per line, `#` comments.
pub fn parse_baseline(text: &str) -> BTreeSet<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_owned)
        .collect()
}

struct Sink<'a> {
    lesson: &'a Lesson,
    out: Vec<Finding>,
}

impl Sink<'_> {
    fn add(&mut self, step: Option<&Step>, rule: &str, message: String) {
        self.out.push(Finding {
            severity: Severity::Error,
            lesson: self.lesson.id.clone(),
            step: step.map(|s| s.id.clone()),
            message: format!("[{rule}] {message}"),
        });
    }

    /// A finding that is printed but does not fail the check: a pattern older lessons still
    /// have in many places.
    fn warn(&mut self, step: Option<&Step>, rule: &str, message: String) {
        self.add(step, rule, message);
        if let Some(last) = self.out.last_mut() {
            last.severity = Severity::Warning;
        }
    }
}

/// Everything a learner reads in one step, in English.
fn corpus(step: &Step) -> String {
    let mut text = format!("{}\n{}", step.title, step.text);
    for line in step.how.iter().chain(&step.hints) {
        text.push('\n');
        text.push_str(line);
    }
    text
}

// ---------------------------------------------------------------- rings

/// A ring the card draws: the step's `point` (no number) or note `n` (numbered from 1).
struct Ring {
    number: Option<usize>,
    x: f64,
    y: f64,
    label: Option<String>,
}

fn spot(target: &Target) -> Option<(f64, f64)> {
    let at = target.at.as_ref()?;
    Some((at.x?, at.y?))
}

fn rings_of(step: &Step) -> Vec<Ring> {
    let mut rings = Vec::new();
    // A plain ring under a numbered one at the same spot is one ring drawn twice.
    let covered = |x: f64, y: f64| {
        step.note
            .iter()
            .filter_map(|n| spot(&n.target))
            .any(|(nx, ny)| (nx - x).hypot(ny - y) < 1.0)
    };
    if let Some((x, y)) = step.point.as_ref().and_then(spot)
        && !covered(x, y)
    {
        rings.push(Ring {
            number: None,
            x,
            y,
            label: None,
        });
    }
    for (i, note) in step.note.iter().enumerate() {
        if let Some((x, y)) = spot(&note.target) {
            rings.push(Ring {
                number: Some(i + 1),
                x,
                y,
                label: Some(note.text.clone()),
            });
        }
    }
    rings
}

/// What a part placed by `symbol` is called in a ring label or a `**bold**` alias.
fn kind_words(symbol: &str) -> &'static [&'static str] {
    let tail = symbol.rsplit('/').next().unwrap_or(symbol);
    if tail.contains("pushbutton") || tail.contains("push_button") {
        &["button", "push", "pb", "start", "stop", "press"]
    } else if tail.contains("relay") || tail.contains("coil") {
        &["coil", "relay", "contactor"]
    } else if tail.contains("mcb") || tail.contains("breaker") {
        &["breaker", "mcb", "circuit"]
    } else if tail.contains("motor") {
        &["motor"]
    } else if tail.contains("overload") || tail.contains("thermal") {
        &["overload", "thermal", "relay"]
    } else if tail.contains("potential_feed") || tail.contains("feed") {
        &["feed", "supply"]
    } else if tail.contains("contact") {
        &["contact", "hold", "holding"]
    } else {
        &[]
    }
}

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// A part placed or fed by the step's `solve`, and where.
struct Placement {
    symbol: String,
    x: f64,
    y: f64,
}

fn placements(step: &Step) -> Vec<Placement> {
    step.solve
        .iter()
        .filter_map(|op| match op {
            SolveOp::Place(p) if p.place.parent.is_none() => Some(Placement {
                symbol: p.place.symbol.clone(),
                x: p.place.x,
                y: p.place.y,
            }),
            SolveOp::FeedRow(f) => Some(Placement {
                symbol: "iec/connectivity/potential_feed".to_owned(),
                x: f.feed_row.x,
                y: f.feed_row.y,
            }),
            _ => None,
        })
        .collect()
}

/// `**alias** ... ring N` pairs in a text: which kind of part the text puts at which ring.
fn ring_mentions(text: &str) -> Vec<(Option<String>, usize)> {
    let lower = text.to_lowercase();
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(i) = lower[from..].find("ring ") {
        let at = from + i;
        let rest = &lower[at + 5..];
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        from = at + 5;
        let Ok(n) = digits.parse::<usize>() else {
            continue;
        };
        // The bold word just before: `**pb** at ring 1`.
        let before = &text[..at];
        let alias = before.rfind("**").and_then(|end| {
            let start = before[..end].rfind("**")?;
            (before.len() - end < 40).then(|| before[start + 2..end].to_lowercase())
        });
        out.push((alias, n));
    }
    out
}

fn rings(sink: &mut Sink<'_>, step: &Step) {
    let places = placements(step);
    let rings = rings_of(step);
    if places.is_empty() {
        return;
    }
    let text = corpus(step);
    let mentions = ring_mentions(&text);
    if places.len() >= 2 && rings.is_empty() {
        sink.add(
            Some(step),
            "rings",
            format!(
                "the step places {} parts and has no ring to show where",
                places.len()
            ),
        );
        return;
    }
    if rings.is_empty() {
        return;
    }
    if rings.len() != places.len() {
        sink.add(
            Some(step),
            "rings",
            format!(
                "the step places {} parts but draws {} rings (point and notes with a spot)",
                places.len(),
                rings.len()
            ),
        );
    }
    // Pair each part with the nearest unused ring.
    let mut used = vec![false; rings.len()];
    for p in &places {
        let near = rings
            .iter()
            .enumerate()
            .filter(|(i, r)| !used[*i] && (r.x - p.x).hypot(r.y - p.y) <= RING_REACH)
            .min_by(|a, b| {
                let da = (a.1.x - p.x).hypot(a.1.y - p.y);
                let db = (b.1.x - p.x).hypot(b.1.y - p.y);
                da.total_cmp(&db)
            })
            .map(|(i, _)| i);
        let Some(i) = near else {
            sink.add(
                Some(step),
                "rings",
                format!(
                    "no ring within {RING_REACH} mm of the `{}` placed at ({}, {})",
                    p.symbol.rsplit('/').next().unwrap_or(&p.symbol),
                    p.x,
                    p.y
                ),
            );
            continue;
        };
        used[i] = true;
        let ring = &rings[i];
        let kind = kind_words(&p.symbol);
        if let Some(label) = &ring.label
            && !kind.is_empty()
            && !words(label)
                .iter()
                .any(|w| kind.contains(&w.as_str()) || p.symbol.contains(w.as_str()))
        {
            sink.add(
                Some(step),
                "rings",
                format!(
                    "ring {} is labelled \"{label}\" but the part placed there is a `{}`",
                    ring.number.unwrap_or(0),
                    p.symbol.rsplit('/').next().unwrap_or(&p.symbol)
                ),
            );
        }
        // The text's own claim: `**pb** at ring 2`.
        if let (Some(n), true) = (ring.number, !kind.is_empty()) {
            for (alias, m) in &mentions {
                if *m != n {
                    continue;
                }
                let Some(alias) = alias else { continue };
                let known = ["mcb", "pb", "coil", "relay", "motor"];
                if known.contains(&alias.as_str()) && !kind.contains(&alias.as_str()) {
                    let aliased = match alias.as_str() {
                        "pb" => "button",
                        "mcb" => "breaker",
                        other => other,
                    };
                    if !kind.contains(&aliased) {
                        sink.add(
                            Some(step),
                            "rings",
                            format!(
                                "the text puts **{alias}** at ring {n}, the solve places a `{}` there",
                                p.symbol.rsplit('/').next().unwrap_or(&p.symbol)
                            ),
                        );
                    }
                }
            }
        }
    }
    for (i, ring) in rings.iter().enumerate() {
        if !used[i] {
            sink.add(
                Some(step),
                "rings",
                match ring.number {
                    Some(n) => format!("ring {n} at ({}, {}) marks no placement", ring.x, ring.y),
                    None => format!(
                        "the plain ring at ({}, {}) marks no placement",
                        ring.x, ring.y
                    ),
                },
            );
        }
    }
    let numbered = step.note.len();
    for (_, n) in &mentions {
        if *n == 0 || *n > numbered {
            sink.add(
                Some(step),
                "rings",
                format!("the text names ring {n} but the step has {numbered} numbered rings"),
            );
        }
    }
}

// ---------------------------------------------------------------- hold

fn hold(sink: &mut Sink<'_>, step: &Step, buttons: &Buttons) {
    let text = corpus(step);
    let lower = text.to_lowercase();
    let holds_button = step.solve.iter().any(|op| match op {
        SolveOp::LivePole(p) => buttons.is_button(&p.live_pole.device),
        SolveOp::LiveCoil(c) => buttons.is_button(&c.live_coil.device),
        SolveOp::Key(k) => k.hold.is_some(),
        _ => false,
    });
    if holds_button && !lower.contains("hold") && !lower.contains("held") {
        sink.add(
            Some(step),
            "hold",
            "the step needs a held press but its text never says hold".to_owned(),
        );
    }
    // A sentence that tells the learner to click a push button's round badge.
    for sentence in lower.split(['.', '\n', ';']) {
        if !(sentence.contains("click") && sentence.contains("badge")) {
            continue;
        }
        let tags = sentence
            .match_indices('-')
            .filter_map(|(i, _)| {
                let tag: String = sentence[i..]
                    .chars()
                    .take_while(|c| *c == '-' || c.is_ascii_alphanumeric())
                    .collect();
                (tag.len() >= 3 && tag.chars().nth(1).is_some_and(|c| c.is_ascii_alphabetic()))
                    .then_some(tag)
            })
            .collect::<Vec<_>>();
        let button = tags.iter().any(|t| buttons.is_button(t))
            || sentence.contains("start button")
            || sentence.contains("stop button");
        let negated =
            sentence.contains("not the round badge") || sentence.contains("not the badge");
        if button && !negated && !sentence.contains("hold") {
            sink.add(
                Some(step),
                "hold",
                "the text says click the badge of a push button, which only reacts to a hold"
                    .to_owned(),
            );
        }
    }
}

// ---------------------------------------------------------------- names

/// Potentials named in bold or after "feed": `L1`, `L2`, `L3`, `N`, `PE`.
fn potential_names(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut rest = text;
    while let Some(i) = rest.find("**") {
        let after = &rest[i + 2..];
        let Some(j) = after.find("**") else { break };
        let word = &after[..j];
        if matches!(word, "L1" | "L2" | "L3" | "N" | "PE") {
            out.insert(word.to_owned());
        }
        rest = &after[j + 2..];
    }
    out
}

fn names(sink: &mut Sink<'_>, step: &Step) {
    let drawn: BTreeSet<String> = step
        .solve
        .iter()
        .filter_map(|op| match op {
            SolveOp::FeedRow(f) => Some(f.feed_row.names.iter().cloned()),
            _ => None,
        })
        .flatten()
        .collect();
    if drawn.is_empty() {
        return;
    }
    let text = corpus(step);
    let said = potential_names(&text);
    for name in said.difference(&drawn) {
        sink.add(
            Some(step),
            "names",
            format!(
                "the text names the feed **{name}** but the step draws {}",
                list(&drawn)
            ),
        );
    }
}

fn list(names: &BTreeSet<String>) -> String {
    names.iter().cloned().collect::<Vec<_>>().join(", ")
}

// ---------------------------------------------------------------- ticks

/// A check that ticks on a bare trigger: a key or a click, nothing about the result.
fn bare_trigger(check: &Check) -> bool {
    match check {
        Check::Command(_) | Check::Clicked(_) | Check::Opened(_) | Check::Signal(_) => true,
        Check::Any(list) | Check::All(list) => !list.is_empty() && list.iter().all(bare_trigger),
        _ => false,
    }
}

fn ticks(sink: &mut Sink<'_>, step: &Step) {
    let Some(check) = &step.expect else { return };
    if step.predict.is_some() || !bare_trigger(check) {
        return;
    }
    let title = step.title.to_lowercase();
    let first = ["look", "read", "find", "browse", "notice", "see ", "check "];
    let looks = first.iter().any(|w| title.starts_with(w))
        || step
            .how
            .iter()
            .any(|l| first.iter().any(|w| l.to_lowercase().starts_with(w)));
    if looks {
        sink.add(
            Some(step),
            "ticks",
            "a step that asks the learner to look or find ticks on a bare key or click, before they have looked; \
             tick on what they found, or make it a reading step with Next"
                .to_owned(),
        );
    }
}

// ---------------------------------------------------------------- switches

/// Chips that switch on and off: a click on one that is already on switches it off.
const SWITCHES: &[&str] = &[
    "emc.plate.bonding",
    "emc.plate.classes",
    "emc.plate.exposure",
    "emc.plate.hotspots",
    "emc.plate.keepclear",
    "emc.plate.shields",
];

/// `[switch]`: a step that asks to switch a layer on ticks on the layer being on (`showing`),
/// not on a click, which also ticks when the click switches it off (B7-172, B7-173).
fn switch(sink: &mut Sink<'_>, step: &Step) {
    if let Some(Check::Clicked(id)) = &step.expect
        && SWITCHES.contains(&id.as_str())
    {
        sink.add(
            Some(step),
            "switch",
            format!(
                "`clicked = \"{id}\"` also ticks on switching it off; use `showing = \"{id}\"`"
            ),
        );
    }
}

/// `[find]`: the question that names the faulty device ticks on the right answer only (B7-55).
fn find(sink: &mut Sink<'_>, step: &Step) {
    if step.id == "find"
        && step.predict.is_some()
        && matches!(step.expect, Some(Check::Predicted(true)))
    {
        sink.add(
            Some(step),
            "find",
            "a wrong device would tick this step; use `expect = { predicted_right = true }`"
                .to_owned(),
        );
    }
}

/// `[unticked]`: a step whose first instruction is an action on the program, with nothing to
/// tick on it, lights Next before the learner has done it (B7-59, B7-88, B7-157, B7-166).
fn unticked(sink: &mut Sink<'_>, step: &Step) {
    let Some(first) = step.how.first() else {
        return;
    };
    const ACTIONS: &[&str] = &[
        "Click", "Press", "Tick", "Delete", "Drag", "Choose", "Pick", "Type", "Export",
    ];
    let acts = first
        .split(". ")
        .any(|s| ACTIONS.iter().any(|a| s.starts_with(a)));
    if step.expect.is_none() && acts && !first.contains("build_order.next") {
        sink.warn(
            Some(step),
            "unticked",
            "Next is lit before this action is done; give the step an `expect` (add a signal if \
             none fits)"
                .to_owned(),
        );
    }
}

// ---------------------------------------------------------------- done

fn placeholder(text: &str) -> bool {
    let t = text.trim().to_lowercase();
    t.chars().count() < 20 || ["?", "todo", "tbd", "...", "xxx"].iter().any(|p| t == *p)
}

// ---------------------------------------------------------------- answers

fn len_of(text: &str) -> usize {
    text.chars().count()
}

/// `[answer]` in Dutch: the same give-away, but only when the right option is clearly the longest
/// (at least 4 characters and 5 % longer than every other one).
fn answer_nl(sink: &mut Sink<'_>, step: &Step) {
    let Some(p) = &step.predict else { return };
    let Some(right) = p.options_nl.get(p.answer) else {
        return;
    };
    let longest_other = p
        .options_nl
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != p.answer)
        .map(|(_, o)| len_of(o))
        .max()
        .unwrap_or(0);
    let right = len_of(right);
    if p.options_nl.len() >= 3 && right >= longest_other + 4 && right * 100 > longest_other * 105 {
        sink.add(
            Some(step),
            "answer",
            format!(
                "the right Dutch option is clearly the longest ({right} characters, the next is {longest_other})"
            ),
        );
    }
}

/// `[answer]`: the right option of a question must not give itself away by being the longest.
/// A learner who has not read the lesson picks the longest option; a question like that tests
/// nothing. Shorten it, lengthen the others, or make the options the same size.
fn answer(sink: &mut Sink<'_>, step: &Step) {
    let Some(p) = &step.predict else { return };
    let Some(right) = p.options.get(p.answer) else {
        return;
    };
    let longest_other = p
        .options
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != p.answer)
        .map(|(_, o)| len_of(o))
        .max()
        .unwrap_or(0);
    if p.options.len() >= 3 && len_of(right) > longest_other {
        sink.add(
            Some(step),
            "answer",
            format!(
                "the right option is the longest ({} characters, the next is {longest_other}); make the options about the same length",
                len_of(right)
            ),
        );
    }
}

/// `[answer-order]`: in a lesson with three or more questions the right answer must not always
/// be the same option (always the first, always the last).
fn answer_order(sink: &mut Sink<'_>) {
    let lesson = sink.lesson;
    let answers: Vec<usize> = lesson
        .steps
        .iter()
        .filter_map(|s| {
            s.predict
                .as_ref()
                .filter(|p| p.options.len() >= 3)
                .map(|p| p.answer)
        })
        .collect();
    if answers.len() >= 3 && answers.iter().all(|a| *a == answers[0]) {
        sink.add(
            None,
            "answer-order",
            format!(
                "all {} questions have option {} as the right answer; shuffle the order",
                answers.len(),
                answers[0] + 1
            ),
        );
    }
}

fn done(sink: &mut Sink<'_>) {
    let lesson = sink.lesson;
    if placeholder(&lesson.summary) {
        sink.add(
            None,
            "done",
            "the lesson `summary` (shown on the done card) is empty or a placeholder".to_owned(),
        );
    }
    if lesson.summary_nl.as_deref().is_none_or(placeholder) {
        sink.add(
            None,
            "done",
            "the lesson `summary_nl` is missing or a placeholder".to_owned(),
        );
    }
    // A graded lesson (capstone, self-check) ends on the grade, not on a reading step.
    if lesson.kind.is_graded() {
        return;
    }
    match lesson.steps.last() {
        Some(last) if last.expect.is_none() && last.text.trim().chars().count() >= 40 => {}
        Some(last) => sink.add(
            Some(last),
            "done",
            "the last step must be a reading step that says what the learner can do now".to_owned(),
        ),
        None => sink.add(None, "done", "the lesson has no steps".to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lesson(steps: &str) -> Lesson {
        let head = "format = 1\nid = \"t\"\nversion = 1\ntitle = \"T\"\nsummary = \"A summary that is long enough.\"\nsummary_nl = \"Een samenvatting die lang genoeg is.\"\ntrack = \"start\"\nproject = \"@blank\"\n";
        Lesson::parse(&format!("{head}{steps}")).expect("parses")
    }

    fn rules(l: &Lesson) -> Vec<String> {
        lesson_quality(l, &Buttons::default())
            .into_iter()
            .map(|f| f.message)
            .collect()
    }

    const DONE: &str = "\n[[step]]\nid = \"done\"\ntitle = \"Done\"\ntext = \"You can place parts and know what each one does now.\"\n";

    #[test]
    fn a_ring_for_every_part_at_its_spot_is_clean() {
        let l = lesson(&format!(
            "[[step]]\nid = \"a\"\ntitle = \"Lay out\"\ntext = \"x\"\nhow = [\"Place **mcb** at the plain ring and **pb** at ring 1.\"]\npoint = {{ at = {{ page = \"1\", x = 60, y = 48 }} }}\nnote = [ {{ at = {{ page = \"1\", x = 96, y = 72 }}, text = \"Push button\" }} ]\nexpect = {{ tool = \"place\" }}\nsolve = [ {{ place = {{ symbol = \"iec/protection/mcb_1p\", page = \"1\", x = 60, y = 48 }} }}, {{ place = {{ symbol = \"iec/operators/pushbutton_no\", page = \"1\", x = 96, y = 72 }} }} ]\n{DONE}"
        ));
        assert!(rules(&l).is_empty(), "{:?}", rules(&l));
    }

    #[test]
    fn fewer_rings_than_parts_and_a_wrong_label_are_found() {
        let l = lesson(&format!(
            "[[step]]\nid = \"a\"\ntitle = \"Lay out\"\ntext = \"x\"\nhow = [\"Place **pb** at ring 1 and **coil** at ring 2.\"]\nnote = [ {{ at = {{ page = \"1\", x = 96, y = 72 }}, text = \"Coil\" }} ]\nexpect = {{ tool = \"place\" }}\nsolve = [ {{ place = {{ symbol = \"iec/operators/pushbutton_no\", page = \"1\", x = 96, y = 72 }} }}, {{ place = {{ symbol = \"iec/coils/relay\", page = \"1\", x = 168, y = 152 }} }} ]\n{DONE}"
        ));
        let r = rules(&l).join("\n");
        assert!(r.contains("places 2 parts but draws 1 rings"), "{r}");
        assert!(r.contains("labelled \"Coil\""), "{r}");
        assert!(r.contains("no ring within"), "{r}");
        assert!(r.contains("names ring 2"), "{r}");
    }

    #[test]
    fn a_push_button_badge_needs_a_hold_in_the_words() {
        let l = lesson(&format!(
            "[[step]]\nid = \"a\"\ntitle = \"Start\"\ntext = \"x\"\nhow = [\"Click the round badge on the start button **-S1**.\"]\nexpect = {{ coil_on = \"-K1\" }}\nsolve = [ {{ live_pole = {{ device = \"-S1\" }} }} ]\n{DONE}"
        ));
        let r = rules(&l).join("\n");
        assert!(r.contains("never says hold"), "{r}");
        assert!(r.contains("only reacts to a hold"), "{r}");
        let ok = lesson(&format!(
            "[[step]]\nid = \"a\"\ntitle = \"Start\"\ntext = \"x\"\nhow = [\"Press and hold the round badge of **-S1**.\", \"Click the round badge on the breaker **-F3**.\"]\nexpect = {{ coil_on = \"-K1\" }}\nsolve = [ {{ live_pole = {{ device = \"-S1\" }} }} ]\n{DONE}"
        ));
        assert!(rules(&ok).is_empty(), "{:?}", rules(&ok));
    }

    #[test]
    fn the_feeds_the_text_names_are_the_feeds_the_row_draws() {
        let l = lesson(&format!(
            "[[step]]\nid = \"a\"\ntitle = \"Feed\"\ntext = \"The feeds **L1** and **N** go in.\"\nexpect = {{ count = {{ kind = \"feed\", page = \"1\", at_least = 2 }} }}\nsolve = [ {{ feed_row = {{ names = [\"L1\", \"L2\"], page = \"1\", x = 10, y = 10 }} }} ]\n{DONE}"
        ));
        let r = rules(&l).join("\n");
        assert!(r.contains("names the feed **N**"), "{r}");
        assert!(!r.contains("**L1**"), "{r}");
    }

    #[test]
    fn a_look_step_must_not_tick_on_a_bare_key() {
        let l = lesson(&format!(
            "[[step]]\nid = \"a\"\ntitle = \"Browse the library\"\ntext = \"x\"\nexpect = {{ signal = \"wheel_opened\" }}\nsolve = [ {{ key = \"Q\", hold = 0.6 }} ]\n{DONE}"
        ));
        assert!(rules(&l).join("\n").contains("[ticks]"));
    }

    #[test]
    fn the_done_card_needs_a_real_summary_and_a_closing_reading_step() {
        let l = Lesson::parse(
            "format = 1\nid = \"t\"\nversion = 1\ntitle = \"T\"\nsummary = \"?\"\ntrack = \"start\"\nproject = \"@blank\"\n[[step]]\nid = \"a\"\ntitle = \"A\"\ntext = \"x\"\nexpect = { tool = \"place\" }\n",
        )
        .expect("parses");
        let r = rules(&l).join("\n");
        assert!(r.contains("`summary`"), "{r}");
        assert!(r.contains("`summary_nl`"), "{r}");
        assert!(r.contains("last step must be a reading step"), "{r}");
    }

    /// A -B device may be a sensor or a push button: the drawing decides, not the letter.
    #[test]
    fn a_b_tag_is_a_push_button_only_when_the_drawing_says_so() {
        let buttons = Buttons {
            known: [("B1".to_owned(), false), ("B2".to_owned(), true)].into(),
        };
        assert!(!buttons.is_button("-B1"), "a level switch");
        assert!(buttons.is_button("=A1+CAB-B2"), "a push button named B2");
        assert!(
            buttons.is_button("-S9"),
            "an unknown S is a placed push button"
        );
        assert!(!buttons.is_button("-B5"), "an unknown B is not assumed");
        let step = |tag: &str| {
            lesson(&format!(
                "[[step]]\nid = \"a\"\ntitle = \"Level\"\ntext = \"x\"\nhow = [\"Click the round badge on **{tag}**.\"]\nexpect = {{ coil_on = \"-K1\" }}\nsolve = [ {{ live_pole = {{ device = \"{tag}\" }} }} ]\n{DONE}"
            ))
        };
        assert!(lesson_quality(&step("-B1"), &buttons).is_empty());
        let r: Vec<String> = lesson_quality(&step("-B2"), &buttons)
            .into_iter()
            .map(|f| f.message)
            .collect();
        assert!(r.iter().any(|m| m.contains("never says hold")), "{r:?}");
    }

    /// The kinds come from the sample project's symbols.
    #[test]
    fn the_buttons_of_a_sample_project_are_read_from_its_symbols() {
        let mut doc = novo_core::Document::default();
        novo_tests::motor_starter(&mut doc).expect("builds");
        let buttons = Buttons::of(Some(doc.project()));
        let known: Vec<(&String, &bool)> = buttons.known.iter().collect();
        assert!(known.iter().any(|(_, b)| **b), "a push button: {known:?}");
        assert!(
            known.iter().any(|(_, b)| !**b),
            "a device that is not: {known:?}"
        );
    }

    #[test]
    fn a_lesson_with_no_next_is_a_dead_end_unless_it_ends_a_path() {
        let l = lesson(&format!(
            "[[step]]\nid = \"a\"\ntitle = \"A\"\ntext = \"x\"\n{DONE}"
        ));
        let mut cat = Catalog::default();
        let mut draft = l.clone();
        draft.status = Status::Draft;
        assert!(
            next_lesson(&cat, &draft).is_none(),
            "a draft is not checked"
        );
        let mut ready = l.clone();
        ready.status = Status::Ready;
        assert!(
            next_lesson(&cat, &ready)
                .expect("dead end")
                .message
                .contains("[next]")
        );
        let mut with_next = ready.clone();
        with_next.next = vec!["other".into()];
        assert!(next_lesson(&cat, &with_next).is_none());
        cat.paths
            .push(toml::from_str("id = \"p\"\ntitle = \"P\"\nlessons = [\"t\"]\n").expect("path"));
        assert!(next_lesson(&cat, &ready).is_none(), "the last of a path");
    }

    #[test]
    fn the_right_option_is_not_the_longest_and_not_always_in_the_same_place() {
        let q = |options: &str, answer: usize| {
            format!(
                "[[step]]\nid = \"q{answer}{}\"\ntitle = \"Q\"\ntext = \"x\"\nexpect = {{ predicted = true }}\nsolve = [ {{ choose = {answer} }} ]\n[step.predict]\noptions = {options}\nanswer = {answer}\nwhy = \"because\"\n",
                options.len()
            )
        };
        let bad = lesson(&format!(
            "{}{DONE}",
            q(
                "[\"Yes\", \"No\", \"It stays in because the holding contact keeps feeding it\"]",
                2
            )
        ));
        let r = rules(&bad).join("\n");
        assert!(
            r.contains("[answer] the right option is the longest"),
            "{r}"
        );
        let ok = lesson(&format!(
            "{}{DONE}",
            q("[\"It drops out\", \"It stays in\", \"It buzzes\"]", 1)
        ));
        assert!(rules(&ok).is_empty(), "{:?}", rules(&ok));
        let same = lesson(&format!(
            "{}{}{}{DONE}",
            q("[\"a1\", \"b22\", \"c333\"]", 0).replace("q0", "q0a"),
            q("[\"a1\", \"b22\", \"c333\"]", 0).replace("q0", "q0b"),
            q("[\"a1\", \"b22\", \"c333\"]", 0).replace("q0", "q0c")
        ));
        assert!(
            rules(&same).join("\n").contains("[answer-order]"),
            "{:?}",
            rules(&same)
        );
    }

    #[test]
    fn the_ratchet_key_names_lesson_step_and_rule() {
        let l = lesson(&format!(
            "[[step]]\nid = \"a\"\ntitle = \"Start\"\ntext = \"x\"\nhow = [\"Click the round badge on **-S1**.\"]\nexpect = {{ coil_on = \"-K1\" }}\n{DONE}"
        ));
        let found = lesson_quality(&l, &Buttons::default());
        let keys: Vec<String> = found.iter().map(key).collect();
        assert!(keys.contains(&"t/a [hold]".to_owned()), "{keys:?}");
        let allowed = parse_baseline("# old\nt/a [hold]\n");
        assert!(new_findings(&found, &allowed).is_empty());
    }
}
