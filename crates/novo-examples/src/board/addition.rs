//! Adding circuits to a board that is already drawn, without drawing it again.
//!
//! The board was planned from its kept room list ([`super::kept`]); the old plan is therefore
//! known exactly, and the new circuits are planned on top of it: the old circuits, phases and
//! groups stay as they are. A new circuit goes on the least loaded phase, gets its own residual
//! current device (level 1) or joins a group residual current device that has room (level 2),
//! and the main switch and supply are checked against the new total.

use super::rules::{self, class_of};
use super::{BoardError, BoardInput, Circuit, CircuitRow, GROUP_MAX, Phases, Plan, RcdPolicy};

/// A group residual current device a new circuit could join, with the reason shown to the user.
#[derive(Debug, Clone, PartialEq)]
pub struct JoinOffer {
    /// Index into the added circuits.
    pub circuit: usize,
    /// Index into [`Plan::groups`].
    pub group: usize,
    pub reason: String,
}

/// The board with its added circuits.
#[derive(Debug, Clone)]
pub struct Addition {
    /// The old plan with the new circuits appended and their groups updated.
    pub plan: Plan,
    /// Index of the first new circuit in `plan.circuits`.
    pub first_new: usize,
    /// Groups a new circuit could join but did not (the user chose its own device).
    pub offers: Vec<JoinOffer>,
    /// What the user must know: refusals and warnings, plain text.
    pub notes: Vec<String>,
    /// The main switch and supply carry the new total.
    pub main_ok: bool,
}

/// The circuits the added rows make (a row with a count makes several), without placing them.
fn circuits_of(
    added: &[CircuitRow],
    input: &BoardInput,
    notes: &mut Vec<String>,
) -> Result<Vec<Circuit>, BoardError> {
    let mut out = Vec::new();
    for r in added {
        if r.name.trim().is_empty() {
            return Err(BoardError("an added row has no name".into()));
        }
        if r.spare {
            return Err(BoardError(
                "a reserved way cannot be added to a drawn board; add it to the room list and draw the board again".into(),
            ));
        }
        let Some(class) = class_of(&r.kind) else {
            return Err(BoardError(format!("unknown kind {}", r.kind)));
        };
        if r.count == 0 || !(r.power_w > 0.0 && r.power_w <= 50_000.0) {
            return Err(BoardError(format!(
                "{}: count at least 1 and a load above 0 W and at most 50000 W",
                r.name
            )));
        }
        if !(r.length_m > 0.0 && r.length_m <= 200.0) {
            return Err(BoardError(format!(
                "{}: the cable length must be above 0 m and at most 200 m",
                r.name
            )));
        }
        for k in 0..r.count {
            let name = if r.count == 1 {
                r.name.trim().to_owned()
            } else {
                format!("{} {}", r.name.trim(), k + 1)
            };
            out.push(rules::circuit(class, &name, r, input, notes)?);
        }
    }
    Ok(out)
}

