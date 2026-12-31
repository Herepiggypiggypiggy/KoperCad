//! The supply and burden summary of an instrument list: what every loop asks of the 24 V, how much
//! voltage it has left, and the lowest supply it would still work on.

use super::instruments::{ROWS, verdict};
use super::{InstrumentList, Level, Signal, TextPage, Wiring};
use crate::lineup::LineupError;

/// One loop's line of the summary.
#[derive(Debug, Clone, PartialEq)]
pub struct LoopSupply {
    pub tag: String,
    /// Loop resistance the source drives, in ohm; `None` for a temperature sensor.
    pub burden_ohm: Option<f64>,
    /// Voltage left at the device at full current.
    pub device_v: Option<f64>,
    /// Voltage above the device's minimum.
    pub margin_v: Option<f64>,
    /// Lowest nominal supply on which the margin is zero, when the loop runs from the 24 V.
    pub needed_supply_v: Option<f64>,
    /// Current this loop draws from the 24 V, in mA.
    pub draw_ma: f64,
    pub level: Level,
}

/// The branch breaker the cabinet gets, in ampere.
pub const BRANCH_A: f64 = 2.0;

impl InstrumentList {
    /// The summary line of every instrument.
    pub fn supply_table(&self) -> Result<Vec<LoopSupply>, LineupError> {
        let results = self.check()?;
        Ok(self
            .instruments
            .iter()
            .zip(results)
            .map(|(i, r)| {
                let setup = self.setup_for(i);
                let passive = matches!(i.spec.signal, Signal::Rtd(_) | Signal::Thermocouple(_));
                let margin = r.device_v.map(|u| u - setup.tx_min_v);
                // An isolator feeds its own loop, so the 24 V level does not move it.
                let from_supply = !(i.spec.isolated && i.spec.wiring == Wiring::Two) && !passive;
                let needed = margin
                    .filter(|_| from_supply)
                    .map(|m| setup.supply_v - m / (1.0 - setup.tolerance_pct / 100.0));
                let draw_ma = if passive || (i.spec.isolated && i.spec.wiring == Wiring::Two) {
                    0.0
                } else if i.spec.wiring == Wiring::Two {
                    setup.loop_max_ma
                } else if i.spec.signal == Signal::Current {
                    setup.tx_supply_ma + setup.loop_max_ma
                } else {
                    setup.tx_supply_ma
                };
                LoopSupply {
                    tag: i.tag.clone(),
                    burden_ohm: (!passive).then_some(r.burden_ohm),
                    device_v: r.device_v,
                    margin_v: margin,
                    needed_supply_v: needed,
                    draw_ma,
                    level: r.worst(),
                }
            })
            .collect())
    }

    /// Total current from the 24 V, in ampere, without the isolators' own consumption.
    pub fn supply_current_a(&self) -> Result<f64, LineupError> {
        Ok(self.supply_table()?.iter().map(|s| s.draw_ma).sum::<f64>() / 1000.0)
    }

    pub(super) fn supply_page_count(&self) -> usize {
        self.instruments.len().div_ceil(ROWS)
    }

    fn total_line(&self, table: &[LoopSupply]) -> String {
        let a = table.iter().map(|s| s.draw_ma).sum::<f64>() / 1000.0;
        let isolators = self.instruments.iter().filter(|i| i.spec.isolated).count();
        let mut line = format!(
            "Loops draw {a:.3} A from the 24 V branch ({BRANCH_A} A breaker, planning: stay under {:.1} A): {}",
            0.8 * BRANCH_A,
            if a <= 0.8 * BRANCH_A { "OK" } else { "NOT OK" }
        );
        if isolators > 0 {
            line.push_str(&format!(
                ". The isolators' own consumption ({isolators}) is not included"
            ));
        }
        line
    }

    pub(super) fn supply_pages(&self) -> Result<Vec<TextPage>, LineupError> {
        const COLUMNS: [(f64, &str); 7] = [
            (20.0, "Tag"),
            (50.0, "Loop ohm"),
            (90.0, "V at device"),
            (130.0, "Margin V"),
            (170.0, "Lowest supply V"),
            (220.0, "Draw mA"),
            (260.0, "Check"),
        ];
        let table = self.supply_table()?;
        let pages = table.chunks(ROWS).count();
        let opt = |v: Option<f64>, d: usize| v.map_or("-".to_owned(), |v| format!("{v:.d$}"));
        Ok(table
            .chunks(ROWS)
            .enumerate()
            .map(|(p, chunk)| {
                let mut texts: Vec<(f64, f64, String)> = COLUMNS
                    .iter()
                    .map(|(x, h)| (*x, 24.0, (*h).to_owned()))
                    .collect();
                for (row, s) in chunk.iter().enumerate() {
                    let y = 34.0 + 7.0 * row as f64;
                    let cells = [
                        s.tag.clone(),
                        opt(s.burden_ohm, 1),
                        opt(s.device_v, 2),
                        opt(s.margin_v, 2),
                        opt(s.needed_supply_v, 1),
                        format!("{:.0}", s.draw_ma),
                        verdict(s.level).to_owned(),
                    ];
                    texts.extend(COLUMNS.iter().zip(cells).map(|((x, _), t)| (*x, y, t)));
                }
                if p + 1 == pages {
                    let y = 34.0 + 7.0 * chunk.len() as f64 + 7.0;
                    texts.push((20.0, y, self.total_line(&table)));
                }
                TextPage {
                    title: format!("Loop supply {}", p + 1),
                    texts,
                }
            })
            .collect())
    }

    /// The summary as report lines.
    pub(super) fn supply_report(&self) -> Result<String, LineupError> {
        let table = self.supply_table()?;
        Ok(format!("{}\n", self.total_line(&table)))
    }
}
