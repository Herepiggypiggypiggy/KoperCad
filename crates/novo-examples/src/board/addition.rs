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
    /// Group devices drawn smaller than the plan now wants for their circuits (after a raised main
    /// fuse): (group number, drawn rating in A, rating the plan wants in A).
    pub undersized_groups: Vec<(usize, f64, f64)>,
    /// Drawn group devices whose circuits could not be read from their description (group
    /// numbers): nothing joins them.
    pub unreadable_groups: Vec<usize>,
}

/// A group residual current device as it is drawn in the open project.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawnGroup {
    /// Group number (`-F101` is 1).
    pub n: usize,
    /// The rating it is drawn with, in A.
    pub in_a: f64,
    /// The device's description, "Group 1 RCD: Lighting, Sockets": it lists the circuits behind it.
    pub description: String,
}

/// The circuits a group device's description lists, read against the known circuit names (the
/// longest first, a name may hold a comma). `None` when anything is left over or there is no list.
fn members_of(description: &str, names: &[&str]) -> Option<Vec<String>> {
    let (_, list) = description.split_once(": ")?;
    let mut rest = list.trim();
    if rest.is_empty() {
        return None;
    }
    let mut sorted: Vec<&str> = names.to_vec();
    sorted.sort_by_key(|n| std::cmp::Reverse(n.len()));
    let mut out = Vec::new();
    while !rest.is_empty() {
        let found = sorted.iter().find(|n| {
            !n.is_empty()
                && rest.starts_with(**n)
                && (rest.len() == n.len() || rest[n.len()..].starts_with(", "))
        })?;
        out.push((*found).to_owned());
        rest = rest[found.len()..].trim_start_matches(", ");
    }
    Some(out)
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
    plan_addition_drawn(old_rows, input, added, join, used_max, None)
}

/// [`plan_addition`] for a board whose group devices are drawn: `drawn` lists the group devices
/// that exist in the project with their rating and members. Only these groups have room, and the
/// room is the drawn rating and the drawn members, not what the plan makes of the room list now
/// (a raised main fuse changes the plan, not the drawing, and rows added earlier may sit behind
/// their own device); a group device drawn smaller than the plan wants is listed in
/// `undersized_groups`. Without `drawn` the plan's groups are taken as they are.
pub fn plan_addition_drawn(
    old_rows: &[CircuitRow],
    input: &BoardInput,
    added: &[CircuitRow],
    join: &[Option<usize>],
    used_max: usize,
    drawn: Option<&[DrawnGroup]>,
) -> Result<Addition, BoardError> {
    plan_addition_phased(old_rows, input, added, join, used_max, drawn, &[])
}

