//! Heat-aware `Place all`: the rules planner of [`crate::rules`] plus a search
//! that moves devices because of the heat they give off and the heat they can
//! take.
//!
//! What it does, in this order:
//! 1. **Sensitive devices stay below the heat.** A device with a known
//!    temperature limit close to the ambient (within `margin` K) whose rule
//!    puts it above the hot zone is brought down into the hot zone, because
//!    hot air rises into whatever is above a source.
//! 2. **Rows with heat sources go first inside their zone**, so their plume
//!    rises away from the rows below. The search tries this order and the
//!    rules' own order and keeps whichever is better.
//! 3. **A search moves devices.** Same-kind devices swap places along their
//!    rail, and any device can slide along its rail into free room, so that
//!    hot devices are spread out and the devices that mind heat are not next
//!    to or above a source. Rails and ducts stay where the rules put them; the
//!    search only changes the order and spacing along a rail, so rails through
//!    the middle of their devices, ducts and the wire space stay valid.
//!
//! The search is judged by a cheap **coupling score**, not by the thermal
//! simulation: for every pair, the loss of the source times how much the
//! other device minds heat (`25 K` over its limit headroom) times a kernel
//! that is large beside a source, and large straight above it where the plume
//! rises, and small below. The kernel is a planning heuristic. Whether a layout
//! is really cooler is for the 2D thermal model to say (`novo-thermal`), and
//! that model is itself a planning-value model, not validated against
//! measurements.

use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

use crate::plan::Plan;
use crate::rules::{Explanation, RuleSet, Spec, Zone, plan_around};
use crate::{Plate, Rect};

/// Settings of heat-aware placement (the `heat` line of the rule file).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeatPlace {
    /// Air temperature outside the devices' limits are measured from, degrees C.
    pub ambient_c: f64,
    /// Limit assumed for a device with none (only for weighing, never to
    /// call a device sensitive), degrees C.
    pub assumed_limit_c: f64,
    /// A device with a known limit within this many K of the ambient is
    /// called sensitive.
    pub sensitive_margin_k: f64,
    /// Smallest loss that makes the search run, W.
    pub min_source_w: f64,
}

impl Default for HeatPlace {
    fn default() -> Self {
        HeatPlace {
            ambient_c: 35.0,
            assumed_limit_c: 60.0,
            sensitive_margin_k: 15.0,
            min_source_w: 10.0,
        }
    }
}

/// What the heat step did with one device, for the explanation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeatWhy {
    /// Moved so that its heat reaches fewer devices that mind it.
    Spread,
    /// Moved away from (or out from over) a heat source.
    Shielded,
    /// Its rule puts it above the hot zone; it was brought below the heat.
    Lowered,
    /// A heat source that was not moved: its place already keeps it clear.
    Source,
    /// Minds heat and was not moved: its place is already clear of the plume.
    Sensitive,
}

impl HeatWhy {
    pub fn text(self) -> &'static str {
        match self {
            HeatWhy::Spread => "the heat step moved it to keep its heat off devices that mind it",
            HeatWhy::Shielded => "the heat step moved it away from a heat source",
            HeatWhy::Source => {
                "it is a heat source: the heat step checked it is kept clear of devices that mind heat"
            }
            HeatWhy::Sensitive => {
                "it minds heat: the heat step checked it is not beside or above a heat source"
            }
            HeatWhy::Lowered => {
                "the heat step brought it below the hot zone, because heat rises into what is above"
            }
        }
    }
}

/// What the heat step found and did, for a message in the app.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct HeatSummary {
    /// Devices at or over the search threshold (`min_source_w`).
    pub sources: usize,
    /// Devices called sensitive (a known limit close to the ambient).
    pub sensitive: usize,
    /// Devices that ended more than 20 mm from where the rules alone put them.
    pub moved: usize,
    /// Devices brought down below the hot zone.
    pub lowered: usize,
    /// Coupling score of the rules alone and of the result (lower is cooler).
    pub score_rules: f64,
    pub score_heat: f64,
    /// Rails the result uses beyond the rules' own plan.
    pub extra_rows: usize,
    /// Layouts the search tried.
    pub tried: usize,
    /// The result is the rules' own layout: nothing better was found.
    pub unchanged: bool,
}

