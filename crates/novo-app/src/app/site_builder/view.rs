//! Drawing and mouse handling of the Factory builder window.

use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Vec2};
use novo_site::interface::Direction;
use novo_site::model::{AreaKind, LinkKind, PortKind, PortRef, Severity};
use novo_theme::kit;

use super::{Acts, Sel, SiteBuilder, board_feed, logic, start, walkthrough};
use crate::theme::ui_palette;

const GRID_MM: f64 = 100.0;
const PORT_HIT: f32 = 9.0;
/// The least distance on screen between two ports on one edge of a machine, so that each can
/// be told apart and clicked when the view is zoomed out.
const PORT_GAP: f32 = 11.0;

/// Pushes one machine's ports apart along their edge when the zoom has drawn them closer
/// than [`PORT_GAP`]. The middle of each edge's ports stays where it was.
pub(super) fn spread_ports(spots: &mut [(PortRef, PortKind, Pos2)]) {
    for side in 0..3 {
        let on: Vec<usize> = (0..spots.len())
            .filter(|&n| logic::port_side(spots[n].1) == side)
            .collect();
        let (Some(&a), Some(&b)) = (on.first(), on.last()) else {
            continue;
        };
        let along_x = side == 2;
        let at = |p: Pos2| if along_x { p.x } else { p.y };
        let (lo, hi) = (at(spots[a].2), at(spots[b].2));
        let gaps = (on.len() - 1) as f32;
        if gaps == 0.0 || (hi - lo) >= gaps * PORT_GAP {
            continue;
        }
        let start = (lo + hi) / 2.0 - gaps * PORT_GAP / 2.0;
        for (k, &n) in on.iter().enumerate() {
            let v = start + k as f32 * PORT_GAP;
            if along_x {
                spots[n].2.x = v;
            } else {
                spots[n].2.y = v;
            }
        }
    }
}

/// The last message (linked, refused and why), over the foot of the plan. It takes no room in
/// the layout, so the plan does not move under the pointer when a long one appears.
fn notice(ui: &mut egui::Ui, win: &SiteBuilder, canvas: Rect) {
    let Some(text) = &win.notice else {
        return;
    };
    let p = ui_palette();
    let area = canvas.shrink(6.0);
    let mut over = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(area)
            .layout(egui::Layout::bottom_up(egui::Align::Min)),
    );
    egui::Frame::new()
        .fill(p.raised)
        .inner_margin(4.0)
        .corner_radius(3.0)
        .show(&mut over, |ui| {
            ui.add(
                egui::Label::new(egui::RichText::new(text).color(p.text_secondary))
                    .wrap()
                    .selectable(false),
            );
        });
}

/// Colour and dash of a link type: one palette role each, so a drawing reads
/// the same on every site.
pub(super) fn link_style(kind: LinkKind) -> (Color32, bool, &'static str) {
    let p = ui_palette();
    match kind {
        LinkKind::Power => (p.error, false, "Power"),
        LinkKind::Signal => (p.info, false, "Signal"),
        LinkKind::Interlock => (p.accent_hover, true, "Interlock"),
        LinkKind::Safety => (p.warning, false, "Safety"),
        LinkKind::Bus => (p.text_secondary, true, "Bus"),
        LinkKind::Process => (p.success, false, "Process"),
    }
}

fn area_kind_word(k: AreaKind) -> &'static str {
    match k {
        AreaKind::ControlRoom => "Control room",
        AreaKind::MccRoom => "MCC room",
        AreaKind::ProcessHall => "Process hall",
        AreaKind::Yard => "Yard",
        AreaKind::CraneBay => "Crane bay",
        AreaKind::Warehouse => "Warehouse",
        AreaKind::Other => "Other",
    }
}

/// The code and name on the plan, with the kind only where the name does not say it.
fn area_label(code: &str, name: &str, kind: AreaKind) -> String {
    let word = area_kind_word(kind);
    if name.eq_ignore_ascii_case(word) {
        format!("+{code} {name}")
    } else {
        format!("+{code} {name} ({word})")
    }
}

const ALL_LINKS: [LinkKind; 6] = [
    LinkKind::Power,
    LinkKind::Signal,
    LinkKind::Interlock,
    LinkKind::Safety,
    LinkKind::Bus,
    LinkKind::Process,
];

/// The named views of the plan.
const LAYERS: [(&str, &[LinkKind]); 5] = [
    ("Everything", &ALL_LINKS),
    ("Power", &[LinkKind::Power]),
    (
        "Control",
        &[LinkKind::Signal, LinkKind::Interlock, LinkKind::Safety],
    ),
    ("Network", &[LinkKind::Bus]),
    ("Process", &[LinkKind::Process]),
];

const AREA_KINDS: [AreaKind; 7] = [
    AreaKind::ControlRoom,
    AreaKind::MccRoom,
    AreaKind::ProcessHall,
    AreaKind::Yard,
    AreaKind::CraneBay,
    AreaKind::Warehouse,
    AreaKind::Other,
];

/// The plan of a Generate in words a person uses.
fn plain_counts(counts: &[(String, usize)]) -> String {
    let parts: Vec<String> = counts
        .iter()
        .map(|(kind, n)| {
            let word = match kind.as_str() {
                "create" => "new",
                "update" => "changed",
                "keep" => "unchanged",
                "remove" => "removed",
                "conflict" => "edited by hand",
                other => other,
            };
            format!("{n} {word}")
        })
        .collect();
    format!("Pages and drawing sets: {}.", parts.join(", "))
}

fn count(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}

/// Plan millimetres to screen and back.
struct Map {
    rect: Rect,
    zoom: f32,
    origin: (f64, f64),
}

impl Map {
    fn to_screen(&self, x: f64, y: f64) -> Pos2 {
        Pos2::new(
            self.rect.left() + ((x - self.origin.0) as f32) * self.zoom,
            self.rect.top() + ((y - self.origin.1) as f32) * self.zoom,
        )
    }
    fn to_mm(&self, p: Pos2) -> (f64, f64) {
        (
            self.origin.0 + f64::from((p.x - self.rect.left()) / self.zoom),
            self.origin.1 + f64::from((p.y - self.rect.top()) / self.zoom),
        )
    }
    fn rect_of(&self, r: &novo_site::model::Rect) -> Rect {
        Rect::from_min_max(
            self.to_screen(r.x, r.y),
            self.to_screen(r.x + r.w, r.y + r.h),
        )
    }
}

pub(super) fn body(ui: &mut egui::Ui, win: &mut SiteBuilder, acts: &mut Acts) {
    let todo = win
        .findings
        .iter()
        .filter(|f| f.severity != Severity::Info)
        .count();
    kit::step_bar(
        ui,
        &kit::SUITE_STEPS,
        &mut win.step,
        &[None, None, Some(todo)],
    );
    ui.separator();
    match win.step {
        0 => start::show(ui, win, acts),
        2 => check(ui, win),
        3 => deliver(ui, win, acts),
        _ => design(ui, win, acts),
    }
}

