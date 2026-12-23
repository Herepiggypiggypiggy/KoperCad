//! 3D scene data for the training plants (T22): the scene a viewer draws for a plant state.
//!
//! Pure functions from a plant state to a [`novo_scene3d::scene::Scene`]: nothing here draws,
//! opens a window or reads a clock. A viewer calls them every frame (or every changed step) with
//! the live plant, so what is on screen is always the plant the PLC is wired to. Sensor items take
//! their colour from the same boolean that goes to the input channel, so the picture and the
//! signal cannot disagree.
//!
//! World units are millimetres, as in the cabinet scene: x along the conveyor, y across it, z up.
//! The generic scenes here are for PLC training (sorting conveyor, tank and pump, sliding door);
//! the full packaging and bottling scenes belong to the conveyor kit and reuse these helpers.

use std::sync::Arc;

use glam::Vec3;
use novo_scene3d::scene::{Item, ItemId, ItemKind, PlateFrame, Pose, Scene, Shape};

use super::actuator::{Motor, Valve};
use super::flow::Line;
use super::process::Tank;

/// Item id ranges per kind of thing, so a click maps back to the plant part.
pub mod raw {
    pub const BELT: u64 = 100;
    pub const STOPPER: u64 = 200;
    pub const BEAM: u64 = 300;
    pub const DIVERTER: u64 = 400;
    pub const PRODUCT: u64 = 10_000;
    pub const TANK: u64 = 500;
    pub const WATER: u64 = 501;
    pub const PUMP: u64 = 502;
    pub const VALVE: u64 = 503;
    pub const DOOR: u64 = 600;
    pub const DOOR_FRAME: u64 = 601;
    pub const SWITCH: u64 = 610;
}

/// Colours (RGB): signal on is green or red as noted, off is dark.
pub mod colour {
    pub const BELT_RUN: [u8; 3] = [70, 90, 110];
    pub const BELT_STOP: [u8; 3] = [95, 95, 100];
    pub const PRODUCT: [u8; 3] = [214, 160, 80];
    pub const BEAM_CLEAR: [u8; 3] = [60, 170, 90];
    pub const BEAM_BLOCKED: [u8; 3] = [220, 70, 60];
    pub const STOPPER_UP: [u8; 3] = [220, 70, 60];
    pub const STOPPER_DOWN: [u8; 3] = [120, 120, 125];
    pub const WATER: [u8; 3] = [70, 140, 210];
    pub const GLASS: [u8; 3] = [160, 190, 210];
    pub const MOTOR_ON: [u8; 3] = [60, 170, 90];
    pub const MOTOR_OFF: [u8; 3] = [110, 110, 115];
    pub const VALVE_OPEN: [u8; 3] = [60, 170, 90];
    pub const VALVE_CLOSED: [u8; 3] = [220, 70, 60];
    pub const DOOR: [u8; 3] = [150, 160, 175];
    pub const FRAME: [u8; 3] = [90, 95, 105];
}

fn item(kind: ItemKind, raw: u64, centre: Vec3, size: Vec3, tint: [u8; 3], label: &str) -> Item {
    let mut it = Item::new(ItemId::new(kind, raw), Shape::Box, Pose::at(centre), size);
    it.tint = Some(tint);
    it.label = Some(Arc::from(label));
    it
}

fn scene(width_mm: f32, height_mm: f32) -> Scene {
    Scene::new(PlateFrame {
        width: width_mm,
        height: height_mm,
    })
}

/// Belt geometry of a conveyor scene.
#[derive(Clone, Copy, Debug)]
pub struct BeltGeometry {
    /// Belt width across the conveyor, mm.
    pub width_mm: f32,
    /// Height of the belt surface above the floor, mm.
    pub top_mm: f32,
    /// Product height, mm.
    pub product_height_mm: f32,
}

impl Default for BeltGeometry {
    fn default() -> Self {
        Self {
            width_mm: 500.0,
            top_mm: 700.0,
            product_height_mm: 150.0,
        }
    }
}

