//! What the KOP-405 lessons (Optimisation and trade-offs) say about their sample projects, checked against what the engines
//! give: the Size enclosure panel's result for the hot cabinet at each hottest day, the cooling what-if's three fixes and the
//! motor stop function of the EMC example. The lesson text is the claim; these tests are the reviewer who reads it against the
//! code.

use novo_core::{Project, Structure, StructureId};
use novo_layout::sizing::{
    EnclosureCatalog, SizingDevice, SizingRequest, recommend, starter_sizes, thermal,
};

use crate::app::sizing::{SizingState, note_text, result_lines, said_above};

const COOLING: &str = include_str!("../../../../../assets/lessons/cooling-what-if/project.json");

fn open(json: &str) -> (Project, StructureId) {
    let project = Project::from_json(json).unwrap();
    let cab = project
        .structures()
        .find(|s: &&Structure| s.enclosure)
        .expect("the sample project has a cabinet")
        .id;
    (project, cab)
}

/// The panel's inputs after "Add starter sizes", with the hottest day typed in.
fn panel(ambient: f64) -> (Vec<SizingDevice>, EnclosureCatalog, SizingRequest) {
    let (project, cab) = open(COOLING);
    let devices = novo_layout::sizing_model::sizing_devices(&project, cab);
    let mut catalog = EnclosureCatalog::new();
    catalog.items = starter_sizes();
    let mut request = SizingState::new().request();
    request.ambient_max = ambient;
    (devices, catalog, request)
}

fn lines_at(ambient: f64) -> (String, String) {
    let (devices, catalog, request) = panel(ambient);
    let rec = recommend(&devices, &catalog, &request);
    let notes: Vec<String> = rec
        .notes
        .iter()
        .filter(|n| !said_above(n))
        .map(note_text)
        .collect();
    (result_lines(&rec, &request).join("\n"), notes.join("\n"))
}

/// kop405-cost-vs-heat: what the panel says about the smallest box, the box that cools alone and the fan, and what -T1 is of it.
#[test]
fn the_cost_lesson_quotes_the_size_panel() {
    let (devices, catalog, request) = panel(35.0);
    assert_eq!(devices.len(), 22, "22 devices on the plate");
    let (lines, notes) = lines_at(35.0);
    for quoted in [
        "Enclosure: Steel 1200 x 2000 x 500 (1200 x 2000 x 500 mm), plate 1150 x 1900 mm",
        "Loss: 180 W",
        "Inside at the highest ambient: 40 C",
        "Natural cooling is enough.",
        "Polyester 500 x 600 x 250 also holds the devices, but reaches 87 C inside, over the 40 C limit, without cooling.",
        "Needs about 163 W of cooling, or a fan of about 101 m3/h.",
    ] {
        assert!(lines.contains(quoted), "{quoted} not in:\n{lines}");
    }
    // The panel's lines say it, so the note is not repeated under them.
    assert_eq!(notes, "");
    let rec = recommend(&devices, &catalog, &request);
    let small = rec.enclosure.as_ref().unwrap();
    let big = rec.natural.as_ref().unwrap();
    assert_eq!((small.plate_width, small.plate_height), (450.0, 550.0));
    assert_eq!((big.plate_width, big.plate_height), (1150.0, 1900.0));
    let ratio = (big.plate_width * big.plate_height) / (small.plate_width * small.plate_height);
    assert!((ratio - 8.8).abs() < 0.1, "plate ratio {ratio}");
    // "-T1 alone loses 100 of the 180 W".
    let mut by_loss: Vec<f64> = devices.iter().map(|d| d.power_loss).collect();
    by_loss.sort_by(|a, b| b.total_cmp(a));
    assert_eq!(by_loss[0], 100.0);
    // "A part that wastes half as much takes 50 W off".
    let mut halved = devices.clone();
    let hottest = halved
        .iter_mut()
        .max_by(|a, b| a.power_loss.total_cmp(&b.power_loss))
        .unwrap();
    hottest.power_loss = 50.0;
    let rec = recommend(&halved, &catalog, &request);
    let lines = result_lines(&rec, &request).join("\n");
    for quoted in [
        "Loss: 130 W",
        "reaches 73 C inside",
        "or a fan of about 70 m3/h.",
    ] {
        assert!(lines.contains(quoted), "{quoted} not in:\n{lines}");
    }
    assert_eq!(
        rec.natural.unwrap().name,
        big.name,
        "the steel box stays the one that cools alone"
    );
}