/// Every finding of the site, with room to read it.
fn check(ui: &mut egui::Ui, win: &SiteBuilder) {
    egui::ScrollArea::vertical()
        .id_salt("site_check")
        .show(ui, |ui| findings_panel(ui, win));
}

/// What the site can hand over.
fn deliver(ui: &mut egui::Ui, win: &mut SiteBuilder, acts: &mut Acts) {
    let p = ui_palette();
    let empty = win.site.instances.is_empty();
    if empty {
        ui.colored_label(
            p.text_tertiary,
            "Place a machine first: there is nothing to deliver.",
        );
    }
    ui.horizontal(|ui| {
        if ui
            .add_enabled(!empty, egui::Button::new("Site report"))
            .clicked()
        {
            win.report = Some(super::report::Tab::default());
        }
        ui.label("Machine list, loads, cables and findings, with CSV export.");
    });
    ui.horizontal(|ui| {
        if ui
            .add_enabled(!empty, egui::Button::new("Generate…"))
            .clicked()
        {
            acts.generate_preview = true;
        }
        ui.label("Shows what would be written into the project before it is.");
    });
    preview_banner(ui, win, acts);
}

fn design(ui: &mut egui::Ui, win: &mut SiteBuilder, acts: &mut Acts) {
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new(&win.site.name).strong());
        ui.label(format!(
            "{}, {}, {}",
            count(win.site.instances.len(), "machine"),
            count(win.site.links.len(), "link"),
            count(win.site.areas.len(), "area")
        ));
        if !win.site.instances.is_empty() && ui.button("Site report").clicked() {
            win.report = Some(super::report::Tab::default());
        }
        if !win.site.instances.is_empty() && ui.button("3D walk").clicked() {
            win.walk = Some(super::walk::Walk::new(&win.site));
        }
        if ui.button("Machine list").clicked() {
            win.import = Some(Default::default());
        }
        if ui.button("Add area").clicked() {
            acts.add_area = true;
        }
        if ui.button("Fit").clicked() {
            win.fitted = false;
        }
        let gen_btn = ui.add_enabled(
            !win.site.instances.is_empty(),
            egui::Button::new("Generate…"),
        );
        if gen_btn.clicked() {
            acts.generate_preview = true;
        }
    });
    preview_banner(ui, win, acts);
    let h = (ui.available_height() - 4.0).max(280.0);
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(176.0, h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_min_size(Vec2::new(176.0, h));
                ui.set_max_width(176.0);
                palette(ui, win);
            },
        );
        let right = 262.0;
        let w = (ui.available_width() - right - 8.0).max(320.0);
        let (resp, painter) = plan_area(ui, Vec2::new(w, h));
        plan(ui, win, &resp, &painter);
        notice(ui, win, resp.rect);
        ui.allocate_ui_with_layout(
            Vec2::new(right, h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_min_size(Vec2::new(right, h));
                ui.set_max_width(right);
                inspector(ui, win);
            },
        );
    });
}

/// What Generate would do, with the button that does it.
fn preview_banner(ui: &mut egui::Ui, win: &mut SiteBuilder, acts: &mut Acts) {
    let p = ui_palette();
    if let Some(pre) = win.preview.clone() {
        egui::Frame::new()
            .fill(p.info_wash)
            .inner_margin(6.0)
            .show(ui, |ui| {
                ui.label(plain_counts(&pre.counts));
                if let Some(into) = &pre.into {
                    ui.colored_label(p.warning, into);
                }
                if pre.board_feeders > 0 {
                    ui.label(format!(
                        "Including a switchboard with {} drawn: main and control circuits, cables and cabinet.",
                        count(pre.board_feeders, "motor feeder")
                    ));
                    if pre.board_safety {
                        ui.label("With a safety relay section for the emergency stop (the risk assessment decides the level).");
                    }
                }
                if pre.plc_signals > 0 {
                    ui.label(format!(
                        "Including a PLC cabinet with {} wired to their devices.",
                        count(pre.plc_signals, "signal")
                    ));
                }
                // Not while an error holds Generate back: nothing is drawn again then.
                for what in pre.redrawn.iter().filter(|_| win.errors() == 0) {
                    ui.label(format!(
                        "{what}: drawn again with the new answers (not changed by hand)."
                    ));
                }
                for n in &pre.notes {
                    ui.colored_label(p.warning, n);
                }
                for c in &pre.conflicts {
                    ui.colored_label(p.warning, c);
                }
                let undrawn: Vec<&str> = win
                    .site
                    .instances
                    .values()
                    .filter(|i| logic::generator_note(i).is_some())
                    .map(|i| i.name.as_str())
                    .collect();
                if !undrawn.is_empty() {
                    ui.colored_label(
                        p.warning,
                        format!(
                            "No schematics yet, only a summary page, for: {}.",
                            undrawn.join(", ")
                        ),
                    );
                }
                ui.horizontal(|ui| {
                    let blocked = win.errors() > 0;
                    let go = if pre.into.is_some() {
                        "Add to this project"
                    } else {
                        "Generate the project"
                    };
                    if ui
                        .add_enabled(!blocked, egui::Button::new(go))
                        .on_disabled_hover_text("The site has errors: see Findings")
                        .clicked()
                    {
                        acts.generate_apply = true;
                    }
                    if ui.button("Cancel").clicked() {
                        win.preview = None;
                    }
                });
                if let Some(why) = logic::blocked_reason(&win.findings) {
                    ui.colored_label(p.error, why);
                }
            });
    }
}

fn palette(ui: &mut egui::Ui, win: &mut SiteBuilder) {
    let p = ui_palette();
    ui.label(egui::RichText::new("Machines").strong());
    egui::ScrollArea::vertical()
        .id_salt("site_palette")
        .show(ui, |ui| {
            let mut kit = String::new();
            for (i, e) in win.palette.iter().enumerate() {
                if e.kit != kit {
                    kit = e.kit.clone();
                    ui.add_space(4.0);
                    ui.colored_label(
                        p.text_tertiary,
                        if kit == "core" {
                            "Core stand-ins".to_string()
                        } else {
                            format!("Kit {kit}")
                        },
                    );
                }
                let on = win.armed == Some(i);
                let r = ui
                    .selectable_label(on, &e.name)
                    .on_hover_text(format!(
                        "{} x {} mm, {} ports{}",
                        e.snapshot.width_mm,
                        e.snapshot.depth_mm,
                        e.snapshot.ports.len(),
                        if e.snapshot.stub {
                            ". A placeholder with simple behaviour."
                        } else {
                            ""
                        }
                    ));
                if r.clicked() {
                    win.armed = if on { None } else { Some(i) };
                    win.pending = None;
                }
            }
            if win.palette.iter().all(|e| e.kit == "core") {
                ui.add_space(6.0);
                ui.colored_label(
                    p.text_tertiary,
                    "Install a kit (pumping, conveyor, crane, MCC, PLC, building) from Add-ons and its machines appear here.",
                );
            }
            for why in &win.palette_problems {
                ui.colored_label(p.warning, why);
            }
        });
}

