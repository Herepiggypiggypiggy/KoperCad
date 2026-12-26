//! The star-delta feeder: mains, star and delta contactors, a changeover timer and a motor with
//! six terminals. Tags per feeder `n`: `Q{n}` protection, `K{n}` mains, `K{n}1` star, `K{n}2`
//! delta, `K{n}3` changeover timer.

use super::{Draft, LineupError, Part, cat};

/// Breaker, three contactors, six motor terminals and PE, 6-terminal motor. Returns the cable
/// tag, its cores and its shield cores.
pub(super) fn power(
    s: &mut Draft,
    page: &str,
    x0: f64,
    n: usize,
    strip: &str,
    mm2: f64,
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
    let km = s.sym(
        page,
        "iec/contactors/main_3p",
        (x0, 84.0),
        s.tag(&format!("K{n}")),
    );
    let ks = s.sym(
        page,
        "iec/contactors/main_3p",
        (x0 + 60.0, 84.0),
        s.tag(&format!("K{n}1")),
    );
    let kd = s.sym(
        page,
        "iec/contactors/main_3p",
        (x0 + 120.0, 84.0),
        s.tag(&format!("K{n}2")),
    );
    let t_in: Vec<String> = ["U1", "V1", "W1"]
        .iter()
        .enumerate()
        .map(|(i, c)| {
            s.term(
                page,
                strip,
                &format!("{n}{c}"),
                (x0 + 8.0 * i as f64, 116.0),
                false,
            )
        })
        .collect();
    let t_pe = s.term(page, strip, &format!("{n}PE"), (x0 + 24.0, 116.0), true);
    // the winding ends in the order W2, U2, V2 (as in the example MCC)
    let t_out: Vec<String> = ["W2", "U2", "V2"]
        .iter()
        .enumerate()
        .map(|(i, c)| {
            s.term(
                page,
                strip,
                &format!("{n}{c}"),
                (x0 + 60.0 + 8.0 * i as f64, 124.0),
                false,
            )
        })
        .collect();
    let m = s.sym(
        page,
        "iec/motors/motor_3ph_6t",
        (x0, 160.0),
        format!("{}+FLD-M{n}", s.plant),
    );
    let jb: Vec<String> = (0..3)
        .map(|i| s.junction(page, (x0 + 8.0 * i as f64, 70.0 + 4.0 * i as f64)))
        .collect();
    let jstar: Vec<String> = (0..3)
        .map(|i| s.junction(page, (x0 + 60.0 + 8.0 * i as f64, 108.0 + 4.0 * i as f64)))
        .collect();
    let jdel: Vec<String> = (0..3)
        .map(|i| s.junction(page, (x0 + 120.0 + 8.0 * i as f64, 76.0)))
        .collect();
    for (i, pin) in ["1", "3", "5"].iter().enumerate() {
        s.wire(
            page,
            &format!("{}:1", l[i]),
            &format!("{q}:{pin}"),
            mm2,
            &[],
            None,
        );
    }
    for i in 0..3 {
        let (a, b) = (2 * i + 2, 2 * i + 1);
        let fi = i as f64;
        s.wire(page, &format!("{q}:{a}"), &jb[i], mm2, &[], None);
        s.wire(page, &jb[i], &format!("{km}:{b}"), mm2, &[], None);
        s.wire(
            page,
            &jb[i],
            &format!("{ks}:{b}"),
            mm2,
            &[(x0 + 60.0 + 8.0 * fi, 70.0 + 4.0 * fi)],
            None,
        );
        s.wire(
            page,
            &format!("{km}:{a}"),
            &format!("{}:1", t_in[i]),
            mm2,
            &[],
            None,
        );
        s.wire(page, &format!("{ks}:{a}"), &jstar[i], mm2, &[], None);
        s.wire(page, &jstar[i], &format!("{}:1", t_out[i]), mm2, &[], None);
        s.wire(
            page,
            &format!("{kd}:{a}"),
            &jstar[i],
            mm2,
            &[(x0 + 120.0 + 8.0 * fi, 108.0 + 4.0 * fi)],
            None,
        );
        s.wire(page, &format!("{kd}:{b}"), &jdel[i], mm2, &[], None);
    }
    s.wire(page, &jdel[0], &jdel[1], mm2, &[], None);
    s.wire(page, &jdel[1], &jdel[2], mm2, &[], None);
    s.wire(
        page,
        &format!("{fpe}:1"),
        &format!("{t_pe}:1"),
        mm2,
        &[],
        None,
    );
    let cable = format!("{}-W{n}", s.plant);
    for (i, pin) in ["U1", "V1", "W1"].iter().enumerate() {
        s.wire(
            page,
            &format!("{}:2", t_in[i]),
            &format!("{m}:{pin}"),
            mm2,
            &[],
            Some(&cable),
        );
    }
    for (i, pin) in ["W2", "U2", "V2"].iter().enumerate() {
        let fi = i as f64;
        let xv = [16.0, 0.0, 8.0][i];
        s.wire(
            page,
            &format!("{}:2", t_out[i]),
            &format!("{m}:{pin}"),
            mm2,
            &[
                (x0 + 60.0 + 8.0 * fi, 200.0 + 4.0 * fi),
                (x0 + xv, 200.0 + 4.0 * fi),
            ],
            Some(&cable),
        );
    }
    s.wire(
        page,
        &format!("{t_pe}:2"),
        &format!("{m}:PE"),
        mm2,
        &[],
        Some(&cable),
    );
    (
        cable,
        vec!["U1", "V1", "W1", "W2", "U2", "V2", "GNYE"],
        vec![],
    )
}

