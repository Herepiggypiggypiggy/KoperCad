//! Counts what every shipped example draws over something else: text over text, wires, symbols
//! and the frame, and symbols on the frame line.
//!
//!   cargo run -p novo-tests --example example_texts -- [-v] [ID...]
//!
//! `--lessons` looks at the projects that lessons ship instead (`ID` is then a lesson folder).
//!
//! `--screen ID...` shows the pages whole in a window of 1366x768 and 1920x1080 and lists the texts
//! that then lie over a line.
//!
//! One line per example and cause; `-v` adds a line per conflict with its page and place.

use novo_core::Document;
use novo_tests::text_conflicts::group;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let verbose = args.iter().any(|a| a == "-v");
    let ids: Vec<&String> = args.iter().filter(|a| !a.starts_with('-')).collect();
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    if args.iter().any(|a| a == "--screen") {
        for id in ids {
            let mut doc = Document::default();
            let all = novo_examples::registry::all_examples(&repo);
            let spec = all
                .iter()
                .find(|s| s.id == id.as_str())
                .expect("a shipped example");
            (spec.build)(&mut doc).expect("builds");
            for (name, window) in novo_tests::example_texts::WINDOWS {
                let found = novo_tests::example_texts::on_screen(doc.project(), window);
                println!(
                    "{id} {name}: {} of {} texts over a line, {} part numbers astray",
                    found.over.len(),
                    found.shown,
                    found.astray.len()
                );
                if verbose {
                    let all = found.over.iter().chain(&found.astray);
                    all.for_each(|l| println!("    {l}"));
                }
            }
        }
        return;
    }
    if args.iter().any(|a| a == "--lessons") {
        for (name, project) in novo_tests::example_texts::lesson_projects(&repo) {
            let lesson = name.split('/').next().unwrap_or_default();
            if ids.is_empty() || ids.iter().any(|id| *id == lesson) {
                let found = novo_tests::example_texts::check_project(&project);
                print!("{}", summary(&name, &found));
                if verbose {
                    found.lines.iter().for_each(|l| println!("    {l}"));
                }
            }
        }
        return;
    }
    let names: Vec<String> = novo_examples::registry::all_examples(&repo)
        .into_iter()
        .map(|s| s.id.to_string())
        .filter(|id| ids.is_empty() || ids.contains(&id))
        .collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let out = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                while let Some(id) =
                    names.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                {
                    let text = report(&repo, id, verbose);
                    out.lock().unwrap().push((id.clone(), text));
                }
            });
        }
    });
    let mut out = out.into_inner().unwrap();
    out.sort();
    for (_, text) in out {
        print!("{text}");
    }
}

fn report(repo: &std::path::Path, id: &str, verbose: bool) -> String {
    use std::fmt::Write as _;
    let mut doc = Document::default();
    let spec = novo_examples::registry::all_examples(repo)
        .into_iter()
        .find(|s| s.id == id)
        .unwrap();
    let started = std::time::Instant::now();
    (spec.build)(&mut doc).unwrap();
    let built = started.elapsed().as_secs_f32();
    let found = novo_tests::example_texts::check(&doc);
    let mut text = summary(id, &found);
    if verbose {
        let checked = started.elapsed().as_secs_f32() - built;
        writeln!(text, "    built in {built:.1} s, checked in {checked:.1} s").unwrap();
        for line in found.lines {
            writeln!(text, "    {line}").unwrap();
        }
    }
    text
}

/// The counts of one project: a line, then one per cause.
fn summary(id: &str, found: &novo_tests::example_texts::Findings) -> String {
    use std::fmt::Write as _;
    let mut text = format!(
        "{id}: {} conflicts, {} feeds near the top, {} part numbers astray, {} left off\n",
        found.conflicts.len(),
        found.feeds,
        found.astray.len(),
        found.left_off
    );
    for (cause, (n, depth)) in group(&found.conflicts) {
        writeln!(text, "  {n:4} {cause} (worst {depth:.1})").unwrap();
    }
    text
}
