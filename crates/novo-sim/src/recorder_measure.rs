//! Automatic measurements on a recording, the way an oscilloscope's measure
//! menu works: how often a signal switched, how long it was on, its frequency
//! and pulse widths, the delay from a change of one signal to a change of
//! another (pick-up and drop-out times, timer settings), and the minimum,
//! maximum, mean and RMS of an analog trace.
//!
//! Every measurement is over a time range, `from` to `to`, so the two cursors
//! of the recorder can pick out one operation.

use crate::recorder::Edge;
use crate::timing::{DigitalChannel, Level};
use crate::trace::Trace;

/// What a digital signal did inside a time range.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Stats {
    /// Changes from off to on (or to alarm).
    pub rises: usize,
    /// Changes back to off.
    pub falls: usize,
    /// Seconds spent on.
    pub on_time: f64,
    /// The share of the range spent on, 0 to 1.
    pub duty: f64,
    /// Mean time from one rise to the next; needs two rises.
    pub period: Option<f64>,
    /// The shortest and longest complete on pulse (rise and fall both in range).
    pub shortest_pulse: Option<f64>,
    pub longest_pulse: Option<f64>,
    pub last_pulse: Option<f64>,
}

impl Stats {
    /// Operations per second, from the mean period.
    pub fn frequency(&self) -> Option<f64> {
        self.period.filter(|&p| p > 0.0).map(|p| 1.0 / p)
    }
}

/// The instants `channel` changed in the direction of `edge`, inside the range.
/// The first level a signal was seen at is not a change.
pub fn changes(channel: &DigitalChannel, edge: Edge, from: f64, to: f64) -> Vec<f64> {
    channel
        .edges
        .windows(2)
        .filter(|w| {
            // As the trigger: on is running, off is stopped, a faulted motor is neither.
            let (a, b) = (w[0].1, w[1].1);
            a != b
                && match edge {
                    Edge::Rise => b == Level::High,
                    Edge::Fall => b == Level::Low,
                    Edge::Either => true,
                }
        })
        .map(|w| w[1].0)
        .filter(|&t| t >= from && t <= to)
        .collect()
}

/// Measures one digital signal over `from..to`.
pub fn stats(channel: &DigitalChannel, from: f64, to: f64) -> Stats {
    let (from, to) = (from.min(to), from.max(to));
    let rises = changes(channel, Edge::Rise, from, to);
    let falls = changes(channel, Edge::Fall, from, to);
    let on_time: f64 = channel
        .segments(to)
        .iter()
        .filter(|s| s.2 == Level::High)
        .map(|s| (s.1.min(to) - s.0.max(from)).max(0.0))
        .sum();
    // An on pulse ends where the signal stops being on, faulted or off.
    let widths: Vec<f64> = rises
        .iter()
        .filter_map(|&up| {
            let down = channel
                .edges
                .iter()
                .find(|e| e.0 > up && e.1 != Level::High)?;
            (down.0 <= to).then_some(down.0 - up)
        })
        .collect();
    let period = match rises.as_slice() {
        [first, .., last] => Some((last - first) / (rises.len() - 1) as f64),
        _ => None,
    };
    Stats {
        rises: rises.len(),
        falls: falls.len(),
        on_time,
        duty: if to > from {
            on_time / (to - from)
        } else {
            0.0
        },
        period,
        shortest_pulse: widths.iter().copied().reduce(f64::min),
        longest_pulse: widths.iter().copied().reduce(f64::max),
        last_pulse: widths.last().copied(),
    }
}

/// For each change `edge_a` of `a` inside the range, the time until the next
/// change `edge_b` of `b`, as `(instant of a's change, delay)`. A change of
/// `a` that `b` never answered before `a` changed the same way again is left
/// out. A change at the same instant is a delay of zero.
pub fn delays(
    a: &DigitalChannel,
    edge_a: Edge,
    b: &DigitalChannel,
    edge_b: Edge,
    from: f64,
    to: f64,
) -> Vec<(f64, f64)> {
    let starts = changes(a, edge_a, from, to);
    let ends = changes(b, edge_b, from, to);
    starts
        .iter()
        .enumerate()
        .filter_map(|(i, &start)| {
            let next = starts.get(i + 1).copied().unwrap_or(f64::INFINITY);
            ends.iter()
                .find(|&&end| end >= start && end < next)
                .map(|&end| (start, end - start))
        })
        .collect()
}

/// The smallest, mean and largest of a set of values.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spread {
    pub count: usize,
    pub min: f64,
    pub mean: f64,
    pub max: f64,
}

impl Spread {
    pub fn of(values: impl IntoIterator<Item = f64>) -> Option<Self> {
        let mut spread = Self {
            count: 0,
            min: f64::INFINITY,
            mean: 0.0,
            max: f64::NEG_INFINITY,
        };
        for v in values {
            spread.count += 1;
            spread.min = spread.min.min(v);
            spread.max = spread.max.max(v);
            spread.mean += v;
        }
        (spread.count > 0).then(|| {
            spread.mean /= spread.count as f64;
            spread
        })
    }
}

/// An analog trace over a range. The trace holds each value until the next
/// sample, so the mean and RMS are weighted by time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnalogStats {
    pub min: f64,
    pub max: f64,
    pub mean: f64,
    pub rms: f64,
}