fn fit(win: &mut SiteBuilder, size: Vec2) {
    let mut lo = (f64::MAX, f64::MAX);
    let mut hi = (f64::MIN, f64::MIN);
    let mut add = |r: novo_site::model::Rect| {
        lo = (lo.0.min(r.x), lo.1.min(r.y));
        hi = (hi.0.max(r.x + r.w), hi.1.max(r.y + r.h));
    };
    for i in win.site.instances.values() {
        add(i.footprint());
    }
    for a in win.site.areas.values() {
        if let Some(o) = a.outline {
            add(o);
        }
    }
    if lo.0 > hi.0 {
        lo = (0.0, 0.0);
        hi = (20_000.0, 12_000.0);
    }
    let (w, h) = ((hi.0 - lo.0).max(1000.0), (hi.1 - lo.1).max(1000.0));
    let z = (f64::from(size.x) / (w * 1.15)).min(f64::from(size.y) / (h * 1.15));
    win.zoom = (z as f32).clamp(0.005, 2.0);
    win.origin = (
        lo.0 - (f64::from(size.x) / f64::from(win.zoom) - w) / 2.0,
        lo.1 - (f64::from(size.y) / f64::from(win.zoom) - h) / 2.0,
    );
    win.fitted = true;
}

/// The floor plan's drawing area. Its identity is fixed, not taken from its
/// place among the widgets: a panel that opens or closes during a drag must
/// not lose the release.
fn plan_area(ui: &mut egui::Ui, size: Vec2) -> (egui::Response, egui::Painter) {
    let (_, rect) = ui.allocate_space(size);
    let resp = ui.interact(
        rect,
        egui::Id::new("site_floor_plan"),
        Sense::click_and_drag(),
    );
    let painter = ui.painter_at(rect);
    (resp, painter)
}

fn plan(ui: &mut egui::Ui, win: &mut SiteBuilder, resp: &egui::Response, painter: &egui::Painter) {
    let p = ui_palette();
    let rect = resp.rect;
    if !win.fitted {
        fit(win, rect.size());
    }
    // Zoom about the pointer, pan with the middle or right button or an empty drag.
    if resp.hovered() {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy != 0.0
            && let Some(at) = resp.hover_pos()
        {
            let map = Map {
                rect,
                zoom: win.zoom,
                origin: win.origin,
            };
            let before = map.to_mm(at);
            win.zoom = (win.zoom * (1.0 + dy * 0.002)).clamp(0.005, 2.0);
            win.origin = (
                before.0 - f64::from((at.x - rect.left()) / win.zoom),
                before.1 - f64::from((at.y - rect.top()) / win.zoom),
            );
        }
    }
    let gesture = two_fingers(ui, win, resp);
    let map = Map {
        rect,
        zoom: win.zoom,
        origin: win.origin,
    };
    let painter = painter.with_clip_rect(rect);
    painter.rect_filled(rect, 4.0, p.sunken);
    // Grid every metre, lighter than the machines.
    let step = if win.zoom < 0.02 { 5000.0 } else { 1000.0 };
    let (x0, y0) = map.to_mm(rect.left_top());
    let (x1, y1) = map.to_mm(rect.right_bottom());
    let grid = Stroke::new(1.0, p.border_subtle.gamma_multiply(0.5));
    let mut gx = (x0 / step).floor() * step;
    while gx < x1 {
        let a = map.to_screen(gx, y0);
        painter.line_segment([a, Pos2::new(a.x, rect.bottom())], grid);
        gx += step;
    }
    let mut gy = (y0 / step).floor() * step;
    while gy < y1 {
        let a = map.to_screen(x0, gy);
        painter.line_segment([a, Pos2::new(rect.right(), a.y)], grid);
        gy += step;
    }
    // Room and machine names, painted over the ports so no circle hides a letter.
    let mut names: Vec<(egui::Shape, Rect)> = Vec::new();
    // Areas.
    for a in win.site.areas.values() {
        let Some(o) = a.outline else { continue };
        let r = map.rect_of(&o);
        let on = win.sel == Sel::Area(a.id);
        painter.rect_filled(r, 2.0, p.panel.gamma_multiply(0.6));
        painter.rect_stroke(
            r,
            2.0,
            Stroke::new(
                if on { 2.0 } else { 1.0 },
                if on { p.accent } else { p.border_strong },
            ),
            egui::StrokeKind::Inside,
        );
        // The label wraps inside its room and never runs over the neighbour.
        let galley = painter.layout(
            area_label(&a.code, &a.name, a.kind),
            FontId::proportional(12.0),
            p.text_secondary,
            (r.width() - 12.0).max(24.0),
        );
        let at = r.left_top() + Vec2::new(6.0, 4.0);
        let inside = Rect::from_min_size(at, galley.size()).intersect(r.shrink(2.0));
        names.push((egui::Shape::galley(at, galley, p.text_secondary), inside));
    }
    // Cable trays and pipe corridors, under the links.
    for tray in win.plan.trays.values() {
        let pts: Vec<Pos2> = tray
            .points
            .iter()
            .map(|&(x, y)| map.to_screen(x, y))
            .collect();
        painter.add(egui::Shape::line(pts, Stroke::new(4.0, p.border_strong)));
    }
    // Remember where every port is, for links and hit tests.
    let mut spots: Vec<(PortRef, PortKind, Pos2)> = Vec::new();
    for i in win.site.instances.values() {
        let first = spots.len();
        for (id, kind, (x, y)) in logic::port_spots(i) {
            spots.push((PortRef::new(i.id, &id), kind, map.to_screen(x, y)));
        }
        spread_ports(&mut spots[first..]);
    }
    let at = |r: &PortRef| spots.iter().find(|s| &s.0 == r).map(|s| s.2);
    // Links under the machines.
    let mut link_hit: Option<novo_site::model::LinkId> = None;
    // A lifting finger takes the pointer away in the same frame as its
    // release: the tap still has to find the port or machine under it.
    let pointer = resp.hover_pos().or_else(|| {
        resp.clicked()
            .then(|| resp.interact_pointer_pos())
            .flatten()
    });
    for l in win.site.links.values() {
        let (Some(a), Some(b)) = (at(&l.from), at(&l.to)) else {
            continue;
        };
        if win.hidden.contains(&l.kind) {
            continue;
        }
        let (col, dashed, _) = link_style(l.kind);
        // With a machine selected, what does not touch it steps back.
        let col = match win.sel {
            Sel::Instance(id) if l.from.instance != id && l.to.instance != id => {
                col.gamma_multiply(0.25)
            }
            _ => col,
        };
        let mid = (a.x + b.x) / 2.0;
        let path = [a, Pos2::new(mid, a.y), Pos2::new(mid, b.y), b];
        let on = win.sel == Sel::Link(l.id);
        let stroke = Stroke::new(if on { 3.0 } else { 1.6 }, col);
        if dashed {
            painter.extend(egui::Shape::dashed_line(&path, stroke, 6.0, 4.0));
        } else {
            painter.add(egui::Shape::line(path.to_vec(), stroke));
        }
        if let Some(m) = pointer {
            for w in path.windows(2) {
                if dist_to_segment(m, w[0], w[1]) < 5.0 {
                    link_hit = Some(l.id);
                }
            }
        }
    }
    // Machines.
    let mut body_hit: Option<novo_site::model::InstanceId> = None;
    let mut labels: Vec<egui::Rect> = Vec::new();
    for i in win.site.instances.values() {
        let r = map.rect_of(&i.footprint());
        let on = win.sel == Sel::Instance(i.id);
        let fill = if i.snapshot.stub {
            p.raised
        } else {
            p.accent_wash
        };
        painter.rect_filled(r, 3.0, fill);
        painter.rect_stroke(
            r,
            3.0,
            Stroke::new(
                if on { 2.0 } else { 1.0 },
                if on { p.accent } else { p.border_strong },
            ),
            egui::StrokeKind::Inside,
        );
        // The name sits just above the box, left-aligned, so it never runs over the ports on the
        // edges, whatever the size of the machine. Where names would lie on top of each other
        // only the tag is written, and nothing where even that has no room.
        let colour = if on { p.accent } else { p.text_primary };
        let focus = on || pointer.is_some_and(|m| r.contains(m));
        let choices = [format!("{} {}", i.tag_prefix, i.name), i.tag_prefix.clone()];
        for (n, text) in choices.into_iter().enumerate() {
            let galley = painter.layout_no_wrap(text, FontId::proportional(12.0), colour);
            let at = r.left_top() - Vec2::new(0.0, 3.0 + galley.size().y);
            let room = egui::Rect::from_min_size(at, galley.size());
            let free = !labels
                .iter()
                .any(|l: &egui::Rect| l.intersects(room.expand(1.0)));
            if free || (focus && n == 0) {
                labels.push(room);
                names.push((egui::Shape::galley(at, galley, colour), room));
                break;
            }
        }
        if pointer.is_some_and(|m| r.contains(m)) {
            body_hit = Some(i.id);
        }
    }
    // Ports on top.
    let mut port_hit: Option<(PortRef, PortKind)> = None;
    let mut nearest = PORT_HIT;
    for (r, kind, pos) in &spots {
        let kind_col = link_style(kind_link(*kind)).0;
        let linked = win.site.links.values().any(|l| &l.from == r || &l.to == r);
        let armed = win.pending.as_ref() == Some(r);
        painter.circle(
            *pos,
            if armed { 6.0 } else { 4.0 },
            if linked || armed { kind_col } else { p.sunken },
            Stroke::new(1.5, kind_col),
        );
        if let Some(d) = pointer.map(|m| m.distance(*pos))
            && d <= nearest
        {
            nearest = d;
            port_hit = Some((r.clone(), *kind));
        }
    }
    for (shape, at) in names {
        painter.rect_filled(at.expand(1.0), 2.0, p.sunken.gamma_multiply(0.85));
        painter.with_clip_rect(at.expand(1.0)).add(shape);
    }
    // The link being drawn follows the pointer.
    if let (Some(from), Some(m)) = (&win.pending, pointer)
        && let Some(a) = at(from)
    {
        painter.line_segment([a, m], Stroke::new(1.5, p.accent));
    }
    // Hover text for a port.
    if let Some((r, kind)) = &port_hit
        && let Ok((inst, port)) = win.site.port(r)
    {
        let label = port.shown().to_owned();
        resp.clone().on_hover_ui_at_pointer(|ui| {
            ui.label(format!("{} {}: {}", inst.name, label, kind.word()));
            if !port.role.is_empty() {
                ui.label(format!("role {}", port.role));
            }
        });
    }
    if !gesture {
        interact(ui, win, resp, &map, port_hit, body_hit, link_hit);
    }
    // Empty-plan hint.
    if win.site.instances.is_empty() && win.site.areas.is_empty() {
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "Pick a machine on the left, then click here to place it.",
            FontId::proportional(14.0),
            p.text_tertiary,
        );
    }
}

