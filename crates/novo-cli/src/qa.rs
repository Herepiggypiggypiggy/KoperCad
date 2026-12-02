//! `kopercad-cli qa`: the test and screenshot suite. Runs scenario files
//! (`qa/scenarios/*.qa`) against the real app through the control harness,
//! saves labelled screenshots, runs cheap layout checks and writes a
//! machine-readable `results.json` plus an audit `report.md`.
//!
//! See `docs/testing/qa-suite.md` for the scenario format and the workflow.

use std::fmt::Write as _;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use clap::{Args, Subcommand};
use serde_json::{Value, json};

use crate::testuser::{Server, TestUser, default_app};
use crate::{Failure, exit};

#[derive(Debug, Subcommand)]
pub(crate) enum Qa {
    /// Run scenario files (or every `.qa` file in a folder) and write the
    /// results, screenshots and an audit report.
    Run(Run),
    /// List the scenarios and what each one does.
    List {
        /// Scenario files or folders (default: `qa/scenarios`).
        paths: Vec<PathBuf>,
    },
    /// Turn a `results.json` back into the Markdown report.
    Report {
        /// The results file written by `qa run`.
        results: PathBuf,
    },
}

#[derive(Debug, Args)]
pub(crate) struct Run {
    /// Scenario files or folders (default: `qa/scenarios`).
    paths: Vec<PathBuf>,
    /// Window sizes in points; repeat for several. Default: 1366x768 and 1920x1080.
    #[arg(long = "size")]
    sizes: Vec<String>,
    /// Output folder (default: `target/qa/<time>`). For a report other threads
    /// read, use `/mnt/project-files/qa/<name>`.
    #[arg(long)]
    out: Option<PathBuf>,
    /// The KoperCAD program to start (default: `kopercad` beside this tool).
    #[arg(long)]
    app: Option<PathBuf>,
    /// Only scenarios whose file name or title contains this text.
    #[arg(long)]
    only: Option<String>,
    /// Include the long sweeps (every command, every lesson).
    #[arg(long)]
    slow: bool,
    /// Folder that scenario paths such as `crates/...` are relative to
    /// (default: the repository root found from the current folder).
    #[arg(long)]
    root: Option<PathBuf>,
}

pub(crate) fn run(cmd: Qa, out: &mut dyn Write) -> Result<i32, Failure> {
    match cmd {
        Qa::List { paths } => {
            let (found, bad) = load_all(&paths, None).map_err(usage)?;
            for b in &bad {
                eprintln!("qa: skipped scenario file {b}");
            }
            for s in found {
                writeln!(
                    out,
                    "{:<28} {:<14} {:>3} steps  {}{}",
                    s.file,
                    s.area,
                    s.steps.len(),
                    s.title,
                    if s.slow { "  [slow: --slow]" } else { "" }
                )
                .map_err(|e| Failure::new(exit::WRITE, e.to_string()))?;
            }
            Ok(exit::OK)
        }
        Qa::Report { results } => {
            let text = std::fs::read_to_string(&results)
                .map_err(|e| Failure::new(exit::READ, e.to_string()))?;
            let v: Value =
                serde_json::from_str(&text).map_err(|e| Failure::new(exit::READ, e.to_string()))?;
            let md = render_report(&v);
            let path = results.with_file_name("report.md");
            std::fs::write(&path, md).map_err(|e| Failure::new(exit::WRITE, e.to_string()))?;
            writeln!(out, "wrote {}", path.display())
                .map_err(|e| Failure::new(exit::WRITE, e.to_string()))?;
            Ok(exit::OK)
        }
        Qa::Run(r) => run_scenarios(r, out),
    }
}

fn usage(e: String) -> Failure {
    Failure::new(exit::USAGE, e.to_string())
}

// ---- scenario files -----------------------------------------------------

#[derive(Debug, Clone)]
pub(crate) struct Scenario {
    file: String,
    title: String,
    area: String,
    /// Sizes this scenario insists on (empty: the run's sizes).
    sizes: Vec<String>,
    /// Long scenarios (the sweeps) run only with `--slow`.
    slow: bool,
    /// Environment the app starts with (`@env NAME=VALUE`).
    env: Vec<(String, String)>,
    steps: Vec<StepLine>,
}

#[derive(Debug, Clone)]
struct StepLine {
    line: usize,
    text: String,
    words: Vec<String>,
}

/// The scenarios found, and the files that could not be read or parsed (file and reason): a
/// typo in one file must not stop the others.
fn load_all(paths: &[PathBuf], only: Option<&str>) -> Result<(Vec<Scenario>, Vec<String>), String> {
    let mut files = Vec::new();
    let defaults = [PathBuf::from("qa/scenarios")];
    if paths.is_empty() && !defaults[0].is_dir() {
        return Err(
            "there is no qa/scenarios folder here: run this from the repository root, or name a scenario file or folder"
                .into(),
        );
    }
    for p in if paths.is_empty() {
        &defaults[..]
    } else {
        paths
    } {
        if p.is_dir() {
            let mut inner: Vec<PathBuf> = std::fs::read_dir(p)
                .map_err(|e| format!("{}: {e}", p.display()))?
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.extension().is_some_and(|x| x == "qa"))
                .collect();
            inner.sort();
            files.extend(inner);
        } else {
            files.push(p.clone());
        }
    }
    let mut out = Vec::new();
    let mut bad = Vec::new();
    for f in files {
        let text = match std::fs::read_to_string(&f) {
            Ok(t) => t,
            Err(e) => {
                bad.push(format!("{}: {e}", f.display()));
                continue;
            }
        };
        let name = f
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("scenario")
            .trim_end_matches(".qa")
            .to_owned();
        let s = match parse_scenario(&name, &text) {
            Ok(s) => s,
            Err(e) => {
                bad.push(format!("{}: {e}", f.display()));
                continue;
            }
        };
        if only.is_none_or(|o| {
            let o = o.to_lowercase();
            s.file.to_lowercase().contains(&o) || s.title.to_lowercase().contains(&o)
        }) {
            out.push(s);
        }
    }
    if out.is_empty() {
        return Err(if bad.is_empty() {
            "no scenario files found".into()
        } else {
            format!("no scenario could be loaded:\n  {}", bad.join("\n  "))
        });
    }
    Ok((out, bad))
}

/// Largest window side a run accepts, in points: a bigger window than any
/// screen only makes the app and the virtual display hang.
pub(crate) const MAX_SIZE: u32 = 8192;

/// `WxH` with two positive whole numbers, each at most [`MAX_SIZE`]
/// (`1366x768`).
pub(crate) fn valid_size(s: &str) -> bool {
    s.split_once('x').is_some_and(|(w, h)| {
        matches!((w.parse::<u32>(), h.parse::<u32>()),
            (Ok(w), Ok(h)) if (1..=MAX_SIZE).contains(&w) && (1..=MAX_SIZE).contains(&h))
    })
}

/// Header lines `@title`, `@area`, `@sizes`, `@slow`, `@env`; every other non-blank, non-`#`
/// line is one step: a verb followed by words (quotes group words).
pub(crate) fn parse_scenario(file: &str, text: &str) -> Result<Scenario, String> {
    let mut s = Scenario {
        file: file.to_owned(),
        title: file.to_owned(),
        area: "General".into(),
        sizes: Vec::new(),
        slow: false,
        env: Vec::new(),
        steps: Vec::new(),
    };
    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let words = split_words(line).map_err(|e| format!("line {}: {e}", i + 1))?;
        if let Some(key) = words[0].strip_prefix('@') {
            let rest = words[1..].join(" ");
            match key {
                "title" => s.title = rest,
                "area" => s.area = rest,
                "sizes" => {
                    if let Some(bad) = words[1..].iter().find(|w| !valid_size(w)) {
                        return Err(format!(
                            "line {}: `{bad}` is not a size (write WIDTHxHEIGHT, like 1366x768, each side 1 to {MAX_SIZE})",
                            i + 1
                        ));
                    }
                    s.sizes = words[1..].to_vec();
                }
                "slow" => s.slow = true,
                "env" => {
                    let (name, value) = rest
                        .split_once('=')
                        .filter(|(n, _)| !n.is_empty())
                        .ok_or_else(|| format!("line {}: @env wants NAME=VALUE", i + 1))?;
                    s.env.push((name.to_owned(), value.to_owned()));
                }
                other => return Err(format!("line {}: unknown header @{other}", i + 1)),
            }
            continue;
        }
        if !KNOWN_VERBS.contains(&words[0].as_str()) {
            return Err(format!("line {}: unknown step `{}`", i + 1, words[0]));
        }
        s.steps.push(StepLine {
            line: i + 1,
            text: line.to_owned(),
            words,
        });
    }
    Ok(s)
}

const KNOWN_VERBS: &[&str] = &[
    "open",
    "fresh",
    "library",
    "user_catalog",
    "supplier_list",
    "macro_library",
    "shot",
    "wait",
    "wait_s",
    "frame_stats",
    "expect_popups_stable",
    "resize",
    "click_text",
    "click",
    "double_click",
    "move",
    "mouse_down",
    "mouse_up",
    "key_down",
    "key_up",
    "pad",
    "drag",
    "scroll",
    "key",
    "text",
    "answer_dialog",
    "import_table",
    "open_starter_example",
    "expect",
    "expect_not",
    "expect_scene",
    "expect_scene_not",
    "expect_dialog",
    "expect_file",
    "keep_file",
    "expect_enabled",
    "expect_disabled",
    "check_layout",
    "check_text",
    "check_blank",
    "expect_shots_differ",
    "tree",
    "sweep_commands",
    "sweep_lessons",
    "note",
    "try",
];

/// Splits on spaces; `"double quotes"` keep words together.
fn split_words(line: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut has = false;
    for c in line.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                has = true;
            }
            c if c.is_whitespace() && !quoted => {
                if has {
                    out.push(std::mem::take(&mut cur));
                    has = false;
                }
            }
            c => {
                cur.push(c);
                has = true;
            }
        }
    }
    if quoted {
        return Err("unclosed quote".into());
    }
    if has {
        out.push(cur);
    }
    Ok(out)
}

// ---- findings -----------------------------------------------------------

#[derive(Debug, Clone)]
pub(crate) struct Finding {
    pub severity: &'static str,
    pub kind: &'static str,
    pub area: String,
    pub title: String,
    pub scenario: String,
    pub size: String,
    pub steps: Vec<String>,
    pub expected: String,
    pub saw: String,
    pub screenshot: Option<String>,
}

impl Finding {
    fn json(&self, id: usize) -> Value {
        json!({
            "id": format!("F-{id:03}"),
            "severity": self.severity,
            "kind": self.kind,
            "area": self.area,
            "title": self.title,
            "scenario": self.scenario,
            "size": self.size,
            "steps": self.steps,
            "expected": self.expected,
            "saw": self.saw,
            "screenshot": self.screenshot,
        })
    }
}

// ---- cheap checks -------------------------------------------------------

fn rect(n: &Value) -> Option<[f64; 4]> {
    let r = n["rect"].as_array()?;
    Some([
        r[0].as_f64()?,
        r[1].as_f64()?,
        r[2].as_f64()?,
        r[3].as_f64()?,
    ])
}

/// A label for matching: icon glyphs (private-use characters) dropped, trimmed, lower case.
fn norm(label: &str) -> String {
    label
        .chars()
        .filter(|c| !('\u{e000}'..='\u{f8ff}').contains(c))
        .collect::<String>()
        .trim()
        .to_lowercase()
}

fn interactive(role: &str) -> bool {
    matches!(
        role.to_lowercase().as_str(),
        "button"
            | "menuitem"
            | "checkbox"
            | "radiobutton"
            | "textinput"
            | "combobox"
            | "slider"
            | "tab"
            | "link"
            | "switch"
    )
}

/// What the layout check found, as (severity, kind, title, detail).
pub(crate) type Hit = (&'static str, &'static str, String, String);

/// Longest plain label, in words, before it counts as explanation text. Explanations
/// belong behind a window's "?" (`window_help`); a label, a value or a result is shorter.
pub(crate) const TEXT_WORDS: usize = 8;

/// Longest neighbour, in words, that makes a long label a data table cell.
pub(crate) const CELL_NEIGHBOUR_WORDS: usize = 4;

