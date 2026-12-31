//! CPU timings of the model adapter on a big page: 10,000 symbols, each with
//! a bent wire. Run with
//! `cargo test --release -p novo-canvas --test model_perf -- --nocapture`.
//!
//! CI runs the debug build beside many other tests, where a fixed time limit
//! measures the load of the machine. So the debug build judges the two things
//! that matter against what it measures in the same run:
//!
//! - cost: a time in "units" of [`reference`], a fixed piece of work of this
//!   file that runs right beside what is measured, so it is slow when the
//!   machine is slow;
//! - growth: the same work on a page a quarter of the size. Linear work takes
//!   4 times as long on the big page, work that goes with the square 16 times.
//!
//! The first hand-over of notes is the fastest of three runs, the one least
//! disturbed. The cost of an edit is the 6th slowest of 60, against the 6th
//! slowest reference run between them, so a program that is slow on one edit
//! in ten is over the limit too. Its growth compares the fastest runs, which
//! a busy moment on one of the two pages does not tilt.

use novo_canvas::model::{NoteAnchor, SymbolNote};
use novo_canvas::model::{PageScene, PlaceholderArt};
use novo_canvas::{Aabb, BoxMode, Vec2};
use novo_core::{
    DeviceTag, Document, Endpoint, PageId, Pin, Placement, Point, SymbolId, SymbolRole,
};
use std::time::{Duration, Instant};

const SYMBOLS: usize = 10_000;
// The limits of the debug build (see the top of the file).
const EDIT_UNITS: f64 = 35.0;
const NOTED_UNITS: f64 = 45.0;
const FIRST_UNITS: f64 = 150.0;
const GROWTH: f64 = 7.0;

fn time<T>(label: &str, runs: u32, mut f: impl FnMut() -> T) -> Duration {
    let start = Instant::now();
    for _ in 0..runs {
        std::hint::black_box(f());
    }
    let per = start.elapsed() / runs;
    eprintln!("{label}: {:.3} ms", per.as_secs_f64() * 1000.0);
    per
}

/// Work that has nothing to do with the program: entering 4,000 points in a
/// map and looking them up again. About 10 ms in a debug build.
fn reference() -> f32 {
    let mut map = std::collections::HashMap::new();
    for i in 0..4_000u32 {
        map.insert(i, Vec2::new(i as f32, (i % 60) as f32));
    }
    let mut sum = Vec2::ZERO;
    for i in 0..40_000u32 {
        sum += map[&(i.wrapping_mul(7919) % 4_000)].min(sum);
    }
    sum.x + sum.y
}

fn once<T>(f: impl FnOnce() -> T) -> Duration {
    let start = Instant::now();
    std::hint::black_box(f());
    start.elapsed()
}

/// A page of `symbols` terminals, each with a bent wire, and the first symbol.
fn big_page(symbols: usize) -> (Document, PageId, SymbolId) {
    let mut doc = Document::default();
    let ((page, first), _) = doc
        .transact("big", |tx| {
            let page = tx.add_page("1")?;
            let strip = tx.add_terminal_strip(DeviceTag::parse("-X1")?)?;
            let mut first = None;
            for i in 0..symbols {
                let t = tx.add_terminal(strip, i.to_string())?;
                let (x, y) = ((i % 60) as f64 * 40.0, (i / 60) as f64 * 40.0);
                let sym = tx.place_symbol(
                    page,
                    "iec/terminal",
                    Placement::at(Point::new(x, y)),
                    vec![Pin::new("1", 0.0, -2.5), Pin::new("2", 0.0, 2.5)],
                    SymbolRole::Terminal { terminals: vec![t] },
                )?;
                first.get_or_insert(sym);
                let wire = tx.connect(
                    Endpoint::pin(sym, 0),
                    Endpoint::Free {
                        at: Point::new(x + 20.0, y - 12.5),
                    },
                )?;
                tx.update::<novo_core::Wire>(wire, |w| {
                    w.route = vec![Point::new(x, y - 10.0), Point::new(x + 20.0, y - 10.0)];
                })?;
            }
            Ok((page, first.unwrap()))
        })
        .unwrap();
    (doc, page, first)
}

/// One cross reference note for every symbol of the page.
fn notes_for(doc: &Document, page: PageId) -> Vec<SymbolNote> {
    doc.project()
        .page_contents(page)
        .symbols
        .into_iter()
        .map(|symbol| SymbolNote {
            symbol,
            lines: vec!["-K1 3.4".into()],
            warning: false,
            anchor: NoteAnchor::default(),
            rows: Vec::new(),
            density: Default::default(),
            fade: Default::default(),
        })
        .collect()
}

const EDITS: usize = 60;

/// The time that a tenth of the runs reach or pass (the 6th slowest of 60).
/// One or two runs that a busy machine stretched do not count.
fn tenth_slowest(runs: &mut [Duration]) -> Duration {
    runs.sort_unstable_by(|a, b| b.cmp(a));
    runs[runs.len() / 10 - 1]
}

