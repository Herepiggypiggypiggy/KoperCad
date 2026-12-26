//! Problem triangles on the Cabinet plate (docs/design/problem-triangles.md,
//! lane T1).
//!
//! The physical checks (devices that overlap, leave the plate, sit too close,
//! overfill a rail, lie under a duct, ...) are Issues problems and reach the
//! flag store through `flags.rs`. This module turns the flags that belong to
//! one plate into triangles on its devices and its frame, and it adds the
//! flags the Issues engine does not raise: the broken Place rules and the
//! wiring openings a device covers. The Cabinet keeps no list of its own: its
//! count, its hover text, its table and its inspector all read the store.

use eframe::egui;
use novo_checks::ProblemKind;
use novo_core::{Project, StructureId};
use novo_flags::{
    Action, Anchor, Detail, Flag, FlagDraft, FlagId, FlagStore, Life, RollUp, Severity, Source,
};
use novo_layout::check::{Problem as RuleProblem, Violation};
use novo_layout::model::load;
use novo_layout::rules::RuleSet;
use novo_layout::state::CabinetLayout;

/// The Issues kinds that are about what lies on a mounting plate.
pub(in crate::app) const PLATE_KINDS: [ProblemKind; 18] = [
    ProblemKind::DeviceCollision,
    ProblemKind::DeviceOutsidePlate,
    ProblemKind::DevicesTooClose,
    ProblemKind::RailOverflow,
    ProblemKind::DeviceOffRail,
    ProblemKind::FieldDeviceInCabinet,
    ProblemKind::OperatorDeviceInCabinet,
    ProblemKind::DuctOverlap,
    ProblemKind::OverfullDuct,
    ProblemKind::CableEntry,
    ProblemKind::SectionBusbar,
    ProblemKind::UnsizedDuct,
    ProblemKind::DeviceTooDeep,
    ProblemKind::DoorGapTight,
    ProblemKind::DepthUnknown,
    ProblemKind::PlateTooBig,
    ProblemKind::MachiningData,
    ProblemKind::DoorSwing,
];

/// True for a flag that is about a plate: one of the kinds above, or one the
/// Cabinet raised itself (Place rules, wiring openings).
pub(in crate::app) fn is_plate_flag(flag: &Flag) -> bool {
    match &flag.source {
        Source::Layout => true,
        Source::Issues(key) => PLATE_KINDS.iter().any(|k| k.key() == key),
        _ => false,
    }
}

/// Where on the plate a flag is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(in crate::app) enum Spot {
    /// The top right corner of a placed device.
    Device(u64),
    /// The corner of the plate frame.
    Frame,
}

/// The spots of `layout` (the plate of `structure`) a flag lands on.
fn spots(flag: &Flag, layout: &CabinetLayout, structure: StructureId) -> Vec<Spot> {
    let mut out = Vec::new();
    for anchor in &flag.anchors {
        let spot = match anchor {
            Anchor::Device(raw) => raw
                .parse::<u64>()
                .ok()
                .filter(|id| {
                    layout.placements.iter().any(|p| p.id == *id)
                        && !layout.off_plate.contains_key(id)
                })
                .map(Spot::Device),
            Anchor::Plate(raw, _) if *raw == structure.raw().to_string() => Some(Spot::Frame),
            _ => None,
        };
        if let Some(spot) = spot
            && !out.contains(&spot)
        {
            out.push(spot);
        }
    }
    out
}

/// The flags of this plate that are not waived, worst first.
pub(in crate::app) fn plate_flags<'a>(
    store: &'a FlagStore,
    layout: &CabinetLayout,
    structure: StructureId,
) -> Vec<&'a Flag> {
    store
        .list(false)
        .into_iter()
        .filter(|f| is_plate_flag(f) && !spots(f, layout, structure).is_empty())
        .collect()
}

/// Red and yellow count of this plate: what the Cabinet pill shows, and
/// the same flags the top bar counts.
pub(in crate::app) fn roll_up(
    store: &FlagStore,
    layout: &CabinetLayout,
    structure: StructureId,
) -> RollUp {
    let mut roll = RollUp::default();
    for f in plate_flags(store, layout, structure) {
        match f.severity {
            Severity::Red => roll.red += 1,
            Severity::Yellow => roll.yellow += 1,
        }
    }
    roll
}