/// One conveyor with its products, stoppers, diverters and beam sensors.
///
/// `beams` are `(x_m, blocked)`: the colour comes from the signal the PLC sees. A faulty sensor
/// therefore shows its fault: a wire-broken beam stays green with a product on it.
pub fn conveyor_scene(line: &Line, beams: &[(f64, bool)], geo: BeltGeometry) -> Scene {
    let length_mm = (line.length_m() * 1000.0) as f32;
    let mut s = scene(length_mm, geo.top_mm + 400.0);
    let w = geo.width_mm;
    for (i, sec) in line.sections.iter().enumerate() {
        let len = ((sec.end_m - sec.start_m) * 1000.0) as f32;
        let mid = ((sec.start_m + sec.end_m) * 500.0) as f32;
        let tint = if sec.speed_m_s > 0.0 {
            colour::BELT_RUN
        } else {
            colour::BELT_STOP
        };
        s.push(item(
            ItemKind::Device,
            raw::BELT + i as u64,
            Vec3::new(mid, 0.0, geo.top_mm - 40.0),
            Vec3::new(len, w, 40.0),
            tint,
            &format!("Belt {}", i + 1),
        ));
    }
    for (i, st) in line.stoppers.iter().enumerate() {
        let lift = if st.extended { 90.0 } else { 0.0 };
        s.push(item(
            ItemKind::Device,
            raw::STOPPER + i as u64,
            Vec3::new(
                (st.x_m * 1000.0) as f32 + 20.0,
                0.0,
                geo.top_mm - 40.0 + lift - 60.0,
            ),
            Vec3::new(20.0, w * 0.5, 100.0),
            if st.extended {
                colour::STOPPER_UP
            } else {
                colour::STOPPER_DOWN
            },
            &format!("Stopper {}", i + 1),
        ));
    }
    for (i, d) in line.diverters.iter().enumerate() {
        // The pusher sits beside the belt and reaches halfway across while active.
        let reach = if d.active { w * 0.5 } else { 0.0 };
        s.push(item(
            ItemKind::Device,
            raw::DIVERTER + i as u64,
            Vec3::new(
                (d.x_m * 1000.0) as f32,
                w * 0.5 + 40.0 - reach * 0.5,
                geo.top_mm,
            ),
            Vec3::new(60.0, 80.0 + reach, 60.0),
            if d.active {
                colour::STOPPER_UP
            } else {
                colour::STOPPER_DOWN
            },
            &format!("Diverter {}", i + 1),
        ));
    }
    for (i, (x, blocked)) in beams.iter().enumerate() {
        s.push(item(
            ItemKind::Device,
            raw::BEAM + i as u64,
            Vec3::new((x * 1000.0) as f32, 0.0, geo.top_mm + 40.0),
            Vec3::new(10.0, w + 80.0, 10.0),
            if *blocked {
                colour::BEAM_BLOCKED
            } else {
                colour::BEAM_CLEAR
            },
            &format!("Beam {}", i + 1),
        ));
    }
    for p in line.products() {
        s.push(item(
            ItemKind::Other,
            raw::PRODUCT + u64::from(p.id),
            Vec3::new((p.centre_m() * 1000.0) as f32, 0.0, geo.top_mm),
            Vec3::new((p.length_m * 1000.0) as f32, w * 0.6, geo.product_height_mm),
            colour::PRODUCT,
            &format!("Product {}", p.id),
        ));
    }
    s
}

/// A tank with a fill pump and an outlet valve. The footprint is drawn square with the tank's
/// true area; the water is a separate box whose height is the level.
pub fn tank_scene(tank: &Tank, pump: &Motor, outlet: &Valve) -> Scene {
    let side_mm = (tank.area_m2.sqrt() * 1000.0) as f32;
    let height_mm = (tank.height_m * 1000.0) as f32;
    let mut s = scene(side_mm * 2.0, height_mm);
    let mut glass = item(
        ItemKind::Device,
        raw::TANK,
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(side_mm, side_mm, height_mm),
        colour::GLASS,
        "Tank",
    );
    glass.translucent = true;
    s.push(glass);
    let level_mm = (tank.level_m() * 1000.0) as f32;
    if level_mm > 0.0 {
        s.push(item(
            ItemKind::Other,
            raw::WATER,
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(side_mm - 20.0, side_mm - 20.0, level_mm),
            colour::WATER,
            "Water",
        ));
    }
    s.push(item(
        ItemKind::Device,
        raw::PUMP,
        Vec3::new(-side_mm * 0.5 - 250.0, 0.0, 0.0),
        Vec3::new(300.0, 200.0, 200.0),
        if pump.is_running() {
            colour::MOTOR_ON
        } else {
            colour::MOTOR_OFF
        },
        "Pump",
    ));
    s.push(item(
        ItemKind::Device,
        raw::VALVE,
        Vec3::new(side_mm * 0.5 + 150.0, 0.0, 100.0),
        Vec3::new(160.0, 160.0, 160.0),
        if outlet.is_open() {
            colour::VALVE_OPEN
        } else {
            colour::VALVE_CLOSED
        },
        "Outlet valve",
    ));
    s
}

