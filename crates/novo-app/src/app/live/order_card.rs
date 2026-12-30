//! "Order of switching": what the last actions switched, in the order the circuit did it, on
//! the Live card, and played slowly on the drawing. The rounds come from
//! [`novo_sim::order`]; this file keeps the last few and words them.

use std::collections::{BTreeSet, VecDeque};

use eframe::egui;
use novo_core::{Netlist, PageId, Project, SymbolId};
use novo_sim::Settled;
use novo_sim::explain::{Verdict, explain_symbol};
use novo_sim::order::{Change, SwitchStep};

use super::symbol_name;

/// How many actions are kept for the saved timeline.
const KEEP: usize = 500;
/// How many of them the card lists.
const SHOWN: usize = 5;
/// Seconds each round is shown when played on the drawing.
const ROUND_SECONDS: f64 = 1.0;

/// One action and what it switched.
struct Event {
    /// Bench seconds after the first action listed (paused time does not count).
    at: f64,
    /// `(round, symbol, what to say)`.
    steps: Vec<(usize, SymbolId, String)>,
}

#[derive(Default)]
pub(in crate::app) struct SwitchHistory {
    events: VecDeque<Event>,
    /// Egui time the slow play of the newest action started at.
    playing: Option<f64>,
    /// The round of the newest action shown while stepping through it.
    stepping: Option<usize>,
    /// When the first action was listed.
    since: Option<f64>,
}

impl SwitchHistory {
    pub(super) fn clear(&mut self) {
        self.events.clear();
        self.since = None;
        self.playing = None;
        self.stepping = None;
    }

    pub(super) fn push(
        &mut self,
        project: &Project,
        now: f64,
        steps: &[SwitchStep],
        why: &dyn Fn(&SwitchStep) -> Option<String>,
    ) {
        if steps.is_empty() {
            return;
        }
        let steps = steps
            .iter()
            .map(|s| {
                let mut text = words(project, s);
                if let Some(why) = why(s) {
                    text = format!("{text} ({why})");
                }
                (s.round, s.symbol, text)
            })
            .collect();
        let at = now - *self.since.get_or_insert(now);
        self.events.push_front(Event { at, steps });
        self.events.truncate(KEEP);
        self.playing = None;
        self.stepping = None;
    }

    /// The numbered lines of every action kept, newest first.
    #[cfg(test)]
    pub(in crate::app) fn all(&self) -> Vec<Vec<String>> {
        self.events.iter().map(lines).collect()
    }

    /// Every action kept, oldest first, with its time: what "Save timeline…" writes.
    pub(super) fn timeline(&self) -> String {
        let mut out = String::from(
            "Order of switching. Times are from the first action; steps within one action are in ideal order, every device taking the same time.\n",
        );
        for event in self.events.iter().rev() {
            out.push_str(&format!("\n+{:.1} s\n", event.at));
            for line in lines(event) {
                out.push_str(&line);
                out.push('\n');
            }
        }
        out
    }

    /// The section on the Live card. `true` when "Save timeline…" was pressed.
    pub(super) fn ui(&mut self, ui: &mut egui::Ui) -> bool {
        let mut save = false;
        let Self {
            events,
            playing,
            stepping,
            ..
        } = self;
        egui::CollapsingHeader::new("Order of switching")
            .id_salt("live_order")
            .default_open(false)
            .show(ui, |ui| {
                let Some(first) = events.front() else {
                    ui.weak("Work a button or switch: what follows is listed here in order.");
                    return;
                };
                let label = if playing.is_some() {
                    "Stop"
                } else {
                    "Play slowly on the drawing"
                };
                let last = rounds(first);
                ui.horizontal_wrapped(|ui| {
                    if ui.small_button(label).clicked() {
                        *stepping = None;
                        *playing = match playing {
                            Some(_) => None,
                            None => Some(ui.input(|i| i.time)),
                        };
                    }
                    match *stepping {
                        None => {
                            if ui
                                .small_button("Step through")
                                .on_hover_text("One step at a time, on the drawing")
                                .clicked()
                            {
                                *playing = None;
                                *stepping = Some(1);
                            }
                        }
                        Some(at) => {
                            if ui
                                .add_enabled(at > 1, egui::Button::new("Back").small())
                                .clicked()
                            {
                                *stepping = Some(at - 1);
                            }
                            if ui
                                .add_enabled(at < last, egui::Button::new("Next step").small())
                                .clicked()
                            {
                                *stepping = Some(at + 1);
                            }
                            if ui.small_button("Done").clicked() {
                                *stepping = None;
                            }
                        }
                    }
                });
                if let Some(at) = *stepping {
                    ui.strong(format!("Step {at} of {last}"));
                }
                ui.label("Last action:");
                for line in lines(first) {
                    ui.add(egui::Label::new(line).wrap());
                }
                for older in events.iter().take(SHOWN).skip(1) {
                    ui.add_space(4.0);
                    ui.weak("Before that:");
                    for line in lines(older) {
                        ui.add(egui::Label::new(egui::RichText::new(line).weak()).wrap());
                    }
                }
                ui.add_space(4.0);
                ui.weak("Ideal order: every device takes the same time.");
                if ui
                    .small_button("Save timeline…")
                    .on_hover_text("Every action so far, with its time, as a text file")
                    .clicked()
                {
                    save = true;
                }
            });
        save
    }

