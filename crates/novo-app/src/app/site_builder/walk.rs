//! A walk through the site in 3D: the areas as low-walled rooms, the machines standing on the
//! floor in the shape of what they are, the cable trays overhead and the links between them.
//!
//! Where the user finds it: Simulate > Factory builder > 3D walk. It is a picture for getting a
//! feel of the layout, not a measurement: machines are drawn from their footprint and height.

use std::sync::Arc;

use eframe::egui;
use glam::Vec3;
use novo_site::model::{InstanceId, LinkKind, Site};
use novo_site::plan::PlanData;
use novo_view3d::camera::ViewPreset;
use novo_view3d::palette::View3dTheme;
use novo_view3d::widget::{View3d, ViewOptions};
use novo_view3d::{
    Aabb, Item, ItemId, ItemKind, Look, MeshLibrary, PlateFrame, Pose, Scene, Shape, Wire,
};

use super::logic;

const VIEW_ID: u64 = 0x0051_7e3d;
const EYE_MM: f32 = 1700.0;
const STEP_MM_PER_S: f32 = 3500.0;
const TURN_PER_S: f32 = 1.6;
const TRAY_MM: f32 = 2800.0;
const LINK_MM: f32 = 2600.0;
const WALL_MM: f32 = 1100.0;

/// What the walk remembers between frames.
pub(in crate::app) struct Walk {
    view: View3d,
    library: Arc<MeshLibrary>,
    scene: Option<(Site, PlanData, Arc<Scene>)>,
    /// Where the walker stands on the floor (plan x, plan y), mm.
    pos: (f32, f32),
    /// Heading in radians; 0 looks towards the top of the plan.
    heading: f32,
    pitch: f32,
    overview: bool,
    /// The machine the tour is at and the seconds spent on the way to it.
    tour: Option<(usize, f32)>,
    needs_fit: bool,
}

impl Walk {
    /// A walk that starts in front of the site, looking into it.
    pub(in crate::app) fn new(site: &Site) -> Self {
        let b = floor(site);
        Self {
            view: View3d::new(VIEW_ID),
            library: Arc::new(MeshLibrary::new()),
            scene: None,
            pos: ((b.0 + b.2) / 2.0, b.3 + 3000.0),
            heading: 0.0,
            pitch: -0.12,
            overview: true,
            tour: None,
            needs_fit: true,
        }
    }

    fn forward(&self) -> (f32, f32) {
        (self.heading.sin(), -self.heading.cos())
    }

    /// Walks `ahead` and `aside` millimetres along the way the walker faces.
    fn step(&mut self, ahead: f32, aside: f32) {
        let (fx, fy) = self.forward();
        self.pos.0 += fx * ahead - fy * aside;
        self.pos.1 += fy * ahead + fx * aside;
    }
}

/// The extents of the site on the floor: (left, top, right, bottom), mm.
fn floor(site: &Site) -> (f32, f32, f32, f32) {
    let rects = site
        .areas
        .values()
        .filter_map(|a| a.outline)
        .chain(site.instances.values().map(|i| i.footprint()));
    let mut b: Option<(f32, f32, f32, f32)> = None;
    for r in rects {
        let (x0, y0, x1, y1) = (
            r.x as f32,
            r.y as f32,
            (r.x + r.w) as f32,
            (r.y + r.h) as f32,
        );
        b = Some(b.map_or((x0, y0, x1, y1), |b| {
            (b.0.min(x0), b.1.min(y0), b.2.max(x1), b.3.max(y1))
        }));
    }
    b.unwrap_or((0.0, 0.0, 10_000.0, 8_000.0))
}

struct Builder {
    scene: Scene,
    next: u64,
}

impl Builder {
    fn id(&mut self, kind: ItemKind) -> ItemId {
        self.next += 1;
        ItemId::new(kind, self.next)
    }

    /// A box with its corner at plan `(x, y)`, `up` above the floor.
    fn solid(&mut self, kind: ItemKind, at: (f32, f32, f32), size: (f32, f32, f32), tint: [u8; 3]) {
        let (x, y, up) = at;
        let (w, d, h) = size;
        // The item's box is centred on x and y and grows along +z; x is the plan's x, y is up
        // and z is the plan's y.
        let mut item = Item::new(
            self.id(kind),
            Shape::Box,
            Pose::at(Vec3::new(x + w / 2.0, up + h / 2.0, y)),
            Vec3::new(w, h, d),
        );
        item.tint = Some(tint);
        self.scene.push(item);
    }