/// A sliding door in a frame: `position` is `0.0` closed to `1.0` open, `travel_mm` how far the
/// leaf slides; the two end switches show their input state.
pub fn door_scene(position: f64, travel_mm: f32, closed_switch: bool, open_switch: bool) -> Scene {
    let leaf_w = 1200.0_f32;
    let mut s = scene(leaf_w + travel_mm, 2200.0);
    s.push(item(
        ItemKind::Door,
        raw::DOOR_FRAME,
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(leaf_w + travel_mm + 200.0, 80.0, 2200.0),
        colour::FRAME,
        "Frame",
    ));
    let mut leaf = item(
        ItemKind::Door,
        raw::DOOR,
        Vec3::new(position as f32 * travel_mm, 90.0, 0.0),
        Vec3::new(leaf_w, 40.0, 2100.0),
        colour::DOOR,
        "Door",
    );
    leaf.translucent = true;
    s.push(leaf);
    for (i, on) in [closed_switch, open_switch].into_iter().enumerate() {
        let x = if i == 0 {
            -leaf_w * 0.5
        } else {
            -leaf_w * 0.5 + travel_mm
        };
        s.push(item(
            ItemKind::Device,
            raw::SWITCH + i as u64,
            Vec3::new(x, 140.0, 1900.0),
            Vec3::new(40.0, 40.0, 40.0),
            if on {
                colour::BEAM_BLOCKED
            } else {
                colour::BEAM_CLEAR
            },
            if i == 0 {
                "Closed switch"
            } else {
                "Open switch"
            },
        ));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plant::flow::{End, Stopper};

    fn find(s: &Scene, raw: u64) -> &Item {
        s.items.iter().find(|i| i.id.raw == raw).expect("item")
    }

    #[test]
    fn a_product_is_drawn_where_its_centre_is() {
        // 0.2 m product after 4 s at 0.5 m/s: front 2.0 m, centre 1.9 m = 1900 mm.
        let mut line = Line::new(&[10.0], End::Stop);
        line.sections[0].speed_m_s = 0.5;
        line.try_spawn(0.2, 1.0, 1, 0.0);
        for _ in 0..400 {
            line.step(0.01);
        }
        let s = conveyor_scene(&line, &[], BeltGeometry::default());
        let p = find(&s, raw::PRODUCT + 1);
        assert!((p.pose.translation.x - 1900.0).abs() < 0.01);
        assert_eq!(p.size.x, 200.0);
        assert_eq!(p.pose.translation.z, 700.0, "stands on the belt surface");
    }

    #[test]
    fn beam_colour_follows_the_signal_not_the_product() {
        let mut line = Line::new(&[4.0], End::Stop);
        line.sections[0].speed_m_s = 0.5;
        line.try_spawn(0.2, 1.0, 1, 0.0);
        for _ in 0..50 {
            line.step(0.01); // front 0.25 m, rear 0.05 m
        }
        // A beam at 0.1 m is truly blocked but the sensor is wire-broken and reads false: the
        // scene shows what the PLC sees.
        let truth = line.occupied(0.1);
        assert!(truth);
        let s = conveyor_scene(&line, &[(0.1, false)], BeltGeometry::default());
        assert_eq!(find(&s, raw::BEAM).tint, Some(colour::BEAM_CLEAR));
        let s = conveyor_scene(&line, &[(0.1, true)], BeltGeometry::default());
        assert_eq!(find(&s, raw::BEAM).tint, Some(colour::BEAM_BLOCKED));
    }

    #[test]
    fn belt_and_stopper_show_their_state() {
        let mut line = Line::new(&[2.0, 2.0], End::Stop);
        line.sections[0].speed_m_s = 0.5;
        line.stoppers.push(Stopper {
            x_m: 3.0,
            extended: true,
        });
        let s = conveyor_scene(&line, &[], BeltGeometry::default());
        assert_eq!(find(&s, raw::BELT).tint, Some(colour::BELT_RUN));
        assert_eq!(find(&s, raw::BELT + 1).tint, Some(colour::BELT_STOP));
        let up = find(&s, raw::STOPPER).pose.translation.z;
        line.stoppers[0].extended = false;
        let s = conveyor_scene(&line, &[], BeltGeometry::default());
        assert!((up - find(&s, raw::STOPPER).pose.translation.z - 90.0).abs() < 1e-3);
    }

    #[test]
    fn two_belt_sections_tile_the_line() {
        let line = Line::new(&[2.0, 3.0], End::Stop);
        let s = conveyor_scene(&line, &[], BeltGeometry::default());
        let a = find(&s, raw::BELT);
        let b = find(&s, raw::BELT + 1);
        assert_eq!(a.pose.translation.x, 1000.0);
        assert_eq!(b.pose.translation.x, 3500.0);
        assert_eq!(a.size.x + b.size.x, 5000.0);
    }

    #[test]
    fn water_is_as_high_as_the_level() {
        // 4 m2 tank: side 2000 mm; level 0.75 m: 750 mm of water; none in an empty tank.
        let tank = Tank::new(4.0, 2.0, 0.0).with_level(0.75);
        let s = tank_scene(&tank, &Motor::new(1.0, 1.0), &Valve::new(1.0, 1.0));
        let w = find(&s, raw::WATER);
        assert_eq!(w.size.z, 750.0);
        assert_eq!(find(&s, raw::TANK).size.x, 2000.0);
        let empty = Tank::new(4.0, 2.0, 0.0);
        let s = tank_scene(&empty, &Motor::new(1.0, 1.0), &Valve::new(1.0, 1.0));
        assert!(s.items.iter().all(|i| i.id.raw != raw::WATER));
    }

    #[test]
    fn pump_and_valve_tints_follow_the_actuators() {
        let tank = Tank::new(1.0, 1.0, 0.0);
        let mut pump = Motor::new(1.0, 1.0);
        let mut valve = Valve::new(1.0, 1.0);
        let off = tank_scene(&tank, &pump, &valve);
        assert_eq!(find(&off, raw::PUMP).tint, Some(colour::MOTOR_OFF));
        assert_eq!(find(&off, raw::VALVE).tint, Some(colour::VALVE_CLOSED));
        pump.step(0.5, true);
        valve.step(1.0, true);
        let on = tank_scene(&tank, &pump, &valve);
        assert_eq!(find(&on, raw::PUMP).tint, Some(colour::MOTOR_ON));
        assert_eq!(find(&on, raw::VALVE).tint, Some(colour::VALVE_OPEN));
    }

    #[test]
    fn door_slides_by_position_times_travel() {
        let s = door_scene(0.5, 1000.0, false, false);
        assert_eq!(find(&s, raw::DOOR).pose.translation.x, 500.0);
        let s = door_scene(1.0, 1000.0, false, true);
        assert_eq!(find(&s, raw::DOOR).pose.translation.x, 1000.0);
        assert_eq!(find(&s, raw::SWITCH + 1).tint, Some(colour::BEAM_BLOCKED));
        assert_eq!(find(&s, raw::SWITCH).tint, Some(colour::BEAM_CLEAR));
    }

    #[test]
    fn scene_bounds_cover_the_belt() {
        let line = Line::new(&[3.0], End::Stop);
        let s = conveyor_scene(&line, &[], BeltGeometry::default());
        let b = s.bounds();
        assert!(b.min.x <= 0.0 + 1.0 && b.max.x >= 3000.0 - 1.0);
    }
}
