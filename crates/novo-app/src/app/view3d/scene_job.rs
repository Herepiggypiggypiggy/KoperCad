//! The 3D scene build off the window thread (T15, `handoff/perf-stability/3D-WORKER-DESIGN.md`).
//!
//! The pure part of a rebuild (routing, wires, wire facts, duct fill, the
//! scene itself, the surface devices, the fill tints and the build-order
//! steps) is [`build`]: one function that the synchronous path and the worker
//! both run, so the two cannot differ. The part that needs the window thread
//! (maker models, layers, hidden items, the refresh against the old scene and
//! the shared mesh library) stays in `mod.rs` and runs when the bundle lands.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Instant;

use novo_core::{Project, StructureId};
use novo_view3d::assembly::Step;
use novo_view3d::build::{Options, WireInput, model};
use novo_view3d::scene::ItemId;
use novo_view3d::{Layers, Scene};

use super::wires::WireFacts;
use super::{build_order, duct_fill, hot_devices, surface_devices, wires};
use crate::app::cabinet::routes::DuctFill;

/// A rebuild at or under this many milliseconds stays on the window thread:
/// small cabinets build faster than a worker can be woken, and every test and
/// QA scenario that reads the scene right after a frame stays deterministic.
pub(super) const BACKGROUND_FROM_MS: f32 = 25.0;
/// The label of the updating dot stays this long after a job ends.
pub(super) const LABEL_HOLD: std::time::Duration = std::time::Duration::from_secs(1);
/// A job that runs longer than this shows the "updating" dot.
pub(super) const DOT_AFTER_MS: u128 = 150;

/// What a scene was built for. A result whose key is not the current one is
/// dropped.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Key {
    pub(super) id: StructureId,
    pub(super) revision: u64,
    pub(super) layers: Layers,
    pub(super) assembly: Option<usize>,
    pub(super) explode: bool,
    pub(super) wire_it: Option<usize>,
    pub(super) hidden: BTreeSet<ItemId>,
    pub(super) duct_fill: bool,
    pub(super) lineup: bool,
    pub(super) models: u64,
}

/// Everything the pure build reads.
pub(super) struct Request<'a> {
    pub(super) project: Cow<'a, Project>,
    pub(super) id: StructureId,
    pub(super) layers_wires: bool,
    pub(super) want_fill: bool,
    /// All sections side by side instead of the one enclosure.
    pub(super) lineup: bool,
    pub(super) with_steps: bool,
    /// Routed wires and fills already known for this revision.
    pub(super) cached_wires: Option<Vec<WireInput>>,
    pub(super) cached_fills: Option<Vec<DuctFill>>,
    /// The wires of the Wire-it step, which replace the layer's wires.
    pub(super) wire_it_wires: Option<Vec<WireInput>>,
}

/// The finished pure part.
pub(super) struct Bundle {
    /// `None` when the enclosure has no scene (nothing to draw).
    pub(super) scene: Option<Scene>,
    pub(super) wires: Option<(Vec<WireInput>, std::collections::BTreeMap<u64, WireFacts>)>,
    pub(super) fills: Option<Vec<DuctFill>>,
    pub(super) steps: Vec<Step>,
    /// The sections of a lineup scene, left to right.
    pub(super) sections: Vec<novo_view3d::build::lineup::SectionExtent>,
    pub(super) routing_ms: Option<f32>,
    pub(super) total_ms: f32,
}

