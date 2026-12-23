//! KQ-05: the sweep run that came back as NaN. A cabinet of two 1295 W drives (the MCC lineup
//! with two 37 kW feeders) with an intake fan in the door and an exhaust fan in the roof, run
//! warm-started from the closed box. The numbers are the scenario the lineup builder handed to
//! the sweep when the run failed.

use crate::model::*;
use crate::sweep;
use novo_layout::Rect;
use novo_layout::sizing::{Installation, Material};

/// The failing candidate: the closed box plus the two fans.
fn with_fans() -> Scenario {
    Scenario {
        enclosure: Enclosure {
            width_mm: 801.0,
            height_mm: 1201.0,
            depth_mm: 301.0,
            wall_mm: 2.0,
            material: Material::Steel,
            installation: Installation {
                rear_covered: true,
                left_covered: false,
                right_covered: false,
                top_covered: false,
                on_floor: false,
            },
            plate: Rect {
                x: 23.5,
                y: 48.5,
                w: 750.0,
                h: 1100.0,
            },
        },
        ambient_c: 35.0,
        devices: vec![
            Device {
                id: 11,
                footprint: Rect {
                    x: 308.5,
                    y: 1079.75,
                    w: 30.4,
                    h: 47.5,
                },
                height_mm: Some(
                    42.5,
                ),
                loss_w: 1.5,
                rated_max_ambient_c: Some(
                    110.0,
                ),
                rated_max_surface_c: None,
                heat_capacity_j_per_k: None,
            },
            Device {
                id: 12,
                footprint: Rect {
                    x: 348.9,
                    y: 1079.75,
                    w: 56.4,
                    h: 47.5,
                },
                height_mm: Some(
                    42.5,
                ),
                loss_w: 3.0,
                rated_max_ambient_c: Some(
                    110.0,
                ),
                rated_max_surface_c: None,
                heat_capacity_j_per_k: None,
            },
            Device {
                id: 37,
                footprint: Rect {
                    x: 98.5,
                    y: 188.5,
                    w: 90.0,
                    h: 150.0,
                },
                height_mm: Some(
                    100.0,
                ),
                loss_w: 25.0,
                rated_max_ambient_c: Some(
                    60.0,
                ),
                rated_max_surface_c: None,
                heat_capacity_j_per_k: None,
            },
            Device {
                id: 50,
                footprint: Rect {
                    x: 98.5,
                    y: 58.5,
                    w: 36.0,
                    h: 90.0,
                },
                height_mm: Some(
                    70.0,
                ),
                loss_w: 3.0,
                rated_max_ambient_c: Some(
                    60.0,
                ),
                rated_max_surface_c: None,
                heat_capacity_j_per_k: None,
            },
            Device {
                id: 54,
                footprint: Rect {
                    x: 658.5,
                    y: 201.0,
                    w: 82.0,
                    h: 125.0,
                },
                height_mm: Some(
                    125.0,
                ),
                loss_w: 32.0,
                rated_max_ambient_c: Some(
                    60.0,
                ),
                rated_max_surface_c: None,
                heat_capacity_j_per_k: None,
            },
            Device {
                id: 70,
                footprint: Rect {
                    x: 208.5,
                    y: 210.5,
                    w: 55.0,
                    h: 106.0,
                },
                height_mm: Some(
                    115.0,
                ),
                loss_w: 36.0,
                rated_max_ambient_c: Some(
                    60.0,
                ),
                rated_max_surface_c: None,
                heat_capacity_j_per_k: None,
            },
            Device {
                id: 72,
                footprint: Rect {
                    x: 683.5,
                    y: 448.5,
                    w: 70.0,
                    h: 125.0,
                },
                height_mm: Some(
                    130.0,
                ),
                loss_w: 17.6,
                rated_max_ambient_c: Some(
                    60.0,
                ),
                rated_max_surface_c: None,
                heat_capacity_j_per_k: None,
            },
            Device {
                id: 74,
                footprint: Rect {
                    x: 188.5,
                    y: 613.5,
                    w: 250.0,
                    h: 420.0,
                },
                height_mm: Some(
                    260.0,
                ),
                loss_w: 1295.0,
                rated_max_ambient_c: Some(
                    60.0,
                ),
                rated_max_surface_c: None,
                heat_capacity_j_per_k: None,
            },
            Device {
                id: 96,
                footprint: Rect {
                    x: 583.5,
                    y: 210.5,
                    w: 55.0,
                    h: 106.0,
                },
                height_mm: Some(
                    115.0,
                ),
                loss_w: 36.0,
                rated_max_ambient_c: Some(
                    60.0,
                ),
                rated_max_surface_c: None,
                heat_capacity_j_per_k: None,
            },
            Device {
                id: 98,
                footprint: Rect {
                    x: 98.5,
                    y: 761.0,
                    w: 70.0,
                    h: 125.0,
                },
                height_mm: Some(
                    130.0,
                ),
                loss_w: 17.6,
                rated_max_ambient_c: Some(
                    60.0,
                ),
                rated_max_surface_c: None,
                heat_capacity_j_per_k: None,
            },
            Device {
                id: 100,
                footprint: Rect {
                    x: 458.5,
                    y: 613.5,
                    w: 250.0,
                    h: 420.0,
                },
                height_mm: Some(
                    260.0,
                ),
                loss_w: 1295.0,
                rated_max_ambient_c: Some(
                    60.0,
                ),
                rated_max_surface_c: None,
                heat_capacity_j_per_k: None,
            },
            Device {
                id: 157,
                footprint: Rect {
                    x: 98.5,
                    y: 1073.5,
                    w: 40.0,
                    h: 60.0,
                },
                height_mm: Some(
                    60.0,
                ),
                loss_w: 0.0,
                rated_max_ambient_c: Some(
                    60.0,
                ),
                rated_max_surface_c: None,
                heat_capacity_j_per_k: None,
            },
            Device {
                id: 159,
                footprint: Rect {
                    x: 148.5,
                    y: 1088.5,
                    w: 30.0,
                    h: 30.0,
                },
                height_mm: Some(
                    60.0,
                ),
                loss_w: 0.0,
                rated_max_ambient_c: Some(
                    60.0,
                ),
                rated_max_surface_c: None,
                heat_capacity_j_per_k: None,
            },
            Device {
                id: 161,
                footprint: Rect {
                    x: 188.5,
                    y: 1088.5,
                    w: 30.0,
                    h: 30.0,
                },
                height_mm: Some(
                    60.0,
                ),
                loss_w: 0.0,
                rated_max_ambient_c: Some(
                    60.0,
                ),
                rated_max_surface_c: None,
                heat_capacity_j_per_k: None,
            },
            Device {
                id: 171,
                footprint: Rect {
                    x: 33.5,
                    y: 58.5,
                    w: 30.0,
                    h: 30.0,
                },
                height_mm: Some(
                    45.0,
                ),
                loss_w: 0.5,
                rated_max_ambient_c: Some(
                    60.0,
                ),
                rated_max_surface_c: None,
                heat_capacity_j_per_k: None,
            },
            Device {
                id: 176,
                footprint: Rect {
                    x: 228.5,
                    y: 1088.5,
                    w: 30.0,
                    h: 30.0,
                },
                height_mm: Some(
                    60.0,
                ),
                loss_w: 0.0,
                rated_max_ambient_c: Some(
                    60.0,
                ),
                rated_max_surface_c: None,
                heat_capacity_j_per_k: None,
            },
            Device {
                id: 178,
                footprint: Rect {
                    x: 268.5,
                    y: 1088.5,
                    w: 30.0,
                    h: 30.0,
                },
                height_mm: Some(
                    60.0,
                ),
                loss_w: 0.0,
                rated_max_ambient_c: Some(
                    60.0,
                ),
                rated_max_surface_c: None,
                heat_capacity_j_per_k: None,
            },
            Device {
                id: 188,
                footprint: Rect {
                    x: 73.5,
                    y: 58.5,
                    w: 30.0,
                    h: 30.0,
                },
                height_mm: Some(
                    45.0,
                ),
                loss_w: 0.5,
                rated_max_ambient_c: Some(
                    60.0,
                ),
                rated_max_surface_c: None,
                heat_capacity_j_per_k: None,
            },
        ],
        obstacles: vec![
            Obstacle {
                kind: ObstacleKind::Duct,
                rect: Rect {
                    x: 83.5,
                    y: 156.0,
                    w: 677.0,
                    h: 25.0,
                },
                blockage: Some(
                    0.3395585738539898,
                ),
                loss_w: 0.0,
            },
            Obstacle {
                kind: ObstacleKind::Duct,
                rect: Rect {
                    x: 83.5,
                    y: 348.5,
                    w: 680.0,
                    h: 25.0,
                },
                blockage: Some(
                    0.3395585738539898,
                ),
                loss_w: 0.0,
            },
            Obstacle {
                kind: ObstacleKind::Duct,
                rect: Rect {
                    x: 83.5,
                    y: 413.5,
                    w: 680.0,
                    h: 25.0,
                },
                blockage: Some(
                    0.3395585738539898,
                ),
                loss_w: 0.0,
            },
            Obstacle {
                kind: ObstacleKind::Duct,
                rect: Rect {
                    x: 83.5,
                    y: 581.0,
                    w: 680.0,
                    h: 25.0,
                },
                blockage: Some(
                    0.3395585738539898,
                ),
                loss_w: 0.0,
            },
            Obstacle {
                kind: ObstacleKind::Duct,
                rect: Rect {
                    x: 83.5,
                    y: 1041.0,
                    w: 645.0,
                    h: 25.0,
                },
                blockage: Some(
                    0.3395585738539898,
                ),
                loss_w: 0.0,
            },
            Obstacle {
                kind: ObstacleKind::Duct,
                rect: Rect {
                    x: 43.5,
                    y: 58.5,
                    w: 40.0,
                    h: 1075.0,
                },
                blockage: Some(
                    0.3395585738539898,
                ),
                loss_w: 0.0,
            },
            Obstacle {
                kind: ObstacleKind::Rail,
                rect: Rect {
                    x: 88.5,
                    y: 86.0,
                    w: 60.0,
                    h: 35.0,
                },
                blockage: None,
                loss_w: 0.0,
            },
            Obstacle {
                kind: ObstacleKind::Rail,
                rect: Rect {
                    x: 88.5,
                    y: 246.0,
                    w: 665.0,
                    h: 35.0,
                },
                blockage: None,
                loss_w: 0.0,
            },
            Obstacle {
                kind: ObstacleKind::Rail,
                rect: Rect {
                    x: 673.5,
                    y: 493.5,
                    w: 90.0,
                    h: 35.0,
                },
                blockage: None,
                loss_w: 0.0,
            },
            Obstacle {
                kind: ObstacleKind::Rail,
                rect: Rect {
                    x: 88.5,
                    y: 806.0,
                    w: 630.0,
                    h: 35.0,
                },
                blockage: None,
                loss_w: 0.0,
            },
            Obstacle {
                kind: ObstacleKind::Rail,
                rect: Rect {
                    x: 88.5,
                    y: 1086.0,
                    w: 330.0,
                    h: 35.0,
                },
                blockage: None,
                loss_w: 0.0,
            },
        ],
        vents: vec![],
        fans: vec![
            Fan {
                opening: Opening {
                    placement: Placement::Front {
                        x_mm: 398.5,
                        y_mm: 1057.0,
                    },
                    width_mm: 200.0,
                    height_mm: 200.0,
                },
                mode: FanMode::Intake,
                free_flow_m3h: 600.0,
                max_pressure_pa: 60.0,
            },
            Fan {
                opening: Opening {
                    placement: Placement::Top {
                        x_mm: 398.5,
                    },
                    width_mm: 200.0,
                    height_mm: 200.0,
                },
                mode: FanMode::Exhaust,
                free_flow_m3h: 600.0,
                max_pressure_pa: 60.0,
            },
        ],
        params: Params {
            cell_mm: 40.0,
            max_cells: 25000,
            clutter_drag_per_m: 1.5,
            mixing_m2s: 0.002,
            h_in: 7.0,
            plate_thickness_mm: 2.5,
            plate_k: 50.0,
            plate_contact_h: 15.0,
            emissivity: 0.85,
            radiation_view_factor: 0.5,
            radiation_geometry: false,
            discharge_coefficient: 0.6,
            wall_k_scale: 1.0,
            shell: None,
            sources: vec![],
            tolerance_k: 0.01,
            max_iterations: 60,
            circulation_fans: vec![],
            heatsinks: vec![],
            wake_turbulence: false,
        },
    }
}

