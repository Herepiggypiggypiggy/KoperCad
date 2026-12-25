//! The numbers of the sweep and of a steady run are pinned to a relative 1e-6.
//!
//! The speed work on the sweep (the cache, the fine baseline on its own thread, the matrix
//! product) must not move a result. The fingerprint is a hash of the debug text of every reading
//! the sweep reports, split into its layout (a hash) and its numbers (compared with a relative
//! tolerance, because a CPU or an operating system may differ in the last bits), recorded on
//! the code before that work. If a change moves a number on purpose, run the test, read the new text
//! from the failure message and update the constants.

use crate::common;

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

/// Splits `text` into its skeleton (every number replaced by `#`) and the numbers in order.
fn split(text: &str) -> (String, Vec<f64>) {
    let chars: Vec<char> = text.chars().collect();
    let (mut skeleton, mut numbers) = (String::new(), Vec::new());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let starts = c.is_ascii_digit()
            || (c == '-' && chars.get(i + 1).is_some_and(|d| d.is_ascii_digit()));
        if !starts {
            skeleton.push(c);
            i += 1;
            continue;
        }
        let mut j = i + 1;
        while j < chars.len() && (chars[j].is_ascii_digit() || chars[j] == '.') {
            j += 1;
        }
        if j < chars.len() && (chars[j] == 'e' || chars[j] == 'E') {
            let mut k = j + 1;
            if k < chars.len() && (chars[k] == '-' || chars[k] == '+') {
                k += 1;
            }
            if k < chars.len() && chars[k].is_ascii_digit() {
                while k < chars.len() && chars[k].is_ascii_digit() {
                    k += 1;
                }
                j = k;
            }
        }
        let token: String = chars[i..j].iter().collect();
        numbers.push(token.parse::<f64>().expect("a number"));
        skeleton.push('#');
        i = j;
    }
    (skeleton, numbers)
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

/// Relative tolerance of a number against the recorded one. The recorded numbers come from the
/// code before the speed work; a CPU or an operating system may differ in the last bits.
const TOLERANCE: f64 = 1e-6;

const SWEEP_SKELETON: u64 = 2_815_669_855_756_272_117;
const SWEEP_NUMBERS: &[f64] = &[
    -22.428439666043495,
    2.0,
    71.84276826892656,
    50.226345480788304,
    -22.428439666043495,
    -11.943257699176648,
    2.2282817185645953,
    163.68614213552598,
    106.31894898363696,
    82.6173309106816,
    1.0,
    398.0,
    1056.0,
    200.0,
    200.0,
    3.0,
    600.0,
    190.0,
    300.0,
    100.0,
    3.0,
    2.359021406807699,
    0.0,
    38.23443972030684,
    36.55139278445308,
    2.359021406807699,
    7.609918912977697,
    18.078068280112333,
    114.1685573760425,
    68.25085306276925,
    55.73504366833418,
    24.787461072851194,
    2.0,
    398.0,
    1106.0,
    300.0,
    100.0,
    3.0,
    140.0,
    200.0,
    200.0,
    3.0,
    600.0,
    2.2960613627290556,
    0.0,
    38.279159026388584,
    36.548719926709516,
    2.2960613627290556,
    7.595104060773302,
    18.058773152990767,
    114.22753088037535,
    68.26821688962188,
    55.75268648689611,
    24.72450102877255,
    3.0,
    398.0,
    1096.0,
    120.0,
    120.0,
    3.0,
    250.0,
    100.0,
    120.0,
    120.0,
    3.0,
    250.0,
    2.1080685566660833,
    0.0,
    38.484637247401935,
    36.75779060521854,
    2.1080685566660833,
    7.368508403737955,
    17.82328842015864,
    130.7039372602035,
    77.75272429117261,
    61.21053912331009,
    24.53650822270958,
    4.0,
    398.0,
    1106.0,
    300.0,
    100.0,
    3.0,
    398.0,
    300.0,
    100.0,
    3.0,
    -14.7104565730247,
    2.0,
    64.33818883260646,
    43.49938096368089,
    -14.7104565730247,
    -5.046605378279303,
    8.730086653848126,
    157.62273895718343,
    100.48211382044464,
    76.92896300982082,
    7.717983093018795,
];
const STEADY_SKELETON: u64 = 8_480_291_545_893_965_292;
const STEADY_NUMBERS: &[f64] = &[
    1.0,
    164.21854424777553,
    63.05763223440811,
    -23.05763223440811,
    2.0,
    106.50509569750325,
    56.97837025438825,
    -11.978370254388253,
    3.0,
    82.67017076741735,
    52.828254021614775,
    2.171745978385225,
];

fn check(what: &str, text: &str, skeleton: u64, numbers: &[f64]) {
    let (sk, now) = split(text);
    let listing = format!("{now:?}");
    assert_eq!(
        fnv(&sk),
        skeleton,
        "{what}: the layout of the result changed, now:\n{text}"
    );
    assert_eq!(
        now.len(),
        numbers.len(),
        "{what}: the count of numbers changed, now: {listing}"
    );
    for (i, (a, b)) in now.iter().zip(numbers).enumerate() {
        assert!(
            (a - b).abs() <= TOLERANCE * b.abs().max(1.0),
            "{what}: number {i} is {a:?}, recorded {b:?}; all now: {listing}"
        );
    }
}

#[test]
fn the_quick_sweep_gives_the_recorded_numbers() {
    check("sweep", &sweep_text(), SWEEP_SKELETON, SWEEP_NUMBERS);
}

#[test]
fn a_steady_run_gives_the_recorded_numbers() {
    check("steady", &steady_text(), STEADY_SKELETON, STEADY_NUMBERS);
}