impl HeatSummary {
    /// Share of the coupling the search took away, 0 to 1.
    pub fn gain(&self) -> f64 {
        if self.score_rules > 0.0 {
            ((self.score_rules - self.score_heat) / self.score_rules).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// One honest sentence for the message after Place all.
    pub fn message(&self) -> String {
        let plural =
            |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
        let sources = plural(self.sources, "heat source", "heat sources");
        if self.unchanged {
            return format!(
                "Heat-aware: {sources}; the rules' layout was already the best of {} tried (planning score, model).",
                self.tried
            );
        }
        let rows = match self.extra_rows {
            0 => String::new(),
            n => format!(", {} more", plural(n, "rail", "rails")),
        };
        format!(
            "Heat-aware: {sources}, {} placed differently{rows}; heat coupling {:.0}% lower (planning score, model, not a temperature).",
            plural(self.moved, "device", "devices"),
            100.0 * self.gain()
        )
    }
}

/// Changes the heat step asks of the rules planner.
#[derive(Debug, Clone, Default)]
pub(crate) struct Tweaks {
    /// Zones that replace the rules' own.
    pub zone: HashMap<u64, Zone>,
    /// Order inside a group (same kind and zone); lower is further left.
    pub rank: HashMap<u64, u32>,
    /// Extra room before a device along its rail, mm.
    pub pad: HashMap<u64, f64>,
    /// Rows with heat sources go first inside their zone.
    pub hot_first: bool,
    /// Devices called sensitive.
    pub sensitive: HashSet<u64>,
    /// Reasons to show.
    pub why: HashMap<u64, HeatWhy>,
    /// A device group may start in the open row of the group before it, so short rows share a rail
    /// (an extra pass of the planner when the plain rows leave devices off the plate): 0 never,
    /// 1 when both groups are in one zone, 2 across zones too.
    pub join: u8,
    /// A head and the devices that name it (`layout.group`) may be split over two rows: only
    /// when keeping them together would leave a device off the plate.
    pub split_groups: bool,
}

/// Whether the device has a known limit close to the ambient.
pub fn is_sensitive(spec: &Spec, h: &HeatPlace) -> bool {
    spec.limit_c
        .is_some_and(|l| l - h.ambient_c <= h.sensitive_margin_k)
}

/// How much the device minds heat: 1 at 25 K of headroom, more when less.
fn sensitivity(spec: &Spec, h: &HeatPlace) -> f64 {
    let limit = spec.limit_c.unwrap_or(h.assumed_limit_c);
    25.0 / (limit - h.ambient_c).max(5.0)
}

/// Zones that heat changes: a sensitive device that the rules put above the
/// hot zone goes into the hot zone (below the hot rows). Empty without a hot
/// rule or heat setting, or when nothing is hot. Shared with
/// [`crate::check`], so a lowered device is not reported as out of its zone.
pub fn zone_override(rules: &RuleSet, specs: &[Spec]) -> HashMap<u64, Zone> {
    let (Some(h), Some(hot)) = (rules.heat, rules.hot) else {
        return HashMap::new();
    };
    // The same sources the search runs for (`min_source_w`), so the override
    // and the plan never disagree.
    let source = |s: &Spec| {
        s.loss_w
            .is_some_and(|w| w >= hot.min_loss_w && w >= h.min_source_w)
    };
    if !specs.iter().any(source) {
        return HashMap::new();
    }
    specs
        .iter()
        .filter(|s| is_sensitive(s, &h))
        .filter(|s| !source(s))
        .filter_map(|s| {
            let (_, rule) = rules.rule_for_kind(&s.kind);
            (rule.zone < hot.zone).then_some((s.id, hot.zone))
        })
        .collect()
}

/// Coupling of a layout: the sum over source and victim pairs of the source's
/// loss, the victim's sensitivity and a kernel of where the victim is. `boxes`
/// are the devices' footprints on the plate, y down.
pub fn coupling(
    specs: &[Spec],
    boxes: &HashMap<u64, Rect>,
    h: &HeatPlace,
    plate_height: f64,
) -> f64 {
    let items: Vec<(&Spec, Rect)> = specs
        .iter()
        .filter_map(|s| boxes.get(&s.id).map(|r| (s, *r)))
        .collect();
    let mut total = 0.0;
    // Air in a closed cabinet is warmer higher up: a device at the top sees
    // more of the total loss than one at the bottom.
    let all_loss: f64 = specs.iter().filter_map(|s| s.loss_w).sum();
    for (b, rb) in &items {
        let above_bottom = 1.0 - (rb.y + rb.h / 2.0) / plate_height.max(1.0);
        total +=
            STRATIFICATION * all_loss * sensitivity(b, h) * above_bottom.clamp(0.0, 1.0).powi(2);
    }
    for (a, ra) in &items {
        let loss = a.loss_w.unwrap_or(0.0);
        if loss <= 0.0 {
            continue;
        }
        for (b, rb) in &items {
            if a.id == b.id {
                continue;
            }
            total += loss * sensitivity(b, h) * kernel(ra, rb);
        }
    }
    total
}

/// How much of a source's heat reaches a device: beside it strongly, above it
/// where the plume rises (narrow cone, widening, fading over about 600 mm),
/// below it hardly.
fn kernel(src: &Rect, dst: &Rect) -> f64 {
    let dx = ((dst.x + dst.w / 2.0) - (src.x + src.w / 2.0)).abs() - (src.w + dst.w) / 2.0;
    let dx = dx.max(0.0);
    if dst.bottom() <= src.y {
        let up = src.y - dst.bottom();
        let cone = 60.0 + 0.25 * up;
        (-up / 600.0).exp() * (-(dx / cone).powi(2)).exp() + 0.1 * (-(dx.hypot(up)) / 300.0).exp()
    } else if dst.y >= src.bottom() {
        let down = dst.y - src.bottom();
        0.12 * (-(dx.hypot(down)) / 300.0).exp()
    } else {
        0.9 * (-dx / 250.0).exp()
    }
}

fn boxes_of(plan: &Plan, specs: &[Spec]) -> HashMap<u64, Rect> {
    let size: HashMap<u64, _> = specs.iter().map(|s| (s.id, s.size)).collect();
    plan.placements
        .iter()
        .filter_map(|p| {
            size.get(&p.id).map(|s| {
                (
                    p.id,
                    Rect {
                        x: p.x,
                        y: p.y,
                        w: s.width,
                        h: s.height,
                    },
                )
            })
        })
        .collect()
}

/// Millimetres of travel against the rules' layout, summed.
fn travel(plan: &Plan, from: &HashMap<u64, Rect>) -> f64 {
    plan.placements
        .iter()
        .filter_map(|p| {
            from.get(&p.id)
                .map(|r| (p.x - r.x).abs() + (p.y - r.y).abs())
        })
        .sum()
}

/// How much of the cabinet's total loss a device at the very top sees more of
/// than one at the bottom (the stratification of the air), in the same units
/// as the pair kernel. About a third of the total temperature rise of a typical drive cabinet.
const STRATIFICATION: f64 = 1.0;
/// Rows (rails with their ducts) a move may add to the rules' plan, and what
/// each costs in score. Spreading hot devices sometimes needs another row, but
/// a row is a rail and a duct to buy and wire.
const MAX_EXTRA_ROWS: usize = 3;
const ROW_COST: f64 = 150.0;
/// Weight of a millimetre of travel against the coupling score. A device that
/// moves 1 m has to buy at least this much coupling back.
const TRAVEL_COST_PER_MM: f64 = 0.02;
/// Slides tried for a device, mm.
const SLIDES: [f64; 4] = [120.0, 300.0, 600.0, 1000.0];
/// From this width on, the space between two neighbours of a run reads as a hole.
const HOLE_MM: f64 = 12.0;
/// From this many -Q devices on, their run reads as one block.
const ROW_MIN: usize = 6;

struct Search<'a> {
    plate: &'a Plate,
    specs: &'a [Spec],
    rules: &'a RuleSet,
    h: HeatPlace,
    first: u64,
    top: f64,
    blocked: &'a [Rect],
    base_boxes: HashMap<u64, Rect>,
    base_unplaced: usize,
    /// The rules' own plan has a trunk duct / gave up the power-signal separation.
    base_trunk: bool,
    base_relaxed: bool,
    /// Rails of the rules' plan: a move may not need more.
    base_rails: usize,
    tried: usize,
    /// Layouts one variant of the search may try.
    budget: usize,
}

impl Search<'_> {
    /// Cost of a set of tweaks, with its plan; `None` when it places fewer
    /// devices than the rules do.
    fn eval(&self, tw: &Tweaks) -> Option<(f64, f64, Plan, Explanation)> {
        let (plan, why) = plan_around(
            self.plate,
            self.specs,
            self.rules,
            self.first,
            self.top,
            self.blocked,
            tw,
        );
        // Never trade away a device, the trunk duct or the duct separation, and
        // never add more than a few rows.
        if plan.unplaced.len() > self.base_unplaced
            || (self.base_trunk && !why.trunk)
            || (!self.base_relaxed && why.separation_relaxed)
            || plan.rails.len() > self.base_rails + MAX_EXTRA_ROWS
        {
            return None;
        }
        let score = coupling(
            self.specs,
            &boxes_of(&plan, self.specs),
            &self.h,
            self.plate.height,
        );
        let extra_rows = plan.rails.len().saturating_sub(self.base_rails) as f64;
        let cost =
            score + TRAVEL_COST_PER_MM * travel(&plan, &self.base_boxes) + ROW_COST * extra_rows;
        Some((cost, score, plan, why))
    }
}