/// The same cabinet as it is, without the cooling pair.
fn closed() -> Scenario {
    Scenario {
        fans: vec![],
        ..with_fans()
    }
}

fn finite(r: &sweep::Reading) -> bool {
    r.max_air_c.is_finite()
        && r.mean_air_c.is_finite()
        && r.surface_c.iter().all(|s| s.is_finite())
        && r.margins_k.iter().flatten().all(|m| m.is_finite())
}

#[test]
fn a_candidate_run_from_the_closed_box_is_finite_or_flagged_never_nan() {
    let (_, _, closed_state) = sweep::run(&closed(), 40.0, None).unwrap();
    let (reading, result, _) = sweep::run(&with_fans(), 40.0, Some(&closed_state)).unwrap();
    // Main returned NaN for every device here, with `unsettled` false. Now the warm start that
    // broke down is run again from the plain start and gives the ordinary answer.
    assert!(finite(&reading), "NaN numbers: {reading:?}");
    assert!(!reading.diverged && !result.diverged);
    // And it is the same answer as the plain start (the warm start only saves time).
    let (plain, _, _) = sweep::run(&with_fans(), 40.0, None).unwrap();
    assert!((reading.max_air_c - plain.max_air_c).abs() < 2.0);
}

fn reading(over: usize, margin: f64, diverged: bool) -> sweep::Reading {
    sweep::Reading {
        worst_margin_k: Some(margin),
        over,
        max_air_c: 50.0,
        mean_air_c: 45.0,
        margins_k: vec![Some(margin)],
        surface_c: vec![60.0],
        unsettled: diverged,
        diverged,
    }
}

