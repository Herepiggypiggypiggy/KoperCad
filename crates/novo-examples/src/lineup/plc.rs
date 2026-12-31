//! The PLC and I/O section: CPU, two digital input cards (running feedback from the line
//! contactors of the drive feeders, field switches), a digital output card and an analog input
//! card, each channel drawn to its device.

use super::{Card, Draft, Part};

pub(super) fn plc_articles(s: &mut Draft) {
    s.article(
        "PLC-CPU-24VDC",
        "PLC CPU 24 V DC, Ethernet, serial fieldbus",
        (45.0, 100.0, 75.0),
        6.0,
        &[("max_ambient_c", 60.0)],
    );
    s.article(
        "MCB-1P-C2-DC",
        "Miniature circuit breaker 1 pole, C 2 A, 24 V DC",
        (18.0, 90.0, 70.0),
        1.0,
        &[
            ("max_ambient_c", 60.0),
            ("poles", 1.0),
            ("rated_current_a", 2.0),
        ],
    );
    for (id, desc) in [
        ("FLOAT-NC-10M", "Float switch, 1 NC, 10 m cable"),
        ("PS-NC-6BAR", "Pressure switch 0.5 to 6 bar, 1 NC"),
        ("FLOW-SWITCH-NC", "Flow switch, 1 NC"),
        (
            "TRANSMITTER-420MA",
            "Process transmitter 4 to 20 mA, 2 wire, 24 V DC",
        ),
        ("VALVE-SOLENOID-24V", "Solenoid valve coil 24 V DC, 3 W"),
        ("LAMP-22MM-RED-24V", "Signal lamp 22 mm, red, 24 V DC"),
    ] {
        let loss = if id.contains("LAMP") || id.contains("VALVE") {
            0.5
        } else {
            0.0
        };
        s.article(
            id,
            desc,
            (30.0, 30.0, 60.0),
            loss,
            &[("max_ambient_c", 60.0)],
        );
    }
}

