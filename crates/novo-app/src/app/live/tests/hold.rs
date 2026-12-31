//! A held Operate button of the Live card stays held while the card above it changes height
//! and while the pointer drifts off it. Headless, at both QA sizes, with a running clock.

use eframe::egui;

use crate::app::gate1_tests::Drive;

struct Rig {
    d: Drive,
    _dir: tempfile::TempDir,
    size: egui::Vec2,
    t: f64,
}

impl Rig {
    /// The brake-and-wind travel fixture, Live on, the drive run started.
    fn new(size: egui::Vec2) -> Rig {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        // A copy: opening a project writes next to it, and tests run side by side.
        let fixture = dir.path().join("travel-brake-wind.novo");
        std::fs::copy(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../qa/fixtures/travel-brake-wind.novo"),
            &fixture,
        )
        .unwrap();
        d.app.open_path(&fixture);
        let mut rig = Rig {
            d,
            _dir: dir,
            size,
            t: 0.0,
        };
        for _ in 0..3 {
            rig.frame(Vec::new());
        }
        rig.d.app.wb.live.on = true;
        rig.d.app.toggle_drive_run();
        for _ in 0..3 {
            rig.frame(Vec::new());
        }
        rig.d.app.start_drive_run();
        for _ in 0..5 {
            rig.frame(Vec::new());
        }
        rig
    }

    /// One frame; the clock advances 1/60 s so the drive run really runs.
    fn frame(&mut self, events: Vec<egui::Event>) -> egui::FullOutput {
        self.t += 1.0 / 60.0;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, self.size)),
            events,
            time: Some(self.t),
            predicted_dt: 1.0 / 60.0,
            ..Default::default()
        };
        let app = &mut self.d.app;
        let mut output = self.d.ctx.run_ui(input, |ui| app.show(ui));
        output.textures_delta.clear();
        output
    }

    /// Centre of the first painted text containing `needle`.
    fn find(&mut self, needle: &str) -> Option<egui::Pos2> {
        fn walk(s: &egui::Shape, needle: &str, out: &mut Option<egui::Pos2>) {
            match s {
                egui::Shape::Text(t) if t.galley.text().contains(needle) => {
                    out.get_or_insert(t.visual_bounding_rect().center());
                }
                egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, needle, out)),
                _ => {}
            }
        }
        // The project opens and the card builds over a few frames.
        for _ in 0..120 {
            let output = self.frame(Vec::new());
            let mut out = None;
            for c in &output.shapes {
                walk(&c.shape, needle, &mut out);
            }
            if out.is_some() {
                return out;
            }
        }
        None
    }

    /// Where `needle` is painted in the next frame, without waiting for it to appear.
    fn painted(&mut self, needle: &str) -> Option<()> {
        let output = self.frame(Vec::new());
        output
            .shapes
            .iter()
            .any(|c| matches!(&c.shape, egui::Shape::Text(t) if t.galley.text().contains(needle)))
            .then_some(())
    }
}

fn press(at: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    }
}

/// Holds the button 400 frames; `drift` moves the pointer that many points down at frame 100.
fn hold_survives(size: egui::Vec2, drift: f32) {
    let mut rig = Rig::new(size);
    rig.find("Hold to press").expect("a Hold to press button");
    // The card sits at the right edge: let its width settle before taking the button's place.
    for _ in 0..10 {
        rig.frame(Vec::new());
    }
    let at = rig.find("Hold to press").expect("a Hold to press button");
    rig.frame(vec![egui::Event::PointerMoved(at)]);
    rig.frame(vec![press(at, true)]);
    for i in 0..400 {
        let ev = if drift > 0.0 && i == 100 {
            vec![egui::Event::PointerMoved(at + egui::vec2(0.0, drift))]
        } else {
            Vec::new()
        };
        rig.frame(ev);
        assert!(
            rig.d.app.wb.live.hold_is_down(),
            "the hold ended at frame {i} (drift {drift}) at {size:?}"
        );
    }
    // The drive is still running under the hold: the brake is open and nothing has stopped.
    assert!(
        rig.find("brake open").is_some(),
        "brake open after 400 frames at {size:?}"
    );
    assert!(
        rig.find("Stopped from").is_none(),
        "the drive stopped under the hold"
    );
    rig.frame(vec![press(at, false)]);
    assert!(!rig.d.app.wb.live.hold_is_down(), "letting go releases");
}

