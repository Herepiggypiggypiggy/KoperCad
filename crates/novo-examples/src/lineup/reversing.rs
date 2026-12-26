//! The reversing feeder: a forward and a reverse contactor behind one motor protection breaker,
//! two phases swapped for the reverse direction, and a control column per direction with the two
//! contactors locked against each other. Tags per feeder `n`: `Q{n}` protection, `K{n}` forward,
//! `K{n}1` reverse, `S{n}1` stop, `S{n}2` forward start, `S{n}3` reverse start, `H{n}` and `H{n}1`
//! the running lamps. Like the star-delta feeder it takes a power page and a control page of its own.

use super::{Draft, FeederKind, LineupError, Part, cat, sizing};

/// Breaker, two contactors, terminals and motor. Returns the cable tag, its cores and its shield
/// cores.
#[allow(clippy::needless_range_loop)] // `i` picks the pin, junction and terminal of one phase
pub(super) fn power(
    s: &mut Draft,
    page: &str,
    x0: f64,
    n: usize,
    strip: &str,
    mm2_in: f64,
    mm2_motor: f64,
) -> (String, Vec<&'static str>, Vec<&'static str>) {
    let l: Vec<String> = ["L1", "L2", "L3"]
        .iter()
        .enumerate()
        .map(|(i, p)| s.feed(page, p, (x0 + 8.0 * i as f64, 24.0), false))
        .collect();
    let fpe = s.feed(page, "PE", (x0 + 24.0, 24.0), true);
    let q = s.sym(
        page,
        "iec/protection/motor_protection_breaker",
        (x0, 48.0),
        s.tag(&format!("Q{n}")),
    );
    let kf = s.sym(
        page,
        "iec/contactors/main_3p",
        (x0, 84.0),
        s.tag(&format!("K{n}")),
    );
    let kr = s.sym(
        page,
        "iec/contactors/main_3p",
        (x0 + 60.0, 84.0),
        s.tag(&format!("K{n}1")),
    );
    for (i, pin) in ["1", "3", "5"].iter().enumerate() {
        s.wire(
            page,
            &format!("{}:1", l[i]),
            &format!("{q}:{pin}"),
            mm2_in,
            &[],
            None,
        );
    }
    let jb: Vec<String> = (0..3)
        .map(|i| s.junction(page, (x0 + 8.0 * i as f64, 70.0 + 4.0 * i as f64)))
        .collect();
    for i in 0..3 {
        let fi = i as f64;
        s.wire(
            page,
            &format!("{q}:{}", 2 * i + 2),
            &jb[i],
            mm2_in,
            &[],
            None,
        );
        s.wire(
            page,
            &jb[i],
            &format!("{kf}:{}", 2 * i + 1),
            mm2_in,
            &[],
            None,
        );
        // The reverse contactor takes L1 and L3 the other way round; L2 stays.
        let j = 2 - i;
        s.wire(
            page,
            &jb[i],
            &format!("{kr}:{}", 2 * j + 1),
            mm2_in,
            &[(x0 + 60.0 + 8.0 * j as f64, 70.0 + 4.0 * fi)],
            None,
        );
    }
    let ty = 124.0;
    let mut t: Vec<String> = "UVW"
        .chars()
        .enumerate()
        .map(|(i, c)| {
            s.term(
                page,
                strip,
                &format!("{n}{c}"),
                (x0 + 8.0 * i as f64, ty),
                false,
            )
        })
        .collect();
    t.push(s.term(page, strip, &format!("{n}PE"), (x0 + 24.0, ty), true));
    for i in 0..3 {
        let fi = i as f64;
        s.wire(
            page,
            &format!("{kf}:{}", 2 * i + 2),
            &format!("{}:1", t[i]),
            mm2_in,
            &[],
            None,
        );
        s.wire(
            page,
            &format!("{kr}:{}", 2 * i + 2),
            &format!("{}:1", t[i]),
            mm2_in,
            &[(x0 + 60.0 + 8.0 * fi, 112.0 + 2.0 * fi)],
            None,
        );
    }
    s.wire(
        page,
        &format!("{fpe}:1"),
        &format!("{}:1", t[3]),
        mm2_in,
        &[],
        None,
    );
    let cable = format!("{}-W{n}", s.plant);
    let m = s.sym(
        page,
        "iec/motors/motor_3ph",
        (x0, 160.0),
        format!("{}+FLD-M{n}", s.plant),
    );
    for (i, pin) in ["U1", "V1", "W1", "PE"].iter().enumerate() {
        s.wire(
            page,
            &format!("{}:2", t[i]),
            &format!("{m}:{pin}"),
            mm2_motor,
            &[],
            Some(&cable),
        );
    }
    (cable, vec!["BK", "BN", "GY", "GNYE"], vec![])
}

