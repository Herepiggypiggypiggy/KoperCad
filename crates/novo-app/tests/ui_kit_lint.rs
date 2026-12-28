//! UI kit lint (readiness plan M1, ratchet mode).
//!
//! Scans the `novo-app` sources for code that builds by hand what the UI kit
//! (`novo_theme::kit`, `novo_theme::widgets`) and the window framework
//! (`app/panel.rs`) already provide, and reports the counts per rule with the
//! first few places. It fails the build on new violations only (ratchet); milestone M3 turns it
//! into an error once every window is migrated (it fails on new violations only).
//!
//! Modes, chosen with the environment variable `KOPERCAD_UI_LINT`:
//! - unset or `ratchet`: fail when a rule's count is above
//!   `ui_kit_lint_baseline.txt`, so no new violation can be added while the old
//!   ones are migrated. Migrating code lowers the baseline in the same PR;
//! - `warn`: print the report, always pass;
//! - `error`: fail on any violation (the M3 mode);
//! - `baseline`: print the current counts in the baseline file's format.
//!
//! A violation that is deliberate carries `// ui-lint: allow <rule>` on its
//! line or the line above.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

struct Rule {
    name: &'static str,
    /// Why, and what to use instead.
    advice: &'static str,
    /// A line matches when it contains any of these.
    needles: &'static [&'static str],
    /// Files (relative to `src/`) where the rule does not apply.
    exempt: &'static [&'static str],
}

const RULES: &[Rule] = &[
    Rule {
        name: "raw-window",
        advice: "windows go through app/panel.rs (Panel::new, panel::dialog), not egui::Window",
        needles: &["egui::Window::new(", "Window::new(&", "Window::new(\""],
        exempt: &["app/panel.rs", "app/panel_dock.rs"],
    },
    Rule {
        name: "colour-literal",
        advice: "colours come from the palette roles (novo_theme::Palette), not literals",
        needles: &[
            "Color32::from_rgb(",
            "Color32::from_rgba_unmultiplied(",
            "Color32::from_rgba_premultiplied(",
            "Color32::from_gray(",
            "Color32::from_black_alpha(",
            "Color32::from_white_alpha(",
            "Color32::WHITE",
            "Color32::BLACK",
            "Color32::RED",
            "Color32::GREEN",
            "Color32::BLUE",
            "Color32::YELLOW",
            "Color32::LIGHT_",
            "Color32::DARK_",
            "Color32::GRAY",
        ],
        // Colours of a sheet of paper in a preview are named in
        // `novo_theme::paper`, not exempted here. The loading screen is a picture
        // with its own colours, the same in every theme.
        exempt: &["theme.rs", "splash/art.rs"],
    },
    Rule {
        name: "raw-number-field",
        advice: "numbers use kit::NumberField (unit outside the text, outline on invalid)",
        needles: &["egui::DragValue::new(", "DragValue::new("],
        exempt: &[],
    },
    Rule {
        name: "radio-button",
        advice: "2 to 4 choices use widgets::segmented, more use kit::dropdown; never radio buttons",
        needles: &["radio_value(", "ui.radio(", "RadioButton::new("],
        exempt: &[],
    },
    Rule {
        name: "raw-slider",
        advice: "sliders only for time or display levels; engineering values use kit::NumberField",
        needles: &["egui::Slider::new(", "Slider::new("],
        exempt: &[],
    },
    Rule {
        name: "raw-combo-box",
        advice: "choices use kit::dropdown (type-to-search from 8 items, recent on top)",
        needles: &["egui::ComboBox::", "ComboBox::from_"],
        exempt: &[],
    },
];

/// How many `ui.button(` lines in a row after a `context_menu(` make a
/// button-stack menu.
const BUTTON_STACK: usize = 6;
const LOOKAHEAD: usize = 60;

#[derive(Default)]
struct Report {
    counts: BTreeMap<&'static str, usize>,
    examples: BTreeMap<&'static str, Vec<String>>,
}

