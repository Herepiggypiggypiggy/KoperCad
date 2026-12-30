//! The shipped examples and templates, drawn through the editor's own commands (the `Kit`), headless:
//! the app opens them from File > Templates and examples, `kopercad-cli example` and the gate runner
//! build them without a window. The motor starter here is the Gate 1 fixture drawn into the
//! gallery's cabinet; the larger examples sit in their own modules.

pub mod blocks;
pub mod conveyor;
pub mod door;
pub mod emc_demo;
pub mod estop_machine;
pub mod filling;
pub mod hall;
pub mod hoist_basic;
pub mod kit;
pub mod live_demo;
pub mod mcc;
pub mod plc;
pub mod process_site;
pub mod pump;
pub mod site;
pub mod template;
pub mod ventilation;
pub mod water;

use novo_core::{
    Device, DeviceTag, Document, MountingPlate, Part, Result as ModelResult, Structure,
    StructureId, Tx, Value,
};
use novo_layout::enclosure::Enclosure;
use novo_layout::model::{load, set_enclosure, set_plate};
use novo_layout::rules::RuleSet;
use novo_parts::{Catalog, DataSource, PartKey};

/// What the example project is called.
pub const EXAMPLE_NAME: &str = "Motor starter (example)";

const EXAMPLE_DESCRIPTION: &str = "Direct-on-line starter for a pump motor: main and control \
    circuit. The parts are illustrative catalogue entries, not a verified parts list, and the \
    400 V / 6 kA supply is an illustrative value to replace with your own.";

/// Draws the example into a project that has only its empty first page, as
/// one undo step.
pub fn build_example(doc: &mut Document) -> ModelResult<novo_core::ChangeSet> {
    build_example_with(doc, |_| Ok(()))
}

/// The example's supply as stated numbers: the three phases at 400 V and the
/// single-phase control supply at 230 V, so Voltage drop and Cable rating run
/// on the example as soon as a wire states its length and load. PE and the
/// neutral carry no voltage of their own. Illustrative, like the supply
/// figures below: the user replaces them with the installation's own.
fn give_potentials_their_voltage(tx: &mut Tx<'_>) -> ModelResult<()> {
    let wanted: Vec<_> = tx
        .project()
        .all::<novo_core::Potential>()
        .filter(|p| p.voltage.is_none())
        .filter_map(|p| match (p.kind, p.name.as_str()) {
            (novo_core::PotentialKind::Line, "L1" | "L2" | "L3" | "L1.IN" | "L2.IN" | "L3.IN") => {
                Some((p.id, 400.0))
            }
            (novo_core::PotentialKind::Line, "L") => Some((p.id, 230.0)),
            _ => None,
        })
        .collect();
    for (id, volts) in wanted {
        tx.update::<novo_core::Potential>(id, |p| p.voltage = Some(volts))?;
    }
    Ok(())
}

/// The overload relay `-F2` set to the motor's full-load current (2.2 kW at 400 V is about 4.8 A,
/// class 10), so the Live protection card can model it: a relay without a rating is listed there as
/// not modelled. The rated current is the top of the 3.5 to 5 A range of its part. Only when the example's own starter is there and the relay states nothing yet.
fn rate_the_overload_relay(tx: &mut Tx<'_>) -> ModelResult<()> {
    let found: Vec<_> = tx
        .project()
        .devices()
        .filter(|d| d.tag.to_string().ends_with("-F2") && !d.properties.contains_key("setting_a"))
        .map(|d| d.id)
        .collect();
    for id in found {
        tx.update::<novo_core::Device>(id, |d| {
            // The relay's part (3RV2011-1FA10, assigned later) sets from 3.5 to 5 A: a relay is
            // rated at the top of its range, never above it (guarded by the example drawings test).
            d.properties.insert("rated_current_a".into(), 5.0.into());
            d.properties.insert("setting_a".into(), 4.8.into());
            d.properties.insert("trip_class".into(), "10".into());
        })?;
    }
    Ok(())
}

/// The id lessons start from (`@example:motor-starter-tight-door`): the starter with less room
/// in front than its open door needs, so they have a warning to teach with. Built like the
/// shipped example, not saved as a file, so it follows the program.
pub const TIGHT_DOOR_ID: &str = "motor-starter-tight-door";

/// Takes away some of the room in front of the starter's cabinet door.
pub fn crowd_the_door(doc: &mut Document) -> ModelResult<novo_core::ChangeSet> {
    let ((), changes) = doc.transact("Less room in front of the door", |tx| {
        let cabinet = tx
            .project()
            .structures()
            .find(|s| s.enclosure)
            .map(|s| s.id);
        if let Some(cabinet) = cabinet {
            tx.set_property(
                cabinet,
                novo_layout::model::keys::FRONT_CLEARANCE,
                Some(novo_core::Value::Float(250.0)),
            )?;
        }
        Ok(())
    })?;
    Ok(changes)
}

/// [`build_example`] with the door crowded.
pub fn build_tight_door_example(doc: &mut Document) -> ModelResult<novo_core::ChangeSet> {
    build_example(doc)?;
    crowd_the_door(doc)
}