    fn label(&mut self, text: &str) {
        if let Some(item) = self.scene.items.last_mut() {
            item.label = Some(Arc::from(text));
        }
    }

    fn line(&mut self, points: Vec<Vec3>, radius: f32, tint: [u8; 3]) {
        let id = self.id(ItemKind::Wire);
        self.scene.wires.push(Wire {
            id,
            points,
            radius,
            tint: Some(tint),
            stripe: None,
            mark: Default::default(),
            label: None,
        });
    }
}

const STEEL: [u8; 3] = [150, 156, 162];
const DARK: [u8; 3] = [70, 74, 80];
const CABINET: [u8; 3] = [198, 196, 188];
const BELT: [u8; 3] = [45, 48, 52];
const BLUE: [u8; 3] = [60, 110, 170];
const GREEN: [u8; 3] = [70, 140, 90];
const RED: [u8; 3] = [190, 50, 40];
const YELLOW: [u8; 3] = [220, 180, 40];

/// Draws one machine in its footprint, in the shape of what its module is.
fn machine(b: &mut Builder, module: &str, x: f32, y: f32, w: f32, d: f32, h: f32) {
    let has = |s: &str| module.contains(s);
    let k = ItemKind::Device;
    if has("belt") || has("conveyor") {
        let deck = 750.0;
        for (lx, ly) in [(0.02, 0.05), (0.94, 0.05), (0.02, 0.8), (0.94, 0.8)] {
            b.solid(
                k,
                (x + w * lx, y + d * ly, 0.0),
                (w * 0.04, d * 0.15, deck),
                STEEL,
            );
        }
        b.solid(k, (x, y, deck - 80.0), (w, d, 80.0), STEEL);
        b.solid(k, (x, y + d * 0.1, deck), (w, d * 0.8, 40.0), BELT);
        b.solid(
            k,
            (x + w * 0.3, y + d * 0.25, deck + 40.0),
            (350.0, d * 0.5, 280.0),
            YELLOW,
        );
    } else if has("tank") {
        // Three boxes crossed make an eight-sided vessel.
        for (fw, fd) in [(1.0, 0.5), (0.5, 1.0), (0.82, 0.82)] {
            b.solid(
                k,
                (x + w * (1.0 - fw) / 2.0, y + d * (1.0 - fd) / 2.0, 300.0),
                (w * fw, d * fd, h - 300.0),
                STEEL,
            );
        }
        for (lx, ly) in [(0.15, 0.15), (0.75, 0.15), (0.15, 0.75), (0.75, 0.75)] {
            b.solid(
                k,
                (x + w * lx, y + d * ly, 0.0),
                (w * 0.1, d * 0.1, 300.0),
                DARK,
            );
        }
        b.solid(
            k,
            (x + w * 0.4, y + d * 0.4, h),
            (w * 0.2, d * 0.2, 150.0),
            DARK,
        );
    } else if has("pump") {
        b.solid(k, (x, y, 0.0), (w, d, 150.0), DARK);
        b.solid(
            k,
            (x + w * 0.08, y + d * 0.2, 150.0),
            (w * 0.5, d * 0.6, h * 0.45),
            BLUE,
        );
        b.solid(
            k,
            (x + w * 0.62, y + d * 0.15, 150.0),
            (w * 0.3, d * 0.7, h * 0.55),
            GREEN,
        );
        b.solid(
            k,
            (x + w * 0.72, y + d * 0.4, h * 0.55 + 150.0),
            (w * 0.1, d * 0.2, 500.0),
            STEEL,
        );
    } else if has("e-stop") || has("estop") {
        b.solid(
            k,
            (x + w * 0.4, y + d * 0.4, 0.0),
            (w * 0.2, d * 0.2, 1000.0),
            YELLOW,
        );
        b.solid(
            k,
            (x + w * 0.3, y + d * 0.3, 1000.0),
            (w * 0.4, d * 0.4, 120.0),
            RED,
        );
    } else if has("hmi") {
        b.solid(
            k,
            (x + w * 0.45, y + d * 0.4, 0.0),
            (w * 0.1, d * 0.2, 1100.0),
            DARK,
        );
        b.solid(k, (x, y + d * 0.35, 1100.0), (w, d * 0.3, 320.0), DARK);
        b.solid(
            k,
            (x + w * 0.05, y + d * 0.65, 1130.0),
            (w * 0.9, 12.0, 260.0),
            BLUE,
        );
    } else if has("board") || has("plc") || has("remote") {
        b.solid(k, (x, y, 0.0), (w, d, h), CABINET);
        let doors = (w / 500.0).ceil().max(1.0);
        for n in 0..doors as u32 {
            let dw = w / doors;
            let left = x + dw * n as f32;
            b.solid(
                k,
                (left + 30.0, y + d, 120.0),
                (dw - 60.0, 15.0, h - 220.0),
                STEEL,
            );
            b.solid(
                k,
                (left + dw - 90.0, y + d + 15.0, h * 0.5),
                (30.0, 25.0, 140.0),
                DARK,
            );
        }
    } else {
        b.solid(k, (x, y, 0.0), (w, d, h * 0.25), DARK);
        b.solid(
            k,
            (x + w * 0.15, y + d * 0.15, h * 0.25),
            (w * 0.7, d * 0.7, h * 0.5),
            GREEN,
        );
        b.solid(
            k,
            (x + w * 0.4, y + d * 0.4, h * 0.75),
            (w * 0.2, d * 0.2, h * 0.25),
            STEEL,
        );
    }
}