impl Report {
    fn add(&mut self, rule: &'static str, place: String) {
        *self.counts.entry(rule).or_default() += 1;
        let list = self.examples.entry(rule).or_default();
        if list.len() < 5 {
            list.push(place);
        }
    }
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

fn is_test_file(rel: &str) -> bool {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    name == "tests.rs"
        || name.ends_with("_tests.rs")
        || rel.contains("/tests/")
        || rel.split('/').any(|part| part.ends_with("_tests"))
}

/// The code of a file without its trailing `#[cfg(test)] mod tests` block.
fn production_part(text: &str) -> &str {
    match text.find("#[cfg(test)]\nmod tests") {
        Some(i) => &text[..i],
        None => text,
    }
}

fn allowed(lines: &[&str], i: usize, rule: &str) -> bool {
    let marker = format!("ui-lint: allow {rule}");
    lines[i].contains(&marker) || (i > 0 && lines[i - 1].contains(&marker))
}

fn scan(src: &Path) -> Report {
    let mut files = Vec::new();
    rust_files(src, &mut files);
    let mut report = Report::default();
    for path in files {
        let rel = path
            .strip_prefix(src)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        if is_test_file(&rel) {
            continue;
        }
        let text = fs::read_to_string(&path).unwrap();
        let lines: Vec<&str> = production_part(&text).lines().collect();
        for (i, line) in lines.iter().enumerate() {
            let code = line.trim_start();
            if code.starts_with("//") {
                continue;
            }
            for rule in RULES {
                if rule.exempt.contains(&rel.as_str()) {
                    continue;
                }
                if rule.needles.iter().any(|n| line.contains(n)) && !allowed(&lines, i, rule.name) {
                    report.add(rule.name, format!("{rel}:{}", i + 1));
                }
            }
            if line.contains(".context_menu(") && !allowed(&lines, i, "button-stack-menu") {
                let end = (i + LOOKAHEAD).min(lines.len());
                let buttons = lines[i..end]
                    .iter()
                    .filter(|l| l.contains("ui.button(") || l.contains("Button::new("))
                    .count();
                if buttons >= BUTTON_STACK {
                    report.add("button-stack-menu", format!("{rel}:{}", i + 1));
                }
            }
        }
    }
    report
}

const ALL_RULES: &[&str] = &[
    "raw-window",
    "colour-literal",
    "raw-number-field",
    "radio-button",
    "raw-slider",
    "raw-combo-box",
    "button-stack-menu",
];

fn advice(rule: &str) -> &'static str {
    if rule == "button-stack-menu" {
        return "right-click menus use kit::menu (real rows, at most 12 plus More), not stacked buttons";
    }
    RULES
        .iter()
        .find(|r| r.name == rule)
        .map_or("", |r| r.advice)
}

fn baseline() -> BTreeMap<String, usize> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/ui_kit_lint_baseline.txt");
    let text = fs::read_to_string(path).unwrap_or_default();
    text.lines()
        .filter_map(|l| {
            let (name, n) = l.split_once('=')?;
            Some((name.trim().to_owned(), n.trim().parse().ok()?))
        })
        .collect()
}

#[test]
fn ui_kit_lint() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let report = scan(&src);
    let mode = std::env::var("KOPERCAD_UI_LINT").unwrap_or_default();
    let count = |r: &str| report.counts.get(r).copied().unwrap_or(0);

    if mode == "baseline" {
        for r in ALL_RULES {
            println!("{r}={}", count(r));
        }
        return;
    }

    println!(
        "UI kit lint ({} mode)",
        if mode.is_empty() { "ratchet" } else { &mode }
    );
    for r in ALL_RULES {
        println!("  {r}: {}  ({})", count(r), advice(r));
        for place in report.examples.get(r).into_iter().flatten() {
            println!("      {place}");
        }
    }

    let base = baseline();
    let failures: Vec<String> = match mode.as_str() {
        "warn" => Vec::new(),
        "error" => ALL_RULES
            .iter()
            .filter(|r| count(r) > 0)
            .map(|r| format!("{r}: {} violations", count(r)))
            .collect(),
        _ => ALL_RULES
            .iter()
            .filter(|r| count(r) > base.get(**r).copied().unwrap_or(0))
            .map(|r| {
                format!(
                    "{r}: {} violations, baseline {}",
                    count(r),
                    base.get(*r).copied().unwrap_or(0)
                )
            })
            .collect(),
    };
    assert!(failures.is_empty(), "UI kit lint: {failures:?}");
}

#[test]
fn the_scanner_finds_each_kind_of_violation_and_honours_allow_markers() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path();
    fs::create_dir_all(src.join("app")).unwrap();
    fs::write(
        src.join("app/a.rs"),
        "fn f(ctx: &C) {\n    egui::Window::new(\"x\");\n    let c = Color32::from_rgb(1, 2, 3);\n    \
         // ui-lint: allow colour-literal\n    let d = Color32::WHITE;\n    ui.add(egui::DragValue::new(&mut v));\n    \
         ui.radio_value(&mut a, 1, \"x\");\n}\n\n#[cfg(test)]\nmod tests {\n    fn t() { Color32::RED; }\n}\n",
    )
    .unwrap();
    fs::write(
        src.join("app/panel.rs"),
        "fn f() { egui::Window::new(\"ok\"); }\n",
    )
    .unwrap();
    fs::write(src.join("app/x_tests.rs"), "fn f() { Color32::RED; }\n").unwrap();
    let mut menu = String::from("fn m(r: &R) {\n    r.context_menu(|ui| {\n");
    for _ in 0..7 {
        menu.push_str("        if ui.button(\"x\").clicked() {}\n");
    }
    menu.push_str("    });\n}\n");
    fs::write(src.join("app/m.rs"), menu).unwrap();

    let report = scan(src);
    let n = |r: &str| report.counts.get(r).copied().unwrap_or(0);
    assert_eq!(n("raw-window"), 1);
    assert_eq!(
        n("colour-literal"),
        1,
        "one literal is allowed, the test module and test file skipped"
    );
    assert_eq!(n("raw-number-field"), 1);
    assert_eq!(n("radio-button"), 1);
    assert_eq!(n("button-stack-menu"), 1);
    assert_eq!(n("raw-combo-box"), 0);
}
