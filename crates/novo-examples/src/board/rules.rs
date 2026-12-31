//! The planning rules of the board generator: classes of circuit, ratings, cable table, phase and
//! RCD group assignment. Every number is either read (and says where) or a planning value.

use super::{
    BoardError, BoardInput, Circuit, CircuitRow, DIVERSITY, Earthing, GROUP_MAX, Group, Phases,
    Rcd, RcdPolicy,
};

/// Standard ratings of modular breakers in A (a planning list; the device standard is not held).
pub const STANDARD_RATINGS_A: &[f64] = &[6.0, 10.0, 13.0, 16.0, 20.0, 25.0, 32.0, 40.0, 50.0, 63.0];

/// Main switch (switch-disconnector) sizes in A: the next size at or above the main fuse.
pub const MAIN_SWITCH_SIZES_A: &[f64] = &[
    10.0, 13.0, 16.0, 20.0, 25.0, 32.0, 40.0, 50.0, 63.0, 80.0, 100.0, 125.0,
];

/// Main fuse sizes in A that the add-a-circuit form accepts under "Raise the main fuse to": the
/// standard ratings from 10 A, the 35 A the board wizard starts at, and the three sizes above 63 A
/// up to the 125 A the planner accepts.
pub const MAIN_FUSE_SIZES_A: &[f64] = &[
    10.0, 13.0, 16.0, 20.0, 25.0, 32.0, 35.0, 40.0, 50.0, 63.0, 80.0, 100.0, 125.0,
];

/// The sections a final circuit may get, in mm2.
pub const CABLE_SECTIONS: &[f64] = &[1.5, 2.5, 4.0, 6.0, 10.0, 16.0];

/// What a PVC copper cable of `mm2` carries in A: reference method B2 (cable in conduit in a wall,
/// the careful default), 30 degrees C, no grouping, from the program's own table set
/// (`novo_checks::calc::cable`). Its cells are planning values until a licensed copy is loaded.
pub fn cable_current(mm2: f64, three_loaded: bool) -> f64 {
    use novo_checks::calc::Insulation;
    use novo_checks::calc::cable::{Loaded, Method, ampacity};
    ampacity(
        mm2,
        Insulation::Pvc,
        Method::B2,
        if three_loaded {
            Loaded::Three
        } else {
            Loaded::Two
        },
    )
    .unwrap_or(0.0)
}

/// The sections of the wires inside a cabinet, in mm2, smallest first. What each carries comes
/// from `novo_checks::ampacity` (IEC 60204-1 Table 6, method B2, 40 degrees C, up to 35 mm2; the
/// rows for 50 and 70 mm2 are calculated by us and said so there), so the board, the undersized-wire
/// check and the lineup use one table.
const INTERNAL_SECTIONS: &[f64] = &[1.5, 2.5, 4.0, 6.0, 10.0, 16.0, 25.0, 35.0, 50.0, 70.0];

/// The smallest wire inside the board that carries `rated_a`, or `None` when no row of the table
/// is large enough: the board is then refused, never drawn with the largest wire.
pub fn internal_mm2(rated_a: f64) -> Option<f64> {
    INTERNAL_SECTIONS
        .iter()
        .copied()
        .find(|mm2| novo_checks::ampacity(*mm2).is_some_and(|a| a + 1e-9 >= rated_a))
}

/// Resistivity of copper at working temperature in ohm mm2 per m (planning value).
const RHO: f64 = 0.0225;
/// Voltage drop planned for one final circuit in percent. The whole installation may drop 5 %
/// (NEN 1010 525, read); the share the final circuit gets is a planning choice.
const FINAL_DROP_PERCENT: f64 = 3.0;