/// [`build_example`] with `extra` run after the starter is drawn and before
/// the cabinet is planned, so devices it adds are placed on the plate too
/// (the QA fixture with machine options).
pub fn build_example_with(
    doc: &mut Document,
    extra: impl FnOnce(&mut Tx<'_>) -> ModelResult<()>,
) -> ModelResult<novo_core::ChangeSet> {
    build_example_named(doc, EXAMPLE_NAME, extra)
}

/// [`build_example_with`] under another project name (the EMC example).
pub fn build_example_named(
    doc: &mut Document,
    name: &str,
    extra: impl FnOnce(&mut Tx<'_>) -> ModelResult<()>,
) -> ModelResult<novo_core::ChangeSet> {
    let ((), changes) = doc.transact("Open example", |tx: &mut Tx<'_>| {
        let empty: Vec<_> = tx.project().pages().map(|p| p.id).collect();
        for page in empty {
            tx.delete_page(page)?;
        }
        crate::motor_starter_with_supply_in(tx)?;
        give_potentials_their_voltage(tx)?;
        rate_the_overload_relay(tx)?;
        // The pages are filed by their devices' tags (=A1, +CAB), so the
        // outline shows the example as a tree.
        crate::filing::auto_file(tx)?;
        // Numbered with the project's scheme, so the wire list, the labels and
        // the commissioning list name wires by number and not by id.
        novo_numbering::number_new_wires(tx)?;
        extra(tx)?;
        give_parts_their_data(tx)?;
        add_cabinet(tx)?;
        add_safety_function(tx)?;
        tx.set_info(|info| {
            info.name = name.into();
            info.description = EXAMPLE_DESCRIPTION.into();
            // A plausible small-machine supply (400 V, 6 kA, within what the example's
            // control-circuit protection breaks), stated, so the calculations and the single-line
            // diagram start from numbers and not from question marks. Illustrative:
            // the user replaces them with the installation's own.
            info.properties.insert(
                novo_checks::calc_view::inputs::SUPPLY_VOLTAGE_V.into(),
                400.0.into(),
            );
            info.properties.insert(
                novo_checks::standards::keys::SUPPLY_SHORT_CIRCUIT_KA.into(),
                6.0.into(),
            );
        })
    })?;
    Ok(changes)
}

/// Mounting plate of the example cabinet, mm.
const PLATE: MountingPlate = MountingPlate {
    width: 450.0,
    height: 550.0,
    margin: 10.0,
};

/// The fixture's parts are bare (maker and order number). Gives each one
/// that the starter catalog knows its sizes and technical data, so the
/// cabinet, 3D and heat have real numbers to work with. Catalog data is
/// copied, never invented here.
pub fn give_parts_their_data(tx: &mut Tx<'_>) -> ModelResult<()> {
    let catalog = Catalog::starter();
    let parts: Vec<_> = tx.project().all::<Part>().map(|p| p.id).collect();
    for id in parts {
        let Some(part) = tx.project().get::<Part>(id) else {
            continue;
        };
        let Some(known) = catalog.get(&PartKey::new(&part.manufacturer, &part.order_number)) else {
            continue;
        };
        let estimated = known.source_of(novo_parts::keys::POWER_LOSS_W) == DataSource::Estimated;
        let known = known.to_model(id);
        tx.update::<Part>(id, |p| {
            p.type_number = known.type_number;
            p.description = known.description;
            p.properties = known.properties;
            if estimated {
                p.properties.insert(
                    novo_thermal::bridge::LOSS_SOURCE_PROPERTY.into(),
                    Value::Text("estimated".into()),
                );
            }
        })?;
    }
    Ok(())
}

/// The cabinet `+CAB` of the example: enclosure interior with a plate
/// setback, a right hinged door, and the rails, ducts and device places the
/// rules planner proposes for the devices of the cabinet (what Place all
/// would do), so Cabinet, 3D and Simulate work on the first click.
fn add_cabinet(tx: &mut Tx<'_>) -> ModelResult<StructureId> {
    let (_, enclosure) = kit::enclosure((PLATE.width, PLATE.height), (500.0, 600.0, 250.0));
    let cab = prepare_cabinet(tx, "+CAB", PLATE, &enclosure)?;
    // The terminal strip -X1 is four blocks side by side, so it has no
    // single part to read its footprint from: its own size, the 4 blocks of
    // 5.2 mm and two end covers, and the 0.3 W the starter catalog gives a
    // terminal block at rated current.
    let strip = tx
        .project()
        .devices_by_tag(&DeviceTag::parse("=A1+CAB-X1")?)
        .first()
        .copied();
    if let Some(strip) = strip {
        tx.update::<Device>(strip, |d| {
            for (key, value) in [
                ("width_mm", 26.0),
                ("height_mm", 47.5),
                ("depth_mm", 42.5),
                ("power_loss_w", 1.2),
            ] {
                d.properties.insert(key.into(), Value::Float(value));
            }
            // 4 x 0.3 W, and the catalog marks that figure as an estimate.
            d.properties.insert(
                novo_thermal::bridge::LOSS_SOURCE_PROPERTY.into(),
                Value::Text("estimated".into()),
            );
        })?;
    }
    // The incoming strip -X0 has six blocks (L1, L2, L3, PE, L, N).
    let supply_strip = tx
        .project()
        .devices_by_tag(&DeviceTag::parse("=A1+CAB-X0")?)
        .first()
        .copied();
    if let Some(strip) = supply_strip {
        tx.update::<Device>(strip, |d| {
            for (key, value) in [
                ("width_mm", 36.4),
                ("height_mm", 47.5),
                ("depth_mm", 42.5),
                ("power_loss_w", 1.8),
            ] {
                d.properties.insert(key.into(), Value::Float(value));
            }
            d.properties.insert(
                novo_thermal::bridge::LOSS_SOURCE_PROPERTY.into(),
                Value::Text("estimated".into()),
            );
        })?;
    }
    plan_cabinet(tx, cab)?;
    Ok(cab)
}

/// The cabinet structure at `location` (`+CAB`), made an enclosure with its
/// mounting plate and enclosure interior.
pub fn prepare_cabinet(
    tx: &mut Tx<'_>,
    location: &str,
    plate: MountingPlate,
    enclosure: &Enclosure,
) -> ModelResult<StructureId> {
    // The outline filing has already made the structure of the location.
    let tag = DeviceTag::parse(location)?;
    let existing = tx
        .project()
        .structures()
        .find(|s| s.tag == tag)
        .map(|s| s.id);
    let cab = match existing {
        Some(id) => id,
        None => tx.add_structure(tag, "Control cabinet", true)?,
    };
    tx.update::<Structure>(cab, |s| {
        s.enclosure = true;
        s.description = "Control cabinet".into();
    })?;
    set_plate(tx, cab, plate)?;
    set_enclosure(tx, cab, enclosure)?;
    Ok(cab)
}

/// Lets the rules planner propose rails, ducts and device places for the
/// devices of the cabinet (what Place all does).
pub fn plan_cabinet(tx: &mut Tx<'_>, cab: StructureId) -> ModelResult<()> {
    plan_cabinet_with(tx, cab, &novo_layout::sizing::SizingRequest::default())
}

/// [`plan_cabinet`] with the sizing request of a spec (free space, duct allowance, temperatures).
pub fn plan_cabinet_with(
    tx: &mut Tx<'_>,
    cab: StructureId,
    request: &novo_layout::sizing::SizingRequest,
) -> ModelResult<()> {
    plan_cabinet_choice(tx, cab, request, None, false)?;
    Ok(())
}

/// [`plan_cabinet_with`] with an own choice: `only` names the one standard size to use. It is kept
/// when it is too small too (the parts that do not fit stay unplaced; the caller reports them).
/// An unknown name is refused. Returns the name of the size taken.
pub fn plan_cabinet_choice(
    tx: &mut Tx<'_>,
    cab: StructureId,
    request: &novo_layout::sizing::SizingRequest,
    only: Option<&str>,
    ducted_only: bool,
) -> ModelResult<Option<String>> {
    // The strips take their final width before the cabinet is sized around them.
    novo_checks::use_larger_blocks(tx)?;
    if only.is_some() {
        return size_cabinet(tx, cab, request, only, false, ducted_only);
    }
    let floor = size_with_pilots_on_the_plate(tx.project(), cab, request, ducted_only)?;
    size_cabinet(tx, cab, request, floor.as_deref(), true, ducted_only)
}

/// The box an example keeps when its operator devices go on the door: the size they would take on
/// the plate. Sized for the plate alone, several examples shrank into hotter, closer-wired boxes.
/// `None` when the cabinet has no such devices, so there is nothing to hold the size up.
fn size_with_pilots_on_the_plate(
    project: &novo_core::Project,
    cab: StructureId,
    request: &novo_layout::sizing::SizingRequest,
    ducted_only: bool,
) -> ModelResult<Option<String>> {
    let Some(location) = project
        .structures()
        .find(|s| s.id == cab)
        .map(|s| s.tag.location.clone())
    else {
        return Ok(None);
    };
    let pilots: Vec<_> = project
        .devices()
        .filter(|d| {
            d.tag.location == location
                && matches!(
                    d.tag.letter_code().to_ascii_uppercase().as_str(),
                    "S" | "H" | "P"
                )
                && novo_layout::site::stated_site(project, d).is_none()
        })
        .map(|d| d.id)
        .collect();
    if pilots.is_empty() {
        return Ok(None);
    }
    let mut doc = novo_core::Document::new(project.clone());
    let mut size = None;
    doc.transact("Box size", |t| {
        for pilot in &pilots {
            t.set_property(
                *pilot,
                novo_layout::site::SITE_KEY,
                Some(novo_core::Value::Text("plate".into())),
            )?;
        }
        size = size_cabinet(t, cab, request, None, false, ducted_only)?;
        Ok(())
    })?;
    Ok(size)
}

/// Sizes the cabinet and places its devices; returns the name of the size taken. `only` names
/// the one size to use. With `or_larger` it is the size to keep to while it wires clean: when it
/// does not (it was found with more devices on the plate, which were laid out another way), the
/// next larger size that does is taken.
fn size_cabinet(
    tx: &mut Tx<'_>,
    cab: StructureId,
    request: &novo_layout::sizing::SizingRequest,
    only: Option<&str>,
    or_larger: bool,
    ducted_only: bool,
) -> ModelResult<Option<String>> {
    // The enclosure is the smallest stock size that holds the devices with their gaps, 20 percent
    // for ducts and 20 percent spare room (a planning rule, see `novo_layout::fit`), with the
    // door and front room the cabinet was prepared with.
    let layout = load(tx.project(), cab).expect("the plate was just set");
    let template = layout.enclosure.expect("the enclosure was just set");
    let mut catalog = novo_layout::sizing::EnclosureCatalog::new();
    catalog.items = novo_layout::sizing::starter_sizes();
    if let Some(name) = only {
        catalog.items.retain(|s| s.name == name);
        if catalog.items.is_empty() {
            return Err(novo_core::ModelError::Refused {
                what: "Enclosure".into(),
                reason: format!("`{name}` is not a standard enclosure size"),
            });
        }
    }
    // Size for fit first. A box that leaves a device close to its limit gets real cooling
    // instead of a bigger box: the Cooling what-if sweep (the one in the 3D Heat panel) finds a
    // fan pair that keeps every device inside its limit, and it is stored as the cabinet's vents
    // and fans. When no stock size can be cooled the smallest stays and the heat tools say what
    // it needs.
    let mut pair: Option<Vec<HeatOpening>> = None;
    let rules = RuleSet::standard();
    // With `ducted_only` a size whose wires all run in the ducts is taken when there is one; a
    // panel where none is (one short row) keeps the usual answer. The first is tried on a copy.
    let strict = ducted_only && {
        let mut doc = novo_core::Document::new(tx.project().clone());
        let tried = doc.transact("Fit", |t| {
            size_judged(
                t, cab, &catalog, request, &rules, &template, true, &mut None,
            )?;
            Ok(crate::build::unplaced(t, cab))
        });
        // The fit answers with a size even when none passed, so the result is checked again.
        let built = with_door_passage(doc.project(), cab);
        matches!(tried, Ok((0, _)))
            && routes_clean_for(&built, cab)
            && !goes_round_the_ducts(&built, cab)
    };
    let mut fitted = size_judged(
        tx, cab, &catalog, request, &rules, &template, strict, &mut pair,
    )?;
    if or_larger
        && let Some(name) = only
        && fitted.accepted == Some(false)
        && (crate::build::unplaced(tx, cab) != 0
            || !routes_clean_while_planning(&with_door_passage(tx.project(), cab), cab))
    {
        let sizes = novo_layout::sizing::starter_sizes();
        let floor = sizes
            .iter()
            .find(|s| s.name == name)
            .map_or(0.0, |s| s.plate_area());
        catalog.items = sizes;
        catalog.items.retain(|s| s.plate_area() >= floor);
        crate::build::clear_plan(tx, cab)?;
        pair = None;
        fitted = size_judged(
            tx, cab, &catalog, request, &rules, &template, false, &mut pair,
        )?;
    }
    move_door_devices_clear(tx, cab)?;
    crate::build::add_door_passage(tx, cab, true)?;
    if let Some(openings) = pair {
        let mut setup = tx
            .project()
            .get::<Structure>(cab)
            .map(|s| novo_core::HeatSetup::from_legacy(&s.properties).unwrap_or_default())
            .unwrap_or_default();
        setup.openings = openings;
        tx.set_heat_setup(cab, setup)?;
    }
    Ok(fitted.enclosure)
}

/// Moves a door device that touches something behind it with the door closed to the nearest free
/// place of the door. Place all fills the door left to right and does not look at the depths.
fn move_door_devices_clear(tx: &mut Tx<'_>, cab: StructureId) -> ModelResult<()> {
    const STEP_MM: f64 = 10.0;
    const DOOR_GAP_MM: f64 = 10.0;
    let Some(mut layout) = load(tx.project(), cab) else {
        return Ok(());
    };
    let Some(report) = layout.swing_report() else {
        return Ok(());
    };
    let stuck: std::collections::BTreeSet<u64> = report
        .hits
        .iter()
        .filter(|h| h.angle_deg <= 0.0)
        .map(|h| h.door_device)
        .collect();
    let Some(enclosure) = layout.enclosure else {
        return Ok(());
    };
    let (surfaces, _) =
        novo_layout::surfaces::Surfaces::from_enclosure(&enclosure, &layout.plate, &[]);
    let Some(door) = novo_layout::swing::door_surface(&surfaces) else {
        return Ok(());
    };
    let usable = door.plate().usable();
    for id in stuck {
        let Some(i) = layout.door_devices.iter().position(|d| d.id == id) else {
            continue;
        };
        let from = layout.door_devices[i].rect;
        let mut places = Vec::new();
        let mut y = usable.y;
        while y + from.h <= usable.y + usable.h {
            let mut x = usable.x;
            while x + from.w <= usable.right() {
                places.push((x, y));
                x += STEP_MM;
            }
            y += STEP_MM;
        }
        let far = |p: &(f64, f64)| (p.0 - from.x).hypot(p.1 - from.y);
        places.sort_by(|a, b| far(a).total_cmp(&far(b)));
        for (x, y) in places {
            let rect = novo_layout::Rect { x, y, ..from };
            let apart = layout
                .door_devices
                .iter()
                .filter(|d| d.id != id)
                .all(|d| d.rect.gap(&rect) >= DOOR_GAP_MM);
            if !apart {
                continue;
            }
            layout.door_devices[i].rect = rect;
            let clear = layout.swing_report().is_some_and(|r| {
                r.hits
                    .iter()
                    .all(|h| h.door_device != id || h.angle_deg > 0.0)
            });
            if clear {
                let placement = tx
                    .project()
                    .all::<novo_core::CabinetPlacement>()
                    .find(|p| p.structure == cab && p.device.raw() == id)
                    .map(|p| p.id);
                if let Some(placement) = placement {
                    tx.update::<novo_core::CabinetPlacement>(placement, |p| {
                        p.x = x;
                        p.y = y;
                    })?;
                }
                break;
            }
            layout.door_devices[i].rect = from;
        }
    }
    Ok(())
}

/// One run of the shared fit: `pair` receives the cooling fans and vents of the size taken.
#[allow(clippy::too_many_arguments)]
fn size_judged(
    tx: &mut Tx<'_>,
    cab: StructureId,
    catalog: &novo_layout::sizing::EnclosureCatalog,
    request: &novo_layout::sizing::SizingRequest,
    rules: &RuleSet,
    template: &novo_layout::enclosure::Enclosure,
    strict: bool,
    pair: &mut Option<Vec<HeatOpening>>,
) -> ModelResult<novo_layout::fit::FitReport> {
    let mut cooled = |project: &novo_core::Project, plain: Option<&novo_core::Project>| {
        // Judged as it will be built: with the passage the door devices' wires run through.
        let (project, plain) = (
            &with_door_passage(project, cab),
            plain.map(|p| with_door_passage(p, cab)),
        );
        let plain = plain.as_ref();
        if strict && goes_round_the_ducts(project, cab) {
            return false;
        }
        // A shipped example keeps to sizes that wire without the long way round: the way round
        // lets a smaller, hotter box pass (bottle filling line: 4 K less margin, closer runs).
        if !routes_clean_without_way_round(project, cab) {
            return false;
        }
        let cooling = cooling_for(project, cab);
        // A size that holds the devices only with shared rows is taken only where nothing gets
        // worse than at the size the usual layout needs: no cooling pair for it, no hotter
        // device, no closer or noisier wiring, and every device goes back by Place all.
        if let Some(plain) = plain
            && !denser_is_no_worse(project, plain, cab, &cooling, rules)
        {
            return false;
        }
        match cooling {
            Cooled::Not => true,
            Cooled::Pair(openings, _) => {
                *pair = Some(openings);
                true
            }
            Cooled::Impossible => false,
        }
    };
    novo_layout::fit::size_and_place_judged(tx, cab, catalog, request, rules, template, &mut cooled)
}

/// Whether a wire of the cabinet runs round the edge of the plate without a corner in any duct: a
/// box whose top or bottom row has no duct beside it sends a long wire across the bare margin. A
/// link inside one row (its ends level) may only cross a duct.
fn goes_round_the_ducts(project: &novo_core::Project, cab: StructureId) -> bool {
    let bands = novo_routing::model::duct_bands(project, cab);
    if bands.is_empty() {
        return false;
    }
    let in_duct = |x: f64, y: f64| {
        bands
            .iter()
            .any(|b| x >= b.x0 - 0.01 && x <= b.x1 + 0.01 && y >= b.y0 - 0.01 && y <= b.y1 + 0.01)
    };
    let routed = novo_routing::model::route_connections(
        project,
        &novo_routing::model::wire_connections(project),
        &novo_routing::WireRules::of(project).routing,
    );
    routed
        .plans
        .iter()
        .filter(|(id, _)| *id == cab)
        .flat_map(|(_, plan)| &plan.routes)
        .filter(|r| r.kind == novo_routing::Kind::Ducted && r.rails.is_empty())
        .any(|r| {
            let (lo, hi) = r.points.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| {
                (lo.min(p.y), hi.max(p.y))
            });
            !r.points.iter().any(|p| in_duct(p.x, p.y)) && (r.ducts.is_empty() || hi - lo >= 150.0)
        })
}

