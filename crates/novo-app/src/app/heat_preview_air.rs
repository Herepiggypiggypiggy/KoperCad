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
pub(super) struct PreviewAir {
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
    pub(super) fn latest(&self) -> Option<f64> {
        self.cached.and_then(|(_, v)| v)
    }

    /// True while a solve is running.
    #[cfg(test)]
    pub(super) fn busy(&self) -> bool {
        self.job.is_some()
    }

    /// The air rise for the cabinet with this scenario `key`: the finished
    /// answer when there is one, otherwise the latest older one while a worker
    /// solves this scenario. Never blocks.
    pub(super) fn get(
        &mut self,
        key: u64,
        scenario: &Arc<Scenario>,
        ctx: &egui::Context,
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
                Err(TryRecvError::Disconnected) => self.job = None,
            }
        }
        // Nothing running for this cabinet: start a worker.
        let (tx, rx) = channel();
        let scenario = Arc::clone(scenario);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(solve(&scenario));
            ctx.request_repaint();
        });
        self.job = Some((key, rx));
        self.latest()
    }
}
