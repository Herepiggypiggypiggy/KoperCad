//! What the recorder can be triggered by: a change of one signal, a pulse that
//! is shorter or longer than a limit, a combination of states, or a motor
//! current crossing a level. A trigger either stops the recording shortly
//! after it (a single shot) or marks every occurrence while recording goes on.
//!
//! Triggers are judged once per recorded sample, so a pulse limit is only as
//! fine as the frame time.

use crate::recorder::{Edge, SignalKey};
use crate::timing::Level;
use novo_core::SymbolId;

/// The event that fires a trigger.
#[derive(Debug, Clone, PartialEq)]
pub enum Condition {
    /// One signal changes.
    Edge { signal: SignalKey, edge: Edge },
    /// A signal stays on (or off) longer than `seconds`, or for less. On is
    /// high and off is low: a faulted motor is neither.
    Pulse {
        signal: SignalKey,
        on: bool,
        longer: bool,
        seconds: f64,
    },
    /// All of these become true together; `true` asks for on.
    State(Vec<(SignalKey, bool)>),
    /// A motor current rises above, or falls below, a level in A.
    Current {
        motor: SymbolId,
        above: bool,
        amps: f64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Trigger {
    pub condition: Condition,
    /// Fires on every `count`-th occurrence; 0 counts as 1.
    pub count: u32,
    /// Seconds recorded after the event before the recording stops.
    pub after: f64,
    /// Stop the recording, or only mark the chart and go on.
    pub stop: bool,
}

impl Trigger {
    /// A single shot on a change of one signal.
    pub fn on_edge(signal: SignalKey, edge: Edge, after: f64) -> Self {
        Self {
            condition: Condition::Edge { signal, edge },
            count: 1,
            after,
            stop: true,
        }
    }
}

/// The memory a condition needs between samples.
#[derive(Debug, Clone, Default)]
pub(crate) struct Watch {
    /// Whether the signal was on, or the condition true, one sample ago.
    was: Option<bool>,
    /// The signal's level one sample ago, for a change trigger.
    level: Option<Level>,
    /// When the pulse being timed began; `None` when its start was not seen.
    since: Option<f64>,
    /// The pulse being timed has already fired.
    reported: bool,
    hits: u32,
    /// The awaited condition has been true since the first sample seen.
    held: bool,
}

impl Watch {
    /// Forgets what was seen, after a gap in the recording.
    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }

    /// What the trigger waits for was already true when watching began, and has
    /// been since: it fires only after it has stopped and started again.
    pub(crate) fn held(&self) -> bool {
        self.held
    }

    /// Notes a sample of the awaited condition for [`Self::held`].
    fn note(&mut self, now: Option<bool>) {
        self.held = now == Some(true) && (self.held || self.was.is_none());
    }

    /// Takes the sample at `t` and says whether the trigger fires on it.
    pub(crate) fn step(
        &mut self,
        trigger: &Trigger,
        t: f64,
        level: impl Fn(SignalKey) -> Option<Level>,
        amps: impl Fn(SymbolId) -> Option<f64>,
    ) -> bool {
        // A motor that hums or stands on a short is faulted: neither on nor off.
        let is = |key, want| level(key).map(|l| l == if want { Level::High } else { Level::Low });
        let event = match &trigger.condition {
            Condition::Edge { signal, edge } => {
                // Levels, not on and off: a running motor that loses a phase changes.
                let now = level(*signal);
                let event = match (self.level, now) {
                    (Some(a), Some(b)) if a != b => match edge {
                        Edge::Rise => b == Level::High,
                        Edge::Fall => b == Level::Low,
                        Edge::Either => true,
                    },
                    _ => false,
                };
                self.level = now;
                event
            }
            Condition::Pulse {
                signal,
                on: wanted,
                longer,
                seconds,
            } => {
                let now = is(*signal, *wanted);
                let mut event = false;
                match (self.was, now) {
                    (Some(false), Some(true)) => {
                        self.since = Some(t);
                        self.reported = false;
                    }
                    (Some(true), Some(false)) => {
                        if let Some(since) = self.since {
                            // A pulse ending on the first sample past the limit still counts.
                            event = if *longer {
                                !self.reported && t - since > *seconds + 1e-9
                            } else {
                                t - since < *seconds - 1e-9
                            };
                        }
                        self.since = None;
                    }
                    _ => {}
                }
                self.note(now);
                if *longer
                    && now == Some(true)
                    && !self.reported
                    && let Some(since) = self.since
                    && t - since > *seconds + 1e-9
                {
                    self.reported = true;
                    event = true;
                }
                self.was = now;
                event
            }
            Condition::State(wanted) => {
                let now = (!wanted.is_empty()).then(|| {
                    wanted
                        .iter()
                        .all(|&(key, want)| is(key, want) == Some(true))
                });
                self.note(now);
                let event = self.was == Some(false) && now == Some(true);
                self.was = now;
                event
            }
            Condition::Current {
                motor,
                above,
                amps: limit,
            } => {
                let now = amps(*motor).map(|a| if *above { a > *limit } else { a < *limit });
                self.note(now);
                let event = self.was == Some(false) && now == Some(true);
                self.was = now;
                event
            }
        };
        if !event {
            return false;
        }
        self.hits += 1;
        if self.hits >= trigger.count.max(1) {
            self.hits = 0;
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recorder::SignalKind;

    fn key(n: u64) -> SignalKey {
        SignalKey {
            kind: SignalKind::Coil,
            symbol: SymbolId(n),
        }
    }

    /// Feeds one sample a second; `levels[i]` are the signals 1 and 2 at `i`.
    fn run(trigger: &Trigger, levels: &[(u8, u8)]) -> Vec<usize> {
        let mut watch = Watch::default();
        (0..levels.len())
            .filter(|&i| {
                let l = |v: u8| if v == 1 { Level::High } else { Level::Low };
                watch.step(
                    trigger,
                    i as f64,
                    |k| {
                        Some(l(if k == key(1) {
                            levels[i].0
                        } else {
                            levels[i].1
                        }))
                    },
                    |_| Some(f64::from(levels[i].0) * 10.0),
                )
            })
            .collect()
    }

    fn trigger(condition: Condition) -> Trigger {
        Trigger {
            condition,
            count: 1,
            after: 0.0,
            stop: true,
        }
    }

    const WAVE: [(u8, u8); 10] = [
        (0, 1),
        (1, 1),
        (0, 0),
        (1, 0),
        (1, 1),
        (1, 1),
        (1, 1),
        (0, 0),
        (1, 1),
        (0, 0),
    ];

    #[test]
    fn edges_count_and_the_first_sample_is_no_change() {
        let mut t = Trigger::on_edge(key(1), Edge::Rise, 0.0);
        assert_eq!(run(&t, &WAVE), [1, 3, 8]);
        t.count = 2;
        assert_eq!(run(&t, &WAVE), [3]);
        assert_eq!(
            run(
                &trigger(Condition::Edge {
                    signal: key(2),
                    edge: Edge::Fall
                }),
                &WAVE
            ),
            [2, 7, 9]
        );
    }

    #[test]
    fn a_change_trigger_sees_a_running_motor_go_to_alarm() {
        let levels = [
            Level::Low,
            Level::High,
            Level::Alarm,
            Level::Alarm,
            Level::Low,
        ];
        let fired = |edge| {
            let t = Trigger::on_edge(key(1), edge, 0.0);
            let mut watch = Watch::default();
            (0..levels.len())
                .filter(|&i| watch.step(&t, i as f64, |_| Some(levels[i]), |_| None))
                .collect::<Vec<_>>()
        };
        assert_eq!(fired(Edge::Either), [1, 2, 4]);
        assert_eq!(fired(Edge::Rise), [1]);
        assert_eq!(fired(Edge::Fall), [4]);
    }

    #[test]
    fn short_and_long_pulses() {
        let pulse = |longer, seconds| {
            trigger(Condition::Pulse {
                signal: key(1),
                on: true,
                longer,
                seconds,
            })
        };
        // On pulses: 1 s at 1, 4 s from 3, 1 s from 8.
        assert_eq!(run(&pulse(false, 2.0), &WAVE), [2, 9]);
        assert_eq!(run(&pulse(true, 2.0), &WAVE), [6]);
    }

    #[test]
    fn a_state_fires_when_it_becomes_true() {
        let t = trigger(Condition::State(vec![(key(1), true), (key(2), true)]));
        assert_eq!(run(&t, &WAVE), [1, 4, 8]);
        assert_eq!(
            run(&trigger(Condition::State(Vec::new())), &WAVE),
            [0usize; 0]
        );
    }

    #[test]
    fn a_condition_true_from_the_start_is_reported_and_fires_next_time() {
        let waves: [(u8, u8); 5] = [(1, 1), (1, 1), (0, 0), (1, 1), (1, 1)];
        for condition in [
            Condition::State(vec![(key(1), true), (key(2), true)]),
            Condition::Current {
                motor: SymbolId(9),
                above: true,
                amps: 5.0,
            },
            Condition::Pulse {
                signal: key(1),
                on: true,
                longer: true,
                seconds: 0.5,
            },
        ] {
            let t = trigger(condition);
            let mut watch = Watch::default();
            let seen: Vec<(bool, bool)> = waves
                .iter()
                .enumerate()
                .map(|(i, &(a, b))| {
                    let l = |v: u8| if v == 1 { Level::High } else { Level::Low };
                    let fired = watch.step(
                        &t,
                        i as f64,
                        |k| Some(l(if k == key(1) { a } else { b })),
                        |_| Some(f64::from(a) * 10.0),
                    );
                    (fired, watch.held())
                })
                .collect();
            assert!(
                seen[0] == (false, true) && seen[1] == (false, true),
                "{t:?} {seen:?}"
            );
            assert!(!seen[2].1 && !seen[3].1, "{t:?} {seen:?}");
            assert!(seen[3].0 || seen[4].0, "{t:?} {seen:?}");
        }
    }

    #[test]
    fn a_current_crossing_fires_once_per_crossing() {
        let t = trigger(Condition::Current {
            motor: SymbolId(9),
            above: true,
            amps: 5.0,
        });
        assert_eq!(run(&t, &WAVE), [1, 3, 8]);
    }

    #[test]
    fn a_faulted_motor_is_neither_on_nor_off() {
        let levels = [Level::Low, Level::Alarm, Level::High];
        let fired = |condition| {
            let t = trigger(condition);
            let mut watch = Watch::default();
            (0..levels.len())
                .filter(|&i| watch.step(&t, i as f64, |_| Some(levels[i]), |_| None))
                .collect::<Vec<_>>()
        };
        let rise = Condition::Edge {
            signal: key(1),
            edge: Edge::Rise,
        };
        assert_eq!(fired(rise), [2]);
        assert_eq!(fired(Condition::State(vec![(key(1), true)])), [2]);
    }

    #[test]
    fn a_long_pulse_that_ends_just_past_the_limit_fires() {
        let t = trigger(Condition::Pulse {
            signal: key(1),
            on: true,
            longer: true,
            seconds: 0.5,
        });
        // On from 1 to 2: the sample at 1 is 0 s old, the one at 2 is already off.
        assert_eq!(run(&t, &[(0, 0), (1, 0), (0, 0)]), [2]);
    }
}