/// `project` with the plate-to-door wiring opening of `cab` in it, when it has devices on a door.
pub(crate) fn with_door_passage(
    project: &novo_core::Project,
    cab: StructureId,
) -> novo_core::Project {
    let mut doc = novo_core::Document::new(project.clone());
    // A refused opening leaves the project as it was; the routing check then judges it.
    let _ = doc.transact("Door passage", |t| {
        crate::build::add_door_passage(t, cab, false)
    });
    doc.project().clone()
}

/// The EMC wiring picture of a cabinet: the worst run score, the sum of the run scores and the
/// number of errors (all lower is better).
fn emc_picture(project: &novo_core::Project) -> (u32, u32, usize) {
    let report = novo_emc::project::analyse_project(project);
    let worst = report.runs.iter().map(|r| r.points).max().unwrap_or(0);
    let sum = report.runs.iter().map(|r| r.points).sum();
    let errors = report
        .findings
        .iter()
        .filter(|f| f.severity == novo_emc::Severity::Error)
        .count();
    (worst, sum, errors)
}

/// The margin to the tightest device limit of the cabinet in its closed box, K.
fn bare_margin(project: &novo_core::Project, cab: StructureId) -> Option<f64> {
    let bridge = novo_thermal::bridge::scenario_from_project(
        project,
        cab,
        &novo_thermal::bridge::BridgeOptions::default(),
    )
    .ok()?;
    worst_margin(&bridge.scenario)
}

