//! The air rise the Heat preview is scaled by (an estimate): the quick
//! lumped model of `novo-thermal` solves the actual enclosure, on a worker
//! thread, because on a big cabinet it takes longer than a frame. Until the
//! answer for the cabinet as it is now arrives, the answer for the one before
//! is used (stale while it revalidates), and the preview falls back to the
//! fitted figure only when there has never been one.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use eframe::egui;
use novo_thermal::Scenario;

#[derive(Default)]
pub(in crate::app) struct PreviewAir {
    /// The last finished answer and the scenario key it is for.
    cached: Option<(u64, Option<f64>)>,
    /// The solve in flight and its scenario key. At most one runs at a time.
    job: Option<(u64, Receiver<Option<f64>>)>,
}

/// Mean air rise over ambient, K, from the quick lumped model.
fn solve(scenario: &Scenario) -> Option<f64> {
    novo_thermal::simulate_steady(scenario)
        .ok()
        .map(|r| r.balance.mean_air_c - scenario.ambient_c)
        .filter(|v| v.is_finite() && *v >= 0.0)
}

impl PreviewAir {
    /// The latest finished answer, whatever scenario it was for.
    pub(in crate::app) fn latest(&self) -> Option<f64> {
        self.cached.and_then(|(_, v)| v)
    }

    /// True while a solve is running.
    #[cfg(test)]
    pub(in crate::app) fn busy(&self) -> bool {
        self.job.is_some()
    }

    /// The air rise for the cabinet with this scenario `key`: the finished
    /// answer when there is one, otherwise the latest older one while a worker
    /// solves this scenario. Never blocks.
    pub(in crate::app) fn get(
        &mut self,
        key: u64,
        scenario: &Arc<Scenario>,
        ctx: &egui::Context,
    ) -> Option<f64> {
        self.get_with(key, scenario, ctx, solve)
    }

    /// `get` with the solver given, so a test can make the worker panic.
    fn get_with(
        &mut self,
        key: u64,
        scenario: &Arc<Scenario>,
        ctx: &egui::Context,
        solver: fn(&Scenario) -> Option<f64>,
    ) -> Option<f64> {
        if let Some((k, v)) = self.cached
            && k == key
        {
            return v;
        }
        if let Some((job_key, rx)) = &self.job {
            let job_key = *job_key;
            match rx.try_recv() {
                Ok(v) => {
                    self.cached = Some((job_key, v));
                    self.job = None;
                    if job_key == key {
                        return v;
                    }
                }
                Err(TryRecvError::Empty) => return self.latest(),
                // The worker panicked: no answer for that scenario, and no retry
                // for it either (that would panic again every frame). The next
                // edit starts a fresh worker.
                Err(TryRecvError::Disconnected) => {
                    // Logged once: the key is cached below, so there is no retry.
                    log::warn!(
                        "The heat preview's air-rise solve stopped without an answer; the fitted figure is used for this cabinet."
                    );
                    self.cached = Some((job_key, None));
                    self.job = None;
                    if job_key == key {
                        return None;
                    }
                }
            }
        }
        // Nothing running for this cabinet: start a worker.
        let (tx, rx) = channel();
        let scenario = Arc::clone(scenario);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(solver(&scenario));
            ctx.request_repaint();
        });
        self.job = Some((key, rx));
        self.latest()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scenario() -> Arc<Scenario> {
        // The solver is replaced in these tests: any scenario will do.
        let project = novo_core::Project::from_json(include_str!(
            "../../../../../assets/lessons/wire-routing/project.json"
        ))
        .unwrap();
        let cab = project
            .structures()
            .find(|s: &&novo_core::Structure| s.enclosure)
            .unwrap()
            .id;
        let mut project = project;
        project
            .transact("size", |tx| {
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
        let b = novo_thermal::bridge::scenario_from_project(
            &project,
            cab,
            &novo_thermal::bridge::BridgeOptions::default(),
        )
        .unwrap();
        Arc::new(b.scenario)
    }

    fn wait_for(
        air: &mut PreviewAir,
        key: u64,
        s: &Arc<Scenario>,
        ctx: &egui::Context,
        f: fn(&Scenario) -> Option<f64>,
    ) -> Option<f64> {
        let t0 = std::time::Instant::now();
        loop {
            let v = air.get_with(key, s, ctx, f);
            if !air.busy() {
                return v;
            }
            assert!(t0.elapsed().as_secs() < 30, "the worker never ended");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    fn panics(_: &Scenario) -> Option<f64> {
        panic!("the solver fell over");
    }

    fn five(_: &Scenario) -> Option<f64> {
        Some(5.0)
    }

    #[test]
    fn a_worker_that_panics_is_not_retried_for_that_cabinet_but_the_next_edit_respawns() {
        let s = scenario();
        let ctx = egui::Context::default();
        let mut air = PreviewAir::default();
        assert_eq!(wait_for(&mut air, 1, &s, &ctx, panics), None);
        // Same cabinet again: the failure stands, no new worker.
        assert_eq!(air.get_with(1, &s, &ctx, five), None);
        assert!(!air.busy(), "no retry for the key that panicked");
        // An edit changes the key: a fresh worker runs and answers.
        assert_eq!(wait_for(&mut air, 2, &s, &ctx, five), Some(5.0));
        assert_eq!(air.latest(), Some(5.0));
    }
}
