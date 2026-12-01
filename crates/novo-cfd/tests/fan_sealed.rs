//! A fan blowing into a sealed cabinet (the Heat panel's "Filter fan, low on
//! the door" with no grille and no leaks) used to end the run with "the
//! solution diverged at iteration 15". A sealed box has no through-flow: the
//! fan moves nothing, the run completes and says so.

use novo_cfd::cabinet::CabinetSolver;
use novo_cfd::{Control, Fidelity, Solver};
use novo_layout::Rect;
use novo_layout::sizing::{Installation, Material};
use novo_thermal::*;

fn scenario(vents: Vec<Vent>) -> Scenario {
    Scenario {
        enclosure: Enclosure {
            width_mm: 600.0,
            height_mm: 800.0,
            depth_mm: 300.0,
            wall_mm: 2.0,
            material: Material::Steel,
            installation: Installation::Wall,
            plate: Rect {
                x: 40.0,
                y: 40.0,
                w: 510.0,
                h: 700.0,
            },
        },
        ambient_c: 25.0,
        devices: vec![Device {
            id: 7,
            footprint: Rect {
                x: 200.0,
                y: 450.0,
                w: 150.0,
                h: 150.0,
            },
            height_mm: Some(100.0),
            loss_w: 50.0,
            rated_max_ambient_c: None,
            rated_max_surface_c: None,
            heat_capacity_j_per_k: None,
        }],
        obstacles: vec![],
        vents,
        fans: vec![Fan {
            opening: Opening {
                placement: Placement::Front {
                    x_mm: 300.0,
                    y_mm: 700.0,
                },
                width_mm: 150.0,
                height_mm: 150.0,
            },
            mode: FanMode::Intake,
            free_flow_m3h: 100.0,
            max_pressure_pa: 60.0,
        }],
        params: Params::default(),
    }
}

#[test]
fn a_fan_with_no_way_out_moves_no_air_and_the_run_completes() {
    let snap = CabinetSolver::default()
        .solve(
            &scenario(vec![]),
            Fidelity::Coarse,
            &Control::new(),
            &mut |_| {},
        )
        .expect("no divergence");
    assert!(snap.notes.iter().any(|n| n == Scenario::FANS_STALLED_NOTE));
    assert!(snap.devices[0].surface_c.is_finite());
}