/// Whether the cabinet with shared rows (`dense`) is no worse than the one at the larger size the
/// usual layout needs (`plain`): it needs no cooling, keeps the device margin of the larger box
/// within half a kelvin, its wires are no closer to noisy ones, and each device goes back by Place all.
fn denser_is_no_worse(
    dense: &novo_core::Project,
    plain: &novo_core::Project,
    cab: StructureId,
    cooling: &Cooled,
    rules: &RuleSet,
) -> bool {
    if !matches!(cooling, Cooled::Not) {
        return false;
    }
    // Heat: within half a kelvin of the larger box; or, while it keeps a comfortable margin to
    // every device limit, no more than MAX_MARGIN_LOSS_K tighter.
    if !heat_no_worse(bare_margin(dense, cab), bare_margin(plain, cab)) {
        return false;
    }
    let (d, p) = (emc_picture(dense), emc_picture(plain));
    d.0 <= p.0
        && d.1 <= p.1
        && d.2 <= p.2
        && novo_layout::fit::every_device_goes_back(dense, cab, rules)
}

/// What keeps a smaller box from standing in for the box `now` has: `None` when `candidate`, built
/// on a copy of the project, wires every run, keeps the heat margin and the wiring separation, and
/// takes every device back by Place all.
pub(crate) fn smaller_box_problem(
    now: &novo_core::Project,
    cab: StructureId,
    candidate: &novo_layout::fit::Candidate,
    template: &novo_layout::enclosure::Enclosure,
) -> Option<&'static str> {
    let mut doc = novo_core::Document::new(now.clone());
    let applied = doc.transact("Fit", |t| {
        crate::build::clear_plan(t, cab)?;
        novo_layout::fit::apply(t, cab, candidate, template)
    });
    if applied.is_err() {
        return Some("cannot be laid out");
    }
    let trial = with_door_passage(doc.project(), cab);
    if !routes_clean_for(&trial, cab) {
        return Some("cannot route every wire");
    }
    let (new, old) = (emc_picture(&trial), emc_picture(now));
    if new.0 > old.0 || new.1 > old.1 || new.2 > old.2 {
        return Some("brings signal wires closer to noisy ones");
    }
    if runs_hotter(now, &trial, cab) {
        return Some("runs hotter");
    }
    (!novo_layout::fit::every_device_goes_back(&trial, cab, &RuleSet::standard()))
        .then_some("leaves Place all unable to put a device back")
}

