//! The Heat panel over the plate: the same panel as in the 3D view (Setup, Run,
//! Result, Display), on the same project state. The Cabinet used to carry a
//! second toolbar row of Heat controls; this replaces it.

use eframe::egui;
use novo_core::{Device, DeviceId, Project, StructureId};

use crate::app::heat::settings::VentSpec;
use crate::app::view3d::{heat_view, vents};

/// What the panel needs between frames: the enclosure the openings sit in for
/// the project revision it was read at, and the air measured through them.
/// The Temperature legend card's width and the gap round it (`heat::legend`).
const LEGEND_WIDTH: f32 = 204.0;
const LEGEND_GAP: f32 = 12.0;

#[derive(Default)]
pub(in crate::app) struct Cache {
    enclosure: Option<((StructureId, u64), Option<novo_thermal::model::Enclosure>)>,
    flows: Option<(u64, Vec<VentSpec>, Vec<Option<f64>>)>,
}

/// Draws the panel over `plate` when Heat is on.
pub(in crate::app) fn show(
    ctx: &egui::Context,
    cache: &mut Cache,
    heat: &mut crate::app::heat::HeatState,
    project: &Project,
    structure: StructureId,
    plate: egui::Rect,
) {
    let revision = project.revision();
    if cache.enclosure.as_ref().map(|(k, _)| *k) != Some((structure, revision)) {
        let built = novo_thermal::bridge::scenario_from_project(
            project,
            structure,
            &novo_thermal::bridge::BridgeOptions::default(),
        )
        .ok()
        .map(|b| b.scenario.enclosure);
        cache.enclosure = Some(((structure, revision), built));
    }
    let enclosure = cache.enclosure.as_ref().and_then(|(_, e)| e.clone());
    let solution = heat.solution();
    let specs = heat.settings.vents.clone();
    let flows: Vec<Option<f64>> = match (&solution, &enclosure) {
        (Some(sol), Some(e)) if !heat.live.is_stale() && !specs.is_empty() => {
            let fresh = cache
                .flows
                .as_ref()
                .is_some_and(|(id, s, _)| *id == sol.id && *s == specs);
            if !fresh {
                let measured = specs
                    .iter()
                    .map(|v| {
                        crate::app::heat::openings::measured_m3h(&sol.snapshot, &v.footprint(e))
                    })
                    .collect();
                cache.flows = Some((sol.id, specs.clone(), measured));
            }
            cache
                .flows
                .as_ref()
                .map(|(_, _, f)| f.clone())
                .unwrap_or_default()
        }
        _ => vec![None; specs.len()],
    };
    let stale = heat.live.is_stale();
    let suggestion = solution
        .as_ref()
        .and_then(|sol| vents::suggestion(sol, &mut heat.cooling));
    let shown = vents::Shown {
        flows: &flows,
        running: heat.running(),
        stale: stale && solution.is_some(),
        suggestion: suggestion.as_ref(),
    };
    let tag_of = |raw: u64| {
        project
            .get::<Device>(DeviceId::from(raw))
            .and_then(|d| d.tag.device_code().map(str::to_owned))
            .unwrap_or_else(|| format!("device {raw}"))
    };
    // The Temperature legend hangs at the top right of the plate: the panel sits
    // beside it, left of it, so neither covers the other.
    let beside_legend = egui::Rect::from_min_max(
        plate.min,
        egui::pos2(
            (plate.max.x - LEGEND_WIDTH - 2.0 * LEGEND_GAP).max(plate.min.x),
            plate.max.y,
        ),
    );
    heat_view::show(
        ctx,
        beside_legend,
        heat,
        stale,
        &tag_of,
        enclosure.as_ref(),
        &shown,
        true,
    );
}
