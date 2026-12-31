//! The steps a scenario can take: one method per verb on [`Ctx`], and the sweeps.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::testuser::Server;

use super::checks::*;
use super::scenario::*;

pub(crate) enum Palette {
    Ran,
    Disabled,
    Missing,
    /// The command field never took the typed text: windows left open by earlier commands kept
    /// the keyboard, so nothing can be said about this command yet.
    Desync,
}

/// (id, title) of each shipped lesson that is not a draft.
pub(crate) fn lesson_titles(root: &Path) -> Vec<(String, String)> {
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

pub(crate) struct StepResult {
    pub(crate) n: usize,
    pub(crate) text: String,
    pub(crate) status: &'static str,
    pub(crate) ms: u128,
    pub(crate) error: Option<String>,
    /// A measurement the step made (`frame_stats`), shown in the report.
    pub(crate) note: Option<String>,
}

pub(crate) struct ScenarioRun {
    pub(crate) name: String,
    pub(crate) title: String,
    pub(crate) area: String,
    pub(crate) size: String,
    pub(crate) status: &'static str,
    pub(crate) steps: Vec<StepResult>,
    pub(crate) shots: Vec<String>,
    /// Files an export wrote that the run kept (`keep_file`), relative to the output folder.
    pub(crate) files: Vec<String>,
    pub(crate) findings: Vec<usize>,
    pub(crate) seconds: f64,
}

pub(crate) struct Ctx<'a> {
    pub(crate) srv: Server,
    pub(crate) out: &'a Path,
    pub(crate) root: &'a Path,
    pub(crate) scenario: &'a Scenario,
    pub(crate) size: String,
    pub(crate) shot_n: usize,
    pub(crate) tree_n: usize,
    /// Where `hold_text` pressed, for `release`.
    pub(crate) held_at: Option<(f64, f64)>,
    pub(crate) notes: Vec<String>,
    pub(crate) sweeps: &'a mut Vec<Value>,
    pub(crate) shots: Vec<String>,
    pub(crate) files: Vec<String>,
    pub(crate) done: Vec<String>,
    pub(crate) findings: &'a mut Vec<Finding>,
    pub(crate) mine: Vec<usize>,
    pub(crate) last_shot: Option<String>,
}