/// A kind of circuit and what it needs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Class {
    pub key: &'static str,
    pub label: &'static str,
    /// Smallest device rating in A the kind gets (a practice value).
    pub min_in_a: f64,
    pub curve: &'static str,
    /// Smallest conductor in mm2 (1.5 for lighting and fixed power, NEN 1010 524, read).
    pub min_mm2: f64,
    /// A 30 mA device is required: general sockets (411.3.3), lighting of a dwelling (411.3.4), a
    /// vehicle charger (722). Fixed appliances get one by practice, not by a clause read.
    pub rcd: Rcd30,
    /// Gets its own RCBO under the group and mixed policies.
    pub own_in_group: bool,
    pub own_in_mixed: bool,
    /// Type letter of the residual current device (estimate: device standards not held).
    pub rcd_type: &'static str,
    /// May be drawn on three phases when it is above 7.4 kW.
    pub three_phase_over_kw: Option<f64>,
    /// A source (inverter feed-in, battery): its current is not demand, and the circuit is
    /// planned for the inverter's AC power.
    pub generation: bool,
}

/// Why a residual current device is needed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rcd30 {
    /// General sockets up to 32 A (411.3.3).
    Sockets,
    /// Lighting in a dwelling (411.3.4); not required elsewhere.
    LightingDwelling,
    /// Vehicle charger (722).
    Charger,
    /// By practice, no clause read.
    Practice,
    /// Not planned.
    No,
}

const CLASSES: &[Class] = &[
    Class {
        key: "lighting",
        label: "Lighting",
        min_in_a: 10.0,
        curve: "B",
        min_mm2: 1.5,
        rcd: Rcd30::LightingDwelling,
        own_in_group: false,
        own_in_mixed: false,
        rcd_type: "A",
        three_phase_over_kw: None,
        generation: false,
    },
    Class {
        key: "sockets",
        label: "Sockets",
        min_in_a: 16.0,
        curve: "B",
        min_mm2: 2.5,
        rcd: Rcd30::Sockets,
        own_in_group: false,
        own_in_mixed: false,
        rcd_type: "A",
        three_phase_over_kw: None,
        generation: false,
    },
    Class {
        key: "outdoor",
        label: "Outdoor sockets",
        min_in_a: 16.0,
        curve: "B",
        min_mm2: 2.5,
        rcd: Rcd30::Sockets,
        own_in_group: false,
        own_in_mixed: false,
        rcd_type: "A",
        three_phase_over_kw: None,
        generation: false,
    },
    Class {
        key: "kitchen",
        label: "Kitchen sockets",
        min_in_a: 16.0,
        curve: "B",
        min_mm2: 2.5,
        rcd: Rcd30::Sockets,
        own_in_group: false,
        own_in_mixed: true,
        rcd_type: "A",
        three_phase_over_kw: None,
        generation: false,
    },
    Class {
        key: "appliance",
        label: "Fixed appliance",
        min_in_a: 16.0,
        curve: "B",
        min_mm2: 2.5,
        rcd: Rcd30::Practice,
        own_in_group: false,
        own_in_mixed: true,
        rcd_type: "A",
        three_phase_over_kw: None,
        generation: false,
    },
    Class {
        key: "cooking",
        label: "Oven or hob",
        min_in_a: 16.0,
        curve: "B",
        min_mm2: 2.5,
        rcd: Rcd30::Practice,
        own_in_group: false,
        own_in_mixed: true,
        rcd_type: "A",
        three_phase_over_kw: Some(7.4),
        generation: false,
    },
    Class {
        key: "induction",
        label: "Induction hob",
        min_in_a: 16.0,
        curve: "B",
        min_mm2: 2.5,
        rcd: Rcd30::Practice,
        own_in_group: true,
        own_in_mixed: true,
        rcd_type: "A",
        three_phase_over_kw: Some(7.4),
        generation: false,
    },
    Class {
        key: "heatpump",
        label: "Heat pump",
        min_in_a: 16.0,
        curve: "C",
        min_mm2: 2.5,
        rcd: Rcd30::Practice,
        own_in_group: true,
        own_in_mixed: true,
        rcd_type: "F",
        three_phase_over_kw: Some(7.4),
        generation: false,
    },
    Class {
        key: "charger",
        label: "Vehicle charger",
        min_in_a: 16.0,
        curve: "C",
        min_mm2: 2.5,
        rcd: Rcd30::Charger,
        own_in_group: true,
        own_in_mixed: true,
        rcd_type: "B",
        three_phase_over_kw: Some(7.4),
        generation: false,
    },
    Class {
        key: "pv",
        label: "Solar inverter (feed-in)",
        min_in_a: 10.0,
        curve: "B",
        min_mm2: 2.5,
        rcd: Rcd30::No,
        own_in_group: false,
        own_in_mixed: false,
        rcd_type: "A",
        three_phase_over_kw: Some(4.6),
        generation: true,
    },
    Class {
        key: "battery",
        label: "Battery inverter",
        min_in_a: 10.0,
        curve: "B",
        min_mm2: 2.5,
        rcd: Rcd30::No,
        own_in_group: false,
        own_in_mixed: false,
        rcd_type: "A",
        three_phase_over_kw: Some(4.6),
        generation: true,
    },
    Class {
        key: "other",
        label: "Other load",
        min_in_a: 10.0,
        curve: "B",
        min_mm2: 1.5,
        rcd: Rcd30::No,
        own_in_group: false,
        own_in_mixed: false,
        rcd_type: "A",
        three_phase_over_kw: Some(7.4),
        generation: false,
    },
];

