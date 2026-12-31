//! Device animation in the live view (WS-21): lamps glow, motors turn and
//! coils pull in, driven by the states novo-sim derives
//! (`novo_sim::device_states`). The animation values live in the workbench
//! next to the live view and are never stored in the project. Each value
//! eases towards its target, so a lamp fades and a motor spins up and down
//! instead of jumping.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use eframe::egui;
use novo_core::{PageId, Project, SymbolId, SymbolInstance};
use novo_sim::{
    DeviceStates, Direction, MotorRun, PoleState, TimerKind, TimerProgress, is_coil, is_lamp,
    is_motor, lamp_color,
};
use novo_symbols::{Graphic, Library};
use novo_theme::tokens;

/// Rate at which glow and pull-in ease, per second.
const EASE: f32 = 14.0;
/// The rings round a coil, as a part of half the distance between its pins: just round its box when
/// it is on, and outside that when its timer counts. Wider ones ran through the texts and pin
/// numbers beside it (B7-53).
const COIL_RING: f32 = 0.7;
const TIMER_RING: f32 = 0.95;
/// Width of the lines the canvas draws symbols with, in millimetres.
const SYMBOL_STROKE_MM: f32 = 0.35;
/// Turns per second of a running motor at speed 0.
const TURNS: f32 = 1.2;

#[derive(Default)]
pub(crate) struct Anim {
    /// 0..1 glow of lamps and pull-in of coils.
    level: HashMap<SymbolId, f32>,
    /// Rotation angle (radians) and eased spin factor (-1..1, times speed).
    motors: HashMap<SymbolId, (f32, f32)>,
    /// 0..1 travel of a contact blade from its drawn rest position.
    blades: HashMap<(SymbolId, usize), f32>,
    /// Seconds since the first frame, for shake and pulsing.
    time: f32,
}

/// Page position of the circle in a symbol's artwork (lamp bulb, motor M),
/// else the middle of its pins, with the radius in millimetres.
pub(in crate::app) fn body(
    library: Option<&Library>,
    symbol: &SymbolInstance,
) -> Option<(egui::Vec2, f32)> {
    let circle = library.and_then(|l| l.get(&symbol.symbol.0)).and_then(|s| {
        s.graphics.iter().find_map(|g| match g {
            Graphic::Circle { center, r, .. } => Some((center[0], center[1], *r)),
            _ => None,
        })
    });
    if let Some((x, y, r)) = circle {
        let at = symbol.placement.apply(novo_core::Point::new(x, y));
        return Some((egui::vec2(at.x as f32, at.y as f32), r as f32));
    }
    let pins: Vec<_> = (0..symbol.pins.len())
        .filter_map(|i| symbol.pin_position(i as u16))
        .collect();
    if pins.is_empty() {
        return None;
    }
    let n = pins.len() as f64;
    let x = pins.iter().map(|p| p.x).sum::<f64>() / n;
    let y = pins.iter().map(|p| p.y).sum::<f64>() / n;
    Some((egui::vec2(x as f32, y as f32), 4.0))
}

fn lamp_tint(name: Option<&str>) -> egui::Color32 {
    novo_theme::data::lamp_tint(name)
}

/// Everything one frame of the animation reads.
pub(in crate::app) struct Frame<'a> {
    pub ctx: &'a egui::Context,
    pub canvas: egui::Rect,
    pub zoom: f32,
    pub to_screen: &'a dyn Fn(egui::Vec2) -> egui::Pos2,
    pub project: &'a Project,
    pub library: Option<&'a Library>,
    pub page: PageId,
    pub states: &'a DeviceStates,
    pub energized: &'a BTreeSet<SymbolId>,
    pub poles: &'a PoleState,
    pub timers: &'a BTreeMap<SymbolId, TimerProgress>,
    /// Switch states without easing and show a direction arrow instead of
    /// spinning (Preferences, Simulation).
    pub reduced: bool,
    pub dt: f32,
}

