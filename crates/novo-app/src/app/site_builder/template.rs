//! Site templates. The first three are empty skeletons: the rooms and halls of a kind of plant,
//! ready for machines. The industry templates come with core stand-in machines placed, powered,
//! controlled, stopped and joined along the process, as a starting point to change.

use novo_site::model::safety::{Actuation, FunctionKind, ResetKind, SafeAction, StopCategory};
use novo_site::model::{AreaKind, InstanceId, PortRef, Rect, Site};

use super::logic::{Entry, link, place};

/// Name, code, kind, outline (x, y, width, height in mm).
type Room = (&'static str, &'static str, AreaKind, (f64, f64, f64, f64));

pub(in crate::app) struct Template {
    pub name: &'static str,
    pub rooms: &'static [Room],
    /// Core module, name, centre (x, y in mm).
    pub machines: &'static [(&'static str, &'static str, f64, f64)],
    /// Product or fluid path: machine numbers in `machines`, joined outlet to inlet.
    pub path: &'static [(usize, usize)],
}

pub(in crate::app) const TEMPLATES: &[Template] = &[
    Template {
        name: "Control room and MCC room",
        rooms: &[
            (
                "Control room",
                "CR",
                AreaKind::ControlRoom,
                (0.0, 0.0, 6000.0, 5000.0),
            ),
            (
                "MCC room",
                "MCC",
                AreaKind::MccRoom,
                (7000.0, 0.0, 6000.0, 5000.0),
            ),
        ],
        machines: &[],
        path: &[],
    },
    Template {
        name: "Process site",
        rooms: &[
            (
                "Control room",
                "CR",
                AreaKind::ControlRoom,
                (0.0, 0.0, 6000.0, 5000.0),
            ),
            (
                "MCC room",
                "MCC",
                AreaKind::MccRoom,
                (0.0, 6000.0, 6000.0, 5000.0),
            ),
            (
                "Process hall",
                "PH",
                AreaKind::ProcessHall,
                (7000.0, 0.0, 18000.0, 11000.0),
            ),
            (
                "Tank yard",
                "TY",
                AreaKind::Yard,
                (26000.0, 0.0, 12000.0, 11000.0),
            ),
        ],
        machines: &[],
        path: &[],
    },
    Template {
        name: "Line and crane",
        rooms: &[
            (
                "Control room",
                "CR",
                AreaKind::ControlRoom,
                (0.0, 0.0, 6000.0, 5000.0),
            ),
            (
                "MCC room",
                "MCC",
                AreaKind::MccRoom,
                (0.0, 6000.0, 6000.0, 5000.0),
            ),
            (
                "Production hall",
                "PR",
                AreaKind::ProcessHall,
                (7000.0, 0.0, 20000.0, 11000.0),
            ),
            (
                "Warehouse",
                "WH",
                AreaKind::Warehouse,
                (28000.0, 0.0, 14000.0, 11000.0),
            ),
            (
                "Crane bay",
                "CB",
                AreaKind::CraneBay,
                (28000.0, 12000.0, 14000.0, 9000.0),
            ),
        ],
        machines: &[],
        path: &[],
    },
    Template {
        name: "Water treatment works",
        rooms: &[
            (
                "Control room",
                "CR",
                AreaKind::ControlRoom,
                (0.0, 0.0, 7000.0, 9000.0),
            ),
            (
                "Intake",
                "IN",
                AreaKind::ProcessHall,
                (8000.0, 0.0, 9000.0, 9000.0),
            ),
            (
                "Treatment hall",
                "TH",
                AreaKind::ProcessHall,
                (18000.0, 0.0, 14000.0, 9000.0),
            ),
            (
                "Clear water",
                "CW",
                AreaKind::Yard,
                (33000.0, 0.0, 9000.0, 9000.0),
            ),
        ],
        machines: &[
            ("core.board", "Distribution board", 2000.0, 1500.0),
            ("core.plc", "PLC", 2000.0, 4000.0),
            ("core.e-stop", "E-stop", 2000.0, 7000.0),
            ("core.pump", "Intake pump", 10500.0, 2500.0),
            ("core.pump", "Standby intake pump", 10500.0, 6500.0),
            ("core.tank", "Raw water tank", 21000.0, 4500.0),
            ("core.tank", "Filter tank", 28000.0, 4500.0),
            ("core.tank", "Clear water tank", 37500.0, 3000.0),
            ("core.pump", "Distribution pump", 37500.0, 7000.0),
            ("core.hmi", "Operator panel", 5000.0, 7000.0),
            ("core.remote-io", "Remote I/O", 20000.0, 7800.0),
        ],
        path: &[(3, 5), (5, 6), (6, 7)],
    },
    Template {
        name: "Food and drink plant",
        rooms: &[
            (
                "Control room",
                "CR",
                AreaKind::ControlRoom,
                (0.0, 0.0, 7000.0, 9000.0),
            ),
            (
                "Ingredients",
                "IG",
                AreaKind::ProcessHall,
                (8000.0, 0.0, 12000.0, 9000.0),
            ),
            (
                "Filling hall",
                "FH",
                AreaKind::ProcessHall,
                (21000.0, 0.0, 24000.0, 9000.0),
            ),
        ],
        machines: &[
            ("core.board", "Distribution board", 2000.0, 1500.0),
            ("core.plc", "PLC", 2000.0, 4000.0),
            ("core.e-stop", "E-stop", 2000.0, 7000.0),
            ("core.tank", "Ingredient tank", 10500.0, 2500.0),
            ("core.pump", "Transfer pump", 10500.0, 6500.0),
            ("core.tank", "Mixing tank", 16500.0, 4500.0),
            ("core.belt", "Filling conveyor", 24000.0, 4500.0),
            ("core.belt", "Capping conveyor", 30000.0, 4500.0),
            ("core.belt", "Packing conveyor", 36000.0, 4500.0),
            ("core.motor-load", "Palletiser", 42000.0, 4500.0),
            ("core.hmi", "Operator panel", 5000.0, 7000.0),
            ("core.remote-io", "Remote I/O", 23000.0, 7800.0),
        ],
        path: &[(4, 5), (6, 7), (7, 8)],
    },
    Template {
        name: "Distribution warehouse",
        rooms: &[
            (
                "Control room",
                "CR",
                AreaKind::ControlRoom,
                (0.0, 0.0, 7000.0, 9000.0),
            ),
            (
                "Receiving",
                "RC",
                AreaKind::Warehouse,
                (8000.0, 0.0, 12000.0, 9000.0),
            ),
            (
                "Sorting",
                "SO",
                AreaKind::Warehouse,
                (21000.0, 0.0, 18000.0, 9000.0),
            ),
            (
                "Despatch",
                "DP",
                AreaKind::Warehouse,
                (40000.0, 0.0, 12000.0, 9000.0),
            ),
        ],
        machines: &[
            ("core.board", "Distribution board", 2000.0, 1500.0),
            ("core.plc", "PLC", 2000.0, 4000.0),
            ("core.e-stop", "E-stop", 2000.0, 7000.0),
            ("core.belt", "Receiving conveyor", 12000.0, 4500.0),
            ("core.belt", "Infeed conveyor", 18000.0, 4500.0),
            ("core.belt", "Sorting conveyor", 25000.0, 4500.0),
            ("core.motor-load", "Sorter drive", 30000.0, 2000.0),
            ("core.belt", "Accumulation conveyor", 34000.0, 4500.0),
            ("core.belt", "Despatch conveyor", 44000.0, 4500.0),
            ("core.hmi", "Operator panel", 5000.0, 7000.0),
            ("core.remote-io", "Remote I/O", 23000.0, 7800.0),
        ],
        path: &[(3, 4), (4, 5), (5, 7), (7, 8)],
    },
    Template {
        name: "Woodworking shop",
        rooms: &[
            (
                "Control room",
                "CR",
                AreaKind::ControlRoom,
                (0.0, 0.0, 7000.0, 9000.0),
            ),
            (
                "Machine hall",
                "MH",
                AreaKind::ProcessHall,
                (8000.0, 0.0, 18000.0, 9000.0),
            ),
            (
                "Extraction",
                "EX",
                AreaKind::Yard,
                (27000.0, 0.0, 8000.0, 9000.0),
            ),
        ],
        machines: &[
            ("core.board", "Distribution board", 2000.0, 1500.0),
            ("core.plc", "PLC", 2000.0, 4000.0),
            ("core.e-stop", "E-stop", 2000.0, 7000.0),
            ("core.motor-load", "Panel saw", 10500.0, 2500.0),
            ("core.motor-load", "Thicknesser", 15000.0, 2500.0),
            ("core.motor-load", "Belt sander", 20000.0, 2500.0),
            ("core.belt", "Infeed conveyor", 13000.0, 6500.0),
            ("core.belt", "Outfeed conveyor", 21000.0, 6500.0),
            ("core.motor-load", "Dust extraction fan", 31000.0, 4500.0),
            ("core.hmi", "Operator panel", 5000.0, 7000.0),
            ("core.remote-io", "Remote I/O", 10000.0, 8200.0),
        ],
        path: &[(6, 7)],
    },
    Template {
        name: "Recycling plant",
        rooms: &[
            (
                "Control room",
                "CR",
                AreaKind::ControlRoom,
                (0.0, 0.0, 7000.0, 9000.0),
            ),
            (
                "Tipping floor",
                "TF",
                AreaKind::Yard,
                (8000.0, 0.0, 10000.0, 9000.0),
            ),
            (
                "Sorting hall",
                "SH",
                AreaKind::ProcessHall,
                (19000.0, 0.0, 22000.0, 9000.0),
            ),
            (
                "Baling",
                "BL",
                AreaKind::ProcessHall,
                (42000.0, 0.0, 9000.0, 9000.0),
            ),
        ],
        machines: &[
            ("core.board", "Distribution board", 2000.0, 1500.0),
            ("core.plc", "PLC", 2000.0, 4000.0),
            ("core.e-stop", "E-stop", 2000.0, 7000.0),
            ("core.belt", "Feed conveyor", 13000.0, 4500.0),
            ("core.motor-load", "Shredder", 17000.0, 7500.0),
            ("core.belt", "Picking conveyor", 23000.0, 4500.0),
            ("core.motor-load", "Magnet drum", 28000.0, 7500.0),
            ("core.belt", "Sorting conveyor", 30000.0, 4500.0),
            ("core.belt", "Transfer conveyor", 37000.0, 4500.0),
            ("core.motor-load", "Baler", 46000.0, 4500.0),
            ("core.hmi", "Operator panel", 5000.0, 7000.0),
            ("core.remote-io", "Remote I/O", 21000.0, 7800.0),
        ],
        path: &[(3, 5), (5, 7), (7, 8)],
    },
];