/// kop405-margin-vs-availability: each degree of hotter day widens the box and the fan.
#[test]
fn the_margin_lesson_quotes_each_hotter_day() {
    let steps = [
        (35.0, "Enclosure: Steel 1200 x 2000 x 500 (", "101"),
        (
            36.0,
            "Enclosure: Steel line-up 2 x 800 x 2000 x 500 (",
            "129",
        ),
        (
            37.0,
            "Enclosure: Steel line-up 3 x 800 x 2000 x 500 (",
            "176",
        ),
        (
            38.0,
            "Enclosure: Steel line-up 6 x 800 x 2000 x 500 (",
            "269",
        ),
    ];
    for (ambient, named, fan) in steps {
        let (lines, _) = lines_at(ambient);
        assert!(lines.contains(named), "{ambient}: {lines}");
        assert!(
            lines.contains(&format!("or a fan of about {fan} m3/h.")),
            "{ambient}: {lines}"
        );
    }
    let (lines, _) = lines_at(39.0);
    assert!(
        lines.contains("No size in your list stays within 40 C inside at 39 C outside."),
        "{lines}"
    );
    assert!(lines.contains("or a fan of about 549 m3/h."), "{lines}");
    // "about 39.7 C inside, 0.3 K under the 40 C limit" and "about 40.7 C on a 36 C day".
    let (devices, catalog, request) = panel(35.0);
    let big = recommend(&devices, &catalog, &request).natural.unwrap();
    let t = thermal(&big, 180.5, &request);
    assert!(
        (t.inside_temperature - 39.7).abs() < 0.05,
        "{}",
        t.inside_temperature
    );
    assert!(t.natural_ok);
    let hotter = SizingRequest {
        ambient_max: 36.0,
        ..request
    };
    let t = thermal(&big, 180.5, &hotter);
    assert!(
        (t.inside_temperature - 40.7).abs() < 0.05,
        "{}",
        t.inside_temperature
    );
    assert!(!t.natural_ok);
    // Widths 1200, 1600, 2400, 4800 and fans 101, 129, 176, 269, 549: the growth the text names.
    let growth = |a: f64, b: f64| ((b / a - 1.0) * 100.0).round();
    assert_eq!(
        [
            growth(1200.0, 1600.0),
            growth(1600.0, 2400.0),
            growth(2400.0, 4800.0)
        ],
        [33.0, 50.0, 100.0]
    );
    assert_eq!(
        [
            growth(101.0, 129.0),
            growth(129.0, 176.0),
            growth(176.0, 269.0),
            growth(269.0, 549.0)
        ],
        [28.0, 36.0, 53.0, 104.0]
    );
}