/// Explanation text on screen: labels (not buttons, fields or menus) of more
/// than `max_words` words, from the widget tree. One finding lists them all.
///
/// With `skip_cells` (opt-in per scenario, `check_text N cells`) a label that
/// has SHORT labels (at most `CELL_NEIGHBOUR_WORDS` words each: maker, order
/// number, status) on both sides on its line, two or more in all, is a cell of a data table row, not
/// explanation text, and is not counted. A sentence next to other sentences, or
/// next to labels of any length that are not short, is still flagged. Without
/// `skip_cells` every long label counts.
pub(crate) fn text_hits(nodes: &[Value], max_words: usize, skip_cells: bool) -> Vec<Hit> {
    let is_label = |n: &Value| {
        n["role"]
            .as_str()
            .is_some_and(|r| r.eq_ignore_ascii_case("label"))
    };
    let label_rects: Vec<[f64; 4]> = nodes
        .iter()
        .filter(|n| is_label(n))
        .filter(|n| {
            n["label"].as_str().unwrap_or("").split_whitespace().count() <= CELL_NEIGHBOUR_WORDS
        })
        .filter_map(rect)
        .collect();
    let table_cell = |r: &[f64; 4]| {
        if !skip_cells {
            return false;
        }
        let mid = (r[1] + r[3]) / 2.0;
        let on_line = |o: &&[f64; 4]| o[1] <= mid && mid <= o[3];
        let left = label_rects.iter().filter(on_line).filter(|o| o[2] <= r[0]);
        let right = label_rects.iter().filter(on_line).filter(|o| o[0] >= r[2]);
        left.count() + right.count() >= 2
            && label_rects.iter().filter(on_line).any(|o| o[2] <= r[0])
            && label_rects.iter().filter(on_line).any(|o| o[0] >= r[2])
    };
    let mut long: Vec<(usize, String)> = Vec::new();
    for n in nodes {
        if !is_label(n) {
            continue;
        }
        let Some(r) = rect(n) else { continue };
        if r[2] <= r[0] || r[3] <= r[1] || table_cell(&r) {
            continue;
        }
        let label = n["label"].as_str().unwrap_or("");
        let words = label.split_whitespace().count();
        if words > max_words && !long.iter().any(|(_, l)| l == label) {
            long.push((words, label.to_owned()));
        }
    }
    if long.is_empty() {
        return Vec::new();
    }
    let total: usize = long.iter().map(|(w, _)| w).sum();
    let list = long
        .iter()
        .map(|(w, l)| format!("[{w} words] {}", short(l)))
        .collect::<Vec<_>>()
        .join("; ");
    vec![(
        "S3",
        "text",
        format!(
            "{} labels of more than {max_words} words on screen ({total} words)",
            long.len()
        ),
        format!("Explanation text goes behind the window's ? icon: {list}"),
    )]
}

/// Clipping, overlap, tiny targets and unlabelled buttons from the widget
/// tree. `window` is the window size in points. Cheap and heuristic: it flags
/// what a person should look at, it does not prove a layout wrong.
pub(crate) fn layout_hits(nodes: &[Value], window: (f64, f64)) -> Vec<Hit> {
    let mut hits: Vec<Hit> = Vec::new();
    let (w, h) = window;
    // Scroll bars: content that runs past the window on a scrolled axis is
    // scrolling, not clipping. A bar as wide as the window is a finding itself.
    let bars: Vec<[f64; 4]> = nodes
        .iter()
        .filter(|n| {
            n["role"]
                .as_str()
                .is_some_and(|r| r.eq_ignore_ascii_case("scrollbar"))
        })
        .filter_map(rect)
        .collect();
    let windows: Vec<[f64; 4]> = nodes
        .iter()
        .filter(|n| {
            n["role"]
                .as_str()
                .is_some_and(|r| r.eq_ignore_ascii_case("window"))
        })
        .filter_map(rect)
        .collect();
    let vertical_scroll = bars.iter().any(|b| b[3] - b[1] > b[2] - b[0]);
    let horizontal_scroll = bars.iter().any(|b| b[2] - b[0] > b[3] - b[1]);
    let wide_bar = bars
        .iter()
        .any(|b| b[2] - b[0] >= 0.9 * w && b[3] - b[1] < b[2] - b[0] && b[1] < 0.5 * h);
    let mut clipped = Vec::new();
    let mut tiny = Vec::new();
    let mut unlabelled = 0usize;
    let mut items: Vec<(String, String, [f64; 4])> = Vec::new();
    for n in nodes {
        let role = n["role"].as_str().unwrap_or("");
        let label = n["label"].as_str().unwrap_or("").to_owned();
        let Some(r) = rect(n) else { continue };
        if !interactive(role) || n["disabled"] == json!(true) {
            continue;
        }
        let (rw, rh) = (r[2] - r[0], r[3] - r[1]);
        if rw <= 0.0 || rh <= 0.0 {
            continue; // not laid out (hidden)
        }
        let cut_x = r[0] < -2.0 || r[2] > w + 2.0;
        let cut_y = r[1] < -2.0 || r[3] > h + 2.0;
        let scrolled = (cut_x && horizontal_scroll) || (cut_y && vertical_scroll);
        let fully_visible = !cut_x && !cut_y;
        if (cut_x || cut_y) && !scrolled {
            clipped.push(format!(
                "{role} '{}' {:?}",
                short(&label),
                r.map(f64::round)
            ));
        }
        // A button that is just one or two characters (a page crumb "1") is as wide as its text.
        if (rw < 8.0 || rh < 8.0) && norm(&label).chars().count() > 2 {
            tiny.push(format!("{role} '{}' {rw:.0}x{rh:.0}", short(&label)));
        }
        if label.trim().is_empty() && role.eq_ignore_ascii_case("button") {
            unlabelled += 1;
        }
        if fully_visible {
            items.push((role.to_owned(), label, r));
        }
    }
    if wide_bar {
        hits.push((
            "S3",
            "layout",
            "a toolbar needs horizontal scrolling at this window width".into(),
            "A scroll bar as wide as the window sits in the upper part of the window: some controls are reachable only by scrolling sideways.".into(),
        ));
    }
    if !clipped.is_empty() {
        hits.push((
            "S3",
            "layout",
            format!("{} control(s) cut off by the window edge", clipped.len()),
            clipped.join("; "),
        ));
    }
    if !tiny.is_empty() {
        hits.push((
            "S3",
            "layout",
            format!("{} control(s) smaller than 8 points", tiny.len()),
            tiny.join("; "),
        ));
    }
    // Overlap: two small, fully visible, labelled controls whose boxes share
    // most of the smaller one. Wide rows (list entries under a floating dock)
    // are left out on purpose; at most five pairs are named.
    let mut overlaps = Vec::new();
    for (i, a) in items.iter().enumerate() {
        for b in &items[i + 1..] {
            if a.1.trim().is_empty() || b.1.trim().is_empty() || a.1 == b.1 {
                continue;
            }
            // A dialog or floating panel lies over the page by design: only
            // controls inside the same window are compared.
            let home = |r: &[f64; 4]| {
                let (cx, cy) = ((r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0);
                windows
                    .iter()
                    .position(|w| cx >= w[0] && cx <= w[2] && cy >= w[1] && cy <= w[3])
            };
            if home(&a.2) != home(&b.2) {
                continue;
            }
            // A popup menu lies over the page by design.
            if a.0.eq_ignore_ascii_case("menuitem") != b.0.eq_ignore_ascii_case("menuitem") {
                continue;
            }
            let (aw, bw) = (a.2[2] - a.2[0], b.2[2] - b.2[0]);
            if aw > 300.0 || bw > 300.0 {
                continue;
            }
            let ox = (a.2[2].min(b.2[2]) - a.2[0].max(b.2[0])).max(0.0);
            let oy = (a.2[3].min(b.2[3]) - a.2[1].max(b.2[1])).max(0.0);
            let smaller = (aw * (a.2[3] - a.2[1])).min(bw * (b.2[3] - b.2[1]));
            if ox >= 4.0 && oy >= 4.0 && ox * oy >= 0.4 * smaller {
                overlaps.push(format!("'{}' over '{}'", short(&a.1), short(&b.1)));
            }
        }
    }
    if !overlaps.is_empty() {
        let n = overlaps.len();
        overlaps.truncate(5);
        hits.push((
            "S4",
            "layout-maybe",
            format!("{n} pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)"),
            overlaps.join("; "),
        ));
    }
    if unlabelled > 0 {
        hits.push((
            "S4",
            "accessibility",
            format!("{unlabelled} icon-only button(s) with no label in the widget tree"),
            "A screen reader and the test tool see no name; only a tooltip tells the user.".into(),
        ));
    }
    hits
}

/// A label cut to a readable length for a finding.
fn short(label: &str) -> String {
    let l = label.trim();
    if l.chars().count() > 40 {
        format!("{}...", l.chars().take(40).collect::<String>())
    } else {
        l.to_owned()
    }
}

/// Share of pixels that differ from the most common colour, 0 to 1. A frame
/// that is one flat colour (a blank or black window) gives about 0.
pub(crate) fn busy_fraction(png: &Path) -> Result<f64, String> {
    let img = image::open(png).map_err(|e| format!("{}: {e}", png.display()))?;
    let rgb = img.to_rgb8();
    let mut counts: std::collections::HashMap<[u8; 3], u32> = std::collections::HashMap::new();
    // Every 3rd pixel in both directions is plenty.
    let mut total = 0u32;
    for y in (0..rgb.height()).step_by(3) {
        for x in (0..rgb.width()).step_by(3) {
            *counts.entry(rgb.get_pixel(x, y).0).or_default() += 1;
            total += 1;
        }
    }
    let top = counts.values().copied().max().unwrap_or(0);
    Ok(if total == 0 {
        0.0
    } else {
        1.0 - f64::from(top) / f64::from(total)
    })
}

/// The share of pixels (sampled) that differ between two screenshots of the same size.
pub(crate) fn differing_fraction(a: &Path, b: &Path) -> Result<f64, String> {
    let open = |p: &Path| {
        image::open(p)
            .map(|i| i.to_rgb8())
            .map_err(|e| format!("{}: {e}", p.display()))
    };
    let (ia, ib) = (open(a)?, open(b)?);
    if ia.dimensions() != ib.dimensions() {
        return Err("the two shots have different sizes".into());
    }
    let (mut total, mut diff) = (0u32, 0u32);
    for y in (0..ia.height()).step_by(2) {
        for x in (0..ia.width()).step_by(2) {
            total += 1;
            let (p, q) = (ia.get_pixel(x, y).0, ib.get_pixel(x, y).0);
            if p.iter().zip(q).any(|(u, v)| u.abs_diff(v) > 6) {
                diff += 1;
            }
        }
    }
    Ok(if total == 0 {
        0.0
    } else {
        f64::from(diff) / f64::from(total)
    })
}

/// Lines of an app log that mean trouble.
pub(crate) fn log_trouble(log: &str) -> Vec<String> {
    log.lines()
        .filter(|l| {
            let l = l.to_lowercase();
            l.contains("panicked at")
                || l.contains("fatal runtime error")
                || l.contains("validation error")
                || l.contains("segmentation fault")
                || l.contains("stack overflow")
        })
        .take(6)
        .map(str::to_owned)
        .collect()
}

enum Palette {
    Ran,
    Disabled,
    Missing,
    /// The command field never took the typed text: windows left open by earlier commands kept
    /// the keyboard, so nothing can be said about this command yet.
    Desync,
}

/// (id, title) of each shipped lesson that is not a draft.
fn lesson_titles(root: &Path) -> Vec<(String, String)> {
    let dir = root.join("assets/lessons");
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(&dir) else {
        return out;
    };
    for e in rd.flatten() {
        let Ok(text) = std::fs::read_to_string(e.path().join("lesson.toml")) else {
            continue;
        };
        let field = |key: &str| {
            text.lines().find_map(|l| {
                let rest = l.strip_prefix(key)?.trim_start().strip_prefix('=')?;
                Some(rest.trim().trim_matches('"').to_owned())
            })
        };
        if field("status").as_deref() == Some("draft") {
            continue;
        }
        if let (Some(id), Some(title)) = (field("id"), field("title")) {
            out.push((id, title));
        }
    }
    out.sort();
    out
}

// ---- running ------------------------------------------------------------

struct StepResult {
    n: usize,
    text: String,
    status: &'static str,
    ms: u128,
    error: Option<String>,
    /// A measurement the step made (`frame_stats`), shown in the report.
    note: Option<String>,
}

struct ScenarioRun {
    name: String,
    title: String,
    area: String,
    size: String,
    status: &'static str,
    steps: Vec<StepResult>,
    shots: Vec<String>,
    /// Files an export wrote that the run kept (`keep_file`), relative to the output folder.
    files: Vec<String>,
    findings: Vec<usize>,
    seconds: f64,
}

struct Ctx<'a> {
    srv: Server,
    out: &'a Path,
    root: &'a Path,
    scenario: &'a Scenario,
    size: String,
    shot_n: usize,
    tree_n: usize,
    notes: Vec<String>,
    sweeps: &'a mut Vec<Value>,
    shots: Vec<String>,
    files: Vec<String>,
    done: Vec<String>,
    findings: &'a mut Vec<Finding>,
    mine: Vec<usize>,
    last_shot: Option<String>,
}