#[test]
fn a_broken_run_ranks_after_every_real_one_whatever_its_numbers_say() {
    use std::cmp::Ordering;
    // A broken run with "no device over" and a huge margin must not beat a real run with devices over.
    let broken = (reading(0, 1.0e9, true), 0.0);
    let real = (reading(3, -20.0, false), 100.0);
    assert_eq!(sweep::order(&broken, &real), Ordering::Greater);
    assert_eq!(sweep::order(&real, &broken), Ordering::Less);
}

#[test]
fn non_finite_numbers_make_a_reading_diverged_even_when_the_solver_said_nothing() {
    let (_, result, _) = sweep::run(&closed(), 40.0, None).unwrap();
    let mut r = result.clone();
    r.devices[0].surface_c = f64::NAN;
    r.balance.max_air_c = f64::NAN;
    let reading = sweep::Reading::of(&r);
    assert!(reading.diverged && reading.unsettled);
}

#[test]
fn a_vent_wider_than_a_narrow_cabinet_wall_is_placed_not_panicked_on() {
    // 300 cm2 vents on a 400 mm wide cabinet used to hit `clamp(min > max)`.
    let mut s = closed();
    s.enclosure.width_mm = 400.0;
    s.enclosure.plate = Rect {
        x: 20.0,
        y: 48.5,
        w: 360.0,
        h: 1100.0,
    };
    s.devices.truncate(2);
    s.devices[0].footprint.x = 60.0;
    s.devices[1].footprint.x = 60.0;
    s.devices[1].footprint.y = 30.0;
    let settings = sweep::Settings {
        vent_areas_cm2: vec![300.0],
        ..sweep::Settings::quick()
    };
    let _ = sweep::sweep_with(&s, &settings, &sweep::Control::default());
}
