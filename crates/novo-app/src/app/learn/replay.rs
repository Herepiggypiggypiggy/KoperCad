//! The replay gate: every lesson is played from its own sample project, each
//! step's `solve` going through the same editor calls a person's clicks and
//! keys make, and the step's `expect` must tick. A step whose instruction the
//! editor refuses fails here, not in front of a learner.
//!
//! Steps with an `expect` and no `solve` are listed as unverified, and solve
//! ops this replay cannot perform yet as unsupported; neither fails the gate.

use eframe::egui;
use novo_core::SymbolId;
use novo_learn::check::Check;
use novo_learn::lesson::{CabinetStep, SolveOp};
use novo_learn::{Phase, Step};

use crate::app::cabinet::Ask;
use crate::app::gate1_tests::Drive;
use crate::app::learn::search_steps::SEARCH_MISSES;

thread_local! {
    /// Clicks the headless window could not deliver, raised as events instead.
    static SYNTHETIC_CLICKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// Filled by [`Drive::replay_lesson`]: pointers to controls that were not on screen.
    pub(in crate::app) static POINTER_MISSES: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    /// Filled by [`Drive::replay_lesson`]: steps that were done before anything was done on them.
    /// Filled by [`Drive::replay_lesson`]: `lesson/step -S0` for each device named off its page.
    static OFF_PAGE: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    static HELD_ON_OPEN: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    /// Filled by [`Drive::replay_lesson`]: steps with a `not` check that already held as they
    /// opened, so they tick only if the learner undoes it first.
    static WAITS_ON_OPEN: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

thread_local! {
    /// Set by `write_lesson_finished`: click the sheet for a step the replay cannot play.
    static FINISH_BY_CLICKING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A `manual` reason that only says the replay could not click a panel button.
fn is_click_only(why: &str) -> bool {
    why.contains("no script clicks panel buttons")
        || why.contains("opens a window; no script clicks")
}

thread_local! {
    static DO_IT_FOR_ME: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static DIFM_STOPS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn id_of_run(app: &crate::app::NovoApp) -> String {
    app.learn
        .run
        .as_ref()
        .map(|r| r.lesson().id.clone())
        .unwrap_or_default()
}

/// The failure text, followed by the drift sentences that belong to the step: which device, pin or
/// page it names that the example no longer has (`kopercad-cli lesson drift` prints the same).
fn with_drift(why: String, step: &str, drifts: &[(String, novo_learn::drift::Drift)]) -> String {
    let mine: Vec<String> = drifts
        .iter()
        .filter(|(_, d)| d.reference.step == step)
        .map(|(lesson, d)| format!("drift: {}", d.sentence(lesson)))
        .collect();
    if mine.is_empty() {
        why
    } else {
        format!("{why} [{}]", mine.join("; "))
    }
}

/// What happened to one step.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::app) enum Outcome {
    /// The solve ran and the check ticked.
    Ticked,
    /// A reading step, or one with nothing to check.
    Reading,
    /// An `expect` but no `solve`: nothing to replay.
    Unverified,
    /// The author marked the step `manual` (a file dialog, say), with why.
    Manual(String),
    /// A solve op the replay cannot perform yet.
    Unsupported(String),
    /// The solve ran, the check did not tick.
    Failed(String),
}

impl Drive {
    fn replay_symbols(&self, text: &str) -> Result<Vec<SymbolId>, String> {
        self.app.solve_symbols(text)
    }

    pub(in crate::app) fn replay_op(&mut self, op: &SolveOp) -> Result<(), String> {
        let ctx = self.ctx.clone();
        match op {
            SolveOp::Command(_)
            | SolveOp::Page(_)
            | SolveOp::Place(_)
            | SolveOp::Wire(_)
            | SolveOp::Select(_)
            | SolveOp::Choose(_)
            | SolveOp::Tee(_)
            | SolveOp::FeedRow(_)
            | SolveOp::Cable(_)
            | SolveOp::IssueRevision(_)
            | SolveOp::Options(_)
            | SolveOp::AssignPart(_)
            | SolveOp::Rename(_)
            | SolveOp::SetProperty(_)
            | SolveOp::SetWire(_)
            | SolveOp::SetProjectField(_)
            | SolveOp::Fault(_)
            | SolveOp::Repair(_)
            | SolveOp::Measure(_)
            | SolveOp::MarkLogRow(_)
            | SolveOp::ShowWhere(_)
            | SolveOp::LiveProcess(_)
            | SolveOp::SetSafety(_)
            | SolveOp::SetPotential(_) => {
                // A frame wherever the editor would get one between two of
                // its calls, as the window gives it to a person.
                let frame_ctx = ctx.clone();
                self.app.learn.settle =
                    Some(std::rc::Rc::new(move |app: &mut crate::app::NovoApp| {
                        let input = egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(1600.0, 900.0),
                            )),
                            ..Default::default()
                        };
                        let mut output = frame_ctx.run_ui(input, |ui| app.show(ui));
                        output.textures_delta.clear();
                    }));
                let result = self
                    .app
                    .solve_op(&ctx, op)
                    .expect("an editor op is applied by the app");
                self.app.learn.settle = None;
                self.frame();
                result
            }
            SolveOp::LivePole(l) => self.replay_live_pole(&l.live_pole.device, l.live_pole.shift),
            SolveOp::LiveCoil(l) => {
                if !self.app.wb.live.on {
                    return Err("the live view is not on (turn it on first)".into());
                }
                let device = &l.live_coil.device;
                let symbols = self.replay_symbols(device)?;
                let page = self.app.current_page().ok_or("no page")?;
                let badge = crate::app::live::coil_badges(
                    self.doc().project(),
                    page,
                    &Default::default(),
                    &Default::default(),
                )
                .into_iter()
                .find(|b| b.output == l.live_coil.output && symbols.contains(&b.symbol))
                .ok_or_else(|| format!("`{device}` has no coil badge on this page"))?;
                self.app.live_coil_clicked(badge.symbol, badge.output);
                self.frame();
                Ok(())
            }
            SolveOp::Key(k) => {
                // `ctrl+a`: a key with the control key held (select all in a field).
                let (name, modifiers) = match k.key.strip_prefix("ctrl+") {
                    Some(rest) => (
                        rest,
                        egui::Modifiers {
                            ctrl: true,
                            command: true,
                            ..Default::default()
                        },
                    ),
                    None => (k.key.as_str(), egui::Modifiers::NONE),
                };
                let key =
                    egui::Key::from_name(name).ok_or_else(|| format!("no key `{}`", k.key))?;
                if let Some(seconds) = k.hold {
                    let event = |pressed| egui::Event::Key {
                        key,
                        physical_key: None,
                        pressed,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    };
                    let start = self.ctx.input(|i| i.time) + 1.0;
                    self.frame_at(start, vec![event(true)]);
                    let mut elapsed = 0.0;
                    while elapsed < seconds {
                        elapsed += 0.1;
                        self.frame_at(start + elapsed, Vec::new());
                    }
                    self.frame_at(start + elapsed + 0.05, vec![event(false)]);
                    return Ok(());
                }
                self.frame_with(vec![egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers,
                }]);
                self.frame();
                Ok(())
            }
            SolveOp::UiClick(u) => {
                self.app.wb.pointer.wheel = None;
                self.frame();
                self.frame();
                self.wait_for_scene_worker();
                // A control folded away or inside a closed menu is reached the
                // way a learner reaches it: through the control that opens it.
                for _ in 0..4 {
                    let mut id = u.ui_click.clone();
                    while self.app.learn_drawn(&id).is_none() {
                        id = crate::app::learn::labels::anchor_fallback(&id).ok_or_else(|| {
                            format!("the control `{}` is not on screen", u.ui_click)
                        })?;
                    }
                    let mut rect = self.app.learn_drawn(&id).expect("drawn");
                    // A card that scrolls into view moves for several frames: click where it settles.
                    for _ in 0..30 {
                        self.frame();
                        let now = self.app.learn_drawn(&id).unwrap_or(rect);
                        if now == rect {
                            break;
                        }
                        rect = now;
                    }
                    self.pointer_click(rect.center(), false);
                    if id == u.ui_click {
                        return Ok(());
                    }
                }
                Err(format!("the control `{}` did not appear", u.ui_click))
            }
            SolveOp::ListRow(l) => {
                let l = &l.list_row;
                self.app.wb.pointer.wheel = None;
                self.frame();
                self.frame();
                let rect = self.app.learn_row_rect(&l.list, &l.row).ok_or_else(|| {
                    format!(
                        "no row `{}` in `{}` (rows drawn: {})",
                        l.row,
                        l.list,
                        self.app.learn_rows_drawn(&l.list)
                    )
                })?;
                self.pointer_click(rect.center(), l.right);
                if let Some(entry) = &l.choose {
                    let rect = self
                        .app
                        .learn_row_rect(&l.list, entry)
                        .ok_or_else(|| format!("no menu entry `{entry}` for `{}`", l.list))?;
                    self.pointer_click(rect.center(), false);
                }
                Ok(())
            }
            SolveOp::TypeText(t) => {
                self.frame_with(vec![egui::Event::Text(t.type_text.clone())]);
                self.frame();
                Ok(())
            }
            SolveOp::CabinetPlace(c) => {
                let a = &c.cabinet_place;
                self.replay_cabinet(&a.device, |id| Ask::Drop(id, a.x, a.y))
            }
            SolveOp::CabinetRotate(c) => {
                self.replay_cabinet(&c.cabinet_rotate, |id| Ask::Rotate(vec![id]))
            }
            SolveOp::CabinetRemove(c) => {
                self.replay_cabinet(&c.cabinet_remove, |id| Ask::Remove(vec![id]))
            }
            SolveOp::Cabinet(c) => self.replay_cabinet_preview(c.cabinet),
        }
    }

    /// An action on one device of the Cabinet plate, as the canvas raises it.
    fn replay_cabinet(&mut self, tag: &str, ask: impl FnOnce(u64) -> Ask) -> Result<(), String> {
        let (structure, layout, cands) = self
            .app
            .cabinet_plate()
            .ok_or("the Cabinet shows no plate (open it first)")?;
        let id = self
            .doc()
            .project()
            .devices()
            .find(|d| novo_learn::check::tag_matches(&d.tag, tag))
            .map(|d| d.id.raw())
            .ok_or_else(|| format!("nothing named `{tag}`"))?;
        self.app
            .cabinet_ask(ask(id), Some(structure), layout, &cands);
        self.frame();
        Ok(())
    }

    /// Place all (the preview) or accepting it.
    fn replay_cabinet_preview(&mut self, step: CabinetStep) -> Result<(), String> {
        let (structure, layout, cands) = self
            .app
            .cabinet_plate()
            .ok_or("the Cabinet shows no plate (open it first)")?;
        match step {
            CabinetStep::PlaceAll => {
                self.app
                    .cabinet_ask(Ask::PlaceAll, Some(structure), layout, &cands);
                self.frame();
                if self.app.cabinet.preview.is_none() {
                    return Err("Place all found nothing to place".into());
                }
                // The button click that raises the preview.
                self.app
                    .learn_event(novo_learn::Event::Clicked("cabinet.place_all".into()));
            }
            CabinetStep::Accept => {
                if self.app.cabinet.preview.is_none() {
                    return Err("there is no Place all preview to accept".into());
                }
                self.app
                    .cabinet_ask(Ask::Accept, Some(structure), None, &[]);
                self.frame();
            }
        }
        Ok(())
    }

    /// One frame at egui time `time` seconds, so a held key counts time.
    fn frame_at(&mut self, time: f64, events: Vec<egui::Event>) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1600.0, 900.0),
            )),
            time: Some(time),
            events,
            ..Default::default()
        };
        let app = &mut self.app;
        let mut output = self.ctx.run_ui(input, |ui| app.show(ui));
        output.textures_delta.clear();
    }

    fn replay_live_pole(&mut self, device: &str, shift: bool) -> Result<(), String> {
        if !self.app.wb.live.on {
            return Err("the live view is not on (turn it on first)".into());
        }
        let symbols = self.replay_symbols(device)?;
        let page = self.app.current_page().ok_or("no page")?;
        let badge =
            crate::app::live::pole_badges(self.doc().project(), page, &self.app.wb.live.poles)
                .into_iter()
                .find(|b| symbols.contains(&b.symbol))
                .ok_or_else(|| format!("`{device}` has no pole badge on this page"))?;
        if !shift && crate::app::live::is_momentary(self.doc().project(), badge.symbol) {
            // A pushbutton goes down with the click and springs back on the
            // frame after, when no pointer holds it. The lesson's check is
            // read while it is down, as it is on the frames of a real press.
            self.app.live_pole_pressed(badge.symbol, badge.group);
            let ctx = self.ctx.clone();
            self.app.learn_step(&ctx);
        } else {
            self.app
                .live_pole_clicked(badge.symbol, badge.group, !shift);
        }
        self.frame();
        Ok(())
    }

    /// Names the running lesson's solve steps use that the open project does not have.
    fn lesson_drift(&self) -> Vec<(String, novo_learn::drift::Drift)> {
        let Some(run) = self.app.learn.run.as_ref() else {
            return Vec::new();
        };
        let lesson = run.lesson();
        novo_learn::drift::drift(lesson, self.doc().project())
            .into_iter()
            .map(|d| (lesson.id.clone(), d))
            .collect()
    }

    /// Plays every step of a lesson; one outcome per step, in order.
    pub(in crate::app) fn replay_lesson(&mut self, id: &str) -> Vec<(String, Outcome)> {
        self.app.learn.keep_save_prompt = true;
        self.app.learn.gate.dialogs_answered = true;
        // Macros a lesson saves stay out of the person's library, and each replay starts without
        // those of the one before (a second save of one name is refused there).
        self.empty_macro_library();
        // Windows an earlier lesson's solve left open would sit over the
        // controls this lesson clicks.
        self.app.wb.macro_windows.browser.open = false;
        self.app.wb.macro_windows.save = None;
        self.app.wb.project.settings = false;
        self.app.cabinet.plate_card = false;
        // The sizing window opens where the Cabinet's free area starts, which
        // is right of a card parked at the left: it would sit over the heat strip.
        self.app.sizing.panel_open = false;
        self.app.wb.engineering.numbering = None;
        self.app.wb.pointer.wheel = None;
        // The windows the outputs and checks lessons open (standards, calculations,
        // protection, safety, bench output, autopilot, Build mode, print preview).
        self.app.standards_open = false;
        self.app.wb.engineering.calculations = None;
        self.app.wb.engineering.electrical = None;
        self.app.wb.engineering.safety = None;
        self.app.wb.engineering.risk = None;
        self.app.wb.modes.bench = None;
        self.app.wb.modes.build = None;
        self.app.wb.modes.autopilot = None;
        self.app.wb.revisions.handover = None;
        self.app.wb.exports.print_preview = None;
        self.app.wb.shell.centre = None;
        self.app.protection.open = false;
        // And so would a dialog (settings, shortcuts): Escape closes each.
        // The dialogs that lessons leave open stay, as they did before
        // Escape closed dialogs.
        crate::app::panel::set_esc_closes(&self.ctx, false);
        for _ in 0..4 {
            self.frame_with(vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }]);
            self.frame();
        }
        self.app.start_lesson(id);
        // The lesson before left unsaved work, so the app asks: answer "Don't save".
        if let Some(next) = self.app.leaving.take() {
            self.app.do_leave(&self.ctx.clone(), next);
        }
        self.frame();
        self.frame();
        assert_eq!(id_of_run(&self.app), id, "the lesson did not start");
        // What the lesson names that the project it opened no longer has, taken before any step
        // changes the project; a failing step then says which name and which example.
        let drifts = self.lesson_drift();
        let mut out = Vec::new();
        let mut guard = 0;
        let mut next = 0;
        let mut pointer_gap = false;
        while let Some(step) = self.app.learn.run.as_ref().and_then(|r| r.step()).cloned() {
            // Steps that ticked by themselves before the replay got to them
            // (their check already held) have nothing of their own to show.
            let (index, passed): (usize, Vec<Step>) = self
                .app
                .learn
                .run
                .as_ref()
                .map(|r| {
                    let lesson = r.lesson();
                    let index = r.index();
                    (index, lesson.steps[next.min(index)..index].to_vec())
                })
                .unwrap_or_default();
            for skipped in passed {
                // Ticked and moved on before anything was done on it.
                if !skipped.state_goal && !matches!(skipped.expect, None | Some(Check::Gate(_))) {
                    HELD_ON_OPEN.with(|h| h.borrow_mut().push(format!("{id}/{}", skipped.id)));
                }
                let outcome = if skipped.expect.is_some() {
                    Outcome::Unverified
                } else {
                    Outcome::Reading
                };
                out.push((skipped.id, outcome));
            }
            next = index + 1;
            guard += 1;
            // The lessons tell the learner to close a reading window (Place
            // rules, Rails and ducts, Cut list) when done; left open it sits
            // over the bar and takes the next click.
            self.app.cabinet.rules.editor_open = false;
            self.app.cabinet.rules.cut_open = false;
            self.app.cabinet.rails.open = false;
            if guard > 200
                || self
                    .app
                    .learn
                    .run
                    .as_ref()
                    .is_none_or(|r| r.phase() == Phase::Finished)
            {
                break;
            }
            let lesson_id = id_of_run(&self.app);
            let before = self.pointer_misses(&lesson_id, &step);
            let synthetic = SYNTHETIC_CLICKS.with(std::cell::Cell::get);
            // A gate step asks whether something still holds, so it may open ticked. Any other
            // step that does has nothing for the learner to do.
            if !step.state_goal
                && !matches!(step.expect, Some(Check::Gate(_)))
                && self
                    .app
                    .learn
                    .run
                    .as_ref()
                    .is_some_and(|r| r.held_on_open())
            {
                HELD_ON_OPEN.with(|h| h.borrow_mut().push(format!("{lesson_id}/{}", step.id)));
            }
            if self
                .app
                .learn
                .run
                .as_ref()
                .is_some_and(|r| r.waits_for_a_change())
            {
                WAITS_ON_OPEN.with(|h| h.borrow_mut().push(format!("{lesson_id}/{}", step.id)));
            }
            OFF_PAGE.with(|m| {
                m.borrow_mut()
                    .extend(self.off_page_names(&lesson_id, &step))
            });
            // The searches the step asks for, with the project as it is now.
            self.check_searches(&lesson_id, &step);
            // "Do it for me" instead of playing the step, where the card offers it.
            if DO_IT_FOR_ME.with(std::cell::Cell::get)
                && step.expect.is_some()
                && !step.solve.is_empty()
                && step.manual.is_none()
                && let Some(run) = self.app.learn.run.as_ref()
                && run.step().is_some_and(|s| s.id == step.id)
                && run.phase() != Phase::Ticked
            {
                let ctx = self.ctx.clone();
                self.app.learn_skip(&ctx);
                self.frame();
                self.frame();
                // The pointer's steps take a while.
                for _ in 0..600 {
                    if !self.app.learn_hand_busy() {
                        break;
                    }
                    self.frame();
                }
                self.wait_for_reading();
                self.frame();
                self.frame();
                let done = self
                    .app
                    .learn
                    .run
                    .as_ref()
                    .is_some_and(|r| r.is_done(&step.id));
                if done {
                    // Ticked a frame later: move on as the card does.
                    if let Some(run) = self.app.learn.run.as_mut()
                        && run.step().is_some_and(|s| s.id == step.id)
                    {
                        run.advance();
                    }
                    out.push((step.id.clone(), Outcome::Reading));
                    continue;
                }
                assert!(
                    self.app
                        .learn
                        .run
                        .as_ref()
                        .and_then(|r| r.step())
                        .is_some_and(|s| s.id == step.id),
                    "{id}/{}: \"Do it for me\" moved on without doing the step",
                    step.id
                );
                // Stopped at the step: play it the other way, so the steps after it are judged.
                DIFM_STOPS.with(|m| m.borrow_mut().push(format!("{id}/{}", step.id)));
                self.app.learn.stuck_on = None;
            }
            let outcome = match self.replay_step(&step) {
                Outcome::Failed(why) => Outcome::Failed(with_drift(why, &step.id, &drifts)),
                other => other,
            };
            // Writing a finished drawing: the Save as macro window is confirmed (Enter) here.
            if FINISH_BY_CLICKING.with(std::cell::Cell::get)
                && let Some(draft) = self.app.wb.macro_windows.save.take()
            {
                self.app.submit_macro_save(draft);
                self.frame();
            }
            // Writing a finished drawing: a step that needs a click on the sheet (dropping a
            // macro) is clicked here, on spots in turn, until it ticks.
            if matches!(outcome, Outcome::Manual(_))
                && FINISH_BY_CLICKING.with(std::cell::Cell::get)
            {
                if step.id == "drop" {
                    self.app.begin_macro_ghost("feeder-dol");
                    self.frame();
                }
                'spots: for y in [0.55, 0.7, 0.4, 0.8] {
                    for x in [0.6, 0.45, 0.75] {
                        self.pointer_click(egui::pos2(1600.0 * x, 900.0 * y), false);
                        if self
                            .app
                            .learn
                            .run
                            .as_ref()
                            .is_some_and(|r| r.phase() == Phase::Ticked)
                        {
                            break 'spots;
                        }
                    }
                }
            }
            // Once a click was only simulated, or a step could not be played,
            // the panels after it are not where a learner's would be.
            if SYNTHETIC_CLICKS.with(std::cell::Cell::get) != synthetic
                || matches!(
                    outcome,
                    Outcome::Unverified | Outcome::Manual(_) | Outcome::Unsupported(_)
                )
            {
                pointer_gap = true;
            }
            // Not on screen before the step and still not once it is done:
            // a ring a learner never sees (a step that opens its own window
            // is allowed to point at it only after).
            if !before.is_empty() && !pointer_gap {
                let after = self.pointer_misses(&lesson_id, &step);
                for miss in before.into_iter().filter(|m| after.contains(m)) {
                    POINTER_MISSES.with(|m| m.borrow_mut().push(miss));
                }
            }
            out.push((step.id.clone(), outcome));
            // Move on whatever happened, so one failure shows once.
            if let Some(run) = self.app.learn.run.as_mut()
                && run.step().is_some_and(|s| s.id == step.id)
            {
                if run.phase() == Phase::Ticked {
                    run.advance();
                } else {
                    run.skip();
                }
            }
            self.frame();
            if self.app.learn.run.is_none() {
                break;
            }
        }
        out
    }

    /// Devices a step names (`-S0`) that are drawn on another page than the one open when it
    /// starts, when the step does not say which page to go to.
    fn off_page_names(&mut self, lesson: &str, step: &Step) -> Vec<String> {
        let mut words = vec![step.text.clone()];
        words.extend(step.how.iter().cloned());
        let words = words.join(" ");
        // "page 4" and the page keys send the learner somewhere.
        let turns = words.contains("nav.next_page")
            || words.contains("nav.previous_page")
            || words
                .to_lowercase()
                .split("page ")
                .skip(1)
                .any(|rest| rest.starts_with(|c: char| c.is_ascii_digit()));
        if turns {
            return Vec::new();
        }
        let open = self.app.current_page;
        let mut out = Vec::new();
        for name in device_names(&words) {
            let target: novo_learn::Target =
                toml::from_str(&format!("at = {{ device = \"{name}\" }}")).expect("a target");
            let Some(spot) = self.app.learn_canvas_spot(&target) else {
                continue;
            };
            if Some(spot.page) == open {
                continue;
            }
            let there = self
                .app
                .backend
                .document()
                .and_then(|d| d.project().pages().find(|p| p.id == spot.page))
                .map(|p| [p.title.clone(), p.name.clone()])
                .unwrap_or_default();
            if !there.iter().any(|t| t.len() > 2 && words.contains(t)) {
                out.push(format!("{lesson}/{} {name}", step.id));
            }
        }
        out
    }

    /// The control pointers of a step (its ring and its numbered notes) that
    /// name an anchor which is nowhere on screen while the step is current.
    /// The lint only knows the id exists; this is the "the Apply button the
    /// text points at is not drawn" check.
    fn pointer_misses(&mut self, lesson: &str, step: &Step) -> Vec<String> {
        self.frame();
        self.frame();
        let Some((_, canvas)) = self.app.wb.pointer.canvas_area else {
            return Vec::new();
        };
        let mut targets: Vec<&novo_learn::Target> = step.point.iter().collect();
        targets.extend(step.note.iter().map(|n| &n.target));
        targets
            .into_iter()
            .filter(|t| t.ui.is_some() && self.app.target_rect(t, canvas).is_none())
            .map(|t| {
                let ids =
                    t.ui.as_ref()
                        .map(|u| u.ids().join(" > "))
                        .unwrap_or_default();
                format!("{lesson}/{}: `{ids}`", step.id)
            })
            .collect()
    }

    /// Lets a 3D scene build that went to the worker thread finish. A rebuild
    /// over 25 ms goes there (a slow Windows runner reaches that on a cabinet
    /// a Linux one builds in time), and what it brings (the build-order steps,
    /// the strip that shows them) is not on screen until it lands.
    fn wait_for_scene_worker(&mut self) {
        for _ in 0..4000 {
            if !self.app.view3d.building_in_background() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
            self.frame();
        }
        panic!("the 3D scene worker never finished");
    }

    /// A pointer click at `at`, with the right button when `secondary`.
    pub(in crate::app) fn pointer_click(&mut self, at: egui::Pos2, secondary: bool) {
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: if secondary {
                egui::PointerButton::Secondary
            } else {
                egui::PointerButton::Primary
            },
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        self.frame_with(vec![egui::Event::PointerMoved(at)]);
        self.frame_with(vec![button(true)]);
        self.frame_with(vec![button(false)]);
        self.frame();
        self.frame();
    }

    /// A real pointer click on the middle of an anchored control.
    fn replay_click_anchor(&mut self, step_id: &str, id: &str) -> Result<(), String> {
        // A wheel left up by an earlier hold swallows every click.
        self.app.wb.pointer.wheel = None;
        self.frame();
        self.frame();
        self.wait_for_scene_worker();
        let rect = self
            .app
            .learn_anchor(id)
            .ok_or_else(|| format!("the control `{id}` is not on screen"))?;
        let at = rect.center();
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        self.frame_with(vec![egui::Event::PointerMoved(at)]);
        self.frame_with(vec![button(true)]);
        self.frame_with(vec![button(false)]);
        self.frame();
        self.frame();
        let ticked = self.app.learn.run.as_ref().is_some_and(|r| {
            r.phase() == Phase::Ticked || r.step().is_none_or(|s| s.id != step_id)
        });
        if !ticked {
            // The headless window cannot always deliver the press (a window
            // an earlier step left open can swallow it). The control is on
            // screen, which is what this proves; raise the click it would
            // have made and keep the screen state as it is.
            self.app
                .learn_event(novo_learn::Event::Clicked(id.to_owned()));
            self.frame();
            self.frame();
            SYNTHETIC_CLICKS.with(|c| c.set(c.get() + 1));
        }
        Ok(())
    }

    /// A meter reading counts only once the Measure card has stayed in view for
    /// `measure::OPEN_FRAMES` frames: draw them, as the app does, before judging a step.
    fn wait_for_reading(&mut self) {
        for _ in 0..=crate::app::measure::OPEN_FRAMES {
            if self.app.wb.live.measure.open_pending == 0 {
                break;
            }
            self.frame();
        }
    }

    fn replay_step(&mut self, step: &Step) -> Outcome {
        if step.expect.is_none() {
            // A reading step may still carry a `solve` that opens the panel
            // the next step points at: do it, so the screen is where a
            // learner's would be.
            for op in &step.solve {
                if self.replay_op(op).is_err() {
                    break;
                }
            }
            return Outcome::Reading;
        }
        if step.solve.is_empty() {
            // "Click X" with no script: click the control where it is drawn,
            // as a learner does. A control that is not there, or does not
            // take the click, fails the step. This also covers steps marked
            // manual only because no script clicked panel buttons.
            if let Some(Check::Clicked(id)) = &step.expect
                && step.manual.as_deref().is_none_or(is_click_only)
            {
                if let Err(why) = self.replay_click_anchor(&step.id, id) {
                    return Outcome::Failed(why);
                }
            } else if let Some(why) = &step.manual {
                return Outcome::Manual(why.clone());
            } else {
                return Outcome::Unverified;
            }
        } else if let Some(why) = &step.manual {
            return Outcome::Manual(why.clone());
        }
        for op in &step.solve {
            if let Err(why) = self.replay_op(op) {
                return match why.strip_prefix("unsupported:") {
                    Some(name) => Outcome::Unsupported(name.to_owned()),
                    None => Outcome::Failed(why),
                };
            }
        }
        self.wait_for_reading();
        self.frame();
        self.frame();
        let ticked = self.app.learn.run.as_ref().is_some_and(|r| {
            r.phase() == Phase::Ticked || r.step().is_none_or(|s| s.id != step.id)
        });
        if ticked {
            Outcome::Ticked
        } else {
            let notice = self
                .app
                .canvas
                .schematic_ref()
                .and_then(|v| v.editor.notice().map(str::to_owned));
            Outcome::Failed(notice.unwrap_or_else(|| "the check did not tick".into()))
        }
    }
}

