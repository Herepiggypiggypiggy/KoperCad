//! The numbers of the sweep and of a steady run are pinned to the last digit.
//!
//! The speed work on the sweep (the cache, the fine baseline on its own thread, the matrix
//! product) must not move a result. The fingerprint is a hash of the full debug text of every
//! reading the sweep reports (floating point numbers print with every digit), recorded on the
//! code before that work. If a change moves a number on purpose, run the test, read the new text
//! from the failure message and update the constants.

mod common;

use common::*;
use novo_thermal::sweep::{self, Control, Settings};
use novo_thermal::*;

fn hot_cabinet() -> Scenario {
    let mut vfd = device(1, 300.0, 700.0, 120.0, 200.0, 165.0);
    vfd.height_mm = Some(150.0);
    vfd.rated_max_ambient_c = Some(40.0);
    let mut above = device(2, 300.0, 450.0, 100.0, 100.0, 25.0);
    above.rated_max_ambient_c = Some(45.0);
    let mut plc = device(3, 500.0, 500.0, 120.0, 150.0, 20.0);
    plc.rated_max_ambient_c = Some(55.0);
    let mut sc = scenario(vec![vfd, above, plc]);
    sc.ambient_c = 35.0;
    sc
}

fn fnv(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn sweep_text() -> String {
    let s = sweep::sweep_with(&hot_cabinet(), &Settings::quick(), &Control::default()).unwrap();
    let mut out = format!("before {:?}\n", s.before);
    for o in &s.best {
        out += &format!(
            "{} {:?} {:?} gain {:?} clear {}\n",
            o.rank, o.candidate, o.reading, o.gain_k, o.clear
        );
    }
    out
}

fn steady_text() -> String {
    let r = simulate_steady_with(
        &hot_cabinet(),
        Options {
            bands: false,
            advice: false,
        },
    )
    .unwrap();
    r.devices
        .iter()
        .map(|d| {
            format!(
                "{} {:?} {:?} {:?}\n",
                d.id, d.surface_c, d.air_c, d.margin_k
            )
        })
        .collect()
}

const SWEEP_FINGERPRINT: u64 = 9_743_561_242_197_363_536;
const STEADY_FINGERPRINT: u64 = 13_587_590_794_568_804_307;

#[test]
fn the_quick_sweep_gives_the_recorded_numbers() {
    let text = sweep_text();
    assert_eq!(fnv(&text), SWEEP_FINGERPRINT, "now:\n{text}");
}

#[test]
fn a_steady_run_gives_the_recorded_numbers() {
    let text = steady_text();
    assert_eq!(fnv(&text), STEADY_FINGERPRINT, "now:\n{text}");
}
