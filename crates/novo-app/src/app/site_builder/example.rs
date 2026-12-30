//! The warehouse with a crane: a ready site a user can load into an empty builder, then change
//! and generate. With the crane kit installed the crane is the kit's overhead crane, whose
//! schematics Generate draws; without it, a generic motor load stands in and says so.

use novo_site::model::safety::{Actuation, FunctionKind, ResetKind, SafeAction, StopCategory};
use novo_site::model::{AreaKind, InstanceId, LinkKind, PortRef, Rect, Site};
use novo_site::plan::{PlanData, TrayKind};

use super::logic::{Entry, link, place};

const GRID_MM: f64 = 100.0;

/// The crane the example asks for, and what stands in when its kit is not installed.
const CRANE: &str = "crane.overhead";
const STAND_IN: &str = "core.motor-load";

/// Fills an empty site with the warehouse example.
pub(in crate::app) fn warehouse(site: &mut Site, palette: &[Entry]) -> Result<(), String> {
    if !site.instances.is_empty() || !site.areas.is_empty() {
        return Err("The example is loaded into an empty site".into());
    }
    let entry = |id: &str| {
        palette
            .iter()
            .find(|e| e.snapshot.module_id == id)
            .ok_or_else(|| format!("The machine {id} is not in the palette"))
    };
    // The crane bay sits below the hall: a crane's footprint is wide.
    for (name, code, kind, outline) in [
        (
            "Panel",
            "CR",
            AreaKind::ControlRoom,
            (0.0, 0.0, 7500.0, 8000.0),
        ),
        (
            "Hall",
            "WH",
            AreaKind::Warehouse,
            (8000.0, 0.0, 13000.0, 8000.0),
        ),
        (
            "Bay",
            "CB",
            AreaKind::CraneBay,
            (8000.0, 9000.0, 13000.0, 8000.0),
        ),
    ] {
        let (x, y, w, h) = outline;
        site.add_area(name, code, kind, None, Some(Rect::new(x, y, w, h)))
            .map_err(|e| e.to_string())?;
    }
    let mut put = |id: &str, name: &str, x: f64, y: f64| -> Result<InstanceId, String> {
        let id = place(site, entry(id)?, x, y, GRID_MM)?;
        let inst = site.instance_mut(id).map_err(|e| e.to_string())?;
        inst.name = name.into();
        Ok(id)
    };
    let board = put("core.board", "Distribution board", 2000.0, 3800.0)?;
    let plc = put("core.plc", "PLC", 2000.0, 2000.0)?;
    let estop = put("core.e-stop", "E-stop", 2000.0, 5500.0)?;
    let infeed = put("core.belt", "Infeed belt", 10500.0, 2000.0)?;
    let outfeed = put("core.belt", "Outfeed belt", 16500.0, 3500.0)?;
    let palletiser = put(STAND_IN, "Palletiser", 15500.0, 6500.0)?;
    let crane = match entry(CRANE) {
        Ok(_) => put(CRANE, "Bay crane", 14500.0, 13900.0)?,
        Err(_) => put(STAND_IN, "Crane (stand-in)", 14500.0, 13900.0)?,
    };
    site.instance_mut(board)
        .map_err(|e| e.to_string())?
        .fed_by_mains = true;
    for quiet in [plc, estop, board] {
        site.instance_mut(quiet)
            .map_err(|e| e.to_string())?
            .needs_estop = false;
    }

    let mut wire = |a: (InstanceId, &str), b: (InstanceId, &str)| {
        link(site, PortRef::new(a.0, a.1), PortRef::new(b.0, b.1)).map(|_| ())
    };
    for m in [infeed, outfeed, palletiser, crane] {
        wire((board, "out400"), (m, "supply"))?;
    }
    wire((board, "out24"), (plc, "supply"))?;
    wire((plc, "do0"), (infeed, "run_cmd"))?;
    wire((plc, "do1"), (outfeed, "run_cmd"))?;
    wire((plc, "do2"), (palletiser, "run_cmd"))?;
    wire((infeed, "run_fb"), (plc, "di0"))?;
    wire((outfeed, "run_fb"), (plc, "di1"))?;
    wire((estop, "status"), (plc, "di2"))?;
    wire((infeed, "discharge"), (outfeed, "inlet"))?;

    let stop = site
        .safety
        .add_function("Site emergency stop", FunctionKind::EmergencyStop);
    if let Some(f) = site.safety.functions.get_mut(&stop) {
        f.sensors = vec![PortRef::new(estop, "chain")];
        f.reset = ResetKind::Manual;
        f.reset_point = Some(PortRef::new(estop, "reset"));
        f.safe_state = "Motors de-energised, brakes applied".into();
        f.actuations = [infeed, outfeed, palletiser, crane]
            .into_iter()
            .map(|m| Actuation::new(m, SafeAction::PowerOff, StopCategory::Cat0))
            .collect();
    }
    Ok(())
}