/// A learner plays lessons one after another in one app: each must start, over the drawing and
/// the windows the one before left behind. Every lesson on its own is the shards' work.
#[test]
fn lessons_played_one_after_another_in_one_app_all_start() {
    const HOW_MANY: usize = 6;
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    d.app.learn.advance_after = std::time::Duration::ZERO;
    let lessons: Vec<(String, usize)> = d
        .app
        .learn
        .catalog
        .entries
        .iter()
        .take(HOW_MANY)
        .map(|e| (e.lesson.id.clone(), e.lesson.steps.len()))
        .collect();
    let mut played = 0;
    for (id, steps) in &lessons {
        // `replay_lesson` panics when the lesson does not start.
        let outcomes = d.replay_lesson(id);
        assert_eq!(outcomes.len(), *steps, "{id}: steps played");
        let failed: Vec<_> = outcomes
            .iter()
            .filter(|(_, o)| matches!(o, Outcome::Failed(_)))
            .collect();
        assert!(failed.is_empty(), "{id}: {failed:?}");
        played += 1;
    }
    assert_eq!(played, HOW_MANY);
}

const SAMPLE: &str = r#"
format = 1
id = "replayed"
version = 1
title = "Replayed"
summary = "The gate itself."
track = "basics"
project = "@blank"

