//! The heat preview (the picture before Simulate) against the lesson project and the 2D solver.

use novo_core::{Device, DeviceId, Project, Structure};
use novo_thermal::bridge::{BridgeOptions, scenario_from_project};

use crate::app::heat::{Input, drawn_peak_tags, drawn_temps, items_of};

const LESSON_PROJECT: &str =
    include_str!("../../../../../assets/lessons/wire-routing/project.json");

fn lesson_cabinet() -> (
    Project,
    novo_layout::state::CabinetLayout,
    novo_core::StructureId,
) {
    let mut project = Project::from_json(LESSON_PROJECT).unwrap();
    let cab = project
        .structures()
        .find(|s: &&Structure| s.enclosure)
        .expect("a cabinet")
        .id;
    // The lesson starts without an inside size (the lesson asks for one later); a 2D run needs it.
    project
        .transact("inside size", |tx| {
            novo_layout::model::set_enclosure(
                tx,
                cab,
                &novo_layout::enclosure::Enclosure {
                    width: 600.0,
                    height: 800.0,
                    depth: 250.0,
                    plate_setback: 20.0,
                    door: None,
                    front_clearance: None,
                    hinge_side_clearance: None,
                },
            )
        })
        .unwrap();
    let layout = novo_layout::model::load(&project, cab).unwrap();
    (project, layout, cab)
}

/// The lesson cabinet as the Heat view reads it: the preview input, and the 2D solver's devices.
fn lesson_heat() -> (Input, Vec<novo_thermal::DeviceResult>) {
    let (project, layout, cab) = lesson_cabinet();
    let tag = |id: u64| {
        project
            .get::<Device>(DeviceId::from(id))
            .map(|d| d.tag.to_string())
            .unwrap_or_default()
    };
    let input = Input {
        plate: (layout.plate.width, layout.plate.height),
        ambient: 35.0,
        items: items_of(&project, &layout, &tag),
        solution: None,
        kept: None,
        air_rise_k: None,
    };
    let bridge = scenario_from_project(&project, cab, &BridgeOptions::default()).unwrap();
    let result = novo_thermal::simulate_steady(&bridge.scenario).unwrap();
    (input, result.devices)
}

#[test]
fn the_preview_puts_the_transformer_first_as_the_2d_solver_does() {
    let (input, solved) = lesson_heat();
    let preview = drawn_temps(&input);
    let hottest = |temps: Vec<(u64, f64)>| {
        temps
            .into_iter()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap()
            .0
    };
    let t1 = input.items.iter().find(|i| i.tag.ends_with("-T1")).unwrap();
    assert_eq!(t1.loss_w, 20.0);
    let by_preview = hottest(input.items.iter().map(|i| i.id).zip(preview).collect());
    let by_solver = hottest(solved.iter().map(|d| (d.id, d.surface_c)).collect());
    assert_eq!(by_preview, t1.id, "the preview's hottest device");
    assert_eq!(by_solver, t1.id, "the 2D solver's hottest device");
}

#[test]
fn the_preview_stays_near_the_2d_solver_on_the_lesson_cabinet() {
    let (input, solved) = lesson_heat();
    let preview = drawn_temps(&input);
    for (item, temp) in input.items.iter().zip(&preview) {
        let d = solved.iter().find(|d| d.id == item.id).unwrap();
        // The preview says "rough" in the legend: within 10 K of the solver's surface
        // temperature, and a device without loss at the air around it.
        assert!(
            (temp - d.surface_c).abs() < 10.0,
            "{}: preview {temp:.1}, 2D surface {:.1}",
            item.tag,
            d.surface_c
        );
    }
    // Larger loss on a comparable footprint is never the cooler reading.
    let temp_of = |tag: &str| {
        let i = input
            .items
            .iter()
            .position(|i| i.tag.ends_with(tag))
            .unwrap();
        preview[i]
    };
    assert!(temp_of("-T1") > temp_of("-F1") + 8.0);
    assert!(temp_of("-F1") > temp_of("-F3"));
    assert!(temp_of("-K1") > temp_of("-S0"));
}