/// Pump station with fluid packaging: seed oil from a storage tank through a duplex pump station into a
/// one litre bottle line, a 200 l drum filler and a 1000 l tote filler, filled by volume and by weight.
/// Needs the process pumping and the conveyor kits.
pub(in crate::app) fn pumping_line(site: &mut Site, palette: &[Entry]) -> Result<(), String> {
    if !site.instances.is_empty() || !site.areas.is_empty() {
        return Err("The example needs an empty site".into());
    }
    let entry = |id: &str| {
        palette
            .iter()
            .find(|e| e.snapshot.module_id == id)
            .ok_or_else(|| {
                "Install the process pumping kit and the conveyor and packaging kit from Add-ons first"
                    .to_string()
            })
    };
    // Check the kits before the first change, so a missing one leaves the site empty.
    for id in [
        "tank.process",
        "pump-station.duplex",
        "packaging.filler-oil",
        "packaging.filler-drum",
        "packaging.filler-ibc",
        "conveyor.heavy-roller",
        "conveyor.belt",
        "packaging.labeller",
        "packaging.case-packer",
        "packaging.palletiser",
    ] {
        entry(id)?;
    }
    for (name, code, kind, outline) in [
        (
            "Tank farm",
            "TF",
            AreaKind::Yard,
            (0.0, 0.0, 9000.0, 10000.0),
        ),
        (
            "Panel",
            "CR",
            AreaKind::ControlRoom,
            (0.0, 11000.0, 9000.0, 9000.0),
        ),
        (
            "Hall",
            "PH",
            AreaKind::ProcessHall,
            (10000.0, 0.0, 19000.0, 30000.0),
        ),
    ] {
        let (x, y, w, h) = outline;
        site.add_area(name, code, kind, None, Some(Rect::new(x, y, w, h)))
            .map_err(|e| e.to_string())?;
    }
    let mut put = |id: &str, name: &str, x: f64, y: f64| -> Result<InstanceId, String> {
        let id = place(site, entry(id)?, x, y, GRID_MM)?;
        let inst = site.instance_mut(id).map_err(|e| e.to_string())?;
        inst.name = name.into();
        Ok(id)
    };
    let tank = put("tank.process", "Oil tank", 2000.0, 4000.0)?;
    let pumps = put("pump-station.duplex", "Transfer pumps", 6000.0, 7500.0)?;
    let filler = put("packaging.filler-oil", "Filler", 13000.0, 3000.0)?;
    let belt = put("conveyor.belt", "Conveyor", 18000.0, 3000.0)?;
    let labeller = put("packaging.labeller", "Labeller", 23000.0, 3000.0)?;
    let packer = put("packaging.case-packer", "Case packer", 25000.0, 8500.0)?;
    let palletiser = put("packaging.palletiser", "Palletiser", 18000.0, 12500.0)?;
    let drums = put("packaging.filler-drum", "Drum filler", 14000.0, 20000.0)?;
    let drum_roller = put("conveyor.heavy-roller", "Drum conveyor", 21000.0, 20000.0)?;
    let totes = put("packaging.filler-ibc", "IBC filler", 14000.0, 26000.0)?;
    let tote_roller = put("conveyor.heavy-roller", "Tote conveyor", 21000.0, 26000.0)?;
    let board = put("core.board", "Distribution board", 5500.0, 17000.0)?;
    let bulk = put("core.plc", "Bulk PLC", 2500.0, 18500.0)?;
    let line = put("core.plc", "Line PLC", 2500.0, 13500.0)?;
    let packing = put("core.plc", "Packing PLC", 2500.0, 16000.0)?;
    let estop = put("core.e-stop", "E-stop", 7000.0, 15000.0)?;
    site.instance_mut(board)
        .map_err(|e| e.to_string())?
        .fed_by_mains = true;
    for quiet in [tank, line, packing, bulk, estop, board] {
        site.instance_mut(quiet)
            .map_err(|e| e.to_string())?
            .needs_estop = false;
    }

    let mut wire = |a: (InstanceId, &str), b: (InstanceId, &str)| {
        link(site, PortRef::new(a.0, a.1), PortRef::new(b.0, b.1)).map(|_| ())
    };
    for m in [
        pumps,
        filler,
        belt,
        labeller,
        packer,
        palletiser,
        drums,
        drum_roller,
        totes,
        tote_roller,
    ] {
        wire((board, "out400"), (m, "supply"))?;
    }
    for plc in [bulk, line, packing] {
        wire((board, "out24"), (plc, "supply"))?;
    }
    wire((tank, "outlet"), (pumps, "suction"))?;
    wire((pumps, "outlet"), (filler, "inlet"))?;
    wire((filler, "bottles_out"), (belt, "infeed"))?;
    wire((belt, "discharge"), (labeller, "bottles_in"))?;
    wire((labeller, "bottles_out"), (packer, "bottles_in"))?;
    wire((packer, "cases_out"), (palletiser, "cases_in"))?;
    wire((tank, "level_lo"), (pumps, "level_lo"))?;
    wire((line, "do0"), (pumps, "run_cmd"))?;
    wire((line, "do1"), (filler, "run_cmd"))?;
    wire((line, "do2"), (belt, "run_cmd"))?;
    wire((line, "do3"), (labeller, "run_cmd"))?;
    wire((packing, "do0"), (packer, "run_cmd"))?;
    wire((packing, "do1"), (palletiser, "run_cmd"))?;
    wire((pumps, "fault"), (line, "di0"))?;
    wire((filler, "fault"), (line, "di1"))?;
    wire((belt, "run_fb"), (line, "di2"))?;
    wire((labeller, "fault"), (line, "di3"))?;
    wire((packer, "fault"), (packing, "di0"))?;
    wire((palletiser, "fault"), (packing, "di1"))?;
    wire((estop, "status"), (line, "di4"))?;
    wire((pumps, "outlet"), (drums, "inlet"))?;
    wire((pumps, "outlet"), (totes, "inlet"))?;
    wire((drums, "discharge"), (drum_roller, "infeed"))?;
    wire((totes, "discharge"), (tote_roller, "infeed"))?;
    wire((bulk, "do0"), (drums, "run_cmd"))?;
    wire((bulk, "do1"), (drum_roller, "run_cmd"))?;
    wire((bulk, "do2"), (totes, "run_cmd"))?;
    wire((bulk, "do3"), (tote_roller, "run_cmd"))?;
    wire((drums, "fault"), (bulk, "di0"))?;
    wire((totes, "fault"), (bulk, "di1"))?;
    wire((drums, "weight"), (bulk, "ai0"))?;
    wire((totes, "weight"), (bulk, "ai1"))?;

    let stop = site
        .safety
        .add_function("Line emergency stop", FunctionKind::EmergencyStop);
    if let Some(f) = site.safety.functions.get_mut(&stop) {
        f.sensors = vec![PortRef::new(estop, "chain")];
        f.reset = ResetKind::Manual;
        f.reset_point = Some(PortRef::new(estop, "reset"));
        f.reset_point = Some(PortRef::new(estop, "reset"));
        f.safe_state = "Motors de-energised, filling valves closed".into();
        f.actuations = [
            pumps,
            filler,
            belt,
            labeller,
            packer,
            palletiser,
            drums,
            drum_roller,
            totes,
            tote_roller,
        ]
        .into_iter()
        .map(|m| Actuation::new(m, SafeAction::PowerOff, StopCategory::Cat0))
        .collect();
    }
    Ok(())
}