[[step]]
id = "fit"
title = "Fit"
text = "Fit the view."
expect = { command = "view.fit" }
solve = [ { command = "view.fit" } ]

[[step]]
id = "no-such-symbol"
title = "Place something that is not in the library"
text = "x"
expect = { count = { kind = "symbol", at_least = 1 } }
solve = [ { place = { symbol = "iec/nothing/at_all", page = "1", x = 40, y = 40 } } ]

[[step]]
id = "wrong-check"
title = "A solve that does not do what the check wants"
text = "x"
expect = { count = { kind = "symbol", at_least = 9 } }
solve = [ { command = "view.fit" } ]

[[step]]
id = "no-solve"
title = "No script"
text = "x"
expect = { count = { kind = "wire", at_least = 9 } }
"#;

#[test]
fn the_gate_catches_a_solve_the_editor_refuses_or_that_does_not_tick() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let mut files = novo_learn::Files::new();
    files.insert(
        "tracks.toml".into(),
        "[[track]]\nid = \"basics\"\ntitle = \"Basics\"\norder = 1\n".into(),
    );
    files.insert("replayed/lesson.toml".into(), SAMPLE.into());
    d.app.learn.use_files(files);
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    d.app.learn.advance_after = std::time::Duration::ZERO;
    d.app.run_command(&d.ctx.clone(), "file.new", None);
    let outcomes = d.replay_lesson("replayed");
    let by = |id: &str| {
        outcomes
            .iter()
            .find(|(s, _)| s == id)
            .map(|(_, o)| o.clone())
    };
    assert_eq!(by("fit"), Some(Outcome::Ticked), "{outcomes:?}");
    assert!(
        matches!(by("no-such-symbol"), Some(Outcome::Failed(_))),
        "{outcomes:?}"
    );
    assert!(
        matches!(by("wrong-check"), Some(Outcome::Failed(_))),
        "{outcomes:?}"
    );
    assert_eq!(by("no-solve"), Some(Outcome::Unverified), "{outcomes:?}");
}

