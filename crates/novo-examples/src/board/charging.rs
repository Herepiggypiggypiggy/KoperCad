//! Charging points for a drawn board with static load balancing: the points share what the main
//! fuse leaves after the other circuits, so the board never carries more than its supply.
//!
//! The balanced current is simple arithmetic against the main fuse and the planner's demand
//! estimate. The minimum charging current of a point (6 A) is the usual value of the charging
//! interface and stays an estimate here: the charging standards are not held. The installer sets
//! the balanced current as the limit of each charger.

use super::{BoardError, BoardInput, CircuitRow, Phases, plan};

/// Lowest current a point is taken to charge at, in A (estimate).
pub const MIN_CHARGING_A: f64 = 6.0;

/// What the points get.
#[derive(Debug, Clone, PartialEq)]
pub struct Charging {
    /// Current the main fuse leaves on the busiest phase, in A.
    pub headroom_a: f64,
    /// Rated current of one point in A.
    pub rated_a: f64,
    /// Current each point is limited to, in A (the setting of the charger).
    pub limit_a: f64,
    /// A point is three-phase.
    pub three_phase: bool,
    /// The circuit rows to add: one row of `points` identical circuits sized for the limit.
    pub rows: Vec<CircuitRow>,
    /// Plain-text notes for the user.
    pub notes: Vec<String>,
}

/// Plans `points` charging points of `kw` each on the board of `rows`. Refuses when the main fuse
/// leaves too little for every point to charge at the minimum current.
pub fn plan_charging(
    rows: &[CircuitRow],
    input: &BoardInput,
    points: usize,
    kw: f64,
    length_m: f64,
) -> Result<Charging, BoardError> {
    if points == 0 || points > 12 {
        return Err(BoardError("between 1 and 12 charging points".into()));
    }
    if !(1.4..=22.0).contains(&kw) {
        return Err(BoardError(
            "a charging point is between 1.4 kW and 22 kW".into(),
        ));
    }
    let base = plan(rows, input)?;
    let three_phase = input.phases == Phases::Three && kw > 7.4;
    let volt_w = if three_phase {
        3f64.sqrt() * 400.0
    } else {
        230.0
    };
    let rated_a = kw * 1000.0 / volt_w;
    let headroom_a = (input.main_a - base.demand_a).max(0.0);
    // Points on one phase: all of them on a single-phase board and for three-phase points, a
    // third of them (rounded up) on a three-phase board with single-phase points.
    let per_phase = if three_phase || input.phases == Phases::One {
        points
    } else {
        points.div_ceil(3)
    };
    let limit_a = (headroom_a / per_phase as f64).min(rated_a);
    if limit_a < MIN_CHARGING_A {
        return Err(BoardError(format!(
            "the main fuse of {:.0} A leaves {headroom_a:.1} A after the other circuits (estimated demand {:.0} A): {points} point(s) would get {limit_a:.1} A each, below the {MIN_CHARGING_A:.0} A a point needs to charge (estimate). Raise the supply, or plan fewer points",
            input.main_a, base.demand_a
        )));
    }
    let limit_a = (limit_a * 10.0).floor() / 10.0;
    let mut notes = vec![format!(
        "Static load balancing: the main fuse of {:.0} A leaves {headroom_a:.1} A after the other circuits; each of the {points} point(s) is limited to {limit_a:.1} A of its rated {rated_a:.1} A. Set that limit in the charger (planning value, estimate).",
        input.main_a
    )];
    if limit_a + 1e-9 < rated_a {
        notes.push(format!(
            "A point charges at about {:.1} kW instead of {kw:.1} kW. A smarter balance (dynamic, with a meter on the supply) can give more when the house is quiet; that is not planned here.",
            limit_a * volt_w / 1000.0
        ));
    }
    Ok(Charging {
        headroom_a,
        rated_a,
        limit_a,
        three_phase,
        rows: vec![CircuitRow {
            name: "Charging point".into(),
            kind: "charger".into(),
            power_w: (limit_a * volt_w).round(),
            count: points,
            length_m,
            spare: false,
        }],
        notes,
    })
}