/// [`plan_addition_drawn`] where `phases` gives, per circuit number, the phase its breaker is
/// drawn on, by circuit name (`circuit_phase` on the breaker, written for added circuits). On a
/// three-phase board the circuits take that phase, and the others the phases the first drawing
/// gave them, instead of what a fresh plan of all rows gives, so the group sizing and the phase
/// a new circuit takes follow the drawing.
pub fn plan_addition_phased(
    old_rows: &[CircuitRow],
    input: &BoardInput,
    added: &[CircuitRow],
    join: &[Option<usize>],
    used_max: usize,
    drawn: Option<&[DrawnGroup]>,
    phases: &[(String, usize)],
) -> Result<Addition, BoardError> {
    let mut plan = super::plan(old_rows, input)?;
    if input.phases == Phases::Three && !phases.is_empty() {
        // The first drawing gave the phases to the rows it had, heaviest first; the circuits
        // without a recorded phase are those rows, so spreading just them reproduces it. The
        // added ones take the phase recorded on their breaker. Added rows sit at the end of the
        // kept rows, so the entries of a name (in breaker order) go to the last circuits of that
        // name: a second circuit under a name the board already has leaves the original alone.
        // Matched by name, as a gap in the numbers can make the drawn breaker number differ from
        // the plan's.
        let mut recorded: Vec<Option<usize>> = vec![None; plan.circuits.len()];
        let mut names: Vec<&str> = phases.iter().map(|(n, _)| n.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        for name in names {
            let entries: Vec<usize> = phases
                .iter()
                .filter(|(n, p)| n == name && (1..=3).contains(p))
                .map(|(_, p)| *p)
                .collect();
            let slots: Vec<usize> = (0..plan.circuits.len())
                .filter(|&i| plan.circuits[i].name == name && !plan.circuits[i].three_phase)
                .collect();
            let from = slots.len().saturating_sub(entries.len());
            let skip = entries.len().saturating_sub(slots.len());
            for (slot, p) in slots[from..].iter().zip(&entries[skip..]) {
                recorded[*slot] = Some(*p);
            }
        }
        let originals_at: Vec<usize> = (0..plan.circuits.len())
            .filter(|&i| recorded[i].is_none())
            .collect();
        let mut originals: Vec<Circuit> = originals_at
            .iter()
            .map(|&i| plan.circuits[i].clone())
            .collect();
        rules::assign_phases(&mut originals, input.phases);
        for (o, &i) in originals.iter().zip(&originals_at) {
            if !plan.circuits[i].three_phase {
                plan.circuits[i].phase = o.phase;
            }
        }
        for (i, r) in recorded.iter().enumerate() {
            if let Some(p) = r {
                plan.circuits[i].phase = *p;
            }
        }
        plan.phase_a = rules::phase_currents(&plan.circuits, input.phases);
    }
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
    let mut undersized_groups = Vec::new();
    let mut unreadable_groups = Vec::new();
    if let Some(drawn) = drawn {
        let names: Vec<String> = plan.circuits.iter().map(|c| c.name.clone()).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        for gi in 0..plan.groups.len() {
            let n = plan.groups[gi].n;
            let Some(d) = drawn.iter().find(|d| d.n == n) else {
                // Not drawn: nothing can join it.
                let g = &mut plan.groups[gi];
                g.in_a = 0.0;
                g.sum_ib_a = 0.0;
                g.circuits.clear();
                continue;
            };
            let Some(listed) = members_of(&d.description, &names) else {
                // The circuits behind it cannot be read: it may be full, so nothing joins it.
                unreadable_groups.push(n);
                let g = &mut plan.groups[gi];
                g.in_a = 0.0;
                g.sum_ib_a = 0.0;
                g.circuits.clear();
                continue;
            };
            let members: Vec<usize> = plan
                .circuits
                .iter()
                .enumerate()
                .filter(|(_, c)| listed.contains(&c.name))
                .map(|(i, _)| i)
                .collect();
            // What the device must carry now: the busiest phase of the circuits really behind it
            // (the drawn list), never more than the main fuse lets through.
            let mut per_phase = [0.0_f64; 3];
            for &i in &members {
                let c = &plan.circuits[i];
                if c.three_phase {
                    per_phase.iter_mut().for_each(|p| *p += c.ib_a);
                } else {
                    per_phase[c.phase.clamp(1, 3) - 1] += c.ib_a;
                }
            }
            let needed = per_phase
                .iter()
                .cloned()
                .fold(0.0, f64::max)
                .min(input.main_a);
            let wanted = [25.0, 40.0, 63.0]
                .into_iter()
                .find(|&r| r >= needed)
                .unwrap_or(63.0);
            if d.in_a + 1e-9 < wanted {
                undersized_groups.push((n, d.in_a, wanted));
            }
            let g = &mut plan.groups[gi];
            g.in_a = d.in_a;
            g.sum_ib_a = members.iter().map(|&i| plan.circuits[i].ib_a).sum();
            g.circuits = members;
        }
    }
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
        let needed = rules::MAIN_FUSE_SIZES_A
            .iter()
            .copied()
            .find(|&a| a >= plan.demand_a - 1e-9);
        notes.push(match needed {
            Some(a) => format!(
                "The estimated demand of {:.0} A is above the main fuse of {:.0} A (estimate, diversity {}). The supply would need at least {a:.0} A; nothing was added.",
                plan.demand_a,
                input.main_a,
                super::DIVERSITY
            ),
            None => format!(
                "The estimated demand of {:.0} A is above the main fuse of {:.0} A and above the largest main fuse the board planner takes ({:.0} A); nothing was added.",
                plan.demand_a,
                input.main_a,
                rules::MAIN_FUSE_SIZES_A.last().copied().unwrap_or(0.0)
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
        undersized_groups,
        unreadable_groups,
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