fn link_colour(kind: LinkKind) -> [u8; 3] {
    match kind {
        LinkKind::Power => RED,
        LinkKind::Signal => BLUE,
        LinkKind::Interlock | LinkKind::Safety => YELLOW,
        LinkKind::Bus => [120, 90, 170],
        LinkKind::Process => GREEN,
    }
}

/// The scene of the whole site.
pub(super) fn scene_of(site: &Site, plan: &PlanData) -> Scene {
    let (x0, y0, x1, y1) = floor(site);
    let margin = 2000.0;
    let mut b = Builder {
        scene: Scene::new(PlateFrame {
            width: x1 - x0 + 2.0 * margin,
            height: 0.0,
        }),
        next: 0,
    };
    b.solid(
        ItemKind::Plate,
        (x0 - margin, y0 - margin, -40.0),
        (x1 - x0 + 2.0 * margin, y1 - y0 + 2.0 * margin, 40.0),
        [105, 108, 112],
    );
    for a in site.areas.values() {
        let Some(r) = a.outline else { continue };
        let (x, y, w, d) = (r.x as f32, r.y as f32, r.w as f32, r.h as f32);
        b.solid(ItemKind::Plate, (x, y, 0.0), (w, d, 5.0), [132, 134, 136]);
        b.label(&format!("+{} {}", a.code, a.name));
        // The back and side walls; the front stays open so the walk looks in.
        for (wx, wy, ww, wd) in [(x, y, w, 80.0), (x, y, 80.0, d), (x + w - 80.0, y, 80.0, d)] {
            b.solid(
                ItemKind::Enclosure,
                (wx, wy, 0.0),
                (ww, wd, WALL_MM),
                CABINET,
            );
        }
    }
    for i in site.instances.values() {
        let r = i.footprint();
        let (x, y, w, d) = (r.x as f32, r.y as f32, r.w as f32, r.h as f32);
        let h = (i.snapshot.height_mm as f32).clamp(400.0, 4000.0);
        machine(&mut b, &i.snapshot.module_id, x, y, w, d, h);
        b.label(&format!("{} {}", i.tag_prefix, i.name));
    }
    for tray in plan.trays.values() {
        let points = tray
            .points
            .iter()
            .map(|&(x, y)| Vec3::new(x as f32, TRAY_MM, y as f32))
            .collect();
        b.line(points, 70.0, STEEL);
    }
    let spots: Vec<(InstanceId, String, (f64, f64))> = site
        .instances
        .values()
        .flat_map(|i| {
            logic::port_spots(i)
                .into_iter()
                .map(move |(id, _, at)| (i.id, id, at))
        })
        .collect();
    let spot = |i: InstanceId, port: &str| {
        spots
            .iter()
            .find(|s| s.0 == i && s.1 == port)
            .map(|s| (s.2.0 as f32, s.2.1 as f32))
    };
    for l in site.links.values() {
        let (Some(from), Some(to)) = (
            spot(l.from.instance, &l.from.port),
            spot(l.to.instance, &l.to.port),
        ) else {
            continue;
        };
        let (height, radius) = match l.kind {
            LinkKind::Process => (600.0, 60.0),
            _ => (LINK_MM, 18.0),
        };
        b.line(
            vec![
                Vec3::new(from.0, 300.0, from.1),
                Vec3::new(from.0, height, from.1),
                Vec3::new(to.0, height, from.1),
                Vec3::new(to.0, height, to.1),
                Vec3::new(to.0, 300.0, to.1),
            ],
            radius,
            link_colour(l.kind),
        );
    }
    b.scene
}