/// Plans the board of `old_rows` and puts `added` on top of it. `join` lists, per new circuit,
/// the group it should join (`None`: its own device or none). `used_max` is the highest circuit
/// number the open project uses (breaker `F`, load `E`, cable `W`): a new circuit never reuses one
/// (a hand edit may have left gaps or added numbers).
pub fn plan_addition(
    old_rows: &[CircuitRow],
    input: &BoardInput,
    added: &[CircuitRow],
    join: &[Option<usize>],
    used_max: usize,
) -> Result<Addition, BoardError> {
    let mut plan = super::plan(old_rows, input)?;
    let first_new = plan.circuits.len();
    let mut notes = Vec::new();
    let mut fresh = circuits_of(added, input, &mut notes)?;
    if first_new + fresh.len() > super::MAX_CIRCUITS {
        return Err(BoardError(format!(
            "{} circuits are more than one board takes (most {})",
            first_new + fresh.len(),
            super::MAX_CIRCUITS
        )));
    }
    let mut offers = Vec::new();
    for (i, c) in fresh.iter_mut().enumerate() {
        c.n = first_new.max(used_max) + i + 1;
        // The least loaded phase takes a single-phase circuit.
        if input.phases == Phases::One {
            c.phase = 1;
        } else if c.three_phase {
            c.phase = 0;
        } else {
            let p = (0..3)
                .min_by(|&a, &b| {
                    plan.phase_a[a]
                        .partial_cmp(&plan.phase_a[b])
                        .unwrap_or(std::cmp::Ordering::Equal)
                        .then(a.cmp(&b))
                })
                .unwrap_or(0);
            c.phase = p + 1;
        }
        if c.three_phase {
            for l in plan.phase_a.iter_mut() {
                *l += c.ib_a;
            }
        } else {
            plan.phase_a[c.phase - 1] += c.ib_a;
        }
        if !c.needs_rcd {
            plan.circuits.push(c.clone());
            continue;
        }
        let Some(class) = class_of(&c.kind) else {
            plan.circuits.push(c.clone());
            continue;
        };
        let own_by_policy = match input.rcd_policy {
            RcdPolicy::Rcbo => true,
            RcdPolicy::Group => class.own_in_group,
            RcdPolicy::Mixed => class.own_in_mixed,
        };
        let idx = plan.circuits.len();
        let wanted = join.get(i).copied().flatten();
        // Groups with room: the design currents still under the device rating and fewer than
        // the most circuits behind one device. Only where the policy does not demand its own.
        let room: Vec<usize> = if own_by_policy || c.three_phase && input.phases == Phases::One {
            Vec::new()
        } else {
            plan.groups
                .iter()
                .enumerate()
                .filter(|(_, g)| {
                    g.sum_ib_a + c.ib_a <= g.in_a + 1e-9 && g.circuits.len() < GROUP_MAX
                })
                .map(|(gi, _)| gi)
                .collect()
        };
        match wanted {
            Some(g) if room.contains(&g) => {
                c.group = Some(g);
                plan.groups[g].circuits.push(idx);
                plan.groups[g].sum_ib_a += c.ib_a;
            }
            Some(g) => {
                return Err(BoardError(format!(
                    "{}: group {} has no room for it (rating, or {} circuits already)",
                    c.name,
                    g + 1,
                    GROUP_MAX
                )));
            }
            None => {
                c.own_rcd = Some(rules::own_device(class));
                for &g in &room {
                    let gr = &plan.groups[g];
                    offers.push(JoinOffer {
                        circuit: i,
                        group: g,
                        reason: format!(
                            "group {} has {:.1} A of {:.0} A used and {} of {} circuits; it takes {} ({:.1} A) without a new device",
                            gr.n,
                            gr.sum_ib_a,
                            gr.in_a,
                            gr.circuits.len(),
                            GROUP_MAX,
                            c.name,
                            c.ib_a
                        ),
                    });
                }
            }
        }
        plan.circuits.push(c.clone());
    }
    plan.demand_a = rules::demand_a(&plan.circuits, input.phases);
    let main_ok = plan.demand_a <= input.main_a;
    if !main_ok {
        let needed = rules::standard_rating(plan.demand_a);
        notes.push(match needed {
            Some(a) => format!(
                "The estimated demand of {:.0} A is above the main fuse of {:.0} A (estimate, diversity {}). The supply would need at least {a:.0} A; nothing was added.",
                plan.demand_a,
                input.main_a,
                super::DIVERSITY
            ),
            None => format!(
                "The estimated demand of {:.0} A is above the main fuse of {:.0} A and above the largest rating this generator plans; nothing was added.",
                plan.demand_a, input.main_a
            ),
        });
    }
    plan.spare_ways = plan.spare_ways.saturating_sub(fresh.len());
    plan.notes.extend(notes.iter().cloned());
    Ok(Addition {
        plan,
        first_new,
        offers,
        notes,
        main_ok,
    })
}

/// The number for the sheet the added circuits go on: after the highest circuit sheet (a page
/// that is not generated), and a number no page has.
pub fn next_page_number(project: &novo_core::Project) -> usize {
    let number = |name: &str| -> Option<usize> {
        let digits: String = name.chars().take_while(char::is_ascii_digit).collect();
        digits.parse().ok()
    };
    let mut n = project
        .pages()
        .filter(|p| !matches!(p.kind, novo_core::PageKind::Generated { .. }))
        .filter_map(|p| number(&p.name))
        .max()
        .unwrap_or(0)
        + 1;
    while project.pages().any(|p| p.name == n.to_string()) {
        n += 1;
    }
    n
}