/// Whether the box of `trial` runs hotter than the box of `now`: it loses more of the device
/// margin than [`heat_no_worse`] allows, or needs a cooling pair where `now` needs none.
fn runs_hotter(now: &novo_core::Project, trial: &novo_core::Project, cab: StructureId) -> bool {
    !heat_no_worse(bare_margin(trial, cab), bare_margin(now, cab))
        || (matches!(cooling_for(now, cab), Cooled::Not)
            && !matches!(cooling_for(trial, cab), Cooled::Not))
}

/// [`runs_hotter`] for `candidate` built on a copy of the project. A box that cannot be laid out
/// is not judged on heat.
pub(crate) fn smaller_box_runs_hotter(
    now: &novo_core::Project,
    cab: StructureId,
    candidate: &novo_layout::fit::Candidate,
    template: &novo_layout::enclosure::Enclosure,
) -> bool {
    let mut doc = novo_core::Document::new(now.clone());
    let applied = doc.transact("Fit", |t| {
        crate::build::clear_plan(t, cab)?;
        novo_layout::fit::apply(t, cab, candidate, template)
    });
    applied.is_ok() && runs_hotter(now, &with_door_passage(doc.project(), cab), cab)
}

use novo_core::Opening as HeatOpening;

/// The margin to a device limit an example keeps in its box, K: a closed box with less gets a
/// pair of cooling openings.
const MIN_MARGIN_K: f64 = 3.0;

/// A margin to the device limits, K, at which a smaller box is not a hotter cabinet in any way
/// that matters: it stays well inside every limit.
const COMFORT_MARGIN_K: f64 = 10.0;

/// The most a smaller box may lose of the tightest device margin, K, even where it keeps
/// [`COMFORT_MARGIN_K`].
const MAX_MARGIN_LOSS_K: f64 = 2.0;

/// The heat rule for a denser cabinet against the larger one: the tightest device margin, K, of
/// each. No worse is within half a kelvin; a cabinet that keeps [`COMFORT_MARGIN_K`] may lose up
/// to [`MAX_MARGIN_LOSS_K`]. Without a margin on either side nothing is judged.
pub(crate) fn heat_no_worse(dense: Option<f64>, plain: Option<f64>) -> bool {
    let (Some(a), Some(b)) = (dense, plain) else {
        return true;
    };
    a >= b - 0.5 || (a >= COMFORT_MARGIN_K && a >= b - MAX_MARGIN_LOSS_K)
}

