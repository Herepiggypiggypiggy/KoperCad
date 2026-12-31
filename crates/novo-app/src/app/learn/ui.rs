//! What a lesson looks like on screen: the card at the bottom right of the
//! canvas, the pointer ring and notes over the control or the spot a step is
//! about, and the Learn window.
//!
//! The card never takes a key and never blocks input. Words come from the
//! lesson files and `ui.toml`; nothing a person reads is typed here.

use eframe::egui;
use novo_learn::{Demo, Phase, Span, Target, glue, parse_markup};
use novo_theme::icons;
use novo_theme::widgets::{icon_button, section_label};

use crate::app::NovoApp;
use crate::app::learn::Move;
use crate::app::state::TOP_BAR;

/// What a press on the card asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
enum CardAction {
    Move(Move),
    ShowMe,
    StopDemo,
    Restart,
    ConfirmRestart,
    CancelRestart,
    Close,
    /// The level page with the lesson's course selected, from the finished card.
    Overview,
    /// The Learn window, at this lesson's topic.
    Contents,
    Open(String),
    Hint,
    Predict(usize),
    /// After a wrong answer: a misclick can be put right.
    PredictAgain,
    OpenFinished,
    BackToMine,
    /// Back to a skipped step, from the Done card (B5-42).
    GoToStep(usize),
    /// The learner's own note on the open step, as typed.
    Note(String),
}

/// The card's words for one frame, copied out so drawing needs no borrow.
pub(in crate::app) struct Card {
    header: String,
    /// "2 of 14": kept whole when a long title is cut.
    counter: String,
    step_title: String,
    step_key: String,
    /// The learner's own note on this step.
    note: String,
    text: String,
    /// The author's numbered instructions (`how`), with markup.
    steps: Vec<String>,
    /// The control the step waits for a click on is greyed out right now.
    greyed: bool,
    /// Steps done of the lesson, 0 to 1, for the bar under the header.
    fraction: f32,
    ticked: bool,
    /// The step was already done when it opened: the card says the tick is not for something
    /// the person just did.
    held_on_open: bool,
    /// When this step was ticked, while it is still on screen since and is of the kind the
    /// card once moved on from by itself. The app does nothing with it; QA walk scripts that
    /// ask for it click Next for it ([`crate::control::CardTick`]).
    tick_since: Option<std::time::Instant>,
    pub(in crate::app) finished: bool,
    /// The lesson is in a course, or is a level's capstone: the finished card leads there.
    has_overview: bool,
    can_next: bool,
    first: bool,
    show_me: bool,
    /// The how-to lines of the demonstration, and the one being done.
    how: Vec<(String, bool)>,
    /// A demonstration is on show (playing, or settled on its markers).
    demo_on: bool,
    pub(in crate::app) next_lessons: Vec<(String, String)>,
    /// This lesson ends its course: the line that says so.
    course_done: Option<String>,
    /// The first lesson of the course that follows, with its button text.
    next_course: Option<(String, String)>,
    /// Finished with steps skipped: their index and title.
    skipped: Vec<(usize, String)>,
    /// A challenge: the goal is stated, the way is not.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::app) challenge: bool,
    /// "Solved" (or "Shown, not solved") belongs at the end: the lesson set a problem to solve.
    verdict: bool,
    /// The hints the learner has opened, and how many there are.
    pub(in crate::app) hints_open: Vec<String>,
    pub(in crate::app) hints_total: usize,
    /// A prediction question: the options, the one chosen, the right one and
    /// the reason, shown once chosen.
    pub(in crate::app) predict: Option<PredictView>,
    /// What was wrong, for the end of a challenge, and whether "Do it for
    /// me" did the repair.
    pub(in crate::app) explain: String,
    /// The lesson's one-line summary, shown on the finished card when it has no explanation.
    pub(in crate::app) summary: String,
    pub(in crate::app) helped: bool,
    /// Skip does the step for the learner (it has a `solve`).
    skip_does_it: bool,
    /// "Do it for me" could not do this step and it is not done yet.
    stuck: bool,
    /// The lesson ships a finished drawing and the learner is at its end.
    pub(in crate::app) can_open_finished: bool,
    /// The finished version is on the page and the learner's own drawing is kept.
    pub(in crate::app) viewing_finished: bool,
    words: Words,
}

/// The prediction question of a step as the card shows it.
pub(in crate::app) struct PredictView {
    pub(in crate::app) options: Vec<String>,
    pub(in crate::app) chosen: Option<usize>,
    pub(in crate::app) answer: usize,
    pub(in crate::app) why: String,
    /// The step waits for the right answer (`predicted_right`): a wrong one is not told `why`.
    pub(in crate::app) must_be_right: bool,
    /// What is wrong with the chosen option.
    pub(in crate::app) wrong: Option<String>,
    /// The first answer of this run, and the line that shows it after choosing again.
    pub(in crate::app) first: Option<usize>,
    pub(in crate::app) first_line: Option<String>,
}

impl PredictView {
    /// Whether the explanation goes under the answer. On a step that waits for the right
    /// answer it names that answer, so a wrong one gets only its own note and "Choose again".
    fn shows_why(&self) -> bool {
        !self.must_be_right || self.chosen == Some(self.answer)
    }

    /// The answer that stands: the one chosen now, or the first while choosing again. A right
    /// answer after a wrong one is right (PC2-361).
    fn looks_wrong(&self) -> bool {
        self.chosen.or(self.first).is_some_and(|c| c != self.answer)
    }
}

#[derive(Default)]
struct Words {
    back: String,
    show_me: String,
    how_title: String,
    held_on_open: String,
    replay: String,
    stop: String,
    skip: String,
    do_it: String,
    stuck: String,
    next: String,
    restart: String,
    restart_confirm: String,
    yes_restart: String,
    cancel: String,
    /// Tooltip of the cross: what closing the card does.
    close: String,
    close_tip: String,
    /// The Learn window (all lessons, paths, topics).
    contents: String,
    greyed_note: String,
    drag_tip: String,
    done: String,
    next_lessons: String,
    skipped_steps: String,
    hint: String,
    note: String,
    note_hint: String,
    solved: String,
    predict_right: String,
    predict_wrong: String,
    predict_again: String,
    shown: String,
    open_finished: String,
    course_overview: String,
    back_to_mine: String,
}

/// Seconds after a step change in which "Do it for me" / Skip ignore a click (it was aimed at Next).
const SKIP_GRACE_S: f64 = 0.8;
/// How long a Next is ignored after the card moved on by itself from behind a window or menu:
/// a person who watched the tick and reached for Next needs about this long to see that the step
/// changed (B5-12).
const NEXT_GRACE_S: f64 = 1.5;

fn card_rect_id() -> egui::Id {
    egui::Id::new("learn_card_rect")
}

impl NovoApp {
    /// The row of the Inspector a ring or note of the open step is on, with the step's id.
    fn learn_inspector_target(&self) -> Option<(String, String)> {
        let step = self.learn.run.as_ref().and_then(|run| run.step())?;
        step.point
            .iter()
            .chain(step.note.iter().map(|n| &n.target))
            .filter_map(|t| t.ui.as_ref())
            .find_map(|u| {
                u.ids()
                    .iter()
                    .find_map(|id| id.strip_prefix("inspector.").map(str::to_owned))
            })
            .map(|row| (step.id.clone(), row))
    }

    /// The row of `list` that the open step's `solve` picks, so that a long list can bring it
    /// into view.
    pub(in crate::app) fn learn_wanted_row(&self, list: &str) -> Option<String> {
        let step = self.learn.run.as_ref().and_then(|run| run.step())?;
        step.solve.iter().find_map(|op| match op {
            novo_learn::lesson::SolveOp::ListRow(l) if l.list_row.list == list => {
                Some(l.list_row.row.clone())
            }
            _ => None,
        })
    }

    /// A lesson card is open and its step is not about the Inspector.
    pub(in crate::app) fn learn_wants_quiet_inspector(&self) -> bool {
        self.learn.card_on() && !self.learn.window && self.learn_inspector_target().is_none()
    }

    /// Shift+Enter presses the lesson card's main button: Next, or on a finished card the way
    /// on. Read before any widget, so nothing else takes the press. A field being typed in, an
    /// open menu or a dialog keeps the key.
    pub(in crate::app) fn learn_shortcut(&mut self, ctx: &egui::Context) {
        if !self.learn.card_on()
            || self.learn.window
            || self.learn.confirm_restart
            || ctx.text_edit_focused()
            || egui::Popup::is_any_open(ctx)
            || ctx.memory(|m| m.top_modal_layer()).is_some()
        {
            return;
        }
        // One step per press: a held key repeats, and the repeats are dropped.
        let mut pressed = false;
        ctx.input_mut(|i| {
            i.events.retain(|e| match e {
                egui::Event::Key {
                    key: egui::Key::Enter,
                    pressed: true,
                    repeat,
                    modifiers,
                    ..
                } if modifiers.shift_only() => {
                    pressed |= !repeat;
                    false
                }
                _ => true,
            });
        });
        if !pressed {
            return;
        }
        let Some(run) = self.learn.run.as_ref() else {
            return;
        };
        if run.phase() == Phase::Finished {
            match self.learn_course_of(&run.lesson().id) {
                Some(_) => self.learn_overview(),
                None => self.learn_contents(),
            }
        } else if run.can_advance()
            && self
                .learn
                .auto_advanced_at
                .is_none_or(|at| at.elapsed().as_secs_f64() >= NEXT_GRACE_S)
        {
            self.learn_move(Move::Next);
        }
    }

