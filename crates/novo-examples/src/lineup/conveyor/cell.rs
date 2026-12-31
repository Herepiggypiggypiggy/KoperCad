//! Packaging cell planning: machines in a row (filler, capper, labeller, case packer, palletiser)
//! joined by belts that act as buffers. The model gives the line rate, the machine that limits it,
//! the efficiency of the row with and without buffers, and the buffer each belt needs to ride
//! through the stops of the machine after it.
//!
//! ```text
//! line rate      = min over machines of rate_i * availability_i   (items/min, no buffers: the row
//!                  runs at the pace of the slowest machine and stops with every machine)
//! no buffers     E = prod(a_i)                                   (every stop stops the row)
//! buffer after i = rate_i * MTTR_{i+1}                           (items to hold while i+1 is down)
//! buffer length  = items * pitch                                 (belt metres at the item pitch)
//! ```
//!
//! Rates, availabilities and repair times are planning values (estimate): they come from the data
//! sheets and the experience of the machines finally chosen.

/// One machine of the cell.
#[derive(Debug, Clone, PartialEq)]
pub struct Machine {
    pub name: String,
    /// Rated speed, items per minute.
    pub rate_per_min: f64,
    /// Share of the time the machine can run when it is not starved or blocked (0 to 1).
    pub availability: f64,
    /// Mean time to repair a stop, minutes.
    pub mttr_min: f64,
}

/// What the planner asks of the cell.
#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    /// Wanted output, items per minute.
    pub items_per_min: f64,
    /// Item pitch on the buffer belts, mm (item length plus gap).
    pub pitch_mm: f64,
}

/// One buffer between two machines.
#[derive(Debug, Clone, PartialEq)]
pub struct Buffer {
    pub after: usize,
    /// Items held while the next machine repairs a stop.
    pub items: f64,
    /// Belt length that holds them, m.
    pub length_m: f64,
}

/// The plan.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    /// Items per minute the row delivers with buffers that ride through every stop.
    pub rate_per_min: f64,
    /// Index of the machine that limits the rate.
    pub limiting: usize,
    /// Efficiency of the row when no buffer exists (product of availabilities).
    pub efficiency_unbuffered: f64,
    /// Rate of the row without buffers, items per minute.
    pub rate_unbuffered: f64,
    pub buffers: Vec<Buffer>,
    /// Machines that cannot reach the target even running all the time, by index.
    pub too_slow: Vec<usize>,
    pub notes: Vec<String>,
}

/// The name a machine is shown under: its own name, or "Machine N" (its place in the row, from 1)
/// when the name was left empty. A name that would clash gets " (row N)" so a line says which
/// machine it means.
pub fn shown_name(machines: &[Machine], k: usize) -> String {
    let base = |i: usize| {
        let name = machines[i].name.trim();
        if name.is_empty() {
            format!("Machine {}", i + 1)
        } else {
            name.to_owned()
        }
    };
    let mine = base(k);
    if (0..machines.len()).filter(|i| base(*i) == mine).count() > 1 {
        format!("{mine} (row {})", k + 1)
    } else {
        mine
    }
}