/// The moving blade of one pole, in symbol coordinates.
struct Blade {
    pivot: [f64; 2],
    /// Where the artwork draws the blade.
    rest: [f64; 2],
    /// Where the blade stands when the pole is not as the artwork shows it.
    operated: [f64; 2],
    /// The artwork shows the pole conducting (a normally closed contact).
    closed_at_rest: bool,
    /// The other pole of a changeover, which the same blade makes.
    throw: Option<usize>,
}

impl Blade {
    /// How far the blade is from where the artwork draws it: 0 as drawn, 1 operated, and for a
    /// changeover with neither side made (a centre-off switch) halfway, straight up.
    fn travel(&self, poles: &PoleState, symbol: SymbolId, group: usize) -> f32 {
        let closed = poles.is_closed(symbol, group);
        match self.throw {
            Some(_) if closed => 0.0,
            Some(other) if poles.is_closed(symbol, other) => 1.0,
            Some(_) => 0.5,
            None => f32::from(u8::from(closed != self.closed_at_rest)),
        }
    }
}

/// Finds the blade of one pole in the artwork of a contact, a breaker or an isolator: the
/// slanted line with one end on the pole axis (the pivot) and one off it (the tip). A make
/// contact, a breaker and an isolator swing the tip onto the axis, a break contact to the other
/// side; a changeover throws from one side to the other. Symbols drawn as a box (a solid-state
/// relay, a bank of outputs) have no blade.
fn blade(library: Option<&Library>, symbol: &SymbolInstance, group: usize) -> Option<Blade> {
    let pins = symbol.pass_through.get(group)?;
    if pins.len() != 2 {
        return None;
    }
    let def = library?.get(&symbol.symbol.0)?;
    let name = symbol.symbol.0.rsplit('/').next().unwrap_or("");
    // Drawn open, one blade to a pole (F8-4: switched off looked like on).
    let switchgear = [
        "mcb_",
        "motor_protection_breaker",
        "motor_circuit_protector",
        "rcbo_",
        "rcd_",
        "main_switch_",
        "switch_disconnector_",
        "disconnector_",
    ]
    .iter()
    .any(|prefix| name.starts_with(prefix));
    let contact = def.behavior.kind == "contact";
    if !(switchgear || contact) {
        return None;
    }
    let normally = def
        .behavior
        .params
        .get("normally")
        .and_then(|v| v.as_str())
        .unwrap_or("open");
    let offset = |pin: u16| Some(symbol.pins.get(usize::from(pin))?.offset);
    let [a, b] = [offset(pins[0])?, offset(pins[1])?];
    // A changeover's blade starts at the common, the first pin; any other at the pole's far pin.
    let changeover = contact && normally == "changeover";
    let axis = if changeover { a.x } else { b.x };
    let on_axis = |p: [f64; 2]| (p[0] - axis).abs() < 0.01;
    // This pole's own blade, not the neighbour's.
    let near = |p: [f64; 2]| (p[0] - axis).abs() < 5.0;
    let slanted = def.graphics.iter().filter_map(|g| match g {
        Graphic::Line { from, to, .. } if (from[1] - to[1]).abs() > 0.5 => {
            match (on_axis(*from), on_axis(*to)) {
                (true, false) if near(*to) => Some((*from, *to)),
                (false, true) if near(*from) => Some((*to, *from)),
                _ => None,
            }
        }
        _ => None,
    });
    let (pivot, rest) = slanted.into_iter().next()?;
    let mirrored = [2.0 * axis - rest[0], rest[1]];
    if changeover {
        // Groups come in pairs, the break side first; the one blade belongs to it.
        let made = |other: usize| {
            symbol
                .pass_through
                .get(other)
                .is_some_and(|o| o.first() == pins.first())
        };
        let throw = group.checked_add(1).filter(|&o| made(o))?;
        return Some(Blade {
            pivot,
            rest,
            operated: mirrored,
            closed_at_rest: true,
            throw: Some(throw),
        });
    }
    // The fixed contact above the blade: the end of the vertical line on the axis nearest to it.
    let fixed = def
        .graphics
        .iter()
        .filter_map(|g| match g {
            Graphic::Line { from, to, .. } if on_axis(*from) && on_axis(*to) => Some([*from, *to]),
            _ => None,
        })
        .flatten()
        .filter(|p| p[1] < pivot[1] - 0.5)
        .max_by(|p, q| p[1].total_cmp(&q[1]))?;
    let closed = contact && normally == "closed";
    // A break contact is drawn across a hook beside the axis; a disconnect terminal is drawn
    // standing off its fixed contact, so closed it stands on the axis.
    let hooked = def.graphics.iter().any(|g| {
        matches!(g, Graphic::Line { from, to, .. }
            if (from[1] - to[1]).abs() < 0.01 && (on_axis(*from) || on_axis(*to))
                && near(*from) && near(*to))
    });
    let (operated, closed_at_rest) = match (closed, hooked) {
        (true, true) => (mirrored, true),
        _ => (fixed, false),
    };
    Some(Blade {
        pivot,
        rest,
        operated,
        closed_at_rest,
        throw: None,
    })
}

