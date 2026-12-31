//! How long a frame takes with the EMC view on, on the biggest examples.
use std::time::Instant;

use crate::actions::Action;
use crate::app::gate1_tests::Drive;
use crate::app::workspace::Workspace;
use novo_view3d::emc::EmcLayers;

fn all_on() -> EmcLayers {
    EmcLayers {
        classes: true,
        halos: true,
        sources: true,
        spots: true,
        risk: true,
        loops: true,
        bonding: true,
        shields: true,
    }
}

fn median_ms(d: &mut Drive, n: usize) -> f64 {
    let mut t: Vec<f64> = (0..n)
        .map(|_| {
            let s = Instant::now();
            d.frame();
            s.elapsed().as_secs_f64() * 1e3
        })
        .collect();
    t.sort_by(f64::total_cmp);
    t[n / 2]
}

#[test]
#[ignore = "profiling"]
fn profile_emc_frames() {
    for (name, action) in [
        ("hall", Action::OpenHallExample),
        ("site", Action::OpenSiteExample),
        ("filling", Action::OpenFillingExample),
    ] {
        for ws in [Workspace::Cabinet, Workspace::View3d] {
            let dir = tempfile::tempdir().unwrap();
            let mut d = Drive::new(&dir.path().join("untitled"));
            let ctx = d.ctx.clone();
            d.app.run(&ctx, action);
            d.frame();
            d.app.switch_workspace(ws);
            for _ in 0..3 {
                d.frame();
            }
            let off = median_ms(&mut d, 5);
            let layer_sets: [(&str, EmcLayers); 3] = [
                (
                    "default3",
                    EmcLayers {
                        halos: false,
                        spots: false,
                        risk: true,
                        ..EmcLayers::default()
                    },
                ),
                ("all", all_on()),
                (
                    "spots",
                    EmcLayers {
                        classes: false,
                        halos: false,
                        sources: false,
                        spots: true,
                        ..EmcLayers::default()
                    },
                ),
            ];
            for (lname, layers) in layer_sets {
                if ws == Workspace::Cabinet {
                    d.app.cabinet.emc.layers = layers;
                    d.app.cabinet.emc.on = true;
                } else {
                    d.app.view3d.emc.layers = layers;
                    d.app.view3d.emc.on = true;
                }
                let s = Instant::now();
                d.frame();
                let first = s.elapsed().as_secs_f64() * 1e3;
                d.frame();
                let steady = median_ms(&mut d, 7);
                eprintln!(
                    "PERF {name} {ws:?} {lname}: off {off:.1} ms, first {first:.1} ms, steady {steady:.1} ms"
                );
            }
        }
    }
}

#[test]
#[ignore = "profiling"]
fn profile_emc_parts() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenHallExample);
    d.frame();
    d.app.switch_workspace(Workspace::Cabinet);
    d.frame();
    d.app.cabinet.emc.layers = EmcLayers {
        halos: false,
        spots: false,
        risk: false,
        sources: false,
        classes: false,
        ..EmcLayers::default()
    };
    d.app.cabinet.emc.on = true;
    let s = Instant::now();
    d.frame();
    eprintln!(
        "PERF picture first frame {:.0} ms",
        s.elapsed().as_secs_f64() * 1e3
    );
    let pic = d.app.cabinet.emc.picture().unwrap().clone();
    eprintln!(
        "PERF counts: runs {} nodes {} hotspots {} loops {} bonds {} shields {} segs {} plate {:?} field {}",
        pic.runs.len(),
        pic.nodes.len(),
        pic.hotspots.len(),
        pic.loops.len(),
        pic.bonds.len(),
        pic.shields.len(),
        pic.runs.iter().map(|r| r.path.len()).sum::<usize>(),
        pic.plate,
        pic.field.is_some()
    );
    let s = Instant::now();
    let f = novo_view3d::emc::field::exposure(&pic);
    eprintln!(
        "PERF exposure {:.0} ms ({}x{})",
        s.elapsed().as_secs_f64() * 1e3,
        f.nx,
        f.ny
    );
    for (n, l) in [
        (
            "none",
            EmcLayers {
                classes: false,
                halos: false,
                sources: false,
                spots: false,
                risk: false,
                loops: false,
                bonding: false,
                shields: false,
            },
        ),
        (
            "classes",
            EmcLayers {
                classes: true,
                ..EmcLayers {
                    classes: false,
                    halos: false,
                    sources: false,
                    spots: false,
                    risk: false,
                    loops: false,
                    bonding: false,
                    shields: false,
                }
            },
        ),
        (
            "halos",
            EmcLayers {
                halos: true,
                ..EmcLayers {
                    classes: false,
                    halos: false,
                    sources: false,
                    spots: false,
                    risk: false,
                    loops: false,
                    bonding: false,
                    shields: false,
                }
            },
        ),
        (
            "sources",
            EmcLayers {
                sources: true,
                ..EmcLayers {
                    classes: false,
                    halos: false,
                    sources: false,
                    spots: false,
                    risk: false,
                    loops: false,
                    bonding: false,
                    shields: false,
                }
            },
        ),
        (
            "spots",
            EmcLayers {
                spots: true,
                ..EmcLayers {
                    classes: false,
                    halos: false,
                    sources: false,
                    spots: false,
                    risk: false,
                    loops: false,
                    bonding: false,
                    shields: false,
                }
            },
        ),
        (
            "risk",
            EmcLayers {
                risk: true,
                ..EmcLayers {
                    classes: false,
                    halos: false,
                    sources: false,
                    spots: false,
                    risk: false,
                    loops: false,
                    bonding: false,
                    shields: false,
                }
            },
        ),
        (
            "loops",
            EmcLayers {
                loops: true,
                ..EmcLayers {
                    classes: false,
                    halos: false,
                    sources: false,
                    spots: false,
                    risk: false,
                    loops: false,
                    bonding: false,
                    shields: false,
                }
            },
        ),
        (
            "bonding",
            EmcLayers {
                bonding: true,
                ..EmcLayers {
                    classes: false,
                    halos: false,
                    sources: false,
                    spots: false,
                    risk: false,
                    loops: false,
                    bonding: false,
                    shields: false,
                }
            },
        ),
        (
            "shields",
            EmcLayers {
                shields: true,
                ..EmcLayers {
                    classes: false,
                    halos: false,
                    sources: false,
                    spots: false,
                    risk: false,
                    loops: false,
                    bonding: false,
                    shields: false,
                }
            },
        ),
    ] {
        d.app.cabinet.emc.layers = l;
        d.frame();
        let ms = median_ms(&mut d, 3);
        eprintln!("PERF plate layer {n}: {ms:.0} ms/frame");
    }
}