    /// The lesson card, the pointer and the notes, late in the frame.
    pub(in crate::app) fn learn_overlay(&mut self, ctx: &egui::Context, canvas: egui::Rect) {
        if let Some(id) = self.learn.refocus.take() {
            ctx.memory_mut(|m| m.request_focus(id));
        } else if !ctx.input(|i| i.pointer.any_down() || i.pointer.any_released()) {
            let focused = ctx
                .egui_wants_keyboard_input()
                .then(|| ctx.memory(|m| m.focused()))
                .flatten();
            // A pointer on its way to the card's buttons keeps the box it left: the press
            // there takes the focus before the button answers.
            let on_card = ctx
                .data(|d| d.get_temp::<egui::Rect>(card_rect_id()))
                .zip(ctx.input(|i| i.pointer.latest_pos()))
                .is_some_and(|(rect, at)| rect.contains(at));
            if focused.is_some() || !on_card {
                self.learn.typing_in = focused;
            }
        }
        // While a lesson card is open the Inspector keeps its Calculation inputs folded (RW-57: twenty
        // rows pushed the lower half of the card out of a small window), unless the step points at one.
        let wanted = self.learn_inspector_target();
        let fold = self.learn.card_on() && !self.learn.window && wanted.is_none();
        ctx.data_mut(|d| {
            d.insert_temp(egui::Id::new("learn_folds_calc_inputs"), fold);
            d.insert_temp(egui::Id::new("learn_inputs_target"), wanted);
        });
        if self.learn.window {
            self.learn.cheer = None;
        }
        if !self.learn.card_on() || self.learn.window {
            crate::app::panel::reserve_bottom_right(ctx, 0.0);
            crate::app::panel::reserve_bottom_left(ctx, None);
            return;
        }
        self.pointer(ctx, canvas);
        self.learn_demo_overlay(ctx, canvas);
        self.lesson_log_pane(ctx, canvas);
        self.learn_draw_cheer(ctx, canvas);
        let Some(mut card) = self.card() else {
            return;
        };
        card.greyed = self.learn.run.as_ref().is_some_and(|run| {
            run.phase() == Phase::Active
                && run
                    .step()
                    .and_then(|s| s.expect.as_ref())
                    .is_some_and(|c| click_target_greyed(ctx, c))
        });
        let confirm = self.learn.confirm_restart;
        // A press that began before the step changed belongs to the old step's button: Next,
        // "Do it for me" and Skip share one spot, so its release must not press the new one.
        let frame = ctx.cumulative_frame_nr();
        let now_step = self
            .learn
            .run
            .as_ref()
            .and_then(|r| Some((r.lesson().id.clone(), r.step()?.id.clone())));
        if self.learn.card_step != now_step {
            self.learn.card_step = now_step;
            self.learn.card_step_frame = frame;
            self.learn.card_step_at = std::time::Instant::now();
        }
        if ctx.input(|i| i.pointer.primary_pressed()) {
            self.learn.card_press = Some(frame);
        }
        let stale_press = ctx.input(|i| i.pointer.primary_down() || i.pointer.any_released())
            && self
                .learn
                .card_press
                .is_some_and(|p| p <= self.learn.card_step_frame);
        let mut action = None;
        // In the Cabinet the inspector, which a lesson step opens and reads
        // from, takes the whole right edge: the card parks bottom left, beside
        // the plate, so neither covers the other at 1366x768.
        let side = if self.workspace() == crate::app::workspace::Workspace::Cabinet {
            crate::app::panel::Side::BottomLeft
        } else {
            crate::app::panel::Side::BottomRight
        };
        // Docked, the card asks for the whole strip: next to the Inspector, Live and Defects it keeps at
        // least the larger share, so its text and the Next, Skip
        // and Show me buttons stay on screen (a person's own height stays).
        crate::app::panel_dock::open_tall(ctx, "lesson_card");
        // The stack gives the pane this step works in its room first (Live's buttons, the PLC text).
        let step = self.learn.run.as_ref().and_then(|r| r.step());
        crate::app::panel_dock::set_lesson_focus(
            ctx,
            step.map(|s| s.id.as_str()),
            step.and_then(super::focus::focus_of_step),
        );
        let card_rect = crate::app::panel::Panel::new(
            "lesson_card",
            self.learn.say("learn"),
            canvas,
            side,
            crate::app::panel::CORNER_CARD_WIDTH,
        )
        .fixed_open()
        .fit()
        .dockable()
        .dock_by_default()
        .show(ctx, |ui| {
            action = self.draw_card(ui, &card, confirm);
        })
        .map_or(egui::Rect::NOTHING, |r| r.response.rect);
        if stale_press && matches!(action, Some(CardAction::Move(_) | CardAction::ShowMe)) {
            action = None;
        }
        // "Do it for me" lands where Next was a moment ago:
        // a click aimed at the old Next must not do the new step for the learner. Skipping waits
        // out a short grace after every step change (a deliberate press comes later than that).
        if matches!(action, Some(CardAction::Move(Move::Skip)))
            && self.learn.card_step_at.elapsed().as_secs_f64() < SKIP_GRACE_S
        {
            action = None;
        }
        // The same for Next, after the card moved on by itself: the press was meant for the step
        // that went away, and Next on the new step would skip it unseen (B5-12).
        if matches!(action, Some(CardAction::Move(Move::Next)))
            && self
                .learn
                .auto_advanced_at
                .is_some_and(|at| at.elapsed().as_secs_f64() < NEXT_GRACE_S)
        {
            action = None;
        }
        self.learn.card_pos = Some(card_rect.center());
        self.learn.card_rect = card_rect;
        if card_rect.is_positive() {
            crate::app::panel::note_lesson_card(ctx, card_rect);
        }
        crate::card_press::note(ctx, card_rect);
        // The inspector and the other right-hand panels keep above the card
        // while it sits in its corner.
        // Docked, the card is a pane of the right strip and reserves nothing.
        let docked = crate::app::panel_dock::slot_of(ctx, "lesson_card").is_some();
        let parked = card_rect.is_finite()
            && !docked
            && side == crate::app::panel::Side::BottomRight
            && !crate::app::panel::is_moved(ctx, crate::app::panel::id("lesson_card"));
        crate::app::panel::reserve_bottom_right(
            ctx,
            if parked {
                card_rect.height() + crate::app::panel::MARGIN
            } else {
                0.0
            },
        );
        // Dialogs open right of a card parked at the left, not over it.
        let parked_left = card_rect.is_finite()
            && !docked
            && side == crate::app::panel::Side::BottomLeft
            && !crate::app::panel::is_moved(ctx, crate::app::panel::id("lesson_card"));
        ctx.data_mut(|d| d.insert_temp(card_rect_id(), card_rect));
        crate::app::panel::reserve_bottom_left(
            ctx,
            parked_left.then_some(card_rect.max.x + crate::app::panel::MARGIN),
        );
        match action {
            Some(CardAction::Move(Move::Skip)) => {
                // As for Next below, so that what the hand types reaches the box.
                self.learn.refocus = self.learn.typing_in;
                self.learn_skip(ctx);
            }
            Some(CardAction::Move(how)) => {
                // The press on the card took the cursor out of the box it was in
                // (a form the last step opened): give it back.
                // Next frame: this one still reads the click as one outside the box.
                let typing_in = self.learn.typing_in;
                if let Some(id) = typing_in {
                    self.learn.refocus = Some(id);
                    ctx.request_repaint();
                }
                self.learn_move(how);
                // F2, Delete and the other drawing keys work straight after Next or Back.
                if typing_in.is_none()
                    && let Some(view) = self.canvas.schematic()
                {
                    view.take_keyboard();
                }
            }
            Some(CardAction::ShowMe) => self.learn_show_me(),
            Some(CardAction::StopDemo) => self.learn_stop_demo(),
            Some(CardAction::Restart) => self.learn_restart_pressed(),
            Some(CardAction::ConfirmRestart) => {
                self.learn.confirm_restart = false;
                self.learn_restart();
            }
            Some(CardAction::CancelRestart) => self.learn.confirm_restart = false,
            Some(CardAction::Close) => self.learn.hidden = true,
            Some(CardAction::Contents) => self.learn_contents(),
            Some(CardAction::Overview) => self.learn_overview(),
            Some(CardAction::GoToStep(index)) => self.learn_back_to(index),
            Some(CardAction::Note(text)) => self.learn_set_note(&text),
            Some(CardAction::Open(id)) => self.start_lesson(&id),
            Some(CardAction::Hint) => self.learn_open_hint(),
            Some(CardAction::Predict(choice)) => {
                let _ = self.learn_predict(choice);
            }
            Some(CardAction::PredictAgain) => self.learn.predicted = None,
            Some(CardAction::OpenFinished) => {
                self.learn_open_finished_asking();
            }
            Some(CardAction::BackToMine) => {
                self.learn_back_to_my_work();
            }
            None => {}
        }
    }

    /// The open card's header line (what the title bar says).
    #[cfg(test)]
    pub(in crate::app) fn card_header(&self) -> Option<String> {
        self.card().map(|c| c.header)
    }

    /// The card's "Open finished version". A drawing with unsaved changes is asked about first,
    /// as for any other project that replaces it, except the lesson's own scratch drawing: that
    /// one is kept on the card ("Back to my work"), so nothing is lost and nothing to save.
    pub(in crate::app) fn learn_open_finished_asking(&mut self) {
        if self.learn_on_scratch() || !self.leave_later(super::super::Leaving::Finished) {
            self.learn_open_finished();
        }
    }

    pub(in crate::app) fn card(&self) -> Option<Card> {
        let run = self.learn.run.as_ref()?;
        let lang = self.learn.lang;
        let lesson = run.lesson();
        let say = |key: &str| self.learn.say(key);
        let (behind, total) = run.progress();
        let words = Words {
            back: say("back"),
            show_me: say("show_me"),
            how_title: say("how_title"),
            held_on_open: say("held_on_open"),
            replay: say("demo_replay"),
            stop: say("demo_stop"),
            skip: say("skip_step"),
            do_it: say("do_it_for_me"),
            stuck: say("do_it_stuck"),
            next: say("next"),
            restart: say("restart_lesson"),
            restart_confirm: say("restart_confirm"),
            yes_restart: say("yes_restart"),
            cancel: say("cancel"),
            close: say("close"),
            close_tip: say("close_tip"),
            contents: say("contents"),
            greyed_note: say("greyed_note"),
            drag_tip: say("drag_tip"),
            done: say("done"),
            next_lessons: say("next_lessons"),
            skipped_steps: say("skipped_steps"),
            hint: say("hint"),
            note: say("card_note"),
            note_hint: say("card_note_hint"),
            solved: say("challenge_solved"),
            predict_right: say("predict_right"),
            predict_wrong: say("predict_wrong"),
            predict_again: say("predict_again"),
            shown: say("challenge_shown"),
            open_finished: say("open_finished"),
            course_overview: say("course_overview"),
            back_to_mine: say("back_to_mine"),
        };
        let n = (run.index() + 1).min(total).to_string();
        let challenge = lesson.kind == novo_learn::Kind::Challenge;
        // "Fix it" says there is a fault: not while the lesson hides one to be found, and not
        // after it is repaired either (the header must not change halfway through the lesson).
        let plants = lesson.steps.iter().any(|s| !s.plant.is_empty());
        let title = if challenge && !plants && !self.wb.live.defects.any_masked() {
            format!("{} · {}", say("fix_it"), lesson.title(lang))
        } else {
            lesson.title(lang).to_owned()
        };
        let counter = self
            .learn
            .say_with("step_of", &[("n", &n), ("total", &total.to_string())]);
        let header = title;
        let finished = run.phase() == Phase::Finished;
        let next_lessons = if finished {
            // The course the lesson is in comes before the lesson's own `next`, which may
            // jump to another course.
            self.learn_next_in_course(&lesson.id)
                .map_or_else(|| lesson.next.clone(), |id| vec![id])
                .iter()
                // Only what the picker lists too: a draft stays out unless drafts are shown.
                .filter_map(|id| {
                    self.learn
                        .catalog
                        .visible(self.learn.show_drafts)
                        .find(|e| &e.lesson.id == id)
                })
                // A lesson already done is not what comes next.
                .filter(|e| {
                    self.learn.progress.standing(&e.lesson) != novo_learn::Standing::Completed
                })
                .map(|e| (e.lesson.id.clone(), e.lesson.title(lang).to_owned()))
                .collect()
        } else {
            Vec::new()
        };
        let (course_done, next_course) = if finished {
            self.learn_course_end(&lesson.id)
        } else {
            (None, None)
        };
        let skipped = if finished {
            lesson
                .steps
                .iter()
                .enumerate()
                .filter(|(_, s)| run.skipped().contains(&s.id))
                .map(|(i, s)| (i, s.title(lang).to_owned()))
                .collect()
        } else {
            Vec::new()
        };
        let step = run.step();
        let stuck = run.phase() != Phase::Ticked && self.learn_here() == self.learn.stuck_on;
        let stuck = stuck && self.learn.stuck_on.is_some() && self.learn.hand.is_none();
        Some(Card {
            header,
            counter,
            step_title: step.map(|s| s.title(lang).to_owned()).unwrap_or_default(),
            text: step.map(|s| s.text(lang).to_owned()).unwrap_or_default(),
            step_key: step
                .map(|s| format!("{}/{}", lesson.id, s.id))
                .unwrap_or_default(),
            note: step
                .and_then(|s| self.learn.progress().note(&lesson.id, &s.id))
                .unwrap_or_default()
                .to_owned(),
            steps: step
                .map(|s| {
                    s.how(lang)
                        .iter()
                        .enumerate()
                        .map(|(i, line)| format!("{}. {line}", i + 1))
                        .collect()
                })
                .unwrap_or_default(),
            greyed: false,
            fraction: if total == 0 {
                0.0
            } else {
                (behind as f32 / total as f32).clamp(0.0, 1.0)
            },
            ticked: run.phase() == Phase::Ticked,
            held_on_open: run.held_on_open(),
            tick_since: self.learn.tick_since(),
            finished,
            has_overview: finished && self.learn_course_of(&lesson.id).is_some(),
            can_next: run.can_advance(),
            first: run.index() == 0,
            show_me: step.is_some_and(|s| {
                s.point.is_some() || !s.note.is_empty() || !Demo::for_step(s).is_empty()
            }),
            how: self.learn_how_lines(),
            demo_on: self.learn.demo.is_some(),
            challenge,
            verdict: challenge || plants,
            hints_open: step
                .map(|s| {
                    let shown = if self.learn.hints_for == s.id {
                        self.learn.hints_shown
                    } else {
                        0
                    };
                    s.hints(lang).iter().take(shown).cloned().collect()
                })
                .unwrap_or_default(),
            hints_total: step.map_or(0, |s| s.hints(lang).len()),
            predict: step.and_then(|s| s.predict.as_ref()).map(|p| PredictView {
                options: p.options(lang).to_vec(),
                chosen: self.learn_predicted(),
                answer: p.answer,
                first: self.learn_first_answer(),
                first_line: self
                    .learn_first_answer()
                    .and_then(|i| p.options(lang).get(i))
                    .map(|o| self.learn.say_with("first_answer", &[("answer", o)])),
                why: p.why(lang).to_owned(),
                must_be_right: matches!(
                    step.and_then(|s| s.expect.as_ref()),
                    Some(novo_learn::Check::PredictedRight(true))
                ),
                wrong: self
                    .learn_predicted()
                    .and_then(|i| p.wrong_note(i, lang))
                    .map(str::to_owned),
            }),
            explain: lesson.explain(lang).to_owned(),
            summary: lesson.summary(lang).to_owned(),
            helped: self.learn.helped || !run.skipped().is_empty(),
            next_lessons,
            course_done,
            next_course,
            skipped,
            skip_does_it: !stuck && step.is_some_and(|s| !s.solve.is_empty() && s.manual.is_none()),
            stuck,
            can_open_finished: (finished || run.index() + 1 >= total)
                && self
                    .learn
                    .catalog
                    .get(&lesson.id)
                    .is_some_and(|e| e.finished.is_some()),
            viewing_finished: self.learn.my_work.is_some(),
            words,
        })
    }

