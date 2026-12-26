//! `build_cabinet`: Claude states the intent, KoperCAD's engines do the geometry.
//!
//! Claude names the enclosure (or lets one be made) and, when it cares, a plate size. The rest is
//! the Cabinet workspace's own Place all: the standard rule set (power at the top, signal in the
//! middle, heavy and hot parts at the bottom, ducts between the rows), the heat-aware search that
//! keeps hot devices away from heat-sensitive ones, and the surface rules that send pilot devices
//! to the door. When no plate size is given the smallest standard plate that holds everything
//! with some reserve is chosen by planning on it, not by adding areas. Afterwards the wires are
//! routed through the ducts with the project's wire rules and the answer says what is left to fix.
//! Heat and wire lengths are planning models, and the answer says so.

use super::actions::Env;
use super::cabinet::enclosure_arg;
use super::resolve::text_of;
use novo_core::{DeviceTag, MountingPlate, Project, StructureId, Tx};
use novo_layout::model::{self, load};
use novo_layout::plan::Plan;
use novo_layout::rules::{Explanation, RuleSet, Spec};
use novo_layout::state::CabinetLayout;
use serde_json::Value;

/// Standard plate sizes (width x height, mm), smallest area first.
pub const PLATE_LADDER: [(f64, f64); 12] = [
    (300.0, 400.0),
    (400.0, 600.0),
    (500.0, 700.0),
    (600.0, 800.0),
    (600.0, 1000.0),
    (800.0, 1000.0),
    (800.0, 1200.0),
    (1000.0, 1200.0),
    (1200.0, 1400.0),
    (1200.0, 1600.0),
    (1600.0, 1800.0),
    (2000.0, 2000.0),
];

/// Share of the usable plate the devices may fill before the next size is taken.
const RESERVE_FILL: f64 = 0.75;

const DEFAULT_MARGIN_MM: f64 = 10.0;

/// The plan for what is not placed yet: what the Cabinet's Place all does (the shared planner
/// of novo-layout). Devices the surface rules send to the door are not on the plate plan.
fn plan(
    project: &Project,
    id: StructureId,
    layout: &CabinetLayout,
    rules: &RuleSet,
) -> (Plan, Explanation, Vec<Spec>) {
    let off = model::off_plate_devices(project, id);
    let (mut plan, why) = novo_layout::autoplan::plan(project, id, layout, rules);
    // A device that cannot be on the plate by nature is neither placed nor "left out".
    plan.unplaced.retain(|d| !off.contains(d));
    let specs = novo_layout::autoplan::surface_split(project, id, layout)
        .plate
        .into_iter()
        .filter(|s| !off.contains(&s.id))
        .collect();
    (plan, why, specs)
}

fn fill_ratio(layout: &CabinetLayout, specs: &[Spec], plan: &Plan) -> f64 {
    let area: f64 = specs
        .iter()
        .filter(|s| plan.placements.iter().any(|p| p.id == s.id))
        .map(|s| s.size.width * s.size.height)
        .sum::<f64>()
        + layout
            .placements
            .iter()
            .map(|p| p.footprint().w * p.footprint().h)
            .sum::<f64>();
    let usable = layout.plate.usable();
    area / (usable.w * usable.h).max(1.0)
}

/// The smallest standard plate, no smaller than `at_least`, on which the plan places everything
/// and leaves reserve. `None` when none up to 2 m does.
fn smallest_plate(
    project: &Project,
    id: StructureId,
    layout: &CabinetLayout,
    rules: &RuleSet,
    reserve: bool,
) -> Option<(f64, f64)> {
    let mut best_fit: Option<(f64, f64)> = None;
    for (w, h) in PLATE_LADDER {
        // Keep the plate's orientation: a wider-than-tall plate stays so.
        let (w, h) = if layout.plate.width > layout.plate.height {
            (h.max(w), w.min(h))
        } else {
            (w, h)
        };
        let mut trial = layout.clone();
        trial.plate.width = w;
        trial.plate.height = h;
        let (p, why, specs) = plan(project, id, &trial, rules);
        if !p.unplaced.is_empty() {
            continue;
        }
        if best_fit.is_none() {
            best_fit = Some((w, h));
        }
        if why.separation_relaxed {
            continue;
        }
        if !reserve || fill_ratio(&trial, &specs, &p) <= RESERVE_FILL {
            return Some((w, h));
        }
    }
    best_fit
}

/// What the person or Claude should know about a placed plate, in words.
fn summary(project: &Project, id: StructureId) -> String {
    let Some(layout) = load(project, id) else {
        return String::new();
    };
    let report = layout.report();
    let mut issues = report.collisions.len()
        + report.outside.len()
        + report.too_close.len()
        + report.rail_overflows.len();
    issues += report.duct_overlaps.len();
    let guessed = report.guessed.len();
    format!(
        "layout problems {issues}{}",
        if guessed > 0 {
            format!("; {guessed} devices have a guessed size (no part dimensions)")
        } else {
            String::new()
        }
    )
}