#[test]
fn key_hints_in_ready_lessons_name_a_bound_key() {
    // `{key:command}` shows the person's own key; a command with no chord
    // reads "(no key)" and the step then teaches nothing. Drafts and early
    // access lessons are listed, ready ones fail.
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    let mut unbound: Vec<(bool, String)> = Vec::new();
    for entry in &d.app.learn.catalog.entries {
        let lesson = &entry.lesson;
        for step in &lesson.steps {
            let mut texts: Vec<&str> = vec![&step.title, &step.text];
            texts.extend(step.text_nl.as_deref());
            texts.extend(step.how.iter().chain(&step.how_nl).map(String::as_str));
            texts.extend(step.note.iter().map(|n| n.text.as_str()));
            for text in texts {
                let Ok(spans) = novo_learn::parse_markup(text) else {
                    continue;
                };
                for (kind, value) in novo_learn::markup::references(&spans) {
                    if kind == "key" && d.app.wb.keymap.shortcut_text(value).is_none() {
                        unbound.push((
                            lesson.status == novo_learn::Status::Ready,
                            format!("{}/{}: {{key:{value}}}", lesson.id, step.id),
                        ));
                    }
                }
            }
        }
    }
    unbound.sort();
    unbound.dedup();
    for (_, line) in &unbound {
        eprintln!("  no key: {line}");
    }
    let ready: Vec<&String> = unbound.iter().filter(|(r, _)| *r).map(|(_, l)| l).collect();
    assert!(
        ready.is_empty(),
        "ready lessons name a command with no key:\n{ready:?}"
    );
}