/// The flags that sit on one placed device, for its hover text, the table row
/// and the inspector: `(red, unchecked, title, detail)`.
pub(in crate::app) fn device_flags(
    store: &FlagStore,
    layout: &CabinetLayout,
    structure: StructureId,
    device: u64,
) -> Vec<DeviceFlag> {
    plate_flags(store, layout, structure)
        .into_iter()
        .filter(|f| spots(f, layout, structure).contains(&Spot::Device(device)))
        .map(|f| DeviceFlag {
            id: f.id,
            red: f.severity == Severity::Red,
            unchecked: f.unchecked,
            title: f.title.clone(),
            detail: f.detail.0.join(" "),
        })
        .collect()
}

/// One flag as the table, the hover text and the inspector show it.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::app) struct DeviceFlag {
    pub(in crate::app) id: FlagId,
    pub(in crate::app) red: bool,
    pub(in crate::app) unchecked: bool,
    pub(in crate::app) title: String,
    pub(in crate::app) detail: String,
}

/// The triangles of one spot: one triangle, a count badge when several flags
/// share it.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::app) struct Cluster {
    pub(in crate::app) spot: Spot,
    /// Worst first.
    pub(in crate::app) ids: Vec<FlagId>,
    pub(in crate::app) red: bool,
    pub(in crate::app) unchecked: bool,
    /// One line per flag, for the hover text.
    pub(in crate::app) text: String,
    /// "Error: Devices overlap" for screen readers.
    pub(in crate::app) name: String,
}

/// The clusters to draw on this plate.
pub(in crate::app) fn clusters(
    store: &FlagStore,
    layout: &CabinetLayout,
    structure: StructureId,
) -> Vec<Cluster> {
    let mut by_spot: Vec<(Spot, Vec<&Flag>)> = Vec::new();
    for flag in plate_flags(store, layout, structure) {
        for spot in spots(flag, layout, structure) {
            match by_spot.iter_mut().find(|(s, _)| *s == spot) {
                Some((_, v)) => v.push(flag),
                None => by_spot.push((spot, vec![flag])),
            }
        }
    }
    by_spot.sort_by_key(|(s, _)| *s);
    by_spot
        .into_iter()
        .map(|(spot, flags)| {
            let red = flags.iter().any(|f| f.severity == Severity::Red);
            let unchecked = !red && flags.iter().all(|f| f.unchecked);
            let text = flags
                .iter()
                .map(|f| {
                    let detail = f.detail.0.join(" ");
                    if detail.is_empty() {
                        f.title.clone()
                    } else {
                        format!("{}: {detail}", f.title)
                    }
                })
                .collect::<Vec<_>>()
                .join("\n");
            let first = flags[0].accessible_name();
            let name = if flags.len() > 1 {
                format!("{first} and {} more", flags.len() - 1)
            } else {
                first
            };
            Cluster {
                spot,
                ids: flags.iter().map(|f| f.id).collect(),
                red,
                unchecked,
                text,
                name,
            }
        })
        .collect()
}

/// Side of the triangle (design: 14 pt) and of its hit area.
const GLYPH: f32 = 14.0;
const HIT: f32 = 24.0;

/// What drawing the triangles found out.
#[derive(Default)]
pub(in crate::app) struct Drawn {
    /// A triangle was clicked (or Enter on it): the flag to open and where.
    pub(in crate::app) clicked: Option<(FlagId, egui::Pos2)>,
    /// The pointer is over a triangle: the device's own tooltip stays quiet.
    pub(in crate::app) hovered: bool,
    /// How many triangles were drawn (after merging a crowd into badges).
    pub(in crate::app) drawn_count: usize,
    /// Screen centres of the triangles, for tests and lessons.
    pub(in crate::app) centres: Vec<(Spot, egui::Pos2)>,
}

/// What the last plate paint drew: (triangles with their badges, flags under
/// them). The scene dump reads it for the QA guard scenarios.
static DRAWN: std::sync::Mutex<(usize, usize)> = std::sync::Mutex::new((0, 0));

/// The triangles and flags the last plate paint drew.
pub(in crate::app) fn drawn() -> (usize, usize) {
    DRAWN.lock().map_or((0, 0), |d| *d)
}

pub(in crate::app) fn set_drawn(triangles: usize, flags: usize) {
    if let Ok(mut d) = DRAWN.lock() {
        *d = (triangles, flags);
    }
}

/// More triangles than this on a plate and neighbours merge into count
/// badges, widening step by step through [`CROWD_RADII`] until at most this
/// many remain (readiness plan 5.6: aggregate when crowded).
pub(in crate::app) const CROWD_SPOTS: usize = 8;
/// The merge radii, px, tried in turn once a plate is crowded.
pub(in crate::app) const CROWD_RADII: [f32; 4] = [30.0, 60.0, 120.0, 220.0];