    /// Rings the symbols of the round being played on `page`.
    pub(super) fn paint(
        &mut self,
        ctx: &egui::Context,
        canvas: egui::Rect,
        to_screen: &impl Fn(egui::Vec2) -> egui::Pos2,
        project: &Project,
        page: PageId,
    ) {
        let Some(event) = self.events.front() else {
            return;
        };
        let round = match (self.stepping, self.playing) {
            (Some(at), _) => at,
            (None, Some(start)) => {
                let at = ((ctx.input(|i| i.time) - start) / ROUND_SECONDS) as usize + 1;
                if at > rounds(event) {
                    self.playing = None;
                    return;
                }
                at
            }
            (None, None) => return,
        };
        let painter = ctx
            .layer_painter(egui::LayerId::new(
                egui::Order::Background,
                egui::Id::new("live_order_play"),
            ))
            .with_clip_rect(canvas);
        let ink = crate::theme::ui_palette().warning;
        let now: BTreeSet<SymbolId> = event
            .steps
            .iter()
            .filter(|s| s.0 == round)
            .map(|s| s.1)
            .collect();
        for symbol in now.iter().filter_map(|id| project.symbol(*id)) {
            if symbol.page != page {
                continue;
            }
            let pins: Vec<egui::Pos2> = (0..symbol.pins.len())
                .filter_map(|p| symbol.pin_position(p as u16))
                .map(|p| to_screen(egui::vec2(p.x as f32, p.y as f32)))
                .collect();
            if pins.is_empty() {
                continue;
            }
            let mut around = egui::Rect::NOTHING;
            for p in &pins {
                around.extend_with(*p);
            }
            let around = around.expand(14.0);
            painter.rect_stroke(
                around,
                6.0,
                egui::Stroke::new(3.0, ink),
                egui::StrokeKind::Outside,
            );
            painter.text(
                around.left_top() + egui::vec2(-4.0, -4.0),
                egui::Align2::RIGHT_BOTTOM,
                round.to_string(),
                egui::FontId::proportional(18.0),
                ink,
            );
        }
        if self.playing.is_some() {
            ctx.request_repaint();
        }
    }
}

/// How many rounds an action took.
fn rounds(event: &Event) -> usize {
    event.steps.iter().map(|s| s.0).max().unwrap_or(0)
}

/// "1. -S1 closes", one numbered line per round.
fn lines(event: &Event) -> Vec<String> {
    let mut out: Vec<(usize, String)> = Vec::new();
    for (round, _, text) in &event.steps {
        match out.last_mut() {
            Some((r, line)) if r == round => {
                line.push_str(", ");
                line.push_str(text);
            }
            _ => out.push((*round, text.clone())),
        }
    }
    out.into_iter()
        .map(|(round, text)| format!("{round}. {text}"))
        .collect()
}

/// What a coil that switched says about its supply: the hand devices and contacts it is fed
/// through, or the open one that stops it. `None` for a contact, or with nothing to name.
pub(super) fn reason(
    project: &Project,
    netlist: &Netlist,
    settled: &Settled,
    step: &SwitchStep,
) -> Option<String> {
    let fed = match step.change {
        Change::PullsIn => true,
        Change::DropsOut => false,
        _ => return None,
    };
    let mut names: Vec<String> = Vec::new();
    for pin in explain_symbol(project, netlist, settled, step.symbol) {
        let route = match pin.explanation.verdict {
            Verdict::Carries(route) if fed => route,
            Verdict::Cut(route) if !fed => route,
            _ => continue,
        };
        // For a drop out, a contact that is open at rest anyway (the start button) is not why.
        let rest = novo_sim::rest_state(project);
        let culprits: Vec<_> = route.steps.iter().filter(|hop| hop.closed == fed).collect();
        let changed: Vec<_> = culprits
            .iter()
            .copied()
            .filter(|hop| fed || rest.is_closed(hop.pole.symbol, hop.pole.group))
            .collect();
        for hop in if changed.is_empty() {
            culprits
        } else {
            changed
        } {
            let name = short(project, hop.pole.symbol);
            if !names.contains(&name) {
                names.push(name);
            }
        }
    }
    if names.is_empty() {
        return None;
    }
    Some(match (fed, names.len()) {
        (true, _) => format!("fed through {}", names.join(", ")),
        (false, 1) => format!("{} is open", names[0]),
        (false, _) => format!("{} are open", names.join(", ")),
    })
}

