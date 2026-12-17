//! The safety relay section: one chain per plant area. Two dual-channel emergency stops (field
//! devices) in series into a two-channel safety relay with monitored reset, two contactors in
//! redundancy from the relay's 13-14 and 23-24, their mirror contacts in the reset loop, and the
//! area control supply (`AREA<n>.24V`) switched through both contactors' normally open contacts.
//! An illustration of the wiring, not a safety validation.

use super::{Draft, Part, cat};

pub(super) fn safety_articles(s: &mut Draft) {
    // The PLC section declares the same lamp article; one entry is enough.
    if s.articles.iter().all(|a| a.id != "LAMP-22MM-RED-24V") {
        s.article(
            "LAMP-22MM-RED-24V",
            "Signal lamp 22 mm, red, 24 V DC",
            (30.0, 30.0, 60.0),
            0.5,
            &[("max_ambient_c", 60.0)],
        );
    }
}

pub(super) fn safety_area(s: &mut Draft, area: u8, title: &str) {
    let a = usize::from(area);
    let pot = format!("AREA{a}.24V");
    let page = s.page(&format!("Safety relay: {title}"));
    let page = page.as_str();
    let k = format!("K{a}");
    let kc1 = format!("K{}", 90 + 2 * a - 1);
    let kc2 = format!("K{}", 90 + 2 * a);
    let e1 = format!("S{}", 40 + 2 * a - 1);
    let e2 = format!("S{}", 40 + 2 * a);
    let rs = format!("S{}", 50 + a);
    let hl = format!("H{a}");
    let w = |s: &mut Draft, p1: String, p2: String| s.wire(page, &p1, &p2, 0.75, &[], None);

    let f24 = s.feed(page, "+24V", (40.0, 70.0), false);
    let f0 = s.feed_dir(page, "0V", (40.0, 140.0), false, true);
    let plant = s.plant.clone();
    let s1 = s.sym(
        page,
        "iec/safety/emergency_stop_2ch",
        (130.0, 30.0),
        format!("{plant}+FLD-{e1}"),
    );
    let s2 = s.sym(
        page,
        "iec/safety/emergency_stop_2ch",
        (190.0, 30.0),
        format!("{plant}+FLD-{e2}"),
    );
    let kr = s.sym(page, "iec/safety/relay", (40.0, 100.0), s.tag(&k));
    w(s, format!("{f24}:1"), format!("{kr}:A1"));
    w(s, format!("{kr}:A2"), format!("{f0}:1"));
    w(s, format!("{kr}:S11"), format!("{s1}:11"));
    w(s, format!("{s1}:12"), format!("{s2}:11"));
    w(s, format!("{s2}:12"), format!("{kr}:S12"));
    w(s, format!("{kr}:S21"), format!("{s1}:21"));
    w(s, format!("{s1}:22"), format!("{s2}:21"));
    w(s, format!("{s2}:22"), format!("{kr}:S22"));
    let fr = s.feed(page, "+24V", (260.0, 24.0), false);
    let n1 = s.sym(page, "iec/contacts/nc", (260.0, 40.0), s.tag(&kc1));
    let n2 = s.sym(page, "iec/contacts/nc", (260.0, 64.0), s.tag(&kc2));
    let rb = s.sym(
        page,
        "iec/operators/pushbutton_no",
        (260.0, 88.0),
        s.tag(&rs),
    );
    w(s, format!("{fr}:1"), format!("{n1}:11"));
    w(s, format!("{n1}:12"), format!("{n2}:11"));
    w(s, format!("{n2}:12"), format!("{rb}:13"));
    w(s, format!("{rb}:14"), format!("{kr}:S34"));
    let a13 = s.feed_dir(page, "+24V", (56.0, 140.0), false, true);
    let a23 = s.feed_dir(page, "+24V", (72.0, 140.0), false, true);
    let a41 = s.feed_dir(page, "+24V", (104.0, 140.0), false, true);
    w(s, format!("{a13}:1"), format!("{kr}:13"));
    w(s, format!("{a23}:1"), format!("{kr}:23"));
    w(s, format!("{a41}:1"), format!("{kr}:41"));
    let c1 = s.sym(page, "iec/coils/contactor", (120.0, 180.0), s.tag(&kc1));
    let c2 = s.sym(page, "iec/coils/contactor", (150.0, 180.0), s.tag(&kc2));
    let lamp = s.sym(page, "iec/signalling/lamp_red", (180.0, 180.0), s.tag(&hl));
    w(s, format!("{kr}:14"), format!("{c1}:A1"));
    w(s, format!("{kr}:24"), format!("{c2}:A1"));
    w(s, format!("{kr}:42"), format!("{lamp}:X1"));
    for (x, sym, pin) in [(120.0, &c1, "A2"), (150.0, &c2, "A2"), (180.0, &lamp, "X2")] {
        let z = s.feed_dir(page, "0V", (x, 204.0), false, true);
        w(s, format!("{sym}:{pin}"), format!("{z}:1"));
    }
    let fs = s.feed(page, "+24V", (260.0, 150.0), false);
    let p1 = s.sym(page, "iec/contacts/no", (260.0, 166.0), s.tag(&kc1));
    let p2 = s.sym(page, "iec/contacts/no", (260.0, 190.0), s.tag(&kc2));
    let out = s.supply(page, &pot, (260.0, 222.0), true);
    w(s, format!("{fs}:1"), format!("{p1}:23"));
    w(s, format!("{p1}:24"), format!("{p2}:23"));
    w(s, format!("{p2}:24"), format!("{out}:1"));

    s.device_with(
        s.tag(&k),
        format!("Safety relay {title}"),
        Part::Catalog(("Pilz", "777313")),
        &[("sim.cog", "safety-relay-2ch.cog.toml")],
    );
    for (tg, d) in [(&e1, "Emergency stop 1"), (&e2, "Emergency stop 2")] {
        s.device(
            format!("{plant}+FLD-{tg}"),
            format!("{d} {title}"),
            Part::Article("ESTOP-22MM-2NC".into()),
        );
    }
    s.device(
        s.tag(&rs),
        format!("Reset {title}"),
        Part::Catalog(cat("start").expect("start button part")),
    );
    for (tg, d) in [(&kc1, "Safety contactor A"), (&kc2, "Safety contactor B")] {
        s.device(
            s.tag(tg),
            format!("{d} {title}"),
            Part::Catalog(cat("k_4kw").expect("contactor part")),
        );
    }
    s.device(
        s.tag(&hl),
        format!("Safety circuit open {title}"),
        Part::Article("LAMP-22MM-RED-24V".into()),
    );
}