impl Ctx<'_> {
    fn add(
        &mut self,
        severity: &'static str,
        kind: &'static str,
        title: String,
        expected: &str,
        saw: String,
    ) {
        // One screenshot of the moment, so the finding always has a picture.
        let shot = self
            .take_shot(&format!("finding-{}", self.findings.len() + 1))
            .ok();
        self.findings.push(Finding {
            severity,
            kind,
            area: self.scenario.area.clone(),
            title,
            scenario: self.scenario.file.clone(),
            size: self.size.clone(),
            steps: self.done.clone(),
            expected: expected.to_owned(),
            saw,
            screenshot: shot,
        });
        self.mine.push(self.findings.len() - 1);
    }

    fn take_shot(&mut self, label: &str) -> Result<String, String> {
        self.shot_n += 1;
        let label: String = label
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' {
                    c
                } else {
                    '-'
                }
            })
            .collect();
        let name = format!(
            "{}-{}-{:02}-{}.png",
            self.scenario.file, self.size, self.shot_n, label
        );
        let path = self.srv.shot_file(&name)?;
        // The app writes where `--shots` points; keep the file there.
        let rel = path
            .strip_prefix(self.out)
            .map_or_else(|_| name.clone(), |p| p.to_string_lossy().replace('\\', "/"));
        self.shots.push(rel.clone());
        self.last_shot = Some(rel.clone());
        Ok(rel)
    }

    /// Runs each (id, label) through the command field and records what
    /// happened: found, unavailable, ran, new layout problems, a crash.
    fn sweep(&mut self, kind: &'static str, todo: Vec<(String, String)>) -> Result<(), String> {
        let mut rows: Vec<Value> = Vec::new();
        let total = todo.len();
        let mut before = self.layout_titles();
        for (i, (id, label)) in todo.into_iter().enumerate() {
            let log_before = std::fs::metadata(self.srv.app_log()).map_or(0, |m| m.len());
            self.done.push(format!("{kind}: {label} ({id})"));
            let mut outcome = self.run_in_palette(&label, kind == "lessons");
            if matches!(outcome, Ok(Palette::Desync)) {
                // Earlier commands left windows that keep the keyboard. Start the app afresh and
                // ask again, so the lost keyboard is not reported as a missing command.
                self.reset_sweep_app()?;
                before = self.layout_titles();
                outcome = self.run_in_palette(&label, kind == "lessons");
            }
            let mut status = "ran";
            match outcome {
                Ok(Palette::Desync) => {
                    status = "not-found";
                    self.add(
                        "S3",
                        "palette",
                        format!("The command field takes no typing before {label}"),
                        "typing in the command field works on a freshly started app",
                        format!(
                            "the text `{label}` never appeared in the field after a restart ({id})"
                        ),
                    );
                }
                Ok(Palette::Ran) => {}
                Ok(Palette::Disabled) => status = "unavailable",
                Ok(Palette::Missing) => {
                    status = "not-found";
                    self.add(
                        "S3",
                        "palette",
                        format!("{label} is not found by its own name in the command field"),
                        "typing the label lists the command",
                        format!("no row starting with `{label}` after typing it ({id})"),
                    );
                }
                Err(e) => {
                    status = "crashed";
                    self.add(
                        "S1",
                        "crash",
                        format!("{label} stopped the app"),
                        "the command runs or reports why not",
                        e,
                    );
                    // Carry on with a fresh app.
                    self.reset_sweep_app()?;
                }
            }
            if status == "ran" {
                if let (Ok(nodes), Ok(win)) = (self.tree(), self.window()) {
                    let hits = layout_hits(&nodes, win);
                    for (sev, k, title, detail) in &hits {
                        if !before.contains(title) {
                            self.add(
                                sev,
                                k,
                                format!("after {label}: {title}"),
                                "no new layout problem",
                                detail.clone(),
                            );
                        }
                    }
                    // The next command is judged against this state.
                    before = hits.into_iter().map(|h| h.2).collect();
                }
                let grown = std::fs::read_to_string(self.srv.app_log())
                    .map(|t| t.get(log_before as usize..).unwrap_or("").to_owned())
                    .unwrap_or_default();
                let trouble = log_trouble(&grown);
                if !trouble.is_empty() {
                    self.add(
                        "S1",
                        "log",
                        format!("{label} made the app log a panic or GPU error"),
                        "a clean log",
                        trouble.join(" | "),
                    );
                }
            }
            self.done.pop();
            rows.push(json!({"id": id, "label": label, "status": status}));
            // Whatever it opened, close it again.
            let _ = self.srv.tool("key", &json!({"keys": "Escape Escape"}));
            if (i + 1) % 25 == 0 {
                eprintln!("  ... {}/{total} {kind}", i + 1);
            }
        }
        let count = |s: &str| rows.iter().filter(|r| r["status"] == s).count();
        self.sweeps.push(json!({
            "scenario": self.scenario.file, "size": self.size, "kind": kind,
            "total": rows.len(), "ran": count("ran"), "unavailable": count("unavailable"),
            "not_found": count("not-found"), "crashed": count("crashed"), "rows": rows,
        }));
        Ok(())
    }

    /// A fresh app on the starter example, the state a sweep starts from.
    fn reset_sweep_app(&mut self) -> Result<(), String> {
        self.srv.stop();
        self.srv.set_project(None);
        self.srv.ensure()?;
        let _ = self.step(&["open_starter_example".into()]);
        let _ = self.srv.tool("wait", &json!({"frames": 20}));
        Ok(())
    }

    fn layout_titles(&mut self) -> Vec<String> {
        match (self.tree(), self.window()) {
            (Ok(nodes), Ok(win)) => layout_hits(&nodes, win).into_iter().map(|h| h.2).collect(),
            _ => Vec::new(),
        }
    }

    /// Opens the command field, types `label`, clicks the row that starts
    /// with it (a lesson row ends in "Lesson").
    fn run_in_palette(&mut self, label: &str, lesson: bool) -> Result<Palette, String> {
        // A window left open by an earlier command can keep the keyboard: the field then stays
        // empty. Try again, a little slower, before calling the command missing.
        let mut nodes = Vec::new();
        let mut typed_ok = false;
        for attempt in 0..3u32 {
            self.srv.tool("key", &json!({"keys": "Escape"}))?;
            if attempt > 0 {
                self.srv.tool("key", &json!({"keys": "Escape"}))?;
            }
            self.srv.tool("key", &json!({"keys": "ctrl+k"}))?;
            self.srv.tool("wait", &json!({"frames": 2 + 6 * attempt}))?;
            self.srv.tool("text", &json!({"text": label}))?;
            self.srv.tool("wait", &json!({"frames": 2 + 6 * attempt}))?;
            nodes = self.tree()?;
            let typed = nodes.iter().any(|n| {
                n["role"]
                    .as_str()
                    .is_some_and(|r| r.eq_ignore_ascii_case("textinput"))
                    && (n["label"].as_str() == Some(label) || n["value"].as_str() == Some(label))
            });
            if typed {
                typed_ok = true;
                break;
            }
        }
        let row = nodes.iter().find(|n| {
            let l = n["label"].as_str().unwrap_or("").trim_start();
            n["role"]
                .as_str()
                .is_some_and(|r| r.eq_ignore_ascii_case("button"))
                && l.strip_prefix(label)
                    .is_some_and(|rest| rest.starts_with("  ") || rest.starts_with(':'))
                && (!lesson || l.len() > label.len() + 3)
        });
        let Some(row) = row else {
            return Ok(if typed_ok {
                Palette::Missing
            } else {
                Palette::Desync
            });
        };
        if row["disabled"] == json!(true) {
            return Ok(Palette::Disabled);
        }
        let r = rect(row).ok_or("row has no rect")?;
        // A row below the window edge is scrolled out: Enter takes the first.
        if r[3] > 760.0 {
            self.srv.tool("key", &json!({"keys": "Enter"}))?;
        } else {
            let args = json!({"x": (r[0] + r[2]) / 2.0, "y": (r[1] + r[3]) / 2.0});
            self.srv.tool("click", &args)?;
        }
        self.srv.tool("wait", &json!({"frames": 6}))?;
        // Still answering?
        self.tree()?;
        Ok(Palette::Ran)
    }

    fn tree(&mut self) -> Result<Vec<Value>, String> {
        let r = self.srv.send(json!({"cmd": "ui_tree"}))?;
        Ok(r["nodes"].as_array().cloned().unwrap_or_default())
    }

    /// With `KOPERCAD_QA_TEXT_AUDIT=<file>` every screenshot also appends the
    /// labels of more than [`TEXT_WORDS`] words on screen to that file (tab
    /// separated: scenario, size, shot label, words, text): the program-wide
    /// inventory of explanation text. Best effort; never a finding.
    fn audit_text(&mut self, shot: &str) {
        let Some(path) = std::env::var_os("KOPERCAD_QA_TEXT_AUDIT") else {
            return;
        };
        let Ok(nodes) = self.tree() else { return };
        let mut lines = String::new();
        let mut seen: Vec<&str> = Vec::new();
        for n in &nodes {
            let role = n["role"].as_str().unwrap_or("");
            let label = n["label"].as_str().unwrap_or("");
            let words = label.split_whitespace().count();
            if role.eq_ignore_ascii_case("label") && words > TEXT_WORDS && !seen.contains(&label) {
                seen.push(label);
                lines.push_str(&format!(
                    "{}\t{}\t{shot}\t{words}\t{}\n",
                    self.scenario.file,
                    self.size,
                    label.replace(['\t', '\n'], " ")
                ));
            }
        }
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
        {
            use std::io::Write as _;
            let _ = f.write_all(lines.as_bytes());
        }
    }

    fn window(&mut self) -> Result<(f64, f64), String> {
        let r = self.srv.send(json!({"cmd": "info"}))?;
        Ok((
            r["size"][0].as_f64().unwrap_or(0.0),
            r["size"][1].as_f64().unwrap_or(0.0),
        ))
    }

    /// `~/` is the app's own home folder (where exports without a file dialog
    /// land, e.g. `~/Documents/KoperCAD/*.pdf`); other relative paths start at the repository.
    fn resolve(&self, p: &str) -> Result<PathBuf, String> {
        if let Some(rest) = p.strip_prefix("~/") {
            return app_home_path(rest);
        }
        let p = PathBuf::from(p);
        Ok(if p.is_absolute() {
            p
        } else {
            self.root.join(p)
        })
    }

    /// Runs one step. `Err` stops the scenario (the app is gone or the step
    /// cannot go on); findings are recorded and the run continues.
    fn step(&mut self, words: &[String]) -> Result<(), String> {
        let a = |i: usize| words.get(i).map(String::as_str);
        let need = |i: usize, what: &str| a(i).ok_or_else(|| format!("{} needs {what}", words[0]));
        let num = |i: usize, what: &str| -> Result<f64, String> {
            need(i, what)?
                .parse::<f64>()
                .map_err(|_| format!("{} needs a number for {what}", words[0]))
        };
        match words[0].as_str() {
            "open" => {
                let mut p = self.resolve(need(1, "a project file")?)?;
                if !p.exists() {
                    return Err(format!("project file {} not found", p.display()));
                }
                // A project in the repository is opened as a copy: the app autosaves edits,
                // and a run must not change a committed fixture.
                if p.starts_with(self.root) {
                    let dir = std::env::temp_dir()
                        .join(format!("kopercad-qa-open-{}", std::process::id()));
                    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                    let copy = dir.join(p.file_name().unwrap_or_default());
                    std::fs::copy(&p, &copy)
                        .map_err(|e| format!("copying {}: {e}", p.display()))?;
                    p = copy;
                }
                self.srv.stop();
                // A project under `~/` was saved by this run: keep the profile folder it lives in.
                self.srv.keep_profile(words[1].starts_with("~/"));
                self.srv.set_project(Some(p));
                self.srv.ensure()?;
                Ok(())
            }
            "library" => {
                let dir = self.resolve(need(1, "a library folder")?)?;
                if !dir.join("records.json").exists() {
                    return Err(format!(
                        "library folder {} has no records.json",
                        dir.display()
                    ));
                }
                // Restart with the library in the profile; every later launch
                // of the scenario has it too.
                self.srv.stop();
                self.srv.keep_profile(false);
                self.srv.set_library_seed(Some(dir));
                self.srv.ensure()
            }
            "user_catalog" => {
                let file = self.resolve(need(1, "a parts catalog file")?)?;
                if !file.exists() {
                    return Err(format!("catalog file {} not found", file.display()));
                }
                // Restart with the catalog in the profile; every later launch
                // of the scenario has it too.
                self.srv.stop();
                self.srv.keep_profile(false);
                self.srv.set_catalog_seed(Some(file));
                self.srv.ensure()
            }
            "macro_library" => {
                let dir = self.resolve(need(1, "a folder of macros")?)?;
                if !dir.is_dir() {
                    return Err(format!("macro folder {} not found", dir.display()));
                }
                // Restart with the macros in the profile; every later launch
                // of the scenario has them too.
                self.srv.stop();
                self.srv.keep_profile(false);
                self.srv.set_macro_seed(Some(dir));
                self.srv.ensure()
            }
            "supplier_list" => {
                let file = self.resolve(need(1, "a suppliers.json file")?)?;
                if !file.exists() {
                    return Err(format!("supplier list {} not found", file.display()));
                }
                // Restart with the list in the profile; every later launch of
                // the scenario has it too.
                self.srv.stop();
                self.srv.keep_profile(false);
                self.srv.set_supplier_seed(Some(file));
                self.srv.ensure()
            }
            "fresh" => {
                self.srv.stop();
                self.srv.keep_profile(false);
                self.srv.set_project(None);
                self.srv.ensure()
            }
            "shot" => {
                let label = need(1, "a label")?;
                self.take_shot(label)?;
                self.audit_text(label);
                Ok(())
            }
            "wait" => {
                let frames = a(1).map_or(Ok(4.0), |_| num(1, "frames"))?;
                if !(1.0..=600.0).contains(&frames) {
                    eprintln!(
                        "qa: warning: {}: `wait {frames}` is outside 1..600 frames and is clamped (use wait_s for long waits)",
                        self.scenario.file
                    );
                }
                self.srv
                    .tool("wait", &json!({"frames": frames}))
                    .map(|_| ())
            }
            "wait_s" => {
                // Real seconds, for work that runs on the wall clock (a
                // solver on its own thread); `wait` counts frames, which
                // pass faster in a small window.
                let secs = num(1, "seconds")?;
                if !secs.is_finite() {
                    return Err("wait_s needs a finite number of seconds".into());
                }
                if !(0.0..=300.0).contains(&secs) {
                    eprintln!(
                        "qa: warning: {}: `wait_s {secs}` is outside 0..300 seconds and is clamped",
                        self.scenario.file
                    );
                }
                let secs = secs.clamp(0.0, 300.0);
                std::thread::sleep(std::time::Duration::from_secs_f64(secs));
                self.srv.tool("wait", &json!({"frames": 4})).map(|_| ())
            }
            "frame_stats" => {
                // `frame_stats [pan|zoom|none] [frames]`: how long frames take
                // with the page moving; the numbers go into the step list.
                let motion = a(1).unwrap_or("pan").to_owned();
                let frames = a(2).map_or(Ok(120.0), |_| num(2, "frames"))?;
                let r = self
                    .srv
                    .send(json!({"cmd": "frame_stats", "motion": motion, "frames": frames}))?;
                let s = &r["frame_stats"];
                let f = |k: &str, q: &str| s[k][q].as_f64().unwrap_or(f64::NAN);
                self.notes.push(format!(
                    "frame_stats {motion}, {} frames: UI pass {:.1} ms mean, {:.1} median, {:.1} p95, {:.1} worst; whole frame {:.1} mean, {:.1} median, {:.1} p95, {:.1} worst (ms)",
                    s["frames"],
                    f("pass_ms", "mean"),
                    f("pass_ms", "median"),
                    f("pass_ms", "p95"),
                    f("pass_ms", "max"),
                    f("period_ms", "mean"),
                    f("period_ms", "median"),
                    f("period_ms", "p95"),
                    f("period_ms", "max"),
                ));
                Ok(())
            }
            "expect_popups_stable" => {
                // `expect_popups_stable [frames]`: with a menu or popup open, run
                // frames and fail if it closed, reopened or jumped (the flashing
                // and twitching of a menu that is rebuilt every frame).
                let frames = a(1).map_or(Ok(60.0), |_| num(1, "frames"))?;
                let r = self
                    .srv
                    .send(json!({"cmd": "watch_popups", "frames": frames}))?;
                let w = &r["watch_popups"];
                let n = |k: &str| w[k].as_u64().unwrap_or(0);
                let line = format!(
                    "popups over {} frames: {} open at the start, {} at the end, closed in {}, opened in {}, moved in {}, restacked in {}",
                    w["frames"],
                    n("open_first"),
                    n("open_last"),
                    n("closed"),
                    n("opened"),
                    n("moved"),
                    n("reordered")
                );
                self.notes.push(line.clone());
                if n("open_first") == 0 {
                    return Err(format!("no popup or menu was open to watch ({line})"));
                }
                if n("closed") + n("opened") + n("moved") + n("reordered") > 0 {
                    return Err(format!("a menu is not steady: {line}"));
                }
                Ok(())
            }
            "resize" => {
                let args = json!({"w": num(1, "w")?, "h": num(2, "h")?});
                self.srv.tool("resize", &args)?;
                self.srv.tool("wait", &json!({"frames": 10}))?;
                let w = self.window()?;
                self.notes
                    .push(format!("window after resize: {}x{}", w.0, w.1));
                Ok(())
            }
            "click_text" => {
                // `click_text "Reports" #2` picks the second match: the same
                // label can be a menu and a workspace button.
                let want = need(1, "the label")?.to_lowercase();
                let mut role = None;
                let mut nth = 1usize;
                for w in &words[2..] {
                    if let Some(n) = w.strip_prefix('#') {
                        nth = n.parse().map_err(|_| format!("bad index {w}"))?;
                    } else {
                        role = Some(w.to_lowercase());
                    }
                }
                let nodes = self.tree()?;
                let ok = |n: &&Value, exact: bool| {
                    let label = norm(n["label"].as_str().unwrap_or(""));
                    (if exact {
                        label == want
                    } else {
                        label.contains(&want)
                    }) && n["disabled"] != json!(true)
                        && role.as_ref().is_none_or(|r| {
                            n["role"]
                                .as_str()
                                .is_some_and(|x| x.eq_ignore_ascii_case(r))
                        })
                        && rect(n).is_some_and(|r| r[2] > r[0] && r[3] > r[1])
                };
                let mut hits: Vec<&Value> = nodes.iter().filter(|n| ok(n, true)).collect();
                if hits.is_empty() {
                    hits = nodes.iter().filter(|n| ok(n, false)).collect();
                }
                let n = hits.get(nth - 1).ok_or_else(|| {
                    format!("no enabled widget labelled `{}` (match {nth})", words[1])
                })?;
                let r = rect(n).ok_or("widget has no rect")?;
                let args = json!({"x": (r[0] + r[2]) / 2.0, "y": (r[1] + r[3]) / 2.0});
                self.srv.tool("click", &args).map(|_| ())
            }
            "double_click" => {
                let args = json!({"x": num(1, "x")?, "y": num(2, "y")?, "count": 2});
                self.srv.tool("click", &args).map(|_| ())
            }
            "click" | "move" => {
                let mut args = json!({"x": num(1, "x")?, "y": num(2, "y")?});
                // `click X Y right` (or `middle`) presses that button; `double`
                // presses twice fast enough to count as a double click; `ctrl`
                // and `shift` hold those keys, in any order.
                if words[0] == "click" {
                    let mut held = Vec::new();
                    for word in &words[3.min(words.len())..] {
                        match word.as_str() {
                            "ctrl" | "shift" => held.push(json!(word)),
                            "right" | "middle" => args["button"] = json!(word),
                            "double" => args["count"] = json!(2),
                            other => {
                                return Err(format!(
                                    "click: `{other}` is not right, middle, double, ctrl or shift"
                                ));
                            }
                        }
                    }
                    if !held.is_empty() {
                        args["modifiers"] = json!(held);
                    }
                }
                self.srv.tool(&words[0], &args).map(|_| ())
            }
            // Press or release at a point and leave it, to take a picture mid-drag (`move` between).
            "mouse_down" | "mouse_up" => {
                let mut args = json!({"x": num(1, "x")?, "y": num(2, "y")?});
                pointer_words(&words[3.min(words.len())..], &mut args)?;
                self.srv.tool(&words[0], &args).map(|_| ())
            }
            // Hold a key down or let it go, for rows that need a held key (Q for the place wheel,
            // Space for pan): `key_down q`, `wait 20`, `key_up q`.
            "key_down" | "key_up" => {
                let keys = words[1..].join(" ");
                if keys.is_empty() {
                    return Err(format!("{} needs a key", words[0]));
                }
                let phase = if words[0] == "key_down" { "down" } else { "up" };
                self.srv
                    .tool("key", &json!({"keys": keys, "phase": phase}))
                    .map(|_| ())
            }
            // The fake gamepad of the control mode: `pad axis left_y 0.8`, `pad button south down`,
            // `pad disconnect`, `pad connect`, `pad centre`.
            "pad" => {
                let req = match need(1, "axis, button, connect, disconnect or centre")? {
                    "axis" => {
                        json!({"cmd": "pad", "axis": need(2, "an axis name")?, "value": num(3, "value")?})
                    }
                    "button" => {
                        let down = match need(3, "down or up")? {
                            "down" => true,
                            "up" => false,
                            other => {
                                return Err(format!("pad button: `{other}` is not down or up"));
                            }
                        };
                        json!({"cmd": "pad", "button": need(2, "a button name")?, "down": down})
                    }
                    "connect" => json!({"cmd": "pad", "connect": true}),
                    "disconnect" => json!({"cmd": "pad", "connect": false}),
                    "centre" | "center" => json!({"cmd": "pad", "centre": true}),
                    other => {
                        return Err(format!(
                            "pad: `{other}` is not axis, button, connect, disconnect or centre"
                        ));
                    }
                };
                self.srv.send(req).map(|_| ())
            }
            // `drag X1 Y1 X2 Y2 [STEPS] [right|middle] [ctrl] [shift] [alt]`
            "drag" => {
                let mut args = json!({"from": [num(1, "x1")?, num(2, "y1")?],
                                  "to": [num(3, "x2")?, num(4, "y2")?]});
                let mut rest = &words[5.min(words.len())..];
                if let Some(n) = rest.first().and_then(|w| w.parse::<f64>().ok()) {
                    args["steps"] = json!(n);
                    rest = &rest[1..];
                }
                pointer_words(rest, &mut args)?;
                self.srv.tool("drag", &args).map(|_| ())
            }
            // `scroll X Y DY [line|page] [ctrl] [shift] [alt]`: `line` is a real wheel (zooms the
            // canvas); the default is a trackpad (points, pans).
            "scroll" => {
                let mut args = json!({"x": num(1, "x")?, "y": num(2, "y")?, "dy": num(3, "dy")?});
                pointer_words(&words[4.min(words.len())..], &mut args)?;
                self.srv.tool("scroll", &args).map(|_| ())
            }
            "key" => {
                let keys = words[1..].join(" ");
                if keys.is_empty() {
                    return Err("key needs keys".into());
                }
                self.srv.tool("key", &json!({"keys": keys})).map(|_| ())
            }
            "text" => self
                .srv
                .tool("text", &json!({"text": words[1..].join(" ")}))
                .map(|_| ()),
            "answer_dialog" => {
                let p = self.resolve(need(1, "a path")?)?;
                // Only the app's home folder is created on demand; a typo elsewhere must not leave folders behind.
                if words[1].starts_with("~/")
                    && let Some(dir) = p.parent()
                {
                    let _ = std::fs::create_dir_all(dir);
                }
                self.srv
                    .tool("answer_dialog", &json!({"path": p.to_string_lossy()}))
                    .map(|_| ())
            }
            "open_starter_example" => {
                // `open_starter_example`: the setup step of most scenarios. "Open
                // example" opens the Templates and examples window; the
                // motor starter is its first example tile.
                let w = |s: &[&str]| s.iter().map(|x| (*x).to_owned()).collect::<Vec<_>>();
                self.step(&w(&["click_text", "Open example"]))?;
                self.step(&w(&["wait", "10"]))?;
                self.step(&w(&["text", "starter"]))?;
                self.step(&w(&["wait", "4"]))?;
                self.step(&w(&["click_text", "Open motor starter example"]))?;
                self.step(&w(&["wait", "4"]))?;
                self.step(&w(&["click_text", "Open", "Button"]))?;
                self.step(&w(&["wait", "20"]))
            }
            "import_table" => {
                // `import_table FILE`: File > Import... > Import parts table,
                // with the file dialog answered, so a scenario can
                // screenshot the mapping, rows and refusal screens.
                let file = need(1, "a table file")?.to_owned();
                let w = |s: &[&str]| s.iter().map(|x| (*x).to_owned()).collect::<Vec<_>>();
                self.step(&w(&["answer_dialog", &file]))?;
                self.step(&w(&["click_text", "File"]))?;
                self.step(&w(&["wait", "4"]))?;
                self.step(&w(&["click_text", "Import..."]))?;
                self.step(&w(&["wait", "4"]))?;
                self.step(&w(&["text", "table"]))?;
                self.step(&w(&["wait", "4"]))?;
                self.step(&w(&["click_text", "Import parts table"]))?;
                self.step(&w(&["wait", "2"]))?;
                self.step(&w(&["click_text", "Import", "Button", "#1"]))?;
                self.step(&w(&["wait", "20"]))
            }
            "expect" | "expect_not" => {
                let want = need(1, "text")?.to_lowercase();
                let nodes = self.tree()?;
                let present = nodes.iter().any(|n| {
                    n["label"]
                        .as_str()
                        .is_some_and(|l| l.to_lowercase().contains(&want))
                        || n["value"]
                            .as_str()
                            .is_some_and(|l| l.to_lowercase().contains(&want))
                });
                if words[0] == "expect" && !present {
                    self.add(
                        "S3",
                        "expect",
                        format!("`{}` not on screen", words[1]),
                        &format!("a control or text containing `{}`", words[1]),
                        "not found in the widget tree".into(),
                    );
                } else if words[0] == "expect_not" && present {
                    self.add(
                        "S3",
                        "expect",
                        format!("`{}` is on screen", words[1]),
                        &format!("nothing containing `{}`", words[1]),
                        "found in the widget tree".into(),
                    );
                }
                Ok(())
            }
            "expect_enabled" | "expect_disabled" => {
                // The control with this label (exact first) is enabled or disabled.
                let want = need(1, "a label")?.trim().to_lowercase();
                let nodes = self.tree()?;
                let label = |n: &Value| norm(n["label"].as_str().unwrap_or(""));
                let node = nodes
                    .iter()
                    .find(|n| label(n) == want && interactive(n["role"].as_str().unwrap_or("")))
                    .or_else(|| {
                        nodes.iter().find(|n| {
                            label(n).starts_with(&want)
                                && interactive(n["role"].as_str().unwrap_or(""))
                        })
                    });
                let Some(n) = node else {
                    let near: Vec<String> = nodes
                        .iter()
                        .filter(|n| label(n).contains(&want))
                        .map(|n| format!("{} {:?}", n["role"], n["label"]))
                        .collect();
                    return Err(format!(
                        "no control labelled `{}` (near: {})",
                        words[1],
                        near.join(", ")
                    ));
                };
                let disabled = n["disabled"] == json!(true);
                if (words[0] == "expect_disabled") != disabled {
                    let (exp, saw) = if disabled {
                        ("enabled", "disabled")
                    } else {
                        ("disabled", "enabled")
                    };
                    self.add(
                        "S3",
                        "expect",
                        format!("`{}` is {saw}", words[1]),
                        &format!("`{}` is {exp}", words[1]),
                        format!("the widget tree says {saw}"),
                    );
                }
                Ok(())
            }
            "expect_scene" => {
                let want = need(1, "text")?;
                let r = self.srv.send(json!({"cmd": "scene"}))?;
                if !r["scene"].to_string().contains(want) {
                    self.add(
                        "S3",
                        "expect",
                        format!("`{want}` not in the project data"),
                        &format!("the scene dump contains `{want}`"),
                        "not found".into(),
                    );
                }
                Ok(())
            }
            "expect_scene_not" => {
                let want = need(1, "text")?;
                let r = self.srv.send(json!({"cmd": "scene"}))?;
                if r["scene"].to_string().contains(want) {
                    self.add(
                        "S3",
                        "expect",
                        format!("`{want}` is in the project data"),
                        &format!("the scene dump does not contain `{want}`"),
                        "found".into(),
                    );
                }
                Ok(())
            }
            "expect_dialog" => {
                // The native dialog cannot be screenshotted; its request line (title, filter,
                // suggested name) is what the app showed. Drains the dialog log.
                let want = need(1, "text")?;
                let r = self.srv.send(json!({"cmd": "dialogs"}))?;
                let lines: Vec<String> = r["requests"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|l| l.as_str().map(str::to_owned))
                            .collect()
                    })
                    .unwrap_or_default();
                for line in &lines {
                    eprintln!("  dialog  {line}");
                }
                if !lines.iter().any(|l| l.contains(want)) {
                    self.add(
                        "S3",
                        "expect",
                        format!("no dialog request containing `{want}`"),
                        &format!("a file dialog request contains `{want}`"),
                        lines.join(" | "),
                    );
                }
                Ok(())
            }
            "expect_file" => {
                let path = self.resolve(need(1, "path")?)?;
                let min: u64 = a(2).and_then(|w| w.parse().ok()).unwrap_or(1);
                let len = biggest_match(&path);
                if len < min {
                    self.add(
                        "S2",
                        "expect",
                        format!("file `{}` missing or too small", path.display()),
                        &format!("the file exists and has at least {min} bytes"),
                        format!("{len} bytes"),
                    );
                }
                Ok(())
            }
            "keep_file" => {
                // Copies what an export wrote into `files/` of the output
                // folder, so a reader of the report can open the real PDF.
                let path = self.resolve(need(1, "path")?)?;
                let found = match_paths(&path);
                if found.is_empty() {
                    self.add(
                        "S2",
                        "expect",
                        format!("file `{}` missing, nothing to keep", path.display()),
                        "the export wrote the file",
                        "not found".into(),
                    );
                    return Ok(());
                }
                let dir = self.out.join("files");
                std::fs::create_dir_all(&dir)
                    .map_err(|e| format!("creating {}: {e}", dir.display()))?;
                for f in found {
                    let base = f
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned();
                    let name = format!("{}-{}-{}", self.scenario.file, self.size, base)
                        .replace([' ', '(', ')'], "_");
                    std::fs::copy(&f, dir.join(&name))
                        .map_err(|e| format!("keeping {}: {e}", f.display()))?;
                    self.files.push(format!("files/{name}"));
                }
                Ok(())
            }
            "check_layout" => {
                let nodes = self.tree()?;
                let win = self.window()?;
                for (sev, kind, title, detail) in layout_hits(&nodes, win) {
                    self.add(
                        sev,
                        kind,
                        title,
                        "every control fully visible and not overlapped",
                        detail,
                    );
                }
                Ok(())
            }
            "check_text" => {
                let max = a(1)
                    .map(|v| {
                        v.parse::<usize>()
                            .map_err(|_| format!("bad word count {v}"))
                    })
                    .transpose()?
                    .unwrap_or(TEXT_WORDS);
                let skip_cells = match a(2) {
                    None => false,
                    Some("cells") => true,
                    Some(o) => return Err(format!("check_text option must be cells, not {o}")),
                };
                let nodes = self.tree()?;
                for (sev, kind, title, detail) in text_hits(&nodes, max, skip_cells) {
                    self.add(
                        sev,
                        kind,
                        title,
                        "no label longer than a few words; explanations behind the ? icon",
                        detail,
                    );
                }
                Ok(())
            }
            "expect_shots_differ" => {
                // Two earlier `shot`s of the same window must differ in at least this share of
                // pixels (default 1 %): a switch that only a picture can show has an effect.
                let (first, second) = (
                    need(1, "a first shot label")?,
                    need(2, "a second shot label")?,
                );
                let min = a(3)
                    .map(|v| v.parse::<f64>().map_err(|_| format!("bad percent {v}")))
                    .transpose()?
                    .unwrap_or(1.0);
                let find = |label: &str| -> Result<PathBuf, String> {
                    let tail = format!("-{label}.png");
                    self.shots
                        .iter()
                        .rev()
                        .find(|r| r.ends_with(&tail))
                        .map(|r| self.out.join(r))
                        .ok_or_else(|| format!("no shot named {label}"))
                };
                let (pa, pb) = (find(first)?, find(second)?);
                let share = differing_fraction(&pa, &pb)?;
                if share * 100.0 < min {
                    self.add(
                        "S3",
                        "no-change",
                        format!("{first} and {second} look the same"),
                        "at least the asked share of the pixels differ",
                        format!("{:.2} % of the pixels differ", share * 100.0),
                    );
                }
                Ok(())
            }
            "check_blank" => {
                let label = a(1).unwrap_or("blank-check");
                let rel = self.take_shot(label)?;
                let path = self.out.join(&rel);
                let busy = busy_fraction(&path)?;
                if busy < 0.02 {
                    self.add(
                        "S2",
                        "blank",
                        "the window is (almost) one flat colour".into(),
                        "a drawn workspace",
                        format!(
                            "only {:.2}% of pixels differ from the background",
                            busy * 100.0
                        ),
                    );
                }
                Ok(())
            }
            "sweep_commands" => {
                // Every command of the command field, by its own label.
                let mut group = None;
                let mut max = usize::MAX;
                for w in &words[1..] {
                    if let Some(n) = w.strip_prefix("max=") {
                        max = n.parse().map_err(|_| format!("bad {w}"))?;
                    } else {
                        group = Some(w.to_lowercase());
                    }
                }
                let skip = [
                    "file.new",
                    "file.open",
                    "file.open_read_only",
                    "file.recover",
                    "file.close",
                    "file.quit",
                ];
                let todo: Vec<(String, String)> = novo_workflow::commands::COMMANDS
                    .iter()
                    .filter(|c| !skip.contains(&c.id))
                    .filter(|c| group.as_ref().is_none_or(|g| c.group.to_lowercase() == *g))
                    .map(|c| (c.id.to_owned(), c.label.to_owned()))
                    .take(max)
                    .collect();
                self.sweep("commands", todo)
            }
            "sweep_lessons" => {
                let todo = lesson_titles(self.root);
                if todo.is_empty() {
                    return Err("no lessons found under assets/lessons".into());
                }
                self.sweep("lessons", todo)
            }
            "tree" => {
                // For scenario authors: every labelled widget, saved beside the logs.
                let nodes = self.tree()?;
                let filter = a(1).map(str::to_lowercase);
                let mut text = String::new();
                for n in &nodes {
                    let line = format!(
                        "{} '{}' {} {}",
                        n["role"].as_str().unwrap_or("?"),
                        n["label"].as_str().unwrap_or(""),
                        n["value"].as_str().unwrap_or(""),
                        n["rect"]
                    );
                    if filter
                        .as_ref()
                        .is_none_or(|f| line.to_lowercase().contains(f))
                    {
                        text.push_str(&line);
                        text.push('\n');
                    }
                }
                self.tree_n += 1;
                let name = format!(
                    "logs/{}-{}-tree-{}.txt",
                    self.scenario.file, self.size, self.tree_n
                );
                std::fs::write(self.out.join(name), text).map_err(|e| e.to_string())
            }
            "note" => Ok(()),
            "try" => {
                // A step whose failure should not end the scenario.
                if words.len() > 1 {
                    let _ = self.step(&words[1..]);
                }
                Ok(())
            }
            other => Err(format!("unknown step {other}")),
        }
    }
}

