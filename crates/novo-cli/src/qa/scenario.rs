//! Scenario files: the `.qa` format, its parser and the loader.

use std::path::PathBuf;

#[derive(Debug, Clone)]
pub(crate) struct Scenario {
    pub(crate) file: String,
    pub(crate) title: String,
    pub(crate) area: String,
    /// Sizes this scenario insists on (empty: the run's sizes).
    pub(crate) sizes: Vec<String>,
    /// Long scenarios (the sweeps) run only with `--slow`.
    pub(crate) slow: bool,
    /// Environment the app starts with (`@env NAME=VALUE`).
    pub(crate) env: Vec<(String, String)>,
    /// `@auto_next`: the runner clicks the lesson card's Next after a tick.
    pub(crate) auto_next: bool,
    /// `@partial_lesson <why>`: a lesson walk that is meant to stop before the Done card.
    pub(crate) partial_lesson: bool,
    pub(crate) steps: Vec<StepLine>,
}

#[derive(Debug, Clone)]
pub(crate) struct StepLine {
    pub(crate) line: usize,
    pub(crate) text: String,
    pub(crate) words: Vec<String>,
}

/// The scenarios found, and the files that could not be read or parsed (file and reason): a
/// typo in one file must not stop the others.
pub(crate) fn load_all(
    paths: &[PathBuf],
    only: Option<&str>,
) -> Result<(Vec<Scenario>, Vec<String>), String> {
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

/// Header lines `@title`, `@area`, `@sizes`, `@slow`, `@env`, `@auto_next`, `@partial_lesson`; every other non-blank, non-`#`
/// line is one step: a verb followed by words (quotes group words).
pub(crate) fn parse_scenario(file: &str, text: &str) -> Result<Scenario, String> {
    let mut s = Scenario {
        file: file.to_owned(),
        title: file.to_owned(),
        area: "General".into(),
        sizes: Vec::new(),
        slow: false,
        env: Vec::new(),
        auto_next: false,
        partial_lesson: false,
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
                "auto_next" => s.auto_next = true,
                "partial_lesson" if rest.is_empty() => {
                    return Err(format!("line {}: @partial_lesson wants a reason", i + 1));
                }
                "partial_lesson" => s.partial_lesson = true,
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

pub(crate) const KNOWN_VERBS: &[&str] = &[
    "open",
    "fresh",
    "library",
    "user_catalog",
    "supplier_list",
    "macro_library",
    "learn_progress",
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
    "click_sheet",
    "move_sheet",
    "scroll_sheet",
    "drag_sheet",
    "mouse_down_sheet",
    "mouse_up_sheet",
    "mouse_down",
    "mouse_up",
    "hold_text",
    "move_text",
    "ensure_visible",
    "release",
    "key_down",
    "key_up",
    "pad",
    "drag",
    "scroll",
    "scroll_text",
    "key",
    "text",
    "answer_dialog",
    "import_table",
    "open_starter_example",
    "install_addon",
    "expect",
    "expect_not",
    "wait_text",
    "expect_one",
    "where",
    "click_pin",
    "click_wire",
    "drag_pin",
    "click_device",
    "click_device3d",
    "drag_device3d",
    "click_tag",
    "click_badge",
    "hold_badge",
    "hold_device",
    "click_anchor",
    "click_anchor_type",
    "pick_entry",
    "click_row",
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
pub(crate) fn split_words(line: &str) -> Result<Vec<String>, String> {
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

#[cfg(test)]
mod auto_next_tests {
    use super::parse_scenario;

    #[test]
    fn only_a_walk_that_asks_presses_next_itself() {
        assert!(!parse_scenario("a.qa", "wait 4").unwrap().auto_next);
        assert!(
            parse_scenario("a.qa", "@auto_next\nwait 4")
                .unwrap()
                .auto_next
        );
    }
}

impl Scenario {
    /// A walk through a lesson by real input: it has to end on the lesson's Done card.
    pub(crate) fn must_finish_its_lesson(&self) -> bool {
        !self.partial_lesson
            && self.file.contains("-lesson-")
            && self.title.contains("by real input")
    }
}

#[cfg(test)]
mod lesson_walk_tests {
    use super::parse_scenario;

    #[test]
    fn a_lesson_walk_by_real_input_must_finish_unless_it_says_why_not() {
        let walk = "@title Lesson walk by real input: Tiny (tiny)\nwait 4";
        let must =
            |file: &str, text: &str| parse_scenario(file, text).unwrap().must_finish_its_lesson();
        assert!(must("1-lesson-tiny.qa", walk));
        assert!(!must("1-tiny.qa", walk));
        assert!(!must(
            "1-lesson-tiny.qa",
            "@title A lesson card shot\nwait 4"
        ));
        assert!(!must(
            "1-lesson-tiny.qa",
            &format!("@partial_lesson only step 1 matters\n{walk}")
        ));
        assert!(parse_scenario("a.qa", "@partial_lesson\nwait 4").is_err());
    }
}
