//! "Do it for me" for the steps only the pointer can do: it moves to the control and
//! presses it over several frames, through the same input a person's mouse gives, so
//! the step's own check decides whether it is done.

use std::collections::VecDeque;

use eframe::egui;
use novo_learn::lesson::SolveOp;

use crate::app::NovoApp;
use crate::app::learn::labels::anchor_fallback;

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
    /// Controls pressed to unfold the current operation's target, each only once.
    opened: Vec<String>,
    /// Clicks still to follow this one: a fuse is pulled by a double-click, a single one only
    /// picks it.
    again: bool,
}

#[derive(Clone)]
enum Stage {
    Aim,
    /// Where to press, and the opener's name when this press only unfolds.
    Press(egui::Pos2, Click, Option<String>),
    Release(egui::Pos2, Click, Option<String>),
    /// A key down, and the time it is let go.
    Held(egui::Key, egui::Modifiers, f64),
}

#[derive(Clone, Copy)]
struct Click {
    button: egui::PointerButton,
    modifiers: egui::Modifiers,
}

fn plain_enter(op: &SolveOp) -> bool {
    matches!(op, SolveOp::Key(k) if k.key == "Enter" && k.hold.is_none())
}

/// Whether this operation is done through the input a person gives.
fn through_input(op: &SolveOp) -> bool {
    match op {
        SolveOp::LivePole(_)
        | SolveOp::LiveCoil(_)
        | SolveOp::UiClick(_)
        | SolveOp::ListRow(_)
        | SolveOp::TypeText(_) => true,
        // Escape only puts the pointer's tool down, which the card does itself.
        SolveOp::Key(k) => k.key != "Escape",
        _ => false,
    }
}

/// A lesson's key, with `ctrl+` for the control key held.
fn key_of(name: &str) -> Option<(egui::Key, egui::Modifiers)> {
    let (name, modifiers) = match name.strip_prefix("ctrl+") {
        Some(rest) => (rest, egui::Modifiers::COMMAND),
        None => (name, egui::Modifiers::NONE),
    };
    Some((egui::Key::from_name(name)?, modifiers))
}

impl Hand {
    fn next_stage(&mut self) {
        self.stage = Stage::Aim;
        self.frames = 0;
        self.settle = SETTLE;
    }

    fn finish_op(&mut self) {
        self.ops.pop_front();
        self.opened.clear();
        self.next_stage();
    }

    /// A click has landed: a row's menu entry is the next thing to click.
    fn finish_click(&mut self) {
        let entry = match self.ops.front() {
            Some(SolveOp::ListRow(l)) => l.list_row.choose.clone(),
            _ => None,
        };
        match (entry, self.ops.front_mut()) {
            (Some(entry), Some(SolveOp::ListRow(l))) => {
                l.list_row.row = entry;
                l.list_row.right = false;
                l.list_row.choose = None;
                self.next_stage();
            }
            _ => self.finish_op(),
        }
    }

    /// A hand for a step that needs the pointer and nothing it cannot do yet.
    pub(in crate::app) fn for_step(ops: &[SolveOp], here: (String, String)) -> Option<Hand> {
        // Enter on the name field needs no hand: the card carries it out at once.
        let field_enter = |i: usize| {
            plain_enter(&ops[i])
                && i > 0
                && matches!(&ops[i - 1], SolveOp::Command(c) if c.command == "tool.place")
        };
        (0..ops.len())
            .any(|i| through_input(&ops[i]) && !field_enter(i))
            .then(|| Hand {
                ops: ops.iter().cloned().collect(),
                here,
                frames: 0,
                stage: Stage::Aim,
                // The press on the card took the cursor out of the box it was in: the
                // card gives it back before the first operation.
                settle: SETTLE,
                opened: Vec::new(),
                again: false,
            })
    }
}

fn button(pos: egui::Pos2, pressed: bool, click: Click) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button: click.button,
        pressed,
        modifiers: click.modifiers,
    }
}

fn key(key: egui::Key, pressed: bool, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers,
    }
}

/// Where to press next for the control `id`: itself when it is drawn, or else the
/// control that unfolds it, with that control's name.
fn control_target(
    app: &NovoApp,
    id: &str,
    opened: &[String],
) -> Option<(egui::Pos2, Option<String>)> {
    if let Some(rect) = app.learn_drawn(id) {
        return Some((rect.center(), None));
    }
    let mut id = id.to_owned();
    // The longest chain of openers: a format, its row, its menu, the menu button.
    for _ in 0..4 {
        id = anchor_fallback(&id)?;
        if let Some(rect) = app.learn_drawn(&id) {
            // A second press would fold it again.
            return (!opened.contains(&id)).then(|| (rect.center(), Some(id)));
        }
    }
    None
}

impl NovoApp {
    /// Whether the hand does `op` through input now. Enter on the open name field stays
    /// with the card: it takes the name the step's command put there.
    fn hand_types(&self, op: &SolveOp) -> bool {
        let enters_field = plain_enter(op) && self.wb.field.is_open();
        // Escape is the card's (it puts the tool down), except on the wheel a key opened:
        // only the key itself closes that, and a wheel left up takes the next press.
        let shuts_wheel =
            self.wb.pointer.wheel.is_some() && matches!(op, SolveOp::Key(k) if k.key == "Escape");
        (through_input(op) || shuts_wheel) && !enters_field
    }