/// Groups indices of `points` that lie within `radius` of an earlier group's
/// first point, in order.
fn group_within(points: &[egui::Pos2], radius: f32) -> Vec<Vec<usize>> {
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for (i, at) in points.iter().enumerate() {
        match groups
            .iter_mut()
            .find(|g| points[g[0]].distance(*at) <= radius)
        {
            Some(g) => g.push(i),
            None => groups.push(vec![i]),
        }
    }
    groups
}

/// The groups of triangles to draw: one per triangle while at most
/// [`CROWD_SPOTS`] are on the plate, else neighbours merged with the first
/// radius of [`CROWD_RADII`] that leaves few enough (the widest if none does).
pub(in crate::app) fn merge_crowd(points: &[egui::Pos2]) -> Vec<Vec<usize>> {
    if points.len() <= CROWD_SPOTS {
        return (0..points.len()).map(|i| vec![i]).collect();
    }
    for radius in CROWD_RADII {
        let groups = group_within(points, radius);
        if groups.len() <= CROWD_SPOTS {
            return groups;
        }
    }
    group_within(points, CROWD_RADII[3])
}

/// One cluster out of several: the flags of all of them, red if any is.
fn combine(parts: &[&Cluster]) -> Cluster {
    if let [one] = parts {
        return (*one).clone();
    }
    let ids: Vec<FlagId> = parts.iter().flat_map(|c| c.ids.iter().copied()).collect();
    let red = parts.iter().any(|c| c.red);
    let unchecked = !red && parts.iter().all(|c| c.unchecked);
    let text = parts
        .iter()
        .map(|c| c.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let first = parts[0].name.split(" and ").next().unwrap_or("").to_owned();
    Cluster {
        spot: parts[0].spot,
        name: format!("{first} and {} more", ids.len() - 1),
        ids,
        red,
        unchecked,
        text,
    }
}

/// Paints the triangles over the plate (`rect` is the canvas widget's screen
/// rectangle). `open` is the flag whose popover is up: a second click on the
/// same triangle steps to the next flag of its cluster.
pub(in crate::app) fn draw(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    view: &novo_canvas::Viewport,
    layout: &CabinetLayout,
    clusters: &[Cluster],
    open: Option<FlagId>,
) -> Drawn {
    let to_screen = |x: f64, y: f64| {
        let s = view.world_to_screen(novo_canvas::vec2(x as f32, y as f32));
        egui::pos2(rect.min.x + s.x, rect.min.y + s.y)
    };
    let pal = *novo_theme::Palette::of(ui);
    let painter = ui.painter_at(rect.expand(2.0));
    let mut out = Drawn::default();
    let mut placed: Vec<(&Cluster, egui::Pos2)> = Vec::new();
    for c in clusters {
        let at = match c.spot {
            Spot::Device(id) => {
                let Some(p) = layout.placements.iter().find(|p| p.id == id) else {
                    continue;
                };
                let f = p.footprint();
                let left = to_screen(f.x, f.y);
                let right = to_screen(f.x + f.w, f.y);
                // A box narrower than a triangle and its badge takes the
                // triangle over its middle, so neighbours' badges do not touch.
                if right.x - left.x < GLYPH * 3.0 {
                    egui::pos2((left.x + right.x) / 2.0, right.y + GLYPH * 0.7)
                } else {
                    right + egui::vec2(-GLYPH * 0.7, GLYPH * 0.7)
                }
            }
            Spot::Frame => to_screen(0.0, 0.0) + egui::vec2(-GLYPH * 0.9, -GLYPH * 0.9),
        };
        // A corner that scrolled out of the pane stays at its edge.
        let at = egui::pos2(
            at.x.clamp(rect.min.x + GLYPH * 0.6, rect.max.x - GLYPH * 0.6),
            at.y.clamp(rect.min.y + GLYPH * 0.6, rect.max.y - GLYPH * 0.6),
        );
        placed.push((c, at));
    }
    // A crowded plate shows a few count badges, not a triangle per device.
    let points: Vec<egui::Pos2> = placed.iter().map(|(_, at)| *at).collect();
    let merged: Vec<(Cluster, egui::Pos2)> = merge_crowd(&points)
        .into_iter()
        .map(|g| {
            let parts: Vec<&Cluster> = g.iter().map(|i| placed[*i].0).collect();
            (combine(&parts), placed[g[0]].1)
        })
        .collect();
    out.drawn_count = merged.len();
    set_drawn(merged.len(), merged.iter().map(|(c, _)| c.ids.len()).sum());
    for (c, at) in &merged {
        let at = *at;
        let hit = egui::Rect::from_center_size(at, egui::vec2(HIT, HIT));
        let key = c.ids.first().map_or(0, |i| i.0);
        let response = ui.interact(
            hit,
            egui::Id::new(("plate_flag", key, c.spot)),
            egui::Sense::click(),
        );
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, c.name.clone())
        });
        novo_theme::widgets::flag_triangle(&painter, at, GLYPH, c.red, c.unchecked, &pal);
        if c.ids.len() > 1 {
            let colour = if c.red { pal.error } else { pal.warning };
            let badge = at + egui::vec2(GLYPH * 0.6, -GLYPH * 0.55);
            painter.circle(badge, 6.0, pal.raised, egui::Stroke::new(1.0, colour));
            painter.text(
                badge,
                egui::Align2::CENTER_CENTER,
                c.ids.len().min(9).to_string(),
                egui::FontId::proportional(9.0),
                pal.text_primary,
            );
        }
        if response.has_focus() {
            painter.rect_stroke(
                hit.shrink(2.0),
                3.0,
                egui::Stroke::new(1.5, pal.accent),
                egui::StrokeKind::Inside,
            );
        }
        if response.hovered() {
            out.hovered = true;
            response.clone().on_hover_text(c.text.clone());
        }
        if response.clicked() {
            let next = open
                .and_then(|o| c.ids.iter().position(|i| *i == o))
                .map_or(0, |p| (p + 1) % c.ids.len());
            out.clicked = Some((c.ids[next], at));
        }
        out.centres.push((c.spot, at));
    }
    out
}