/// The pure build. The same code runs on the window thread and on the worker.
pub(super) fn build(req: &Request<'_>) -> Bundle {
    let started = Instant::now();
    let project: &Project = &req.project;
    let id = req.id;
    if req.lineup
        && let Some(l) = model::lineup(project, req.layers_wires)
    {
        return Bundle {
            scene: Some(l.scene),
            wires: None,
            fills: None,
            steps: Vec::new(),
            sections: l.sections,
            routing_ms: None,
            total_ms: started.elapsed().as_secs_f32() * 1000.0,
        };
    }
    let mut routing_ms = None;
    let mut new_wires = None;
    let mut new_fills = None;
    let need_wires = req.layers_wires && req.cached_wires.is_none();
    let need_fill = req.want_fill && req.cached_fills.is_none();
    if need_wires || need_fill {
        let routed = novo_routing::model::route_project(project);
        if req.want_fill {
            new_fills = Some(
                routed
                    .plans
                    .iter()
                    .find(|(s, _)| *s == id)
                    .map(|(_, plan)| crate::app::cabinet::routes::duct_fills(project, id, plan))
                    .unwrap_or_default(),
            );
        }
        if need_wires {
            let inputs = model::wires_with(project, id, &routed);
            let on_plate = inputs.iter().map(|w| w.id).collect();
            let hot = hot_devices(project, id);
            let facts = wires::facts(project, id, &routed, &on_plate, &hot);
            new_wires = Some((inputs, facts));
        }
        routing_ms = Some(started.elapsed().as_secs_f32() * 1000.0);
    }
    let wires = if let Some(w) = &req.wire_it_wires {
        w.clone()
    } else if req.layers_wires {
        match (&new_wires, &req.cached_wires) {
            (Some((w, _)), _) => w.clone(),
            (None, Some(w)) => w.clone(),
            _ => Vec::new(),
        }
    } else {
        Vec::new()
    };
    let options = Options {
        shell: model::shell(project, id),
        wires,
    };
    let mut scene = model::scene(project, id, &options);
    if let Some(built) = &mut scene {
        if let (Some(sum), Some(lay)) = (
            crate::app::cabinet::surfaces::summarize(project, id),
            novo_layout::model::load(project, id),
        ) {
            surface_devices::push(built, &sum, &lay, &model::inputs(project, id));
        }
        if req.want_fill {
            let fills = new_fills.as_ref().or(req.cached_fills.as_ref());
            if let Some(fills) = fills {
                duct_fill::tint(built, fills);
            }
        }
    }
    let steps = if req.with_steps {
        build_order::sequence(project, id)
    } else {
        Vec::new()
    };
    Bundle {
        scene,
        wires: new_wires,
        fills: new_fills,
        steps,
        sections: Vec::new(),
        routing_ms,
        total_ms: started.elapsed().as_secs_f32() * 1000.0,
    }
}

/// One build on a worker thread. At most one runs at a time.
pub(super) struct SceneJob {
    pub(super) key: Key,
    pub(super) started: Instant,
    rx: Receiver<std::thread::Result<Bundle>>,
}

/// How a poll of the job went.
pub(super) enum Polled {
    Waiting,
    /// The bundle, for the key the job was started with.
    Done(Box<Bundle>),
    /// The worker panicked or went away: build this key on the window thread.
    Failed,
}

impl SceneJob {
    pub(super) fn start(key: Key, req: Request<'static>, wake: eframe::egui::Context) -> Self {
        let (tx, rx) = channel();
        let spawned = std::thread::Builder::new()
            .name("scene-build".into())
            .spawn(move || {
                let begun = Instant::now();
                let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| build(&req)));
                // Pacing for QA pictures: a build lasts at least this long, so the dot can be seen.
                if let Some(ms) = std::env::var("KOPERCAD_SCENE_JOB_MIN_MS")
                    .ok()
                    .and_then(|v| v.parse::<u64>().ok())
                {
                    let min = std::time::Duration::from_millis(ms);
                    std::thread::sleep(min.saturating_sub(begun.elapsed()));
                }
                let _ = tx.send(out);
                wake.request_repaint();
            });
        // A thread that cannot start leaves `rx` disconnected: `Failed`.
        let _ = spawned;
        Self {
            key,
            started: Instant::now(),
            rx,
        }
    }

    pub(super) fn poll(&self) -> Polled {
        match self.rx.try_recv() {
            Ok(Ok(b)) => Polled::Done(Box::new(b)),
            Ok(Err(_)) | Err(TryRecvError::Disconnected) => Polled::Failed,
            Err(TryRecvError::Empty) => Polled::Waiting,
        }
    }

    pub(super) fn shows_dot(&self) -> bool {
        self.started.elapsed().as_millis() >= DOT_AFTER_MS
    }
}