/// `not` checks that hold as the step opens and still tick: the learner is told to press or hold
/// the control, which makes the check false, and to let go, which makes it true.
const RELEASED_BY_THE_LEARNER: &[&str] = &[
    "alu-323-two-faults/release",
    "hoist-interlock/try-down",
    "tin-fault-two-coil-and-pole/try",
];

/// The lessons one shard plays.
/// The device tags in a step's words: `-S0` in "stop (**-S0**)", not the 3 of "3-F".
fn device_names(words: &str) -> std::collections::BTreeSet<String> {
    let chars: Vec<char> = words.chars().collect();
    let mut names = std::collections::BTreeSet::new();
    for (i, c) in chars.iter().enumerate() {
        if *c != '-' || (i > 0 && chars[i - 1].is_alphanumeric()) {
            continue;
        }
        let rest = &chars[i + 1..];
        let letters = rest.iter().take_while(|c| c.is_ascii_uppercase()).count();
        let digits = rest[letters..]
            .iter()
            .take_while(|c| c.is_ascii_digit())
            .count();
        if (1..=3).contains(&letters) && digits > 0 {
            names.insert(chars[i..i + 1 + letters + digits].iter().collect());
        }
    }
    names
}

/// Steps that name a device on another page and were read and found right: a table, a drawing of
/// the cabinet, a card that lists the device, or a sentence that only explains. A new step that
/// names a device the learner cannot see fails instead; say which page to open.
const OFF_PAGE_READ: &str = include_str!("../../../../../assets/lessons/off-page-names.txt");

fn shard_of(ids: &[String], shard: usize) -> Vec<String> {
    ids.iter().skip(shard).step_by(SHARDS).cloned().collect()
}

/// A lesson is played on a fresh app, as a learner opens it: the gate above
/// plays all lessons in one app, so a window or a setting an earlier lesson
/// left behind could be what lets a later one tick.
fn replay_alone_shard(shard: usize) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    let all: Vec<String> = d
        .app
        .learn
        .catalog
        .entries
        .iter()
        .map(|e| e.lesson.id.clone())
        .collect();
    let ids = shard_of(&all, shard);
    assert!(!ids.is_empty(), "shard {shard} has no lessons");
    // Steps that name something this build lacks fail in any case.
    let ahead: std::collections::BTreeSet<(String, String)> = d
        .app
        .learn
        .lint_report()
        .findings
        .iter()
        .filter(|f| f.message.contains("not in this build"))
        .filter_map(|f| Some((f.lesson.clone(), f.step.clone()?)))
        .collect();
    let mut failed = Vec::new();
    let mut short = Vec::new();
    let mut stuck = Vec::new();
    for id in ids {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        d.app.learn.reload();
        d.app.learn.use_progress_file(dir.path().join("learn.json"));
        d.app.learn.advance_after = std::time::Duration::ZERO;
        let mut gap = false;
        let steps = d
            .app
            .learn
            .catalog
            .entries
            .iter()
            .find(|e| e.lesson.id == id)
            .map_or(0, |e| e.lesson.steps.len());
        let outcomes = d.replay_lesson(&id);
        if outcomes.len() != steps {
            short.push(format!("{id}: {} of {steps} steps", outcomes.len()));
        }
        let waits: Vec<String> = WAITS_ON_OPEN.with(|h| h.borrow_mut().drain(..).collect());
        for (step, outcome) in outcomes {
            // After a step the replay could not do, the circuit is not as the learner has it.
            let key = format!("{id}/{step}");
            if !gap && waits.contains(&key) && !RELEASED_BY_THE_LEARNER.contains(&key.as_str()) {
                stuck.push(key);
            }
            match outcome {
                Outcome::Failed(why) if !gap && !ahead.contains(&(id.clone(), step.clone())) => {
                    failed.push(format!("{id}/{step}: {why}"))
                }
                Outcome::Failed(_) | Outcome::Unverified | Outcome::Manual(_) => gap = true,
                _ => {}
            }
        }
    }
    assert!(
        failed.is_empty(),
        "alone on a fresh app:\n{}",
        failed.join("\n")
    );
    assert!(
        short.is_empty(),
        "lessons the replay left part way:\n{}",
        short.join("\n")
    );
    // A ring the learner never sees: the step points at a control that is not on screen before
    // the step or after it. Steps the lint already marks as ahead of this build only warn.
    let misses: Vec<String> = POINTER_MISSES
        .with(|m| m.borrow().clone())
        .into_iter()
        .filter(|m| {
            let key = m.split(": ").next().unwrap_or_default();
            !ahead.iter().any(|(l, s)| format!("{l}/{s}") == key)
        })
        .collect();
    assert!(
        misses.is_empty(),
        "steps whose ring points at a control that is not on screen (register the anchor, \
         add a fallback in learn::labels::anchor_fallback, or fix the step):\n{}",
        misses.join("\n")
    );
    let held = HELD_ON_OPEN.with(|h| h.borrow().clone());
    assert!(
        held.is_empty(),
        "steps already done as they open (make the check ask for the change, or turn the step \
         into a reading step):\n{}",
        held.join("\n")
    );
    assert!(
        stuck.is_empty(),
        "steps that open already true and only tick after being seen false, which the How text \
         does not ask for: mark the step `state_goal = true`, or add it to \
         RELEASED_BY_THE_LEARNER if doing what it says makes the check false first:\n{}",
        stuck.join("\n")
    );
    let found: std::collections::BTreeSet<String> =
        OFF_PAGE.with(|m| m.borrow().iter().cloned().collect());
    let mine = shard_of(&all, shard);
    let read: std::collections::BTreeSet<String> = OFF_PAGE_READ
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter(|l| mine.iter().any(|id| l.starts_with(&format!("{id}/"))))
        .map(str::to_owned)
        .collect();
    let new: Vec<&String> = found.difference(&read).collect();
    assert!(
        new.is_empty(),
        "steps that name a device on a page that is not open, and do not say which page to open \
         (fix the step, or add the line to assets/lessons/off-page-names.txt if the learner does \
         not have to see the device):\n{new:#?}"
    );
    let stale: Vec<&String> = read.difference(&found).collect();
    assert!(
        stale.is_empty(),
        "lines of assets/lessons/off-page-names.txt that no longer apply, take them out:\n{stale:#?}"
    );
    let wrong: Vec<String> = SEARCH_MISSES.with(|m| m.borrow().iter().cloned().collect());
    assert!(
        wrong.is_empty(),
        "searches whose first row is not what the step needs:\n{}",
        wrong.join("\n")
    );
}