/// kop405-pareto-with-engine-numbers: the what-if (default settings, 35 C, full duty) ranks three fixes, and the bigger
/// enclosure needs the most effort and gains the least.
#[test]
fn the_pareto_lesson_quotes_the_three_fixes() {
    use crate::app::heat::whatif::{Wizard, headline};
    let (project, cab) = open(COOLING);
    let mut w = Wizard::default();
    w.request();
    assert!(w.take_request());
    let tags = |id: u64| {
        project
            .get::<novo_core::Device>(novo_core::DeviceId::from(id))
            .map_or_else(String::new, |d| d.tag.to_string())
    };
    let ctx = eframe::egui::Context::default();
    w.start(
        &project,
        cab,
        35.0,
        &crate::app::heat::settings::HeatSettings::default(),
        Vec::new(),
        &tags,
    );
    let start = std::time::Instant::now();
    while w.running() {
        assert!(start.elapsed().as_secs() < 600, "the what-if did not end");
        w.poll(&ctx);
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let wi = &w.found.as_ref().expect("an answer").what_if;
    assert!(
        headline(wi).contains("Vent in, exhaust fan out ranks first"),
        "{}",
        headline(wi)
    );
    let rows: Vec<(String, u8, String, f64, bool)> = wi
        .choices
        .iter()
        .map(|c| {
            (
                c.fix.title(),
                c.fix.effort(),
                c.fix.effort_word().to_owned(),
                c.gain_k,
                c.solves,
            )
        })
        .collect();
    assert_eq!(rows.len(), 3, "{rows:?}");
    let [fan, vents, bigger] = [&rows[0], &rows[1], &rows[2]];
    assert_eq!(
        (fan.0.as_str(), fan.1, fan.2.as_str()),
        (
            "Add: Vent in, exhaust fan out",
            3,
            "Cut-outs and fans to wire"
        )
    );
    assert_eq!(
        (vents.0.as_str(), vents.1, vents.2.as_str()),
        (
            "Add: Vent in, vent out (no power)",
            2,
            "Cut-outs in the cabinet, no power"
        )
    );
    assert_eq!(
        (bigger.0.as_str(), bigger.1, bigger.2.as_str()),
        (
            "Bigger enclosure, 1300 x 1800 mm",
            5,
            "A different enclosure"
        )
    );
    // "about 14.6 K for the fan, about 5.7 K for the vents, about 1.9 K for the bigger enclosure".
    assert!(
        (fan.3 - 14.6).abs() < 0.3 && (vents.3 - 5.7).abs() < 0.3 && (bigger.3 - 1.9).abs() < 0.3,
        "{rows:?}"
    );
    // The fan clears every limit, the vents and the bigger enclosure do not.
    assert!(fan.4 && !vents.4 && !bigger.4, "{rows:?}");
    // Dominated: more effort than both others and a smaller gain than both.
    assert!(bigger.1 > fan.1 && bigger.1 > vents.1 && bigger.3 < fan.3 && bigger.3 < vents.3);
    // Neither of the other two beats the other: the vents are easier, the fan gains more.
    assert!(vents.1 < fan.1 && vents.3 < fan.3);
    // "a tightest margin of about +2.6 K" for the fan.
    let margin = wi.choices[0].reading.worst_margin_k.unwrap();
    assert!((margin - 2.6).abs() < 0.2, "{margin}");
}

/// kop405-when-a-margin-is-the-product: the EMC example's stored motor stop is met at PL c against PL c, and F2 raises the
/// required level to d.
#[test]
fn the_product_lesson_quotes_the_motor_stop() {
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenEmcExample);
    d.frame();
    d.frame();
    let project = d.app.backend.document().unwrap().project();
    let all = novo_checks::safety::functions(project);
    assert_eq!(all.len(), 1, "one stored function");
    let mut f = all[0].clone();
    assert!(f.name.contains("Motor stop"), "{}", f.name);
    assert_eq!(
        (
            f.severity.as_str(),
            f.frequency.as_str(),
            f.avoidance.as_str()
        ),
        ("S2", "F1", "P1")
    );
    let line = |f: &novo_checks::safety::SafetyFunction| {
        let r = novo_checks::safety::rate(project, f);
        let t = r.total.as_ref().expect("rated");
        format!(
            "Achieved {} (PFHd {:.2e} /h) against required {}: {}",
            t.pl,
            t.pfhd,
            r.required,
            if r.met() == Some(true) {
                "met"
            } else {
                "NOT met"
            }
        )
    };
    assert_eq!(
        line(&f),
        "Achieved PL c (PFHd 2.75e-6 /h) against required PL c: met"
    );
    f.frequency = "F2".into();
    assert_eq!(
        line(&f),
        "Achieved PL c (PFHd 2.75e-6 /h) against required PL d: NOT met"
    );
}