/// What the heat engine says an example cabinet needs.
#[derive(Clone)]
enum Cooled {
    /// Every device keeps the margin in the closed box.
    Not,
    /// Every device keeps the margin with these openings (a fan pair).
    Pair(Vec<HeatOpening>, Box<novo_thermal::model::Scenario>),
    /// The sweep found nothing that gives every device the margin.
    Impossible,
}

/// The smallest margin to a device limit in the scenario, K (`None`: no device has a limit).
pub fn worst_margin(scenario: &novo_thermal::model::Scenario) -> Option<f64> {
    let result = novo_thermal::simulate_steady_with(
        scenario,
        novo_thermal::Options {
            bands: false,
            advice: false,
        },
    )
    .ok()?;
    result
        .devices
        .iter()
        .filter_map(|d| d.margin_k)
        .reduce(f64::min)
}

/// The heat scenario of an example cabinet as it ships: the bare box, or the box with the cooling
/// pair that `plan_cabinet` stored for it (what the Heat panel shows once it loads the vents).
pub fn cooled_scenario(
    project: &novo_core::Project,
    cab: StructureId,
) -> Option<novo_thermal::model::Scenario> {
    match cooling_for(project, cab) {
        Cooled::Pair(_, scenario) => Some(*scenario),
        _ => novo_thermal::bridge::scenario_from_project(
            project,
            cab,
            &novo_thermal::bridge::BridgeOptions::default(),
        )
        .ok()
        .map(|b| b.scenario),
    }
}

fn cooling_for(project: &novo_core::Project, cab: StructureId) -> Cooled {
    let Ok(bridge) = novo_thermal::bridge::scenario_from_project(
        project,
        cab,
        &novo_thermal::bridge::BridgeOptions::default(),
    ) else {
        return Cooled::Not;
    };
    let bare = bridge.scenario;
    // The answer is a pure function of the scenario and costs seconds per cabinet: a fine-grid
    // solve of the bare box (3 to 4 s on a drive section), and for a hot one a sweep (7 to 12 s).
    // Sections with the same parts, and every later build of the same example in this process
    // (the gates build each example several times), reuse it, "no cooling needed" included. The
    // key leaves out the device ids, which differ from section to section, so CAB2 and CAB3 with
    // the same parts share one answer.
    use std::sync::{LazyLock, Mutex};
    static MEMO: LazyLock<Mutex<std::collections::HashMap<u64, Cooled>>> =
        LazyLock::new(Default::default);
    let key = {
        let mut anonymous = bare.clone();
        for (i, d) in anonymous.devices.iter_mut().enumerate() {
            d.id = i as u64;
        }
        let text = format!("{anonymous:?}");
        text.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        }) ^ (text.len() as u64).rotate_left(32)
    };
    if let Some(hit) = MEMO.lock().ok().and_then(|m| m.get(&key).cloned()) {
        return match hit {
            // The pair only adds vents and fans: put them on this cabinet's own scenario, so the
            // device ids are its own.
            Cooled::Pair(openings, found) => {
                let mut own = bare;
                own.vents = found.vents;
                own.fans = found.fans;
                Cooled::Pair(openings, Box::new(own))
            }
            other => other,
        };
    }
    let result = match disk_cache::read(key) {
        Some(stored) => stored.into_cooled(&bare),
        None => {
            let fresh = if worst_margin(&bare).is_none_or(|m| m >= MIN_MARGIN_K) {
                Cooled::Not
            } else {
                sweep_for(&bare)
            };
            disk_cache::write(key, &fresh);
            fresh
        }
    };
    if let Ok(mut m) = MEMO.lock() {
        m.insert(key, result.clone());
    }
    result
}

/// The cooling answers on disk, shared by the processes of one test run. Nextest runs every test in
/// its own process, and every test that builds the examples asked the same few seconds-long
/// questions again (the answer is a pure function of the scenario, see `cooling_for`). Off unless
/// `KOPERCAD_EXAMPLE_CACHE` names a folder (CI sets it); an entry is only read by the same
/// executable (size and modified time in the file name), so a change of the solver can never
/// serve an old answer. Any trouble with the folder means no cache, never a failure.
mod disk_cache {
    use super::Cooled;
    use novo_core::Opening;
    use novo_thermal::model::{Fan, Scenario, Vent};
    use serde::{Deserialize, Serialize};

    #[derive(Serialize, Deserialize)]
    pub enum Stored {
        Not,
        Pair(Vec<Opening>, Vec<Vent>, Vec<Fan>),
        Impossible,
    }

    impl Stored {
        pub fn into_cooled(self, bare: &Scenario) -> Cooled {
            match self {
                Stored::Not => Cooled::Not,
                Stored::Impossible => Cooled::Impossible,
                Stored::Pair(openings, vents, fans) => {
                    let mut own = bare.clone();
                    own.vents = vents;
                    own.fans = fans;
                    Cooled::Pair(openings, Box::new(own))
                }
            }
        }
    }

    fn file(key: u64) -> Option<std::path::PathBuf> {
        let dir = std::path::PathBuf::from(std::env::var_os("KOPERCAD_EXAMPLE_CACHE")?);
        let meta = std::fs::metadata(std::env::current_exe().ok()?).ok()?;
        let stamp = meta
            .modified()
            .ok()?
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_nanos();
        std::fs::create_dir_all(&dir).ok()?;
        Some(dir.join(format!("cooling-{}-{stamp}-{key:016x}.json", meta.len())))
    }

    pub fn read(key: u64) -> Option<Stored> {
        serde_json::from_slice(&std::fs::read(file(key)?).ok()?).ok()
    }

