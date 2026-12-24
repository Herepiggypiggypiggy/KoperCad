//! The warehouse with a crane: a ready site a user can load into an empty builder, then change
//! and generate. With the crane kit installed the crane is the kit's overhead crane, whose
//! schematics Generate draws; without it, a generic motor load stands in and says so.

use novo_site::model::safety::{Actuation, FunctionKind, ResetKind, SafeAction, StopCategory};
use novo_site::model::{AreaKind, InstanceId, PortRef, Rect, Site};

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
    let plc = put("core.plc", "PLC", 2000.0, 2000.0)?;
    let estop = put("core.e-stop", "E-stop", 2000.0, 5500.0)?;
    let infeed = put("core.belt", "Infeed belt", 10500.0, 2000.0)?;
    let outfeed = put("core.belt", "Outfeed belt", 16500.0, 3500.0)?;
    let palletiser = put(STAND_IN, "Palletiser", 15500.0, 6500.0)?;
    let crane = match entry(CRANE) {
        Ok(_) => put(CRANE, "Bay crane", 14500.0, 13900.0)?,
        Err(_) => put(STAND_IN, "Crane (stand-in)", 14500.0, 13900.0)?,
    };
    for quiet in [plc, estop] {
        site.instance_mut(quiet)
            .map_err(|e| e.to_string())?
            .needs_estop = false;
    }

    let mut wire = |a: (InstanceId, &str), b: (InstanceId, &str)| {
        link(site, PortRef::new(a.0, a.1), PortRef::new(b.0, b.1)).map(|_| ())
    };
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
        f.safe_state = "Motors de-energised, brakes applied".into();
        f.actuations = [infeed, outfeed, palletiser, crane]
            .into_iter()
            .map(|m| Actuation::new(m, SafeAction::PowerOff, StopCategory::Cat0))
            .collect();
    }
    Ok(())
}

/// Pump station with fluid packaging: seed oil from a storage tank through a duplex pump station into a
/// one litre bottle line. Needs the process pumping and the conveyor kits.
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
            (0.0, 0.0, 9000.0, 9000.0),
        ),
        (
            "Panel",
            "CR",
            AreaKind::ControlRoom,
            (0.0, 10000.0, 9000.0, 6000.0),
        ),
        (
            "Hall",
            "PH",
            AreaKind::ProcessHall,
            (10000.0, 0.0, 19000.0, 16000.0),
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
    let tank = put("tank.process", "Oil tank", 2000.0, 3000.0)?;
    let pumps = put("pump-station.duplex", "Transfer pumps", 6000.0, 6500.0)?;
    let filler = put("packaging.filler-oil", "Filler", 13000.0, 3000.0)?;
    let belt = put("conveyor.belt", "Conveyor", 18000.0, 3000.0)?;
    let labeller = put("packaging.labeller", "Labeller", 23000.0, 3000.0)?;
    let packer = put("packaging.case-packer", "Case packer", 25000.0, 8500.0)?;
    let palletiser = put("packaging.palletiser", "Palletiser", 18000.0, 12500.0)?;
    let line = put("core.plc", "Line PLC", 2500.0, 12000.0)?;
    let packing = put("core.plc", "Packing PLC", 2500.0, 14500.0)?;
    let estop = put("core.e-stop", "E-stop", 7000.0, 13000.0)?;
    for quiet in [tank, line, packing, estop] {
        site.instance_mut(quiet)
            .map_err(|e| e.to_string())?
            .needs_estop = false;
    }

    let mut wire = |a: (InstanceId, &str), b: (InstanceId, &str)| {
        link(site, PortRef::new(a.0, a.1), PortRef::new(b.0, b.1)).map(|_| ())
    };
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

    let stop = site
        .safety
        .add_function("Line emergency stop", FunctionKind::EmergencyStop);
    if let Some(f) = site.safety.functions.get_mut(&stop) {
        f.sensors = vec![PortRef::new(estop, "chain")];
        f.reset = ResetKind::Manual;
        f.safe_state = "Motors de-energised, filling valves closed".into();
        f.actuations = [pumps, filler, belt, labeller, packer, palletiser]
            .into_iter()
            .map(|m| Actuation::new(m, SafeAction::PowerOff, StopCategory::Cat0))
            .collect();
    }
    Ok(())
}