    fn draw_card(&self, ui: &mut egui::Ui, card: &Card, confirm: bool) -> Option<CardAction> {
        let mut action = None;
        let mut stuck = None;
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // The two ways off the card, always in the same place: the
                // cross hides it (the lesson waits), the list opens all lessons.
                if named_icon(ui, icons::X, &card.words.close, &card.words.close_tip).clicked() {
                    action = Some(CardAction::Close);
                }
                // A finished card without a course has its own "All lessons" button below.
                if (!card.finished || card.has_overview)
                    && named_icon(
                        ui,
                        icons::LIST_BULLETS,
                        &card.words.contents,
                        &card.words.contents,
                    )
                    .clicked()
                {
                    action = Some(CardAction::Contents);
                }
                if !card.finished {
                    ui.weak(&card.counter);
                }
                // The card moves by its body; the grip says so.
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.weak(icons::DOTS_SIX_VERTICAL)
                        .on_hover_text(&card.words.drag_tip);
                });
            });
        });
        // On its own line, wrapped: beside the counter and the two buttons a
        // long lesson name was cut at 1366x768 ("FIX A HOT CABINET: ...").
        ui.horizontal_wrapped(|ui| {
            section_label(ui, &card.header);
        });
        crate::app::learn::suite::progress_bar(ui, card.fraction);
        ui.add_space(4.0);
        if card.finished {
            ui.add_space(2.0);
            ui.label(egui::RichText::new(format!("✓ {}", card.words.done)).strong());
            if card.explain.is_empty() {
                ui.add(egui::Label::new(&card.summary).wrap());
            } else {
                if card.verdict {
                    ui.label(
                        egui::RichText::new(if card.helped {
                            &card.words.shown
                        } else {
                            &card.words.solved
                        })
                        .strong(),
                    );
                }
                self.markup(ui, &card.explain);
            }
            if !card.skipped.is_empty() {
                ui.add_space(4.0);
                ui.weak(&card.words.skipped_steps);
                for (index, title) in &card.skipped {
                    let label = format!("{} {title}", icons::ARROW_COUNTER_CLOCKWISE);
                    if ui.button(label).clicked() {
                        action = Some(CardAction::GoToStep(*index));
                    }
                }
            }
            if let Some(line) = &card.course_done {
                ui.add_space(4.0);
                ui.label(egui::RichText::new(line).strong());
                if let Some((id, label)) = &card.next_course
                    && ui
                        .button(format!("{} {label}", icons::ARROW_RIGHT))
                        .clicked()
                {
                    action = Some(CardAction::Open(id.clone()));
                }
            }
            if !card.next_lessons.is_empty() {
                ui.add_space(4.0);
                ui.weak(&card.words.next_lessons);
                for (id, title) in &card.next_lessons {
                    if ui
                        .button(format!("{} {title}", icons::ARROW_RIGHT))
                        .clicked()
                    {
                        action = Some(CardAction::Open(id.clone()));
                    }
                }
            }
            ui.add_space(4.0);
            // One row of buttons, so the card keeps its buttons in the same
            // places whether the finished drawing is open or not.
            ui.horizontal_wrapped(|ui| {
                let (word, press) = if card.has_overview {
                    (&card.words.course_overview, CardAction::Overview)
                } else {
                    (&card.words.contents, CardAction::Contents)
                };
                let label = format!("{} {word}", icons::LIST_BULLETS);
                if key_button(ui, &label).clicked() {
                    action = Some(press);
                }
                let again = format!("{} {}", icons::ARROW_COUNTER_CLOCKWISE, card.words.restart);
                if ui.button(again).clicked() {
                    action = Some(CardAction::Restart);
                }
                if card.viewing_finished {
                    if ui.button(&card.words.back_to_mine).clicked() {
                        action = Some(CardAction::BackToMine);
                    }
                } else if card.can_open_finished && ui.button(&card.words.open_finished).clicked() {
                    action = Some(CardAction::OpenFinished);
                }
            });
        } else {
            // The way on sits under the header, so a pane squeezed by the others
            // never hides Back, Show me how and Next below the text.
            // Next sits at the right end of this row on every step, greyed until the step allows
            // it, and "Do it for me" / Skip live on a row of their own below it: a card that moves
            // on by itself must never put a button that does the work where Next was.
            // Once the card has scrolled past this row (a quiz brings its feedback into view),
            // the row is drawn again at the top of the card, so Next never leaves the screen.
            let nav_top = ui.cursor().min.y;
            let height_id = egui::Id::new("learn_nav_height");
            let height = ui.data(|d| d.get_temp::<f32>(height_id));
            match height.filter(|_| nav_top < ui.clip_rect().top() - 0.5) {
                Some(height) => {
                    ui.add_space(height);
                    stuck = Some(height);
                }
                None => {
                    nav_row(ui, card, &mut action);
                    let height = ui.cursor().min.y - nav_top;
                    ui.data_mut(|d| d.insert_temp(height_id, height));
                }
            }
            let nav_rect = egui::Rect::from_min_max(
                egui::pos2(ui.max_rect().min.x, nav_top),
                egui::pos2(ui.max_rect().max.x, ui.cursor().min.y),
            );
            ui.add_space(2.0);
            // A wrong answer ticks the step too (the question is asked once), but it must not
            // look right: no green check over "Not quite".
            let wrong = card.predict.as_ref().is_some_and(PredictView::looks_wrong);
            let right = card.ticked && !wrong;
            let mark = if right { "✓" } else { "●" };
            let title = egui::RichText::new(format!("{mark} {}", card.step_title)).strong();
            ui.label(if right {
                title.color(crate::theme::ui_palette().success)
            } else {
                title
            });
            if card.held_on_open {
                ui.label(egui::RichText::new(&card.words.held_on_open).italics());
            }
            self.markup(ui, &card.text);
            if !card.steps.is_empty() {
                ui.add_space(4.0);
                section_label(ui, &card.words.how_title);
                for line in &card.steps {
                    self.markup(ui, line);
                }
            }
            if card.steps.is_empty() && !card.how.is_empty() {
                ui.add_space(4.0);
                section_label(ui, &card.words.how_title);
                for (line, active) in &card.how {
                    let text = egui::RichText::new(line);
                    ui.label(if *active {
                        text.strong().color(crate::theme::ui_palette().accent_hover)
                    } else {
                        text
                    });
                }
            }
            if let Some(predict) = &card.predict {
                ui.add_space(4.0);
                let mut options_rect = egui::Rect::NOTHING;
                for (i, option) in predict.options.iter().enumerate() {
                    let label = if predict.chosen == Some(i) {
                        format!("● {option}")
                    } else {
                        option.clone()
                    };
                    let r = ui.add_enabled(predict.chosen.is_none(), egui::Button::new(label));
                    options_rect = options_rect.union(r.rect);
                    if r.clicked() {
                        action = Some(CardAction::Predict(i));
                    }
                }
                // A squeezed card (Live beside it) used to leave the answers below its fold with
                // no sign they were there: the first time a question shows, the card scrolls the
                // options into view (the person can scroll back up to the text). Never so far
                // that Back and Next leave the card: when both do not fit, Next wins.
                if predict.chosen.is_none() {
                    let key = egui::Id::new(("learn_predict_seen", &card.step_title));
                    if ui.data(|d| d.get_temp::<bool>(key)).is_none() {
                        ui.data_mut(|d| d.insert_temp(key, true));
                        let room = ui.clip_rect().height();
                        if options_rect.max.y - nav_rect.min.y <= room {
                            ui.scroll_to_rect(options_rect, Some(egui::Align::BOTTOM));
                        } else {
                            ui.scroll_to_rect(nav_rect, Some(egui::Align::TOP));
                        }
                    }
                }
                if predict.chosen != predict.first
                    && let Some(line) = &predict.first_line
                {
                    ui.label(line);
                }
                if let Some(chosen) = predict.chosen {
                    ui.add_space(2.0);
                    let feedback_top = ui.cursor().min.y;
                    let right = chosen == predict.answer;
                    let ui_palette = crate::theme::ui_palette();
                    // "Choose again" sits beside the verdict: under a long explanation it was
                    // out of sight on a small screen, and the question looked locked.
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            egui::RichText::new(if right {
                                &card.words.predict_right
                            } else {
                                &card.words.predict_wrong
                            })
                            .strong()
                            .color(if right {
                                ui_palette.success
                            } else {
                                ui_palette.warning
                            }),
                        );
                        if !right && ui.small_button(&card.words.predict_again).clicked() {
                            action = Some(CardAction::PredictAgain);
                        }
                    });
                    if let Some(note) = &predict.wrong {
                        self.markup(ui, note);
                        ui.add_space(3.0);
                    }
                    if predict.shows_why() {
                        self.markup(ui, &predict.why);
                    }
                    // The answer shows its explanation and "Choose again" below the options: a
                    // squeezed card (Live beside it) cut them mid-sentence. Once per answer the
                    // card scrolls to the whole feedback, or to its start when all of it and
                    // the navigation do not fit.
                    let key = egui::Id::new(("learn_feedback_seen", &card.step_title, chosen));
                    if ui.data(|d| d.get_temp::<bool>(key)).is_none() {
                        ui.data_mut(|d| d.insert_temp(key, true));
                        let feedback = egui::Rect::from_min_max(
                            egui::pos2(ui.max_rect().min.x, feedback_top),
                            egui::pos2(ui.max_rect().max.x, ui.cursor().min.y),
                        );
                        // Back and Next stay pinned on top, so they take their part of the room.
                        let room = ui.clip_rect().height() - nav_rect.height();
                        if feedback.height() <= room {
                            ui.scroll_to_rect(feedback, Some(egui::Align::BOTTOM));
                        } else {
                            let mut from_nav = feedback;
                            from_nav.min.y -= nav_rect.height();
                            ui.scroll_to_rect(from_nav, Some(egui::Align::TOP));
                        }
                    }
                }
            }
            if card.hints_open.len() < card.hints_total {
                ui.add_space(4.0);
                let label = format!(
                    "{} ({} / {})",
                    card.words.hint,
                    card.hints_open.len() + 1,
                    card.hints_total
                );
                if ui.button(format!("{} {label}", icons::LIGHTBULB)).clicked() {
                    action = Some(CardAction::Hint);
                }
            }
            for (i, hint) in card.hints_open.iter().enumerate() {
                ui.add_space(4.0);
                section_label(ui, &format!("{} {}", card.words.hint, i + 1));
                self.markup(ui, hint);
            }
            let note_id = egui::Id::new(("lesson_note", &card.step_key));
            let mut note_open = ui
                .data(|d| d.get_temp::<bool>(note_id))
                .unwrap_or(!card.note.is_empty());
            if card.greyed {
                crate::app::window_help::mark(ui, &card.words.greyed_note);
            }
            ui.add_space(2.0);
            if confirm {
                ui.label(&card.words.restart_confirm);
                ui.horizontal(|ui| {
                    if ui.button(&card.words.yes_restart).clicked() {
                        action = Some(CardAction::ConfirmRestart);
                    }
                    if ui.button(&card.words.cancel).clicked() {
                        action = Some(CardAction::CancelRestart);
                    }
                });
            } else {
                ui.horizontal(|ui| {
                    if ui
                        .small_button(format!(
                            "{} {}",
                            icons::ARROW_COUNTER_CLOCKWISE,
                            card.words.restart
                        ))
                        .clicked()
                    {
                        action = Some(CardAction::Restart);
                    }
                    // Beside Restart, so a closed note takes no height from the panes below.
                    if !card.step_key.is_empty()
                        && ui
                            .add(
                                egui::Button::new(&card.words.note)
                                    .small()
                                    .selected(note_open),
                            )
                            .clicked()
                    {
                        note_open = !note_open;
                        ui.data_mut(|d| d.insert_temp(note_id, note_open));
                    }
                });
            }
            if note_open && !card.step_key.is_empty() {
                let mut text = card.note.clone();
                let edit = egui::TextEdit::multiline(&mut text)
                    .desired_rows(2)
                    .desired_width(f32::INFINITY)
                    .char_limit(2000)
                    .hint_text(card.words.note_hint.as_str());
                if ui.add(edit).changed() {
                    action = Some(CardAction::Note(text));
                }
            }
        }
        if card.finished {
            // Its buttons sit in the Done card's row above.
        } else if card.viewing_finished {
            ui.add_space(2.0);
            if ui.button(&card.words.back_to_mine).clicked() {
                action = Some(CardAction::BackToMine);
            }
        } else if card.can_open_finished {
            ui.add_space(2.0);
            if ui.small_button(&card.words.open_finished).clicked() {
                action = Some(CardAction::OpenFinished);
            }
        }
        // Drawn last, so it lies on top of the text scrolled under it and gets the click.
        if let Some(height) = stuck {
            let clip = ui.clip_rect();
            let rect = egui::Rect::from_min_size(
                egui::pos2(ui.max_rect().left(), clip.top()),
                egui::vec2(ui.max_rect().width(), height),
            );
            ui.painter().rect_filled(rect, 0.0, ui.visuals().panel_fill);
            let layout = egui::UiBuilder::new()
                .id_salt("learn_nav_pinned")
                .max_rect(rect);
            ui.scope_builder(layout, |ui| nav_row(ui, card, &mut action));
        }
        action
    }

    /// Step text with its keys, control names and glossary words.
    pub(in crate::app) fn markup(&self, ui: &mut egui::Ui, text: &str) {
        let spans = match parse_markup(text) {
            Ok(spans) => spans,
            Err(e) => {
                crate::app::flags::shell::inline_flag(
                    ui,
                    true,
                    false,
                    "Step text broken",
                    &e.to_string(),
                );
                return;
            }
        };
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
            // A row that holds a name or a key is as high as a line of text, so the lines of a
            // paragraph stand evenly (a row is otherwise as high as a button, with a gap above).
            ui.spacing_mut().interact_size.y = 0.0;
            ui.horizontal_wrapped(|ui| {
                for (span, tail) in &glue(spans) {
                    match span {
                        Span::Text(t) => {
                            ui.label(t);
                        }
                        Span::Bold(t) => {
                            piece(ui, egui::RichText::new(t).strong(), tail, false);
                        }
                        Span::Code(t) => {
                            piece(ui, egui::RichText::new(t).monospace(), tail, false);
                        }
                        Span::Key(command) => {
                            let key = self.learn_key_text(command);
                            // One piece: a key never breaks across two lines (walk F9-5), and
                            // the non-breaking spaces keep its box in front of the text.
                            let key = egui::RichText::new(format!("\u{a0}{key}\u{a0}"))
                                .monospace()
                                .color(crate::theme::ui_palette().accent_hover)
                                .background_color(crate::theme::ui_palette().accent_wash);
                            piece(ui, key, tail, true);
                        }
                        Span::Ui(id) => {
                            let name = crate::app::learn::labels::any_anchor_label(id)
                                .or_else(|| self.learn.labels.get(id).cloned())
                                .unwrap_or_else(|| id.rsplit('.').next().unwrap_or(id).to_owned());
                            piece(ui, egui::RichText::new(name).strong(), tail, true);
                        }
                        Span::Tip(term) => {
                            let tip = self
                                .learn
                                .catalog
                                .glossary
                                .get(term)
                                .map(|t| t.text(self.learn.lang).to_owned());
                            let label = egui::RichText::new(term_words(term)).underline();
                            let response = piece(ui, label, tail, false);
                            if let Some(tip) = tip {
                                response.on_hover_text(tip);
                            }
                        }
                        // The gap between paragraphs is a low row of its own: in a wrapped
                        // row added space goes sideways.
                        Span::Break => {
                            ui.end_row();
                            ui.set_row_height(6.0);
                            ui.end_row();
                        }
                    }
                }
            });
        });
    }

    /// The ring round a pin is small and leans from the pin's end towards its own symbol, or the
    /// other way where the pin's name (one of `texts`) stands on that side: it does not run
    /// through the name (R2B41-4, R2B71-4). `None` for anything that is not a pin.
    fn pin_ring(
        &self,
        target: &Target,
        at: egui::Rect,
        canvas: egui::Rect,
        texts: &[egui::Rect],
    ) -> Option<egui::Rect> {
        if target.ui.is_some() {
            return None;
        }
        let mut whole = target.clone();
        whole.at.as_mut()?.pin.take()?;
        let body = self.learn_canvas_spot(&whole)?;
        let view = self.canvas.schematic_ref()?;
        let middle = view.canvas.viewport.world_to_screen(novo_canvas::vec2(
            ((body.min.0 + body.max.0) / 2.0) as f32,
            ((body.min.1 + body.max.1) / 2.0) as f32,
        ));
        let d = canvas.min + egui::vec2(middle.x, middle.y) - at.center();
        // Along the pin only: pins stand in rows above, below or beside the body.
        let towards = if d.y.abs() >= d.x.abs() {
            egui::vec2(0.0, d.y.signum())
        } else {
            egui::vec2(d.x.signum(), 0.0)
        };
        Some(ring_at_pin(at.center(), towards, texts))
    }

    /// The ring over the step's target and its notes.
    fn pointer(&mut self, ctx: &egui::Context, canvas: egui::Rect) {
        let Some(run) = self.learn.run.as_ref() else {
            return;
        };
        let Some(step) = run.step() else {
            return;
        };
        if run.phase() == Phase::Ticked {
            return;
        }
        let lang = self.learn.lang;
        let mut targets: Vec<(Option<usize>, Target, Option<String>)> = Vec::new();
        if let Some(point) = &step.point
            && !self.learn_point_hidden()
        {
            targets.push((None, point.clone(), None));
        }
        // While a demonstration that marks where a wire starts and ends is on, the callouts on the
        // sheet step back: both drew a 1 and a 2 at the same pins.
        let marked = self
            .learn
            .demo
            .as_ref()
            .is_some_and(|run| !run.demo.wire_ends().is_empty());
        for (i, note) in step.note.iter().enumerate() {
            if marked && note.target.ui.is_none() {
                continue;
            }
            targets.push((
                Some(i + 1),
                note.target.clone(),
                Some(format!("{}  {}", i + 1, note.text(lang))),
            ));
        }
        let flashing = self
            .learn
            .flash_until
            .is_some_and(|until| std::time::Instant::now() < until);
        let calm = self.settings.reduce_motion;
        let pulse = if calm {
            1.0
        } else {
            let t = ctx.input(|i| i.time) as f32;
            if flashing {
                0.5 + 0.5 * (t * 6.0).sin().abs()
            } else {
                0.6 + 0.4 * (t * 2.5).sin().abs()
            }
        };
        if !calm {
            ctx.request_repaint_after(std::time::Duration::from_millis(33));
        }
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("lesson_pointer"),
        ));
        let ink = self.drawing_ink(canvas);
        // Every ring first, so a note can keep clear of all of them and of the notes before it.
        let mut on_sheet: Vec<egui::Rect> = Vec::new();
        let covers = sheet_covers(ctx);
        let popups = open_popups(ctx);
        let step_id = step.id.clone();
        // A pointed control that is scrolled out of its panel is brought into view, once per
        // step and control: after that the person's own scrolling stays.
        let mut hidden_point: Option<(String, egui::Id)> = None;
        let shown: Vec<_> = targets
            .into_iter()
            .filter_map(|(n, t, text)| {
                let sheet = t.ui.is_none();
                if n.is_some() && !self.note_has_its_control(&t) {
                    return None;
                }
                let rect = self.target_rect(&t, canvas)?;
                if !sheet && self.learn.scrolled_away.contains(&rect) {
                    return None;
                }
                let pin = self.pin_ring(&t, rect, canvas, &ink.texts);
                // The end of a pin is what the person clicks: nothing may lie on it.
                let end =
                    pin.map(|_| egui::Rect::from_center_size(rect.center(), egui::vec2(8.0, 8.0)));
                let rect = pin.unwrap_or(rect);
                // A menu or the search field lies over the sheet: a ring under it would draw
                // across its rows (B7-30, R2B41-1).
                if sheet && covers.iter().any(|c| c.intersects(rect.expand(12.0))) {
                    return None;
                }
                // An open list lies over part of a window: a ring round the window would draw
                // across its entries (AS-4).
                if !sheet && popups.iter().any(|p| list_over_ring(*p, rect)) {
                    return None;
                }
                if t.ui.is_none() {
                    on_sheet.push(rect);
                }
                // A ring never leaves the panel its control is in: one that is only partly
                // there is cut at the panel's edge.
                let mut panel = None;
                if let Some(ui) = &t.ui
                    && let Some((id, visible)) = widget_view(ctx, rect)
                {
                    if n.is_none() && !visible.expand(0.5).contains_rect(rect) {
                        hidden_point = Some((ui.ids().join(" "), id));
                    }
                    if !visible.is_positive() {
                        return None;
                    }
                    if !visible.expand(0.5).contains_rect(rect) {
                        panel = Some(visible);
                    }
                }
                Some((n, rect.expand(4.0), text, sheet, end, panel))
            })
            .collect();
        if let Some((target, id)) = hidden_point {
            let key = (step_id, target);
            if self.learn.scrolled_to.as_ref() != Some(&key) {
                self.learn.scrolled_to = Some(key);
                self.learn.scroll_next = Some(id);
                ctx.request_repaint();
            }
        }
        let at = step.id.clone();
        self.close_flyout_over(ctx, &at, &on_sheet);
        let rings: Vec<egui::Rect> = shown.iter().map(|(_, r, ..)| *r).collect();
        let screen = ctx.content_rect();
        let drawing = self.symbol_rects(canvas);
        // Then every number, so no note covers one and no number another.
        let mut hides: Vec<egui::Rect> = ink.texts.iter().chain(&ink.marks).copied().collect();
        hides.extend(shown.iter().filter_map(|(.., end, _)| *end));
        let mut badges: Vec<egui::Rect> = Vec::new();
        for (number, ring, _, sheet, ..) in &shown {
            if number.is_none() {
                continue;
            }
            // Off the neighbouring rings: it sat on the button beside (F30-5).
            let mut keep_off: Vec<egui::Rect> =
                rings.iter().copied().filter(|r| r != ring).collect();
            keep_off.extend_from_slice(&badges);
            let at = if *sheet {
                keep_off.extend_from_slice(&hides);
                badge_position(*ring, &keep_off, &ink.lines)
            } else {
                badge_position(*ring, &keep_off, &[])
            };
            badges.push(egui::Rect::from_center_size(
                at,
                egui::Vec2::splat(2.0 * BADGE_RADIUS),
            ));
        }
        let rings: Vec<egui::Rect> = rings.into_iter().chain(badges.iter().copied()).collect();
        let mut numbers = badges.iter().map(egui::Rect::center);
        let ink: Vec<egui::Rect> = hides.into_iter().chain(ink.lines).collect();
        let mut taken: Vec<egui::Rect> = Vec::new();
        // What is drawn for a spot on the sheet lies under the floating windows, not over them.
        let windows = floating_windows(ctx);
        // The part of the canvas the sheet shows in: not under a docked strip.
        let sheet_view = visible_sheet(ctx, canvas);
        for (number, ring, note, sheet, _, panel) in shown {
            let badge = number.and_then(|n| Some((n, numbers.next()?)));
            let clips = if sheet {
                uncovered(sheet_view, &windows)
            } else {
                vec![panel.unwrap_or(screen)]
            };
            let color = crate::theme::ui_palette()
                .accent_hover
                .gamma_multiply(pulse);
            for clip in &clips {
                let piece = painter.with_clip_rect(*clip);
                piece.rect_stroke(
                    ring,
                    ring.height().min(ring.width()).min(10.0),
                    egui::Stroke::new(2.0, color),
                    egui::StrokeKind::Outside,
                );
                if let Some((n, badge)) = badge {
                    piece.circle_filled(badge, BADGE_RADIUS, crate::theme::ui_palette().accent);
                    piece.text(
                        badge,
                        egui::Align2::CENTER_CENTER,
                        n.to_string(),
                        egui::FontId::proportional(11.0),
                        crate::theme::ui_palette().on_accent,
                    );
                }
            }
            // A spot that is off the sheet's view has no note: it would stand on a panel.
            let note = note.filter(|_| !sheet || sheet_view.contains(ring.center()));
            if let Some(text) = note {
                // A small pin ring: its note stands further off, past the pin's name.
                let beside = if ring.width() < 20.0 {
                    ring.expand(10.0)
                } else {
                    ring
                };
                let mut obstacles = drawing.clone();
                if sheet {
                    obstacles.extend_from_slice(&windows);
                }
                let mut bounds = note_bounds(screen, ring);
                if sheet {
                    bounds = bounds.intersect(sheet_view);
                }
                let at = note_position(beside, &text, &rings, &obstacles, &taken, &ink, bounds);
                let note_rect = egui::Rect::from_min_size(at, note_size(&text));
                if sheet && windows.iter().any(|w| w.intersects(note_rect)) {
                    continue;
                }
                taken.push(note_rect);
                // A note in the place where the pointer's tooltip would open (below and to the
                // right of it) steps aside: it hid the tooltip of the pin next to its ring (B5-08).
                if ctx
                    .pointer_hover_pos()
                    .is_some_and(|p| note_under_tooltip(note_rect, p))
                {
                    continue;
                }
                egui::Area::new(egui::Id::new(("lesson_note", number)))
                    .order(egui::Order::Foreground)
                    .interactable(false)
                    .fixed_pos(at)
                    .show(ctx, |ui| {
                        egui::Frame::popup(ui.style()).show(ui, |ui| {
                            ui.set_max_width(220.0);
                            ui.label(text);
                        });
                    });
            }
        }
    }

    /// The texts and warning signs of the shown page, in screen points.
    pub(super) fn sheet_texts(&self, canvas: egui::Rect) -> Vec<egui::Rect> {
        let ink = self.drawing_ink(canvas);
        ink.texts.into_iter().chain(ink.marks).collect()
    }

    /// Where the shown page has texts, lines and warning signs, in screen points:
    /// a callout keeps off them when it can, so it does not hide a pin number.
    fn drawing_ink(&self, canvas: egui::Rect) -> Ink {
        let Some(view) = self.canvas.schematic_ref() else {
            return Ink::default();
        };
        let Some(model) = view.scene() else {
            return Ink::default();
        };
        let frame = model.layers().frame;
        let scene = model.scene();
        let to_screen = |p: novo_canvas::Vec2| {
            let s = view.canvas.viewport.world_to_screen(p);
            egui::pos2(canvas.left() + s.x, canvas.top() + s.y)
        };
        let on_screen = |b: novo_canvas::Aabb| {
            let r = egui::Rect::from_two_pos(to_screen(b.min), to_screen(b.max));
            r.expand(1.0).intersects(canvas).then_some(r)
        };
        let mut ink = Ink::default();
        for (_, item) in scene.iter().filter(|(_, item)| item.layer != frame) {
            ink.lines.extend(
                item.primitives
                    .iter()
                    .filter_map(|p| on_screen(p.shape.bounds()))
                    .map(|r| r.expand(1.0)),
            );
        }
        // Text as the canvas drew it: small text is larger there than the sheet asks.
        let corner = canvas.min.to_vec2();
        ink.texts = view
            .canvas
            .labels_drawn()
            .iter()
            .map(|d| {
                let b = d.bounds;
                egui::Rect::from_min_max(egui::pos2(b.min.x, b.min.y), egui::pos2(b.max.x, b.max.y))
                    .translate(corner)
            })
            .collect();
        ink.marks = novo_canvas::marks::layout(&view.canvas.marks, scene, &view.canvas.viewport)
            .iter()
            .filter_map(|placed| match placed {
                novo_canvas::marks::Placed::Glyph { pos, .. } => {
                    Some(egui::Rect::from_center_size(
                        canvas.min + egui::vec2(pos.x, pos.y),
                        egui::Vec2::splat(novo_canvas::marks::GLYPH_SIZE),
                    ))
                }
                _ => None,
            })
            .collect();
        ink
    }

    /// Where the parts of the page shown are on the screen: a note keeps off them.
    pub(in crate::app) fn symbol_rects(&self, canvas: egui::Rect) -> Vec<egui::Rect> {
        let (Some(document), Some(view), Some(page)) = (
            self.backend.document(),
            self.canvas.schematic_ref(),
            self.current_page,
        ) else {
            return Vec::new();
        };
        let library = view.editor.catalog.library();
        let to_screen = |x: f64, y: f64| {
            let s = view
                .canvas
                .viewport
                .world_to_screen(novo_canvas::vec2(x as f32, y as f32));
            egui::pos2(canvas.left() + s.x, canvas.top() + s.y)
        };
        document
            .project()
            .symbols()
            .filter(|symbol| symbol.page == page)
            .filter_map(|symbol| {
                let def = library.get(&symbol.symbol.0)?;
                let (lo, hi) = novo_editor::row::bounds_on_page(def, &symbol.placement);
                let rect = egui::Rect::from_two_pos(to_screen(lo.x, lo.y), to_screen(hi.x, hi.y));
                rect.intersects(canvas).then(|| rect.expand(4.0))
            })
            .collect()
    }

    /// The screen rectangle of a target: a registered control, or a spot on
    /// The floating Navigator must not hide what the step points at on the drawing: it closes,
    /// once per step, so a person who opens it again keeps it (B5-76).
    fn close_flyout_over(&mut self, ctx: &egui::Context, step: &str, targets: &[egui::Rect]) {
        if !self.outline_open
            || self.outline_pinned()
            || self.learn.flyout_cleared.as_deref() == Some(step)
        {
            return;
        }
        let id = crate::app::panel::id("outline_flyout");
        let Some(flyout) = ctx.memory(|m| m.area_rect(id)) else {
            return;
        };
        if targets.iter().any(|t| t.intersects(flyout)) {
            self.outline_open = false;
            self.learn.flyout_cleared = Some(step.to_owned());
        }
    }

    /// A note on a field of the Inspector stands on that field or nowhere. Before the part is
    /// picked, the pointer shows the part; "Type it here" on the search button sent people to
    /// type in Search (B7-738).
    pub(in crate::app) fn note_has_its_control(&self, target: &Target) -> bool {
        target.ui.as_ref().is_none_or(|ui| {
            ui.ids()
                .iter()
                .all(|id| !id.starts_with("inspector.") || self.learn_drawn(id).is_some())
        })
    }

    /// the page shown.
    pub(in crate::app) fn target_rect(
        &self,
        target: &Target,
        canvas: egui::Rect,
    ) -> Option<egui::Rect> {
        if let Some(ui) = &target.ui {
            return ui.ids().iter().rev().find_map(|id| self.learn_anchor(id));
        }
        let spot = self.learn_canvas_spot(target)?;
        if self.current_page != Some(spot.page) {
            return None;
        }
        let view = self.canvas.schematic_ref()?;
        let to_screen = |x: f64, y: f64| {
            let s = view
                .canvas
                .viewport
                .world_to_screen(novo_canvas::vec2(x as f32, y as f32));
            egui::pos2(canvas.left() + s.x, canvas.top() + s.y)
        };
        let a = to_screen(spot.min.0, spot.min.1);
        let b = to_screen(spot.max.0, spot.max.1);
        let rect = egui::Rect::from_two_pos(a, b);
        let rect = if rect.width() < 1.0 && rect.height() < 1.0 {
            egui::Rect::from_center_size(a, egui::vec2(24.0, 24.0))
        } else {
            rect
        };
        rect.intersects(canvas).then_some(rect)
    }

    // ------------------------------------------------------------------
    // The Learn window
}