/// The wire runs after placement: how many are routed, their total cut length, the unrouted
/// and the overfull ducts. A planning model: lengths are within a few percent of a hand route.
pub fn runs_text(project: &Project, id: StructureId) -> String {
    let routed = novo_routing::model::route_project(project);
    let mine = routed.plans.iter().find(|(s, _)| *s == id);
    let n = routed.routes.len();
    let total_m: f64 = routed.routes.values().map(|r| r.length_mm).sum::<f64>() / 1000.0;
    let mut out = format!("{n} wire runs routed, {total_m:.1} m of wire in total (estimate)");
    let (leaving, stuck) = split_unrouted(project, &routed.unrouted);
    if leaving > 0 {
        out.push_str(&format!(
            "; {leaving} wires leave the cabinet (field devices, supply feeds): they go out through the entry points"
        ));
    }
    if stuck > 0 {
        out.push_str(&format!(
            "; {stuck} wires could not be routed (a device is not on a plate, or its two ends are on different plates)"
        ));
    }
    if let Some((_, plan)) = mine {
        let over = plan.fill.iter().filter(|f| f.ratio > 1.0).count();
        if over > 0 {
            out.push_str(&format!("; {over} ducts are over their fill limit"));
        }
        let free_air = plan
            .problems
            .iter()
            .filter(|p| matches!(p, novo_routing::Problem::FreeAir { .. }))
            .count();
        if free_air > 0 {
            out.push_str(&format!(
                "; {free_air} wires run in free air (no duct reaches them)"
            ));
        }
    }
    out
}

/// Of the wires the router left out: how many leave the cabinet on purpose (an end on a field
/// device or a supply feed) and how many are really stuck.
pub fn split_unrouted(project: &Project, unrouted: &[u64]) -> (usize, usize) {
    use novo_core::SymbolRole;
    let outside = |pin: novo_core::PinRef| {
        let Some(symbol) = project.symbol(pin.symbol) else {
            return false;
        };
        if matches!(symbol.role, SymbolRole::PotentialFeed { .. }) {
            return true;
        }
        novo_routing::model::device_of_pin(project, pin)
            .and_then(|d| project.device(d))
            .is_some_and(|d| novo_layout::site::is_field(project, d))
    };
    let mut leaving = 0;
    for id in unrouted {
        let Some(w) = project.wires().find(|w| w.id.raw() == *id) else {
            continue;
        };
        if w.from.as_pin().is_some_and(outside) || w.to.as_pin().is_some_and(outside) {
            leaving += 1;
        }
    }
    (leaving, unrouted.len().saturating_sub(leaving))
}

/// Gives the devices of the enclosure that have no part the catalog's part when the answer is
/// clear (the same default as the Parts window's Assign parts, never an unsure guess). Returns
/// the tags assigned and the tags that still have none.
fn assign_parts(
    tx: &mut Tx<'_>,
    catalog: &novo_parts::Catalog,
    id: StructureId,
) -> Result<(Vec<String>, Vec<String>), String> {
    let ids: Vec<novo_core::DeviceId> = model::belonging(tx.project(), id)
        .iter()
        .filter(|d| d.parts.is_empty())
        .map(|d| d.id)
        .collect();
    let mut done = Vec::new();
    let mut commands = Vec::new();
    {
        let project = tx.project();
        for prop in novo_parts::propose_parts(catalog, project, Some(&ids)) {
            let Some(choice) = prop.default_choice() else {
                continue;
            };
            if let Some(cmd) = novo_parts::assign_part(
                project,
                &[prop.device],
                choice.part,
                novo_parts::AssignMode::Replace,
            ) {
                commands.push(cmd);
                done.push(
                    project
                        .device(prop.device)
                        .map(|d| d.tag.to_string())
                        .unwrap_or_default(),
                );
            }
        }
    }
    for c in commands {
        tx.execute(c).map_err(|e| e.to_string())?;
    }
    let left = model::belonging(tx.project(), id)
        .iter()
        .filter(|d| d.parts.is_empty())
        .map(|d| d.tag.to_string())
        .collect();
    Ok((done, left))
}

