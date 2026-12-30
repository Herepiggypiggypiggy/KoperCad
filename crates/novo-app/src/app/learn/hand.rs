//! "Do it for me" for the steps only the pointer can do: it moves to the control and
//! presses it over several frames, through the same input a person's mouse gives, so
//! the step's own check decides whether it is done.

use std::collections::VecDeque;

use eframe::egui;
use novo_learn::lesson::SolveOp;

use crate::app::NovoApp;

/// Frames a button is held, so a push button's effect is seen while it is down.
const HOLD: u32 = 8;
/// Frames between two operations, for the plant to solve and the screen to follow.
const SETTLE: u32 = 6;
/// Frames to wait for a control to appear before giving up.
const PATIENCE: u32 = 90;

pub(in crate::app) struct Hand {
    ops: VecDeque<SolveOp>,
    /// The lesson and step it works for.
    here: (String, String),
    /// Frames the current operation has been waited for, or held.
    frames: u32,
    stage: Stage,
    settle: u32,
    /// Where the control was last frame: it is pressed once it holds still.
    seen: Option<egui::Pos2>,
    /// Clicks still to follow this one: a fuse is pulled by a double-click, a single one only
    /// picks it.
    again: bool,
}

#[derive(Clone, Copy)]
enum Stage {
    Aim,
    /// Where, with which keys held, and whether this press finishes the operation
    /// (or only opens what the control is folded under).
    Press(egui::Pos2, egui::Modifiers, bool),
    Release(egui::Pos2, egui::Modifiers, bool),
}

/// The controls "Do it for me" presses: the ones a step's check waits to see pressed.
const PRESSED: [&str; 4] = [
    "cabinet.placement",
    "languages.other",
    "occurrences.row",
    "rules.page_kind",
];

/// Whether this operation needs the pointer.
fn pointed(op: &SolveOp) -> bool {
    match op {
        SolveOp::UiClick(u) => PRESSED.contains(&u.ui_click.as_str()),
        _ => matches!(op, SolveOp::LivePole(_) | SolveOp::LiveCoil(_)),
    }
}

/// Whether "Do it for me" has a way to do this operation.
fn can_do(op: &SolveOp) -> bool {
    match op {
        SolveOp::UiClick(_) => pointed(op),
        SolveOp::ListRow(_) | SolveOp::TypeText(_) => false,
        SolveOp::Key(k) => (k.key == "Enter" || k.key == "Escape") && k.hold.is_none(),
        _ => true,
    }
}

impl Hand {
    /// A hand for a step that needs the pointer and nothing it cannot do yet.
    pub(in crate::app) fn for_step(ops: &[SolveOp], here: (String, String)) -> Option<Hand> {
        (ops.iter().any(pointed) && ops.iter().all(can_do)).then(|| Hand {
            ops: ops.iter().cloned().collect(),
            here,
            frames: 0,
            stage: Stage::Aim,
            settle: 0,
            seen: None,
            again: false,
        })
    }
}

fn button(pos: egui::Pos2, pressed: bool, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers,
    }
}

impl NovoApp {
    /// Where to press for this operation, and whether that press finishes it: a
    /// control folded away is reached through the one that opens it, as a learner does.
    fn hand_target(&self, ctx: &egui::Context, op: &SolveOp) -> Option<(egui::Pos2, bool)> {
        if let SolveOp::UiClick(u) = op {
            let mut id = u.ui_click.clone();
            loop {
                if let Some(rect) = self.learn_drawn(&id) {
                    return Some((rect.center(), id == u.ui_click));
                }
                id = crate::app::learn::labels::anchor_fallback(&id)?;
            }
        }
        if !self.wb.live.on {
            return None;
        }
        let project = self.document()?.project();
        let page = self.current_page()?;
        let id = match op {
            SolveOp::LivePole(l) => {
                let symbols = self.solve_symbols(&l.live_pole.device).ok()?;
                let badges = crate::app::live::pole_badges(project, page, &self.wb.live.poles);
                let badge = badges.into_iter().find(|b| symbols.contains(&b.symbol))?;
                egui::Id::new(("live_pole", badge.symbol, badge.group))
            }
            SolveOp::LiveCoil(l) => {
                let symbols = self.solve_symbols(&l.live_coil.device).ok()?;
                let none = Default::default();
                let badge = crate::app::live::coil_badges(project, page, &none, &none)
                    .into_iter()
                    .find(|b| b.output == l.live_coil.output && symbols.contains(&b.symbol))?;
                egui::Id::new(("live_coil", badge.symbol))
            }
            _ => return None,
        };
        ctx.memory(|m| m.area_rect(id)).map(|r| (r.center(), true))
    }