/// Whether a click the check waits for is on a control that is greyed out now:
/// it cannot be clicked, so the card says why the step does not move.
/// Back, Show me how and Next, with Skip below them while the step has not ticked.
fn nav_row(ui: &mut egui::Ui, card: &Card, action: &mut Option<CardAction>) {
    ui.horizontal(|ui| {
        if ui
            .add_enabled(
                !card.first,
                egui::Button::new(format!("{} {}", icons::ARROW_LEFT, card.words.back)),
            )
            .clicked()
        {
            *action = Some(CardAction::Move(Move::Back));
        }
        if card.show_me {
            let label = if card.demo_on {
                &card.words.replay
            } else {
                &card.words.show_me
            };
            if ui.button(format!("{} {label}", icons::EYE)).clicked() {
                *action = Some(CardAction::ShowMe);
            }
        }
        if card.demo_on
            && ui
                .button(format!("{} {}", icons::STOP, card.words.stop))
                .clicked()
        {
            *action = Some(CardAction::StopDemo);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let next = format!("{} {}", card.words.next, icons::ARROW_RIGHT);
            ui.add_enabled_ui(card.can_next, |ui| {
                let button = key_button(ui, &next);
                if button.clicked() {
                    *action = Some(CardAction::Move(Move::Next));
                }
                if let Some(since) = card.tick_since
                    && card.can_next
                    && ui.memory(|m| m.top_modal_layer()).is_none()
                    && !egui::Popup::is_any_open(ui.ctx())
                    && ui.clip_rect().contains_rect(button.rect)
                {
                    crate::control::CardTick::report(ui.ctx(), since, button.rect.center());
                }
            });
        });
    });
    // No "Skip step" on an unanswered quiz (B7-15): either answer moves the lesson on.
    let asking = card.predict.as_ref().is_some_and(|p| p.chosen.is_none());
    if !card.can_next && !asking {
        if card.stuck {
            ui.label(&card.words.stuck);
        }
        ui.horizontal(|ui| {
            let button = ui.button(if card.skip_does_it {
                format!("{} {}", icons::MAGIC_WAND, card.words.do_it)
            } else {
                format!("{} {}", icons::SKIP_FORWARD, card.words.skip)
            });
            #[cfg(test)]
            ui.ctx()
                .data_mut(|d| d.insert_temp(egui::Id::new("test_do_it"), button.rect));
            if button.clicked() {
                *action = Some(CardAction::Move(Move::Skip));
            }
        });
    }
}

