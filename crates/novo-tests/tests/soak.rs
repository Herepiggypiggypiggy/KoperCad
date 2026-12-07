//! Soak test (T15): a long run of mixed work on one project, the way a day of
//! editing goes: edits, undo and redo, autosave, save, a crash and recovery.
//!
//! Every step checks something that must hold for hours:
//! - the dirty flag never says "clean" while the project differs from the
//!   saved file (a false clean loses work on close);
//! - a crash at any moment offers the work back whole;
//! - one edit stays inside its budget (p99, release builds only);
//! - memory settles: after a warm-up the resident size does not keep growing.
//!
//! `cargo test -p novo-tests --test soak` runs a short version (a few seconds,
//! small project). The long run is ignored by default and sized by variables:
//!
//! ```text
//! KOPERCAD_SOAK_SECS=3600 KOPERCAD_SOAK_FEEDERS=100 \
//!   cargo test --release -p novo-tests --test soak -- --ignored --nocapture
//! ```
//!
//! `KOPERCAD_SOAK_REPORT=file.md` writes the numbers. The CI nightly job runs
//! 10 minutes (`.github/workflows/perf.yml`).

use std::path::Path;
use std::time::{Duration, Instant};

use novo_core::{DeviceTag, Document, Placement, Point};
use novo_storage::Session;
use novo_tests::{Big, BigSpec, big_project};

/// One edit (move, retag, undo, redo) must finish inside this in a release
/// build. Debug builds only check the loose limit below.
const EDIT_P99_MS: f64 = 50.0;
const EDIT_P99_DEBUG_MS: f64 = 500.0;
/// Resident memory may grow this much after the warm-up third of the run.
const RSS_GROWTH_LIMIT_MB: f64 = 64.0;

/// Splitmix64: the same sequence on every machine.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

/// Resident set size in MB (Linux; 0 elsewhere, which skips the memory check).
fn rss_mb() -> f64 {
    std::fs::read_to_string("/proc/self/statm")
        .ok()
        .and_then(|s| {
            s.split_whitespace()
                .nth(1)
                .and_then(|p| p.parse::<f64>().ok())
        })
        .map_or(0.0, |pages| pages * 4096.0 / 1e6)
}

/// The project as text without the id counter (undo does not give ids back).
fn content(doc: &Document) -> String {
    doc.project()
        .to_json()
        .lines()
        .filter(|l| !l.contains("\"next_id\""))
        .collect::<Vec<_>>()
        .join("\n")
}

struct Stats {
    ops: u64,
    edits_ms: Vec<f64>,
    crashes: u64,
    saves: u64,
    autosaves: u64,
    rss_start: f64,
    rss_warm: f64,
    rss_end: f64,
}

impl Stats {
    fn p99(&mut self) -> f64 {
        self.edits_ms
            .sort_by(|a, b| a.partial_cmp(b).expect("no NaN"));
        let i = (self.edits_ms.len() * 99 / 100).min(self.edits_ms.len().saturating_sub(1));
        self.edits_ms.get(i).copied().unwrap_or(0.0)
    }
}