    /// Where the live view drew the button this operation works.
    fn hand_target(&self, ctx: &egui::Context, op: &SolveOp) -> Option<egui::Pos2> {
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
        ctx.memory(|m| m.area_rect(id)).map(|r| r.center())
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

    /// The pointer's and keyboard's part of "Do it for me", added to the frame's input.
    pub(in crate::app) fn hand_input(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        let Some(mut hand) = self.learn.hand.take() else {
            return;
        };
        if self.learn_here().as_ref() != Some(&hand.here) {
            match hand.stage {
                Stage::Release(pos, click, _) => raw.events.push(button(pos, false, click)),
                Stage::Held(k, modifiers, _) => raw.events.push(key(k, false, modifiers)),
                _ => {}
            }
            // egui keeps modifiers between frames: a shift or ctrl held would stick.
            raw.events
                .push(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
            return;
        }
        ctx.request_repaint();
        if hand.settle > 0 {
            hand.settle -= 1;
            self.learn.hand = Some(hand);
            return;
        }
        // Whether the hand or the card does an operation is decided once, before its first
        // input: a key that is down is let go by the hand, whatever it opened.
        let begun = !matches!(hand.stage, Stage::Aim);
        let Some(op) = hand
            .ops
            .front()
            .filter(|op| begun || self.hand_types(op))
            .cloned()
        else {
            self.learn.hand = Some(hand);
            return;
        };
        match hand.stage.clone() {
            Stage::Aim => match &op {
                SolveOp::TypeText(t) => {
                    // With the cursor in no box the text would be lost, and the step
                    // after it would be done without it.
                    if !ctx.egui_wants_keyboard_input() {
                        hand.frames += 1;
                        if hand.frames <= PATIENCE {
                            self.learn.hand = Some(hand);
                        }
                        return;
                    }
                    // What the box holds is replaced. The Note of a failed check is not:
                    // the reason follows the ends written there.
                    let reason = self
                        .wb
                        .modes
                        .commissioning
                        .as_ref()
                        .is_some_and(|m| m.reason_waits());
                    if !reason && !t.type_text.is_empty() {
                        let all = egui::Modifiers::COMMAND;
                        raw.events.push(egui::Event::ModifiersChanged(all));
                        raw.events.push(key(egui::Key::A, true, all));
                        raw.events.push(key(egui::Key::A, false, all));
                        raw.events
                            .push(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
                    }
                    raw.events.push(egui::Event::Text(t.type_text.clone()));
                    hand.finish_op();
                }
                SolveOp::Key(k) => {
                    let Some((code, modifiers)) = key_of(&k.key) else {
                        return;
                    };
                    let now = ctx.input(|i| i.time);
                    raw.events.push(egui::Event::ModifiersChanged(modifiers));
                    raw.events.push(key(code, true, modifiers));
                    hand.stage = Stage::Held(code, modifiers, now + k.hold.unwrap_or(0.0));
                }
                _ => {
                    let target = match &op {
                        SolveOp::UiClick(u) => control_target(self, &u.ui_click, &hand.opened),
                        SolveOp::ListRow(l) => self
                            .learn_row_rect(&l.list_row.list, &l.list_row.row)
                            .map(|r| (r.center(), None))
                            // The press on the card closed the menu the row is in: open it
                            // again from the control that carries the list's name.
                            .or_else(|| {
                                let menu = &l.list_row.list;
                                (hand.frames > SETTLE && !hand.opened.contains(menu))
                                    .then(|| self.learn_anchor(menu))
                                    .flatten()
                                    .map(|r| (r.center(), Some(menu.clone())))
                            }),
                        _ => self.hand_target(ctx, &op).map(|pos| (pos, None)),
                    };
                    let Some((pos, opener)) = target else {
                        hand.frames += 1;
                        // It never appeared: the card says it could not.
                        if hand.frames <= PATIENCE {
                            self.learn.hand = Some(hand);
                        }
                        return;
                    };
                    let shift = matches!(&op, SolveOp::LivePole(l) if l.live_pole.shift);
                    let right = matches!(&op, SolveOp::ListRow(l) if l.list_row.right);
                    let click = Click {
                        button: if right {
                            egui::PointerButton::Secondary
                        } else {
                            egui::PointerButton::Primary
                        },
                        modifiers: if shift {
                            egui::Modifiers::SHIFT
                        } else {
                            egui::Modifiers::NONE
                        },
                    };
                    raw.events.push(egui::Event::PointerMoved(pos));
                    hand.again = opener.is_none() && self.hand_needs_two_clicks(&op);
                    hand.stage = Stage::Press(pos, click, opener);
                    hand.frames = 0;
                }
            },
            Stage::Press(pos, click, opener) => {
                raw.events
                    .push(egui::Event::ModifiersChanged(click.modifiers));
                raw.events.push(button(pos, true, click));
                hand.stage = Stage::Release(pos, click, opener);
                hand.frames = 0;
            }
            Stage::Release(pos, click, opener) => {
                hand.frames += 1;
                // Both clicks of a double-click are short, or egui does not pair them.
                let two = hand.again || (opener.is_none() && self.hand_needs_two_clicks(&op));
                let held = if two { 1 } else { HOLD };
                if hand.frames >= held {
                    raw.events.push(button(pos, false, click));
                    raw.events
                        .push(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
                    if hand.again {
                        hand.again = false;
                        hand.frames = 0;
                        hand.stage = Stage::Press(pos, click, None);
                    } else {
                        match opener {
                            Some(id) => {
                                hand.opened.push(id);
                                hand.next_stage();
                            }
                            None => hand.finish_click(),
                        }
                    }
                }
            }
            Stage::Held(code, modifiers, until) => {
                if ctx.input(|i| i.time) >= until {
                    raw.events.push(key(code, false, modifiers));
                    raw.events
                        .push(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
                    hand.finish_op();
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
                Some(op) if matches!(hand.stage, Stage::Aim) && !self.hand_types(op) => {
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