/// What one frame of painting shares: the painter, the two time steps and the
/// sheet and symbol colours.
struct Pen {
    painter: egui::Painter,
    dt: f32,
    ease_dt: f32,
    sheet: egui::Color32,
    ink: egui::Color32,
}

impl Anim {
    fn ease(&mut self, id: SymbolId, target: f32, dt: f32) -> f32 {
        let v = self.level.entry(id).or_insert(0.0);
        *v += (target - *v) * (1.0 - (-EASE * dt).exp());
        if (*v - target).abs() < 0.005 {
            *v = target;
        }
        *v
    }

    /// Paints the device animation of `f.page` over the canvas and returns
    /// whether anything is still moving (the caller keeps repainting).
    pub(in crate::app) fn paint(&mut self, f: &Frame<'_>) -> bool {
        let dt = f.dt.min(0.1);
        self.time += dt;
        // Reduced motion: levels jump to their target at once.
        let ease_dt = if f.reduced { 10.0 } else { dt };
        let painter = f
            .ctx
            // Background, like the current paths: a window over the sheet must cover it (the
            // Calculations window had lamps and coil marks drawn across it, build 8 walk).
            .layer_painter(egui::LayerId::new(
                egui::Order::Background,
                egui::Id::new("live_anim"),
            ))
            .with_clip_rect(f.canvas);
        let palette = *crate::theme::palette();
        let pen = Pen {
            painter,
            dt,
            ease_dt,
            sheet: novo_theme::canvas::to_color32(palette.sheet),
            ink: novo_theme::canvas::to_color32(palette.symbol),
        };
        let mut moving = false;
        for symbol in f.project.symbols().filter(|s| s.page == f.page) {
            if is_lamp(symbol) {
                moving |= self.paint_lamp(f, &pen, symbol);
            } else if is_motor(symbol) {
                moving |= self.paint_motor(f, &pen, symbol);
            } else if is_coil(symbol) {
                moving |= self.paint_coil(f, &pen, symbol);
            } else {
                for group in 0..symbol.pass_through.len() {
                    if let Some(blade) = blade(f.library, symbol, group) {
                        moving |= self.paint_blade(f, &pen, symbol, group, &blade);
                    }
                }
            }
        }
        moving
    }