/// Plan the cell. Machines are in flow order.
pub fn plan(machines: &[Machine], target: &Target) -> Result<Plan, String> {
    if machines.is_empty() {
        return Err("the cell has no machines".into());
    }
    for (k, m) in machines.iter().enumerate() {
        if !(m.rate_per_min > 0.0 && (0.0..=1.0).contains(&m.availability) && m.availability > 0.0)
        {
            return Err(format!(
                "{} needs a speed above 0 and an availability above 0 and up to 1",
                shown_name(machines, k)
            ));
        }
        if m.mttr_min < 0.0 {
            return Err(format!(
                "{} has a negative repair time",
                shown_name(machines, k)
            ));
        }
    }
    if !(target.items_per_min > 0.0 && target.pitch_mm > 0.0) {
        return Err("the target rate and the pitch must be above 0".into());
    }
    let effective: Vec<f64> = machines
        .iter()
        .map(|m| m.rate_per_min * m.availability)
        .collect();
    let (limiting, rate) =
        effective
            .iter()
            .copied()
            .enumerate()
            .fold(
                (0, f64::INFINITY),
                |(bi, br), (i, r)| {
                    if r < br { (i, r) } else { (bi, br) }
                },
            );
    let efficiency_unbuffered: f64 = machines.iter().map(|m| m.availability).product();
    let slowest_rated = machines
        .iter()
        .map(|m| m.rate_per_min)
        .fold(f64::INFINITY, f64::min);
    let rate_unbuffered = slowest_rated * efficiency_unbuffered;
    let buffers = machines
        .windows(2)
        .enumerate()
        .map(|(i, w)| {
            let items = w[0].rate_per_min.min(target.items_per_min) * w[1].mttr_min;
            Buffer {
                after: i,
                items,
                length_m: items * target.pitch_mm / 1000.0,
            }
        })
        .collect();
    let too_slow: Vec<usize> = machines
        .iter()
        .enumerate()
        .filter(|(_, m)| m.rate_per_min < target.items_per_min)
        .map(|(i, _)| i)
        .collect();
    let mut notes = Vec::new();
    if rate < target.items_per_min {
        notes.push(format!(
            "{} limits the row to {:.1} items per minute, below the {:.1} wanted: a faster machine or a second one in parallel is needed",
            shown_name(machines, limiting), rate, target.items_per_min
        ));
    }
    if rate_unbuffered < target.items_per_min && rate >= target.items_per_min {
        notes.push(format!(
            "without buffers the row delivers only {rate_unbuffered:.1} items per minute: the buffer belts are what reach {:.1}",
            target.items_per_min
        ));
    }
    Ok(Plan {
        rate_per_min: rate,
        limiting,
        efficiency_unbuffered,
        rate_unbuffered,
        buffers,
        too_slow,
        notes,
    })
}