/// The kinds a row may have.
pub fn kinds() -> Vec<&'static str> {
    CLASSES.iter().map(|c| c.key).collect()
}

pub fn class_of(key: &str) -> Option<Class> {
    CLASSES.iter().find(|c| c.key == key.trim()).copied()
}

/// The smallest standard rating that is at least `a`.
pub fn standard_rating(a: f64) -> Option<f64> {
    STANDARD_RATINGS_A.iter().copied().find(|&r| r >= a - 1e-9)
}

fn capacity(mm2: f64, three_loaded: bool) -> f64 {
    cable_current(mm2, three_loaded)
}

/// Voltage drop in percent of nominal at current `ib` over `length` m of `mm2` copper.
pub fn drop_percent(three_phase: bool, ib: f64, length: f64, mm2: f64) -> f64 {
    if three_phase {
        (3f64.sqrt() * RHO * length * ib / mm2) / 400.0 * 100.0
    } else {
        (2.0 * RHO * length * ib / mm2) / 230.0 * 100.0
    }
}

/// Decides one circuit from its row.
pub fn circuit(
    class: Class,
    name: &str,
    r: &CircuitRow,
    input: &BoardInput,
    notes: &mut Vec<String>,
) -> Result<Circuit, BoardError> {
    let three_phase = input.phases == Phases::Three
        && class
            .three_phase_over_kw
            .is_some_and(|kw| r.power_w > kw * 1000.0);
    let ib = if three_phase {
        r.power_w / (3f64.sqrt() * 400.0)
    } else {
        r.power_w / 230.0
    };
    let Some(mut in_a) = standard_rating(ib.max(class.min_in_a)) else {
        return Err(BoardError(format!(
            "{name}: a design current of {ib:.0} A is above the breakers this generator plans (63 A); split the load"
        )));
    };
    // The cable: smallest that carries In (IB <= In <= IZ, NEN 1010 433.1, read), at least the
    // class minimum, and with a voltage drop inside the circuit's share.
    let mut found = None;
    for &mm2 in CABLE_SECTIONS {
        if mm2 < class.min_mm2 {
            continue;
        }
        if capacity(mm2, three_phase) < in_a {
            continue;
        }
        // The program's wire check reads one table for every wire of a net, terminals and cable
        // cores included, so the cable is not thinner than the wire inside the board.
        if mm2 + 1e-9 < internal_mm2(in_a).unwrap_or(f64::INFINITY) {
            continue;
        }
        if drop_percent(three_phase, ib, r.length_m, mm2) > FINAL_DROP_PERCENT {
            continue;
        }
        found = Some(mm2);
        break;
    }
    let Some(mm2) = found else {
        // Longer or heavier than 16 mm2 allows: say so instead of drawing a wrong cable.
        return Err(BoardError(format!(
            "{name}: no cable up to 16 mm2 carries {in_a:.0} A over {:.0} m within {FINAL_DROP_PERCENT} % voltage drop; shorten the run, lower the load or use a sub-board",
            r.length_m
        )));
    };
    // A thicker cable than the device needs is common (drop); keep the device at the load.
    let drop = drop_percent(three_phase, ib, r.length_m, mm2);
    if in_a > capacity(mm2, three_phase) {
        in_a = standard_rating(capacity(mm2, three_phase)).unwrap_or(in_a);
    }
    let needs_rcd = match class.rcd {
        Rcd30::Sockets | Rcd30::Charger | Rcd30::Practice => true,
        Rcd30::LightingDwelling => input.dwelling,
        Rcd30::No => false,
    } // A TT supply disconnects an earth fault through the electrode only with a residual
    // current device, so every circuit has one (NEN 1010 411.5, summary held): PW-B-239.
    || input.earthing == Earthing::Tt;
    if class.generation {
        notes.push(format!(
            "{name}: planned for the inverter's AC power of {:.1} kW. The residual current device type and the feed-in conditions depend on the inverter's data sheet and on the network operator's rules, which the program does not hold: choose them there (estimate).",
            r.power_w / 1000.0
        ));
    } else if class.key == "heatpump" || class.key == "induction" {
        notes.push(format!(
            "{name}: planned for its rated power. The residual current device type (smooth direct current in the leakage of a drive or inverter) and the breaker curve for the starting current come from the maker's data sheet, which the program does not hold: check them there (estimate)."
        ));
    } else if class.rcd == Rcd30::No {
        notes.push(format!(
            "{name}: no residual current device planned for a load of kind {}; add one if it has sockets or is reachable.",
            class.key
        ));
    }
    Ok(Circuit {
        n: 0,
        name: name.to_owned(),
        kind: class.key.to_owned(),
        phase: 0,
        three_phase,
        power_w: r.power_w,
        ib_a: ib,
        in_a,
        curve: class.curve,
        mm2,
        length_m: r.length_m,
        drop_percent: drop,
        needs_rcd,
        own_rcd: None,
        group: None,
    })
}