fn run_scenarios(r: Run, out: &mut dyn Write) -> Result<i32, Failure> {
    let root = match &r.root {
        Some(p) => p.clone(),
        None => repo_root().unwrap_or_else(|| PathBuf::from(".")),
    };
    let paths: Vec<PathBuf> = r
        .paths
        .iter()
        .map(|p| if p.exists() { p.clone() } else { root.join(p) })
        .collect();
    let paths = if paths.is_empty() {
        vec![root.join("qa/scenarios")]
    } else {
        paths
    };
    let (mut scenarios, unreadable) = load_all(&paths, r.only.as_deref()).map_err(usage)?;
    for b in &unreadable {
        eprintln!("qa: skipped scenario file {b}");
    }
    if !r.slow {
        scenarios.retain(|s| !s.slow);
    }
    if scenarios.is_empty() {
        return Err(usage("no scenario to run (the sweeps need --slow)".into()));
    }
    if let Some(bad) = r.sizes.iter().find(|z| !valid_size(z)) {
        return Err(usage(format!(
            "`{bad}` is not a size (write WIDTHxHEIGHT, like 1366x768, each side 1 to {MAX_SIZE})"
        )));
    }
    let sizes = if r.sizes.is_empty() {
        vec!["1366x768".to_owned(), "1920x1080".to_owned()]
    } else {
        r.sizes.clone()
    };
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let out_dir = r
        .out
        .clone()
        .unwrap_or_else(|| PathBuf::from(format!("target/qa/{stamp}")));
    std::fs::create_dir_all(out_dir.join("logs"))
        .map_err(|e| Failure::new(exit::WRITE, e.to_string()))?;

    let binary = binary_provenance(&r.app.clone().unwrap_or_else(default_app), &root);
    if let Some(w) = binary["warning"].as_str() {
        eprintln!("\n!!! WARNING: {w}\n!!! The pictures may not show the current code.\n");
        writeln!(out, "WARNING: {w}").ok();
    }
    let mut findings: Vec<Finding> = Vec::new();
    let mut runs: Vec<ScenarioRun> = Vec::new();
    let mut sweeps: Vec<Value> = Vec::new();
    let mut info = Value::Null;
    for sc in &scenarios {
        let these: &[String] = if sc.sizes.is_empty() {
            &sizes
        } else {
            &sc.sizes
        };
        for size in these {
            let started = Instant::now();
            let opts = TestUser::for_qa(r.app.clone(), size, out_dir.join("shots"), sc.env.clone());
            let mut ctx = Ctx {
                srv: Server::new(opts),
                out: &out_dir,
                root: &root,
                scenario: sc,
                size: size.clone(),
                shot_n: 0,
                tree_n: 0,
                notes: Vec::new(),
                sweeps: &mut sweeps,
                shots: Vec::new(),
                files: Vec::new(),
                done: Vec::new(),
                findings: &mut findings,
                mine: Vec::new(),
                last_shot: None,
            };
            writeln!(out, "== {} @ {}: {}", sc.file, size, sc.title).ok();
            let mut steps = Vec::new();
            let mut aborted = false;
            // The app starts on the first step, with a fresh profile.
            if let Err(e) = ctx.srv.ensure() {
                ctx.add(
                    "S1",
                    "crash",
                    "the app did not start".into(),
                    "a window and a control port",
                    e.clone(),
                );
                aborted = true;
            } else if let Ok(i) = ctx.srv.send(json!({"cmd": "info"})) {
                let want = size
                    .split_once('x')
                    .and_then(|(w, h)| Some([w.parse::<f64>().ok()?, h.parse::<f64>().ok()?]));
                let got = [i["size"][0].as_f64(), i["size"][1].as_f64()];
                if want.is_some_and(|w| got != [Some(w[0]), Some(w[1])]) {
                    ctx.add(
                        "S3",
                        "harness",
                        format!("the window is not {size}"),
                        &format!("a {size} window"),
                        format!(
                            "the window is {:?} points; shots at this size are not what was asked",
                            i["size"]
                        ),
                    );
                }
                if info.is_null() {
                    info = i;
                }
            }
            for (n, st) in sc.steps.iter().enumerate() {
                if aborted {
                    steps.push(StepResult {
                        n: n + 1,
                        text: st.text.clone(),
                        status: "skipped",
                        ms: 0,
                        error: None,
                        note: None,
                    });
                    continue;
                }
                let t = Instant::now();
                ctx.done.push(st.text.clone());
                let res = ctx.step(&st.words);
                let (status, error) = match res {
                    Ok(()) => ("ok", None),
                    Err(e) => {
                        // A step error: the app died or the step could not run.
                        let gone = e.contains("app gone") || e.contains("app closed");
                        let (sev, kind, title) = if gone {
                            (
                                "S1",
                                "crash",
                                "the app stopped responding or exited".to_owned(),
                            )
                        } else {
                            ("S3", "step", format!("step failed: {}", st.text))
                        };
                        let saw = e.clone();
                        ctx.add(sev, kind, title, "the step runs", saw);
                        aborted = true;
                        ("failed", Some(format!("line {}: {e}", st.line)))
                    }
                };
                writeln!(out, "  {:<7} {}", status, st.text).ok();
                steps.push(StepResult {
                    n: n + 1,
                    text: st.text.clone(),
                    status,
                    ms: t.elapsed().as_millis(),
                    error,
                    note: ctx.notes.pop().filter(|_| st.words[0] == "frame_stats"),
                });
            }
            // The app's own log: panics and GPU validation errors count.
            let log_path = ctx.srv.app_log();
            let _ = ctx.srv.send(json!({"cmd": "quit"}));
            std::thread::sleep(Duration::from_millis(300));
            ctx.srv.stop();
            if let Ok(log) = std::fs::read_to_string(&log_path) {
                let trouble = log_trouble(&log);
                if !trouble.is_empty() {
                    let mut f = Finding {
                        severity: "S1",
                        kind: "log",
                        area: sc.area.clone(),
                        title: "the app log reports a panic or GPU error".into(),
                        scenario: sc.file.clone(),
                        size: size.clone(),
                        steps: ctx.done.clone(),
                        expected: "a clean log".into(),
                        saw: trouble.join(" | "),
                        screenshot: ctx.last_shot.clone(),
                    };
                    if !trouble.iter().any(|l| l.contains("panicked")) {
                        f.severity = "S3";
                    }
                    ctx.findings.push(f);
                    ctx.mine.push(ctx.findings.len() - 1);
                }
                let _ = std::fs::copy(
                    &log_path,
                    out_dir.join(format!("logs/{}-{}.log", sc.file, size)),
                );
            }
            let failed = steps.iter().any(|s| s.status == "failed")
                || ctx.mine.iter().any(|&i| ctx.findings[i].severity != "S4");
            let status = if failed { "fail" } else { "pass" };
            runs.push(ScenarioRun {
                name: sc.file.clone(),
                title: sc.title.clone(),
                area: sc.area.clone(),
                size: size.clone(),
                status,
                steps,
                shots: ctx.shots.clone(),
                files: ctx.files.clone(),
                findings: ctx.mine.clone(),
                seconds: started.elapsed().as_secs_f64(),
            });
        }
    }

    let failing = runs.iter().filter(|r| r.status == "fail").count();
    let results = json!({
        "tool": "kopercad-cli qa run",
        "generated": stamp,
        "platform": std::env::consts::OS,
        "app_info": info,
        "binary": binary,
        "sizes": sizes,
        "summary": {
            "runs": runs.len(),
            "passed": runs.len() - failing,
            "failed": failing,
            "findings": findings.len(),
            "blocking": findings.iter().filter(|f| f.severity != "S4").count(),
        },
        "scenarios": runs.iter().map(|r| json!({
            "name": r.name, "title": r.title, "area": r.area, "size": r.size,
            "status": r.status, "seconds": (r.seconds * 10.0).round() / 10.0,
            "shots": r.shots,
            "files": r.files,
            "findings": r.findings.iter().map(|i| format!("F-{:03}", i + 1)).collect::<Vec<_>>(),
            "steps": r.steps.iter().map(|s| json!({
                "n": s.n, "step": s.text, "status": s.status, "ms": s.ms, "error": s.error, "note": s.note,
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "findings": findings.iter().enumerate().map(|(i, f)| f.json(i + 1)).collect::<Vec<_>>(),
        "sweeps": sweeps,
    });
    let rjson = serde_json::to_string_pretty(&results)
        .map_err(|e| Failure::new(exit::WRITE, e.to_string()))?;
    std::fs::write(out_dir.join("results.json"), rjson)
        .map_err(|e| Failure::new(exit::WRITE, e.to_string()))?;
    std::fs::write(out_dir.join("report.md"), render_report(&results))
        .map_err(|e| Failure::new(exit::WRITE, e.to_string()))?;
    std::fs::write(out_dir.join("summary.md"), render_summary(&results))
        .map_err(|e| Failure::new(exit::WRITE, e.to_string()))?;
    writeln!(
        out,
        "\n{} run(s), {} failed, {} finding(s). Report: {}",
        runs.len(),
        failing,
        findings.len(),
        out_dir.join("report.md").display()
    )
    .ok();
    if !unreadable.is_empty() {
        writeln!(
            out,
            "{} scenario file(s) skipped (not run):\n  {}",
            unreadable.len(),
            unreadable.join("\n  ")
        )
        .ok();
    }
    // The run's profile and the copies of committed projects it opened.
    let pid = std::process::id();
    for d in [
        format!("kopercad-test-user-{pid}"),
        format!("kopercad-qa-open-{pid}"),
    ] {
        let _ = std::fs::remove_dir_all(std::env::temp_dir().join(d));
    }
    Ok(if failing > 0 {
        exit::PROBLEMS
    } else if !unreadable.is_empty() {
        exit::USAGE
    } else {
        exit::OK
    })
}

fn repo_root() -> Option<PathBuf> {
    let mut d = std::env::current_dir().ok()?;
    loop {
        if d.join("Cargo.toml").exists() && d.join("crates").is_dir() {
            return Some(d);
        }
        if !d.pop() {
            return None;
        }
    }
}

/// A path under the app's own home folder. Only plain names are allowed: no
/// `..` and no root, so a scenario cannot leave that folder.
fn app_home_path(rest: &str) -> Result<PathBuf, String> {
    let plain = Path::new(rest)
        .components()
        .all(|c| matches!(c, std::path::Component::Normal(_)));
    if !plain {
        return Err(format!("`~/{rest}` leaves the app's home folder"));
    }
    Ok(std::env::temp_dir()
        .join(format!("kopercad-test-user-{}", std::process::id()))
        .join("home")
        .join(rest))
}

/// The files a path names: the file itself, or every file matching it when a
/// component has one `*` (`Motor*.pdf`, `*DXF/*.dxf`, `/tmp/run-*/out/*.pdf`).
/// Empty when nothing matches.
fn match_paths(path: &Path) -> Vec<PathBuf> {
    let mut found = vec![PathBuf::new()];
    for part in path.components() {
        let text = part.as_os_str().to_string_lossy().into_owned();
        let mut next = Vec::new();
        for base in &found {
            match text.split_once('*') {
                None => next.push(base.join(part.as_os_str())),
                Some((pre, post)) => {
                    for e in std::fs::read_dir(base).into_iter().flatten().flatten() {
                        let n = e.file_name().to_string_lossy().into_owned();
                        if n.len() >= pre.len() + post.len()
                            && n.starts_with(pre)
                            && n.ends_with(post)
                        {
                            next.push(e.path());
                        }
                    }
                }
            }
        }
        found = next;
    }
    found.retain(|p| p.is_file());
    found
}

/// Size of the file, or the biggest file when the last component has one `*`
/// (`Motor*.pdf`); 0 when nothing matches.
fn biggest_match(path: &Path) -> u64 {
    match_paths(path)
        .iter()
        .filter_map(|p| std::fs::metadata(p).ok())
        .map(|m| m.len())
        .max()
        .unwrap_or(0)
}

// ---- report -------------------------------------------------------------

/// The merge-gate view: one row per scenario, one column per window size,
/// then only the blocking findings (S1 to S3). Short enough for a PR comment.
pub(crate) fn render_summary(v: &Value) -> String {
    let sizes: Vec<String> = v["sizes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str().map(str::to_string))
        .collect();
    let rows = v["scenarios"].as_array().cloned().unwrap_or_default();
    let mut names: Vec<String> = Vec::new();
    for r in &rows {
        let n = r["name"].as_str().unwrap_or("").to_string();
        if !names.contains(&n) {
            names.push(n);
        }
    }
    let sum = &v["summary"];
    let ok = sum["failed"].as_u64().unwrap_or(0) == 0 && sum["blocking"].as_u64().unwrap_or(0) == 0;
    let mut s = String::new();
    let _ = writeln!(
        s,
        "**QA gate: {}** ({} run(s), {} failed, {} blocking finding(s))\n",
        if ok { "PASS" } else { "FAIL" },
        sum["runs"],
        sum["failed"],
        sum["blocking"]
    );
    let _ = writeln!(s, "| Scenario | {} |", sizes.join(" | "));
    let _ = writeln!(s, "|---|{}", "---|".repeat(sizes.len()));
    for n in &names {
        let mut cells = Vec::new();
        for z in &sizes {
            let hit = rows
                .iter()
                .find(|r| r["name"].as_str() == Some(n) && r["size"].as_str() == Some(z));
            cells.push(match hit {
                None => "-".to_string(),
                Some(r) if r["status"].as_str() == Some("pass") => "pass".to_string(),
                Some(r) => {
                    let ids = r["findings"]
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .filter_map(Value::as_str)
                                .collect::<Vec<_>>()
                                .join(" ")
                        })
                        .unwrap_or_default();
                    format!("FAIL {ids}")
                }
            });
        }
        let _ = writeln!(s, "| {} | {} |", n, cells.join(" | "));
    }
    let mut any = false;
    for f in v["findings"].as_array().into_iter().flatten() {
        if matches!(f["severity"].as_str(), Some("S1" | "S2" | "S3")) {
            if !any {
                let _ = writeln!(s, "\nBlocking findings:\n");
                any = true;
            }
            let _ = writeln!(
                s,
                "- {} {} ({}, {}): {}",
                f["id"].as_str().unwrap_or(""),
                f["severity"].as_str().unwrap_or(""),
                f["area"].as_str().unwrap_or(""),
                f["size"].as_str().unwrap_or(""),
                f["title"].as_str().unwrap_or("")
            );
        }
    }
    s
}

/// Which program the run used and whether it can be older than the code it is
/// meant to show: path, build time, git HEAD and a warning when stale.
fn binary_provenance(app: &Path, root: &Path) -> Value {
    let secs = |t: std::time::SystemTime| {
        t.duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64)
    };
    let built = std::fs::metadata(app)
        .and_then(|m| m.modified())
        .ok()
        .map(secs);
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .args(args)
            .current_dir(root)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
    };
    let head = git(&["rev-parse", "--short=10", "HEAD"]);
    // Only what the build really uses counts: tests, examples and docs never rebuild the program.
    let head_time = git(&[
        "log",
        "-1",
        "--format=%ct",
        "--",
        ":(glob)crates/*/src/**",
        ":(glob)crates/*/build.rs",
        ":(glob)crates/*/Cargo.toml",
        "assets/lessons",
        "Cargo.lock",
    ])
    .and_then(|t| t.parse::<i64>().ok());
    let mtime = |p: &Path| {
        std::fs::metadata(p)
            .and_then(|m| m.modified())
            .ok()
            .map(secs)
    };
    let mut newest = 0;
    // cargo's own list of the files the program was built from (the `.d` file beside it).
    match std::fs::read_to_string(app.with_extension("d")) {
        Ok(d) => {
            let deps = d.replace("\\\n", " ");
            let deps = deps.split_once(": ").map_or("", |x| x.1);
            for f in deps.split_whitespace() {
                newest = newest.max(
                    mtime(&root.join(f))
                        .or_else(|| mtime(Path::new(f)))
                        .unwrap_or(0),
                );
            }
        }
        Err(_) => {
            for dir in ["crates", "assets/lessons"] {
                newest = newest.max(newest_source(&root.join(dir)));
            }
        }
    }
    for f in ["Cargo.lock", "assets/lessons"] {
        newest = newest.max(mtime(&root.join(f)).unwrap_or(0));
    }
    let warning = stale_reason(built, (newest > 0).then_some(newest), head_time);
    json!({
        "path": std::fs::canonicalize(app).unwrap_or_else(|_| app.to_path_buf()).display().to_string(),
        "built": built.map(|t| format!("{t} (unix time)")),
        "git_head": head,
        "warning": warning,
    })
}

/// Newest modification time (unix seconds) of a source file below `dir`.
fn newest_source(dir: &Path) -> i64 {
    let mut newest = 0;
    let Ok(rd) = std::fs::read_dir(dir) else {
        return 0;
    };
    for e in rd.flatten() {
        let p = e.path();
        let name = e.file_name();
        if matches!(
            name.to_str(),
            Some("target" | ".git" | "tests" | "examples" | "benches")
        ) || p.extension().is_some_and(|x| x == "md")
        {
            continue;
        }
        if p.is_dir() {
            newest = newest.max(newest_source(&p));
        } else if let Ok(t) = e.metadata().and_then(|m| m.modified()) {
            newest = newest.max(
                t.duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_secs() as i64),
            );
        }
    }
    newest
}

/// A warning text when the program is missing or older than the newest source
/// file or the HEAD commit, else `None`. All times are unix seconds.
fn stale_reason(
    built: Option<i64>,
    newest_source: Option<i64>,
    head_commit: Option<i64>,
) -> Option<String> {
    let Some(built) = built else {
        return Some("the program to test cannot be read, its build time is unknown".into());
    };
    if let Some(n) = newest_source.filter(|&n| n > built) {
        return Some(format!(
            "the program is older than the newest source file by {} s, it was built before the latest change",
            n - built
        ));
    }
    head_commit.filter(|&h| h > built).map(|h| {
        format!(
            "the program is older than the HEAD commit by {} s, rebuild before testing",
            h - built
        )
    })
}

/// The audit report: summary, scenario table, then every finding with the
/// steps that led to it, what was expected, what was seen and the picture.
pub(crate) fn render_report(v: &Value) -> String {
    let mut s = String::new();
    let sum = &v["summary"];
    let _ = writeln!(s, "# KoperCAD QA run\n");
    let _ = writeln!(
        s,
        "Platform {}, window sizes {}. {} run(s): {} passed, {} failed; {} finding(s) ({} blocking, S1 to S3).\n",
        v["platform"].as_str().unwrap_or("?"),
        v["sizes"].as_array().map_or(String::new(), |a| a
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(", ")),
        sum["runs"],
        sum["passed"],
        sum["failed"],
        sum["findings"],
        sum["blocking"]
    );
    if let Some(b) = v["binary"].as_object() {
        let _ = writeln!(
            s,
            "Program: `{}`, built {}, source at git {}.\n",
            b.get("path").and_then(Value::as_str).unwrap_or("?"),
            b.get("built").and_then(Value::as_str).unwrap_or("unknown"),
            b.get("git_head")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
        );
        if let Some(w) = b.get("warning").and_then(Value::as_str) {
            let _ = writeln!(
                s,
                "> **WARNING: {w}** The pictures may not show the current code.\n"
            );
        }
    }
    if let Some(i) = v["app_info"].as_object() {
        let _ = writeln!(
            s,
            "App: {}x{} points at scale {}.\n",
            i.get("size").map_or(Value::Null, |x| x[0].clone()),
            i.get("size").map_or(Value::Null, |x| x[1].clone()),
            i.get("pixels_per_point").cloned().unwrap_or(Value::Null)
        );
    }
    let _ = writeln!(
        s,
        "## Scenarios\n\n| Scenario | Area | Size | Result | Findings | Pictures |\n|---|---|---|---|---|---|"
    );
    for r in v["scenarios"].as_array().into_iter().flatten() {
        let f = r["findings"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        let _ = writeln!(
            s,
            "| {} ({}) | {} | {} | {} | {} | {} |",
            r["title"].as_str().unwrap_or(""),
            r["name"].as_str().unwrap_or(""),
            r["area"].as_str().unwrap_or(""),
            r["size"].as_str().unwrap_or(""),
            r["status"].as_str().unwrap_or(""),
            if f.is_empty() { "-".into() } else { f },
            r["shots"].as_array().map_or(0, Vec::len),
        );
    }
    let kept: Vec<String> = v["scenarios"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|r| r["files"].as_array().into_iter().flatten())
        .filter_map(|f| f.as_str().map(|f| format!("- `{f}`")))
        .collect();
    if !kept.is_empty() {
        let _ = writeln!(
            s,
            "\n## Files kept\n\nExports the run wrote, copied next to this report:\n"
        );
        for k in kept {
            let _ = writeln!(s, "{k}");
        }
    }
    let measured: Vec<(String, String, String)> = v["scenarios"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|r| {
            let (name, size) = (
                r["name"].as_str().unwrap_or("").to_owned(),
                r["size"].as_str().unwrap_or("").to_owned(),
            );
            r["steps"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(move |st| {
                    Some((
                        format!("{name} @ {size}"),
                        st["step"].as_str()?.to_owned(),
                        st["note"].as_str()?.to_owned(),
                    ))
                })
        })
        .collect();
    if !measured.is_empty() {
        let _ = writeln!(
            s,
            "\n## Measurements\n\n| Scenario | Step | Result |\n|---|---|---|"
        );
        for (scenario, step, note) in &measured {
            let _ = writeln!(s, "| {scenario} | {step} | {note} |");
        }
    }
    let sweeps = v["sweeps"].as_array().cloned().unwrap_or_default();
    if !sweeps.is_empty() {
        let _ = writeln!(
            s,
            "\n## Sweeps\n\n| Scenario | Size | Kind | Total | Ran | Unavailable | Not found | Crashed |\n|---|---|---|---|---|---|---|---|"
        );
        for w in &sweeps {
            let _ = writeln!(
                s,
                "| {} | {} | {} | {} | {} | {} | {} | {} |",
                w["scenario"].as_str().unwrap_or(""),
                w["size"].as_str().unwrap_or(""),
                w["kind"].as_str().unwrap_or(""),
                w["total"],
                w["ran"],
                w["unavailable"],
                w["not_found"],
                w["crashed"]
            );
        }
        let _ = writeln!(
            s,
            "\nPer-item results are in `results.json` under `sweeps`."
        );
    }
    let _ = writeln!(s, "\n## Findings\n");
    let findings = v["findings"].as_array().cloned().unwrap_or_default();
    if findings.is_empty() {
        let _ = writeln!(s, "None.\n");
    } else {
        let _ = writeln!(
            s,
            "| # | Sev | Area | Size | Title | Evidence |\n|---|---|---|---|---|---|"
        );
        for f in &findings {
            let _ = writeln!(
                s,
                "| {} | {} | {} | {} | {} | {} |",
                f["id"].as_str().unwrap_or(""),
                f["severity"].as_str().unwrap_or(""),
                f["area"].as_str().unwrap_or(""),
                f["size"].as_str().unwrap_or(""),
                f["title"].as_str().unwrap_or(""),
                f["screenshot"].as_str().unwrap_or("-"),
            );
        }
        for f in &findings {
            let _ = writeln!(
                s,
                "\n### {} {} {}\n",
                f["id"].as_str().unwrap_or(""),
                f["severity"].as_str().unwrap_or(""),
                f["title"].as_str().unwrap_or("")
            );
            let _ = writeln!(
                s,
                "Scenario `{}` at {}. Kind: {}.\n",
                f["scenario"].as_str().unwrap_or(""),
                f["size"].as_str().unwrap_or(""),
                f["kind"].as_str().unwrap_or("")
            );
            let steps = f["steps"].as_array().cloned().unwrap_or_default();
            if !steps.is_empty() {
                let _ = writeln!(s, "Steps:\n");
                for (i, st) in steps.iter().enumerate() {
                    let _ = writeln!(s, "{}. `{}`", i + 1, st.as_str().unwrap_or(""));
                }
                let _ = writeln!(s);
            }
            let _ = writeln!(s, "- Expected: {}", f["expected"].as_str().unwrap_or(""));
            let _ = writeln!(s, "- Saw: {}", f["saw"].as_str().unwrap_or(""));
            if let Some(p) = f["screenshot"].as_str() {
                let _ = writeln!(s, "\n![{}]({p})", f["id"].as_str().unwrap_or("shot"));
            }
        }
    }
    let _ = writeln!(
        s,
        "\nSeverity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility."
    );
    s
}

/// Words after the coordinates of a pointer step: `right`, `middle`, `line`, `page` and the held
/// keys `ctrl`, `shift`, `alt`, in any order.
fn pointer_words(words: &[String], args: &mut Value) -> Result<(), String> {
    let mut held = Vec::new();
    for word in words {
        match word.as_str() {
            "ctrl" | "shift" | "alt" => held.push(json!(word)),
            "right" | "middle" => args["button"] = json!(word),
            "line" | "page" => args["unit"] = json!(word),
            other => {
                return Err(format!(
                    "`{other}` is not right, middle, line, page, ctrl, shift or alt"
                ));
            }
        }
    }
    if !held.is_empty() {
        args["modifiers"] = json!(held);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn pointer_words_set_button_unit_and_held_keys() {
        let words = |w: &[&str]| w.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let mut args = serde_json::json!({});
        super::pointer_words(&words(&["middle", "shift", "line", "alt"]), &mut args).unwrap();
        assert_eq!(args["button"], "middle");
        assert_eq!(args["unit"], "line");
        assert_eq!(args["modifiers"], serde_json::json!(["shift", "alt"]));
        let mut none = serde_json::json!({});
        super::pointer_words(&[], &mut none).unwrap();
        assert!(none.get("button").is_none() && none.get("modifiers").is_none());
        let err = super::pointer_words(&words(&["left"]), &mut none).unwrap_err();
        assert!(err.contains("`left`"));
    }

    #[test]
    fn text_check_skips_table_cells_but_not_sentences() {
        let long = "TeSys D contactor, 3 pole, AC-3 9 A / 4 kW at 400 V, coil 24 V DC, 1 NO";
        let node = |label: &str, x0: f64, x1: f64, y: f64| serde_json::json!({"role": "Label", "label": label, "rect": [x0, y, x1, y + 16.0]});
        let row = vec![
            node("Schneider Electric", 49.0, 200.0, 100.0),
            node("LC1D09BD", 269.0, 400.0, 100.0),
            node(long, 566.0, 1050.0, 100.0),
            node("Not imported", 1360.0, 1440.0, 100.0),
        ];
        assert!(super::text_hits(&row, 8, true).is_empty());
        // Not opted in: the long cell is flagged.
        assert_eq!(super::text_hits(&row, 8, false).len(), 1);
        let alone = vec![node(long, 566.0, 1050.0, 100.0)];
        assert_eq!(super::text_hits(&alone, 8, true).len(), 1);
        // Explanation sentences next to short labels or to each other are still flagged.
        let note =
            "Pick a part from the list, then press Place to put it on the page and wire it up";
        let beside = vec![
            node("Parts", 10.0, 60.0, 200.0),
            node("Close", 70.0, 120.0, 200.0),
            node(note, 130.0, 700.0, 200.0),
        ];
        assert_eq!(super::text_hits(&beside, 8, true).len(), 1);
        let beside = vec![
            node("Hint", 10.0, 60.0, 200.0),
            node(note, 70.0, 700.0, 200.0),
        ];
        assert_eq!(super::text_hits(&beside, 8, true).len(), 1);
        let two_notes = vec![
            node(note, 10.0, 500.0, 300.0),
            node(
                "Then save the project with ctrl+s and reopen it from the start screen later",
                510.0,
                1000.0,
                300.0,
            ),
            node("OK", 1010.0, 1050.0, 300.0),
        ];
        assert_eq!(super::text_hits(&two_notes, 8, true).len(), 1);
    }

    #[test]
    fn match_paths_expands_a_star_in_any_folder_or_file_name() {
        let dir = std::env::temp_dir().join(format!("qa-match-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("run-7/out dir")).unwrap();
        std::fs::create_dir_all(dir.join("run-8/out dir")).unwrap();
        std::fs::write(dir.join("run-7/out dir/a plate.pdf"), b"1234").unwrap();
        std::fs::write(dir.join("run-8/out dir/b plate.pdf"), b"12").unwrap();
        std::fs::write(dir.join("run-8/out dir/b.txt"), b"1").unwrap();
        let both = match_paths(&dir.join("run-*/out dir/*plate.pdf"));
        assert_eq!(both.len(), 2);
        assert_eq!(biggest_match(&dir.join("run-*/out dir/*plate.pdf")), 4);
        // One name, no star: only that file.
        assert_eq!(match_paths(&dir.join("run-8/out dir/b.txt")).len(), 1);
        // Nothing matches: empty, size 0.
        assert!(match_paths(&dir.join("run-*/out dir/*.dxf")).is_empty());
        assert_eq!(biggest_match(&dir.join("run-9/none.pdf")), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    use super::*;

    #[test]
    fn scenario_parses_headers_quotes_and_comments() {
        let s = parse_scenario(
            "x",
            "# c\n@title Hello there\n@area Cabinet\n@sizes 1366x768\nclick_text \"Open example\"\nshot a\n",
        )
        .unwrap();
        assert_eq!(s.title, "Hello there");
        assert_eq!(s.area, "Cabinet");
        assert_eq!(s.sizes, ["1366x768"]);
        assert_eq!(s.steps.len(), 2);
        assert_eq!(s.steps[0].words, ["click_text", "Open example"]);
    }

    /// A scenario number (the digits and an optional letter before the first `-`) names one
    /// scenario for evidence, reports and PR notes. Older families share a number on purpose or by
    /// accident; those are listed here and must not grow. Any other number used twice fails.
    #[test]
    fn scenario_numbers_are_unique_apart_from_the_old_shared_ones() {
        const SHARED: &[&str] = &[
            "06", "07", "08", "09", "10", "11", "12", "13", "14", "17", "18", "21", "22", "24",
            "25", "34", "35", "36", "37", "38", "39", "40", "41", "42", "43", "44", "45", "46",
            "47", "48", "49", "50", "51", "52", "55", "56", "57", "58", "59", "60", "61", "62",
            "66", "69", "70", "71", "77", "79", "85", "87", "150", "200", "201", "202", "210",
            "211", "212", "230", "250", "280", "300", "301", "341", "420", "600", "610", "611",
            "640", "1135", "1136", "1581", "1582", "1583", "1584", "1590", "1600", "1602", "1610",
            "1611", "1612", "1700", "1710", "1720", "1722", "1735", "1750", "1760", "1791", "1830",
            "1850", "1860", "1862", "1866", "1869", "1895", "1923", "7390", "7391", "7392", "7395",
            "7432", "7440", "9410", "9420", "9450", "9580", "9581", "16190", "1760b", "18760",
            "19041a", "19041b", "19041c",
        ];
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut seen: std::collections::BTreeMap<String, Vec<String>> = Default::default();
        for e in std::fs::read_dir(root.join("qa/scenarios")).unwrap() {
            let name = e.unwrap().file_name().to_string_lossy().to_string();
            if !name.ends_with(".qa") {
                continue;
            }
            let key: String = name.split('-').next().unwrap_or("").to_string();
            seen.entry(key).or_default().push(name);
        }
        for (key, files) in &seen {
            assert!(
                files.len() < 2 || SHARED.contains(&key.as_str()),
                "scenario number {key} is used by {files:?}: give the newer one an unused number"
            );
        }
    }

    #[test]
    fn sizes_must_be_width_x_height() {
        assert!(super::valid_size("1366x768"));
        assert!(super::valid_size("8192x8192"));
        for bad in [
            "foo",
            "1366",
            "x768",
            "0x768",
            "1366x",
            "13.5x7",
            "-1x5",
            "100000x100000",
            "8193x768",
            "1366x8193",
        ] {
            assert!(!super::valid_size(bad), "{bad}");
        }
        assert!(parse_scenario("t", "@sizes 1366x768 foo\nshot a\n").is_err());
        assert!(parse_scenario("t", "@sizes 100000x100000\nshot a\n").is_err());
        assert!(parse_scenario("t", "@sizes 1366x768 1920x1080\nshot a\n").is_ok());
    }

    #[test]
    fn one_bad_scenario_file_does_not_stop_the_others() {
        let dir = std::env::temp_dir().join(format!("qa-bad-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.qa"), "@title A\nshot x\n").unwrap();
        std::fs::write(dir.join("b.qa"), "@bogus 1\nshot x\n").unwrap();
        let (ok, bad) = load_all(std::slice::from_ref(&dir), None).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(ok.len(), 1);
        assert_eq!(bad.len(), 1);
        assert!(
            bad[0].contains("b.qa") && bad[0].contains("@bogus"),
            "{bad:?}"
        );
    }

    #[test]
    fn shipped_scenarios_all_parse_and_fixtures_exist() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (all, bad) = load_all(&[root.join("qa/scenarios")], None).unwrap();
        assert!(bad.is_empty(), "scenario files that do not load: {bad:?}");
        assert!(all.len() >= 7);
        for sc in &all {
            for st in &sc.steps {
                if matches!(
                    st.words[0].as_str(),
                    "open" | "answer_dialog" | "import_table"
                )
                    && !st.words[1].starts_with("~/")
                    // Generated on demand (scale_bench --save-project), not shipped.
                    && !st.words[1].starts_with("target/")
                {
                    let f = root.join(&st.words[1]);
                    assert!(f.exists(), "{}: {} missing", sc.file, f.display());
                }
            }
        }
        assert!(!lesson_titles(&root).is_empty());
    }

    #[test]
    fn unknown_step_and_open_quote_are_errors() {
        assert!(parse_scenario("x", "frobnicate\n").is_err());
        assert!(parse_scenario("x", "key \"ctrl+k\n").is_err());
        assert!(parse_scenario("x", "@bogus 1\n").is_err());
        let s = parse_scenario("x", "@env A=b=c\nshot a\n").unwrap();
        assert_eq!(s.env, vec![("A".to_string(), "b=c".to_string())]);
        assert!(parse_scenario("x", "@env nonsense\n").is_err());
        assert!(parse_scenario("x", "@env =x\n").is_err());
    }

    #[test]
    fn layout_flags_clipped_overlap_and_unlabelled() {
        let n =
            |role: &str, label: &str, r: [f64; 4]| json!({"role": role, "label": label, "rect": r});
        let nodes = vec![
            n("Button", "Fine", [10.0, 10.0, 80.0, 30.0]),
            n("Button", "Off", [1300.0, 10.0, 1400.0, 30.0]),
            n("Button", "A", [200.0, 200.0, 300.0, 230.0]),
            n("Button", "B", [210.0, 205.0, 310.0, 235.0]),
            n("Button", "", [10.0, 100.0, 40.0, 130.0]),
        ];
        let hits = layout_hits(&nodes, (1366.0, 768.0));
        let kinds: Vec<_> = hits.iter().map(|h| h.2.as_str()).collect();
        assert!(kinds.iter().any(|t| t.contains("cut off")), "{kinds:?}");
        assert!(kinds.iter().any(|t| t.contains("overlap")), "{kinds:?}");
        assert!(kinds.iter().any(|t| t.contains("icon-only")), "{kinds:?}");
        assert!(layout_hits(&nodes[..1], (1366.0, 768.0)).is_empty());
    }

    #[test]
    fn log_trouble_finds_panics_only() {
        assert!(log_trouble("all fine\nwarn: slow\n").is_empty());
        assert_eq!(
            log_trouble("thread 'main' panicked at src/x.rs:1:1:\nboom").len(),
            1
        );
    }

    #[test]
    fn home_paths_cannot_leave_the_home_folder() {
        assert!(app_home_path("Documents/KoperCAD/*.pdf").is_ok());
        assert!(app_home_path("../x").is_err());
        assert!(app_home_path("Documents/../../x/y").is_err());
        assert!(app_home_path("/etc/passwd").is_err());
    }

    #[test]
    fn a_program_older_than_the_code_is_flagged() {
        assert!(stale_reason(Some(100), Some(90), Some(80)).is_none());
        assert!(
            stale_reason(Some(100), Some(160), Some(80))
                .unwrap()
                .contains("60 s")
        );
        assert!(
            stale_reason(Some(100), None, Some(130))
                .unwrap()
                .contains("HEAD")
        );
        assert!(stale_reason(None, Some(1), None).is_some());
    }

    #[test]
    fn files_that_do_not_rebuild_the_program_are_not_counted() {
        let dir = std::env::temp_dir().join(format!("kopercad-newest-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("tests")).unwrap();
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("tests/x.rs"), "").unwrap();
        std::fs::write(dir.join("README.md"), "").unwrap();
        assert_eq!(newest_source(&dir), 0);
        std::fs::write(dir.join("src/lib.rs"), "").unwrap();
        assert!(newest_source(&dir) > 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn report_header_names_the_program_and_warns() {
        let v = json!({
            "platform": "linux", "sizes": [], "app_info": null,
            "binary": {"path": "/x/target/debug/kopercad", "built": "5 (unix time)",
                       "git_head": "abc1234567", "warning": "the program is old"},
            "summary": {"runs": 0, "passed": 0, "failed": 0, "findings": 0, "blocking": 0},
            "scenarios": [], "findings": [],
        });
        let md = render_report(&v);
        assert!(md.contains("/x/target/debug/kopercad"));
        assert!(md.contains("abc1234567"));
        assert!(md.contains("WARNING: the program is old"));
    }

    #[test]
    fn report_lists_findings_with_steps_and_picture() {
        let v = json!({
            "platform": "linux", "sizes": ["1366x768"], "app_info": null,
            "summary": {"runs": 1, "passed": 0, "failed": 1, "findings": 1, "blocking": 1},
            "scenarios": [{"title": "T", "name": "t", "area": "A", "size": "1366x768",
                           "status": "fail", "findings": ["F-001"], "shots": ["a.png"]}],
            "findings": [{"id": "F-001", "severity": "S3", "kind": "layout", "area": "A",
                          "title": "cut off", "scenario": "t", "size": "1366x768",
                          "steps": ["click_text X"], "expected": "e", "saw": "s",
                          "screenshot": "a.png"}],
        });
        let md = render_report(&v);
        assert!(md.contains("F-001 S3 cut off"));
        assert!(md.contains("1. `click_text X`"));
        assert!(md.contains("![F-001](a.png)"));
        let sum = render_summary(&v);
        assert!(sum.contains("QA gate: FAIL"));
        assert!(sum.contains("| t | FAIL F-001 |"));
        assert!(sum.contains("- F-001 S3 (A, 1366x768): cut off"));
    }
}