/// The plan as plain text.
pub fn report(machines: &[Machine], target: &Target) -> Result<String, String> {
    let p = plan(machines, target)?;
    let mut out = String::from("Packaging cell plan\n\n");
    out.push_str(&format!(
        "Target {:.1} items per minute. The row delivers {:.1}, limited by {}.\n",
        target.items_per_min,
        p.rate_per_min,
        shown_name(machines, p.limiting)
    ));
    out.push_str(&format!(
        "Without buffer belts every stop stops the row: efficiency {:.1} %, {:.1} items per minute.\n\nMachines\n",
        p.efficiency_unbuffered * 100.0,
        p.rate_unbuffered
    ));
    for (k, m) in machines.iter().enumerate() {
        out.push_str(&format!(
            "  {}: {:.0} per minute, available {:.0} %, repair {:.1} min\n",
            shown_name(machines, k),
            m.rate_per_min,
            m.availability * 100.0,
            m.mttr_min
        ));
    }
    out.push_str("\nBuffer belts\n");
    if p.buffers.is_empty() {
        out.push_str("  none (one machine)\n");
    }
    for b in &p.buffers {
        out.push_str(&format!(
            "  after {}: {:.0} items, {:.1} m of belt at {:.0} mm pitch, rides through a stop of {}\n",
            shown_name(machines, b.after),
            b.items,
            b.length_m,
            target.pitch_mm,
            shown_name(machines, b.after + 1)
        ));
    }
    out.push_str("\nFindings\n");
    if p.notes.is_empty() {
        out.push_str("  none\n");
    }
    for n in &p.notes {
        out.push_str(&format!("  - {n}\n"));
    }
    out.push_str(
        "\nRates, availabilities and repair times are planning values (estimate); use the figures of the machines you choose.\n",
    );
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(name: &str, rate: f64, a: f64, mttr: f64) -> Machine {
        Machine {
            name: name.into(),
            rate_per_min: rate,
            availability: a,
            mttr_min: mttr,
        }
    }

    fn cell() -> Vec<Machine> {
        vec![
            m("Filler", 120.0, 0.95, 3.0),
            m("Capper", 150.0, 0.97, 2.0),
            m("Labeller", 130.0, 0.96, 4.0),
        ]
    }

    fn target() -> Target {
        Target {
            items_per_min: 100.0,
            pitch_mm: 100.0,
        }
    }

    #[test]
    fn a_machine_without_a_name_is_shown_as_its_place_in_the_row_and_clashes_say_which() {
        let mut c = cell();
        c[0].name = String::new();
        let text = report(&c, &target()).unwrap();
        assert!(text.contains("  Machine 1: "), "{text}");
        assert!(!text.contains("  : "), "{text}");
        let mut d = cell();
        d[0].name = "Machine 2".into();
        d[1].name = String::new();
        assert_eq!(shown_name(&d, 0), "Machine 2 (row 1)");
        assert_eq!(shown_name(&d, 1), "Machine 2 (row 2)");
    }

    #[test]
    fn the_slowest_effective_machine_limits_the_row() {
        let p = plan(&cell(), &target()).unwrap();
        // 120 * 0.95 = 114; 150 * 0.97 = 145.5; 130 * 0.96 = 124.8
        assert_eq!(p.limiting, 0);
        assert!((p.rate_per_min - 114.0).abs() < 1e-9);
    }

    #[test]
    fn without_buffers_every_stop_stops_the_row() {
        let p = plan(&cell(), &target()).unwrap();
        let e = 0.95 * 0.97 * 0.96;
        assert!((p.efficiency_unbuffered - e).abs() < 1e-9);
        assert!((p.rate_unbuffered - 120.0 * e).abs() < 1e-9);
    }

    #[test]
    fn a_buffer_holds_what_the_machine_before_it_makes_while_the_next_is_down() {
        let p = plan(&cell(), &target()).unwrap();
        // after the filler: min(120, 100) * 2 min = 200 items, 20 m at 100 mm
        assert!((p.buffers[0].items - 200.0).abs() < 1e-9);
        assert!((p.buffers[0].length_m - 20.0).abs() < 1e-9);
        // after the capper: 100 * 4 = 400 items
        assert!((p.buffers[1].items - 400.0).abs() < 1e-9);
    }

    #[test]
    fn a_target_above_the_limit_is_said_in_words() {
        let p = plan(
            &cell(),
            &Target {
                items_per_min: 130.0,
                pitch_mm: 100.0,
            },
        )
        .unwrap();
        assert!(
            p.notes[0].contains("Filler limits the row"),
            "{:?}",
            p.notes
        );
        assert_eq!(p.too_slow, vec![0]);
    }

    #[test]
    fn buffers_are_what_reach_the_target_when_unbuffered_falls_short() {
        // unbuffered 120 * 0.8858 = 106.3, buffered 114: a target of 110 needs the buffers
        let p = plan(
            &cell(),
            &Target {
                items_per_min: 110.0,
                pitch_mm: 100.0,
            },
        )
        .unwrap();
        assert!(
            p.notes.iter().any(|n| n.contains("buffer belts")),
            "{:?}",
            p.notes
        );
    }

    #[test]
    fn a_single_machine_has_no_buffers() {
        let p = plan(&[m("Filler", 120.0, 0.95, 3.0)], &target()).unwrap();
        assert!(p.buffers.is_empty());
        assert!((p.efficiency_unbuffered - 0.95).abs() < 1e-9);
    }

    #[test]
    fn nonsense_is_refused() {
        assert!(plan(&[], &target()).is_err());
        assert!(plan(&[m("X", 0.0, 0.9, 1.0)], &target()).is_err());
        assert!(plan(&[m("X", 10.0, 1.2, 1.0)], &target()).is_err());
        assert!(plan(&[m("X", 10.0, 0.9, -1.0)], &target()).is_err());
        assert!(
            plan(
                &cell(),
                &Target {
                    items_per_min: 0.0,
                    pitch_mm: 100.0
                }
            )
            .is_err()
        );
    }

    #[test]
    fn the_report_names_the_limit_the_buffers_and_the_estimate() {
        let r = report(&cell(), &target()).unwrap();
        assert!(r.contains("limited by Filler"), "{r}");
        assert!(r.contains("after Filler: 200 items, 20.0 m"), "{r}");
        assert!(r.contains("estimate"));
    }
}