    /// A lamp: the glow that fades in and out.
    fn paint_lamp(&mut self, f: &Frame<'_>, pen: &Pen, symbol: &SymbolInstance) -> bool {
        let to_screen = f.to_screen;
        let mut moving = false;
        let lit = f.states.lamps.get(&symbol.id).copied().unwrap_or(false);
        let target = f32::from(u8::from(lit));
        let glow = self.ease(symbol.id, target, pen.ease_dt);
        moving |= glow != target;
        let (Some((at, r)), true) = (body(f.library, symbol), glow > 0.0) else {
            return moving;
        };
        let tint = lamp_tint(lamp_color(f.project, symbol).as_deref());
        let (c, r) = (to_screen(at), r * f.zoom);
        for (scale, alpha) in [(2.6, 0.10), (1.9, 0.16), (1.3, 0.28)] {
            pen.painter
                .circle_filled(c, r * scale, tint.gamma_multiply(alpha * glow));
        }
        pen.painter
            .circle_filled(c, r * 0.85, tint.gamma_multiply(0.9 * glow));
        moving
    }

    /// A motor: the spinning rotor, the hum on a lost phase, the mark of a fault.
    fn paint_motor(&mut self, f: &Frame<'_>, pen: &Pen, symbol: &SymbolInstance) -> bool {
        let to_screen = f.to_screen;
        let mut moving = false;
        let run = f
            .states
            .motors
            .get(&symbol.id)
            .copied()
            .unwrap_or(MotorRun::Stopped);
        let (target, tint) = match run {
            MotorRun::Running { direction, speed } => {
                let sign = if direction == Direction::Forward {
                    1.0
                } else {
                    -1.0
                };
                (
                    sign * (1.0 + f32::from(speed)),
                    crate::theme::ui_palette().success,
                )
            }
            MotorRun::PhaseLoss => (0.0, crate::theme::ui_palette().warning),
            MotorRun::Fault => (0.0, crate::theme::ui_palette().error),
            MotorRun::Stopped => (0.0, crate::theme::ui_palette().text_secondary),
        };
        let (angle, spin) = self.motors.entry(symbol.id).or_insert((0.0, 0.0));
        if f.reduced {
            // No spinning: the arrow below says which way it runs.
            *spin = target;
            *angle = 0.0;
        } else {
            *spin += (target - *spin) * (1.0 - (-3.0 * pen.dt).exp());
            if (*spin - target).abs() < 0.01 {
                *spin = target;
            }
            *angle += *spin * TURNS * std::f32::consts::TAU * pen.dt;
        }
        let angle = *angle;
        let spin = *spin;
        let turning = spin != 0.0;
        moving |= !f.reduced && (turning || spin != target);
        let humming = matches!(run, MotorRun::PhaseLoss);
        let faulty = matches!(run, MotorRun::Fault);
        if !turning && !humming && !faulty {
            return moving;
        }
        moving |= humming && !f.reduced;
        let Some((at, r)) = body(f.library, symbol) else {
            return moving;
        };
        let mut c = to_screen(at);
        let r = r * f.zoom;
        if humming && !f.reduced {
            c.x += (self.time * 60.0).sin() * r * 0.04;
        }
        pen.painter.circle_filled(
            c,
            r * 0.92,
            crate::theme::ui_palette().sunken.gamma_multiply(0.85),
        );
        pen.painter
            .circle_stroke(c, r, egui::Stroke::new(2.0, tint));
        if turning || humming {
            for k in 0..3 {
                let t = angle + k as f32 * std::f32::consts::TAU / 3.0;
                let tip = c + egui::vec2(t.cos(), t.sin()) * r * 0.75;
                pen.painter
                    .line_segment([c, tip], egui::Stroke::new(2.0, tint));
            }
            pen.painter.circle_filled(c, r * 0.12, tint);
            if f.reduced && turning {
                // A chevron above the hub: right for forward, left for reverse.
                let side = spin.signum();
                let tip = c + egui::vec2(side * r * 0.45, -r * 0.5);
                pen.painter.add(egui::Shape::convex_polygon(
                    vec![
                        tip,
                        tip + egui::vec2(-side * r * 0.3, -r * 0.2),
                        tip + egui::vec2(-side * r * 0.3, r * 0.2),
                    ],
                    tint,
                    egui::Stroke::NONE,
                ));
            }
        } else {
            pen.painter.text(
                c,
                egui::Align2::CENTER_CENTER,
                "!",
                egui::FontId::proportional(r),
                tint,
            );
        }
        moving
    }