/// Emergency stop, stop and breaker contact, the start release relay `K<n>8` and a start with
/// seal-in per direction, each coil behind the normally closed contact of the other contactor, and
/// a running lamp per direction. The release relay comes in through the stop chain and the break
/// halves of both Start buttons (one make and one break contact each) and then holds itself; both
/// directions start only through its make contacts, so a Start held or stuck while the emergency
/// stop is reset, the breaker is switched back on or the supply returns starts nothing.
pub(super) fn control(s: &mut Draft, page: &str, x0: f64, n: usize, zone: &str, pot: &str) {
    // The contacts of a device are numbered in the order they are drawn: the first normally open
    // one is 13-14, the second 23-24, a normally closed one 11-12, 21-22 and so on.
    let mut drawn: std::collections::BTreeMap<String, usize> = Default::default();
    let mut pins = |tag: &str, nc: bool| -> (String, String) {
        let c = drawn.entry(tag.to_owned()).or_default();
        *c += 1;
        let d = if nc { 1 } else { 3 };
        (format!("{c}{d}"), format!("{c}{}", d + 1))
    };
    let w = |s: &mut Draft, a: String, b: String, via: &[(f64, f64)]| {
        s.wire(page, &a, &b, 0.75, via, None)
    };
    let rel = format!("K{n}8");
    let f24 = s.supply(page, pot, (x0, 24.0), false);
    let s0 = s.sym(
        page,
        "iec/operators/emergency_stop",
        (x0, 40.0),
        s.tag(zone),
    );
    let stop = s.sym(
        page,
        "iec/operators/pushbutton_nc",
        (x0, 64.0),
        s.tag(&format!("S{n}1")),
    );
    let qp = pins(&format!("Q{n}"), true);
    let qa = s.sym(page, "iec/contacts/nc", (x0, 88.0), s.tag(&format!("Q{n}")));
    let j1 = s.junction(page, (x0, 112.0));
    w(s, format!("{f24}:1"), format!("{s0}:11"), &[]);
    w(s, format!("{s0}:12"), format!("{stop}:11"), &[]);
    w(s, format!("{stop}:12"), format!("{qa}:{}", qp.0), &[]);
    w(s, format!("{qa}:{}", qp.1), j1.clone(), &[]);

    // The release relay: both Start buttons' break halves in series, its own contact across them.
    let _ = (
        pins(&format!("S{n}2"), false),
        pins(&format!("S{n}3"), false),
    );
    let n2 = ("11".to_owned(), "12".to_owned());
    let n3 = n2.clone();
    let nc2 = s.sym(
        page,
        "iec/contacts/nc",
        (x0, 120.0),
        s.tag(&format!("S{n}2")),
    );
    let nc3 = s.sym(
        page,
        "iec/contacts/nc",
        (x0, 144.0),
        s.tag(&format!("S{n}3")),
    );
    let rh = pins(&rel, false);
    let rhold = s.sym(page, "iec/contacts/no", (x0 + 16.0, 132.0), s.tag(&rel));
    let j2 = s.junction(page, (x0, 168.0));
    let rcoil = s.sym(page, "iec/coils/relay", (x0, 184.0), s.tag(&rel));
    let rf0 = s.feed_dir(page, "0V", (x0, 204.0), false, true);
    w(s, j1.clone(), format!("{nc2}:{}", n2.0), &[]);
    w(s, j1, format!("{rhold}:{}", rh.0), &[(x0 + 16.0, 112.0)]);
    w(s, format!("{nc2}:{}", n2.1), format!("{nc3}:{}", n3.0), &[]);
    w(s, format!("{nc3}:{}", n3.1), j2.clone(), &[]);
    w(
        s,
        format!("{rhold}:{}", rh.1),
        j2.clone(),
        &[(x0 + 16.0, 168.0)],
    );
    w(s, j2, format!("{rcoil}:A1"), &[]);
    w(s, format!("{rcoil}:A2"), format!("{rf0}:1"), &[]);

    // One run rung per direction: the release relay's make contact, then Start or the contactor's
    // own contact, then the other direction's break contact, to the coil.
    for (col, (suffix, start, other)) in [("", "2", "1"), ("1", "3", "")].iter().enumerate() {
        let x = x0 + 44.0 + 72.0 * col as f64;
        let f24b = s.supply(page, pot, (x, 24.0), false);
        let rp = pins(&rel, false);
        let rrun = s.sym(page, "iec/contacts/no", (x, 40.0), s.tag(&rel));
        let j3 = s.junction(page, (x, 64.0));
        let st = s.sym(
            page,
            "iec/operators/pushbutton_no",
            (x, 72.0),
            s.tag(&format!("S{n}{start}")),
        );
        let hp = pins(&format!("K{n}{suffix}"), false);
        let hold = s.sym(
            page,
            "iec/contacts/no",
            (x + 16.0, 72.0),
            s.tag(&format!("K{n}{suffix}")),
        );
        let j4 = s.junction(page, (x, 96.0));
        let lp = pins(&format!("K{n}{other}"), true);
        let lock = s.sym(
            page,
            "iec/contacts/nc",
            (x, 104.0),
            s.tag(&format!("K{n}{other}")),
        );
        let coil = s.sym(
            page,
            "iec/coils/contactor",
            (x, 128.0),
            s.tag(&format!("K{n}{suffix}")),
        );
        let f0 = s.feed_dir(page, "0V", (x, 148.0), false, true);
        w(s, format!("{f24b}:1"), format!("{rrun}:{}", rp.0), &[]);
        w(s, format!("{rrun}:{}", rp.1), j3.clone(), &[]);
        w(s, j3.clone(), format!("{st}:13"), &[]);
        w(s, j3, format!("{hold}:{}", hp.0), &[(x + 16.0, 64.0)]);
        w(s, format!("{st}:14"), j4.clone(), &[]);
        w(
            s,
            format!("{hold}:{}", hp.1),
            j4.clone(),
            &[(x + 16.0, 96.0)],
        );
        w(s, j4, format!("{lock}:{}", lp.0), &[]);
        w(s, format!("{lock}:{}", lp.1), format!("{coil}:A1"), &[]);
        w(s, format!("{coil}:A2"), format!("{f0}:1"), &[]);
        // The running lamp of this direction.
        let xl = x0 + 190.0 + 40.0 * col as f64;
        let l24 = s.feed(page, "+24V", (xl, 24.0), false);
        let kp = pins(&format!("K{n}{suffix}"), false);
        let lk = s.sym(
            page,
            "iec/contacts/no",
            (xl, 40.0),
            s.tag(&format!("K{n}{suffix}")),
        );
        let lamp = s.sym(
            page,
            "iec/signalling/lamp_green",
            (xl, 64.0),
            s.tag(&format!("H{n}{suffix}")),
        );
        let l0 = s.feed_dir(page, "0V", (xl, 84.0), false, true);
        w(s, format!("{l24}:1"), format!("{lk}:{}", kp.0), &[]);
        w(s, format!("{lk}:{}", kp.1), format!("{lamp}:X1"), &[]);
        w(s, format!("{lamp}:X2"), format!("{l0}:1"), &[]);
    }
}