#[test]
fn the_hold_stays_down_while_the_text_above_changes_1366() {
    hold_survives(egui::vec2(1366.0, 768.0), 0.0);
}

#[test]
fn the_hold_stays_down_while_the_text_above_changes_1920() {
    hold_survives(egui::vec2(1920.0, 1080.0), 0.0);
}

#[test]
fn the_hold_stays_down_when_the_pointer_drifts_off_1366() {
    hold_survives(egui::vec2(1366.0, 768.0), 25.0);
}

#[test]
fn the_button_does_not_move_while_it_is_held() {
    let mut rig = Rig::new(egui::vec2(1366.0, 768.0));
    let at = rig.find("Hold to press").expect("a Hold to press button");
    rig.frame(vec![egui::Event::PointerMoved(at)]);
    rig.frame(vec![press(at, true)]);
    for _ in 0..200 {
        rig.frame(Vec::new());
    }
    let now = rig.find("Hold to press").expect("still there");
    assert!(
        (now.y - at.y).abs() < 0.5,
        "the button moved from y {} to {}",
        at.y,
        now.y
    );
}

#[test]
fn the_drive_run_window_opens_beside_the_live_card() {
    for size in [egui::vec2(1366.0, 768.0), egui::vec2(1920.0, 1080.0)] {
        let mut rig = Rig::new(size);
        for _ in 0..30 {
            rig.frame(Vec::new());
        }
        let rect = |name: &str| {
            rig.d
                .ctx
                .memory(|m| m.area_rect(crate::app::panel::id(name)))
        };
        let live = rect("live_card").expect("the live card is shown");
        let run = rig
            .d
            .ctx
            .memory(|m| m.area_rect(egui::Id::new(Some("Drive run"))))
            .expect("the drive run window is shown");
        assert!(
            !live.intersects(run),
            "{run:?} over the card {live:?} at {size:?}"
        );
    }
}

/// L4-6: press and release in the same frame still presses the button for a solve.
#[test]
fn a_tap_inside_one_frame_presses_the_button() {
    let mut rig = Rig::new(egui::vec2(1366.0, 768.0));
    rig.find("Hold to press").expect("a Hold to press button");
    for _ in 0..10 {
        rig.frame(Vec::new());
    }
    let at = rig.find("Hold to press").expect("a Hold to press button");
    rig.frame(vec![egui::Event::PointerMoved(at)]);
    rig.frame(vec![press(at, true), press(at, false)]);
    assert!(rig.d.app.wb.live.hold_is_down(), "the tap pressed it");
    rig.frame(Vec::new());
    assert!(!rig.d.app.wb.live.hold_is_down(), "and it sprang back");
}

/// CHW-39: "Current paths" comes and goes with the circuit. The card keeps its room, so what is
/// above and below it stays put (docked at the pane's foot, any growth moves every button).
#[test]
fn the_live_card_keeps_its_height_when_the_circuit_switches_on() {
    for size in [egui::vec2(1366.0, 768.0), egui::vec2(1920.0, 1080.0)] {
        let mut rig = Rig::new(size);
        rig.find("Hold to press").expect("a Hold to press button");
        for _ in 0..10 {
            rig.frame(Vec::new());
        }
        let at = rig.find("Hold to press").unwrap();
        let foot = rig.find("Order of switching").unwrap();
        assert!(rig.painted("Current paths").is_none(), "on at rest");
        rig.frame(vec![egui::Event::PointerMoved(at)]);
        rig.frame(vec![press(at, true)]);
        for _ in 0..30 {
            rig.frame(Vec::new());
        }
        assert!(
            rig.painted("Current paths").is_some(),
            "nothing switched on"
        );
        assert_eq!(rig.find("Order of switching"), Some(foot), "{size:?}");
        rig.frame(vec![press(at, false)]);
    }
}