    /// A coil: the ring that closes in on it as it pulls in, and the ring of a timer counting.
    fn paint_coil(&mut self, f: &Frame<'_>, pen: &Pen, symbol: &SymbolInstance) -> bool {
        let to_screen = f.to_screen;
        let mut moving = false;
        let on = f.energized.contains(&symbol.id);
        let target = f32::from(u8::from(on));
        let pull = self.ease(symbol.id, target, pen.ease_dt);
        moving |= pull != target;
        let (Some(a), Some(b)) = (symbol.pin_position(0), symbol.pin_position(1)) else {
            return moving;
        };
        let mid = egui::vec2(((a.x + b.x) / 2.0) as f32, ((a.y + b.y) / 2.0) as f32);
        let c = to_screen(mid);
        let r = ((b.x - a.x).hypot(b.y - a.y) as f32 * 0.5 * f.zoom).max(10.0);
        if pull > 0.0 {
            pen.painter.circle_stroke(
                c,
                r * (1.6 - (1.6 - COIL_RING) * pull),
                egui::Stroke::new(
                    2.0,
                    crate::theme::ui_palette()
                        .success
                        .gamma_multiply(0.6 * pull),
                ),
            );
        }
        // A timer counting: a ring that fills (on-delay) or drains
        // (off-delay) with the time left.
        if let Some(t) = f.timers.get(&symbol.id) {
            let share = match t.kind {
                TimerKind::OnDelay | TimerKind::Flasher => t.elapsed,
                TimerKind::OffDelay | TimerKind::Interval => 1.0 - t.elapsed,
            } as f32;
            let ring = r * TIMER_RING;
            pen.painter.circle_stroke(
                c,
                ring,
                egui::Stroke::new(1.5, crate::theme::ui_palette().border_strong),
            );
            let steps = 48;
            let used = ((share * steps as f32).ceil() as usize).min(steps);
            let points: Vec<egui::Pos2> = (0..=used)
                .map(|i| {
                    let t = -std::f32::consts::FRAC_PI_2
                        + (i as f32 / steps as f32) * std::f32::consts::TAU;
                    c + egui::vec2(t.cos(), t.sin()) * ring
                })
                .collect();
            if points.len() > 1 {
                pen.painter.add(egui::Shape::line(
                    points,
                    egui::Stroke::new(3.0, crate::theme::ui_palette().warning),
                ));
            }
            pen.painter.text(
                c + egui::vec2(0.0, -ring - 8.0),
                egui::Align2::CENTER_CENTER,
                format!("{:.1} s", t.remaining),
                egui::FontId::proportional(tokens::FONT_SMALL),
                crate::theme::ui_palette().warning,
            );
            moving = true;
        }
        moving
    }

    /// A contact: the blade drawn where it is now, over the one on the drawing.
    fn paint_blade(
        &mut self,
        f: &Frame<'_>,
        pen: &Pen,
        symbol: &SymbolInstance,
        group: usize,
        blade: &Blade,
    ) -> bool {
        let to_screen = f.to_screen;
        let mut moving = false;
        let target = blade.travel(f.poles, symbol.id, group);
        let k = self.blade_ease((symbol.id, group), target, pen.ease_dt);
        moving |= k != target;
        if k == 0.0 {
            return moving;
        }
        let place = |p: [f64; 2]| {
            let at = symbol.placement.apply(novo_core::Point::new(p[0], p[1]));
            to_screen(egui::vec2(at.x as f32, at.y as f32))
        };
        let pivot = place(blade.pivot);
        // The blade has the width of the artwork's own lines.
        let width = (SYMBOL_STROKE_MM * f.zoom).max(1.0);
        // Wipe the drawn blade, then draw it where it is now.
        pen.painter.line_segment(
            [pivot, place(blade.rest)],
            egui::Stroke::new((width * 1.5).max(width + 2.0), pen.sheet),
        );
        let mix = |a: f64, b: f64| a + (b - a) * f64::from(k);
        let tip = place([
            mix(blade.rest[0], blade.operated[0]),
            mix(blade.rest[1], blade.operated[1]),
        ]);
        pen.painter
            .line_segment([pivot, tip], egui::Stroke::new(width, pen.ink));
        moving
    }