/// Water treatment and packaging: an intake booster set feeds a treatment skid, a second set lifts the water to the filler, which fills one litre
/// water bottles; two motor control centres feed the drives. Needs the process pumping, conveyor and
/// MCC kits.
pub(in crate::app) fn water_bottling(site: &mut Site, palette: &[Entry]) -> Result<(), String> {
    if !site.instances.is_empty() || !site.areas.is_empty() {
        return Err("The example needs an empty site".into());
    }
    let entry = |id: &str| {
        palette
            .iter()
            .find(|e| e.snapshot.module_id == id)
            .ok_or_else(|| {
                "Install the process pumping, conveyor and packaging, and MCC kits from Add-ons first"
                    .to_string()
            })
    };
    // Check the kits before the first change, so a missing one leaves the site empty.
    for id in [
        "pump-station.booster",
        "water-treatment.unit",
        "packaging.filler-water",
        "conveyor.belt",
        "packaging.labeller",
        "packaging.case-packer",
        "packaging.palletiser",
        "mcc.lineup",
    ] {
        entry(id)?;
    }
    for (name, code, kind, outline) in [
        ("Intake", "IN", AreaKind::Yard, (0.0, 0.0, 13000.0, 10000.0)),
        (
            "Water",
            "WT",
            AreaKind::ProcessHall,
            (14000.0, 0.0, 15000.0, 10000.0),
        ),
        (
            "Filling",
            "FH",
            AreaKind::ProcessHall,
            (14000.0, 11000.0, 15000.0, 21000.0),
        ),
        (
            "MCC",
            "MR",
            AreaKind::MccRoom,
            (0.0, 11000.0, 13000.0, 11000.0),
        ),
        (
            "Panel",
            "CR",
            AreaKind::ControlRoom,
            (0.0, 23000.0, 13000.0, 9000.0),
        ),
    ] {
        let (x, y, w, h) = outline;
        site.add_area(name, code, kind, None, Some(Rect::new(x, y, w, h)))
            .map_err(|e| e.to_string())?;
    }
    let mut put = |id: &str, name: &str, x: f64, y: f64| -> Result<InstanceId, String> {
        let id = place(site, entry(id)?, x, y, GRID_MM)?;
        let inst = site.instance_mut(id).map_err(|e| e.to_string())?;
        inst.name = name.into();
        Ok(id)
    };
    let booster = put("pump-station.booster", "Intake pumps", 6000.0, 5500.0)?;
    let treatment = put("water-treatment.unit", "Water treatment", 21500.0, 5500.0)?;
    // The skid delivers 1.5 bar and the filler needs 2 bar, so a second booster set lifts it.
    let lift = put("pump-station.booster", "Filling pumps", 26500.0, 5500.0)?;
    let filler = put("packaging.filler-water", "Filler", 18000.0, 15000.0)?;
    let belt = put("conveyor.belt", "Conveyor", 25000.0, 17500.0)?;
    let labeller = put("packaging.labeller", "Labeller", 18000.0, 21000.0)?;
    let packer = put("packaging.case-packer", "Case packer", 25000.0, 24500.0)?;
    let palletiser = put("packaging.palletiser", "Palletiser", 18500.0, 28500.0)?;
    let water_mcc = put("mcc.lineup", "Water MCC", 5000.0, 14500.0)?;
    let line_mcc = put("mcc.lineup", "Filling MCC", 5000.0, 19000.0)?;
    let control = put("core.board", "Main board", 6000.0, 27000.0)?;
    let water_plc = put("core.plc", "Water PLC", 3500.0, 26000.0)?;
    let line_plc = put("core.plc", "Line PLC", 3500.0, 29500.0)?;
    let estop = put("core.e-stop", "E-stop", 10000.0, 28000.0)?;
    for quiet in [water_mcc, line_mcc, water_plc, line_plc, estop, control] {
        site.instance_mut(quiet)
            .map_err(|e| e.to_string())?
            .needs_estop = false;
    }

    site.instance_mut(control)
        .map_err(|e| e.to_string())?
        .fed_by_mains = true;

    let mut wire = |a: (InstanceId, &str), b: (InstanceId, &str)| {
        link(site, PortRef::new(a.0, a.1), PortRef::new(b.0, b.1)).map(|_| ())
    };
    wire((water_mcc, "feeder_star_delta"), (treatment, "supply"))?;
    wire((line_mcc, "feeder_drive"), (filler, "supply"))?;
    wire((line_mcc, "feeder_dol"), (belt, "supply"))?;
    // The pumps and the machines with a cabinet of their own are larger than an MCC feeder.
    for machine in [booster, lift, labeller, packer, palletiser] {
        wire((control, "out400"), (machine, "supply"))?;
    }
    wire((control, "out400"), (water_mcc, "supply"))?;
    wire((control, "out400"), (line_mcc, "supply"))?;
    wire((control, "out24"), (water_plc, "supply"))?;
    wire((control, "out24"), (line_plc, "supply"))?;
    wire((booster, "outlet"), (treatment, "raw_in"))?;
    wire((treatment, "treated_out"), (lift, "inlet"))?;
    wire((lift, "outlet"), (filler, "inlet"))?;
    wire((filler, "discharge"), (belt, "infeed"))?;
    wire((belt, "discharge"), (labeller, "bottles_in"))?;
    wire((labeller, "bottles_out"), (packer, "bottles_in"))?;
    wire((packer, "cases_out"), (palletiser, "cases_in"))?;
    wire((water_plc, "do0"), (booster, "run_cmd"))?;
    wire((water_plc, "do1"), (treatment, "run_cmd"))?;
    wire((line_plc, "do0"), (filler, "run_cmd"))?;
    wire((line_plc, "do1"), (belt, "run_cmd"))?;
    wire((line_plc, "do2"), (labeller, "run_cmd"))?;
    wire((line_plc, "do3"), (packer, "run_cmd"))?;
    wire((water_plc, "do2"), (palletiser, "run_cmd"))?;
    wire((water_plc, "do3"), (lift, "run_cmd"))?;
    wire((booster, "fault"), (water_plc, "di0"))?;
    wire((lift, "fault"), (water_plc, "di3"))?;
    wire((treatment, "fault"), (water_plc, "di1"))?;
    wire((treatment, "flow_pv"), (water_plc, "ai0"))?;
    wire((palletiser, "fault"), (water_plc, "di2"))?;
    wire((filler, "fault"), (line_plc, "di0"))?;
    wire((belt, "run_fb"), (line_plc, "di1"))?;
    wire((labeller, "fault"), (line_plc, "di2"))?;
    wire((packer, "fault"), (line_plc, "di3"))?;
    wire((estop, "status"), (line_plc, "di4"))?;

    let stop = site
        .safety
        .add_function("Plant emergency stop", FunctionKind::EmergencyStop);
    if let Some(f) = site.safety.functions.get_mut(&stop) {
        f.sensors = vec![PortRef::new(estop, "chain")];
        f.reset = ResetKind::Manual;
        f.reset_point = Some(PortRef::new(estop, "reset"));
        f.reset_point = Some(PortRef::new(estop, "reset"));
        f.safe_state = "Motors de-energised, valves closed".into();
        f.actuations = [
            booster, treatment, lift, filler, belt, labeller, packer, palletiser,
        ]
        .into_iter()
        .map(|m| Actuation::new(m, SafeAction::PowerOff, StopCategory::Cat0))
        .collect();
    }
    Ok(())
}