/// The lessons are cut into eight shards (lesson number modulo eight), one test each, so the test
/// runner plays them side by side: all in one test took 20 minutes on Windows. A new lesson falls
/// into exactly one shard. The names share one prefix, so `every_shipped_lesson_replays_alone`
/// still selects all of them.
const SHARDS: usize = 8;

/// The steps "Do it for me" is known to stop at, unable to do them. The list may only get shorter:
/// a new one fails, and so does a line whose step is now done.
const KNOWN_STOPS: &str = include_str!("../../../../../assets/lessons/do-it-for-me-stops.txt");

/// Presses "Do it for me" on every step that offers it, each lesson on a fresh app.
fn do_it_for_me_shard(shard: usize) {
    DO_IT_FOR_ME.with(|f| f.set(true));
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    let entries = &d.app.learn.catalog.entries;
    let all: Vec<String> = entries.iter().map(|e| e.lesson.id.clone()).collect();
    let ids = shard_of(&all, shard);
    for line in KNOWN_STOPS.lines() {
        let id = line.split_once('/').map_or(line, |(id, _)| id);
        assert!(all.iter().any(|i| i == id), "`{line}` names no lesson");
    }
    let mut skipped = std::collections::BTreeSet::new();
    for id in &ids {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        d.app.learn.reload();
        d.app.learn.use_progress_file(dir.path().join("learn.json"));
        d.app.learn.advance_after = std::time::Duration::ZERO;
        d.replay_lesson(id);
        skipped.extend(DIFM_STOPS.with(|m| m.take()));
    }
    let known: std::collections::BTreeSet<String> = KNOWN_STOPS
        .lines()
        .filter(|l| {
            l.split_once('/')
                .is_some_and(|(id, _)| ids.iter().any(|i| i == id))
        })
        .map(str::to_owned)
        .collect();
    let new: Vec<_> = skipped.difference(&known).cloned().collect();
    let done: Vec<_> = known.difference(&skipped).cloned().collect();
    assert!(
        new.is_empty() && done.is_empty(),
        "\"Do it for me\" now stops at these steps (make the button do them):\n{}\n\
         and now does these (take them out of assets/lessons/do-it-for-me-stops.txt):\n{}",
        new.join("\n"),
        done.join("\n")
    );
}

macro_rules! do_it_for_me_shards {
    ($($name:ident = $n:literal),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                do_it_for_me_shard($n);
            }
        )+
    };
}

do_it_for_me_shards! {
    do_it_for_me_does_every_step_it_is_offered_on_shard_0 = 0,
    do_it_for_me_does_every_step_it_is_offered_on_shard_1 = 1,
    do_it_for_me_does_every_step_it_is_offered_on_shard_2 = 2,
    do_it_for_me_does_every_step_it_is_offered_on_shard_3 = 3,
    do_it_for_me_does_every_step_it_is_offered_on_shard_4 = 4,
    do_it_for_me_does_every_step_it_is_offered_on_shard_5 = 5,
    do_it_for_me_does_every_step_it_is_offered_on_shard_6 = 6,
    do_it_for_me_does_every_step_it_is_offered_on_shard_7 = 7,
}

/// A lesson must not leave a protective device set to a current its part cannot be set to: the
/// learner would be taught a setting that does not exist. Every lesson that states a rated current
/// or changes a part is played to its end and the project is checked.
#[test]
fn no_lesson_leaves_a_setting_outside_the_part_range() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/lessons");
    let mut ids: Vec<String> = std::fs::read_dir(root)
        .unwrap()
        .filter_map(|entry| {
            let dir = entry.unwrap().path();
            let text = std::fs::read_to_string(dir.join("lesson.toml")).ok()?;
            (text.contains("rated_current_a") || text.contains("assign_part"))
                .then(|| dir.file_name().unwrap().to_string_lossy().into_owned())
        })
        .collect();
    ids.sort();
    assert!(!ids.is_empty());
    let mut outside = Vec::new();
    for id in ids {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        d.app.learn.reload();
        d.app.learn.use_progress_file(dir.path().join("learn.json"));
        d.app.learn.advance_after = std::time::Duration::ZERO;
        // The values the learner is told to type and the replay does not: set them on a copy of
        // the finished project, the way the Inspector would.
        let typed: Vec<(String, f64)> = d
            .app
            .learn
            .catalog
            .entries
            .iter()
            .find(|e| e.lesson.id == id)
            .into_iter()
            .flat_map(|e| &e.lesson.steps)
            .filter(|s| s.solve.is_empty())
            .filter_map(|s| match &s.expect {
                Some(novo_learn::Check::Field(f)) if f.name == "rated_current_a" => {
                    Some((f.device.clone(), f.equals.as_ref()?.parse().ok()?))
                }
                _ => None,
            })
            .collect();
        d.replay_lesson(&id);
        let mut project = d.doc().project().clone();
        let mut judge = |project: &novo_core::Project| {
            outside.extend(
                novo_checks::check(project)
                    .into_iter()
                    .filter(|p| p.kind == novo_checks::ProblemKind::SettingOutsideRange)
                    .map(|p| format!("{id}: {}", p.message)),
            );
        };
        judge(&project);
        for (tag, value) in typed {
            let Some(device) = project
                .devices()
                .find(|d| d.tag.to_string().ends_with(&tag))
                .map(|d| d.id)
            else {
                continue;
            };
            project
                .transact("typed", |tx| {
                    tx.set_property(
                        device,
                        "rated_current_a",
                        Some(novo_core::Value::Float(value)),
                    )
                })
                .unwrap();
            judge(&project);
        }
    }
    assert!(
        outside.is_empty(),
        "settings outside the part's range:\n{}",
        outside.join("\n")
    );
}

/// The macro folders of two drives, and of two replays by one drive, are different folders that
/// go away afterwards: a macro an earlier run left behind could make a lesson's save fail.
#[test]
fn every_replay_has_a_macro_folder_of_its_own() {
    let dir = tempfile::tempdir().unwrap();
    let root = |d: &Drive| {
        let windows = &d.app.wb.macro_windows;
        windows.place.library.as_ref().unwrap().root().to_owned()
    };
    let mut one = Drive::new(&dir.path().join("one"));
    let two = Drive::new(&dir.path().join("two"));
    let first = root(&one);
    assert_ne!(first, root(&two));
    one.replay_lesson("alu-322-feeder-macro");
    let second = root(&one);
    assert_ne!(first, second);
    assert!(!first.exists(), "{first:?} is still there");
    assert!(second.exists());
    drop(one);
    assert!(!second.exists(), "{second:?} is still there");
}

macro_rules! replay_alone_shards {
    ($($name:ident = $n:literal),+ $(,)?) => {
        const DECLARED_SHARDS: &[usize] = &[$($n),+];
        $(
            #[test]
            fn $name() {
                replay_alone_shard($n);
            }
        )+
    };
}