fn click_target_greyed(ctx: &egui::Context, check: &novo_learn::Check) -> bool {
    use novo_learn::Check;
    match check {
        Check::Clicked(id) => crate::app::cabinet::bar::is_greyed(ctx, id),
        Check::Any(list) | Check::All(list) => list.iter().any(|c| click_target_greyed(ctx, c)),
        _ => false,
    }
}

/// An icon-only button that still has a name for a screen reader and the
/// test tool; the tooltip says more.
fn named_icon(ui: &mut egui::Ui, icon: &str, name: &str, tip: &str) -> egui::Response {
    let enabled = ui.is_enabled();
    let response = icon_button(ui, icon, tip);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, name));
    response
}

/// Draws a lesson chip from [`LearnState::chip`] and returns the lesson id
/// when it is clicked.
pub(in crate::app) fn chip_button(
    ui: &mut egui::Ui,
    chip: Option<&(String, String)>,
) -> Option<String> {
    let (id, label) = chip?;
    ui.small_button(label).clicked().then(|| id.clone())
}

/// The right-click menu or the search field, while one is open over the sheet.
fn sheet_covers(ctx: &egui::Context) -> Vec<egui::Rect> {
    // An open menu (the app menu, a menu of the bar) lies over the sheet as well (B7-381).
    let menus: Vec<egui::Rect> = if egui::Popup::is_any_open(ctx) {
        ctx.memory(|m| {
            m.areas()
                .visible_layer_ids()
                .into_iter()
                .filter(|layer| layer.order == egui::Order::Foreground)
                .filter_map(|layer| m.area_rect(layer.id))
                .filter(|r| r.width() >= 150.0 && r.height() >= 100.0)
                .collect()
        })
    } else {
        Vec::new()
    };
    ["novo-editor-context", "command_field"]
        .into_iter()
        .map(egui::Id::new)
        .filter_map(|id| {
            ctx.memory(|m| {
                m.areas()
                    .visible_layer_ids()
                    .iter()
                    .any(|layer| layer.id == id)
                    .then(|| m.area_rect(id))
                    .flatten()
            })
        })
        .chain(menus)
        .collect()
}