impl Ctx<'_> {
    pub(crate) fn expect_lesson_finished(&mut self) {
        let saw = match self.srv.send(json!({"cmd": "scene"})) {
            Ok(r) if r["scene"]["lesson"]["finished"] == true => return,
            Ok(r) => r["scene"]["lesson"]["summary"]
                .as_str()
                .unwrap_or("no lesson is open")
                .to_owned(),
            Err(e) => e,
        };
        self.add(
            "S3",
            "expect",
            format!("the walk did not finish its lesson: {saw}"),
            "the lesson is on its Done card",
            saw,
        );
    }

    pub(crate) fn add(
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

    pub(crate) fn take_shot(&mut self, label: &str) -> Result<String, String> {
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
    pub(crate) fn sweep(
        &mut self,
        kind: &'static str,
        todo: Vec<(String, String)>,
    ) -> Result<(), String> {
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
    pub(crate) fn reset_sweep_app(&mut self) -> Result<(), String> {
        self.srv.stop();
        self.srv.set_project(None);
        self.srv.ensure()?;
        let _ = self.step(&["open_starter_example".into()]);
        let _ = self.srv.tool("wait", &json!({"frames": 20}));
        Ok(())
    }

    pub(crate) fn layout_titles(&mut self) -> Vec<String> {
        match (self.tree(), self.window()) {
            (Ok(nodes), Ok(win)) => layout_hits(&nodes, win).into_iter().map(|h| h.2).collect(),
            _ => Vec::new(),
        }
    }

    /// Opens the command field, types `label`, clicks the row that starts
    /// with it (a lesson row ends in "Lesson").
    pub(crate) fn run_in_palette(&mut self, label: &str, lesson: bool) -> Result<Palette, String> {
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

    /// `@auto_next` (hand walks written when the lesson card moved on by itself): once a tick
    /// has been on screen as long as the card used to hold it, click the card's own Next, with
    /// the mouse as a learner would. A Next that is hidden or covered is not pressed, and the
    /// walk fails on its next check.
    pub(crate) fn press_card_next(&mut self, before: &[String]) -> Result<(), String> {
        let tick = self.srv.send(json!({"cmd": "card_tick"}))?;
        if let Some((x, y)) = card_next_to_press(&tick, presses_next(before)) {
            self.srv.tool("click", &json!({"x": x, "y": y}))?;
            self.pointer_back(&tick)?;
        }
        Ok(())
    }

    /// Puts the pointer back where `tick` saw it, as a hand does after a click on the card:
    /// keys such as Escape go to whatever the pointer is over.
    fn pointer_back(&mut self, tick: &Value) -> Result<(), String> {
        self.srv.tool("wait", &json!({"frames": 4}))?;
        if let (Some(x), Some(y)) = (tick["from_x"].as_f64(), tick["from_y"].as_f64()) {
            self.srv.tool("move", &json!({"x": x, "y": y}))?;
            self.srv.tool("wait", &json!({"frames": 2}))?;
        }
        Ok(())
    }

    pub(crate) fn tree(&mut self) -> Result<Vec<Value>, String> {
        let r = self.srv.send(json!({"cmd": "ui_tree"}))?;
        Ok(r["nodes"].as_array().cloned().unwrap_or_default())
    }

    /// With `KOPERCAD_QA_TEXT_AUDIT=<file>` every screenshot also appends the
    /// labels of more than [`TEXT_WORDS`] words on screen to that file (tab
    /// separated: scenario, size, shot label, words, text): the program-wide
    /// inventory of explanation text. Best effort; never a finding.
    pub(crate) fn audit_text(&mut self, shot: &str) {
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

    pub(crate) fn window(&mut self) -> Result<(f64, f64), String> {
        let r = self.srv.send(json!({"cmd": "info"}))?;
        Ok((
            r["size"][0].as_f64().unwrap_or(0.0),
            r["size"][1].as_f64().unwrap_or(0.0),
        ))
    }

    /// `~/` is the app's own home folder (where exports without a file dialog
    /// land, e.g. `~/Documents/KoperCAD/*.pdf`); other relative paths start at the repository.
    pub(crate) fn resolve(&self, p: &str) -> Result<PathBuf, String> {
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

    /// Where a pin (`-F1:2`) or a device (`-S1`) of the open page is, in sheet millimetres, read
    /// from the scene dump. A device is its pins' middle, which lies on its body.
    fn find_on_sheet(&mut self, name: &str) -> Result<[f64; 2], String> {
        let r = self.srv.send(json!({"cmd": "scene"}))?;
        let pin = name.rsplit_once(':');
        let ends = |tag: &str, want: &str| tag == want || tag.ends_with(want);
        for sym in r["scene"]["page_symbols"].as_array().into_iter().flatten() {
            let names = sym["pin_names"].as_array().cloned().unwrap_or_default();
            let at = sym["pins_mm"].as_array().cloned().unwrap_or_default();
            if let Some((want_tag, want_pin)) = pin {
                for (n, p) in names.iter().zip(&at) {
                    let Some((tag, pin)) = n.as_str().and_then(|n| n.rsplit_once(':')) else {
                        continue;
                    };
                    if pin == want_pin
                        && ends(tag, want_tag)
                        && let (Some(x), Some(y)) = (p[0].as_f64(), p[1].as_f64())
                    {
                        return Ok([x, y]);
                    }
                }
            } else if sym["tag"].as_str().is_some_and(|t| ends(t, name)) {
                // A block with a box (a PLC card, a drive) is clicked on its body, as a person does.
                if let (Some(x), Some(y)) = (sym["body_mm"][0].as_f64(), sym["body_mm"][1].as_f64())
                {
                    return Ok([x, y]);
                }
                let pts: Vec<[f64; 2]> = at
                    .iter()
                    .filter_map(|p| Some([p[0].as_f64()?, p[1].as_f64()?]))
                    .collect();
                if pts.is_empty() {
                    let o = &sym["at_mm"];
                    return Ok([o[0].as_f64().unwrap_or(0.0), o[1].as_f64().unwrap_or(0.0)]);
                }
                let n = pts.len() as f64;
                return Ok([
                    pts.iter().map(|p| p[0]).sum::<f64>() / n,
                    pts.iter().map(|p| p[1]).sum::<f64>() / n,
                ]);
            }
        }
        Err(format!("nothing named {name} on the open page"))
    }

    /// Sheet millimetres to window points, read from where the sheet is now (the view can still
    /// be gliding: read until two reads agree).
    fn sheet_to_window(&mut self, mm: [f64; 2]) -> Result<[f64; 2], String> {
        let mut last: Option<[f64; 3]> = None;
        let mut now = [0.0; 3];
        for _ in 0..40 {
            let r = self.srv.send(json!({"cmd": "scene"}))?;
            let v = &r["scene"]["sheet_view"];
            let (Some(x0), Some(y0), Some(s)) =
                (v["x0"].as_f64(), v["y0"].as_f64(), v["scale"].as_f64())
            else {
                return Err("no sheet is on screen".to_owned());
            };
            now = [x0, y0, s];
            if last.is_some_and(|l| l.iter().zip(&now).all(|(a, b)| (a - b).abs() < 0.05)) {
                break;
            }
            last = Some(now);
            self.srv.send(json!({"cmd": "wait", "frames": 4}))?;
        }
        Ok([now[0] + mm[0] * now[2], now[1] + mm[1] * now[2]])
    }

    /// `click_badge` and `hold_badge`: a press on a badge of the live view by its device's tag.
    fn step_badge(&mut self, words: &[String]) -> Result<(), String> {
        let tag = words
            .get(1)
            .ok_or_else(|| format!("{} needs a device tag", words[0]))?;
        let mut kind = "pole";
        let mut group = 0usize;
        let mut shift = false;
        for w in &words[2..] {
            match w.as_str() {
                "coil" | "output" | "pole" => kind = if w == "pole" { "pole" } else { w.as_str() },
                "shift" => shift = true,
                n => {
                    group = n.parse().map_err(|_| {
                        format!(
                            "{}: `{n}` is not coil, output, shift or a pole number",
                            words[0]
                        )
                    })?
                }
            }
        }
        let r = self.srv.send(json!({"cmd": "scene"}))?;
        let ends = |have: &str| have == tag || have.ends_with(tag.as_str());
        let at = r["scene"]["live_badges"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|b| {
                b["kind"].as_str() == Some(kind)
                    && b["tag"].as_str().is_some_and(ends)
                    && (kind != "pole" || b["group"].as_u64() == Some(group as u64))
            })
            .and_then(|b| Some([b["at_mm"][0].as_f64()?, b["at_mm"][1].as_f64()?]))
            .ok_or_else(|| {
                format!(
                    "{}: no {kind} badge of {tag} on the open page (is the live view on?)",
                    words[0]
                )
            })?;
        let [x, y] = self.sheet_to_window(at)?;
        if words[0] == "hold_badge" {
            self.held_at = Some((x, y));
            self.srv.tool("move", &json!({"x": x, "y": y}))?;
            return self
                .srv
                .tool("mouse_down", &json!({"x": x, "y": y}))
                .map(|_| ());
        }
        let mut out = vec!["click".to_owned(), format!("{x:.1}"), format!("{y:.1}")];
        if shift {
            out.push("shift".to_owned());
        }
        self.step(&out)
    }

    /// `click_wire -F1:2 -K1:1 [shift]`: a click on the wire drawn between two pins, in the middle
    /// of its longest run, as a person picks a wire.
    fn step_wire(&mut self, words: &[String]) -> Result<(), String> {
        let (Some(a), Some(b)) = (words.get(1), words.get(2)) else {
            return Err("click_wire needs the two pins of a wire".into());
        };
        let r = self.srv.send(json!({"cmd": "scene"}))?;
        let [x, y] = wire_click_point(&r["scene"]["page_wires"], a, b)
            .ok_or_else(|| format!("no wire between {a} and {b} on the open page"))?;
        let mut out = vec![
            "click_sheet".to_owned(),
            format!("{x:.2}"),
            format!("{y:.2}"),
        ];
        out.extend(words.iter().skip(3).cloned());
        self.step(&out)
    }

    /// `click_pin`, `drag_pin`, `click_device` and `click_tag`: the sheet steps with a name for the point.
    fn step_by_name(&mut self, words: &[String]) -> Result<(), String> {
        let name = words
            .get(1)
            .ok_or_else(|| format!("{} needs a pin or device name", words[0]))?;
        let [mut x, mut y] = self.find_on_sheet(name)?;
        // `hold_device -S1`: press at the middle of the device (a button's live badge), keep it
        // down for a moment and let go, as a person holds a push button. `hold_device -S0 11 12`
        // presses at the middle of two named pins instead: the badge of one pole of a device
        // with several (the live badge of a pole sits between its pins).
        if matches!(words[0].as_str(), "hold_device" | "click_device")
            && let [_, _, a, b, ..] = words
            && !a.starts_with("dx=")
            && !a.starts_with("dy=")
            && !b.starts_with("dx=")
            && !b.starts_with("dy=")
        {
            let [ax, ay] = self.find_on_sheet(&format!("{name}:{a}"))?;
            let [bx, by] = self.find_on_sheet(&format!("{name}:{b}"))?;
            (x, y) = ((ax + bx) / 2.0, (ay + by) / 2.0);
        }
        // `click_device -M1 dy=8`: the click lands that many millimetres lower (dx= likewise), for a
        // device whose body is not where its pins are (a motor circle under its wires).
        let shift = |key: &str| -> f64 {
            words
                .iter()
                .find_map(|w| w.strip_prefix(key).and_then(|v| v.parse::<f64>().ok()))
                .unwrap_or(0.0)
        };
        (x, y) = (x + shift("dx="), y + shift("dy="));
        if words[0] == "hold_device" {
            let at = [format!("{x:.2}"), format!("{y:.2}")];
            let step = |name: &str| vec![name.to_owned(), at[0].clone(), at[1].clone()];
            self.step(&step("mouse_down_sheet"))?;
            self.step(&["wait".to_owned(), "30".to_owned()])?;
            return self.step(&step("mouse_up_sheet"));
        }
        // `click_tag -S1 [dx_mm]`: the tag text beside a device, 17 mm left of its middle by default. In
        // the live view the middle holds the round badge that switches the device, so a person
        // selects the device by its tag.
        let mut words = words.to_vec();
        if words[0] == "click_tag" {
            let dx = words
                .get(2)
                .and_then(|w| w.parse::<f64>().ok())
                .inspect(|_| {
                    words.remove(2);
                })
                .unwrap_or(17.0);
            x -= dx;
        }
        let words: Vec<String> = words
            .iter()
            .filter(|w| !w.starts_with("dx=") && !w.starts_with("dy="))
            .cloned()
            .collect();
        let words = &words[..];
        let mut out = vec![String::new(), format!("{x:.2}"), format!("{y:.2}")];
        if words[0] == "drag_pin" {
            let to = words
                .get(2)
                .ok_or("drag_pin needs a second pin".to_owned())?;
            let [x2, y2] = self.find_on_sheet(to)?;
            out.push(format!("{x2:.2}"));
            out.push(format!("{y2:.2}"));
            out[0] = "drag_sheet".into();
            // The steps count; the rest are modifiers.
            out.extend(words.iter().skip(3).cloned());
            // Starting on a pin needs eight or more moves.
            if out.len() < 6 || out[5].parse::<u32>().is_err() {
                out.insert(5, "10".into());
            }
        } else {
            out[0] = "click_sheet".into();
            // `click_device NAME PIN PIN` has already used its two pins above.
            let skip = if words[0] == "click_device" && words.len() >= 4 && !is_modifier(&words[2])
            {
                4
            } else {
                2
            };
            out.extend(words.iter().skip(skip).cloned());
        }
        self.step(&out)
    }

    /// Runs one step. `Err` stops the scenario (the app is gone or the step
    /// cannot go on); findings are recorded and the run continues.
    pub(crate) fn step(&mut self, words: &[String]) -> Result<(), String> {
        // `click_pin -F1:2 [right|double] [ctrl] [shift]`, `drag_pin -F1:2 -S1:13 [STEPS]`,
        // `click_device -S1`: the sheet steps aimed at a pin or a device by name, so a lesson walk
        // does not hard-code where the example puts things.
        if matches!(
            words[0].as_str(),
            "click_pin" | "drag_pin" | "click_device" | "hold_device" | "click_tag"
        ) {
            return self.step_by_name(words);
        }
        if words[0] == "click_wire" {
            return self.step_wire(words);
        }
        // `click_device3d -U1 [ctrl|shift]`, `drag_device3d -U1 DX DY [STEPS]`: a click or a drag
        // on a device in the 3D view, found by its tag where the view draws it now (the scene
        // dump's `view3d_devices`); DX and DY are window points.
        if matches!(words[0].as_str(), "click_device3d" | "drag_device3d") {
            let tag = words
                .get(1)
                .ok_or_else(|| format!("{} needs a device tag", words[0]))?;
            let r = self.srv.send(json!({"cmd": "scene"}))?;
            let map = r["scene"]["view3d_devices"]
                .as_object()
                .ok_or("the 3D view is not showing devices")?;
            let (_, at) = map
                .iter()
                .find(|(k, _)| k.ends_with(tag.as_str()))
                .ok_or_else(|| format!("no device {tag} in the 3D view"))?;
            let (Some(x), Some(y)) = (at[0].as_f64(), at[1].as_f64()) else {
                return Err(format!("device {tag} has no position"));
            };
            let mut out = vec![String::new(), format!("{x:.1}"), format!("{y:.1}")];
            if words[0] == "drag_device3d" {
                let dx: f64 = words
                    .get(2)
                    .and_then(|w| w.parse().ok())
                    .ok_or("drag_device3d needs DX")?;
                let dy: f64 = words
                    .get(3)
                    .and_then(|w| w.parse().ok())
                    .ok_or("drag_device3d needs DY")?;
                out[0] = "drag".into();
                out.push(format!("{:.1}", x + dx));
                out.push(format!("{:.1}", y + dy));
                out.push(words.get(4).cloned().unwrap_or_else(|| "12".into()));
            } else {
                out[0] = "click".into();
                out.extend(words.iter().skip(2).cloned());
            }
            return self.step(&out);
        }
        // `click_badge -K1 [coil] [shift]`, `hold_badge -S1 [group]`: a press on the Live view's
        // badge of a device, found by the device's tag in the scene dump (`live_badges`), as a
        // person's click or held press on it. `release` lets a held badge go.
        if matches!(words[0].as_str(), "click_badge" | "hold_badge") {
            return self.step_badge(words);
        }
        // `click_anchor build_order.next`: a click on the middle of the control a lesson names by
        // its anchor id, read from the scene dump (`learn_anchors`), as a person's click on it.
        if words[0] == "click_anchor" {
            let id = words.get(1).ok_or("click_anchor needs an anchor id")?;
            let r = self.srv.send(json!({"cmd": "scene"}))?;
            let at = &r["scene"]["learn_anchors"][id.as_str()];
            let (Some(x), Some(y)) = (at[0].as_f64(), at[1].as_f64()) else {
                return Err(format!("click_anchor: the control `{id}` is not on screen"));
            };
            return self.step(&["click".to_owned(), format!("{x:.1}"), format!("{y:.1}")]);
        }
        // `click_anchor_type safety.record_measured "480 ms"`: the click on the control and the
        // text in one input batch, the way a fast typist or a robot sends them.
        if words[0] == "click_anchor_type" {
            let id = words.get(1).ok_or("click_anchor_type needs an anchor id")?;
            let text = words.get(2).ok_or("click_anchor_type needs the text")?;
            let r = self.srv.send(json!({"cmd": "scene"}))?;
            let at = &r["scene"]["learn_anchors"][id.as_str()];
            let (Some(x), Some(y)) = (at[0].as_f64(), at[1].as_f64()) else {
                return Err(format!(
                    "click_anchor_type: the control `{id}` is not on screen"
                ));
            };
            return self
                .srv
                .send(json!({"cmd": "click_type", "x": x, "y": y, "text": text}))
                .map(|_| ());
        }
        // `pick_entry defects.pin_device "-B6"`: open the dropdown a lesson names by its anchor and
        // choose the entry whose text holds the words given. A long list (eight or more entries)
        // opens with a Search field and scrolls, so most entries sit out of reach of a click: the
        // text is typed there first, as a person would, and the one entry left is clicked.
        if words[0] == "pick_entry" {
            let id = words.get(1).ok_or("pick_entry needs an anchor id")?.clone();
            let text = words
                .get(2)
                .ok_or("pick_entry needs the entry's text")?
                .clone();
            let inputs = |s: &mut Self| -> Result<usize, String> {
                Ok(s.tree()?
                    .iter()
                    .filter(|n| n["role"] == "TextInput")
                    .count())
            };
            let before = inputs(self)?;
            self.step(&["click_anchor".to_owned(), id])?;
            self.step(&["wait".to_owned(), "8".to_owned()])?;
            if inputs(self)? > before {
                self.step(&["text".to_owned(), text.clone()])?;
                self.step(&["wait".to_owned(), "6".to_owned()])?;
            }
            self.step(&[
                "click_text".to_owned(),
                text,
                "Button".to_owned(),
                "#1".to_owned(),
            ])?;
            return self.step(&["wait".to_owned(), "8".to_owned()]);
        }
        // `click_row cable.list "=PLC-W4"`: a click on the row of a list a lesson names by its anchor
        // id, whose text holds the words given, read from the scene dump (`learn_rows`).
        if words[0] == "click_row" {
            let list = words.get(1).ok_or("click_row needs a list anchor id")?;
            let text = words.get(2).ok_or("click_row needs the row's text")?;
            let r = self.srv.send(json!({"cmd": "scene"}))?;
            let rows = r["scene"]["learn_rows"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            let hit = rows.iter().find_map(|row| {
                let l = row[0].as_str()?;
                let t = row[1].as_str()?;
                (l == list && t.contains(text.as_str())).then(|| (row[2].as_f64(), row[3].as_f64()))
            });
            let Some((Some(x), Some(y))) = hit else {
                return Err(format!("click_row: no row `{text}` in `{list}` on screen"));
            };
            let mut click = vec!["click".to_owned(), format!("{x:.1}"), format!("{y:.1}")];
            // `click_row issues.list "-S1" right` opens the row's menu.
            if words.get(3).is_some_and(|w| w == "right") {
                click.push("right".to_owned());
            }
            return self.step(&click);
        }
        // `click_sheet X Y`, `move_sheet X Y`, `drag_sheet X1 Y1 X2 Y2`: the same steps with sheet
        // millimetres for the points, turned into window points from where the sheet is now.
        if let Some(base) = words[0].strip_suffix("_sheet") {
            let pairs = if base == "drag" { 2 } else { 1 };
            // The view can still be gliding (a fit after a save, a window opening): read it until
            // two reads, a few frames apart, agree.
            let mut last: Option<[f64; 3]> = None;
            let mut now = [0.0; 3];
            for _ in 0..40 {
                let r = self.srv.send(json!({"cmd": "scene"}))?;
                let v = &r["scene"]["sheet_view"];
                let (Some(x0), Some(y0), Some(s)) =
                    (v["x0"].as_f64(), v["y0"].as_f64(), v["scale"].as_f64())
                else {
                    return Err(format!("{}: no sheet is on screen", words[0]));
                };
                now = [x0, y0, s];
                if last.is_some_and(|l| l.iter().zip(&now).all(|(a, b)| (a - b).abs() < 0.05)) {
                    break;
                }
                last = Some(now);
                self.srv.send(json!({"cmd": "wait", "frames": 4}))?;
            }
            let [x0, y0, s] = now;
            let mut out = words.to_vec();
            out[0] = base.to_owned();
            for p in 0..pairs {
                for (axis, at) in [(0, x0), (1, y0)] {
                    let i = 1 + p * 2 + axis;
                    let mm: f64 = words
                        .get(i)
                        .and_then(|w| w.parse().ok())
                        .ok_or_else(|| format!("{} needs {} numbers", words[0], pairs * 2))?;
                    out[i] = format!("{:.1}", at + mm * s);
                }
            }
            return self.step(&out);
        }
        for step in [
            Self::steps_setup,
            Self::steps_capture,
            Self::steps_input,
            Self::steps_expect,
        ] {
            if step(self, words)? {
                return Ok(());
            }
        }
        self.steps_rest(words)
    }

    /// Steps that start the app with a project, a library or a seed Returns whether the step was one of these.
    fn steps_setup(&mut self, words: &[String]) -> Result<bool, String> {
        let a = |i: usize| words.get(i).map(String::as_str);
        let need = |i: usize, what: &str| a(i).ok_or_else(|| format!("{} needs {what}", words[0]));
        let done: Result<(), String> = match words[0].as_str() {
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
            "learn_progress" => {
                let file = self.resolve(need(1, "a learn.json file")?)?;
                if !file.exists() {
                    return Err(format!("progress file {} not found", file.display()));
                }
                // Restart with the progress in the profile; every later launch
                // of the scenario has it too.
                self.srv.stop();
                self.srv.keep_profile(false);
                self.srv.set_learn_seed(Some(file));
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
            "install_addon" => {
                // `install_addon FILE`: Ctrl+K > Add-ons > Install from file..., trusting the file
                // and installing it, then the manager is closed with Escape. The setup step of
                // scenarios whose project comes from an add-on, such as the crane kit's examples.
                let file = self.resolve(need(1, "a .kcaddon file")?)?;
                let w = |s: &[&str]| s.iter().map(|x| (*x).to_owned()).collect::<Vec<_>>();
                self.step(&w(&["key", "ctrl+k"]))?;
                self.step(&w(&["wait", "6"]))?;
                self.step(&w(&["text", "add-ons"]))?;
                self.step(&w(&["wait", "8"]))?;
                self.step(&w(&["key", "Enter"]))?;
                self.step(&w(&["wait", "10"]))?;
                self.step(&["answer_dialog".to_owned(), file.display().to_string()])?;
                self.step(&w(&["click_text", "Install from file..."]))?;
                self.step(&w(&["wait", "10"]))?;
                self.step(&w(&["click_text", "I trust this file"]))?;
                self.step(&w(&["wait", "4"]))?;
                self.step(&w(&["click_text", "Install", "Button"]))?;
                self.step(&w(&["wait", "12"]))?;
                // Escape closes the manager. No click after it: at the window's old close
                // button that click landed on the Commissioning tab.
                self.step(&w(&["key", "Escape"]))?;
                self.step(&w(&["wait", "4"]))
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
            _ => return Ok(false),
        };
        done.map(|()| true)
    }

    /// Steps that wait, measure and capture Returns whether the step was one of these.
    fn steps_capture(&mut self, words: &[String]) -> Result<bool, String> {
        let a = |i: usize| words.get(i).map(String::as_str);
        let need = |i: usize, what: &str| a(i).ok_or_else(|| format!("{} needs {what}", words[0]));
        let num = |i: usize, what: &str| -> Result<f64, String> {
            need(i, what)?
                .parse::<f64>()
                .map_err(|_| format!("{} needs a number for {what}", words[0]))
        };
        let done: Result<(), String> = match words[0].as_str() {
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
            _ => return Ok(false),
        };
        done.map(|()| true)
    }

    /// The centre of the enabled widget a `click_text "Label" [Role] [#n]` style step names.
    fn locate_text(&mut self, words: &[String]) -> Result<(f64, f64), String> {
        let need = |i: usize, what: &str| {
            words
                .get(i)
                .map(String::as_str)
                .ok_or_else(|| format!("{} needs {what}", words[0]))
        };
        let want = need(1, "the label")?.to_lowercase();
        let mut role = None;
        let mut nth = 1usize;
        // `@0.8`: press at that fraction of the widget's height (a rocker stack: 0.42 is its first
        // zone, 0.81 its second), instead of its centre.
        let mut down = 0.5f64;
        // `row=-S1`: of the matches take the one on the same row as the widget labelled `-S1` (the
        // Live card's "Hold to press" button of that device), whatever order the card lists them in.
        let mut row: Option<String> = None;
        // `has=Control circuit`: only matches whose label also contains this text (`click_text
        // "Go to page" has="Control circuit"`: the page entry of that name, whatever its number).
        let mut has: Option<String> = None;
        for w in &words[2..] {
            if let Some(t) = w.strip_prefix("has=") {
                has = Some(t.to_lowercase());
            } else if let Some(t) = w.strip_prefix("row=") {
                row = Some(t.to_lowercase());
            } else if let Some(f) = w.strip_prefix('@') {
                down = f.parse().map_err(|_| format!("bad height {w}"))?;
            } else if let Some(n) = w.strip_prefix('#') {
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
        if let Some(text) = &has {
            hits.retain(|n| norm(n["label"].as_str().unwrap_or("")).contains(text.as_str()));
        }
        if let Some(tag) = &row {
            // Icons in front of a label differ ("✕ Close", "□ Close"): take every match, near or exact.
            hits = nodes.iter().filter(|n| ok(n, false)).collect();
            if let Some(text) = &has {
                hits.retain(|n| norm(n["label"].as_str().unwrap_or("")).contains(text.as_str()));
            }
            let mid = |n: &Value| rect(n).map(|r| (r[1] + r[3]) / 2.0);
            let find = |exact: bool| -> Vec<f64> {
                nodes
                    .iter()
                    .filter(|n| {
                        let l = norm(n["label"].as_str().unwrap_or(""));
                        if exact {
                            l == *tag
                        } else {
                            l.contains(tag.as_str())
                        }
                    })
                    .filter_map(mid)
                    .collect()
            };
            let mut anchors = find(true);
            if anchors.is_empty() {
                anchors = find(false);
            }
            if anchors.is_empty() {
                return Err(format!("no widget labelled `{tag}` to find the row of"));
            }
            let dist = |n: &&Value| {
                let y = mid(n).unwrap_or(f64::MAX);
                anchors
                    .iter()
                    .map(|a| (a - y).abs())
                    .fold(f64::MAX, f64::min)
            };
            hits.sort_by(|a, b| dist(a).total_cmp(&dist(b)));
            hits.truncate(1);
            nth = 1;
        }
        let n = hits
            .get(nth - 1)
            .ok_or_else(|| format!("no enabled widget labelled `{}` (match {nth})", words[1]))?;
        let r = rect(n).ok_or("widget has no rect")?;
        Ok(((r[0] + r[2]) / 2.0, r[1] + (r[3] - r[1]) * down))
    }

    /// Steps that drive the mouse, the keyboard and dialogs Returns whether the step was one of these.
    fn steps_input(&mut self, words: &[String]) -> Result<bool, String> {
        let a = |i: usize| words.get(i).map(String::as_str);
        let need = |i: usize, what: &str| a(i).ok_or_else(|| format!("{} needs {what}", words[0]));
        let num = |i: usize, what: &str| -> Result<f64, String> {
            need(i, what)?
                .parse::<f64>()
                .map_err(|_| format!("{} needs a number for {what}", words[0]))
        };
        let done: Result<(), String> = match words[0].as_str() {
            "click_text" => {
                // A trailing `right` presses the right button: `click_text "Feeder 4" Button right`.
                let right = words.last().is_some_and(|w| w == "right") && words.len() > 2;
                let words = if right {
                    &words[..words.len() - 1]
                } else {
                    words
                };
                let (x, y) = self.locate_text(words)?;
                let mut args = json!({"x": x, "y": y});
                if right {
                    args["button"] = json!("right");
                }
                // The lesson card's Next is pressed in passing: the next step's keys go to
                // whatever the pointer is over, so it goes back where it was, as for
                // `@auto_next`.
                let from = if words.get(1).is_some_and(|w| w == "Next") {
                    Some(self.srv.send(json!({"cmd": "card_tick"}))?)
                } else {
                    None
                };
                self.srv.tool("click", &args)?;
                match from {
                    Some(at) => self.pointer_back(&at),
                    None => Ok(()),
                }
            }
            // `move_text "Label" [Role] [#n]` puts the pointer on the widget with that label and
            // leaves it there (a hover, for a tag or tooltip that a shot should catch).
            "move_text" => {
                let (x, y) = self.locate_text(words)?;
                self.srv.tool("move", &json!({"x": x, "y": y})).map(|_| ())
            }
            // `hold_text "Hold to press" #2` presses at the widget with that label and keeps the
            // button down; `release` lets go where it pressed. The Live card's buttons move with
            // the card (it docks, floats, steps aside), so a scenario aims by label, not by point.
            "hold_text" => {
                let (x, y) = self.locate_text(words)?;
                self.held_at = Some((x, y));
                // Hover first: the button sees the pointer on it before the press.
                self.srv.tool("move", &json!({"x": x, "y": y}))?;
                self.srv
                    .tool("mouse_down", &json!({"x": x, "y": y}))
                    .map(|_| ())
            }
            // `ensure_visible "Hold to press" "Live potentials"`: when no enabled widget has the first
            // label, click the second (the header of a folded section that holds it). A walk cannot
            // know whether the pane stack came up folded.
            "ensure_visible" => {
                let want = need(1, "the label that must be on screen")?.to_owned();
                let header = need(2, "the header to click when it is not")?.to_owned();
                let probe = vec!["click_text".to_owned(), want];
                if self.locate_text(&probe).is_err() {
                    let click = vec!["click_text".to_owned(), header];
                    let (x, y) = self.locate_text(&click)?;
                    self.srv.tool("click", &json!({"x": x, "y": y})).map(|_| ())
                } else {
                    Ok(())
                }
            }
            "release" => {
                let (x, y) = self.held_at.take().ok_or("release: nothing is held")?;
                self.srv
                    .tool("mouse_up", &json!({"x": x, "y": y}))
                    .map(|_| ())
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
            // `scroll_text "Defects and walk-throughs" -220` scrolls 40 points under the widget that
            // shows this text, so a scenario aims at a pane by its title and not by a point that
            // lies elsewhere at another window size.
            "scroll_text" => {
                let dy = words
                    .get(2)
                    .and_then(|w| w.parse::<f64>().ok())
                    .ok_or("scroll_text needs the text and a distance")?;
                let mut aim = vec![words[0].clone(), words[1].clone()];
                aim.extend(words.iter().skip(3).cloned());
                let (x, y) = self.locate_text(&aim)?;
                self.srv
                    .tool("scroll", &json!({"x": x, "y": y + 40.0, "dy": dy}))
                    .map(|_| ())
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
                let mut p = self.resolve(need(1, "a path")?)?;
                // An existing file of the repository is answered as a copy, like `open`: the app
                // migrates and autosaves what it opens, and a run must not change a fixture.
                if p.is_file() && p.starts_with(self.root) {
                    let dir = std::env::temp_dir()
                        .join(format!("kopercad-qa-open-{}", std::process::id()));
                    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                    let copy = dir.join(p.file_name().unwrap_or_default());
                    std::fs::copy(&p, &copy)
                        .map_err(|e| format!("copying {}: {e}", p.display()))?;
                    p = copy;
                }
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
            _ => return Ok(false),
        };
        done.map(|()| true)
    }

    /// Steps that expect or check something and record findings Returns whether the step was one of these.
    fn steps_expect(&mut self, words: &[String]) -> Result<bool, String> {
        let a = |i: usize| words.get(i).map(String::as_str);
        let need = |i: usize, what: &str| a(i).ok_or_else(|| format!("{} needs {what}", words[0]));
        let done: Result<(), String> = match words[0].as_str() {
            "expect_one" => {
                let want = need(1, "text")?.to_lowercase();
                let count = self
                    .tree()?
                    .iter()
                    .filter(|n| {
                        n["label"]
                            .as_str()
                            .is_some_and(|l| l.to_lowercase().contains(&want))
                    })
                    .count();
                if count != 1 {
                    self.add(
                        "S3",
                        "expect",
                        format!("`{}` is on screen {count} times", words[1]),
                        &format!("exactly one control or text containing `{}`", words[1]),
                        format!("{count} found in the widget tree"),
                    );
                }
                Ok(())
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
            "wait_text" => {
                // `wait_text TEXT [SECONDS]`: polls the widget tree until a control or text
                // containing TEXT shows (default 60 s, at most 300), for a state that lasts
                // only a moment, such as the heat label between two levels. Not found in
                // time is the same finding as `expect`.
                let want = need(1, "text")?.to_lowercase();
                let secs = match a(2) {
                    Some(v) => v
                        .parse::<f64>()
                        .map_err(|_| format!("wait_text: `{v}` is not a number of seconds"))?,
                    None => 60.0,
                };
                if !secs.is_finite() {
                    return Err("wait_text needs a finite number of seconds".into());
                }
                let limit = std::time::Duration::from_secs_f64(secs.clamp(0.0, 300.0));
                let start = std::time::Instant::now();
                let found = loop {
                    let nodes = self.tree()?;
                    let found = nodes.iter().any(|n| {
                        n["label"]
                            .as_str()
                            .is_some_and(|l| l.to_lowercase().contains(&want))
                            || n["value"]
                                .as_str()
                                .is_some_and(|l| l.to_lowercase().contains(&want))
                    });
                    if found || start.elapsed() >= limit {
                        break found;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(50));
                };
                if !found {
                    self.add(
                        "S3",
                        "expect",
                        format!("`{}` not on screen within {secs} s", words[1]),
                        &format!("a control or text containing `{}`", words[1]),
                        "not found in the widget tree".into(),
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
            // `where TAG`: an author's aid that prints where a symbol of the open page is, in sheet
            // millimetres (origin and pins) and in window points, for `click_sheet` and `drag_sheet`.
            "where" => {
                let tag = need(1, "a tag")?;
                let r = self.srv.send(json!({"cmd": "scene"}))?;
                let v = &r["scene"]["sheet_view"];
                let (x0, y0, k) = (
                    v["x0"].as_f64().unwrap_or(0.0),
                    v["y0"].as_f64().unwrap_or(0.0),
                    v["scale"].as_f64().unwrap_or(1.0),
                );
                println!("  where: sheet view x0 {x0:.1} y0 {y0:.1} scale {k:.3} px per mm");
                let mut found = false;
                for sym in r["scene"]["page_symbols"].as_array().into_iter().flatten() {
                    if !sym["tag"].as_str().is_some_and(|t| t.contains(tag)) {
                        continue;
                    }
                    found = true;
                    let at = &sym["at_mm"];
                    let (mx, my) = (at[0].as_f64().unwrap_or(0.0), at[1].as_f64().unwrap_or(0.0));
                    println!(
                        "  where: {tag} {} at {mx:.1},{my:.1} mm = window {:.0},{:.0}; pins mm {}",
                        sym["symbol"].as_str().unwrap_or(""),
                        x0 + mx * k,
                        y0 + my * k,
                        sym["pins_mm"]
                    );
                }
                if !found {
                    println!("  where: no symbol tagged {tag} on the open page");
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
                    return Ok(true);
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
            _ => return Ok(false),
        };
        done.map(|()| true)
    }

    /// The sweeps, `note`, `try` and the unknown step.
    fn steps_rest(&mut self, words: &[String]) -> Result<(), String> {
        match words[0].as_str() {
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

/// The card's Next, when the app reports a tick at least [`TICK_HELD_MS`] old. When the walk is
/// about to press Next itself, its own press is the one that counts, unless the tick is so old
/// that the card had long moved on and the walk's press was meant for the step after.
fn card_next_to_press(tick: &Value, walk_presses_next: bool) -> Option<(f64, f64)> {
    let held = if walk_presses_next {
        TICK_HELD_MS + NEXT_IGNORED_MS
    } else {
        TICK_HELD_MS
    };
    if tick["tick_ms"].as_u64()? < held {
        return None;
    }
    Some((tick["x"].as_f64()?, tick["y"].as_f64()?))
}

/// How long the card held a tick before it moved on, when it still did.
const TICK_HELD_MS: u64 = 500;
/// How long after moving on by itself the card ignored a click on Next.
const NEXT_IGNORED_MS: u64 = 1500;

/// `click_text "Next"`, with or without `try`.
fn presses_next(step: &[String]) -> bool {
    let step = match step.first() {
        Some(w) if w == "try" => &step[1..],
        _ => step,
    };
    matches!(step, [verb, label, ..] if verb == "click_text" && label == "Next")
}

/// A path under the app's own home folder. Only plain names are allowed: no
/// `..` and no root, so a scenario cannot leave that folder.
pub(crate) fn app_home_path(rest: &str) -> Result<PathBuf, String> {
    let plain = Path::new(rest)
        .components()
        .all(|c| matches!(c, std::path::Component::Normal(_)));
    if !plain {
        return Err(format!("`~/{rest}` leaves the app's home folder"));
    }
    let home = std::env::temp_dir()
        .join(format!("kopercad-test-user-{}", std::process::id()))
        .join("home");
    Ok(in_home(&home, rest, cfg!(windows)))
}

/// Where the app under test keeps `rest` of the home folder. On Windows the
/// app's Documents is the test profile's (`profile/documents`): Windows does
/// not take Documents from the variables that move the home folder elsewhere.
fn in_home(home: &Path, rest: &str, windows: bool) -> PathBuf {
    let rest = Path::new(rest);
    match rest.strip_prefix("Documents") {
        Ok(below) if windows => home.join("profile").join("documents").join(below),
        _ => home.join(rest),
    }
}

/// The files a path names: the file itself, or every file matching it when a
/// component has one `*` (`Motor*.pdf`, `*DXF/*.dxf`, `/tmp/run-*/out/*.pdf`).
/// Empty when nothing matches.
pub(crate) fn match_paths(path: &Path) -> Vec<PathBuf> {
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
pub(crate) fn biggest_match(path: &Path) -> u64 {
    match_paths(path)
        .iter()
        .filter_map(|p| std::fs::metadata(p).ok())
        .map(|m| m.len())
        .max()
        .unwrap_or(0)
}

/// Words after the coordinates of a pointer step: `right`, `middle`, `line`, `page` and the held
/// keys `ctrl`, `shift`, `alt`, in any order.
pub(crate) fn pointer_words(words: &[String], args: &mut Value) -> Result<(), String> {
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

/// The words that follow a click verb as modifiers (`right`, `double`, `ctrl`, `shift`).
fn is_modifier(word: &str) -> bool {
    matches!(word, "right" | "double" | "ctrl" | "shift")
}

/// Where to click the wire between pins `a` and `b` (in either order): the middle of the longest
/// straight run of its drawn route. `wires` is the scene dump's `page_wires`.
fn wire_click_point(wires: &Value, a: &str, b: &str) -> Option<[f64; 2]> {
    let is = |name: Option<&str>, want: &str| {
        let (Some((tag, pin)), Some((want_tag, want_pin))) =
            (name.and_then(|n| n.rsplit_once(':')), want.rsplit_once(':'))
        else {
            return false;
        };
        pin == want_pin && (tag == want_tag || tag.ends_with(want_tag))
    };
    let wire = wires.as_array()?.iter().find(|w| {
        let (from, to) = (w["pins"][0].as_str(), w["pins"][1].as_str());
        (is(from, a) && is(to, b)) || (is(from, b) && is(to, a))
    })?;
    let points: Vec<[f64; 2]> = wire["points_mm"]
        .as_array()?
        .iter()
        .filter_map(|p| Some([p[0].as_f64()?, p[1].as_f64()?]))
        .collect();
    let length = |r: &[[f64; 2]]| (r[0][0] - r[1][0]).hypot(r[0][1] - r[1][1]);
    points
        .windows(2)
        .max_by(|x, y| length(x).total_cmp(&length(y)))
        .map(|r| [(r[0][0] + r[1][0]) / 2.0, (r[0][1] + r[1][1]) / 2.0])
}

#[cfg(test)]
mod wire_tests {
    use super::wire_click_point;
    use serde_json::json;

    #[test]
    fn a_wire_is_clicked_in_the_middle_of_its_longest_run() {
        let wires = json!([
            {"pins": ["-F1:2", "-K1:1"], "points_mm": [[10.0, 0.0], [10.0, 8.0], [50.0, 8.0]]},
        ]);
        assert_eq!(
            wire_click_point(&wires, "-F1:2", "-K1:1"),
            Some([30.0, 8.0])
        );
        assert_eq!(
            wire_click_point(&wires, "-K1:1", "-F1:2"),
            Some([30.0, 8.0])
        );
        assert_eq!(wire_click_point(&wires, "-F1:2", "-K1:3"), None);
    }
}

#[cfg(test)]
mod card_next_tests {
    use super::{Value, card_next_to_press, json};

    #[test]
    fn next_is_pressed_only_once_the_tick_has_been_seen() {
        let tick = |ms: u64| json!({"tick_ms": ms, "x": 10.0, "y": 20.0});
        assert_eq!(card_next_to_press(&tick(100), false), None);
        assert_eq!(card_next_to_press(&tick(600), false), Some((10.0, 20.0)));
        assert_eq!(card_next_to_press(&tick(600), true), None);
        assert_eq!(card_next_to_press(&tick(2100), true), Some((10.0, 20.0)));
        assert_eq!(card_next_to_press(&Value::Null, false), None);
    }
}

#[cfg(test)]
mod home_tests {
    use super::*;

    /// Scenarios 10, 11, 56, 26271 and 26272 looked for exports in a folder the
    /// app on Windows does not write to.
    #[test]
    fn documents_is_the_profiles_on_windows() {
        let home = Path::new("home");
        let pdf = "Documents/KoperCAD/a.pdf";
        assert_eq!(
            in_home(home, pdf, true),
            home.join("profile/documents/KoperCAD/a.pdf")
        );
        assert_eq!(in_home(home, pdf, false), home.join(pdf));
        assert_eq!(in_home(home, "AppData/x", true), home.join("AppData/x"));
    }
}