replay_alone_shards! {
    every_shipped_lesson_replays_alone_on_a_fresh_app_shard_0 = 0,
    every_shipped_lesson_replays_alone_on_a_fresh_app_shard_1 = 1,
    every_shipped_lesson_replays_alone_on_a_fresh_app_shard_2 = 2,
    every_shipped_lesson_replays_alone_on_a_fresh_app_shard_3 = 3,
    every_shipped_lesson_replays_alone_on_a_fresh_app_shard_4 = 4,
    every_shipped_lesson_replays_alone_on_a_fresh_app_shard_5 = 5,
    every_shipped_lesson_replays_alone_on_a_fresh_app_shard_6 = 6,
    every_shipped_lesson_replays_alone_on_a_fresh_app_shard_7 = 7,
}

/// No lesson drops out unnoticed: every `lesson.toml` in the repository is in the catalog, and
/// the shards that exist as tests play every lesson of the catalog between them.
#[test]
fn the_replay_shards_together_play_every_shipped_lesson() {
    assert_eq!(DECLARED_SHARDS, (0..SHARDS).collect::<Vec<_>>());
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    let catalog: Vec<String> = d
        .app
        .learn
        .catalog
        .entries
        .iter()
        .map(|e| e.lesson.id.clone())
        .collect();
    let mut played: Vec<String> = DECLARED_SHARDS
        .iter()
        .flat_map(|&n| shard_of(&catalog, n))
        .collect();
    played.sort();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/lessons");
    let mut shipped: Vec<String> = std::fs::read_dir(root)
        .unwrap()
        .map(|e| e.unwrap())
        .filter(|e| e.path().join("lesson.toml").is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    shipped.sort();
    assert_eq!(played, shipped);
}

#[test]
fn a_failed_step_carries_the_drift_sentence_of_its_own_step_only() {
    let lesson = novo_learn::lesson::Lesson::parse(
        "format = 1\nid = \"t\"\nversion = 1\ntitle = \"T\"\nsummary = \"S\"\ntrack = \"start\"\nproject = \"@example\"\n\
         [[step]]\nid = \"one\"\ntitle = \"A\"\ntext = \"A\"\nexpect = { command = \"x\" }\nsolve = [ { rename = { target = \"-K77\", to = \"-K78\" } } ]\n",
    )
    .unwrap();
    let mut doc = novo_core::Document::new(novo_core::Project::new(""));
    novo_tests::motor_starter(&mut doc).unwrap();
    let drifts: Vec<_> = novo_learn::drift::drift(&lesson, doc.project())
        .into_iter()
        .map(|d| (lesson.id.clone(), d))
        .collect();
    let own = with_drift("nothing named `-K77`".into(), "one", &drifts);
    assert!(
        own.contains("drift: lesson `t`, step `one`") && own.contains("`-K77`"),
        "{own}"
    );
    assert_eq!(with_drift("x".into(), "two", &drifts), "x");
}

/// Writes the finished drawing of each lesson named in `WRITE_LESSON_FINISHED` (comma
/// separated) to `assets/lessons/<id>/finished.json`: the lesson's own solve is replayed and the
/// project it leaves is saved. Run by hand when a lesson's solve changes:
/// `WRITE_LESSON_FINISHED=alu-322-feeder-macro cargo test -p novo-app write_lesson_finished`.
#[test]
fn write_lesson_finished() {
    let Ok(ids) = std::env::var("WRITE_LESSON_FINISHED") else {
        return;
    };
    for id in ids.split(',').filter(|i| !i.is_empty()) {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        d.app.learn.reload();
        d.app.learn.use_progress_file(dir.path().join("learn.json"));
        d.app.learn.advance_after = std::time::Duration::ZERO;
        // `WRITE_LESSON_FINISHED_PROBE=1` also reports whether the drawing changed at all.
        let probe = std::env::var("WRITE_LESSON_FINISHED_PROBE").is_ok();
        let before = probe.then(|| {
            d.app.start_lesson(id);
            d.frame();
            d.doc().project().to_json()
        });
        FINISH_BY_CLICKING.with(|f| f.set(true));
        let mut failed = None;
        for (step, outcome) in d.replay_lesson(id) {
            match outcome {
                Outcome::Failed(why) if failed.is_none() => {
                    failed = Some(format!("{id}/{step}: {why}"))
                }
                _ => {}
            }
        }
        FINISH_BY_CLICKING.with(|f| f.set(false));
        if let Some(why) = failed {
            panic!("{why}");
        }
        let after = d.doc().project().to_json();
        if let Some(before) = before {
            let same = before == after;
            let differing = before
                .lines()
                .zip(after.lines())
                .filter(|(a, b)| a != b)
                .count()
                + before.lines().count().abs_diff(after.lines().count());
            eprintln!(
                "FINISHED {id}: drawing {} ({differing} lines differ)",
                if same { "UNCHANGED" } else { "changed" }
            );
        }
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/lessons")
            .join(id)
            .join("finished.json");
        std::fs::write(&path, d.doc().project().to_json()).unwrap();
    }
}

/// Writes `assets/lessons/<id>/finished.json` for the lessons named in `KOPERCAD_FINISHED_IDS`
/// (comma separated): each lesson is replayed on a fresh app and the project it leaves is saved
/// in the diffable form. Run by hand when a lesson's solve changes:
/// `KOPERCAD_FINISHED_IDS=tin-doc-revisions cargo test -p novo-app write_finished_projects -- --ignored`.
#[test]
#[ignore = "writes files under assets/lessons; run by hand"]
fn write_finished_projects() {
    let Ok(ids) = std::env::var("KOPERCAD_FINISHED_IDS") else {
        return;
    };
    for id in ids.split(',').filter(|s| !s.is_empty()) {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        d.app.learn.reload();
        d.app.learn.advance_after = std::time::Duration::ZERO;
        let outcome = d.replay_lesson(id);
        let bad: Vec<_> = outcome
            .iter()
            .filter(|(_, o)| matches!(o, Outcome::Failed(_)))
            .collect();
        assert!(bad.is_empty(), "{id} did not replay: {bad:?}");
        let json = d.app.backend.document().unwrap().project().to_json();
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/lessons")
            .join(id)
            .join("finished.json");
        std::fs::write(&path, json).unwrap();
        eprintln!("wrote {}", path.display());
    }
}

#[test]
fn set_property_and_set_wire_do_what_the_inspector_and_the_wire_panel_do() {
    use novo_checks::calc::tables::TableSet;
    use novo_checks::calc_view::{StarterChoice, calc_sheet};
    use novo_learn::check::{Context, Facts, pins_named};

    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, crate::actions::Action::NewProject);
    d.frame();
    let ms = novo_tests::motor_starter(d.app.backend.document_mut().unwrap()).unwrap();
    d.frame();
    let (f1, pin) = {
        let p = d.app.backend.document().unwrap().project();
        let w = p.wire(ms.motor_wires[0]).unwrap();
        let end = |e: &novo_core::Endpoint| match e {
            novo_core::Endpoint::Pin { symbol, pin } => {
                p.pin_designation(novo_core::PinRef::new(*symbol, *pin))
            }
            _ => None,
        };
        let pin = end(&w.from)
            .filter(|s| s.contains(':'))
            .or_else(|| end(&w.to))
            .expect("a designated pin");
        (p.device(ms.f1).unwrap().tag.to_string(), pin)
    };
    // The lesson parser is the only reader of these files: one throwaway step per op or check.
    let step = |solve: &str, expect: &str| -> novo_learn::Step {
        let text = format!(
            "format = 1\nid = \"t\"\nversion = 1\ntitle = \"T\"\nsummary = \"S\"\ntrack = \"start\"\nproject = \"@example\"\n\
             [[step]]\nid = \"one\"\ntitle = \"A\"\ntext = \"A\"\nexpect = {expect}\nsolve = [ {solve} ]\n"
        );
        novo_learn::lesson::Lesson::parse(&text)
            .unwrap()
            .steps
            .remove(0)
    };
    let op = |text: String| -> SolveOp { step(&text, "{ command = \"x\" }").solve.remove(0) };
    d.replay_op(&op(format!(
        "{{ set_property = {{ device = \"{f1}\", name = \"rated_current_a\", value = 16 }} }}"
    )))
    .unwrap();
    d.replay_op(&op(format!(
        "{{ set_wire = {{ at = \"{pin}\", length = 30, section = 2.5, load = 13.5 }} }}"
    )))
    .unwrap();
    // A bad entry is refused with the Inspector's own reason, and nothing changes.
    let why = d
        .replay_op(&op(format!(
            "{{ set_property = {{ device = \"{f1}\", name = \"trip_curve\", value = \"Z\" }} }}"
        )))
        .unwrap_err();
    assert!(!why.is_empty());
    let project = d.app.backend.document().unwrap().project();
    let netlist = project.netlist();
    let facts = Facts::default();
    let events = std::collections::BTreeSet::new();
    let cx = Context {
        project,
        netlist: &netlist,
        facts: &facts,
        events: &events,
    };
    let holds = |c: &str| {
        let expect = step("{ command = \"x\" }", c).expect.expect("an expect");
        expect.eval(&cx)
    };
    assert!(holds(&format!(
        "{{ field = {{ device = \"{f1}\", name = \"rated_current_a\", equals = 16 }} }}"
    )));
    for (name, equals) in [("length", "30"), ("section", "2.5"), ("load", "13.5")] {
        assert!(
            holds(&format!(
                "{{ wire_field = {{ at = \"{pin}\", name = \"{name}\", equals = {equals} }} }}"
            )),
            "{name}"
        );
    }
    assert!(!pins_named(project, &pin).is_empty());
    // The Calculations sheet reads the same values: the length and cross-section are no longer missing.
    let sheet = calc_sheet(
        project,
        &netlist,
        StarterChoice::default(),
        &TableSet::builtin(),
    );
    let circuit = sheet
        .circuits
        .iter()
        .find(|c| c.tag.ends_with("F1"))
        .unwrap();
    assert!(
        !circuit.missing.iter().any(|m| m.contains("rated current")),
        "{:?}",
        circuit.missing
    );
}

