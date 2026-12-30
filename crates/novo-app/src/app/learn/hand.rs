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
/// Controls pressed to open what a folded control is under, before giving up.
const OPENINGS: u32 = 4;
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
    /// Folded-away openings pressed for the current operation.
    opened: u32,
}

#[derive(Clone, Copy)]
enum Stage {
    Aim,
    /// Where, with which keys held, and whether this press finishes the operation
    /// (or only opens what the control is folded under).
    Press(egui::Pos2, egui::Modifiers, bool),
    Release(egui::Pos2, egui::Modifiers, bool),
}

/// Whether this operation needs the pointer.
fn pointed(op: &SolveOp) -> bool {
    matches!(
        op,
        SolveOp::LivePole(_) | SolveOp::LiveCoil(_) | SolveOp::UiClick(_)
    )
}

/// Whether "Do it for me" has a way to do this operation.
fn can_do(op: &SolveOp) -> bool {
    match op {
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
            opened: 0,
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
                // Only a control that is on screen: a learner cannot press one that is not.
                let on_screen = |r: &egui::Rect| ctx.content_rect().contains(r.center());
                if let Some(rect) = self.learn_drawn(&id).filter(on_screen) {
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
                let target = self.hand_target(ctx, op);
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
                // A push button is held; an ordinary control is clicked, not long-pressed.
                let hold = if matches!(op, SolveOp::UiClick(_)) {
                    1
                } else {
                    HOLD
                };
                if hand.frames >= hold {
                    raw.events.push(button(pos, false, modifiers));
                    raw.events
                        .push(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
                    if last {
                        hand.ops.pop_front();
                        hand.opened = 0;
                    } else {
                        hand.opened += 1;
                        // The control never showed: the card says it could not.
                        if hand.opened >= OPENINGS {
                            return;
                        }
                    }
                    hand.seen = None;
                    hand.stage = Stage::Aim;
                    hand.frames = 0;
                    hand.settle = SETTLE;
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