/// The most motors one stand-in PLC starts and watches.
const PER_PLC: usize = 6;

/// Fills an empty site with `template`.
pub(in crate::app) fn apply(
    site: &mut Site,
    template: &Template,
    palette: &[Entry],
) -> Result<(), String> {
    if !site.instances.is_empty() || !site.areas.is_empty() {
        return Err("A template is loaded into an empty site".into());
    }
    let entry = |id: &str| {
        palette
            .iter()
            .find(|e| e.snapshot.module_id == id)
            .ok_or_else(|| format!("The machine {id} is not in the palette"))
    };
    for &(name, code, kind, (x, y, w, h)) in template.rooms {
        site.add_area(name, code, kind, None, Some(Rect::new(x, y, w, h)))
            .map_err(|e| e.to_string())?;
    }
    let mut ids = Vec::new();
    for &(module, name, x, y) in template.machines {
        let id = place(site, entry(module)?, x, y, 100.0)?;
        let quiet = matches!(
            module,
            "core.board" | "core.plc" | "core.e-stop" | "core.tank" | "core.hmi" | "core.remote-io"
        );
        let inst = site.instance_mut(id).map_err(|e| e.to_string())?;
        inst.name = name.into();
        inst.needs_estop = !quiet;
        inst.fed_by_mains = module == "core.board";
        ids.push((id, module));
    }
    if ids.is_empty() {
        return Ok(());
    }
    wire(site, template, &ids, entry("core.plc")?)
}