    /// Whether the live view works this pole only on a double-click.
    fn hand_needs_two_clicks(&self, op: &SolveOp) -> bool {
        let SolveOp::LivePole(l) = op else {
            return false;
        };
        let Some(project) = self.document().map(|d| d.project()) else {
            return false;
        };
        self.solve_symbols(&l.live_pole.device)
            .is_ok_and(|s| s.iter().any(|&s| crate::app::live::is_fuse(project, s)))
    }

    /// The pointer's part of "Do it for me", added to the frame's input.
    pub(in crate::app) fn hand_input(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        // A button left down when the hand was taken away is let go.
        if let Some(pos) = self.learn.hand_release.take() {
            raw.events.push(button(pos, false, egui::Modifiers::NONE));
        }
        let Some(mut hand) = self.learn.hand.take() else {
            return;
        };
        if self.learn_here().as_ref() != Some(&hand.here) {
            if let Stage::Release(pos, modifiers, _) = hand.stage {
                raw.events.push(button(pos, false, modifiers));
            }
            return;
        }
        ctx.request_repaint();
        if hand.settle > 0 {
            hand.settle -= 1;
            self.learn.hand = Some(hand);
            return;
        }
        let Some(op) = hand.ops.front().filter(|op| pointed(op)) else {
            self.learn.hand = Some(hand);
            return;
        };
        match hand.stage {
            Stage::Aim => {
                if let SolveOp::UiClick(u) = op {
                    let wanted = u.ui_click.clone();
                    ctx.data_mut(|d| d.insert_temp(crate::app::cabinet::bar::hand_wants(), wanted));
                }
                // Nothing is pressed while a list is still scrolling to the control.
                let moving = crate::app::cabinet::bar::hand_wants().with("moving");
                let frame = ctx.cumulative_frame_nr();
                let target = self.hand_target(ctx, op).filter(|_| {
                    ctx.data(|d| d.get_temp::<u64>(moving))
                        .is_none_or(|at| frame.saturating_sub(at) > 1)
                });
                // A card that scrolls into view moves for a few frames.
                let still = target.is_some_and(|(pos, _)| hand.seen == Some(pos));
                hand.seen = target.map(|(pos, _)| pos);
                if let Some((pos, last)) = target.filter(|_| still) {
                    let shift = matches!(op, SolveOp::LivePole(l) if l.live_pole.shift);
                    let modifiers = if shift {
                        egui::Modifiers::SHIFT
                    } else {
                        egui::Modifiers::NONE
                    };
                    raw.events.push(egui::Event::PointerMoved(pos));
                    hand.again = self.hand_needs_two_clicks(op);
                    hand.stage = Stage::Press(pos, modifiers, last);
                    hand.frames = 0;
                } else {
                    hand.frames += 1;
                    // The button never appeared: the card says it could not.
                    if hand.frames > PATIENCE {
                        return;
                    }
                }
            }
            Stage::Press(pos, modifiers, last) => {
                raw.events.push(egui::Event::ModifiersChanged(modifiers));
                raw.events.push(button(pos, true, modifiers));
                hand.stage = Stage::Release(pos, modifiers, last);
                hand.frames = 0;
            }
            Stage::Release(pos, modifiers, last) => {
                hand.frames += 1;
                // A push button is held; an ordinary control is clicked, not long-pressed, and
                // both clicks of a double-click are short, or egui does not pair them.
                let short = matches!(op, SolveOp::UiClick(_))
                    || hand.again
                    || self.hand_needs_two_clicks(op);
                if hand.frames >= if short { 1 } else { HOLD } {
                    raw.events.push(button(pos, false, modifiers));
                    ctx.data_mut(|d| d.remove::<String>(crate::app::cabinet::bar::hand_wants()));
                    raw.events
                        .push(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
                    hand.frames = 0;
                    if hand.again {
                        hand.again = false;
                        hand.stage = Stage::Press(pos, modifiers, last);
                    } else {
                        if last {
                            hand.ops.pop_front();
                        }
                        hand.seen = None;
                        hand.stage = Stage::Aim;
                        hand.settle = SETTLE;
                    }
                }
            }
        }
        self.learn.hand = Some(hand);
    }

    /// The rest of the hand's operations, run between frames as "Do it for me" runs
    /// them; ends the hand when nothing is left.
    pub(in crate::app) fn hand_step(&mut self, ctx: &egui::Context) {
        let Some(mut hand) = self.learn.hand.take() else {
            return;
        };
        ctx.request_repaint();
        if hand.settle == 0 {
            match hand.ops.front() {
                None => {
                    self.learn.pressed_do_it = Some(std::time::Instant::now());
                    return;
                }
                Some(op) if !pointed(op) => {
                    let op = op.clone();
                    let skip = matches!(&op, SolveOp::Key(k) if k.key == "Escape");
                    if !skip && !matches!(self.solve_op(ctx, &op), Some(Ok(()))) {
                        return;
                    }
                    hand.ops.pop_front();
                    hand.settle = SETTLE;
                }
                Some(_) => {}
            }
        }
        self.learn.hand = Some(hand);
    }
}