#[test]
fn the_hot_spot_card_names_the_transformer() {
    let (input, _) = lesson_heat();
    let tags = drawn_peak_tags(&input);
    assert!(tags.first().is_some_and(|t| t.ends_with("-T1")), "{tags:?}");
}

/// The hot cooling fixture (a 1 m x 1.4 m sealed cabinet) as the Heat view
/// reads it, with the quick lumped model's air rise, and the 2D solver.
fn cooling_heat(with_air: bool) -> (Input, Vec<novo_thermal::DeviceResult>) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../qa/fixtures/cabinet-cooling-advice.novo");
    let project = novo_storage::ProjectFile::open(path)
        .and_then(|f| f.load())
        .unwrap();
    let cab = project
        .structures()
        .find(|s: &&Structure| s.enclosure)
        .unwrap()
        .id;
    let layout = novo_layout::model::load(&project, cab).unwrap();
    let tag = |id: u64| {
        project
            .get::<Device>(DeviceId::from(id))
            .map(|d| d.tag.to_string())
            .unwrap_or_default()
    };
    let bridge = scenario_from_project(&project, cab, &BridgeOptions::default()).unwrap();
    let result = novo_thermal::simulate_steady(&bridge.scenario).unwrap();
    let input = Input {
        plate: (layout.plate.width, layout.plate.height),
        ambient: 35.0,
        items: items_of(&project, &layout, &tag),
        solution: None,
        kept: None,
        air_rise_k: with_air.then_some(result.balance.mean_air_c - bridge.scenario.ambient_c),
    };
    (input, result.devices)
}

#[test]
fn the_preview_follows_the_enclosure_size_on_a_big_cabinet() {
    let (input, solved) = cooling_heat(true);
    let preview = drawn_temps(&input);
    for (item, temp) in input.items.iter().zip(&preview) {
        let d = solved.iter().find(|d| d.id == item.id).unwrap();
        assert!(
            (temp - d.surface_c).abs() < 14.0,
            "{}: preview {temp:.1}, 2D surface {:.1}",
            item.tag,
            d.surface_c
        );
    }
}

#[test]
fn without_the_enclosure_the_preview_overshoots_a_big_cabinet() {
    // The fitted per-watt figure belongs to the lesson cabinet: on this one
    // the transformer reads far over the 2D model, which is why the preview
    // takes the air rise from the enclosure when it can.
    let (input, solved) = cooling_heat(false);
    let preview = drawn_temps(&input);
    let t1 = input
        .items
        .iter()
        .position(|i| i.tag.ends_with("-T1"))
        .unwrap();
    let d = solved.iter().find(|d| d.id == input.items[t1].id).unwrap();
    assert!(preview[t1] - d.surface_c > 15.0);
}

#[test]
fn the_preview_air_rise_is_solved_off_the_ui_thread_and_older_answers_stand_in() {
    use crate::app::heat::preview_air::PreviewAir;
    let (project, _layout, cab) = lesson_cabinet();
    let bridge = scenario_from_project(&project, cab, &BridgeOptions::default()).unwrap();
    let scenario = std::sync::Arc::new(bridge.scenario);
    let ctx = eframe::egui::Context::default();
    let mut air = PreviewAir::default();
    // The first call returns at once with nothing: the worker has only started.
    assert_eq!(air.get(1, &scenario, &ctx), None);
    assert!(air.busy());
    // The answer arrives later and is kept for that scenario.
    let t0 = std::time::Instant::now();
    let first = loop {
        if let Some(v) = air.get(1, &scenario, &ctx) {
            break v;
        }
        assert!(t0.elapsed().as_secs() < 120, "the worker never answered");
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    assert!(first > 0.0 && first < 60.0, "{first}");
    assert!(!air.busy());
    assert_eq!(air.get(1, &scenario, &ctx), Some(first));
    // An edit (another key) keeps showing the older answer while a new solve runs.
    assert_eq!(air.get(2, &scenario, &ctx), Some(first));
    assert!(air.busy());
    assert_eq!(air.latest(), Some(first));
}