// ---------------------------------------------------------------------------
// Flags the Issues engine does not raise

/// A device is kept off the plate's flag list by its tag only in words, never
/// in the flag's identity: ids hash the anchors and this key.
pub(in crate::app) fn draft(
    structure: StructureId,
    rule: String,
    anchors: Vec<Anchor>,
    title: &str,
    detail: String,
) -> FlagDraft {
    FlagDraft {
        severity: Severity::Yellow,
        unchecked: false,
        source: Source::Layout,
        rule,
        anchors,
        title: title.to_owned(),
        detail: Detail::new([detail]),
        actions: vec![Action::Locate, Action::Copy],
        waiver_key: None,
        life: Life::Live,
    }
    .with_plate(structure)
}

trait WithPlate {
    fn with_plate(self, structure: StructureId) -> Self;
}

impl WithPlate for FlagDraft {
    /// Two plates may hold the same rule problem; the plate keeps them apart.
    fn with_plate(mut self, structure: StructureId) -> Self {
        self.rule = format!("{}@{}", self.rule, structure.raw());
        self
    }
}

/// The flags of the Place rules and of the wiring openings, for every plate
/// of the project.
pub(in crate::app) fn layout_drafts(project: &Project, rules: &RuleSet) -> Vec<FlagDraft> {
    let tag = |id: u64| {
        project
            .device(novo_core::DeviceId::from(id))
            .map_or_else(|| "A device".to_owned(), |d| d.tag.to_string())
    };
    let mut out = Vec::new();
    for s in project.structures().filter(|s| s.plate.is_some()) {
        let Some(layout) = load(project, s.id) else {
            continue;
        };
        let device = |id: u64| Anchor::Device(id.to_string());
        let report = layout.report();
        for c in &report.opening_conflicts {
            out.push(draft(
                s.id,
                format!("opening.{}.{}", c.opening, c.device),
                vec![device(c.device)],
                "Covers a wiring opening",
                c.message(&tag),
            ));
        }
        for (i, text) in layout.opening_problems.iter().enumerate() {
            out.push(draft(
                s.id,
                format!("opening.property.{i}"),
                vec![Anchor::Plate(s.id.raw().to_string(), [0, 0])],
                "Wiring opening unclear",
                text.clone(),
            ));
        }
        let violations = crate::app::cabinet::rules::judge(project, s.id, rules).violations;
        for (i, v) in violations.iter().enumerate() {
            if !said_from_the_other_side(&violations, i)
                && !said_by_the_checks(v, &report.too_close)
            {
                out.push(rule_draft(s.id, v, rules, &tag));
            }
        }
    }
    out
}

/// One gap between two devices breaks a clearance rule of each of them. It is
/// one finding: the one that asks for more room speaks, the first on a tie.
fn said_from_the_other_side(all: &[Violation], i: usize) -> bool {
    let RuleProblem::Clearance {
        device,
        neighbour,
        need,
        ..
    } = all[i].problem
    else {
        return false;
    };
    all.iter().enumerate().any(|(j, other)| {
        matches!(
            other.problem,
            RuleProblem::Clearance {
                device: d,
                neighbour: n,
                need: more,
                ..
            } if d == neighbour && n == device && (more > need || (more == need && j < i))
        )
    })
}

