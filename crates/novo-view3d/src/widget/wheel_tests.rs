use super::*;
use egui::MouseWheelUnit::{Line, Page, Point};

#[test]
fn a_mouse_wheel_zooms_and_a_trackpad_pans() {
    let (zoom, pan) = split_wheel([(Line, Vec2::new(0.0, 1.0), false)].into_iter(), false);
    assert_eq!((zoom, pan), (POINTS_PER_NOTCH, Vec2::ZERO));
    let (zoom, pan) = split_wheel([(Point, Vec2::new(4.0, -7.0), false)].into_iter(), false);
    assert_eq!((zoom, pan), (0.0, Vec2::new(4.0, -7.0)));
    let (zoom, _) = split_wheel([(Page, Vec2::new(0.0, 1.0), false)].into_iter(), false);
    assert_eq!(zoom, POINTS_PER_NOTCH * 3.0);
}

#[test]
fn with_the_trackpad_choice_a_swipe_in_lines_pans_both_ways() {
    let (zoom, pan) = split_wheel([(Line, Vec2::new(0.5, -1.0), false)].into_iter(), true);
    assert_eq!(zoom, 0.0);
    assert_eq!(pan, Vec2::new(0.5, -1.0) * POINTS_PER_NOTCH);
    // Pages still zoom.
    let (zoom, _) = split_wheel([(Page, Vec2::new(0.0, 1.0), false)].into_iter(), true);
    assert_eq!(zoom, POINTS_PER_NOTCH * 3.0);
}

#[test]
fn a_notch_eases_in_over_several_frames_and_all_of_it_lands() {
    let mut pending = 0.0;
    let mut taken = vec![smooth_wheel(&mut pending, POINTS_PER_NOTCH, 1.0 / 60.0)];
    assert!(
        taken[0] > 0.0 && taken[0] < POINTS_PER_NOTCH * 0.5,
        "not in one jump"
    );
    for _ in 0..120 {
        taken.push(smooth_wheel(&mut pending, 0.0, 1.0 / 60.0));
    }
    assert!(taken.iter().filter(|t| **t > 0.0).count() > 4);
    let total: f32 = taken.iter().sum();
    assert!((total - POINTS_PER_NOTCH).abs() < 1e-3, "{total}");
    assert_eq!(pending, 0.0);
}

#[test]
fn events_with_the_command_key_are_the_pinch_and_count_for_nothing() {
    let (zoom, pan) = split_wheel([(Point, Vec2::new(3.0, 3.0), true)].into_iter(), false);
    assert_eq!((zoom, pan), (0.0, Vec2::ZERO));
}

#[test]
fn two_fingers_pan_and_zoom_about_their_centre() {
    let touch = egui::MultiTouchInfo {
        start_time: 0.0,
        start_pos: Pos2::new(10.0, 10.0),
        center_pos: Pos2::new(50.0, 60.0),
        num_touches: 2,
        zoom_delta: 1.5,
        zoom_delta_2d: Vec2::splat(1.5),
        rotation_delta: 0.0,
        translation_delta: Vec2::new(4.0, -3.0),
        force: 0.0,
    };
    let idle = (Vec2::ZERO, 1.5, Some(Pos2::new(10.0, 10.0)));
    assert_eq!(
        two_fingers(Some(&touch), true, idle),
        (Vec2::new(4.0, -3.0), 1.5, Some(touch.center_pos))
    );
    // Fingers on another panel leave this view alone.
    assert_eq!(two_fingers(None, true, idle).1, 1.0);
    assert_eq!(two_fingers(None, false, idle), idle);
}