/// Moves one symbol 60 times: the 6th slowest apply, the 6th slowest
/// reference run between them and the fastest apply.
fn applies(
    doc: &mut Document,
    ps: &mut PageScene,
    first: SymbolId,
    k: &mut f64,
) -> (Duration, Duration, Duration) {
    let (mut edits, mut units) = (Vec::new(), Vec::new());
    for _ in 0..EDITS {
        *k += 1.0;
        let (_, changes) = doc
            .transact("move", |tx| {
                tx.move_symbol(first, Placement::at(Point::new(*k, 0.0)))
            })
            .unwrap();
        edits.push(once(|| ps.apply(doc.project(), &changes, &PlaceholderArt)));
        units.push(once(reference));
    }
    let (edit, unit) = (tenth_slowest(&mut edits), tenth_slowest(&mut units));
    eprintln!(
        "  best {:?}, 6th slowest {edit:?}, worst {:?}, reference {unit:?}",
        edits[EDITS - 1],
        edits[0]
    );
    (edit, unit, edits[EDITS - 1])
}

/// The fastest of three first hand-overs of a note for every symbol, and the
/// fastest reference run between them. Returns the last scene, with its notes.
fn first_notes(doc: &Document, page: PageId) -> (Duration, Duration, PageScene) {
    let notes = notes_for(doc, page);
    let (mut best, mut unit) = (Duration::MAX, Duration::MAX);
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    for round in 0..3 {
        if round > 0 {
            ps = PageScene::new(doc.project(), page, &PlaceholderArt);
        }
        unit = unit.min(once(reference));
        let notes = notes.clone();
        best = best.min(once(|| ps.set_notes(doc.project(), notes, &PlaceholderArt)));
        unit = unit.min(once(reference));
    }
    eprintln!("  fastest {best:?}, reference {unit:?}");
    (best, unit, ps)
}

/// Fails when `took` is more than `most` times `of`.
#[track_caller]
fn at_most(what: &str, took: Duration, of: Duration, most: f64) {
    let ratio = took.as_secs_f64() / of.as_secs_f64();
    eprintln!("{what}: {ratio:.1} (at most {most})");
    assert!(ratio <= most, "{what}: {ratio:.1}, at most {most}");
}

#[test]
fn big_page_cpu_budget() {
    let (mut doc, page, first) = big_page(SYMBOLS);
    let (mut small_doc, small_page, small_first) = big_page(SYMBOLS / 4);
    let build = time("build page scene", 1, || {
        PageScene::new(doc.project(), page, &PlaceholderArt)
    });
    let ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let mut i = 0usize;
    let part = time("wire part under the pointer", 50, || {
        i += 1;
        let p = Vec2::new((i % 60) as f32 * 40.0 + 7.0, (i % 50) as f32 * 40.0);
        ps.wire_part_at(doc.project(), p, 2.0)
    });
    time("page_contents (10k symbols, 10k wires)", 20, || {
        doc.project().page_contents(page)
    });
    let mut small = PageScene::new(small_doc.project(), small_page, &PlaceholderArt);
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    let (mut k, mut small_k) = (0.0, 0.0);
    eprintln!("apply one moved symbol, 2.5k then 10k:");
    let (_, _, small_edit) = applies(&mut small_doc, &mut small, small_first, &mut small_k);
    let (edit, edit_unit, edit_best) = applies(&mut doc, &mut ps, first, &mut k);
    // Cross-reference notes are handed over every frame; unchanged notes
    // must cost a comparison.
    eprintln!("set notes (first), 2.5k then 10k:");
    let (small_first_notes, _, mut small) = first_notes(&small_doc, small_page);
    let (first_set, first_unit, mut ps) = first_notes(&doc, page);
    let notes = notes_for(&doc, page);
    let same_notes = time("set 10k notes (unchanged)", 5, || {
        ps.set_notes(doc.project(), notes.clone(), &PlaceholderArt)
    });
    // An edit with 10k notes on the page only places the notes near it.
    eprintln!("apply one moved symbol with notes, 2.5k then 10k:");
    let (_, _, small_noted) = applies(&mut small_doc, &mut small, small_first, &mut small_k);
    let (noted, noted_unit, noted_best) = applies(&mut doc, &mut ps, first, &mut k);
    let zoom = 1.0;
    let mut j = 0usize;
    let pick = time("pick under the pointer", 200, || {
        j += 1;
        let p = Vec2::new((j % 60) as f32 * 40.0 + 1.0, (j % 160) as f32 * 40.0);
        ps.scene().pick(p, 2.0, zoom)
    });
    let rect = Aabb::new(Vec2::new(0.0, 0.0), Vec2::new(600.0, 600.0));
    let boxed = time("box select 15 x 15 symbols", 20, || {
        ps.scene().box_select(&rect, BoxMode::Window, zoom)
    });
    let debug = cfg!(debug_assertions);
    if debug {
        at_most("apply, in units", edit, edit_unit, EDIT_UNITS);
        at_most("apply, growth", edit_best, small_edit, GROWTH);
        at_most("apply with notes, in units", noted, noted_unit, NOTED_UNITS);
        at_most("apply with notes, growth", noted_best, small_noted, GROWTH);
        at_most("first notes, in units", first_set, first_unit, FIRST_UNITS);
        at_most("first notes, growth", first_set, small_first_notes, GROWTH);
    } else {
        assert!(edit < Duration::from_millis(40), "{edit:?}");
        assert!(noted < Duration::from_millis(40), "{noted:?}");
        assert!(first_set < Duration::from_secs(2), "{first_set:?}");
    }
    assert!(same_notes < Duration::from_millis(if debug { 500 } else { 40 }));
    assert!(pick < Duration::from_millis(if debug { 50 } else { 2 }));
    assert!(boxed < Duration::from_millis(if debug { 100 } else { 5 }));
    assert!(build < Duration::from_secs(20));
    let limit = if debug { 2000 } else { 50 };
    assert!(part < Duration::from_millis(limit), "{part:?}");
}