/// The highest circuit number the project uses: breakers `F<n>` and loads `E<n>` (below 100, the
/// group devices are `F101` and up) and cables `W<n>`.
pub fn used_circuit_number(project: &novo_core::Project) -> usize {
    let number = |tag: &str, letter: char| -> Option<usize> {
        let last = tag.rsplit(['-', '+']).next()?;
        let digits = last.strip_prefix(letter)?;
        digits.parse().ok().filter(|n: &usize| *n < 100)
    };
    let from_devices = project.devices().filter_map(|d| {
        let t = d.tag.to_string();
        number(&t, 'F').or_else(|| number(&t, 'E'))
    });
    let from_cables = project
        .cables()
        .filter_map(|c| number(&c.tag.to_string(), 'W'));
    from_devices.chain(from_cables).max().unwrap_or(0)
}

/// What an addition changed in the enclosure besides the new circuit: the cable entries it added
/// (to drill in the wall) and the devices of the plate that moved (terminal strips pushed along
/// their rail).
#[derive(Debug, Default, Clone, PartialEq)]
pub struct CabinetChanges {
    /// New entries, each with its size and place, e.g. `e3 M20 on the floor, 175 mm across and 60 mm from the back wall`.
    pub new_entries: Vec<String>,
    /// The tags of devices that were on the plate before and stand somewhere else now.
    pub moved: Vec<String>,
    /// New entries whose lock nuts touch another entry (no free room on the wall); the drilling
    /// plan keeps both holes and notes the overlap.
    pub touching: Vec<String>,
}

impl CabinetChanges {
    /// Nothing outside the new circuit changed.
    pub fn is_empty(&self) -> bool {
        self.new_entries.is_empty() && self.moved.is_empty()
    }
}

/// Compares the project before and after an addition.
pub fn cabinet_changes(before: &novo_core::Project, after: &novo_core::Project) -> CabinetChanges {
    use novo_layout::entry_project as ep;
    let mut out = CabinetChanges::default();
    let mut new_names = Vec::new();
    for s in after.structures() {
        let old: Vec<String> = ep::read(before, s.id)
            .0
            .into_iter()
            .map(|e| e.name)
            .collect();
        for e in ep::read(after, s.id).0 {
            if !old.contains(&e.name) {
                // Position on the enclosure wall (surface frame), not on the mounting plate.
                let at = novo_layout::model::load(after, s.id)
                    .and_then(|l| {
                        novo_layout::entry_work::on_wall(&l, e.side, e.x, e.y, e.depth_mm)
                    })
                    .map(|(wall, u, v)| match wall {
                        "floor" | "roof" => format!(
                            "on the {wall}, {u:.0} mm across and {v:.0} mm from the back wall"
                        ),
                        _ => format!(
                            "on the {wall}, {u:.0} mm from the back wall and {v:.0} mm down"
                        ),
                    })
                    .unwrap_or_else(|| format!("at x {:.0} mm on the plate ({:?})", e.x, e.side));
                out.new_entries
                    .push(format!("{} {} {at}", e.name, ep::size_label(e.size)));
                new_names.push(e.name);
            }
        }
    }
    for p in after.all::<novo_core::CabinetPlacement>() {
        let Some(old) = before
            .all::<novo_core::CabinetPlacement>()
            .find(|o| o.device == p.device && o.structure == p.structure)
        else {
            continue;
        };
        if ((old.x - p.x).abs() > 1e-6 || (old.y - p.y).abs() > 1e-6)
            && let Some(d) = after.device(p.device)
        {
            out.moved.push(d.tag.to_string());
        }
    }
    out.moved.sort();
    if !new_names.is_empty() {
        out.touching = novo_checks::check(after)
            .into_iter()
            .map(|p| p.message)
            .filter(|m| m.contains("so they touch"))
            .filter(|m| {
                new_names
                    .iter()
                    .any(|n| m.contains(&format!(" {n} ")) || m.contains(&format!(" {n} are")))
            })
            .collect();
    }
    out
}
