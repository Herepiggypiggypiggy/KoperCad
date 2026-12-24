//! Counts what every shipped example draws over something else: text over text, wires, symbols
//! and the frame, and symbols on the frame line.
//!
//!   cargo run -p novo-tests --example example_texts -- [-v] [ID...]
//!
//! One line per example and cause; `-v` adds a line per conflict with its page and place.

use novo_core::Document;
use novo_tests::text_conflicts::group;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let verbose = args.iter().any(|a| a == "-v");
    let ids: Vec<&String> = args.iter().filter(|a| *a != "-v").collect();
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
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
    let mut text = format!(
        "{id}: {} conflicts, {} feeds near the top\n",
        found.conflicts.len(),
        found.feeds
    );
    for (cause, (n, depth)) in group(&found.conflicts) {
        writeln!(text, "  {n:4} {cause} (worst {depth:.1})").unwrap();
    }
    if verbose {
        let checked = started.elapsed().as_secs_f32() - built;
        writeln!(text, "    built in {built:.1} s, checked in {checked:.1} s").unwrap();
        for line in found.lines {
            writeln!(text, "    {line}").unwrap();
        }
    }
    text
}