pub fn build_cabinet(tx: &mut Tx<'_>, env: &Env<'_>, args: &Value) -> Result<String, String> {
    // The enclosure: named, the only one, or made.
    let id = match enclosure_arg(tx.project(), args) {
        Ok(id) => id,
        Err(_) if tx.project().structures().all(|s| !s.enclosure) => {
            let text = text_of(&args["enclosure"]).unwrap_or_else(|| "+CAB1".into());
            let tag = DeviceTag::parse(&text).map_err(|e| format!("tag {text:?}: {e}"))?;
            if tag.location.is_empty() || !tag.function.is_empty() || !tag.product.is_empty() {
                return Err("an enclosure tag is a location only, such as +CAB1".into());
            }
            tx.add_structure(tag, String::new(), true)
                .map_err(|e| e.to_string())?
        }
        Err(e) => return Err(e),
    };
    let tag = tx
        .project()
        .get::<novo_core::Structure>(id)
        .map(|s| s.tag.to_string())
        .unwrap_or_default();
    let fixed = args["width"].as_f64().zip(args["height"].as_f64());
    let margin = args["margin"].as_f64().unwrap_or(DEFAULT_MARGIN_MM);
    if !(0.0..=100.0).contains(&margin) {
        return Err("margin must be between 0 and 100 mm".into());
    }
    let rules = RuleSet::standard();
    let mut notes: Vec<String> = Vec::new();
    if args["assign_parts"].as_bool() != Some(false) {
        let (done, left) = assign_parts(tx, env.catalog, id)?;
        if !done.is_empty() {
            notes.push(format!(
                "parts assigned from the catalog where the answer was clear: {}",
                done.join(", ")
            ));
        }
        if !left.is_empty() {
            notes.push(format!(
                "no clear catalog part for {} (their size is a guess)",
                left.join(", ")
            ));
        }
    }
    // Plate: given, or chosen by planning on the standard sizes.
    let existing = model::load(tx.project(), id);
    let start_plate = match (&existing, fixed) {
        (_, Some((w, h))) => {
            if !(100.0..=5000.0).contains(&w) || !(100.0..=5000.0).contains(&h) {
                return Err("width and height must be between 100 and 5000 mm".into());
            }
            MountingPlate {
                width: w,
                height: h,
                margin,
            }
        }
        (Some(l), None) => MountingPlate {
            width: l.plate.width,
            height: l.plate.height,
            margin: l.plate.margin,
        },
        (None, None) => MountingPlate {
            width: 600.0,
            height: 800.0,
            margin,
        },
    };
    if existing.is_none() || fixed.is_some() {
        model::set_plate(tx, id, start_plate).map_err(|e| e.to_string())?;
    }
    let mut layout = load(tx.project(), id).ok_or("the plate could not be set")?;
    if args["rebuild"].as_bool() == Some(true) {
        // Start over on the plate: every device comes off and the rules place them all again.
        let ids: Vec<u64> = layout
            .placements
            .iter()
            .filter(|p| !layout.off_plate.contains_key(&p.id))
            .map(|p| p.id)
            .collect();
        for d in &ids {
            model::unplace_device(tx, *d).map_err(|e| e.to_string())?;
        }
        if !ids.is_empty() {
            notes.push(format!(
                "{} devices taken off the plate and placed again",
                ids.len()
            ));
        }
        layout = load(tx.project(), id).ok_or("the plate could not be set")?;
    }
    if fixed.is_none() && args["keep_plate"].as_bool() != Some(true) {
        let reserve = args["reserve"].as_bool().unwrap_or(true);
        match smallest_plate(tx.project(), id, &layout, &rules, reserve) {
            Some((w, h)) if (w, h) != (layout.plate.width, layout.plate.height) => {
                model::set_plate(
                    tx,
                    id,
                    MountingPlate {
                        width: w,
                        height: h,
                        margin: layout.plate.margin,
                    },
                )
                .map_err(|e| e.to_string())?;
                notes.push(format!(
                    "plate chosen: {w:.0} x {h:.0} mm, the smallest standard plate that holds every device by the rules{}",
                    if reserve { " with spare room" } else { "" }
                ));
            }
            Some(_) => {}
            None => notes.push(
                "no standard plate up to 2 m holds every device; the biggest is used and the rest is left out"
                    .into(),
            ),
        }
    }
    let layout = load(tx.project(), id).ok_or("the plate could not be set")?;
    // A fresh build (nothing on the plate yet) may be redone on a bigger plate for heat.
    let fresh = !layout
        .placements
        .iter()
        .any(|p| !layout.off_plate.contains_key(&p.id));
    let (mut plan, why, _) = plan(tx.project(), id, &layout, &rules);
    if plan.placements.is_empty() && plan.unplaced.is_empty() {
        notes.push("every device was already placed".into());
    } else {
        model::apply_plan(tx, id, &plan).map_err(|e| e.to_string())?;
    }
    let may_grow = fixed.is_none() && args["keep_plate"].as_bool() != Some(true);
    if let Some(note) = heat_replan(tx, id, &rules, fresh && may_grow, &mut plan)? {
        notes.push(note);
    }
    let left: Vec<String> = plan
        .unplaced
        .iter()
        .map(|d| {
            tx.project()
                .device(novo_core::DeviceId::from(*d))
                .map_or_else(|| format!("#{d}"), |x| x.tag.to_string())
        })
        .collect();
    if !left.is_empty() {
        notes.push(format!("no room for {}", left.join(", ")));
    }
    if why.separation_relaxed {
        notes.push("power and signal rows could not be kept apart on this plate".into());
    }
    let layout = load(tx.project(), id).ok_or("the plate could not be set")?;
    let doors = door_devices(tx, id, &layout, &mut notes)?;
    let placed = plan.placements.len() + doors;
    let after = summary(tx.project(), id);
    let runs = runs_text(tx.project(), id);
    let layout = load(tx.project(), id).ok_or("the plate could not be set")?;
    Ok(format!(
        "Build the cabinet {tag}: {placed} devices placed ({} on {} new rails, {} ducts, {doors} on the door); plate {:.0} x {:.0} mm. {}. {runs}. Heat placement and wire lengths are planning models (estimate).",
        plan.placements.len(),
        plan.rails.len(),
        plan.ducts.len(),
        layout.plate.width,
        layout.plate.height,
        std::iter::once(after)
            .chain(notes)
            .collect::<Vec<_>>()
            .join("; ")
    ))
}