fn bounds_of(site: &Site) -> Aabb {
    let (x0, y0, x1, y1) = floor(site);
    Aabb::new(Vec3::new(x0, 0.0, y0), Vec3::new(x1, TRAY_MM, y1))
}

/// The machines in the order the tour visits them: left to right across the plan.
fn tour_stops(site: &Site) -> Vec<(String, (f32, f32), f32)> {
    let mut stops: Vec<_> = site
        .instances
        .values()
        .map(|i| {
            let r = i.footprint();
            (
                format!("{} {}", i.tag_prefix, i.name),
                ((r.x + r.w / 2.0) as f32, (r.y + r.h / 2.0) as f32),
                (r.h / 2.0 + 2500.0 + r.w / 2.0) as f32,
            )
        })
        .collect();
    stops.sort_by(|a, b| a.1.0.total_cmp(&b.1.0).then(a.1.1.total_cmp(&b.1.1)));
    stops
}

/// Seconds the tour takes to reach a machine and look at it.
const TOUR_S: f32 = 3.0;

fn walk_keys(ui: &egui::Ui, walk: &mut Walk, dt: f32) {
    if ui.ctx().egui_wants_keyboard_input() {
        return;
    }
    let (mut ahead, mut aside, mut turn) = (0.0f32, 0.0f32, 0.0f32);
    ui.input(|i| {
        use egui::Key;
        let held = |a: Key, b: Key| i.key_down(a) || i.key_down(b);
        if held(Key::W, Key::ArrowUp) {
            ahead += 1.0;
        }
        if held(Key::S, Key::ArrowDown) {
            ahead -= 1.0;
        }
        if i.key_down(Key::A) {
            aside -= 1.0;
        }
        if i.key_down(Key::D) {
            aside += 1.0;
        }
        if held(Key::Q, Key::ArrowLeft) {
            turn -= 1.0;
        }
        if held(Key::E, Key::ArrowRight) {
            turn += 1.0;
        }
    });
    if ahead != 0.0 || aside != 0.0 || turn != 0.0 {
        walk.tour = None;
        walk.heading += turn * TURN_PER_S * dt;
        walk.step(ahead * STEP_MM_PER_S * dt, aside * STEP_MM_PER_S * dt);
        ui.ctx().request_repaint();
    }
}