/// The heat-aware plan, or `None` when heat awareness is off or nothing gives
/// off enough heat to matter (the caller then plans by the rules alone).
pub(crate) fn optimise(
    plate: &Plate,
    specs: &[Spec],
    rules: &RuleSet,
    first: u64,
    top: f64,
    blocked: &[Rect],
) -> Option<(Plan, Explanation)> {
    // The search is a function of these inputs alone and takes a good part of a second, and
    // sizing a cabinet asks for the same plate again and again: keep the answers.
    let key = format!("{plate:?}|{specs:?}|{rules:?}|{first}|{top:?}|{blocked:?}");
    if let Some(found) = cache().get(&key) {
        return found.clone();
    }
    let found = search_for(plate, specs, rules, first, top, blocked);
    let mut kept = cache();
    if kept.len() >= CACHE_ENTRIES {
        kept.clear();
    }
    kept.insert(key, found.clone());
    found
}

/// Answers of [`optimise`] that are kept, by everything they were computed from.
const CACHE_ENTRIES: usize = 1024;

type Answers = HashMap<String, Option<(Plan, Explanation)>>;

fn cache() -> MutexGuard<'static, Answers> {
    static CACHE: LazyLock<Mutex<Answers>> = LazyLock::new(Mutex::default);
    CACHE.lock().unwrap_or_else(PoisonError::into_inner)
}