    fn blade_ease(&mut self, id: (SymbolId, usize), target: f32, dt: f32) -> f32 {
        let v = self.blades.entry(id).or_insert(0.0);
        *v += (target - *v) * (1.0 - (-EASE * dt).exp());
        if (*v - target).abs() < 0.01 {
            *v = target;
        }
        *v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_core::{Pin, Placement, Point};

    /// Every contact of the library that draws its contacts shows each pole made and broken:
    /// the blade stands somewhere else when the pole changes (B7-912).
    #[test]
    fn every_contact_pole_of_the_library_is_drawn_as_it_stands() {
        let library = Library::builtin().unwrap();
        // Drawn as a box or a block with no contact in it, so there is none to move.
        let boxes = [
            "ssr",
            "outputs_6",
            "outputs_9",
            "outputs_12",
            "outputs_16",
            "ats_3p",
            "light_curtain_rx",
        ];
        let mut wrong = Vec::new();
        for def in library.iter() {
            let name = def.id.rsplit('/').next().unwrap_or("");
            if def.behavior.kind != "contact" || boxes.contains(&name) {
                continue;
            }
            let symbol = placed(&def.id, 0.0, 0.0);
            for group in 0..symbol.pass_through.len() {
                let changeover = def.behavior.params["normally"].as_str() == Some("changeover");
                // One blade serves both sides of a changeover; it sits on the first.
                if changeover && group % 2 == 1 {
                    continue;
                }
                let Some(b) = blade(Some(&library), &symbol, group) else {
                    wrong.push(format!("{}#{group}: no blade", def.id));
                    continue;
                };
                let tip = |closed: bool| {
                    let mut poles = PoleState::default();
                    poles.set(symbol.id, group, closed);
                    if let Some(other) = b.throw {
                        poles.set(symbol.id, other, !closed);
                    }
                    let k = f64::from(b.travel(&poles, symbol.id, group));
                    let x = b.rest[0] + (b.operated[0] - b.rest[0]) * k;
                    [x, b.rest[1] + (b.operated[1] - b.rest[1]) * k]
                };
                if tip(true) == tip(false) {
                    wrong.push(format!("{}#{group}: does not move", def.id));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:?}");
    }

    #[test]
    fn a_two_channel_stop_opens_both_blades_and_a_changeover_throws_over() {
        let library = Library::builtin().unwrap();
        let stop = placed("iec/safety/emergency_stop_2ch", 0.0, 0.0);
        let mut poles = PoleState::default();
        for (group, x) in [0.0, 8.0].into_iter().enumerate() {
            let b = blade(Some(&library), &stop, group).unwrap();
            assert_eq!((b.rest, b.operated), ([x + 4.0, 4.0], [x - 4.0, 4.0]));
            poles.set(stop.id, group, false);
            assert_eq!(b.travel(&poles, stop.id, group), 1.0);
        }
        let co = placed("iec/contacts/changeover", 0.0, 0.0);
        let b = blade(Some(&library), &co, 0).unwrap();
        let mut poles = PoleState::default();
        poles.set(co.id, 0, false);
        poles.set(co.id, 1, true);
        assert_eq!(b.travel(&poles, co.id, 0), 1.0);
        poles.set(co.id, 1, false);
        assert_eq!(b.travel(&poles, co.id, 0), 0.5);
    }

    fn lamp_at(x: f64, y: f64) -> SymbolInstance {
        placed("iec/signalling/lamp", x, y)
    }

    fn placed(key: &str, x: f64, y: f64) -> SymbolInstance {
        let library = Library::builtin().unwrap();
        let def = library.get(key).unwrap();
        let mut s = SymbolInstance {
            id: SymbolId(1),
            page: PageId(1),
            symbol: key.into(),
            placement: Placement::at(Point::new(x, y)),
            role: Default::default(),
            pins: def
                .connections
                .iter()
                .map(|c| Pin::new(c.id.clone(), c.at[0], c.at[1]))
                .collect(),
            bridges: Vec::new(),
            pass_through: def
                .pass_through()
                .paths()
                .iter()
                .map(|p| p.iter().map(|&i| i as u16).collect())
                .collect(),
            feeds: Vec::new(),
            properties: Default::default(),
        };
        s.placement = Placement::at(Point::new(x, y));
        s
    }

    #[test]
    fn the_lamp_bulb_is_found_in_the_artwork() {
        let library = Library::builtin().unwrap();
        let (at, r) = body(Some(&library), &lamp_at(100.0, 50.0)).unwrap();
        // The bulb circle sits 8 mm below the symbol origin, radius 4.
        assert_eq!((at.x, at.y, r), (100.0, 58.0, 4.0));
    }

    #[test]
    fn levels_ease_towards_their_target_and_settle() {
        let mut anim = Anim::default();
        let id = SymbolId(1);
        let first = anim.ease(id, 1.0, 0.016);
        assert!(first > 0.0 && first < 1.0);
        let mut v = first;
        for _ in 0..200 {
            v = anim.ease(id, 1.0, 0.016);
        }
        assert_eq!(v, 1.0);
        assert_eq!(anim.ease(id, 0.0, 10.0), 0.0);
    }

    #[test]
    fn a_make_contact_swings_its_blade_onto_the_axis() {
        let library = Library::builtin().unwrap();
        let b = blade(Some(&library), &placed("iec/contacts/no", 0.0, 0.0), 0).unwrap();
        assert_eq!(b.pivot, [0.0, 11.0]);
        assert_eq!(b.rest, [-4.0, 4.0]);
        assert_eq!(b.operated, [0.0, 5.0]);
        assert!(!b.closed_at_rest);
    }

    #[test]
    fn a_break_contact_swings_its_blade_to_the_other_side() {
        let library = Library::builtin().unwrap();
        let b = blade(Some(&library), &placed("iec/contacts/nc", 0.0, 0.0), 0).unwrap();
        assert_eq!(b.rest, [4.0, 4.0]);
        assert_eq!(b.operated, [-4.0, 4.0]);
        assert!(b.closed_at_rest);
        // Non-contacts have no blade.
        assert!(blade(Some(&library), &lamp_at(0.0, 0.0), 0).is_none());
    }

    #[test]
    fn each_pole_of_a_breaker_has_a_blade_that_closes_onto_its_axis() {
        let library = Library::builtin().unwrap();
        let mut breaker = placed("iec/protection/mcb_3p", 0.0, 0.0);
        let def = library.get(&breaker.symbol.0).unwrap();
        breaker.pins = def
            .connections
            .iter()
            .map(|c| novo_core::Pin::new(&c.id, c.at[0], c.at[1]))
            .collect();
        breaker.pass_through = vec![vec![0, 1], vec![2, 3], vec![4, 5]];
        for (group, x) in [0.0, 8.0, 16.0].into_iter().enumerate() {
            let b = blade(Some(&library), &breaker, group).unwrap();
            assert_eq!(b.pivot, [x, 11.0]);
            assert_eq!(b.operated, [x, 5.0]);
            assert!(!b.closed_at_rest);
        }
    }
}