    pub fn write(key: u64, cooled: &Cooled) {
        let stored = match cooled {
            Cooled::Not => Stored::Not,
            Cooled::Impossible => Stored::Impossible,
            Cooled::Pair(openings, found) => {
                Stored::Pair(openings.clone(), found.vents.clone(), found.fans.clone())
            }
        };
        let Some(path) = file(key) else { return };
        let Ok(bytes) = serde_json::to_vec(&stored) else {
            return;
        };
        // Write beside it and rename, so a process that reads at the same time never sees half a file.
        let tmp = path.with_extension(format!("tmp{}", std::process::id()));
        if std::fs::write(&tmp, bytes).is_ok() && std::fs::rename(&tmp, &path).is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use novo_thermal::model::{FanMode, Opening as Hole, Placement};

        /// What is stored comes back bit for bit, so a cached answer is the answer that was computed.
        #[test]
        fn a_stored_pair_comes_back_exactly() {
            let hole = Hole {
                placement: Placement::Front {
                    x_mm: 123.456_789_012_345,
                    y_mm: 0.1 + 0.2,
                },
                width_mm: 120.0,
                height_mm: 1.0 / 3.0,
            };
            let stored = Stored::Pair(
                vec![Opening::default()],
                vec![Vent {
                    opening: hole,
                    free_area_fraction: 0.55,
                }],
                vec![Fan {
                    opening: hole,
                    mode: FanMode::Exhaust,
                    free_flow_m3h: 205.5,
                    max_pressure_pa: 62.0,
                }],
            );
            let text = serde_json::to_string(&stored).unwrap();
            let back: Stored = serde_json::from_str(&text).unwrap();
            let (Stored::Pair(_, v, f), Stored::Pair(_, v2, f2)) = (stored, back) else {
                panic!("a pair")
            };
            assert_eq!((v, f), (v2, f2));
        }
    }
}

/// The fan pair that gives every device of `bare` its margin, found by the quick sweep.
fn sweep_for(bare: &novo_thermal::model::Scenario) -> Cooled {
    use novo_thermal::sweep::{Control, Pairing, Settings, sweep_with};
    let Ok(found) = sweep_with(bare, &Settings::quick(), &Control::default()) else {
        return Cooled::Impossible;
    };
    // A fan pair is preferred over two passive grilles: a crane hall is dusty, and a filter fan
    // keeps the box closed to dust where a grille opens it.
    let mut ranked: Vec<_> = found.best.iter().collect();
    ranked.sort_by_key(|o| o.candidate.pairing == Pairing::VentPair);
    for outcome in ranked {
        // Checked again on the default grid, the one the Heat panel and the gallery test use.
        if worst_margin(&outcome.candidate.apply(bare)).is_some_and(|m| m >= MIN_MARGIN_K) {
            let c = &outcome.candidate;
            return Cooled::Pair(
                vec![heat_opening(&c.inlet, true), heat_opening(&c.outlet, false)],
                Box::new(c.apply(bare)),
            );
        }
    }
    Cooled::Impossible
}

/// The stored opening for one piece of a sweep candidate (the same entry the Heat panel's
/// "Add" makes): an inlet fan is a filter fan, an outlet fan an exhaust fan, no fan a grille.
fn heat_opening(piece: &novo_thermal::sweep::Piece, inlet: bool) -> HeatOpening {
    use novo_core::{HeatWall, OpeningKind};
    use novo_thermal::model::Placement;
    let o = &piece.opening;
    let (wall, u, v) = match o.placement {
        Placement::Top { x_mm } => (HeatWall::Top, x_mm, 0.0),
        Placement::Bottom { x_mm } => (HeatWall::Bottom, x_mm, 0.0),
        Placement::Left { y_mm } => (HeatWall::Left, y_mm, 0.0),
        Placement::Right { y_mm } => (HeatWall::Right, y_mm, 0.0),
        Placement::Front { x_mm, y_mm } => (HeatWall::Door, x_mm, y_mm),
    };
    let mut out = HeatOpening {
        wall,
        u_mm: u,
        v_mm: v,
        width_mm: o.width_mm,
        height_mm: o.height_mm,
        ..HeatOpening::default()
    };
    match piece.fan_flow_m3h {
        Some(flow) => {
            out.kind = if inlet {
                OpeningKind::FilterFan
            } else {
                OpeningKind::Fan
            };
            out.exhaust = !inlet;
            out.flow_m3h = flow;
        }
        None => out.kind = OpeningKind::Grille,
    }
    out
}

/// One illustrative safety function so Check > Safety functions and the
/// sheets export have something to show: the stop button and the motor
/// contactor of the starter. The reliability values are typed in as
/// illustrative numbers, not taken from a datasheet, and the function says so.
fn add_safety_function(tx: &mut Tx<'_>) -> ModelResult<()> {
    use novo_checks::safety::{Basis, Block, PartRef, Role, SafetyFunction, encode};
    let part = |name: &str, device: &str, b10d: f64| PartRef {
        name: name.into(),
        device: Some(device.into()),
        basis: Basis::B10d,
        value: Some(b10d),
        response_ms: None,
    };
    let mut f = SafetyFunction::new("Motor stop, ordinary stop not e-stop (illustrative values)");
    f.kind = "other".into();
    f.blocks = vec![
        Block {
            category: "1".into(),
            dc_percent: 0.0,
            ccf: 0,
            channel1: vec![part("Stop button", "=A1+CAB-S0", 150_000.0)],
            ..Block::new(Role::Sensor, "Stop")
        },
        Block {
            category: "1".into(),
            dc_percent: 0.0,
            ccf: 0,
            channel1: vec![part("Motor contactor", "=A1+CAB-K1", 1_300_000.0)],
            ..Block::new(Role::Actuator, "Motor contactor")
        },
    ];
    novo_checks::standards::set_info_property(tx, novo_checks::safety::FUNCTIONS_KEY, encode(&[f]))
}

/// True when every wire between placed devices has a duct to run in and no duct is overfull or
/// crosses a device: what Check reports as a wire without duct.
/// Like [`routes_clean`], for the plate of `cab` only: the other sections of a multi-section
/// cabinet are planned one after the other.
pub(crate) fn routes_clean_for(project: &novo_core::Project, cab: StructureId) -> bool {
    routes_clean_where(project, |id| id == cab, true, false)
}

