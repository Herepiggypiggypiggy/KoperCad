//! Planning sizes for motor feeders of any standard IEC motor rating.
//!
//! The starter catalogue holds maker rows for a few sizes only (2.2 and 4 kW direct-on-line, 2.2
//! and 7.5 kW on a drive). Every other standard size is drawn with generic planning articles whose
//! rating follows from the motor size by the rules below. Nothing here is read from a maker data
//! sheet: currents are typical four-pole IE3 values at 400 V, breakers and contactors take the
//! next standard rating above the current, and cables the next conductor size from a planning
//! table with a margin over the motor current. The cable table is a planning value and is NOT
//! read from the installation standard (no copy of it is held), so it is never shown as a rule:
//! the articles say "planning value, to be checked", listed as generic parts in the parts list,
//! and every one is to be replaced with the chosen product.
//!
//! A feeder kind names these articles with a key that starts with [`ART`]; the rest of the key is
//! the article id.

use super::{Draft, FeederKind, LineupError, Starter};
use std::sync::OnceLock;

/// Prefix of a [`FeederKind`] key that names a planning article instead of a catalogue row.
pub const ART: &str = "art:";

/// Standard motor ratings (kW) the planning model can size, smallest first.
pub const STANDARD_KW: &[f64] = &[
    0.37, 0.55, 0.75, 1.1, 1.5, 2.2, 3.0, 4.0, 5.5, 7.5, 11.0, 15.0, 18.5, 22.0, 30.0, 37.0,
];

/// Typical full-load current of a four-pole IE3 motor at 400 V, A (planning value).
const FLC_A: &[f64] = &[
    1.0, 1.4, 1.9, 2.6, 3.4, 4.8, 6.4, 8.4, 11.4, 15.2, 21.5, 28.5, 35.0, 41.0, 55.0, 67.0,
];

/// Upper setting of the motor protection breaker range, A.
const MPCB_A: &[f64] = &[1.6, 2.5, 4.0, 6.3, 10.0, 16.0, 25.0, 32.0, 40.0, 63.0, 80.0];

/// Contactor AC-3 rating, A.
const CONTACTOR_A: &[f64] = &[9.0, 12.0, 16.0, 25.0, 32.0, 40.0, 50.0, 65.0, 80.0];

/// `(mm2, planning carrying capacity in A)` of three loaded copper conductors in a duct. Planning
/// values, not read from the installation standard; to be checked.
const CABLES: &[(f64, f64)] = &[
    (1.5, 15.5),
    (2.5, 21.0),
    (4.0, 28.0),
    (6.0, 36.0),
    (10.0, 50.0),
    (16.0, 68.0),
    (25.0, 89.0),
];

/// The smallest conductor that carries the rated current of a breaker by the table of the design
/// check, mm2; `None` above 35 mm2.
pub(super) fn conductor_mm2(breaker_a: f64) -> Option<f64> {
    [1.5, 2.5, 4.0, 6.0, 10.0, 16.0, 25.0, 35.0]
        .into_iter()
        .find(|mm2| novo_checks::ampacity(*mm2).is_some_and(|a| a >= breaker_a))
}