/// Seconds the reference loop takes on a quiet development machine (debug build).
const REFERENCE_LOOP_SECS: f64 = 0.25;

/// The most the bound is relaxed on a slow machine.
const MAX_SLOWNESS: f64 = 4.0;

/// A fixed single-thread workload, timed: how fast this machine runs right now.
fn reference_loop_secs() -> f64 {
    let start = Instant::now();
    let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
    for _ in 0..40_000_000u64 {
        x = std::hint::black_box(
            x.wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407),
        );
    }
    std::hint::black_box(x);
    start.elapsed().as_secs_f64()
}

/// The production hall MCC has thousands of findings and hundreds of wires.
/// With every layer on, a frame once took ten seconds (a badge per finding,
/// laid out and compared with every other, each frame) and the first picture
/// fifteen (the field rules rebuilt their tables for every wire). The bounds
/// are loose enough for a slow CI machine and far below those.
#[test]
fn the_hall_stays_usable_with_every_emc_layer_on() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenHallExample);
    d.frame();
    d.app.switch_workspace(Workspace::Cabinet);
    d.frame();
    // The hall is four enclosures; the first holds only the incomer. The big case is the section
    // with the fans and blowers.
    d.app.cabinet.location = novo_core::DeviceTag::parse("+CAB3").ok();
    d.frame();
    d.app.cabinet.emc.layers = all_on();
    d.app.cabinet.emc.on = true;
    // The first picture is one measurement that cannot be repeated, and a shared CI runner
    // slows it several times over when other tests run at the same moment (8.7 to 10.3 s seen
    // against 1.7 s on a quiet machine). A fixed reference loop timed just before and just
    // after says how slow the machine is right now; the bound applies to the time divided by
    // that, so the same code is held to the same bound on a quiet and on a busy machine.
    let before = reference_loop_secs();
    let first = Instant::now();
    d.frame();
    let first = first.elapsed().as_secs_f64();
    // Capped, so a slow runner cannot hide a real regression behind an unlimited allowance.
    let slowness =
        (before.max(reference_loop_secs()) / REFERENCE_LOOP_SECS).clamp(1.0, MAX_SLOWNESS);
    let first_normalised = first / slowness;
    eprintln!(
        "PERF first picture {first:.2} s, reference loop {before:.3} s, machine {slowness:.1}x slower than the reference"
    );
    let pic = d.app.cabinet.emc.picture().expect("a picture").clone();
    // The hall's wires are sized for one verdict: thinner branches and wider trunks give a few
    // hundred hot spots, still the largest case there is.
    assert!(
        pic.hotspots.len() > 400,
        "the hall is the big case: {} hot spots",
        pic.hotspots.len()
    );
    d.frame();
    let steady = median_ms(&mut d, 5);
    assert!(
        first_normalised < 8.0,
        "first picture took {first:.1} s on a machine {slowness:.1}x slower than the reference \
         ({first_normalised:.1} s normalised)"
    );
    assert!(
        steady < 1000.0,
        "a frame took {steady:.0} ms with every layer on"
    );
    // The panel lists them all, but lays out only the rows in view.
    assert_eq!(d.app.cabinet.emc.ranked().len(), pic.hotspots.len());
}

#[test]
fn the_emc_view_opens_with_noise_glow_classes_and_the_exposure_map() {
    let l = EmcLayers::default();
    assert!(l.classes && l.sources && l.risk);
    assert!(!l.halos && !l.spots && !l.loops && !l.bonding && !l.shields);
    assert_eq!(l.count(), 3);
}

#[test]
fn badges_are_capped_and_the_picked_one_is_kept() {
    use crate::app::emc::view::{MAX_BADGES, worst_in_view};
    let mut spots: Vec<(u32, f32)> = (0..5000).map(|i| (i, (i % 97) as f32 / 100.0)).collect();
    let total = worst_in_view(&mut spots, |s| s.1, |s| s.0 == 3);
    assert_eq!(total, 5000);
    assert_eq!(spots.len(), MAX_BADGES);
    assert!(spots.iter().any(|s| s.0 == 3), "the picked one stays");
    let floor = spots
        .iter()
        .filter(|s| s.0 != 3)
        .map(|s| s.1)
        .fold(1.0, f32::min);
    assert!(floor >= 0.9, "the rest are the worst ones: {floor}");
}
