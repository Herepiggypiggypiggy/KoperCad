//! What the branch dots cost a frame: pages whose wires share pins (fan-outs of 8 wires from
//! 400 pins, and one pin with 60 wires). The scene build and the update after moving a hub both
//! look at the neighbours of every wire they re-lay. Run with
//! `cargo test --release -p novo-canvas --test branch_cost -- --nocapture`.

use novo_canvas::model::{PageScene, PlaceholderArt};
use novo_core::{DeviceTag, Document, Endpoint, Pin, Placement, Point, SymbolRole};
use std::time::Instant;

fn ms(label: &str, runs: u32, mut f: impl FnMut()) -> f64 {
    let start = Instant::now();
    for _ in 0..runs {
        f();
    }
    let per = start.elapsed().as_secs_f64() * 1000.0 / f64::from(runs);
    eprintln!("{label}: {per:.3} ms");
    per
}

#[test]
fn fan_outs_stay_cheap() {
    let mut doc = Document::default();
    let ((page, hub, big), _) = doc
        .transact("fans", |tx| {
            let page = tx.add_page("1")?;
            let strip = tx.add_terminal_strip(DeviceTag::parse("-X1")?)?;
            let mut hub = None;
            let mut big = None;
            for i in 0..400usize {
                let (x, y) = ((i % 20) as f64 * 120.0, (i / 20) as f64 * 120.0);
                let t = tx.add_terminal(strip, i.to_string())?;
                let sym = tx.place_symbol(
                    page,
                    "iec/terminal",
                    Placement::at(Point::new(x, y)),
                    vec![Pin::new("1", 0.0, -2.5), Pin::new("2", 0.0, 2.5)],
                    SymbolRole::Terminal { terminals: vec![t] },
                )?;
                hub.get_or_insert(sym);
                let n = if i == 399 { 60 } else { 8 };
                if i == 399 {
                    big = Some(sym);
                }
                for k in 0..n {
                    let dx = (k as f64 - n as f64 / 2.0) * 3.0;
                    let w = tx.connect(
                        Endpoint::pin(sym, 1),
                        Endpoint::Free {
                            at: Point::new(x + dx, y + 60.0),
                        },
                    )?;
                    tx.update::<novo_core::Wire>(w, |w| {
                        w.route = vec![Point::new(x, y + 20.0), Point::new(x + dx, y + 20.0)];
                    })?;
                }
            }
            Ok((page, hub.unwrap(), big.unwrap()))
        })
        .unwrap();
    ms("build page scene (3,740 wires)", 3, || {
        std::hint::black_box(PageScene::new(doc.project(), page, &PlaceholderArt));
    });
    let mut ps = PageScene::new(doc.project(), page, &PlaceholderArt);
    for (label, sym) in [("hub of 8 wires", hub), ("hub of 60 wires", big)] {
        let mut worst = 0.0f64;
        let mut total = 0.0f64;
        for k in 1..=20 {
            let (_, changes) = doc
                .transact("move", |tx| {
                    tx.move_symbol(sym, Placement::at(Point::new(f64::from(k), 0.0)))
                })
                .unwrap();
            let start = Instant::now();
            ps.apply(doc.project(), &changes, &PlaceholderArt);
            let t = start.elapsed().as_secs_f64() * 1000.0;
            worst = worst.max(t);
            total += t;
        }
        eprintln!(
            "move {label}: mean {:.3} ms, worst {worst:.3} ms",
            total / 20.0
        );
    }
}