/// Powers, controls, joins and stops the machines of a template.
fn wire(
    site: &mut Site,
    template: &Template,
    ids: &[(InstanceId, &str)],
    plc_entry: &Entry,
) -> Result<(), String> {
    let of = |module: &str| ids.iter().find(|(_, m)| *m == module).map(|(i, _)| *i);
    let (Some(board), Some(first_plc), Some(estop)) =
        (of("core.board"), of("core.plc"), of("core.e-stop"))
    else {
        return Err("A template with machines needs a board, a PLC and an E-stop".into());
    };
    let motors: Vec<InstanceId> = ids
        .iter()
        .filter(|(_, m)| matches!(*m, "core.pump" | "core.belt" | "core.motor-load"))
        .map(|(i, _)| *i)
        .collect();
    let mut plcs = vec![first_plc];
    for n in 1..motors.len().div_ceil(PER_PLC) {
        let id = place(
            site,
            plc_entry,
            5000.0,
            4000.0 + 1500.0 * (n - 1) as f64,
            100.0,
        )?;
        let inst = site.instance_mut(id).map_err(|e| e.to_string())?;
        inst.name = format!("PLC {}", n + 1);
        inst.needs_estop = false;
        plcs.push(id);
    }
    let mut join = |a: (InstanceId, &str), b: (InstanceId, &str)| {
        link(site, PortRef::new(a.0, a.1), PortRef::new(b.0, b.1)).map(|_| ())
    };
    for &m in &motors {
        join((board, "out400"), (m, "supply"))?;
    }
    for &plc in &plcs {
        join((board, "out24"), (plc, "supply"))?;
    }
    for (n, &m) in motors.iter().enumerate() {
        let (plc, ch) = (plcs[n / PER_PLC], n % PER_PLC);
        join((plc, &format!("do{ch}")), (m, "run_cmd"))?;
        join((m, "run_fb"), (plc, &format!("di{ch}")))?;
    }
    join((estop, "status"), (first_plc, "di7"))?;
    for &(id, module) in ids {
        if matches!(module, "core.hmi" | "core.remote-io") {
            join((board, "out24"), (id, "supply"))?;
            join((first_plc, "net"), (id, "net"))?;
        }
    }
    for &(a, b) in template.path {
        let (from, fm) = ids[a];
        let (to, tm) = ids[b];
        let out = if fm == "core.tank" {
            "outlet"
        } else {
            "discharge"
        };
        debug_assert!(matches!(tm, "core.tank" | "core.belt"));
        join((from, out), (to, "inlet"))?;
    }
    let stop = site
        .safety
        .add_function("Site emergency stop", FunctionKind::EmergencyStop);
    if let Some(f) = site.safety.functions.get_mut(&stop) {
        f.sensors = vec![PortRef::new(estop, "chain")];
        f.reset = ResetKind::Manual;
        f.reset_point = Some(PortRef::new(estop, "reset"));
        f.safe_state = "Motors de-energised, brakes applied".into();
        f.actuations = motors
            .into_iter()
            .map(|m| Actuation::new(m, SafeAction::PowerOff, StopCategory::Cat0))
            .collect();
    }
    Ok(())
}