/// Stop, start, seal-in and emergency stop of the mains contactor, plus the changeover: an
/// on-delay timer and the star and delta contactor coils with their mutual interlocks.
pub(super) fn control(s: &mut Draft, page: &str, x0: f64, n: usize, zone: &str, pot: &str) {
    super::control_column(s, page, x0, n, true, zone, ("11", "12"), pot);

    let coil_return = |s: &mut Draft, x: f64, ycoil: f64, coil: &str| {
        let f0 = s.feed_dir(page, "0V", (x, ycoil + 20.0), false, true);
        s.wire(
            page,
            &format!("{coil}:A2"),
            &format!("{f0}:1"),
            0.75,
            &[],
            None,
        );
    };
    let w = |s: &mut Draft, a: String, b: String| s.wire(page, &a, &b, 0.75, &[], None);

    let xt = x0 + 156.0; // timer
    let f = s.supply(page, pot, (xt, 24.0), false);
    let kc = s.sym(page, "iec/contacts/no", (xt, 40.0), s.tag(&format!("K{n}")));
    let tm = s.sym(
        page,
        "iec/coils/timer_on_delay",
        (xt, 64.0),
        s.tag(&format!("K{n}3")),
    );
    w(s, format!("{f}:1"), format!("{kc}:33"));
    w(s, format!("{kc}:34"), format!("{tm}:A1"));
    coil_return(s, xt, 64.0, &tm);

    let xs = x0 + 204.0; // star contactor, drops after the delay, locked against delta
    let f = s.supply(page, pot, (xs, 24.0), false);
    let kc = s.sym(page, "iec/contacts/no", (xs, 40.0), s.tag(&format!("K{n}")));
    let td = s.sym(
        page,
        "iec/contacts/nc_delay_on",
        (xs, 64.0),
        s.tag(&format!("K{n}3")),
    );
    let lk = s.sym(
        page,
        "iec/contacts/nc",
        (xs, 88.0),
        s.tag(&format!("K{n}2")),
    );
    let cs = s.sym(
        page,
        "iec/coils/contactor",
        (xs, 112.0),
        s.tag(&format!("K{n}1")),
    );
    w(s, format!("{f}:1"), format!("{kc}:43"));
    w(s, format!("{kc}:44"), format!("{td}:15"));
    w(s, format!("{td}:16"), format!("{lk}:11"));
    w(s, format!("{lk}:12"), format!("{cs}:A1"));
    coil_return(s, xs, 112.0, &cs);

    let xd = x0 + 252.0; // delta contactor, pulls in after the delay, locked against star
    let f = s.supply(page, pot, (xd, 24.0), false);
    let kc = s.sym(page, "iec/contacts/no", (xd, 40.0), s.tag(&format!("K{n}")));
    let td = s.sym(
        page,
        "iec/contacts/no_delay_on",
        (xd, 64.0),
        s.tag(&format!("K{n}3")),
    );
    let lk = s.sym(
        page,
        "iec/contacts/nc",
        (xd, 88.0),
        s.tag(&format!("K{n}1")),
    );
    let cd = s.sym(
        page,
        "iec/coils/contactor",
        (xd, 112.0),
        s.tag(&format!("K{n}2")),
    );
    w(s, format!("{f}:1"), format!("{kc}:53"));
    w(s, format!("{kc}:54"), format!("{td}:17"));
    w(s, format!("{td}:18"), format!("{lk}:11"));
    w(s, format!("{lk}:12"), format!("{cd}:A1"));
    coil_return(s, xd, 112.0, &cd);
}

/// The article behind a kind's key: the sized planning article when the key names one, else the
/// fixed 11 kW planning article.
fn article_of(key: &str, fixed: &str) -> String {
    super::sizing::article_id(key).map_or_else(|| fixed.to_owned(), str::to_owned)
}

pub(super) fn devices(
    s: &mut Draft,
    n: usize,
    name: &str,
    kind: &super::FeederKind,
) -> Result<(), LineupError> {
    s.device(
        s.tag(&format!("Q{n}")),
        format!("{name} motor protection"),
        Part::Article(article_of(kind.mpcb, "MPCB-20-25A")),
    );
    for (suffix, what) in [
        ("", "mains contactor"),
        ("1", "star contactor"),
        ("2", "delta contactor"),
    ] {
        s.device(
            s.tag(&format!("K{n}{suffix}")),
            format!("{name} {what}"),
            Part::Article(article_of(kind.contactor, "CONT-3P-25A-24VDC")),
        );
    }
    s.device(
        s.tag(&format!("K{n}3")),
        format!("{name} changeover timer"),
        Part::Article("TIMER-ON-24VDC".into()),
    );
    s.device(
        format!("{}+FLD-M{n}", s.plant),
        name.to_owned(),
        Part::Article(article_of(kind.motor, "MOTOR-11KW-4P-IE3")),
    );
    s.device(
        s.tag(&format!("K{n}8")),
        format!("{name} start release relay"),
        Part::Article("RELAY-4CO-24VDC".into()),
    );
    for (t, d, key) in [
        (format!("S{n}1"), "stop", "stop"),
        (format!("S{n}2"), "start", "start"),
        (format!("H{n}"), "running", "lamp"),
    ] {
        s.device(s.tag(&t), format!("{name} {d}"), Part::Catalog(cat(key)?));
    }
    Ok(())
}