/// A gap that already breaks the two parts' own clearance is reported by the
/// design checks ("Devices too close"): the Place rule about it stays quiet.
fn said_by_the_checks(v: &Violation, too_close: &[(u64, u64, f64)]) -> bool {
    let RuleProblem::Clearance {
        device, neighbour, ..
    } = v.problem
    else {
        return false;
    };
    too_close
        .iter()
        .any(|&(a, b, _)| (a, b) == (device, neighbour) || (b, a) == (device, neighbour))
}

fn rule_draft(
    structure: StructureId,
    v: &Violation,
    rules: &RuleSet,
    tag: &dyn Fn(u64) -> String,
) -> FlagDraft {
    let (title, key) = match &v.problem {
        RuleProblem::WrongZone {
            device,
            against,
            hot,
            ..
        } => (
            if *hot {
                "Hot device in the wrong zone"
            } else {
                "Device in the wrong zone"
            },
            format!("zone.{device}.{against}"),
        ),
        RuleProblem::Clearance {
            device,
            side,
            neighbour,
            ..
        } => (
            "Too little room around it",
            format!("clearance.{device}.{}.{neighbour}", side.as_str()),
        ),
        RuleProblem::Separation { power, signal, .. } => {
            ("Ducts too close", format!("separation.{power}.{signal}"))
        }
    };
    let devices = v.devices();
    let anchors = if devices.is_empty() {
        vec![Anchor::Plate(structure.raw().to_string(), [0, 0])]
    } else {
        devices
            .into_iter()
            .map(|d| Anchor::Device(d.to_string()))
            .collect()
    };
    draft(
        structure,
        format!("place.{key}"),
        anchors,
        title,
        v.describe(rules, tag),
    )
}

/// The devices and plate a plate flag names, for Locate: `(structure raw id
/// if the flag names a plate, device ids)`.
pub(in crate::app) fn targets(flag: &Flag) -> (Option<u64>, Vec<u64>) {
    let mut plate = None;
    let mut devices = Vec::new();
    for a in &flag.anchors {
        match a {
            Anchor::Plate(raw, _) => plate = raw.parse().ok().or(plate),
            Anchor::Device(raw) => devices.extend(raw.parse::<u64>().ok()),
            _ => {}
        }
    }
    (plate, devices)
}

/// The plate a placed device sits on.
pub(in crate::app) fn plate_of(project: &Project, device: u64) -> Option<StructureId> {
    project
        .structures()
        .filter(|s| s.plate.is_some())
        .find(|s| load(project, s.id).is_some_and(|l| l.placements.iter().any(|p| p.id == device)))
        .map(|s| s.id)
}

#[cfg(test)]
mod one_gap_tests {
    use super::*;
    use novo_layout::check::Side;
    use novo_layout::rules::GapSource;

    fn gap(device: u64, side: Side, neighbour: u64, need: f64) -> Violation {
        Violation {
            problem: RuleProblem::Clearance {
                device,
                side,
                need,
                actual: 3.0,
                neighbour,
                source: GapSource::Part,
            },
            rule: None,
        }
    }

    #[test]
    fn the_rule_is_quiet_about_a_gap_the_checks_report() {
        let v = gap(1, Side::Right, 2, 10.0);
        assert!(said_by_the_checks(&v, &[(2, 1, 3.0)]));
        assert!(!said_by_the_checks(&v, &[(1, 3, 3.0)]));
        assert!(!said_by_the_checks(&v, &[]));
    }

    #[test]
    fn one_gap_between_two_devices_is_said_once() {
        let kept = |all: &[Violation]| {
            (0..all.len())
                .filter(|&i| !said_from_the_other_side(all, i))
                .collect::<Vec<_>>()
        };
        let both = [gap(1, Side::Right, 2, 10.0), gap(2, Side::Left, 1, 10.0)];
        assert_eq!(kept(&both), [0]);
        let second_asks_more = [gap(1, Side::Right, 2, 5.0), gap(2, Side::Left, 1, 10.0)];
        assert_eq!(kept(&second_asks_more), [1]);
        let other_neighbour = [gap(1, Side::Right, 2, 10.0), gap(2, Side::Right, 3, 10.0)];
        assert_eq!(kept(&other_neighbour), [0, 1]);
    }
}