/// The heat model's verdict on a plate: devices over their limit and the tightest margin.
struct Heat {
    over: Vec<(String, f64)>,
    tightest: f64,
}

impl Heat {
    /// Fewer devices over first, then the larger margin.
    fn better_than(&self, other: &Heat) -> bool {
        (self.over.len(), -self.tightest) < (other.over.len(), -other.tightest)
    }
}

/// Steady-state heat of the placed devices (the 2D planning model of novo-thermal), `None` when
/// nothing is placed or no device has a loss or a limit to judge.
fn heat_check(project: &Project, id: StructureId) -> Option<Heat> {
    let bridge = novo_thermal::bridge::scenario_from_project(
        project,
        id,
        &novo_thermal::bridge::BridgeOptions::default(),
    )
    .ok()?;
    if bridge.report.placed == 0 {
        return None;
    }
    let r = novo_thermal::simulate_steady_with(
        &bridge.scenario,
        novo_thermal::Options {
            bands: false,
            advice: false,
        },
    )
    .ok()?;
    let mut over = Vec::new();
    let mut tightest = f64::INFINITY;
    for d in &r.devices {
        let Some(m) = d.margin_k else { continue };
        tightest = tightest.min(m);
        if m < 0.0 {
            let tag = project
                .device(novo_core::DeviceId::from(d.id))
                .map_or_else(|| format!("#{}", d.id), |x| x.tag.to_string());
            over.push((tag, m));
        }
    }
    tightest.is_finite().then_some(Heat { over, tightest })
}