/// `feedback` lists the contactor tags whose auxiliary contacts the first card reads.
pub(super) fn plc_section(s: &mut Draft, feedback: &[String]) {
    for pot in ["+24V.PLC", "+24V.IN", "+24V.OUT"] {
        s.potential(pot, "dc_positive");
    }
    for pot in ["BUS.A", "BUS.B", "BUS.SH", "ETH1", "ETH2"] {
        s.potential(pot, "signal");
    }
    // the 24 V branches
    let page = s.page("24 V branches for the PLC");
    for (i, (pot, desc)) in [
        ("+24V.PLC", "CPU"),
        ("+24V.IN", "inputs"),
        ("+24V.OUT", "outputs"),
    ]
    .iter()
    .enumerate()
    {
        let x = 40.0 + 24.0 * i as f64;
        let f = s.feed(&page, "+24V", (x, 24.0), false);
        let q = s.sym(
            &page,
            "iec/protection/mcb_1p",
            (x, 52.0),
            s.tag(&format!("Q10{}", i + 1)),
        );
        let o = s.feed_dir(&page, pot, (x, 92.0), false, true);
        s.wire(&page, &format!("{f}:1"), &format!("{q}:1"), 1.5, &[], None);
        s.wire(&page, &format!("{q}:2"), &format!("{o}:1"), 1.5, &[], None);
        s.device(
            s.tag(&format!("Q10{}", i + 1)),
            format!("24 V branch: {desc}"),
            Part::Article("MCB-1P-C2-DC".into()),
        );
    }
    // CPU and card supplies
    let page = s.page("PLC and cards");
    let x2 = s.strip(2);
    let f1 = s.feed(&page, "+24V.PLC", (40.0, 24.0), false);
    let f2 = s.feed(&page, "0V", (48.0, 24.0), false);
    let f3 = s.feed(&page, "PE", (56.0, 24.0), true);
    let cpu = s.sym(&page, "iec/plc/cpu", (40.0, 60.0), s.tag("A1"));
    s.wire(
        &page,
        &format!("{f1}:1"),
        &format!("{cpu}:L+"),
        1.5,
        &[],
        None,
    );
    s.wire(
        &page,
        &format!("{f2}:1"),
        &format!("{cpu}:M"),
        1.5,
        &[],
        None,
    );
    s.wire(
        &page,
        &format!("{f3}:1"),
        &format!("{cpu}:PE"),
        1.5,
        &[],
        None,
    );
    for (i, (pin, name, pot)) in [
        ("A", "A", "BUS.A"),
        ("B", "B", "BUS.B"),
        ("SH", "SH", "BUS.SH"),
    ]
    .iter()
    .enumerate()
    {
        let fi = i as f64;
        let t = s.term(&page, &x2, name, (40.0 + 8.0 * fi, 112.0), false);
        let d = s.feed_dir(&page, pot, (40.0 + 8.0 * fi, 140.0), false, true);
        s.wire(
            &page,
            &format!("{cpu}:{pin}"),
            &format!("{t}:1"),
            0.75,
            &[],
            None,
        );
        s.wire(&page, &format!("{t}:2"), &format!("{d}:1"), 0.75, &[], None);
    }
    let e1 = s.feed(&page, "ETH1", (96.0, 64.0), false);
    let e2 = s.feed_dir(&page, "ETH2", (96.0, 80.0), false, true);
    s.wire(
        &page,
        &format!("{cpu}:P1"),
        &format!("{e1}:1"),
        0.75,
        &[],
        None,
    );
    s.wire(
        &page,
        &format!("{cpu}:P2"),
        &format!("{e2}:1"),
        0.75,
        &[],
        None,
    );
    let cards: [(
        &str,
        &str,
        &'static str,
        &'static str,
        &'static str,
        f64,
        &str,
    ); 4] = [
        (
            "A2",
            "Digital input card 1: pump running",
            "DI16",
            "PLC-DI16-24VDC",
            "Digital input card, 16 channels, 24 V DC",
            2.0,
            "+24V.IN",
        ),
        (
            "A3",
            "Digital input card 2: field switches",
            "DI8",
            "PLC-DI8-24VDC",
            "Digital input card, 8 channels, 24 V DC",
            1.5,
            "+24V.IN",
        ),
        (
            "A4",
            "Digital output card",
            "DQ8",
            "PLC-DQ8-24VDC",
            "Digital output card, 8 channels, 24 V DC, 0.5 A",
            3.0,
            "+24V.OUT",
        ),
        (
            "A5",
            "Analog input card",
            "AI4",
            "PLC-AI4-420MA",
            "Analog input card, 4 channels, 4 to 20 mA",
            2.0,
            "+24V.IN",
        ),
    ];
    for (i, (tg, desc, ch, order, pdesc, loss, pot)) in cards.iter().enumerate() {
        let x = 150.0 + 40.0 * i as f64;
        let a = s.feed(&page, pot, (x, 24.0), false);
        let b = s.feed(&page, "0V", (x + 8.0, 24.0), false);
        let ps = s.sym(&page, "iec/plc/power_supply", (x, 56.0), s.tag(tg));
        s.wire(
            &page,
            &format!("{a}:1"),
            &format!("{ps}:L+"),
            1.0,
            &[],
            None,
        );
        s.wire(&page, &format!("{b}:1"), &format!("{ps}:M"), 1.0, &[], None);
        let tag = s.tag(tg);
        s.cards.push(Card {
            tag,
            station: String::new(),
            description: (*desc).to_owned(),
            channels: ch,
            maker: String::new(),
            order: order.to_string(),
            part_description: pdesc.to_string(),
            loss_w: *loss,
            slot: i + 1,
            start: [None; 2],
        });
    }
    s.device(
        s.tag("A1"),
        "PLC CPU".into(),
        Part::Article("PLC-CPU-24VDC".into()),
    );

    // A2: pump running feedback, an auxiliary contact of the line contactor of each feeder
    let a2 = s.tag("A2");
    let n_fb = feedback.len();
    for pg in (0..n_fb).step_by(8) {
        let page = s.page(&format!("Digital inputs: pump running {}", pg / 8 + 1));
        for (j, ktag) in feedback[pg..(pg + 8).min(n_fb)].iter().enumerate() {
            let x = 40.0 + 36.0 * j as f64;
            let f = s.feed(&page, "+24V.IN", (x, 24.0), false);
            let k = s.sym(&page, "iec/contacts/no", (x, 44.0), ktag.clone());
            let ch = s.channel(
                &page,
                &a2,
                &format!("DI {}", pg + j),
                "iec/plc/digital_input",
                (x, 76.0),
            );
            s.wire(
                &page,
                &format!("{f}:1"),
                &format!("{k}:33"),
                0.75,
                &[],
                None,
            );
            s.wire(
                &page,
                &format!("{k}:34"),
                &format!("{ch}:1"),
                0.75,
                &[],
                None,
            );
        }
    }
    // A3: field switches on terminals
    let x1 = s.strip(1);
    let a3 = s.tag("A3");
    let page = s.page("Digital inputs: field switches");
    let kinds = [
        "float_nc",
        "float_nc",
        "float_nc",
        "pressure_nc",
        "pressure_nc",
        "flow_nc",
        "flow_nc",
        "float_nc",
    ];
    let names = [
        "Raw water tank low",
        "Process tank low",
        "Process tank high",
        "Header pressure low",
        "Blower air pressure",
        "Raw water flow",
        "Process flow",
        "Sump high",
    ];
    for (j, kind) in kinds.iter().enumerate() {
        let x = 40.0 + 36.0 * j as f64;
        let tg = s.tag(&format!("B{}", j + 1));
        let f = s.feed(&page, "+24V.IN", (x, 24.0), false);
        let t1 = s.term(&page, &x1, &format!("B{}.1", j + 1), (x, 44.0), false);
        let b = s.sym(&page, &format!("iec/sensors/{kind}"), (x, 72.0), tg.clone());
        let t2 = s.term(&page, &x1, &format!("B{}.2", j + 1), (x, 108.0), false);
        let ch = s.channel(
            &page,
            &a3,
            &format!("DI {j}"),
            "iec/plc/digital_input",
            (x, 132.0),
        );
        s.wire(
            &page,
            &format!("{f}:1"),
            &format!("{t1}:1"),
            0.75,
            &[],
            None,
        );
        s.wire(
            &page,
            &format!("{t1}:2"),
            &format!("{b}:21"),
            0.75,
            &[],
            None,
        );
        s.wire(
            &page,
            &format!("{b}:22"),
            &format!("{t2}:1"),
            0.75,
            &[],
            None,
        );
        s.wire(
            &page,
            &format!("{t2}:2"),
            &format!("{ch}:1"),
            0.75,
            &[],
            None,
        );
        let art = match *kind {
            "float_nc" => "FLOAT-NC-10M",
            "pressure_nc" => "PS-NC-6BAR",
            _ => "FLOW-SWITCH-NC",
        };
        s.device(tg, names[j].to_owned(), Part::Article(art.into()));
    }
    // A4: valves and lamps
    let a4 = s.tag("A4");
    let page = s.page("Digital outputs");
    let mut outs: Vec<(&str, char, &str, &str, &str, String)> = (1..=4)
        .map(|i| {
            (
                "iec/coils/solenoid_valve",
                'Y',
                "A1",
                "A2",
                "VALVE-SOLENOID-24V",
                format!("Dosing valve {i}"),
            )
        })
        .collect();
    for d in [
        "Raw water alarm",
        "Process alarm",
        "Blower alarm",
        "Common fault",
    ] {
        outs.push((
            "iec/signalling/lamp_red",
            'H',
            "X1",
            "X2",
            "LAMP-22MM-RED-24V",
            d.to_owned(),
        ));
    }
    let (mut ny, mut nh) = (0, 0);
    for (j, (sym, letter, p1, p2, art, desc)) in outs.iter().enumerate() {
        let x = 40.0 + 36.0 * j as f64;
        let count = if *letter == 'Y' {
            ny += 1;
            ny
        } else {
            nh += 1;
            nh
        };
        let tg = s.tag(&format!("{letter}{count}"));
        let ch = s.channel(
            &page,
            &a4,
            &format!("DQ {j}"),
            "iec/plc/digital_output",
            (x, 40.0),
        );
        let c = s.sym(&page, sym, (x, 64.0), tg.clone());
        let z = s.feed_dir(&page, "0V", (x, 100.0), false, true);
        s.wire(
            &page,
            &format!("{c}:{p1}"),
            &format!("{ch}:1"),
            0.75,
            &[],
            None,
        );
        s.wire(
            &page,
            &format!("{c}:{p2}"),
            &format!("{z}:1"),
            0.75,
            &[],
            None,
        );
        s.device(tg, desc.clone(), Part::Article((*art).into()));
    }
    // A5: four transmitters
    let a5 = s.tag("A5");
    let page = s.page("Analog inputs");
    let tnames = [
        "Raw water level",
        "Process tank level",
        "Header pressure",
        "Blower air flow",
    ];
    for (j, tname) in tnames.iter().enumerate() {
        let x = 60.0 + 80.0 * j as f64;
        let tg = s.tag(&format!("B{}", 9 + j));
        let f = s.feed(&page, "+24V.IN", (x, 24.0), false);
        let tp = s.term(&page, &x1, &format!("B{}+", 9 + j), (x, 44.0), false);
        let tr = s.sym(&page, "iec/sensors/transmitter", (x, 76.0), tg.clone());
        let tm = s.term(
            &page,
            &x1,
            &format!("B{}-", 9 + j),
            (x + 24.0, 100.0),
            false,
        );
        let ch = s.channel(
            &page,
            &a5,
            &format!("AI {j}"),
            "iec/plc/analog_input",
            (x + 24.0, 124.0),
        );
        s.wire(
            &page,
            &format!("{f}:1"),
            &format!("{tp}:1"),
            0.75,
            &[],
            None,
        );
        s.wire(
            &page,
            &format!("{tp}:2"),
            &format!("{tr}:+"),
            0.75,
            &[],
            None,
        );
        s.wire(
            &page,
            &format!("{tr}:-"),
            &format!("{tm}:1"),
            0.75,
            &[(x + 8.0, 68.0), (x + 24.0, 68.0)],
            None,
        );
        s.wire(
            &page,
            &format!("{tm}:2"),
            &format!("{ch}:1"),
            0.75,
            &[],
            None,
        );
        s.device(
            tg,
            (*tname).to_owned(),
            Part::Article("TRANSMITTER-420MA".into()),
        );
    }
}
