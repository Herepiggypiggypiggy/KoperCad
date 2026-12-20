use super::super::mark_devices_on_busbars;
use novo_canvas::cabinet::{BoxState, BoxView, CabinetView, DuctView};

fn boxed(id: u64, x: f32, y: f32) -> BoxView {
    BoxView {
        id,
        x,
        y,
        width: 45.0,
        height: 90.0,
        tag: format!("-K{id}"),
        guessed: false,
        clearance: 0.0,
        state: BoxState::Ok,
        turned: false,
    }
}

#[test]
fn a_device_over_a_busbar_is_a_collision_and_one_beside_it_is_not() {
    let mut view = CabinetView {
        busbars: vec![DuctView {
            id: 9,
            x: 100.0,
            y: 100.0,
            length: 200.0,
            width: 30.0,
            vertical: false,
        }],
        boxes: vec![boxed(1, 150.0, 60.0), boxed(2, 150.0, 200.0)],
        ..CabinetView::default()
    };
    mark_devices_on_busbars(&mut view);
    assert_eq!(view.boxes[0].state, BoxState::Collision);
    assert_eq!(view.boxes[1].state, BoxState::Ok);
}