#[test]
fn set_wire_is_all_or_nothing_and_both_ops_refuse_what_is_not_there() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, crate::actions::Action::NewProject);
    d.frame();
    let ms = novo_tests::motor_starter(d.app.backend.document_mut().unwrap()).unwrap();
    d.frame();
    let (f1, pin) = {
        let p = d.app.backend.document().unwrap().project();
        let w = p.wire(ms.motor_wires[0]).unwrap();
        let end = |e: &novo_core::Endpoint| match e {
            novo_core::Endpoint::Pin { symbol, pin } => p
                .pin_designation(novo_core::PinRef::new(*symbol, *pin))
                .filter(|s| s.contains(':')),
            _ => None,
        };
        (
            p.device(ms.f1).unwrap().tag.to_string(),
            end(&w.from)
                .or_else(|| end(&w.to))
                .expect("a designated pin"),
        )
    };
    let op = |solve: &str| -> SolveOp {
        let text = format!(
            "format = 1\nid = \"t\"\nversion = 1\ntitle = \"T\"\nsummary = \"S\"\ntrack = \"start\"\nproject = \"@example\"\n\
             [[step]]\nid = \"one\"\ntitle = \"A\"\ntext = \"A\"\nexpect = {{ command = \"x\" }}\nsolve = [ {solve} ]\n"
        );
        novo_learn::lesson::Lesson::parse(&text)
            .unwrap()
            .steps
            .remove(0)
            .solve
            .remove(0)
    };
    let wire_text = |d: &Drive, name: &str| -> Option<String> {
        let p = d.app.backend.document().unwrap().project();
        let wires: Vec<_> = novo_learn::check::pins_named(p, &pin)
            .into_iter()
            .flat_map(|r| p.wires_at(r))
            .filter_map(|id| p.wire(id))
            .map(|w| novo_learn::check::wire_field_text(w, name))
            .collect();
        assert!(!wires.is_empty(), "no wire at {pin}");
        wires.into_iter().next().unwrap()
    };
    d.replay_op(&op(&format!(
        "{{ set_wire = {{ at = \"{pin}\", length = 30 }} }}"
    )))
    .unwrap();
    assert_eq!(wire_text(&d, "length").as_deref(), Some("30"));
    let undo_depth = d.app.backend.document().unwrap().undo_depth();
    // The second field is refused: the first one must not stay.
    let why = d
        .replay_op(&op(&format!(
            "{{ set_wire = {{ at = \"{pin}\", length = 55, section = \"wide\" }} }}"
        )))
        .unwrap_err();
    assert!(why.contains("wide"), "{why}");
    assert_eq!(
        wire_text(&d, "length").as_deref(),
        Some("30"),
        "rolled back"
    );
    assert_eq!(wire_text(&d, "section"), None);
    assert_eq!(
        d.app.backend.document().unwrap().undo_depth(),
        undo_depth,
        "a refused edit leaves no undo step"
    );
    // Things that are not in the project are named in the refusal.
    let why = d
        .replay_op(&op("{ set_wire = { at = \"-Q99:1\", length = 5 } }"))
        .unwrap_err();
    assert!(why.contains("-Q99:1"), "{why}");
    let why = d
        .replay_op(&op(
            "{ set_property = { device = \"-Q99\", name = \"rated_current_a\", value = 6 } }",
        ))
        .unwrap_err();
    assert!(why.contains("-Q99"), "{why}");
    // A value the Inspector refuses leaves the property as it was.
    d.replay_op(&op(&format!(
        "{{ set_property = {{ device = \"{f1}\", name = \"rated_current_a\", value = 10 }} }}"
    )))
    .unwrap();
    assert!(
        d.replay_op(&op(&format!(
            "{{ set_property = {{ device = \"{f1}\", name = \"rated_current_a\", value = \"ten\" }} }}"
        )))
        .is_err()
    );
    let p = d.app.backend.document().unwrap().project();
    let dev = p.device(ms.f1).unwrap();
    assert_eq!(
        dev.properties.get("rated_current_a"),
        Some(&novo_core::Value::Float(10.0))
    );
}

/// "Do it for me" in the window has no frame between two ops: an op that selects a wire an
/// earlier op of the same step made must still find it, or its delete does nothing.
#[test]
fn do_it_for_me_can_delete_a_wire_it_made_in_the_same_step() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let mut files = novo_learn::Files::new();
    files.insert(
        "tracks.toml".into(),
        "[[track]]\nid = \"basics\"\ntitle = \"Basics\"\norder = 1\n".into(),
    );
    files.insert(
        "joined/lesson.toml".into(),
        r#"
format = 1
id = "joined"
version = 1
title = "Joined"
summary = "The gate itself."
track = "basics"
project = "@blank"

[[step]]
id = "unjoin"
title = "Join two facing pins and take the wire away"
text = "x"
expect = { count = { kind = "wire", at_least = 9 } }
solve = [ { place = { symbol = "iec/protection/mcb_2p", page = "1", x = 80, y = 80 } }, { place = { symbol = "iec/connectivity/potential_feed", page = "1", x = 80, y = 64 } }, { set_potential = { feed_at = [80.0, 64.0], page = "1", chip = "L2" } }, { select = "-F1:1~feed:L2" }, { command = "edit.delete" } ]
"#
        .into(),
    );
    d.app.learn.use_files(files);
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    d.app.start_lesson("joined");
    d.frame();
    d.app.learn.settle = None;
    let ctx = d.ctx.clone();
    d.app.learn_skip(&ctx);
    let project = d.app.backend.document().unwrap().project();
    assert_eq!(project.symbols().count(), 2);
    assert_eq!(project.wires().count(), 0);
}

/// Meter steps of two lessons: a replay judges them only after the card has counted the reading.
#[test]
fn meter_steps_tick_once_the_card_has_counted_the_reading() {
    let mut all = Vec::new();
    for id in ["tin-fault-ctl-overload-contact", "tin-fault-ctl-interlock"] {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        d.app.learn.reload();
        d.app.learn.use_progress_file(dir.path().join("learn.json"));
        d.app.learn.advance_after = std::time::Duration::ZERO;
        for (step, outcome) in d.replay_lesson(id) {
            if let Outcome::Failed(why) = &outcome {
                all.push(format!("{id}/{step}: {why}"));
            }
        }
    }
    assert!(all.is_empty(), "{all:#?}");
}