fn search_for(
    plate: &Plate,
    specs: &[Spec],
    rules: &RuleSet,
    first: u64,
    top: f64,
    blocked: &[Rect],
) -> Option<(Plan, Explanation)> {
    let h = rules.heat?;
    let sources: Vec<&Spec> = specs
        .iter()
        .filter(|s| s.loss_w.is_some_and(|w| w >= h.min_source_w))
        .collect();
    if sources.is_empty() {
        return None;
    }
    let sensitive: HashSet<u64> = specs
        .iter()
        .filter(|s| is_sensitive(s, &h))
        .map(|s| s.id)
        .collect();
    let zones = zone_override(rules, specs);

    let (plan0, why0) = plan_around(plate, specs, rules, first, top, blocked, &Tweaks::default());
    let base_boxes = boxes_of(&plan0, specs);
    let score0 = coupling(specs, &base_boxes, &h, plate.height);
    let mut search = Search {
        plate,
        specs,
        rules,
        h,
        first,
        top,
        blocked,
        base_boxes: base_boxes.clone(),
        base_unplaced: plan0.unplaced.len(),
        base_trunk: why0.trunk,
        base_relaxed: why0.separation_relaxed,
        base_rails: plan0.rails.len(),
        tried: 1,
        budget: 0,
    };

    // About a second on a big plate: fewer layouts when there are more devices.
    let budget = (150_000 / specs.len().max(1)).clamp(100, 3000);
    // Start from the rules' order and from "heat sources first", search from each.
    let mut best: Option<(f64, f64, Plan, Explanation, Tweaks)> = None;
    for hot_first in [false, true] {
        let mut tw = Tweaks {
            zone: zones.clone(),
            hot_first,
            sensitive: sensitive.clone(),
            ..Tweaks::default()
        };
        // Natural rank inside each (zone, kind) group.
        let mut by_group: HashMap<(Zone, String), Vec<&Spec>> = HashMap::new();
        for s in specs {
            let zone = zones
                .get(&s.id)
                .copied()
                .unwrap_or_else(|| zone_of(rules, s));
            by_group
                .entry((zone, s.kind.to_ascii_uppercase()))
                .or_default()
                .push(s);
        }
        for members in by_group.values_mut() {
            members.sort_by(|a, b| (&a.sort_key, a.id).cmp(&(&b.sort_key, b.id)));
            for (n, s) in members.iter().enumerate() {
                tw.rank.insert(s.id, n as u32);
            }
        }
        search.tried += 1;
        let Some((mut cost, mut score, mut plan, mut why)) = search.eval(&tw) else {
            continue;
        };
        let mut touched: HashSet<u64> = HashSet::new();
        search.budget = search.tried + budget;
        while search.tried < search.budget {
            let Some(mv) = best_move(&mut search, &tw, &plan, &by_group, cost) else {
                break;
            };
            cost = mv.cost;
            score = mv.score;
            plan = mv.plan;
            why = mv.why;
            tw = mv.tweaks;
            touched.extend(mv.touched);
        }
        tw.why = touched
            .iter()
            .map(|id| {
                let is_src = specs
                    .iter()
                    .any(|s| s.id == *id && s.loss_w.is_some_and(|w| w >= h.min_source_w));
                (
                    *id,
                    if is_src {
                        HeatWhy::Spread
                    } else {
                        HeatWhy::Shielded
                    },
                )
            })
            .collect();
        for (id, why) in reasons(specs, &h, &sensitive, &tw.zone) {
            tw.why.entry(id).or_insert(why);
        }
        if best.as_ref().is_none_or(|b| cost < b.0) {
            best = Some((cost, score, plan, why, tw));
        }
    }

    let base_cost = score0;
    let mut summary = HeatSummary {
        sources: sources.len(),
        sensitive: sensitive.len(),
        score_rules: score0,
        score_heat: score0,
        tried: search.tried,
        unchanged: true,
        ..HeatSummary::default()
    };
    let Some((_, score, _plan, _why, tw)) = best.filter(|b| b.0 < base_cost * 0.995) else {
        // Nothing beat the rules' own order, but a sensitive device the rules put above
        // the hot zone is still brought down: the rule check judges by the same override,
        // so the result must not depend on the score.
        if !zones.is_empty() {
            let tw = Tweaks {
                zone: zones.clone(),
                sensitive: sensitive.clone(),
                why: reasons(specs, &h, &sensitive, &zones),
                ..Tweaks::default()
            };
            let (plan, mut why) = plan_around(plate, specs, rules, first, top, blocked, &tw);
            if plan.unplaced.len() <= plan0.unplaced.len() {
                summary.lowered = zones.len();
                why.heat = Some(summary);
                return Some((plan, why));
            }
        }
        let mut why = why0;
        why.heat = Some(summary);
        return Some((plan0, why));
    };
    // Plan once more with the reasons in place, so every decision carries its own.
    let (plan, mut why) = plan_around(plate, specs, rules, first, top, blocked, &tw);
    summary.unchanged = false;
    summary.score_heat = score;
    summary.moved = plan
        .placements
        .iter()
        .filter(|p| {
            base_boxes
                .get(&p.id)
                .is_some_and(|r| (p.x - r.x).abs() + (p.y - r.y).abs() > 20.0)
        })
        .count();
    summary.lowered = tw.zone.len();
    summary.extra_rows = plan.rails.len().saturating_sub(plan0.rails.len());
    summary.tried = search.tried;
    why.heat = Some(summary);
    Some((plan, why))
}