/// The lists and menus that are open, as screen rectangles.
fn open_popups(ctx: &egui::Context) -> Vec<egui::Rect> {
    if !egui::Popup::is_any_open(ctx) {
        return Vec::new();
    }
    ctx.memory(|m| {
        m.areas()
            .visible_layer_ids()
            .into_iter()
            .filter(|layer| layer.order == egui::Order::Foreground)
            .filter_map(|layer| m.area_rect(layer.id))
            .collect()
    })
}

/// Whether `list` sticks out of the ringed control, so the ring would cross it. A list wholly
/// inside the ring is not crossed, and a ringed entry of a list keeps its ring.
fn list_over_ring(list: egui::Rect, ringed: egui::Rect) -> bool {
    list.intersects(ringed) && !ringed.contains_rect(list) && !list.contains_rect(ringed)
}

/// One chip of a step's text with what is written against it, as one label, so a full stop or a
/// comma never starts a line on its own (B7-470). `whole` keeps the chip on one line.
fn piece(ui: &mut egui::Ui, chip: egui::RichText, tail: &str, whole: bool) -> egui::Response {
    // A name longer than the card's line wraps, or it is cut off at the edge (walk FW-4).
    let font = egui::TextStyle::Body.resolve(ui.style());
    let text = format!("{}{tail}", chip.text());
    let width = ui
        .painter()
        .layout_no_wrap(text, font, ui.visuals().text_color())
        .size()
        .x;
    let too_long = width > ui.max_rect().width();
    let wrap = if !too_long && (whole || !tail.is_empty()) {
        egui::TextWrapMode::Extend
    } else {
        egui::TextWrapMode::Wrap
    };
    if tail.is_empty() {
        return ui.add(egui::Label::new(chip).wrap_mode(wrap));
    }
    let mut job = egui::text::LayoutJob::default();
    for text in [chip, egui::RichText::new(tail)] {
        text.append_to(
            &mut job,
            ui.style(),
            egui::FontSelection::Default,
            egui::Align::Center,
        );
    }
    ui.add(egui::Label::new(job).wrap_mode(wrap))
}

