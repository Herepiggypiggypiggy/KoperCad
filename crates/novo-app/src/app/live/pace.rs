//! How fast time passes on the bench: paused, slow motion, real time or faster. Everything that
//! counts seconds in the live view (timer contacts, hoist and drive runs, protective devices,
//! the drawing's animation) gets its step from here, so they stay in step with each other.

use eframe::egui;

/// Seconds one press of "Step" moves a paused bench.
const STEP_S: f64 = 0.1;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::app) enum Rate {
    Paused,
    Tenth,
    Quarter,
    #[default]
    Real,
    Fourfold,
}

impl Rate {
    const ALL: [Self; 5] = [
        Self::Paused,
        Self::Tenth,
        Self::Quarter,
        Self::Real,
        Self::Fourfold,
    ];

    fn factor(self) -> f64 {
        match self {
            Self::Paused => 0.0,
            Self::Tenth => 0.1,
            Self::Quarter => 0.25,
            Self::Real => 1.0,
            Self::Fourfold => 4.0,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Paused => "Pause",
            Self::Tenth => "×0.1",
            Self::Quarter => "×0.25",
            Self::Real => "×1",
            Self::Fourfold => "×4",
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub(in crate::app) struct Pace {
    pub(super) rate: Rate,
    /// "Step" was pressed: the next frame moves a paused bench on.
    step: bool,
    /// Bench seconds the last frame moved.
    last: f64,
    /// Bench seconds since the live view came on.
    clock: f64,
    /// Time of day on the bench: it also runs between frames, when nothing repaints, and stands
    /// still while paused. What the switching timeline is stamped with.
    stamp: f64,
    /// Egui time of the last [`Self::tick`].
    seen: Option<f64>,
}

impl Pace {
    /// Moves the stamp on to egui time `now`, at the rate set now.
    pub(in crate::app) fn tick(&mut self, now: f64) {
        if let Some(seen) = self.seen.replace(now) {
            self.stamp += (now - seen).max(0.0) * self.rate.factor();
        }
    }

    pub(in crate::app) fn stamp(&self) -> f64 {
        self.stamp
    }

    /// Bench seconds for a frame that took `raw` seconds. A second view asking in the same frame
    /// passes zero and changes nothing.
    pub(in crate::app) fn apply(&mut self, raw: f64) -> f64 {
        if raw <= 0.0 {
            return 0.0;
        }
        self.last = if self.rate == Rate::Paused {
            if std::mem::take(&mut self.step) {
                self.stamp += STEP_S;
                STEP_S
            } else {
                0.0
            }
        } else {
            raw * self.rate.factor()
        };
        self.clock += self.last;
        self.last
    }

    /// Bench seconds this frame moved.
    pub(in crate::app) fn frame_dt(&self) -> f64 {
        self.last
    }

    /// Bench seconds since the live view came on: what a ramp counts from.
    pub(super) fn now(&self) -> f64 {
        self.clock
    }

    /// The time controls belong on the Live card: something counts seconds, or time is not real.
    pub(super) fn wanted(&self, counts_seconds: bool) -> bool {
        counts_seconds || self.rate != Rate::Real
    }

    pub(super) fn row(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            ui.weak("Time");
            for rate in Rate::ALL {
                if ui
                    .selectable_label(self.rate == rate, rate.label())
                    .clicked()
                {
                    self.rate = rate;
                    self.step = false;
                }
            }
            if self.rate == Rate::Paused
                && ui
                    .small_button("Step 0.1 s")
                    .on_hover_text("Move the paused bench on by a tenth of a second")
                    .clicked()
            {
                self.step = true;
                ui.ctx().request_repaint();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_paused_bench_moves_only_by_steps() {
        let mut pace = Pace {
            rate: Rate::Paused,
            ..Pace::default()
        };
        assert_eq!(pace.apply(0.02), 0.0);
        pace.step = true;
        assert_eq!(pace.apply(0.02), STEP_S);
        assert_eq!(pace.apply(0.02), 0.0);
        assert_eq!(pace.now(), STEP_S);
    }

    #[test]
    fn slow_motion_scales_the_frame_and_a_second_view_changes_nothing() {
        let mut pace = Pace {
            rate: Rate::Tenth,
            ..Pace::default()
        };
        assert!((pace.apply(0.5) - 0.05).abs() < 1e-12);
        assert_eq!(pace.apply(0.0), 0.0);
        assert!((pace.frame_dt() - 0.05).abs() < 1e-12);
    }

    #[test]
    fn the_row_shows_for_timers_or_whenever_time_is_not_real() {
        let real = Pace::default();
        assert!(!real.wanted(false));
        assert!(real.wanted(true));
        let slow = Pace {
            rate: Rate::Quarter,
            ..Pace::default()
        };
        assert!(slow.wanted(false));
    }

    #[test]
    fn the_stamp_follows_the_rate_also_across_idle_time() {
        let mut p = Pace::default();
        p.tick(1.0);
        p.tick(11.0);
        assert_eq!(p.stamp(), 10.0, "real time, with no frame in between");
        p.rate = Rate::Paused;
        p.tick(30.0);
        assert_eq!(p.stamp(), 10.0, "paused");
        p.rate = Rate::Tenth;
        p.tick(40.0);
        assert_eq!(p.stamp(), 11.0, "slow motion");
    }
}
