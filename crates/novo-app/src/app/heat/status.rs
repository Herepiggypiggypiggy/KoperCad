//! One simulation state for every view. The Cabinet strip, the 3D Heat panel
//! and the 3D status chip all read [`HeatState::sim_status`] and press Cancel
//! through [`HeatState::cancel`], so the person never has to go back to the
//! Cabinet view to see whether the heat run is going, done, out of date or
//! has failed.

use crate::app::heat::{self, HeatState};

/// Where the heat simulation stands.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::app) enum SimStatus {
    /// No result and nothing running.
    NotRun,
    /// A run is going (or ending, after Cancel).
    Running {
        /// 0 to 1 over the whole run; `None` while the solver is still setting
        /// up and has no iteration to measure by.
        fraction: Option<f32>,
        /// "Coarse 3D · it 120 · 14 s", or the setup stage ("meshing · 4 s").
        label: String,
        /// Cancel was pressed; the run is ending.
        stopping: bool,
    },
    /// A result of the current cabinet.
    Done {
        /// "Coarse 3D · not validated" and the like.
        label: String,
        converged: bool,
    },
    /// A result of an earlier cabinet: something changed since.
    OutOfDate,
    /// Nothing was run since the project opened, but it holds a saved result.
    Saved,
    /// The last run (or the start of one) failed; the sentence says why.
    Failed(String),
}

impl SimStatus {
    /// One short line for a chip.
    pub(in crate::app) fn text(&self) -> String {
        match self {
            SimStatus::NotRun => "Heat: not simulated".into(),
            SimStatus::Running {
                label,
                stopping: true,
                ..
            } => format!("Heat: stopping · {label}"),
            SimStatus::Running { label, .. } => format!("Heat: {label}"),
            SimStatus::Done { label, converged } => {
                if *converged {
                    format!("Heat: {label}")
                } else {
                    format!("Heat: {label} (not converged)")
                }
            }
            SimStatus::Saved => "Heat: saved result, not run this session".into(),
            SimStatus::OutOfDate => "Heat: out of date, simulate again".into(),
            SimStatus::Failed(why) => format!("Heat: {why}"),
        }
    }
}

impl HeatState {
    /// Between two levels (or before the first iteration): the level that is coming up with
    /// "it 0", so the line keeps the shape of a running level; setup stage names otherwise.
    pub(in crate::app) fn waiting_label(&self, secs: f64) -> String {
        match self
            .run
            .as_ref()
            .and_then(|r| r.levels.get(self.levels_done))
        {
            Some(f) if self.levels_done > 0 => crate::app::heat::progress::label_at(*f, 0, secs),
            _ => crate::app::heat::progress::preparing_label(
                self.run.as_ref().map_or("", heat::Runner::phase),
                secs,
            ),
        }
    }

    /// How far the run is while a level has not reported yet: the finished levels.
    fn levels_done_fraction(&self, r: &heat::Runner) -> Option<f32> {
        (self.levels_done > 0)
            .then(|| (self.levels_done as f32 / r.levels.len().max(1) as f32).clamp(0.0, 1.0))
    }

    /// The state of the heat simulation as the views show it.
    pub(in crate::app) fn sim_status(&self) -> SimStatus {
        if self.running() {
            let (fraction, label) = match (&self.progress, &self.run) {
                (Some(p), Some(r)) => {
                    let secs = r.elapsed_s();
                    (
                        Some(crate::app::heat::progress::fraction(&r.levels, p)),
                        crate::app::heat::progress::label(p, secs),
                    )
                }
                (None, Some(r)) => (
                    self.levels_done_fraction(r),
                    self.waiting_label(r.elapsed_s()),
                ),
                _ => (None, "heat-up".into()),
            };
            return SimStatus::Running {
                fraction,
                label,
                stopping: self.stopping(),
            };
        }
        if let Some(why) = self.failure() {
            return SimStatus::Failed(why.to_owned());
        }
        match self.solution() {
            Some(_) if self.live.is_stale() => SimStatus::OutOfDate,
            Some(sol) => {
                let p = &sol.snapshot.progress;
                SimStatus::Done {
                    label: heat::status_label(p, sol.snapshot.accuracy.validated),
                    converged: p.converged || heat::nothing_to_heat(&sol.snapshot),
                }
            }
            None if self.saved.is_some() => SimStatus::Saved,
            None => SimStatus::NotRun,
        }
    }

    /// The last notice when it is a failure (not "Stopped", which keeps its
    /// result).
    fn failure(&self) -> Option<&str> {
        self.notice.as_deref().filter(|n| {
            n.starts_with("Cannot simulate")
                || n.starts_with("The simulation")
                || n.starts_with("The heat-up")
                || n.starts_with("Open an enclosure")
        })
    }

    /// Whether a Cancel button should be live: a run goes and Cancel was not pressed yet.
    pub(in crate::app) fn can_cancel(&self) -> bool {
        self.running() && !self.stopping()
    }
}