struct Article {
    id: String,
    description: String,
    size: (f64, f64, f64),
    loss_w: f64,
    props: Vec<(&'static str, f64)>,
}

struct Size {
    kw: f64,
    flc_a: f64,
    mm2: f64,
    mpcb: Article,
    contactor: Article,
    motor: Article,
    drive: Article,
    cable: Article,
    cable_screened: Article,
    /// Seven cores (six motor terminals and PE) for a star-delta feeder.
    cable_sd: Article,
    soft: Article,
    keys: [&'static str; 8],
}

fn leak(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

fn num(v: f64) -> String {
    format!("{v}")
}

fn build(i: usize) -> Size {
    let kw = STANDARD_KW[i];
    let flc = FLC_A[i];
    let mpcb_a = *MPCB_A.iter().find(|a| **a >= flc).unwrap_or(&80.0);
    let contactor_a = *CONTACTOR_A.iter().find(|a| **a >= flc).unwrap_or(&80.0);
    // The thinner of the two rules is not enough: the section must also carry the rating of the
    // protection breaker by the table of the design check (a motor protection breaker rated up to
    // 80 A on 25 mm2 was flagged by the lineup's own check).
    let by_load = CABLES
        .iter()
        .find(|(_, cap)| *cap >= 1.25 * flc)
        .map_or(25.0, |(m, _)| *m);
    let mm2 = conductor_mm2(mpcb_a).map_or(by_load, |m| m.max(by_load));
    let mpcb_size = if mpcb_a <= 32.0 {
        (45.0, 97.0, 97.0)
    } else {
        (55.0, 106.0, 115.0)
    };
    let contactor_size = if contactor_a <= 25.0 {
        (45.0, 85.0, 93.0)
    } else if contactor_a <= 40.0 {
        (55.0, 100.0, 102.0)
    } else {
        (70.0, 125.0, 130.0)
    };
    let motor_size = if kw <= 2.2 {
        (170.0, 160.0, 300.0)
    } else if kw <= 7.5 {
        (210.0, 190.0, 360.0)
    } else if kw <= 15.0 {
        (260.0, 220.0, 420.0)
    } else {
        (340.0, 300.0, 600.0)
    };
    let drive_size = if kw <= 2.2 {
        (90.0, 200.0, 170.0)
    } else if kw <= 7.5 {
        (150.0, 290.0, 200.0)
    } else if kw <= 15.0 {
        (190.0, 340.0, 220.0)
    } else {
        (250.0, 420.0, 260.0)
    };
    let id = num(kw);
    let mpcb = Article {
        id: format!("MPCB-{}A", num(mpcb_a)),
        description: format!(
            "Motor protection circuit breaker, up to {} A (planning value, to be checked)",
            num(mpcb_a)
        ),
        size: mpcb_size,
        loss_w: (0.45 * mpcb_a).max(3.0),
        props: vec![("poles", 3.0), ("rated_current_a", mpcb_a)],
    };
    let contactor = Article {
        id: format!("CONT-3P-{}A-24VDC", num(contactor_a)),
        description: format!(
            "Contactor 3 pole, AC-3 {} A at 400 V, coil 24 V DC (planning value, to be checked)",
            num(contactor_a)
        ),
        size: contactor_size,
        loss_w: 0.22 * contactor_a,
        props: vec![("ac3_current_a", contactor_a), ("poles", 3.0)],
    };
    let motor = Article {
        id: format!("MOTOR-{id}KW-4P-IE3"),
        description: format!(
            "Three phase induction motor {} kW, 4 pole, IE3, 400 V (planning value, to be checked)",
            num(kw)
        ),
        size: motor_size,
        loss_w: 0.0,
        props: vec![("rated_current_a", flc), ("rated_power_kw", kw)],
    };
    let drive = Article {
        id: format!("VFD-{id}KW-400V"),
        description: format!(
            "Frequency drive {} kW, 400 V, built-in EMC filter (planning value, to be checked)",
            num(kw)
        ),
        size: drive_size,
        loss_w: 35.0 * kw,
        props: vec![("rated_power_kw", kw)],
    };
    let cable = Article {
        id: format!("CABLE-4G{}", num(mm2)),
        description: format!(
            "Motor cable 4G{} mm\u{b2} (planning value, to be checked)",
            num(mm2)
        ),
        size: (0.0, 0.0, 0.0),
        loss_w: 0.0,
        props: vec![],
    };
    let cable_screened = Article {
        id: format!("CABLE-4G{}-SCREENED", num(mm2)),
        description: format!(
            "Motor cable 4G{} mm\u{b2} plus screen, for frequency drives (planning value, to be checked)",
            num(mm2)
        ),
        size: (0.0, 0.0, 0.0),
        loss_w: 0.0,
        props: vec![],
    };
    let soft = Article {
        id: format!("SOFT-{id}KW-400V"),
        description: format!(
            "Soft starter {} kW, 400 V, voltage ramp with bypass (planning value, to be checked)",
            num(kw)
        ),
        size: drive_size,
        loss_w: 2.0 * kw,
        props: vec![("rated_power_kw", kw)],
    };
    let cable_sd = Article {
        id: format!("CABLE-7G{}", num(mm2)),
        description: format!(
            "Motor cable 7G{} mm\u{b2} for a star-delta feeder, six cores and PE (planning value, to be checked)",
            num(mm2)
        ),
        size: (0.0, 0.0, 0.0),
        loss_w: 0.0,
        props: vec![],
    };
    let keys = [
        leak(format!("{ART}{}", mpcb.id)),
        leak(format!("{ART}{}", contactor.id)),
        leak(format!("{ART}{}", motor.id)),
        leak(format!("{ART}{}", drive.id)),
        leak(format!("{ART}{}", cable.id)),
        leak(format!("{ART}{}", cable_screened.id)),
        leak(format!("{ART}{}", cable_sd.id)),
        leak(format!("{ART}{}", soft.id)),
    ];
    Size {
        kw,
        flc_a: flc,
        mm2,
        mpcb,
        contactor,
        motor,
        drive,
        cable,
        cable_screened,
        cable_sd,
        soft,
        keys,
    }
}

fn table() -> &'static [Size] {
    static T: OnceLock<Vec<Size>> = OnceLock::new();
    T.get_or_init(|| (0..STANDARD_KW.len()).map(build).collect())
}

fn find(kw: f64) -> Option<&'static Size> {
    table().iter().find(|s| (s.kw - kw).abs() < 1e-9)
}

/// The sizes in words, for refusals: `0.37, 0.55, ... 37`.
pub fn sizes_text() -> String {
    STANDARD_KW
        .iter()
        .map(|k| num(*k))
        .collect::<Vec<_>>()
        .join(", ")
}

/// A planning feeder of the standard motor rating `kw` (direct-on-line, star-delta or on a
/// drive); `None` when `kw` is not a standard rating.
pub fn kind(starter: Starter, kw: f64) -> Option<FeederKind> {
    let s = find(kw)?;
    match starter {
        Starter::Dol => Some(FeederKind {
            starter,
            mpcb: s.keys[0],
            contactor: s.keys[1],
            motor: s.keys[2],
            cable: s.keys[4],
            drive: None,
            motor_mm2: s.mm2,
        }),
        Starter::Drive => Some(FeederKind {
            starter,
            mpcb: s.keys[0],
            contactor: s.keys[1],
            motor: s.keys[2],
            cable: s.keys[5],
            drive: Some(s.keys[3]),
            motor_mm2: s.mm2,
        }),
        Starter::Reversing => Some(FeederKind {
            starter,
            mpcb: s.keys[0],
            contactor: s.keys[1],
            motor: s.keys[2],
            cable: s.keys[4],
            drive: None,
            motor_mm2: s.mm2,
        }),
        Starter::Soft => Some(FeederKind {
            starter,
            mpcb: s.keys[0],
            contactor: s.keys[1],
            motor: s.keys[2],
            cable: s.keys[4],
            drive: Some(s.keys[7]),
            motor_mm2: s.mm2,
        }),
        Starter::StarDelta => Some(FeederKind {
            starter,
            mpcb: s.keys[0],
            contactor: s.keys[1],
            motor: s.keys[2],
            cable: s.keys[6],
            drive: None,
            motor_mm2: s.mm2,
        }),
    }
}

/// The article id behind a planning key, `None` for a catalogue key.
pub(super) fn article_id(key: &str) -> Option<&str> {
    key.strip_prefix(ART)
}

fn known(key: &str) -> bool {
    table().iter().any(|s| s.keys.contains(&key))
}

/// A planning key this module knows (checked when the lineup is checked).
pub(super) fn check_key(key: &str, what: &str, group: &str) -> Result<(), LineupError> {
    if known(key) {
        Ok(())
    } else {
        Err(LineupError(format!(
            "unknown planning {what} {key} in {group}"
        )))
    }
}

/// Adds the article rows of every planning key of `kinds` once.
pub(super) fn register(s: &mut Draft, kinds: &[&FeederKind]) {
    let mut seen: Vec<&str> = Vec::new();
    for k in kinds {
        for key in [
            Some(k.mpcb),
            Some(k.contactor),
            Some(k.motor),
            k.drive,
            Some(k.cable),
        ]
        .into_iter()
        .flatten()
        {
            if seen.contains(&key) {
                continue;
            }
            seen.push(key);
            let Some(size) = table().iter().find(|t| t.keys.contains(&key)) else {
                continue;
            };
            let a = [
                &size.mpcb,
                &size.contactor,
                &size.motor,
                &size.drive,
                &size.cable,
                &size.cable_screened,
                &size.cable_sd,
                &size.soft,
            ][size.keys.iter().position(|k| *k == key).unwrap_or(0)];
            if s.articles.iter().any(|x| x.id == a.id) {
                continue;
            }
            let mut props = vec![("max_ambient_c", 60.0)];
            props.extend(a.props.iter().copied());
            if a.size == (0.0, 0.0, 0.0) {
                props.clear();
            }
            s.article(&a.id, &a.description, a.size, a.loss_w, &props);
        }
    }
}

/// Full-load current of the motor with this planning article, A.
pub(super) fn current_of_motor(article: &str) -> Option<f64> {
    table()
        .iter()
        .find(|s| s.motor.id == article)
        .map(|s| s.flc_a)
}

/// Full-load current of a standard size, A (planning value).
pub fn full_load_a(kw: f64) -> Option<f64> {
    find(kw).map(|s| s.flc_a)
}