/// The words of a glossary id: `{tip:wiring-duct}` reads "wiring duct" (B7-477).
fn term_words(id: &str) -> String {
    id.split('-')
        .map(|word| match word {
            "din" => "DIN",
            "pe" => "PE",
            word => word,
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Whether a note rectangle lies where the tooltip of a pointer at `pointer` would open (below and
/// to the right of it): the note then steps aside instead of hiding that tooltip (B5-08).
fn note_under_tooltip(note: egui::Rect, pointer: egui::Pos2) -> bool {
    note.intersects(egui::Rect::from_min_size(pointer, egui::vec2(200.0, 80.0)).expand(4.0))
}

/// The canvas without the strip docked at the right: what is drawn for a spot on the sheet
/// stays inside it (PC2-292: a note lay on the lesson card).
fn visible_sheet(ctx: &egui::Context, canvas: egui::Rect) -> egui::Rect {
    let mut view = canvas;
    if let Some(left) = crate::app::panel_dock::right_strip_left(ctx) {
        view.max.x = view.max.x.min(left.max(view.min.x));
    }
    view
}

/// The widget drawn this frame at `rect`: its id and the part of it that shows (its own rect cut
/// by the scroll area, pane or window it is in). `None` when no widget has that rect.
fn widget_view(ctx: &egui::Context, rect: egui::Rect) -> Option<(egui::Id, egui::Rect)> {
    let same = |r: egui::Rect| r.min.distance(rect.min) < 0.5 && r.max.distance(rect.max) < 0.5;
    ctx.viewport(|v| {
        let shows = |r: egui::Rect| r.width().max(0.0) * r.height().max(0.0);
        // A window drawn after the pointer is only in the frame before.
        [&v.this_pass, &v.prev_pass].into_iter().find_map(|pass| {
            pass.widgets
                .layers()
                .flat_map(|(_, widgets)| widgets)
                .filter(|w| same(w.rect))
                .max_by(|a, b| shows(a.interact_rect).total_cmp(&shows(b.interact_rect)))
                .map(|w| (w.id, w.interact_rect))
        })
    })
}

/// Queues the request every egui scroll area answers to: the widget `id` comes into view when it
/// is drawn next, sideways too. Call before the widgets of a frame are drawn.
pub(in crate::app) fn scroll_into_view(ctx: &egui::Context, id: egui::Id) {
    use egui::accesskit::{Action, ActionRequest, TreeId};
    ctx.input_mut(|i| {
        i.events
            .push(egui::Event::AccessKitActionRequest(ActionRequest {
                action: Action::ScrollIntoView,
                target_tree: TreeId::ROOT,
                target_node: id.accesskit_id(),
                data: None,
            }));
    });
}

/// The floating windows on screen. Badges and other small areas are not windows.
fn floating_windows(ctx: &egui::Context) -> Vec<egui::Rect> {
    ctx.memory(|m| {
        m.areas()
            .visible_layer_ids()
            .into_iter()
            .filter(|layer| layer.order == egui::Order::Middle)
            .filter_map(|layer| m.area_rect(layer.id))
            .filter(|r| r.width() >= 200.0 && r.height() >= 100.0)
            .collect()
    })
}

/// The parts of `screen` that no window covers, as rectangles that do not overlap.
fn uncovered(screen: egui::Rect, windows: &[egui::Rect]) -> Vec<egui::Rect> {
    let mut free = vec![screen];
    for w in windows {
        free = free
            .into_iter()
            .flat_map(|r| {
                if !r.intersects(*w) {
                    return vec![r];
                }
                let cut = r.intersect(*w);
                let (min, max) = (r.min, r.max);
                [
                    egui::Rect::from_min_max(min, egui::pos2(max.x, cut.min.y)),
                    egui::Rect::from_min_max(egui::pos2(min.x, cut.max.y), max),
                    egui::Rect::from_min_max(
                        egui::pos2(min.x, cut.min.y),
                        egui::pos2(cut.min.x, cut.max.y),
                    ),
                    egui::Rect::from_min_max(
                        egui::pos2(cut.max.x, cut.min.y),
                        egui::pos2(max.x, cut.max.y),
                    ),
                ]
                .into_iter()
                .filter(|p| p.width() > 0.0 && p.height() > 0.0)
                .collect()
            })
            .collect();
    }
    free
}

/// The size a note box takes, estimated from its text (the box is 220 wide at most).
fn note_size(text: &str) -> egui::Vec2 {
    let width = (text.chars().count() as f32 * 6.8).clamp(60.0, 220.0);
    let lines = ((text.chars().count() as f32 * 6.8) / 220.0)
        .ceil()
        .max(1.0);
    egui::vec2(width + 16.0, lines * 17.0 + 14.0)
}

const BADGE_RADIUS: f32 = 9.0;

/// What is drawn on the page shown, in screen points.
#[derive(Default)]
struct Ink {
    texts: Vec<egui::Rect>,
    lines: Vec<egui::Rect>,
    /// The warning signs.
    marks: Vec<egui::Rect>,
}

/// The ring at the end `at` of a pin whose symbol lies `towards`: on that side, else past the
/// end, whichever hides the least of the texts.
fn ring_at_pin(at: egui::Pos2, towards: egui::Vec2, texts: &[egui::Rect]) -> egui::Rect {
    let ring =
        |lean: f32| egui::Rect::from_center_size(at + towards * lean, egui::Vec2::splat(8.0));
    // The drawn ring is 4 wider all round, with a line of 2.
    if hidden_area(ring(6.0).expand(6.0), texts) <= hidden_area(ring(-6.0).expand(6.0), texts) {
        ring(6.0)
    } else {
        ring(-6.0)
    }
}

/// How much of `rects` lies under `cover`, in square points.
pub(super) fn hidden_area(cover: egui::Rect, rects: &[egui::Rect]) -> f32 {
    rects
        .iter()
        .map(|r| r.intersect(cover))
        .filter(egui::Rect::is_positive)
        .map(|r| r.area())
        .sum()
}

/// Where a callout's number can sit round its ring: the corners, the usual one first, then
/// further out from the middle of each side, then two steps away from the ring on every side.
fn badge_spots(ring: egui::Rect) -> Vec<egui::Pos2> {
    let (l, r) = (ring.left() - 2.0, ring.right() + 2.0);
    let (t, b) = (ring.top() - 2.0, ring.bottom() + 2.0);
    let c = ring.center();
    let out = BADGE_RADIUS - 2.0;
    let mut spots = vec![
        egui::pos2(l, t),
        egui::pos2(r, t),
        egui::pos2(l, b),
        egui::pos2(r, b),
        egui::pos2(c.x, t - out),
        egui::pos2(c.x, b + out),
        egui::pos2(l - out, c.y),
        egui::pos2(r + out, c.y),
    ];
    for step in [9.0, 18.0] {
        let (x, y) = (
            ring.width() / 2.0 + BADGE_RADIUS + step,
            ring.height() / 2.0 + BADGE_RADIUS + step,
        );
        for (dx, dy) in [
            (-1.0, 0.0),
            (1.0, 0.0),
            (0.0, -1.0),
            (0.0, 1.0),
            (-1.0, -1.0),
            (1.0, -1.0),
            (-1.0, 1.0),
            (1.0, 1.0),
        ] {
            spots.push(c + egui::vec2(dx * x, dy * y));
        }
    }
    spots
}

/// The spot where the number hides the least of the drawing (R1-4b: it sat on a pin number;
/// R2B71-3: on the end of the pin, where a "1" read as the pin's name). What must stay readable
/// (`ink`: texts, warning signs, pin ends, other callouts) counts far more than a line, and of
/// spots as good as each other the one nearest the ring wins.
pub(super) fn badge_position(
    ring: egui::Rect,
    ink: &[egui::Rect],
    lines: &[egui::Rect],
) -> egui::Pos2 {
    let spots = badge_spots(ring);
    let cost = |at: &egui::Pos2| {
        let dot = egui::Rect::from_center_size(*at, egui::Vec2::splat(2.0 * BADGE_RADIUS));
        let away = (at.distance(ring.center()) - spots[0].distance(ring.center())).max(0.0);
        10.0 * hidden_area(dot, ink) + hidden_area(dot, lines) + away
    };
    spots
        .iter()
        .copied()
        .min_by(|a, b| cost(a).total_cmp(&cost(b)))
        .unwrap_or(spots[0])
}

/// The part of the screen a note may use: not over the top bar (F30-5: it hid Redo and the
/// workspace tabs), unless its ring is in the bar.
fn note_bounds(screen: egui::Rect, ring: egui::Rect) -> egui::Rect {
    let below_bar = screen.top() + TOP_BAR;
    if ring.center().y < below_bar {
        return screen;
    }
    egui::Rect::from_min_max(egui::pos2(screen.left(), below_bar), screen.max)
}

/// How far from its ring a note may move to keep off the drawing.
const NOTE_REACH: f32 = 60.0;

/// Where a note goes: the free spot nearest its ring that keeps clear of every ring, of the parts
/// of the drawing (M2-3: "Start here" hid the contact it pointed at) and of the notes already
/// placed, and stays on the screen (F30-5: callouts overlapped and cut each other's text).
/// Among those it prefers one clear of the wires and texts (`ink`), so pin numbers stay readable.
/// Spots are the lines a box can sit against: below or above the ring, and the edges of the other
/// rings and notes. When nothing is free it stacks below the last note.
fn note_position(
    ring: egui::Rect,
    text: &str,
    rings: &[egui::Rect],
    drawing: &[egui::Rect],
    taken: &[egui::Rect],
    ink: &[egui::Rect],
    screen: egui::Rect,
) -> egui::Pos2 {
    let size = note_size(text);
    let gap = 6.0;
    let mut xs = vec![ring.left(), ring.right() + gap, ring.left() - gap - size.x];
    let mut ys = vec![ring.bottom() + gap, ring.top() - gap - size.y, ring.top()];
    for r in rings {
        xs.push(r.right() + gap);
        xs.push(r.left());
        ys.push(r.bottom() + gap);
        ys.push(r.top() - gap - size.y);
    }
    for t in taken {
        xs.push(t.right() + gap);
        xs.push(t.left());
        ys.push(t.bottom() + gap);
        ys.push(t.top() - gap - size.y);
    }
    // Further to either side, for a ring inside a crowded column.
    xs.push(ring.right() + gap + 60.0);
    xs.push(ring.left() - gap - size.x - 60.0);
    ys.push(ring.center().y - size.y / 2.0);
    for d in drawing.iter().filter(|d| d.expand(size.x).intersects(ring)) {
        xs.push(d.right() + gap);
        xs.push(d.left() - gap - size.x);
        ys.push(d.bottom() + gap);
        ys.push(d.top() - gap - size.y);
    }
    let clear = |pos: egui::Pos2, drawing: &[egui::Rect]| {
        let rect = egui::Rect::from_min_size(pos, size);
        screen.contains_rect(rect)
            && !rings.iter().any(|r| r.intersects(rect))
            && !drawing.iter().any(|d| d.intersects(rect))
            && !taken.iter().any(|t| t.expand(4.0).intersects(rect))
    };
    let mut best: Option<(f32, egui::Pos2)> = None;
    // Off the drawing when there is room for it; on a crowded page, off the rings and notes only.
    for drawing in [drawing, &[]] {
        for &x in &xs {
            for &y in &ys {
                let pos = egui::pos2(x, y);
                // Keeping off the drawing is not worth a note far from its ring.
                let near = drawing.is_empty()
                    || ring
                        .distance_to_pos(egui::Rect::from_min_size(pos, size).clamp(ring.center()))
                        <= NOTE_REACH;
                if near && clear(pos, drawing) {
                    // Near the ring, and below it in preference to above (the old place).
                    let cost = pos.distance(egui::pos2(ring.left(), ring.bottom() + gap))
                        + if y < ring.top() { 30.0 } else { 0.0 }
                        + if covers(ink, pos, size) { 400.0 } else { 0.0 };
                    if best.is_none_or(|(c, _)| cost < c) {
                        best = Some((cost, pos));
                    }
                }
            }
        }
        if let Some((_, pos)) = best {
            return pos;
        }
    }
    let mut pos = egui::pos2(ring.left(), ring.bottom() + gap);
    while taken.iter().any(|t| {
        t.expand(4.0)
            .intersects(egui::Rect::from_min_size(pos, size))
    }) {
        pos.y += size.y + 4.0;
    }
    pos
}

/// Whether a note of `size` at `pos` lies over any of the drawing.
fn covers(ink: &[egui::Rect], pos: egui::Pos2, size: egui::Vec2) -> bool {
    let rect = egui::Rect::from_min_size(pos, size);
    ink.iter().any(|r| r.intersects(rect))
}

#[cfg(test)]
mod note_place_tests {
    use super::*;

    #[test]
    fn a_callouts_number_moves_off_a_pin_number() {
        let ring = egui::Rect::from_min_size(egui::pos2(260.0, 462.0), egui::vec2(36.0, 36.0));
        let pin = egui::Rect::from_min_size(egui::pos2(250.0, 455.0), egui::vec2(8.0, 12.0));
        assert_eq!(badge_position(ring, &[], &[]), badge_spots(ring)[0]);
        assert_eq!(badge_position(ring, &[pin], &[]), badge_spots(ring)[1]);
        // Every spot equally covered: the usual corner.
        assert_eq!(
            badge_position(ring, &[ring.expand(80.0)], &[]),
            badge_spots(ring)[0]
        );
    }

    #[test]
    fn the_ring_and_number_of_a_pin_leave_its_name_and_its_end_free() {
        // The lower pin of a breaker: its name right of the lead, above the end, and a warning
        // sign left of it, as in the design checks lesson (R2B71-3, R2B71-4).
        let end = egui::pos2(185.0, 307.0);
        let name = egui::Rect::from_min_size(egui::pos2(189.0, 294.0), egui::vec2(6.0, 11.0));
        let sign = egui::Rect::from_center_size(egui::pos2(177.0, 307.0), egui::Vec2::splat(14.0));
        let lead = egui::Rect::from_min_max(egui::pos2(184.0, 290.0), egui::pos2(186.0, 307.0));
        let ring = ring_at_pin(end, egui::vec2(0.0, -1.0), &[name]).expand(4.0);
        assert_eq!(hidden_area(ring, &[name]), 0.0, "{ring:?}");
        assert!(ring.contains(end), "{ring:?}");
        let spot = egui::Rect::from_center_size(end, egui::Vec2::splat(8.0));
        let at = badge_position(ring, &[name, sign, spot], &[lead]);
        let dot = egui::Rect::from_center_size(at, egui::Vec2::splat(2.0 * BADGE_RADIUS));
        assert_eq!(hidden_area(dot, &[name, sign, spot]), 0.0, "{dot:?}");
        assert!(at.distance(ring.center()) < 45.0, "{at:?}");
        // With the name past the end the ring keeps to the symbol's side.
        let past = name.translate(egui::vec2(0.0, 14.0));
        assert!(ring_at_pin(end, egui::vec2(0.0, -1.0), &[past]).center().y < end.y);
    }

    #[test]
    fn a_note_under_the_top_bar_stays_off_the_bar() {
        let screen = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1366.0, 768.0));
        let ring = egui::Rect::from_min_size(egui::pos2(190.0, 58.0), egui::vec2(180.0, 24.0));
        let under = egui::Rect::from_min_size(egui::pos2(230.0, 84.0), egui::vec2(90.0, 24.0));
        let text = "Fills the plate by the rules; you see a preview first";
        let at = note_position(
            ring,
            text,
            &[ring, under],
            &[],
            &[],
            &[],
            note_bounds(screen, ring),
        );
        assert!(at.y >= TOP_BAR, "{at:?} is over the top bar");
    }

    #[test]
    fn notes_of_neighbouring_controls_keep_off_each_other_and_the_rings() {
        // Three controls side by side on a bar, as in the Cabinet lesson (F30-5).
        let screen = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1366.0, 768.0));
        let rings = [
            egui::Rect::from_min_size(egui::pos2(60.0, 60.0), egui::vec2(120.0, 24.0)),
            egui::Rect::from_min_size(egui::pos2(190.0, 60.0), egui::vec2(100.0, 24.0)),
            egui::Rect::from_min_size(egui::pos2(60.0, 100.0), egui::vec2(120.0, 300.0)),
        ];
        let texts = [
            "Fills the plate by the rules; you see a preview first",
            "Overlaps, devices off the plate, rails too short",
            "Devices without a place, with their size",
        ];
        let mut taken: Vec<egui::Rect> = Vec::new();
        for (ring, text) in rings.iter().zip(texts) {
            let at = note_position(*ring, text, &rings, &[], &taken, &[], screen);
            let rect = egui::Rect::from_min_size(at, note_size(text));
            assert!(screen.contains_rect(rect), "{rect:?} is on the screen");
            assert!(
                !rings.iter().any(|r| r.intersects(rect)),
                "{rect:?} covers a ring"
            );
            assert!(
                !taken.iter().any(|t| t.intersects(rect)),
                "{rect:?} covers a note"
            );
            taken.push(rect);
        }
    }

    #[test]
    fn a_note_steps_off_the_drawing_when_a_clear_spot_is_near() {
        let screen = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1366.0, 768.0));
        let ring = egui::Rect::from_min_size(egui::pos2(400.0, 300.0), egui::vec2(30.0, 30.0));
        // A symbol and its pin number right below the ring, where the note would go.
        let ink = [egui::Rect::from_min_size(
            egui::pos2(395.0, 334.0),
            egui::vec2(60.0, 80.0),
        )];
        let text = "2  Finish here";
        let at = note_position(ring, text, &[ring], &[], &[], &ink, screen);
        assert!(!covers(&ink, at, note_size(text)), "{at:?}");
        assert!(at.distance(ring.center()) < 180.0, "{at:?}");
    }
}