/// Two fingers pan and pinch the plan. True until the last finger lifts: no
/// click or drag counts meanwhile, and a machine one finger had moved goes back.
fn two_fingers(ui: &egui::Ui, win: &mut SiteBuilder, resp: &egui::Response) -> bool {
    let (fingers, any) = ui.input(|i| (i.multi_touch(), i.any_touches()));
    if let Some(t) = fingers
        && resp.rect.contains(t.start_pos)
        && ui.ctx().layer_id_at(t.start_pos) == Some(resp.layer_id)
    {
        win.two_fingers = true;
        // The point under the old centre of the fingers ends up under the new one.
        let map = Map {
            rect: resp.rect,
            zoom: win.zoom,
            origin: win.origin,
        };
        let held = map.to_mm(t.center_pos - t.translation_delta);
        win.zoom = (win.zoom * t.zoom_delta).clamp(0.005, 2.0);
        win.origin = (
            held.0 - f64::from((t.center_pos.x - resp.rect.left()) / win.zoom),
            held.1 - f64::from((t.center_pos.y - resp.rect.top()) / win.zoom),
        );
    }
    let gesture = win.two_fingers;
    win.two_fingers &= any;
    if gesture
        && let Some((id, (x, y))) = win.drag_from.take()
        && let Ok(i) = win.site.instance(id)
    {
        let mut placement = i.placement;
        (placement.x_mm, placement.y_mm) = (x, y);
        if win.site.move_instance(id, placement).is_ok() {
            win.changed();
        }
    }
    gesture
}

fn kind_link(k: PortKind) -> LinkKind {
    k.link_kind()
}