/// Spreads single-phase circuits over the phases, heaviest first onto the lightest phase.
pub fn assign_phases(circuits: &mut [Circuit], phases: Phases) {
    if phases == Phases::One {
        for c in circuits.iter_mut() {
            c.phase = 1;
        }
        return;
    }
    let mut load = [0.0f64; 3];
    for c in circuits.iter().filter(|c| c.three_phase) {
        for l in load.iter_mut() {
            *l += c.ib_a;
        }
    }
    let mut order: Vec<usize> = (0..circuits.len())
        .filter(|&i| !circuits[i].three_phase)
        .collect();
    order.sort_by(|&a, &b| {
        circuits[b]
            .ib_a
            .partial_cmp(&circuits[a].ib_a)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.cmp(&b))
    });
    for i in order {
        let p = (0..3)
            .min_by(|&a, &b| {
                load[a]
                    .partial_cmp(&load[b])
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then(a.cmp(&b))
            })
            .unwrap_or(0);
        load[p] += circuits[i].ib_a;
        circuits[i].phase = p + 1;
    }
}

/// Design current per phase.
pub fn phase_currents(circuits: &[Circuit], phases: Phases) -> Vec<f64> {
    let mut out = vec![0.0; phases.count()];
    for c in circuits.iter().filter(|c| !is_generation(c)) {
        if c.three_phase {
            for o in out.iter_mut() {
                *o += c.ib_a;
            }
        } else {
            out[c.phase - 1] += c.ib_a;
        }
    }
    out
}

/// Estimated demand of the busiest phase in A.
pub fn demand_a(circuits: &[Circuit], phases: Phases) -> f64 {
    phase_currents(circuits, phases)
        .into_iter()
        .fold(0.0, f64::max)
        * DIVERSITY
}

pub fn own_device(class: Class) -> Rcd {
    Rcd {
        kind: class.rcd_type,
        ma: 30.0,
        selective: false,
    }
}