/// The device's own letter and number: "-K1" of "=A1+CAB-K1".
fn short(project: &Project, symbol: SymbolId) -> String {
    let full = symbol_name(project, symbol);
    full.rsplit_once('-')
        .filter(|(_, n)| !n.is_empty())
        .map_or_else(|| full.clone(), |(_, n)| format!("-{n}"))
}

/// "-K1 pulls in", "-K1 13-14 closes".
fn words(project: &Project, step: &SwitchStep) -> String {
    let name = short(project, step.symbol);
    let verb = match step.change {
        Change::Closes => "closes",
        Change::Opens => "opens",
        Change::ChangesOver => "changes over",
        Change::PullsIn => "pulls in",
        Change::DropsOut => "drops out",
    };
    let contact = matches!(
        step.change,
        Change::Closes | Change::Opens | Change::ChangesOver
    );
    // A contactor drawn pole by pole has many pins; two or three name one contact.
    let pins = project
        .symbol(step.symbol)
        .filter(|s| contact && s.pins.len() <= 3)
        .map(|s| {
            s.pins
                .iter()
                .map(|p| p.name.as_str())
                .collect::<Vec<_>>()
                .join("-")
        })
        .filter(|p| !p.is_empty());
    let many = project
        .symbol(step.symbol)
        .is_some_and(|s| contact && s.pins.len() > 3);
    match pins {
        Some(pins) => format!("{name} {pins} {verb}"),
        // "closes" -> "main contacts close".
        None if many => {
            let verb = match step.change {
                Change::Closes => "close",
                Change::Opens => "open",
                _ => "change over",
            };
            format!("{name} main contacts {verb}")
        }
        None => format!("{name} {verb}"),
    }
}

#[cfg(test)]
mod tests {
    use crate::app::gate1_tests::Drive;

    #[test]
    fn pressing_start_lists_what_follows_in_order() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        d.app.learn.reload();
        d.app.learn.use_progress_file(dir.path().join("learn.json"));
        // The test wants the healthy starter. The lesson's next step plants a broken coil
        // wire, and half a second of wall clock moves it there (a loaded machine did).
        d.app.learn.advance_after = std::time::Duration::from_secs(3600);
        d.app.start_lesson("fault-start-dead");
        for _ in 0..3 {
            d.frame();
        }
        for command in [
            r#"{"command": "sim.live"}"#,
            r#"{"live_pole": {"device": "-S1"}}"#,
        ] {
            let op = serde_json::from_str(command).unwrap();
            d.replay_op(&op).unwrap();
            for _ in 0..3 {
                d.frame();
            }
        }
        let actions = d.app.wb.live.order.all();
        let text = d.app.wb.live.order.timeline();
        assert!(
            text.contains("-K1 pulls in") && text.contains("\n+0.0 s\n"),
            "{text}"
        );
        let press = actions
            .iter()
            .find(|lines| {
                lines
                    .iter()
                    .any(|l| l.contains("-K1 pulls in (fed through"))
            })
            .unwrap_or_else(|| panic!("no action pulls in -K1: {actions:?}"));
        assert!(press[0].starts_with("1. -S1"), "{press:?}");
        // Paused, then left alone: the time in the timeline stands still.
        d.app.wb.live.pace.rate = super::super::pace::Rate::Paused;
        let stamps = |text: &str| -> Vec<String> {
            text.lines()
                .filter(|l| l.starts_with('+'))
                .map(str::to_owned)
                .collect()
        };
        for wait in [0, 600] {
            std::thread::sleep(std::time::Duration::from_millis(wait));
            let op = serde_json::from_str(r#"{"live_pole": {"device": "-S1"}}"#).unwrap();
            d.replay_op(&op).unwrap();
            for _ in 0..3 {
                d.frame();
            }
        }
        let after = stamps(&d.app.wb.live.order.timeline());
        assert!(after.len() >= stamps(&text).len() + 2, "{after:?}");
        assert_eq!(
            after[after.len() - 2],
            after[after.len() - 1],
            "two paused actions carry one time: {after:?}"
        );
        d.app.wb.live.leave();
        assert!(d.app.wb.live.order.all().is_empty(), "gone with the view");
    }
}