/// Why each device that the heat step looked at is where it is, when it did not
/// move it: lowered below the hot zone, a source, or a device that minds heat.
fn reasons(
    specs: &[Spec],
    h: &HeatPlace,
    sensitive: &HashSet<u64>,
    lowered: &HashMap<u64, Zone>,
) -> HashMap<u64, HeatWhy> {
    let mut out = HashMap::new();
    for s in specs {
        let why = if lowered.contains_key(&s.id) {
            HeatWhy::Lowered
        } else if s.loss_w.is_some_and(|w| w >= h.min_source_w) {
            HeatWhy::Source
        } else if sensitive.contains(&s.id) {
            HeatWhy::Sensitive
        } else {
            continue;
        };
        out.insert(s.id, why);
    }
    out
}

fn zone_of(rules: &RuleSet, spec: &Spec) -> Zone {
    let (_, rule) = rules.rule_for_kind(&spec.kind);
    match rules.hot {
        Some(hot) if spec.loss_w.is_some_and(|w| w >= hot.min_loss_w) => hot.zone,
        _ => rule.zone,
    }
}

struct Move {
    cost: f64,
    score: f64,
    plan: Plan,
    why: Explanation,
    tweaks: Tweaks,
    touched: Vec<u64>,
}

/// The best single move (a swap of two same-kind devices or a slide along a
/// rail) of the devices that give or take the most heat; `None` when no move
/// lowers the cost by at least 0.5 percent.
fn best_move(
    search: &mut Search<'_>,
    tw: &Tweaks,
    plan: &Plan,
    groups: &HashMap<(Zone, String), Vec<&Spec>>,
    cost: f64,
) -> Option<Move> {
    let specs = search.specs;
    let boxes = boxes_of(plan, specs);
    // Heat given and taken by every device, to pick who is worth moving.
    let mut burden: HashMap<u64, f64> = HashMap::new();
    for a in specs {
        let (Some(ra), loss) = (boxes.get(&a.id), a.loss_w.unwrap_or(0.0)) else {
            continue;
        };
        if loss <= 0.0 {
            continue;
        }
        for b in specs {
            if a.id == b.id {
                continue;
            }
            let Some(rb) = boxes.get(&b.id) else { continue };
            let pair = loss * sensitivity(b, &search.h) * kernel(ra, rb);
            *burden.entry(a.id).or_default() += pair;
            *burden.entry(b.id).or_default() += pair;
        }
    }
    let mut picked: Vec<(u64, f64)> = burden.into_iter().collect();
    picked.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    picked.truncate(24);

    let zone_of_id = |id: u64| -> Option<(Zone, String)> {
        groups
            .iter()
            .find(|(_, m)| m.iter().any(|s| s.id == id))
            .map(|(k, _)| k.clone())
    };
    let mut moves: Vec<(Tweaks, Vec<u64>)> = Vec::new();
    let mut consider = |next: Tweaks, touched: Vec<u64>| moves.push((next, touched));
    for (id, _) in picked {
        // Modules of a rack (controller, interface and I/O cards) plug into their neighbour:
        // they stay side by side in the order of their numbers. A lone controller is not a rack.
        if specs.iter().any(|s| s.id == id && s.rack) && specs.iter().filter(|s| s.rack).count() > 1
        {
            continue;
        }
        // Slides along the rail.
        let pad = tw.pad.get(&id).copied().unwrap_or(0.0);
        for step in SLIDES {
            let mut next = tw.clone();
            next.pad.insert(id, pad + step);
            consider(next, vec![id]);
        }
        if pad > 0.0 {
            let mut next = tw.clone();
            next.pad.remove(&id);
            consider(next, vec![id]);
        }
        // Swaps with up to eight same-kind devices of its group, spread over it.
        let Some(key) = zone_of_id(id) else { continue };
        let members = &groups[&key];
        let step = (members.len() / 8).max(1);
        for other in members.iter().step_by(step) {
            if other.id == id {
                continue;
            }
            let (Some(&a), Some(&b)) = (tw.rank.get(&id), tw.rank.get(&other.id)) else {
                continue;
            };
            let mut next = tw.clone();
            next.rank.insert(id, b);
            next.rank.insert(other.id, a);
            consider(next, vec![id, other.id]);
        }
    }
    moves.truncate(search.budget.saturating_sub(search.tried));
    search.tried += moves.len();
    let mut best: Option<Move> = None;
    // Breakers and motor protectors (-Q) are read as one run in the order of their numbers, so
    // no move may leave one more hole in it (PW-A-087).
    let holes = run_holes(plan, specs);
    for ((tweaks, touched), found) in moves.iter().zip(try_all(search, &moves)) {
        let Some((c, score, plan, why)) = found else {
            continue;
        };
        if c < best.as_ref().map_or(cost * 0.995, |b| b.cost) && run_holes(&plan, specs) <= holes {
            best = Some(Move {
                cost: c,
                score,
                plan,
                why,
                tweaks: tweaks.clone(),
                touched: touched.clone(),
            });
        }
    }
    best
}