/// Decides which circuits share a group RCD and which carry their own. Returns the groups.
pub fn assign_groups(
    circuits: &mut [Circuit],
    input: &BoardInput,
    notes: &mut Vec<String>,
) -> Result<Vec<Group>, BoardError> {
    let mut grouped: Vec<usize> = Vec::new();
    for (i, c) in circuits.iter_mut().enumerate() {
        if !c.needs_rcd {
            continue;
        }
        let class = class_of(&c.kind).unwrap_or(CLASSES[CLASSES.len() - 1]);
        let own = match input.rcd_policy {
            RcdPolicy::Rcbo => true,
            RcdPolicy::Group => class.own_in_group,
            RcdPolicy::Mixed => class.own_in_mixed,
        };
        if own {
            c.own_rcd = Some(own_device(class));
        } else {
            grouped.push(i);
        }
    }
    let mut groups: Vec<Group> = Vec::new();
    if !grouped.is_empty() {
        // At least two groups when lighting and sockets are both present, so one earth fault does
        // not switch off every light, and at most GROUP_MAX circuits per group.
        let lighting = grouped
            .iter()
            .filter(|&&i| circuits[i].kind == "lighting")
            .count();
        let mixed = lighting > 0 && lighting < grouped.len();
        let mut count = grouped.len().div_ceil(GROUP_MAX);
        if mixed || grouped.len() >= 4 {
            count = count.max(2);
        }
        count = count.min(grouped.len());
        // Lighting first, then the rest, dealt round the groups so each gets a share of both.
        let mut order = grouped.clone();
        order.sort_by_key(|&i| (circuits[i].kind != "lighting", i));
        for g in 0..count {
            groups.push(Group {
                n: g + 1,
                rcd: Rcd {
                    kind: "A",
                    ma: 30.0,
                    selective: false,
                },
                in_a: 25.0,
                sum_ib_a: 0.0,
                circuits: Vec::new(),
            });
        }
        for (k, &i) in order.iter().enumerate() {
            let g = k % count;
            groups[g].circuits.push(i);
            groups[g].sum_ib_a += circuits[i].ib_a;
            circuits[i].group = Some(g);
        }
        for g in groups.iter_mut() {
            g.circuits.sort_unstable();
            // The device carries the current of the busiest phase of its circuits, and never
            // more than the main fuse lets through. When no device is large enough the board is
            // refused, never drawn with a smaller one.
            let mut per_phase = [0.0_f64; 3];
            for &i in &g.circuits {
                let c = &circuits[i];
                if c.three_phase {
                    per_phase.iter_mut().for_each(|p| *p += c.ib_a);
                } else {
                    per_phase[c.phase.clamp(1, 3) - 1] += c.ib_a;
                }
            }
            let busiest = per_phase.iter().cloned().fold(0.0, f64::max);
            let needed = busiest.min(input.main_a);
            g.in_a = [25.0, 40.0, 63.0]
                .into_iter()
                .find(|&r| r >= needed)
                .ok_or_else(|| {
                    BoardError(format!(
                        "Group {} carries {busiest:.0} A of design current on its busiest phase, more than the largest (63 A) residual current device; use more RCBOs or a sub-board.",
                        g.n
                    ))
                })?;
        }
    }
    if input.earthing == Earthing::Tt && !groups.is_empty() {
        notes.push("Group devices are 30 mA; the selective 100 mA device ahead of them keeps one fault from switching the whole board off.".into());
    }
    Ok(groups)
}

/// A circuit that feeds in (inverter, battery): its current is not demand.
pub fn is_generation(c: &Circuit) -> bool {
    class_of(&c.kind).is_some_and(|k| k.generation)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The fuse sizes the add form takes under "Raise the main fuse to".
    #[test]
    fn the_main_switch_sizes_are_the_switch_series_without_35_a() {
        assert_eq!(
            MAIN_SWITCH_SIZES_A,
            [
                10.0, 13.0, 16.0, 20.0, 25.0, 32.0, 40.0, 50.0, 63.0, 80.0, 100.0, 125.0
            ]
        );
    }

    #[test]
    fn the_main_fuse_sizes_are_the_standard_ratings_from_10_a_35_a_and_the_three_above() {
        assert_eq!(
            MAIN_FUSE_SIZES_A,
            [
                10.0, 13.0, 16.0, 20.0, 25.0, 32.0, 35.0, 40.0, 50.0, 63.0, 80.0, 100.0, 125.0
            ]
        );
    }
}