fn run_soak(spec: BigSpec, duration: Duration, max_ops: u64) -> Stats {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("soak.novo");
    let mut doc = Document::default();
    let big: Big = big_project(&mut doc, spec).expect("generator");
    let mut session = Session::create(&path, doc.project()).unwrap();
    let mut saved_json = content(&doc);
    let mut rng = Rng(0x50AC);
    let mut stats = Stats {
        ops: 0,
        edits_ms: Vec::new(),
        crashes: 0,
        saves: 0,
        autosaves: 0,
        rss_start: rss_mb(),
        rss_warm: 0.0,
        rss_end: 0.0,
    };
    let started = Instant::now();
    let warm_at = duration / 3;
    let mut warmed = false;

    while started.elapsed() < duration && stats.ops < max_ops {
        stats.ops += 1;
        if !warmed && started.elapsed() >= warm_at {
            warmed = true;
            stats.rss_warm = rss_mb();
        }
        let t = Instant::now();
        let edit_like = match rng.below(100) {
            0..=44 => {
                let (x, y) = (rng.below(400) as f64, rng.below(250) as f64);
                let (_, c) = doc
                    .transact("Move", |tx| {
                        tx.move_symbol(big.probe, Placement::at(Point::new(x, y)))
                    })
                    .expect("move");
                session.record(&c);
                true
            }
            45..=59 => {
                let device = big.devices[rng.below(big.devices.len())];
                let tag = DeviceTag::parse(&format!("=A1+X1-Z{}", rng.below(900) + 100)).unwrap();
                if let Ok((_, c)) = doc.transact("Retag", |tx| tx.set_tag(device, tag)) {
                    session.record(&c);
                }
                true
            }
            60..=74 => {
                if let Some(c) = doc.undo().expect("undo") {
                    session.record(&c);
                }
                true
            }
            75..=84 => {
                if let Some(c) = doc.redo().expect("redo") {
                    session.record(&c);
                }
                true
            }
            85..=92 => {
                session.autosave(doc.project()).expect("autosave");
                stats.autosaves += 1;
                false
            }
            93..=96 => {
                session.save(doc.project()).expect("save");
                doc.mark_saved();
                saved_json = content(&doc);
                stats.saves += 1;
                assert!(!doc.is_dirty(), "clean right after a save");
                false
            }
            _ => {
                session = crash_and_recover(&path, &mut doc, session);
                saved_json = content(&doc);
                stats.crashes += 1;
                false
            }
        };
        if edit_like {
            stats.edits_ms.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        // The dirty flag may be cautious (dirty when equal) but never wrong
        // the other way. Checked now and then: serialising is not free.
        if stats.ops.is_multiple_of(25) && !doc.is_dirty() {
            assert_eq!(
                content(&doc),
                saved_json,
                "op {}: the flag says clean but the project differs from the file",
                stats.ops
            );
        }
    }
    stats.rss_end = rss_mb();
    let _ = session.close();
    stats
}

/// The app dies without closing. The work comes back whole, and the editor
/// carries on with it.
fn crash_and_recover(path: &Path, doc: &mut Document, mut session: Session) -> Session {
    session
        .autosave(doc.project())
        .expect("autosave before crash");
    let expected = doc.project().to_json();
    drop(session); // no close: the app died
    let opened = Session::open(path).expect("reopen");
    let recovered = opened
        .recovered
        .as_ref()
        .map(|r| r.project.to_json())
        .unwrap_or_else(|| opened.project.to_json());
    assert_eq!(recovered, expected, "recovery offers the work back whole");
    let mut next = opened.session;
    if opened.recovered.is_some() {
        next.accept_recovery();
    }
    next.save(doc.project()).expect("save after recovery");
    doc.mark_saved();
    next
}

fn report(stats: &mut Stats, label: &str) -> String {
    let p99 = stats.p99();
    format!(
        "# Soak run ({label})\n\n| Measure | Value |\n| --- | ---: |\n| operations | {} |\n| edit p99 | {:.2} ms |\n| autosaves | {} |\n| saves | {} |\n| crashes recovered | {} |\n| RSS start | {:.1} MB |\n| RSS after warm-up | {:.1} MB |\n| RSS end | {:.1} MB |\n",
        stats.ops,
        p99,
        stats.autosaves,
        stats.saves,
        stats.crashes,
        stats.rss_start,
        stats.rss_warm,
        stats.rss_end
    )
}

fn check(stats: &mut Stats, label: &str) {
    let text = report(stats, label);
    println!("{text}");
    if let Ok(out) = std::env::var("KOPERCAD_SOAK_REPORT") {
        std::fs::write(out, &text).expect("write report");
    }
    let limit = if cfg!(debug_assertions) {
        EDIT_P99_DEBUG_MS
    } else {
        EDIT_P99_MS
    };
    let p99 = stats.p99();
    assert!(p99 < limit, "edit p99 {p99:.1} ms is over {limit} ms");
    if stats.rss_warm > 0.0 {
        let grown = stats.rss_end - stats.rss_warm;
        assert!(
            grown < RSS_GROWTH_LIMIT_MB,
            "memory kept growing: {:.1} MB after warm-up",
            grown
        );
    }
    assert!(
        stats.crashes > 0 || stats.ops < 100,
        "the run included crashes"
    );
}

#[test]
fn a_short_mixed_session_keeps_the_dirty_flag_honest_and_recovers() {
    let mut stats = run_soak(BigSpec::SMALL, Duration::from_secs(20), 600);
    check(&mut stats, "short");
}

#[test]
#[ignore = "long run: set KOPERCAD_SOAK_SECS, see the file header"]
fn a_long_mixed_session_stays_fast_and_does_not_leak() {
    let secs: u64 = std::env::var("KOPERCAD_SOAK_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(600);
    let feeders: usize = std::env::var("KOPERCAD_SOAK_FEEDERS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(100);
    let mut stats = run_soak(BigSpec::new(feeders), Duration::from_secs(secs), u64::MAX);
    check(&mut stats, &format!("{secs} s, {feeders} feeders"));
}