fn dist_to_segment(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let len2 = ab.length_sq();
    if len2 == 0.0 {
        return p.distance(a);
    }
    let t = (((p - a).dot(ab)) / len2).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

#[allow(clippy::too_many_arguments)]
fn interact(
    ui: &mut egui::Ui,
    win: &mut SiteBuilder,
    resp: &egui::Response,
    map: &Map,
    port_hit: Option<(PortRef, PortKind)>,
    body_hit: Option<novo_site::model::InstanceId>,
    link_hit: Option<novo_site::model::LinkId>,
) {
    let delta = resp.drag_delta();
    // Keys.
    if (resp.hovered() || resp.has_focus()) && ui.input(|i| i.key_pressed(egui::Key::Delete)) {
        delete_selected(win);
    }
    // Dragging: a machine moves, an area moves, anything else pans.
    if resp.dragged_by(egui::PointerButton::Primary) {
        let d = (f64::from(delta.x / map.zoom), f64::from(delta.y / map.zoom));
        match win.sel {
            Sel::Instance(id)
                if resp.drag_started()
                    || ui.memory(|m| {
                        m.data
                            .get_temp::<bool>(egui::Id::new("site_drag_inst"))
                            .unwrap_or(false)
                    }) =>
            {
                ui.memory_mut(|m| m.data.insert_temp(egui::Id::new("site_drag_inst"), true));
                if let Ok(i) = win.site.instance(id) {
                    let mut pl = i.placement;
                    pl.x_mm += d.0;
                    pl.y_mm += d.1;
                    if win.site.move_instance(id, pl).is_ok() {
                        win.changed();
                    }
                }
            }
            _ => {
                win.origin.0 -= d.0;
                win.origin.1 -= d.1;
            }
        }
    }
    if resp.drag_started_by(egui::PointerButton::Primary) {
        // Decide what the drag moves from what is under the pointer when it starts.
        ui.memory_mut(|m| m.data.insert_temp(egui::Id::new("site_drag_inst"), false));
        if port_hit.is_none()
            && let Some(id) = body_hit
        {
            win.sel = Sel::Instance(id);
            win.drag_from = win
                .site
                .instance(id)
                .ok()
                .map(|i| (id, (i.placement.x_mm, i.placement.y_mm)));
            ui.memory_mut(|m| m.data.insert_temp(egui::Id::new("site_drag_inst"), true));
        }
    }
    if resp.drag_stopped() {
        win.drag_from = None;
        // Snap a moved machine to the grid when the drag ends.
        if let Sel::Instance(id) = win.sel
            && ui.memory(|m| {
                m.data
                    .get_temp::<bool>(egui::Id::new("site_drag_inst"))
                    .unwrap_or(false)
            })
            && let Ok(i) = win.site.instance(id)
        {
            let mut pl = i.placement;
            pl.x_mm = (pl.x_mm / GRID_MM).round() * GRID_MM;
            pl.y_mm = (pl.y_mm / GRID_MM).round() * GRID_MM;
            if win.site.move_instance(id, pl).is_ok() {
                win.changed();
            }
        }
        ui.memory_mut(|m| m.data.insert_temp(egui::Id::new("site_drag_inst"), false));
    }
    if !resp.clicked_by(egui::PointerButton::Primary) {
        return;
    }
    let Some(pos) = resp.interact_pointer_pos() else {
        return;
    };
    if let Some((r, _)) = port_hit {
        match win.pending.take() {
            None => {
                win.pending = Some(r);
                win.armed = None;
                win.notice = Some("Click the port to link it to".into());
            }
            Some(first) => match logic::link_by_hand(&mut win.site, &win.ratings, first, r) {
                Ok(id) => {
                    win.sel = Sel::Link(id);
                    win.notice = Some("Linked".into());
                    win.changed();
                }
                Err(why) => win.notice = Some(why),
            },
        }
    } else if let Some(armed) = win.armed.filter(|_| body_hit.is_none()) {
        let (x, y) = map.to_mm(pos);
        let entry = win.palette[armed].clone();
        match logic::place(&mut win.site, &entry, x, y, GRID_MM) {
            Ok(id) => {
                win.sel = Sel::Instance(id);
                win.notice = None;
                win.changed();
            }
            Err(why) => win.notice = Some(why),
        }
    } else if let Some(id) = body_hit {
        // A click on a machine selects it, also while placing: nothing is dropped on top.
        win.sel = Sel::Instance(id);
        win.pending = None;
        win.armed = None;
    } else if let Some(id) = link_hit {
        win.sel = Sel::Link(id);
    } else {
        let (x, y) = map.to_mm(pos);
        win.pending = None;
        win.sel = win
            .site
            .areas
            .values()
            .find(|a| {
                a.outline
                    .is_some_and(|o| x >= o.x && x <= o.x + o.w && y >= o.y && y <= o.y + o.h)
            })
            .map_or(Sel::None, |a| Sel::Area(a.id));
    }
}

fn delete_selected(win: &mut SiteBuilder) {
    let res = match win.sel {
        Sel::Instance(id) => win.site.remove_instance(id),
        Sel::Link(id) => logic::unlink(&mut win.site, &win.ratings, id),
        Sel::Area(id) => win.site.remove_area(id),
        Sel::None => return,
    };
    match res {
        Ok(()) => {
            win.sel = Sel::None;
            win.changed();
        }
        Err(e) => win.notice = Some(e.to_string()),
    }
}

fn inspector(ui: &mut egui::Ui, win: &mut SiteBuilder) {
    let p = ui_palette();
    egui::ScrollArea::vertical()
        .id_salt("site_inspector")
        // Always shown, so a cut-off column reads as one that scrolls.
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
        .show(ui, |ui| {
            walkthrough_panel(ui, win);
            supply_panel(ui, win);
            ui.label(egui::RichText::new("Selection").strong());
            match win.sel {
                Sel::Instance(id) => instance_panel(ui, win, id),
                Sel::Area(id) => area_panel(ui, win, id),
                Sel::Link(id) => link_panel(ui, win, id),
                Sel::None => {
                    ui.colored_label(p.text_tertiary, "Nothing selected.");
                }
            }
            ui.add_space(8.0);
            ui.separator();
            ui.label(egui::RichText::new("Show on the plan").strong());
            ui.horizontal_wrapped(|ui| {
                for (name, shown) in LAYERS {
                    let on = ALL_LINKS
                        .iter()
                        .all(|k| shown.contains(k) != win.hidden.contains(k));
                    if ui.selectable_label(on, name).clicked() {
                        win.hidden = ALL_LINKS
                            .into_iter()
                            .filter(|k| !shown.contains(k))
                            .collect();
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                for k in ALL_LINKS {
                    let (c, _, w) = link_style(k);
                    let shown = !win.hidden.contains(&k);
                    let text = egui::RichText::new(w).color(if shown {
                        c
                    } else {
                        c.gamma_multiply(0.35)
                    });
                    if ui.selectable_label(false, text).clicked() {
                        if shown {
                            win.hidden.insert(k);
                        } else {
                            win.hidden.remove(&k);
                        }
                    }
                }
            });
            ui.add_space(8.0);
            ui.separator();
            findings_panel(ui, win);
        });
}

/// The fault current of the site's supply, which breakers and building boards are judged by.
fn supply_panel(ui: &mut egui::Ui, win: &mut SiteBuilder) {
    let p = ui_palette();
    let now = win.site.supply.short_circuit_ka;
    let mut ka = now.value;
    ui.label(egui::RichText::new(board_feed::SUPPLY_FIELD).strong());
    ui.horizontal(|ui| {
        let drag = egui::DragValue::new(&mut ka)
            .range(0.5..=100.0)
            .speed(0.1)
            .suffix(" kA");
        if ui.add(drag).changed() {
            win.site.supply.short_circuit_ka = novo_site::model::Quantity::entered(ka);
            win.changed();
        }
        ui.small_button("?").on_hover_text(
            "The largest short-circuit current the supply can deliver at the main switchboard. \
             Ask the grid operator for it, or work it out from the supply transformer's rating \
             and impedance voltage.",
        );
    });
    if now.basis.is_assumed() {
        ui.colored_label(
            p.text_tertiary,
            "Assumed: a typical value, not your site's. Enter the real one.",
        );
    }
    ui.add_space(8.0);
}

/// The walkthrough of a shipped example: offered when the site is one, read step by step.
fn walkthrough_panel(ui: &mut egui::Ui, win: &mut SiteBuilder) {
    let Some(steps) = walkthrough::steps_for(&win.site) else {
        return;
    };
    let p = ui_palette();
    let mut go = None;
    match win.tour.filter(|n| *n < steps.len()) {
        None => {
            if ui.button("Start walkthrough").clicked() {
                go = Some(Some(0));
            }
        }
        Some(n) => {
            let step = &steps[n];
            ui.label(egui::RichText::new(format!("Step {} of {}", n + 1, steps.len())).strong());
            ui.label(egui::RichText::new(step.title).color(p.text_secondary));
            ui.label(step.text);
            ui.horizontal(|ui| {
                if ui.add_enabled(n > 0, egui::Button::new("Back")).clicked() {
                    go = Some(Some(n.saturating_sub(1)));
                }
                if n + 1 < steps.len() && ui.button("Next step").clicked() {
                    go = Some(Some(n + 1));
                }
                if ui.button("End walkthrough").clicked() {
                    go = Some(None);
                }
            });
        }
    }
    if let Some(next) = go {
        win.tour = next;
        if let Some(n) = next {
            win.sel = walkthrough::focused(&win.site, &steps[n]).map_or(Sel::None, Sel::Instance);
        }
    }
    ui.add_space(8.0);
    ui.separator();
}

fn instance_panel(ui: &mut egui::Ui, win: &mut SiteBuilder, id: novo_site::model::InstanceId) {
    let p = ui_palette();
    let Ok(inst) = win.site.instance(id) else {
        return;
    };
    let mut name = inst.name.clone();
    let mut estop = inst.needs_estop;
    let mut mains = inst.fed_by_mains;
    let hands_on = inst
        .snapshot
        .ports
        .iter()
        .any(|q| q.kind == PortKind::PowerOut);
    let areas: Vec<(novo_site::model::AreaId, String)> = win
        .site
        .areas
        .values()
        .map(|a| (a.id, format!("+{} {}", a.code, a.name)))
        .collect();
    let mut area = inst.area;
    let info = format!(
        "{}  {} x {} mm\n{}",
        inst.tag_prefix,
        inst.snapshot.width_mm,
        inst.snapshot.depth_mm,
        logic::source_of(inst)
    );
    ui.colored_label(p.text_secondary, info);
    if let Some(note) = logic::generator_note(inst) {
        ui.colored_label(p.warning, note);
    }
    let mut changed = false;
    if ui.text_edit_singleline(&mut name).changed()
        && !name.trim().is_empty()
        && let Ok(i) = win.site.instance_mut(id)
    {
        i.name = name;
        changed = true;
    }
    let mut choices = vec![(None, "No area".to_string())];
    choices.extend(areas.iter().map(|(a, label)| (Some(*a), label.clone())));
    if kit::dropdown_of(ui, "site_inst_area", &mut area, &choices) {
        let _ = win.site.set_instance_area(id, area);
        changed = true;
    }
    if ui
        .checkbox(&mut estop, "Emergency stop must reach this machine")
        .changed()
        && let Ok(i) = win.site.instance_mut(id)
    {
        i.needs_estop = estop;
        changed = true;
    }
    if hands_on
        && ui
            .checkbox(&mut mains, "The site's mains comes in here")
            .changed()
    {
        // A site has one point of connection: ticking it here unticks the others.
        let ids: Vec<_> = win.site.instances.keys().copied().collect();
        for other in ids {
            if let Ok(i) = win.site.instance_mut(other) {
                i.fed_by_mains = mains && other == id;
            }
        }
        changed = true;
    }
    ui.horizontal(|ui| {
        if ui.button("Rotate 90°").clicked()
            && let Ok(i) = win.site.instance(id)
        {
            let mut pl = i.placement;
            pl.rotation_deg = (pl.rotation_deg + 90) % 360;
            if win.site.move_instance(id, pl).is_ok() {
                changed = true;
            }
        }
        if ui.button("Remove").clicked() {
            delete_selected(win);
            changed = false;
        }
    });
    changed |= board_fields(ui, win, id);
    if let Ok(i) = win.site.instance(id) {
        ui.add_space(4.0);
        ui.colored_label(p.text_tertiary, "Ports");
        for port in &i.snapshot.ports {
            let r = PortRef::new(id, &port.id);
            let n = win
                .site
                .links
                .values()
                .filter(|l| l.from == r || l.to == r)
                .count();
            // A stop signal goes from an output to an input, so say which this is.
            let way = logic::signal_direction(&win.ratings, &i.snapshot.module_id, port).map_or(
                "",
                |d| match d {
                    Direction::In => ", input",
                    Direction::Out => ", output",
                    Direction::Both => "",
                },
            );
            ui.label(format!(
                "{} ({}{way}) {}",
                if port.label.is_empty() {
                    &port.id
                } else {
                    &port.label
                },
                port.kind.word(),
                if n == 0 {
                    String::new()
                } else {
                    format!("- {n} link")
                }
            ));
        }
    }
    if changed {
        win.changed();
    }
}

fn area_panel(ui: &mut egui::Ui, win: &mut SiteBuilder, id: novo_site::model::AreaId) {
    let Some(a) = win.site.areas.get_mut(&id) else {
        return;
    };
    let mut changed = false;
    changed |= ui.text_edit_singleline(&mut a.name).changed();
    ui.label(format!("Code +{}", a.code));
    let kinds = AREA_KINDS.map(|k| (k, area_kind_word(k)));
    changed |= kit::dropdown_of(ui, "site_area_kind", &mut a.kind, &kinds);
    if let Some(o) = a.outline.as_mut() {
        egui::Grid::new("site_area_grid").show(ui, |ui| {
            for (label, v, min) in [
                ("x", &mut o.x, f64::MIN),
                ("y", &mut o.y, f64::MIN),
                ("width", &mut o.w, 500.0),
                ("depth", &mut o.h, 500.0),
            ] {
                ui.label(label);
                let field = kit::NumberField::new(v).unit("mm").step(50.0);
                changed |= ui.add(field.range(min..=f64::MAX)).changed();
                ui.end_row();
            }
        });
    }
    if ui.button("Remove area").clicked() {
        delete_selected(win);
        return;
    }
    if changed {
        win.changed();
    }
}

/// The fault current at a selected board, with the feeder it is worked out from. Returns whether
/// the user changed the feeder.
fn board_fields(
    ui: &mut egui::Ui,
    win: &mut SiteBuilder,
    id: novo_site::model::InstanceId,
) -> bool {
    let fed = board_feed::with_routed(&win.site, &win.plan);
    let Some(inst) = fed.instances.get(&id).filter(|i| board_feed::is_board(i)) else {
        return false;
    };
    let p = ui_palette();
    let feed = board_feed::feed(&fed, inst);
    let mut length = feed.length_m;
    let mut section = feed.section_mm2;
    ui.label(egui::RichText::new("Fault current at this board").strong());
    ui.colored_label(
        if feed.refused() {
            p.error
        } else {
            p.text_secondary
        },
        feed.basis(),
    );
    // The board where the mains comes in has no feeder to describe.
    if feed.length_from == board_feed::From::Mains {
        return false;
    }
    let mut set = None;
    egui::Grid::new("site_board_feed")
        .num_columns(2)
        .show(ui, |ui| {
            ui.label("Feeder length (m)");
            let drag = egui::DragValue::new(&mut length)
                .range(0.0..=1000.0)
                .speed(0.5)
                .custom_formatter(|m, _| {
                    if m > 0.0 {
                        format!("{m:.1}")
                    } else {
                        "not entered".to_owned()
                    }
                });
            if ui.add(drag).changed() {
                set = Some((board_feed::LENGTH, length));
            }
            ui.end_row();
            ui.label("Feeder section (mm2)");
            let choices: Vec<(f64, String)> = [2.5, 4.0, 6.0, 10.0, 16.0, 25.0, 35.0, 50.0, 70.0]
                .map(|s: f64| (s, s.to_string()))
                .to_vec();
            if novo_theme::kit::dropdown_of_sized(
                ui,
                "site_feeder_mm2",
                &mut section,
                &choices,
                64.0,
            ) {
                set = Some((board_feed::SECTION, section));
            }
            ui.end_row();
        });
    let Some((key, value)) = set else {
        return false;
    };
    let Ok(i) = win.site.instance_mut(id) else {
        return false;
    };
    i.wizard.insert(key.to_owned(), value.to_string());
    true
}

fn link_panel(ui: &mut egui::Ui, win: &mut SiteBuilder, id: novo_site::model::LinkId) {
    let p = ui_palette();
    let Some(l) = win.site.links.get(&id).cloned() else {
        return;
    };
    let name = |r: &PortRef| {
        win.site
            .port(r)
            .map(|(i, port)| format!("{} {}", i.name, port.shown()))
            .unwrap_or_default()
    };
    let (c, _, w) = link_style(l.kind);
    ui.colored_label(c, w);
    ui.label(format!("{} to {}", name(&l.from), name(&l.to)));
    let routed = novo_site::plan::route::route_all(&win.site, &win.plan);
    if let Some(r) = routed.routes.get(&id) {
        ui.colored_label(
            p.text_secondary,
            format!(
                "Length {:.1} m{} (planning value with slack)",
                r.length_m,
                if r.straight {
                    ", straight, no tray"
                } else {
                    ""
                }
            ),
        );
    }
    if ui.button("Remove link").clicked() {
        delete_selected(win);
    }
}

fn findings_panel(ui: &mut egui::Ui, win: &SiteBuilder) {
    let p = ui_palette();
    ui.label(egui::RichText::new(format!("Findings ({})", win.findings.len())).strong());
    if win.findings.is_empty() {
        ui.colored_label(p.success, "No findings.");
    }
    for f in &win.findings {
        let col = match f.severity {
            Severity::Error => p.error,
            Severity::Warning => p.warning,
            Severity::Info => p.info,
        };
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(col, f.code);
            ui.label(&f.message).on_hover_text(f.basis);
        });
    }
}

#[cfg(test)]
mod touch_tests {
    use super::*;
    use egui::{Event, TouchPhase};

    fn finger(id: u64, phase: TouchPhase, x: f32, y: f32) -> Event {
        Event::Touch {
            device_id: egui::TouchDeviceId(1),
            id: egui::TouchId(id),
            phase,
            pos: Pos2::new(x, y),
            force: None,
        }
    }

    fn frame(ctx: &egui::Context, win: &mut SiteBuilder, events: Vec<Event>) {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0))),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| {
                    let size = ui.available_size();
                    let (resp, painter) = plan_area(ui, size);
                    plan(ui, win, &resp, &painter);
                    notice(ui, win, resp.rect);
                });
        });
        out.textures_delta.clear();
    }

    #[test]
    fn a_pinch_zooms_the_plan_about_its_centre() {
        let ctx = egui::Context::default();
        let mut win = SiteBuilder::new(novo_site::model::Site::new("T"), Default::default(), None);
        frame(&ctx, &mut win, Vec::new());
        let zoom = win.zoom;
        let origin = win.origin;
        let under_mid = |zoom: f32, origin: (f64, f64)| {
            (
                origin.0 + f64::from(400.0 / zoom),
                origin.1 + f64::from(300.0 / zoom),
            )
        };
        let held = under_mid(zoom, origin);
        let pointer = Event::PointerMoved(Pos2::new(300.0, 300.0));
        frame(
            &ctx,
            &mut win,
            vec![finger(1, TouchPhase::Start, 300.0, 300.0), pointer],
        );
        frame(
            &ctx,
            &mut win,
            vec![finger(2, TouchPhase::Start, 500.0, 300.0)],
        );
        frame(
            &ctx,
            &mut win,
            vec![
                finger(1, TouchPhase::Move, 200.0, 300.0),
                finger(2, TouchPhase::Move, 600.0, 300.0),
            ],
        );
        assert!((win.zoom / zoom - 2.0).abs() < 0.05, "{}", win.zoom / zoom);
        let now = under_mid(win.zoom, win.origin);
        assert!((now.0 - held.0).abs() < 50.0 && (now.1 - held.1).abs() < 50.0);
    }

    #[test]
    fn a_second_finger_puts_a_dragged_machine_back() {
        let ctx = egui::Context::default();
        let mut win = SiteBuilder::new(novo_site::model::Site::new("T"), Default::default(), None);
        let e = win.palette[0].clone();
        let id = super::super::logic::place(&mut win.site, &e, 1000.0, 1000.0, GRID_MM).unwrap();
        frame(&ctx, &mut win, Vec::new());
        // One finger has dragged the machine two metres.
        let mut moved = win.site.instances[&id].placement;
        win.drag_from = Some((id, (moved.x_mm, moved.y_mm)));
        let start = moved.x_mm;
        moved.x_mm += 2000.0;
        win.site.move_instance(id, moved).unwrap();
        frame(
            &ctx,
            &mut win,
            vec![
                finger(1, TouchPhase::Start, 300.0, 300.0),
                Event::PointerMoved(Pos2::new(300.0, 300.0)),
            ],
        );
        frame(
            &ctx,
            &mut win,
            vec![finger(2, TouchPhase::Start, 500.0, 300.0)],
        );
        assert_eq!(win.site.instances[&id].placement.x_mm, start);
    }

    #[test]
    fn a_finger_tap_picks_a_machine() {
        let ctx = egui::Context::default();
        let mut win = SiteBuilder::new(novo_site::model::Site::new("T"), Default::default(), None);
        let e = win.palette[0].clone();
        let id = super::super::logic::place(&mut win.site, &e, 4000.0, 4000.0, GRID_MM).unwrap();
        frame(&ctx, &mut win, Vec::new());
        frame(&ctx, &mut win, Vec::new());
        let mid = win.site.instances[&id].footprint();
        let at = Pos2::new(
            ((mid.x + mid.w / 2.0 - win.origin.0) as f32) * win.zoom,
            ((mid.y + mid.h / 2.0 - win.origin.1) as f32) * win.zoom,
        );
        let button = |pressed| Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(
            &ctx,
            &mut win,
            vec![
                finger(1, TouchPhase::Start, at.x, at.y),
                Event::PointerMoved(at),
                button(true),
            ],
        );
        frame(
            &ctx,
            &mut win,
            vec![
                finger(1, TouchPhase::End, at.x, at.y),
                button(false),
                Event::PointerGone,
            ],
        );
        assert!(matches!(win.sel, Sel::Instance(picked) if picked == id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Event;

    /// One frame of the panel. The centre of the field's number, when it is on screen.
    fn frame(ctx: &egui::Context, win: &mut SiteBuilder, events: Vec<Event>) -> Option<Pos2> {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0))),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| supply_panel(ui, win));
        });
        out.textures_delta.clear();
        out.shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text().ends_with(" kA") => {
                Some(t.pos + t.galley.size() / 2.0)
            }
            _ => None,
        })
    }

    /// Presses on the field and drags to each point in turn; the value after each.
    fn drag(points: &[f32]) -> Vec<novo_site::model::Quantity> {
        let ctx = egui::Context::default();
        let mut win = SiteBuilder::new(novo_site::model::Site::new("T"), Default::default(), None);
        frame(&ctx, &mut win, Vec::new());
        let at = frame(&ctx, &mut win, Vec::new()).expect("the field is drawn");
        let to = |x: f32| Event::PointerMoved(at + Vec2::new(x, 0.0));
        let press = Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        };
        frame(&ctx, &mut win, vec![to(0.0), press]);
        points
            .iter()
            .map(|x| {
                frame(&ctx, &mut win, vec![to(*x)]);
                win.site.supply.short_circuit_ka
            })
            .collect()
    }

    #[test]
    fn dragging_the_supply_field_moves_it_a_tenth_of_a_ka_per_point() {
        let got = drag(&[20.0, 120.0]);
        assert!(!got[1].basis.is_assumed(), "a dragged value is the user's");
        let moved = got[1].value - got[0].value;
        assert!((moved - 10.0).abs() < 0.5, "{got:?}");
    }

    #[test]
    fn the_supply_field_runs_from_half_a_ka_to_a_hundred() {
        assert_eq!(drag(&[20.0, -3000.0])[1].value, 0.5);
        assert_eq!(drag(&[20.0, 3000.0])[1].value, 100.0);
    }

    #[test]
    fn the_supply_field_leaves_a_small_gap_below_it() {
        let ctx = egui::Context::default();
        let mut win = SiteBuilder::new(novo_site::model::Site::new("T"), Default::default(), None);
        let mut gap = 0.0;
        for _ in 0..2 {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0))),
                ..Default::default()
            };
            let mut below = 0.0;
            let mut out = ctx.run_ui(input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    supply_panel(ui, &mut win);
                    below = ui.label("next").rect.top();
                });
            });
            out.textures_delta.clear();
            let note = out.shapes.iter().find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text().starts_with("Assumed") => {
                    Some(t.pos.y + t.galley.size().y)
                }
                _ => None,
            });
            gap = below - note.expect("the note is drawn");
        }
        let spacing = ctx.global_style().spacing.item_spacing.y;
        assert!(
            (gap - spacing - 8.0).abs() < 4.0,
            "{gap}, spacing {spacing}"
        );
    }

    fn board_win(length: Option<&str>) -> (SiteBuilder, novo_site::model::InstanceId) {
        let module = novo_site::interface::ModuleDescriptor::from_toml(include_str!(
            "../../../../../addons/building-kit/pack/data/modules/board-3ph.module.toml"
        ))
        .unwrap();
        let entry = super::super::logic::entry_of(&module);
        let mut win = SiteBuilder::new(novo_site::model::Site::new("T"), Default::default(), None);
        let id =
            super::super::logic::place(&mut win.site, &entry, 1000.0, 1000.0, GRID_MM).unwrap();
        if let Some(length) = length {
            let inst = win.site.instance_mut(id).unwrap();
            inst.wizard
                .insert(board_feed::LENGTH.to_owned(), length.to_owned());
        }
        (win, id)
    }

    /// One frame of the board's fields; every text on screen with its centre.
    fn board_frame(
        ctx: &egui::Context,
        win: &mut SiteBuilder,
        id: novo_site::model::InstanceId,
        events: Vec<Event>,
    ) -> Vec<(String, Pos2)> {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0))),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                board_fields(ui, win, id);
            });
        });
        out.textures_delta.clear();
        out.shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => {
                    Some((t.galley.text().to_owned(), t.pos + t.galley.size() / 2.0))
                }
                _ => None,
            })
            .collect()
    }

    /// Drags the length field, which shows `shown`, to each point; the stored length after each.
    fn drag_length(start: Option<&str>, shown: &str, points: &[f32]) -> Vec<f64> {
        let ctx = egui::Context::default();
        let (mut win, id) = board_win(start);
        board_frame(&ctx, &mut win, id, Vec::new());
        let texts = board_frame(&ctx, &mut win, id, Vec::new());
        let at = texts
            .iter()
            .find(|(t, _)| t == shown)
            .unwrap_or_else(|| panic!("{shown} is not on screen: {texts:?}"))
            .1;
        let to = |x: f32| Event::PointerMoved(at + Vec2::new(x, 0.0));
        let press = Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        };
        board_frame(&ctx, &mut win, id, vec![to(0.0), press]);
        points
            .iter()
            .map(|x| {
                board_frame(&ctx, &mut win, id, vec![to(*x)]);
                win.site.instances[&id]
                    .wizard
                    .get(board_feed::LENGTH)
                    .map_or(f64::NAN, |v| v.parse().unwrap())
            })
            .collect()
    }

    #[test]
    fn dragging_the_feeder_length_moves_it_half_a_metre_per_point() {
        let got = drag_length(Some("100"), "100.0", &[20.0, 120.0]);
        assert!((got[1] - got[0] - 50.0).abs() < 2.0, "{got:?}");
    }

    #[test]
    fn the_feeder_length_runs_from_nothing_to_a_kilometre() {
        assert_eq!(drag_length(Some("10"), "10.0", &[-20.0, -3000.0])[1], 0.0);
        assert_eq!(drag_length(Some("10"), "10.0", &[20.0, 3000.0])[1], 1000.0);
    }

    #[test]
    fn the_feeder_length_says_not_entered_only_while_there_is_none() {
        for (length, shown) in [(None, "not entered"), (Some("0.5"), "0.5")] {
            let ctx = egui::Context::default();
            let (mut win, id) = board_win(length);
            board_frame(&ctx, &mut win, id, Vec::new());
            let texts = board_frame(&ctx, &mut win, id, Vec::new());
            assert!(texts.iter().any(|(t, _)| t == shown), "{shown}: {texts:?}");
        }
    }
}