#[cfg(test)]
mod note_drawing_tests {
    use super::*;

    #[test]
    fn a_note_keeps_off_the_part_under_its_ring() {
        // The ring on the upper pin of a contact, the contact hanging below it (M2-3).
        let screen = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1366.0, 768.0));
        let ring = egui::Rect::from_min_size(egui::pos2(391.0, 481.0), egui::vec2(36.0, 36.0));
        let contact = egui::Rect::from_min_size(egui::pos2(385.0, 495.0), egui::vec2(40.0, 72.0));
        let at = note_position(ring, "1  Start here", &[ring], &[contact], &[], &[], screen);
        let note = egui::Rect::from_min_size(at, note_size("1  Start here"));
        assert!(!note.intersects(contact), "{note:?} covers the contact");
        assert!(
            note.distance_to_pos(ring.center()) < 120.0,
            "{note:?} stays by its ring"
        );
    }

    #[test]
    fn a_note_does_not_wander_off_to_keep_clear_of_a_crowded_page() {
        // Parts everywhere but the toolbar at the bottom: the note stays by its ring.
        let screen = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1366.0, 768.0));
        let ring = egui::Rect::from_min_size(egui::pos2(391.0, 281.0), egui::vec2(36.0, 36.0));
        let page = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1018.0, 700.0));
        let at = note_position(ring, "1  Start here", &[ring], &[page], &[], &[], screen);
        let note = egui::Rect::from_min_size(at, note_size("1  Start here"));
        assert!(note.distance_to_pos(ring.center()) < 120.0, "{note:?}");
    }

    #[test]
    fn a_page_full_of_parts_still_gets_the_note_off_the_rings() {
        let screen = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1366.0, 768.0));
        let ring = egui::Rect::from_min_size(egui::pos2(391.0, 481.0), egui::vec2(36.0, 36.0));
        let at = note_position(ring, "1  Start here", &[ring], &[screen], &[], &[], screen);
        let note = egui::Rect::from_min_size(at, note_size("1  Start here"));
        assert!(screen.contains_rect(note) && !note.intersects(ring));
    }
}

#[cfg(test)]
mod note_tooltip_tests {
    use super::note_under_tooltip;
    use eframe::egui::{Rect, pos2, vec2};

    #[test]
    fn a_note_below_the_pointer_steps_aside_and_a_far_one_stays() {
        let note = |x: f32, y: f32| Rect::from_min_size(pos2(x, y), vec2(70.0, 26.0));
        // Pointer on the first ring (721, 211): its own note at (710, 235) is where the tooltip opens.
        assert!(note_under_tooltip(note(710.0, 235.0), pos2(721.0, 211.0)));
        // The second ring's note, 256 points to the right, stays.
        assert!(!note_under_tooltip(note(966.0, 235.0), pos2(721.0, 211.0)));
        // A note above the pointer stays.
        assert!(!note_under_tooltip(note(710.0, 100.0), pos2(721.0, 211.0)));
    }
}

#[cfg(test)]
mod window_clip_tests {
    use eframe::egui;

    use super::uncovered;

    #[test]
    fn nothing_on_the_sheet_is_drawn_over_a_window() {
        let at = |x, y, w, h| egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h));
        let screen = at(0.0, 0.0, 800.0, 600.0);
        let windows = [
            at(100.0, 100.0, 300.0, 200.0),
            at(300.0, 200.0, 300.0, 200.0),
        ];
        let free = uncovered(screen, &windows);
        for (i, piece) in free.iter().enumerate() {
            assert!(windows.iter().all(|w| !piece.shrink(0.1).intersects(*w)));
            assert!(
                free[i + 1..]
                    .iter()
                    .all(|o| !piece.shrink(0.1).intersects(o.shrink(0.1)))
            );
        }
        let area: f32 = free.iter().map(|r| r.area()).sum();
        assert_eq!(area, 800.0 * 600.0 - (60_000.0 + 60_000.0 - 10_000.0));
    }
}

#[cfg(test)]
mod list_over_ring_tests {
    use super::list_over_ring;
    use eframe::egui::{Rect, pos2, vec2};

    #[test]
    fn a_window_ring_steps_aside_for_an_open_list_that_crosses_it() {
        let drawer = Rect::from_min_size(pos2(0.0, 470.0), vec2(1036.0, 236.0));
        // The shield-end list opens upwards, out of the drawer.
        let list = Rect::from_min_size(pos2(664.0, 430.0), vec2(150.0, 245.0));
        assert!(list_over_ring(list, drawer));
        // A list wholly inside the window, a ringed entry of a list and a menu clear of a
        // ringed button all keep their ring.
        let inside = Rect::from_min_size(pos2(664.0, 500.0), vec2(150.0, 100.0));
        assert!(!list_over_ring(inside, drawer));
        let entry = Rect::from_min_size(pos2(670.0, 440.0), vec2(130.0, 20.0));
        assert!(!list_over_ring(list, entry));
        let button = Rect::from_min_size(pos2(100.0, 10.0), vec2(60.0, 24.0));
        let menu = Rect::from_min_size(pos2(100.0, 40.0), vec2(200.0, 300.0));
        assert!(!list_over_ring(menu, button));
    }
}

#[cfg(test)]
mod reveal_tests {
    use eframe::egui;

    use super::{scroll_into_view, widget_view};

    /// One frame of a short, narrow panel whose button sits below and to the right of the view.
    fn frame(ctx: &egui::Context, scroll: Option<egui::Id>) -> egui::Rect {
        let mut button = egui::Rect::NOTHING;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0, 600.0),
            )),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            if let Some(id) = scroll {
                scroll_into_view(ui.ctx(), id);
            }
            ui.set_max_size(egui::vec2(200.0, 100.0));
            egui::ScrollArea::both().max_height(100.0).show(ui, |ui| {
                ui.add_space(600.0);
                ui.horizontal(|ui| {
                    ui.add_space(600.0);
                    button = ui.button("Calculate").rect;
                });
            });
        });
        out.textures_delta.clear();
        button
    }

    #[test]
    fn a_control_outside_its_panel_is_known_to_be_hidden_and_can_be_scrolled_to() {
        let ctx = egui::Context::default();
        frame(&ctx, None);
        let rect = frame(&ctx, None);
        let (id, visible) = widget_view(&ctx, rect).expect("the button is found by its rect");
        assert!(!visible.is_positive(), "hidden, yet visible at {visible:?}");
        frame(&ctx, Some(id));
        let mut rect = egui::Rect::NOTHING;
        for _ in 0..3 {
            rect = frame(&ctx, None);
        }
        let (_, visible) = widget_view(&ctx, rect).expect("still drawn");
        assert!(
            visible.expand(0.5).contains_rect(rect),
            "{rect:?} shows {visible:?}"
        );
    }
}

#[cfg(test)]
mod predict_view_tests {
    use super::PredictView;

    #[test]
    fn a_right_answer_after_a_wrong_one_looks_right() {
        let view = |chosen, first| PredictView {
            options: Vec::new(),
            chosen,
            answer: 1,
            why: String::new(),
            must_be_right: false,
            wrong: None,
            first,
            first_line: None,
        };
        assert!(view(Some(0), Some(0)).looks_wrong());
        assert!(view(None, Some(0)).looks_wrong());
        assert!(!view(Some(1), Some(0)).looks_wrong());
        assert!(!view(None, None).looks_wrong());
    }

    #[test]
    fn a_step_that_waits_for_the_right_answer_does_not_explain_a_wrong_one() {
        let mut view = PredictView {
            options: vec!["a".into(), "b".into()],
            chosen: Some(0),
            answer: 1,
            why: "It is b.".into(),
            must_be_right: true,
            wrong: None,
            first: Some(0),
            first_line: None,
        };
        assert!(!view.shows_why());
        view.chosen = Some(1);
        assert!(view.shows_why());
        // A question that lets the learner go on explains every answer.
        view.must_be_right = false;
        view.chosen = Some(0);
        assert!(view.shows_why());
    }
}

/// The shortcut that presses the card's main button while a lesson runs.
pub(in crate::app) const NEXT_KEY: &str = "Shift+Enter";

/// The card's main button, with its shortcut written under its word: beside it, the row would
/// not fit the card.
fn key_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let p = novo_theme::Palette::of(ui);
    let mut job = egui::text::LayoutJob::default();
    let word = egui::TextFormat {
        font_id: egui::FontId::new(13.0, novo_theme::fonts::strong_family()),
        color: p.on_accent,
        ..Default::default()
    };
    job.append(text, 0.0, word);
    let keys = egui::TextFormat {
        font_id: egui::FontId::proportional(9.5),
        color: p.on_accent,
        ..Default::default()
    };
    job.append(&format!("\n{NEXT_KEY}"), 0.0, keys);
    let response = ui.add(
        egui::Button::new(job)
            .fill(p.accent)
            .stroke(egui::Stroke::NONE),
    );
    // The control's name stays the button's word: the shortcut is a note under it.
    let enabled = ui.is_enabled();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, text));
    response
}

#[cfg(test)]
mod line_tests {
    use eframe::egui;

    use crate::app::gate1_tests::Drive;

    #[test]
    fn lines_with_names_and_keys_stand_evenly() {
        let dir = tempfile::tempdir().unwrap();
        let d = Drive::new(&dir.path().join("untitled"));
        let text = "Press `Shift+L` to switch it on. The card **Live potentials** docks at the \
                    bottom of the window, and the emergency stop **-S0** is a latching switch \
                    that stays pressed in until you release it.\n\n\
                    A second paragraph stands a little further off, and its own lines, with \
                    **-K14** in them, stand as evenly as those of the first one.";
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(600.0, 600.0),
            )),
            ..Default::default()
        };
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(input, |ui| {
            ui.set_max_width(260.0);
            d.app.markup(ui, text);
        });
        out.textures_delta.clear();
        let mut tops: Vec<f32> = Vec::new();
        for clipped in &out.shapes {
            if let egui::Shape::Text(t) = &clipped.shape {
                for row in &t.galley.rows {
                    tops.push(t.pos.y + row.pos.y);
                }
            }
        }
        tops.sort_by(f32::total_cmp);
        // Pieces of one line differ by a point or so: a key is set in another face.
        tops.dedup_by(|a, b| *a - *b < 6.0);
        let gaps: Vec<f32> = tops.windows(2).map(|w| w[1] - w[0]).collect();
        assert!(gaps.len() >= 4, "{tops:?}");
        let low = gaps.iter().copied().fold(f32::MAX, f32::min);
        // One gap, between the paragraphs, is larger; every other is one line.
        let apart: Vec<f32> = gaps.iter().copied().filter(|g| g - low > 2.0).collect();
        assert_eq!(apart.len(), 1, "uneven lines or no paragraph gap: {gaps:?}");
        assert!(apart[0] - low >= 4.0, "{gaps:?}");
    }
}