/// B7-1097: a plain click on a button latched by Shift+click let it up while the mouse was down,
/// long enough for a lesson to tick "let go". It stays down through the whole click.
#[test]
fn a_plain_click_on_a_latched_button_never_lets_it_up() {
    let mut rig = Rig::new(egui::vec2(1366.0, 768.0));
    rig.find("Hold to press").expect("a Hold to press button");
    for _ in 0..10 {
        rig.frame(Vec::new());
    }
    let at = rig.find("Hold to press").unwrap();
    let rest = rig.d.app.wb.live.poles.clone();
    // Which button that is: the one a press here moves.
    rig.frame(vec![egui::Event::PointerMoved(at)]);
    rig.frame(vec![press(at, true)]);
    let down = rig.d.app.wb.live.poles.clone();
    let button = rig.d.app.wb.live.held.as_ref().expect("held").0;
    rig.frame(vec![press(at, false)]);
    rig.frame(Vec::new());
    assert!(rig.d.app.wb.live.poles == rest, "let go");

    let project = rig.d.app.backend.document().unwrap().project();
    rig.d.app.wb.live.flip_together(project, button, 0);
    rig.frame(Vec::new());
    assert!(rig.d.app.wb.live.poles == down, "latched");
    for event in [Some(true), None, None, Some(false), None] {
        rig.frame(event.map(|p| press(at, p)).into_iter().collect());
        assert!(rig.d.app.wb.live.poles == down, "{event:?}");
    }
}

/// The pushbuttons with a second contact block, and whether each of its contacts is away from rest.
fn moved(rig: &Rig) -> Vec<Vec<bool>> {
    let app = &rig.d.app;
    let project = app.backend.document().expect("a project").project();
    let rest = novo_sim::rest_state(project);
    project
        .symbols()
        .filter(|s| super::super::is_momentary(project, s.id))
        .map(|s| super::super::together(project, s.id))
        .filter(|members| members.len() > 1)
        .map(|members| {
            members
                .iter()
                .flat_map(|&m| {
                    let poles = project.symbol(m).map_or(0, |s| s.pass_through.len());
                    let rest = &rest;
                    (0..poles)
                        .map(move |g| app.wb.live.poles.is_closed(m, g) != rest.is_closed(m, g))
                })
                .collect()
        })
        .collect()
}

fn shift_click(rig: &mut Rig, at: egui::Pos2) {
    rig.frame(vec![
        egui::Event::ModifiersChanged(egui::Modifiers::SHIFT),
        egui::Event::PointerMoved(at),
    ]);
    for pressed in [true, false] {
        rig.frame(vec![egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::SHIFT,
        }]);
    }
    rig.frame(vec![egui::Event::ModifiersChanged(egui::Modifiers::NONE)]);
    for _ in 0..3 {
        rig.frame(Vec::new());
    }
}

/// Every "Hold to press" button painted on the card.
fn card_buttons(rig: &mut Rig) -> Vec<egui::Pos2> {
    fn walk(s: &egui::Shape, out: &mut Vec<egui::Pos2>) {
        match s {
            egui::Shape::Text(t) if t.galley.text() == "Hold to press" => {
                out.push(t.visual_bounding_rect().center());
            }
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    rig.find("Hold to press").expect("a Hold to press button");
    for _ in 0..10 {
        rig.frame(Vec::new());
    }
    let mut out = Vec::new();
    rig.frame(Vec::new())
        .shapes
        .iter()
        .for_each(|c| walk(&c.shape, &mut out));
    out
}

#[test]
fn shift_click_on_the_card_button_keeps_every_contact_held() {
    let mut rig = Rig::new(egui::vec2(1366.0, 768.0));
    let mut two_contact_buttons = 0;
    for n in 0..card_buttons(&mut rig).len() {
        let at = card_buttons(&mut rig)[n];
        shift_click(&mut rig, at);
        let latched: Vec<_> = moved(&rig)
            .into_iter()
            .filter(|contacts| contacts.iter().any(|&m| m))
            .collect();
        if let Some(contacts) = latched.first() {
            assert!(contacts.iter().all(|&m| m), "all its contacts moved");
            two_contact_buttons += 1;
        }
        let at = card_buttons(&mut rig)[n];
        shift_click(&mut rig, at);
        assert!(
            moved(&rig).iter().flatten().all(|&m| !m),
            "a second Shift+click lets it up"
        );
    }
    assert!(
        two_contact_buttons > 0,
        "a button with two contacts latched"
    );
}

#[test]
fn shift_click_on_one_badge_of_a_button_means_every_contact() {
    let rig = Rig::new(egui::vec2(1366.0, 768.0));
    let project = rig.d.app.backend.document().expect("a project").project();
    let two = project
        .symbols()
        .find(|s| {
            super::super::is_momentary(project, s.id)
                && super::super::together(project, s.id).len() > 1
        })
        .expect("a button with two contact blocks");
    assert!(super::super::flips_every_contact(project, two.id, true));
}