/// The cable trays and pipe corridors of an example: a spine through the machines with a branch to
/// each one, so every link has a route and its length is measured along it. Sections are generous
/// planning values.
pub(in crate::app) fn routes(site: &Site) -> PlanData {
    let mut plan = PlanData::default();
    let centres: Vec<(f64, f64)> = site
        .instances
        .values()
        .map(|i| {
            let r = i.footprint();
            (r.x + r.w / 2.0, r.y + r.h / 2.0)
        })
        .collect();
    if centres.is_empty() {
        return plan;
    }
    let mut xs: Vec<f64> = centres.iter().map(|c| c.0).collect();
    xs.sort_by(f64::total_cmp);
    let spine = xs[xs.len() / 2];
    let low = centres.iter().map(|c| c.1).fold(f64::MAX, f64::min);
    let high = centres.iter().map(|c| c.1).fold(f64::MIN, f64::max);
    let process = site.links.values().any(|l| l.kind == LinkKind::Process);
    // (name, kind, sideways offset of the spine, section of the spine, of a branch)
    let mut runs = vec![("Cable tray", TrayKind::Tray, 0.0, 200_000.0, 60_000.0)];
    if process {
        runs.push((
            "Pipe corridor",
            TrayKind::PipeCorridor,
            700.0,
            400_000.0,
            100_000.0,
        ));
    }
    for (name, kind, offset, main, branch) in runs {
        let x = spine + offset;
        if high - low >= 1.0 {
            plan.add_tray(name, kind, vec![(x, low), (x, high)], main, true)
                .expect("the spine has two distinct points");
        }
        for (i, &(cx, cy)) in centres.iter().enumerate() {
            if (cx - x).abs() >= 1.0 {
                let n = format!("{name} branch {}", i + 1);
                plan.add_tray(&n, kind, vec![(x, cy), (cx, cy)], branch, true)
                    .expect("a branch has two distinct points");
            }
        }
    }
    plan
}