/// Like `routes_clean_for`, but a duct a few percent over its limit does not count, also when this
/// is the last section planned: the line-up build puts a section whose duct is still over the exact
/// limit into the next larger box once every section is placed (68-motor line-up, section +CAB10).
pub(crate) fn routes_clean_while_planning(project: &novo_core::Project, cab: StructureId) -> bool {
    routes_clean_where(project, |id| id == cab, true, true)
}

/// True when a duct of the plate of `cab` carries more than its fill limit (exact, no slack):
/// meant for a line-up with every section placed.
pub(crate) fn ducts_overfull(project: &novo_core::Project, cab: StructureId) -> bool {
    use novo_routing::Problem as P;
    let rules = novo_routing::WireRules::of(project).routing;
    let routed = novo_routing::model::route_connections(
        project,
        &novo_routing::model::wire_connections(project),
        &rules,
    );
    routed
        .plans
        .iter()
        .filter(|(id, _)| *id == cab)
        .any(|(_, plan)| {
            plan.problems
                .iter()
                .any(|p| matches!(p, P::OverfullDuct { ratio, .. } if *ratio > 1.0))
        })
}

fn routes_clean_without_way_round(project: &novo_core::Project, cab: StructureId) -> bool {
    routes_clean_where(project, |id| id == cab, false, false)
}

/// How far past its limit a duct may be while an example is sized. The sections of an example are
/// planned one after the other, and while the later ones are not placed their wires to this one
/// are routed to its cabinet entry, which crowds the ducts more than the finished line-up does (a
/// duct at 104 percent while sized came out at 65 percent). The checks still judge the finished
/// example against the exact limit.
const DUCT_FILL_SLACK: f64 = 1.05;

fn routes_clean_where(
    project: &novo_core::Project,
    only: impl Fn(StructureId) -> bool,
    way_round: bool,
    planning: bool,
) -> bool {
    use novo_routing::Problem as P;
    let mut rules = novo_routing::WireRules::of(project).routing;
    rules.way_round = way_round;
    let routed = novo_routing::model::route_connections(
        project,
        &novo_routing::model::wire_connections(project),
        &rules,
    );
    // The slack is only for a line-up that is still being planned: with every part placed the
    // exact limit holds (the entries added afterwards fill the ducts further).
    let unfinished = routed.plans.iter().any(|(id, _)| {
        !only(*id) && {
            let Some(layout) = load(project, *id) else {
                return true;
            };
            let placed: std::collections::BTreeSet<u64> =
                layout.placements.iter().map(|q| q.id).collect();
            let off = novo_layout::model::off_plate_devices(project, *id);
            novo_layout::model::belonging(project, *id)
                .into_iter()
                .any(|d| !off.contains(&d.id.raw()) && !placed.contains(&d.id.raw()))
        }
    });
    let slack = if unfinished || planning {
        DUCT_FILL_SLACK
    } else {
        1.0
    };
    routed
        .plans
        .iter()
        .filter(|(id, _)| only(*id))
        .all(|(_, plan)| {
            plan.problems.iter().all(|p| {
                !matches!(p, P::FreeAir { .. } | P::StubThroughDevice { .. })
                    && !matches!(p, P::OverfullDuct { ratio, .. } if *ratio > slack)
            })
        })
}

#[cfg(test)]
mod size_floor_tests {
    use super::*;

    /// A size found by a trial (the pilots still on the plate) is a floor: where the cabinet does
    /// not work in it, a larger one is taken. An own choice stays what it is.
    #[test]
    fn a_floor_size_that_does_not_work_gives_way_to_a_larger_one() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let spec = crate::all_examples(&root)
            .into_iter()
            .find(|s| s.id == "plc-cabinet")
            .expect("shipped");
        let mut doc = novo_core::Document::default();
        (spec.build)(&mut doc).expect("builds");
        let tag = novo_core::DeviceTag::parse(spec.cabinet.expect("has one")).expect("a tag");
        let cab = doc
            .project()
            .structures()
            .find(|s| s.tag == tag)
            .expect("there")
            .id;
        let mut sizes = novo_layout::sizing::starter_sizes();
        sizes.sort_by(|a, b| a.plate_area().total_cmp(&b.plate_area()));
        let small = sizes[0].name.clone();
        let take = |or_larger: bool| {
            let mut trial = novo_core::Document::new(doc.project().clone());
            let mut got = None;
            trial
                .transact("Size", |t| {
                    crate::build::clear_plan(t, cab)?;
                    got =
                        size_cabinet(t, cab, &Default::default(), Some(&small), or_larger, false)?;
                    Ok(())
                })
                .expect("planned");
            (got, trial.project().clone())
        };
        let (own, _) = take(false);
        assert_eq!(own.as_deref(), Some(small.as_str()));
        let (floor, project) = take(true);
        assert_ne!(floor.as_deref(), Some(small.as_str()));
        assert!(routes_clean_while_planning(&project, cab));
    }
}

#[cfg(test)]
mod heat_rule_tests {
    use super::heat_no_worse;

    #[test]
    fn a_margin_within_half_a_kelvin_is_no_worse() {
        assert!(heat_no_worse(Some(4.6), Some(5.0)));
        assert!(!heat_no_worse(Some(4.4), Some(5.0)));
    }

    #[test]
    fn a_comfortable_margin_may_lose_up_to_two_kelvin_and_no_more() {
        // motor-starter: 11.0 K against 12.9 K is accepted.
        assert!(heat_no_worse(Some(11.0), Some(12.9)));
        // Exactly the cap is accepted, a hair past it is not.
        assert!(heat_no_worse(Some(10.5), Some(12.5)));
        assert!(!heat_no_worse(Some(10.4), Some(12.5)));
        // A margin below the comfort floor gets no allowance: bottle-filling-line, 4.2 against 7.0.
        assert!(!heat_no_worse(Some(4.2), Some(7.0)));
        // 9.3 against 11.2 is within the cap but under the floor.
        assert!(!heat_no_worse(Some(9.3), Some(11.2)));
        // A big loss is refused even from a large margin: 12.0 against 20.0.
        assert!(!heat_no_worse(Some(12.0), Some(20.0)));
    }

    #[test]
    fn nothing_is_judged_without_a_margin() {
        assert!(heat_no_worse(None, Some(5.0)));
        assert!(heat_no_worse(Some(5.0), None));
    }
}