/// `None` when the trace has no value anywhere in the range.
pub fn analog_stats(trace: &Trace, from: f64, to: f64) -> Option<AnalogStats> {
    let (from, to) = (from.min(to), from.max(to));
    // Nothing is measured past the last sample.
    let last = trace.t.last().copied().filter(|&last| last >= from)?;
    let to = to.min(last);
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut area, mut square, mut span) = (0.0, 0.0, 0.0);
    for (i, (&t, &v)) in trace.t.iter().zip(&trace.v).enumerate() {
        let next = trace.t.get(i + 1).copied().unwrap_or(to.max(t));
        let dt = next.min(to) - t.max(from);
        let inside = dt > 0.0 || (t >= from && t <= to);
        if !inside {
            continue;
        }
        lo = lo.min(v);
        hi = hi.max(v);
        let dt = dt.max(0.0);
        area += v * dt;
        square += v * v * dt;
        span += dt;
    }
    (lo <= hi).then(|| {
        let (mean, rms) = if span > 0.0 {
            (area / span, (square / span).sqrt())
        } else {
            (lo, lo.abs())
        };
        AnalogStats {
            min: lo,
            max: hi,
            mean,
            rms,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square() -> DigitalChannel {
        // Off, on 1..2, on 4..7, on from 9.
        let mut c = DigitalChannel::new("-K1", "Coils");
        for (t, on) in [(0.0, false), (1.0, true), (2.0, false), (4.0, true)] {
            c.set(t, if on { Level::High } else { Level::Low });
        }
        c.set(7.0, Level::Low);
        c.set(9.0, Level::High);
        c
    }

    #[test]
    fn counts_time_on_duty_period_and_pulses() {
        let s = stats(&square(), 0.0, 10.0);
        assert_eq!((s.rises, s.falls), (3, 2));
        assert!((s.on_time - 5.0).abs() < 1e-9);
        assert!((s.duty - 0.5).abs() < 1e-9);
        assert_eq!(s.period, Some(4.0));
        assert_eq!(s.frequency(), Some(0.25));
        assert_eq!(s.shortest_pulse, Some(1.0));
        assert_eq!(s.longest_pulse, Some(3.0));
        assert_eq!(s.last_pulse, Some(3.0));
    }

    #[test]
    fn a_range_cuts_the_time_on_and_the_first_level_is_no_change() {
        let s = stats(&square(), 5.0, 6.0);
        assert_eq!((s.rises, s.falls), (0, 0));
        assert!((s.on_time - 1.0).abs() < 1e-9);
        assert_eq!(s.period, None);
        let mut already_on = DigitalChannel::new("-S0", "Inputs");
        already_on.set(0.0, Level::High);
        assert_eq!(stats(&already_on, 0.0, 3.0).rises, 0);
    }

    #[test]
    fn delays_pair_each_start_with_the_next_answer() {
        let a = square();
        let mut b = DigitalChannel::new("-K2", "Coils");
        for (t, on) in [(0.0, false), (1.5, true), (3.0, false), (9.0, true)] {
            b.set(t, if on { Level::High } else { Level::Low });
        }
        // The rise of a at 4 s is never answered before a rises again.
        let got = delays(&a, Edge::Rise, &b, Edge::Rise, 0.0, 10.0);
        assert_eq!(got, [(1.0, 0.5), (9.0, 0.0)]);
        let spread = Spread::of(got.iter().map(|d| d.1)).expect("two");
        assert_eq!((spread.count, spread.min, spread.max), (2, 0.0, 0.5));
        assert!(Spread::of([]).is_none());
    }

    #[test]
    fn analog_mean_and_rms_are_weighted_by_time() {
        let mut t = Trace::new("-M1", "A");
        t.push(0.0, 0.0);
        t.push(1.0, 0.0);
        t.push_step(1.0, 4.0);
        // The latest sample is where the recording is.
        t.push(4.0, 4.0);
        let s = analog_stats(&t, 0.0, 4.0).expect("values");
        assert_eq!((s.min, s.max), (0.0, 4.0));
        assert!((s.mean - 3.0).abs() < 1e-9, "{}", s.mean);
        assert!((s.rms - 12f64.sqrt()).abs() < 1e-9, "{}", s.rms);
        assert_eq!(analog_stats(&Trace::new("x", "A"), 0.0, 1.0), None);
    }

    #[test]
    fn a_faulted_motor_is_not_on() {
        let mut c = DigitalChannel::new("M1", "Motors");
        c.set(0.0, Level::Low);
        c.set(1.0, Level::Alarm);
        c.set(3.0, Level::High);
        c.set(4.0, Level::Low);
        let s = stats(&c, 0.0, 5.0);
        assert_eq!((s.rises, s.falls, s.on_time), (1, 1, 1.0));
        // Running to humming is no "turns off", as for the trigger; the on pulse still ends.
        c.set(6.0, Level::High);
        c.set(8.0, Level::Alarm);
        let s = stats(&c, 5.0, 9.0);
        assert_eq!((s.falls, s.last_pulse), (0, Some(2.0)));
    }

    #[test]
    fn a_current_is_not_measured_past_its_last_sample() {
        let mut t = Trace::new("M1", "A");
        t.push(0.0, 4.0);
        t.push(6.0, 4.0);
        assert_eq!(analog_stats(&t, 8.0, 10.0), None);
        assert_eq!(analog_stats(&t, 4.0, 20.0).map(|s| s.mean), Some(4.0));
    }
}