/// Holes in the -Q run: neighbours by number that sit on one rail with room left between them.
fn run_holes(plan: &Plan, specs: &[Spec]) -> usize {
    let mut run: Vec<&Spec> = specs.iter().filter(|s| s.kind == "Q").collect();
    run.sort_by(|a, b| a.sort_key.cmp(&b.sort_key));
    let at: HashMap<u64, (u64, f64)> = plan
        .placements
        .iter()
        .map(|p| (p.id, (p.rail, p.x)))
        .collect();
    // The whole run, not by width: the first of a row may be narrower than the rest (-Q10 before
    // -Q11), and the space between those two is a hole like any other.
    if run.len() < ROW_MIN {
        return 0;
    }
    run.windows(2)
        .filter(|w| match (at.get(&w[0].id), at.get(&w[1].id)) {
            (Some(a), Some(b)) => a.0 == b.0 && b.1 - a.1 - w[0].size.width >= HOLE_MM,
            _ => false,
        })
        .count()
}

type Tried = Option<(f64, f64, Plan, Explanation)>;

/// Every move's answer, in the order of the moves. A move is a whole plan of the plate and depends
/// on nothing but its own tweaks, so they are shared out over the machine's cores.
fn try_all(search: &Search<'_>, moves: &[(Tweaks, Vec<u64>)]) -> Vec<Tried> {
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    let share = moves.len().div_ceil(cores).max(8);
    let run = |part: &[(Tweaks, Vec<u64>)]| -> Vec<Tried> {
        part.iter().map(|(tw, _)| search.eval(tw)).collect()
    };
    if moves.len() <= share {
        return run(moves);
    }
    std::thread::scope(|scope| {
        let parts: Vec<_> = moves
            .chunks(share)
            .map(|part| scope.spawn(move || run(part)))
            .collect();
        parts
            .into_iter()
            .flat_map(|t| t.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Size;
    use crate::rules::kind_of;

    fn spec(id: u64, kind: &str, w: f64, h: f64, loss: f64, limit: Option<f64>) -> Spec {
        Spec {
            id,
            size: Size {
                width: w,
                height: h,
                guessed: false,
            },
            sort_key: format!("{kind}{id:06}"),
            kind: kind_of(kind),
            gaps: Default::default(),
            loss_w: Some(loss),
            limit_c: limit,
            surface: None,
            rack: false,
        }
    }

    fn plate() -> Plate {
        Plate {
            width: 1200.0,
            height: 1000.0,
            margin: 10.0,
        }
    }

    fn boxes(plan: &Plan, specs: &[Spec]) -> HashMap<u64, Rect> {
        boxes_of(plan, specs)
    }

    #[test]
    fn off_or_cold_changes_nothing() {
        let specs: Vec<Spec> = (1..=6)
            .map(|i| spec(i, "K", 45.0, 90.0, 0.5, Some(60.0)))
            .collect();
        let mut rules = RuleSet::standard();
        let with = crate::rules::place_all_around(&plate(), &specs, &rules, 1, 0.0, &[]);
        rules.heat = None;
        let without = crate::rules::place_all_around(&plate(), &specs, &rules, 1, 0.0, &[]);
        assert_eq!(with.0, without.0);
        assert!(with.1.heat.is_none());
    }

    #[test]
    fn hot_devices_are_spread_along_a_rail() {
        // Eight contactors on one rail; the first three are hot and sit side by side.
        let mut specs: Vec<Spec> = (1..=8)
            .map(|i| {
                let hot = i <= 3;
                spec(i, "K", 45.0, 90.0, if hot { 20.0 } else { 0.5 }, Some(60.0))
            })
            .collect();
        specs[7].limit_c = Some(45.0);
        let mut off = RuleSet::standard();
        off.heat = None;
        let rules_plan = crate::rules::place_all_around(&plate(), &specs, &off, 1, 0.0, &[]).0;
        let on = RuleSet::standard();
        let (plan, why) = crate::rules::place_all_around(&plate(), &specs, &on, 1, 0.0, &[]);
        assert!(plan.unplaced.is_empty());
        let h = HeatPlace::default();
        let before = coupling(&specs, &boxes(&rules_plan, &specs), &h, 1000.0);
        let after = coupling(&specs, &boxes(&plan, &specs), &h, 1000.0);
        assert!(after < before * 0.8, "before {before:.1} after {after:.1}");
        let summary = why.heat.expect("heat step ran");
        assert!(!summary.unchanged);
        assert!(summary.gain() > 0.2);
        // Nothing overlaps and every device is still placed.
        assert_eq!(plan.placements.len(), specs.len());
        let b = boxes(&plan, &specs);
        for (i, x) in &b {
            for (j, y) in &b {
                if i < j {
                    assert!(!x.overlaps(y), "{i} overlaps {j}");
                }
            }
        }
    }

    /// The search tries its moves on several threads; the plan it picks must not depend on that.
    #[test]
    fn the_chosen_plan_is_pinned() {
        let specs: Vec<Spec> = (1..=8)
            .map(|i| {
                let hot = i <= 3;
                spec(i, "K", 45.0, 90.0, if hot { 20.0 } else { 0.5 }, Some(60.0))
            })
            .collect();
        let rules = RuleSet::standard();
        let chosen = || {
            let (plan, _) = crate::rules::place_all_around(&plate(), &specs, &rules, 1, 0.0, &[]);
            let mut at: Vec<(u64, i64, i64)> = plan
                .placements
                .iter()
                .map(|p| (p.id, p.x.round() as i64, p.y.round() as i64))
                .collect();
            at.sort_unstable();
            at
        };
        let first = chosen();
        let x = [20, 75, 250, 905, 960, 1015, 1070, 1125];
        let pinned: Vec<(u64, i64, i64)> = (1..=8).zip(x).map(|(id, x)| (id, x, 10)).collect();
        assert_eq!(first, pinned);
        assert_eq!(chosen(), first);
    }

    /// The plan's devices as placements, for the rule check.
    fn placements(plan: &Plan, specs: &[Spec]) -> Vec<crate::Placement> {
        plan.placements
            .iter()
            .map(|p| crate::Placement {
                id: p.id,
                x: p.x,
                y: p.y,
                rotated: false,
                size: specs.iter().find(|s| s.id == p.id).unwrap().size,
                clearance: None,
                margins: Default::default(),
                rail: Some(p.rail),
            })
            .collect()
    }

    #[test]
    fn sensitive_device_is_brought_below_the_hot_zone_and_the_rule_check_agrees() {
        // A breaker with a 45 C limit would sit in the top zone, above a hot drive.
        let specs = vec![
            spec(1, "Q", 45.0, 90.0, 1.0, Some(45.0)),
            spec(2, "Q", 45.0, 90.0, 1.0, Some(60.0)),
            spec(3, "T", 200.0, 300.0, 120.0, Some(60.0)),
        ];
        let rules = RuleSet::standard();
        let over = zone_override(&rules, &specs);
        assert_eq!(over.get(&1), Some(&Zone::Middle));
        assert!(!over.contains_key(&2));
        let (plan, why) = crate::rules::place_all_around(&plate(), &specs, &rules, 1, 0.0, &[]);
        let b = boxes(&plan, &specs);
        // The ordinary breaker is on top; the sensitive one sits below the hot drive.
        assert!(b[&2].y < b[&3].y);
        assert!(b[&1].y >= b[&3].bottom(), "{:?}", b);
        assert_eq!(why.decision(1).and_then(|d| d.heat), Some(HeatWhy::Lowered));
        let found = crate::check::check(&placements(&plan, &specs), &plan.ducts, &specs, &rules);
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn the_rule_check_is_quiet_whether_or_not_the_search_wins() {
        // Small and big sources and plates, tight and loose limits: the result of
        // Place all never depends on the score for the rule check. Also covers
        // a `min_source` above the hot rule's threshold.
        let mut unchanged = 0;
        for (hot_w, limit, w, h, min_source) in [
            (25.0, 50.0, 400.0, 500.0, 10.0),
            (25.0, 45.0, 300.0, 700.0, 10.0),
            (30.0, 50.0, 1200.0, 1000.0, 10.0),
            (60.0, 45.0, 600.0, 900.0, 10.0),
            (120.0, 48.0, 500.0, 800.0, 10.0),
            (40.0, 45.0, 800.0, 800.0, 50.0),
        ] {
            let specs = vec![
                spec(1, "Q", 18.0, 90.0, 0.5, Some(limit)),
                spec(2, "Q", 18.0, 90.0, 0.5, Some(60.0)),
                spec(3, "T", 100.0, 150.0, hot_w, Some(60.0)),
                spec(4, "K", 45.0, 90.0, 3.0, Some(60.0)),
            ];
            let mut rules = RuleSet::standard();
            rules.heat = Some(HeatPlace {
                min_source_w: min_source,
                ..HeatPlace::default()
            });
            let plate = Plate {
                width: w,
                height: h,
                margin: 10.0,
            };
            let (plan, why) = crate::rules::place_all_around(&plate, &specs, &rules, 1, 0.0, &[]);
            let found =
                crate::check::check(&placements(&plan, &specs), &plan.ducts, &specs, &rules);
            assert!(
                found.is_empty(),
                "{hot_w} W, limit {limit}, plate {w}x{h}: {found:?}"
            );
            unchanged += why.heat.is_some_and(|s| s.unchanged) as usize;
        }
        eprintln!("unchanged in {unchanged} of 6");
    }

    #[test]
    fn rule_text_round_trips() {
        let mut rules = RuleSet::standard();
        rules.heat = Some(HeatPlace {
            ambient_c: 40.0,
            ..HeatPlace::default()
        });
        assert_eq!(RuleSet::parse(&rules.to_text()).unwrap(), rules);
        let mut off = RuleSet::standard();
        off.heat = None;
        assert_eq!(RuleSet::parse(&off.to_text()).unwrap().heat, None);
        // A file from before the heat step gets it on.
        assert!(
            RuleSet::parse("gap 10\nrule * zone=middle\n")
                .unwrap()
                .heat
                .is_some()
        );
    }

    #[test]
    fn rack_modules_stay_side_by_side_in_their_order() {
        let mut specs: Vec<Spec> = (1..=6)
            .map(|n| {
                let loss = if n % 2 == 0 { 25.0 } else { 0.5 };
                let limit = (n % 3 == 0).then_some(40.0);
                let mut s = spec(n, "A", 35.0, 100.0, loss, limit);
                s.sort_key = format!("A{n:06}");
                s.rack = true;
                s
            })
            .collect();
        specs.push(spec(20, "G", 90.0, 120.0, 60.0, None));
        let rules = RuleSet::default();
        let plate = Plate {
            width: 600.0,
            height: 800.0,
            margin: 20.0,
        };
        let (plan, _) = crate::rules::place_all_explained(&plate, &specs, &rules, 1, 0.0);
        let mut modules: Vec<_> = plan.placements.iter().filter(|p| p.id <= 6).collect();
        modules.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
        let order: Vec<u64> = modules.iter().map(|p| p.id).collect();
        assert_eq!(order, [1, 2, 3, 4, 5, 6]);
    }
}