/// Takes every device off the plate, sets the plate (when given) and places them all again.
fn place_fresh(
    tx: &mut Tx<'_>,
    id: StructureId,
    rules: &RuleSet,
    size: Option<(f64, f64)>,
) -> Result<Plan, String> {
    if let Some((w, h)) = size {
        let margin = load(tx.project(), id).map_or(DEFAULT_MARGIN_MM, |l| l.plate.margin);
        model::set_plate(
            tx,
            id,
            MountingPlate {
                width: w,
                height: h,
                margin,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    let layout = load(tx.project(), id).ok_or("no plate")?;
    for p in layout
        .placements
        .iter()
        .filter(|p| !layout.off_plate.contains_key(&p.id))
    {
        model::unplace_device(tx, p.id).map_err(|e| e.to_string())?;
    }
    let layout = load(tx.project(), id).ok_or("no plate")?;
    let (plan, _, _) = plan(tx.project(), id, &layout, rules);
    model::apply_plan(tx, id, &plan).map_err(|e| e.to_string())?;
    Ok(plan)
}

/// After a fresh build, asks the heat model whether every device is within its limit. When some
/// are not and the plate may change, the build is tried again on up to three larger standard
/// plates on a scratch copy (more room spreads the heat); the first that clears every device, or
/// else the best one that is better than now, is applied. Returns the sentence for the answer.
fn heat_replan(
    tx: &mut Tx<'_>,
    id: StructureId,
    rules: &RuleSet,
    may_replan: bool,
    plan: &mut Plan,
) -> Result<Option<String>, String> {
    let Some(now) = heat_check(tx.project(), id) else {
        return Ok(None);
    };
    let tags = |h: &Heat| {
        h.over
            .iter()
            .map(|(t, m)| format!("{t} {m:.0} K"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    if now.over.is_empty() {
        return Ok(Some(format!(
            "heat model: every device within its limit, tightest margin {:.0} K (estimate)",
            now.tightest
        )));
    }
    let Some(layout) = load(tx.project(), id) else {
        return Ok(None);
    };
    if !may_replan {
        return Ok(Some(format!(
            "heat model (estimate): over their limit: {}; the plate was fixed, so it was not enlarged",
            tags(&now)
        )));
    }
    let (cw, ch) = (layout.plate.width, layout.plate.height);
    let landscape = cw > ch;
    let area = cw * ch;
    let mut best: Option<((f64, f64), Heat)> = None;
    let mut tried = 0;
    for (w, h) in PLATE_LADDER {
        let (w, h) = if landscape {
            (h.max(w), w.min(h))
        } else {
            (w, h)
        };
        if w * h <= area * 1.05 {
            continue;
        }
        tried += 1;
        if tried > 3 {
            break;
        }
        let mut doc = novo_core::Document::new(tx.project().clone());
        let ok = doc
            .transact("heat trial", |t| {
                place_fresh(t, id, rules, Some((w, h)))
                    .map(|_| ())
                    .map_err(|e| novo_core::ModelError::Refused {
                        what: "heat trial".into(),
                        reason: e,
                    })
            })
            .is_ok();
        if !ok {
            continue;
        }
        let Some(h2) = heat_check(doc.project(), id) else {
            continue;
        };
        let clear = h2.over.is_empty();
        if best.as_ref().is_none_or(|(_, b)| h2.better_than(b)) {
            best = Some(((w, h), h2));
        }
        if clear {
            break;
        }
    }
    match best {
        Some((size, h2)) if h2.better_than(&now) => {
            *plan = place_fresh(tx, id, rules, Some(size))?;
            Ok(Some(if h2.over.is_empty() {
                format!(
                    "heat model (estimate): {} was over its limit on {cw:.0} x {ch:.0} mm, so the plate was enlarged to {:.0} x {:.0} mm and every device is within its limit (tightest margin {:.0} K)",
                    tags(&now),
                    size.0,
                    size.1,
                    h2.tightest
                )
            } else {
                format!(
                    "heat model (estimate): enlarged the plate to {:.0} x {:.0} mm, still over their limit: {}; a fan, a vent or a bigger enclosure is needed (heat_estimate with advice)",
                    size.0,
                    size.1,
                    tags(&h2)
                )
            }))
        }
        _ => Ok(Some(format!(
            "heat model (estimate): over their limit: {}; a bigger plate did not help, so a fan, a vent or a bigger enclosure is needed (heat_estimate with advice)",
            tags(&now)
        ))),
    }
}

/// Puts the devices the surface rules send to the door (or another surface) there. Returns how
/// many were placed. Without an enclosure interior nothing is sent and the notes say so.
fn door_devices(
    tx: &mut Tx<'_>,
    id: StructureId,
    layout: &CabinetLayout,
    notes: &mut Vec<String>,
) -> Result<usize, String> {
    // The same split the Cabinet window's Place all uses (novo-layout autoplan).
    let out = novo_layout::autoplan::surface_split(tx.project(), id, layout);
    let Some(enclosure) = layout.enclosure.as_ref() else {
        // The window's note says "Cabinet, Door"; Claude needs the tool to call instead.
        let wanting = out.problems.iter().find_map(|p| {
            p.contains("belong on the door")
                .then(|| p.split_whitespace().next()?.parse::<usize>().ok())
                .flatten()
        });
        notes.extend(
            out.problems
                .iter()
                .filter(|p| !p.contains("belong on the door"))
                .cloned(),
        );
        if let Some(n) = wanting {
            notes.push(format!(
                "{n} pilot devices (push buttons, lamps) belong on the door; call set_cabinet_interior with the inside size and door_hinge, then build_cabinet again"
            ));
        }
        return Ok(0);
    };
    notes.extend(out.problems.iter().cloned());
    let (surfaces, _) = novo_layout::surfaces::Surfaces::from_enclosure(
        enclosure,
        &layout.plate,
        &model::extra_surfaces(tx.project(), id),
    );
    use novo_layout::surface_rules::plan_surface;
    let mut placed = 0;
    for (name, specs) in &out.others {
        let Some(plan) = plan_surface(&surfaces, name, specs) else {
            continue;
        };
        for p in &plan.placements {
            model::place_device(tx, id, p.id, p.x, p.y, false).map_err(|e| e.to_string())?;
            let placement = tx
                .project()
                .all::<novo_core::CabinetPlacement>()
                .find(|c| c.device.raw() == p.id)
                .map(|c| c.id);
            if let Some(placement) = placement {
                tx.set_property(
                    placement,
                    novo_layout::surfaces::SURFACE_PROPERTY,
                    Some(novo_core::Value::Text(name.clone())),
                )
                .map_err(|e| e.to_string())?;
            }
            placed += 1;
        }
        if !plan.unplaced.is_empty() {
            notes.push(format!(
                "{} devices do not fit on the {name}",
                plan.unplaced.len()
            ));
        }
    }
    Ok(placed)
}

#[cfg(test)]
mod tests {
    use crate::engineer::{Resources, actions, score};
    use novo_core::Project;
    use novo_parts::Catalog;
    use serde_json::{Value, json};

    fn starter() -> (Project, Resources) {
        let res = Resources::new(Vec::new()).with_catalog(Catalog::starter());
        let mut p = Project::new("t");
        for (a, args) in [
            ("add_page", json!({"name": "1"})),
            (
                "place_macro",
                json!({"macro": "Motor starter DOL", "page": "1"}),
            ),
        ] {
            actions::run_on(&mut p, &res.env(), a, &args).unwrap();
        }
        (p, res)
    }

    fn run(p: &mut Project, res: &Resources, a: &str, args: Value) -> Result<String, String> {
        actions::run_on(p, &res.env(), a, &args)
    }

    #[test]
    fn one_call_makes_the_enclosure_picks_a_plate_places_everything_and_routes() {
        let (mut p, res) = starter();
        // A new cabinet has no inside size and so no door: the buttons say "on the plate" here.
        state_plate_mounting(&mut p);
        let before = p.clone();
        let said = run(&mut p, &res, "build_cabinet", json!({})).unwrap();
        assert!(said.contains("devices placed"), "{said}");
        assert!(said.contains("wire runs"), "{said}");
        let section = crate::engineer::cabinet::section(&p);
        assert_eq!(section[0]["enclosure"], "+CAB1");
        assert!(section[0]["not_placed_yet"].as_array().unwrap().is_empty());
        assert!(!section[0]["placed"].as_array().unwrap().is_empty());
        let sc = score::score(&before, &p, 0).expect("a cabinet build is scored");
        eprintln!("{said}\n{:?}", sc.notes);
        assert!(sc.geometry >= 24, "{}", sc.text());
        assert!(sc.connected >= 20, "{}", sc.text());
    }

    fn state_plate_mounting(p: &mut Project) {
        let buttons: Vec<novo_core::DeviceId> = p
            .devices()
            .filter(|d| d.tag.to_string().contains("-S"))
            .map(|d| d.id)
            .collect();
        p.transact("mount", |tx| {
            for id in buttons {
                tx.set_property(
                    id,
                    novo_layout::site::SITE_KEY,
                    Some(novo_core::Value::Text("plate".into())),
                )?;
            }
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn without_a_door_the_buttons_wait_and_the_answer_names_the_next_call() {
        let (mut p, res) = starter();
        let said = run(&mut p, &res, "build_cabinet", json!({})).unwrap();
        assert!(said.contains("belong on the door"), "{said}");
        assert!(said.contains("set_cabinet_interior"), "{said}");
        let section = crate::engineer::cabinet::section(&p);
        let left = section[0]["not_placed_yet"].as_array().unwrap();
        assert!(!left.is_empty());
        assert!(
            left.iter().all(|t| t.to_string().contains("-S")),
            "{left:?}"
        );
    }

    #[test]
    fn rebuild_untangles_a_heap_and_a_plain_build_leaves_it() {
        let (mut p, res) = starter();
        run(
            &mut p,
            &res,
            "add_cabinet",
            json!({"tag": "+CAB1", "width": 600, "height": 800}),
        )
        .unwrap();
        for (d, x) in [("-F1", 40), ("-K1", 45), ("-F3", 50)] {
            run(
                &mut p,
                &res,
                "place_in_cabinet",
                json!({"device": d, "x": x, "y": x}),
            )
            .unwrap();
        }
        let heap = crate::engineer::cabinet::section(&p);
        assert!(!heap[0]["layout_problems"].as_array().unwrap().is_empty());
        let said = run(
            &mut p,
            &res,
            "build_cabinet",
            json!({"rebuild": true, "keep_plate": true}),
        )
        .unwrap();
        assert!(said.contains("placed again"), "{said}");
        let after = crate::engineer::cabinet::section(&p);
        let problems: Vec<_> = after[0]["layout_problems"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|t| !t.as_str().unwrap().contains("guess"))
            .collect();
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(after[0]["plate"]["width_mm"], 600.0);
    }

    #[test]
    fn a_given_plate_is_kept_and_what_does_not_fit_is_named() {
        let (mut p, res) = starter();
        let said = run(
            &mut p,
            &res,
            "build_cabinet",
            json!({"width": 150, "height": 150}),
        )
        .unwrap();
        assert!(said.contains("no room for"), "{said}");
        let section = crate::engineer::cabinet::section(&p);
        assert_eq!(section[0]["plate"]["width_mm"], 150.0);
    }

    #[test]
    fn the_plate_picture_is_a_png_with_the_devices_drawn() {
        let (mut p, res) = starter();
        run(&mut p, &res, "build_cabinet", json!({})).unwrap();
        let id = p.structures().find(|s| s.enclosure).unwrap().id;
        let (png, s) = crate::engineer::cabinet_picture::cabinet_png(&p, id).unwrap();
        assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));
        assert!(s > 0.5);
        let img = image::load_from_memory(&png).unwrap().to_rgb8();
        let dark = img.pixels().filter(|px| px.0 == [20, 20, 20]).count();
        assert!(dark > 20, "device tags are drawn");
    }

    #[test]
    fn view_cabinet_returns_the_picture_and_the_problems_once() {
        use crate::consent::DataScope;
        use crate::engineer::snapshot::snapshot_of;
        use crate::engineer::{EngineerHost, Resources};
        use crate::tools::ToolHost;
        let mut h = EngineerHost::new(
            Project::new("T"),
            Vec::new(),
            DataScope::Project,
            Resources::new(Vec::new()),
            Box::new(|p| snapshot_of(p, &[], DataScope::Project)),
        );
        let none = h.call("view_cabinet", &json!({}));
        assert!(none.is_error, "no enclosure yet: {}", none.text);
        h.apply("add_page", &json!({"name": "1"})).unwrap();
        h.apply(
            "place_macro",
            &json!({"macro": "Motor starter DOL", "page": "1"}),
        )
        .unwrap();
        h.apply("build_cabinet", &json!({})).unwrap();
        let r = h.call("view_cabinet", &json!({}));
        assert!(!r.is_error, "{}", r.text);
        assert!(r.text.contains("layout_problems"), "{}", r.text);
        assert!(r.text.contains("wire runs routed"), "{}", r.text);
        let pics = h.take_images();
        assert_eq!(pics.len(), 1);
        if let Ok(dir) = std::env::var("KC_PICTURE_OUT") {
            let id = h.draft().structures().find(|s| s.enclosure).unwrap().id;
            let (png, _) = crate::engineer::cabinet_picture::cabinet_png(h.draft(), id).unwrap();
            std::fs::write(format!("{dir}/cabinet.png"), png).unwrap();
        }
    }

    #[test]
    fn push_buttons_go_to_the_door_like_the_cabinet_windows_place_all() {
        use crate::consent::DataScope;
        use crate::engineer::snapshot::snapshot_of;
        use crate::engineer::{EngineerHost, Resources};
        let mut h = EngineerHost::new(
            Project::new("T"),
            Vec::new(),
            DataScope::Project,
            Resources::new(Vec::new()),
            Box::new(|p| snapshot_of(p, &[], DataScope::Project)),
        );
        h.apply("add_page", &json!({"name": "1"})).unwrap();
        h.apply(
            "place_macro",
            &json!({"macro": "Motor starter DOL", "page": "1"}),
        )
        .unwrap();
        h.apply("build_cabinet", &json!({})).unwrap();
        h.apply(
            "set_cabinet_interior",
            &json!({"width": 560, "height": 760, "depth": 250, "door_hinge": "left"}),
        )
        .unwrap();
        let out = h
            .apply(
                "build_cabinet",
                &json!({"rebuild": true, "keep_plate": true}),
            )
            .unwrap();
        // The window's Place all and build_cabinet use one planner: the pilot devices are on
        // the door.
        let on_door = h
            .draft()
            .all::<novo_core::CabinetPlacement>()
            .filter(|c| {
                matches!(c.properties.get(novo_layout::surfaces::SURFACE_PROPERTY),
                    Some(novo_core::Value::Text(t)) if t != novo_layout::surfaces::MAIN_PLATE)
            })
            .count();
        assert!(on_door > 0, "nothing went to the door: {out}");
        assert!(out.contains(&format!("{on_door} on the door")), "{out}");
    }

    #[test]
    fn without_an_enclosure_interior_the_note_names_set_cabinet_interior() {
        use crate::consent::DataScope;
        use crate::engineer::snapshot::snapshot_of;
        use crate::engineer::{EngineerHost, Resources};
        let mut h = EngineerHost::new(
            Project::new("T"),
            Vec::new(),
            DataScope::Project,
            Resources::new(Vec::new()),
            Box::new(|p| snapshot_of(p, &[], DataScope::Project)),
        );
        h.apply("add_page", &json!({"name": "1"})).unwrap();
        h.apply(
            "place_macro",
            &json!({"macro": "Motor starter DOL", "page": "1"}),
        )
        .unwrap();
        // A plate too small for anything leaves the pilot devices unplaced, which is when the
        // note is given.
        let out = h
            .apply("build_cabinet", &json!({"width": 150, "height": 150}))
            .unwrap();
        assert!(
            out.contains("call set_cabinet_interior with the inside size and door_hinge, then build_cabinet again"),
            "{out}"
        );
        // Only the tool-naming note, not the window's "(Cabinet, Door)" wording.
        assert!(!out.contains("(Cabinet, Door)"), "{out}");
    }

    #[test]
    fn the_plate_plan_never_holds_a_device_meant_for_another_surface() {
        use crate::consent::DataScope;
        use crate::engineer::snapshot::snapshot_of;
        use crate::engineer::{EngineerHost, Resources};
        let mut h = EngineerHost::new(
            Project::new("T"),
            Vec::new(),
            DataScope::Project,
            Resources::new(Vec::new()),
            Box::new(|p| snapshot_of(p, &[], DataScope::Project)),
        );
        h.apply("add_page", &json!({"name": "1"})).unwrap();
        h.apply(
            "place_macro",
            &json!({"macro": "Motor starter DOL", "page": "1"}),
        )
        .unwrap();
        h.apply("build_cabinet", &json!({})).unwrap();
        let id = h.draft().structures().find(|s| s.enclosure).unwrap().id;
        h.apply(
            "set_cabinet_interior",
            &json!({"width": 560, "height": 760, "depth": 250, "door_hinge": "left"}),
        )
        .unwrap();
        let layout = novo_layout::model::load(h.draft(), id).unwrap();
        // The retain on plan.unplaced in plan() is a guard: the shared split already keeps
        // the devices off_plate_devices names out of the plate specs.
        let off = novo_layout::model::off_plate_devices(h.draft(), id);
        let plate = novo_layout::autoplan::surface_split(h.draft(), id, &layout).plate;
        assert!(plate.iter().all(|s| !off.contains(&s.id)));
    }

    #[test]
    fn the_cabinet_picture_colours_wires_by_phase() {
        use crate::consent::DataScope;
        use crate::engineer::snapshot::snapshot_of;
        use crate::engineer::{EngineerHost, Resources};
        let mut h = EngineerHost::new(
            Project::new("T"),
            Vec::new(),
            DataScope::Project,
            Resources::new(Vec::new()),
            Box::new(|p| snapshot_of(p, &[], DataScope::Project)),
        );
        h.apply("add_page", &json!({"name": "1"})).unwrap();
        h.apply(
            "place_macro",
            &json!({"macro": "Motor starter DOL", "page": "1"}),
        )
        .unwrap();
        h.apply("build_cabinet", &json!({})).unwrap();
        let id = h.draft().structures().find(|s| s.enclosure).unwrap().id;
        let (png, _) = crate::engineer::cabinet_picture::cabinet_png(h.draft(), id).unwrap();
        let img = image::load_from_memory(&png).unwrap().to_rgb8();
        let has = |c: novo_routing::look::Conductor| img.pixels().any(|p| p.0 == c.rgb());
        // The three phases of the main circuit are drawn in their own colours (the same rule
        // as the Cabinet window).
        assert!(has(novo_routing::look::Conductor::L1), "no L1 colour");
        assert!(has(novo_routing::look::Conductor::L2), "no L2 colour");
        assert!(has(novo_routing::look::Conductor::L3), "no L3 colour");
    }

    #[test]
    fn replay_sequence_through_propose_edit() {
        use crate::consent::DataScope;
        use crate::engineer::snapshot::snapshot_of;
        use crate::engineer::{EngineerHost, Resources};
        use crate::tools::ToolHost;
        let mut h = EngineerHost::new(
            Project::new("T"),
            Vec::new(),
            DataScope::Project,
            Resources::new(Vec::new()),
            Box::new(|p| snapshot_of(p, &[], DataScope::Project)),
        );
        for (a, args) in [
            ("add_page", json!({"name": "1", "title": "Motor"})),
            (
                "place_macro",
                json!({"macro": "Motor starter DOL", "page": "1"}),
            ),
            ("build_cabinet", json!({})),
        ] {
            let r = h.call("propose_edit", &json!({"action": a, "args": args}));
            assert!(!r.is_error, "{a}: {}", r.text);
        }
    }

    fn hot_starter() -> (Project, Resources) {
        let (mut p, res) = starter();
        for (d, k, v) in [
            ("-K1", "power_loss_w", json!(120)),
            ("-F1", "power_loss_w", json!(80)),
            ("-F2", "max_ambient_c", json!(38)),
            ("-F3", "max_ambient_c", json!(38)),
        ] {
            run(
                &mut p,
                &res,
                "set_property",
                json!({"device": d, "key": k, "value": v}),
            )
            .unwrap();
        }
        (p, res)
    }

    #[test]
    fn the_heat_model_is_asked_and_the_answer_names_the_devices() {
        let (mut p, res) = hot_starter();
        let said = run(&mut p, &res, "build_cabinet", json!({})).unwrap();
        eprintln!("{said}");
        assert!(said.contains("heat model"), "{said}");
    }

    #[test]
    fn a_fixed_plate_is_never_enlarged_for_heat() {
        let (mut p, res) = hot_starter();
        let said = run(
            &mut p,
            &res,
            "build_cabinet",
            json!({"width": 400, "height": 600}),
        )
        .unwrap();
        eprintln!("{said}");
        assert!(said.contains("heat model"), "{said}");
        assert!(said.contains("was not enlarged"), "{said}");
        let s = crate::engineer::cabinet::section(&p);
        assert_eq!(s[0]["plate"]["width_mm"], 400.0);
    }
}