/// Draws the walk into `ui`.
pub(super) fn show(ui: &mut egui::Ui, walk: &mut Walk, site: &Site, plan: &PlanData) {
    let scene = match &walk.scene {
        Some((s, p, scene)) if s == site && p == plan => scene.clone(),
        _ => {
            let scene = Arc::new(scene_of(site, plan));
            walk.scene = Some((site.clone(), plan.clone(), scene.clone()));
            scene
        }
    };
    let stops = tour_stops(site);
    let now = ui.input(|i| i.time);
    ui.horizontal(|ui| {
        if ui.selectable_label(walk.overview, "Overview").clicked() {
            walk.overview = true;
            walk.tour = None;
            walk.needs_fit = true;
        }
        if ui.selectable_label(!walk.overview, "Walk").clicked() {
            walk.overview = false;
        }
        if ui
            .add_enabled(!stops.is_empty(), egui::Button::new("Tour the machines"))
            .clicked()
        {
            walk.overview = false;
            walk.tour = Some((0, 0.0));
        }
        if !walk.overview {
            ui.separator();
            if ui.button("Forward").clicked() {
                walk.tour = None;
                walk.step(1500.0, 0.0);
            }
            if ui.button("Back").clicked() {
                walk.tour = None;
                walk.step(-1500.0, 0.0);
            }
            if ui.button("Turn left").clicked() {
                walk.tour = None;
                walk.heading -= 0.4;
            }
            if ui.button("Turn right").clicked() {
                walk.tour = None;
                walk.heading += 0.4;
            }
        }
    });
    let dt = ui.input(|i| i.stable_dt).min(0.05);
    if !walk.overview {
        walk_keys(ui, walk, dt);
    }
    if let Some((n, t)) = walk.tour {
        if let Some((name, at, back)) = stops.get(n) {
            // Ease towards the place in front of the machine.
            let goal = (at.0, at.1 + back);
            let k = (dt * 2.5).min(1.0);
            walk.pos.0 += (goal.0 - walk.pos.0) * k;
            walk.pos.1 += (goal.1 - walk.pos.1) * k;
            walk.heading += (0.0 - walk.heading) * k;
            walk.pitch = -0.15;
            ui.label(egui::RichText::new(format!("{} of {}: {name}", n + 1, stops.len())).strong());
            walk.tour = if t + dt > TOUR_S {
                Some((n + 1, 0.0))
            } else {
                Some((n, t + dt))
            };
            ui.ctx().request_repaint();
        } else {
            walk.tour = None;
        }
    } else if walk.overview {
        ui.label("Drag with the right button to turn, scroll to zoom.");
    } else {
        ui.label("W A S D or the arrows walk, Q and E turn, drag to look around.");
    }
    let theme = if ui.visuals().dark_mode {
        View3dTheme::Dark
    } else {
        View3dTheme::Light
    };
    if !walk.overview {
        let (fx, fz) = walk.forward();
        let eye = Vec3::new(walk.pos.0, EYE_MM, walk.pos.1);
        let look = Vec3::new(
            fx * walk.pitch.cos(),
            walk.pitch.sin(),
            fz * walk.pitch.cos(),
        );
        walk.view.camera = walk.view.camera.looking_from(eye, eye + look * 3000.0);
    }
    let height = (ui.available_height() - 4.0).max(280.0);
    let out = ui
        .allocate_ui(egui::vec2(ui.available_width(), height), |ui| {
            walk.view.show(
                ui,
                &scene,
                &walk.library,
                &Look::for_theme(theme),
                ViewOptions {
                    reduced_motion: true,
                },
            )
        })
        .inner;
    // The fit needs the size of the view, which is known once it has been drawn.
    if walk.overview && walk.needs_fit {
        walk.needs_fit = false;
        let (yaw, pitch) = ViewPreset::Front.angles();
        walk.view.camera.yaw = yaw + 0.35;
        walk.view.camera.pitch = pitch + 0.7;
        walk.view.frame_bounds(&bounds_of(site), now, true);
        walk.view.camera.distance *= 0.8;
        ui.ctx().request_repaint();
    }
    if !walk.overview {
        let drag = ui.input(|i| {
            let inside = i
                .pointer
                .press_origin()
                .is_some_and(|p| out.rect.contains(p));
            (inside && i.pointer.primary_down()).then(|| i.pointer.delta())
        });
        if let Some(d) = drag
            && d != egui::Vec2::ZERO
        {
            walk.tour = None;
            walk.heading += d.x * 0.005;
            walk.pitch = (walk.pitch - d.y * 0.004).clamp(-1.2, 1.2);
            ui.ctx().request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn template_site() -> Site {
        let mut site = Site::new("Walk");
        let palette = logic::palette(None).0;
        let t = super::super::template::TEMPLATES
            .iter()
            .find(|t| t.name == "Recycling plant")
            .expect("template");
        super::super::template::apply(&mut site, t, &palette).expect("apply");
        site
    }

    #[test]
    fn every_machine_stands_on_the_floor_inside_the_site_and_has_a_name() {
        let site = template_site();
        let plan = super::super::example::routes(&site);
        let scene = scene_of(&site, &plan);
        let (x0, y0, x1, y1) = floor(&site);
        let named: Vec<&str> = scene
            .items
            .iter()
            .filter_map(|i| i.label.as_deref())
            .collect();
        for i in site.instances.values() {
            let want = format!("{} {}", i.tag_prefix, i.name);
            assert!(named.contains(&want.as_str()), "{want}");
        }
        for item in &scene.items {
            let b = scene.world_bounds(item);
            assert!(b.min.y >= -40.1, "below the floor: {:?}", item.id);
            if item.id.kind == ItemKind::Device {
                assert!(b.min.x >= x0 - 500.0 && b.max.x <= x1 + 500.0);
                assert!(b.min.z >= y0 - 500.0 && b.max.z <= y1 + 500.0);
            }
        }
        assert_eq!(scene.wires.len(), site.links.len() + plan.trays.len());
    }

    #[test]
    fn walking_forward_goes_the_way_the_walker_faces() {
        let mut w = Walk::new(&template_site());
        let start = w.pos;
        w.step(1000.0, 0.0);
        assert!((w.pos.1 - (start.1 - 1000.0)).abs() < 0.1 && (w.pos.0 - start.0).abs() < 0.1);
        w.heading = std::f32::consts::FRAC_PI_2;
        let at = w.pos;
        w.step(1000.0, 0.0);
        assert!((w.pos.0 - (at.0 + 1000.0)).abs() < 0.1);
    }

    #[test]
    fn the_tour_visits_every_machine_from_left_to_right() {
        let site = template_site();
        let stops = tour_stops(&site);
        assert_eq!(stops.len(), site.instances.len());
        assert!(stops.windows(2).all(|p| p[0].1.0 <= p[1].1.0));
    }
}