pub(super) fn devices(
    s: &mut Draft,
    n: usize,
    name: &str,
    kind: &FeederKind,
) -> Result<(), LineupError> {
    let part = |key: &str| match sizing::article_id(key) {
        Some(id) => Ok(Part::Article(id.to_owned())),
        None => cat(key).map(Part::Catalog),
    };
    s.device(
        s.tag(&format!("Q{n}")),
        format!("{name} motor protection"),
        part(kind.mpcb)?,
    );
    for (suffix, what) in [("", "forward contactor"), ("1", "reverse contactor")] {
        s.device(
            s.tag(&format!("K{n}{suffix}")),
            format!("{name} {what}"),
            part(kind.contactor)?,
        );
    }
    s.device(
        format!("{}+FLD-M{n}", s.plant),
        name.to_owned(),
        part(kind.motor)?,
    );
    s.device(
        s.tag(&format!("K{n}8")),
        format!("{name} start release relay"),
        Part::Article("RELAY-4CO-24VDC".into()),
    );
    for (t, d, key) in [
        (format!("S{n}1"), "stop", "stop"),
        (format!("S{n}2"), "forward start", "start"),
        (format!("S{n}3"), "reverse start", "start"),
        (format!("H{n}"), "running forward", "lamp"),
        (format!("H{n}1"), "running reverse", "lamp"),
    ] {
        s.device(s.tag(&t), format!("{name} {d}"), Part::Catalog(cat(key)?));
    }
    Ok(())
}
