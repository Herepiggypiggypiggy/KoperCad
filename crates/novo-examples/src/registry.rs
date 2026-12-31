//! Every shipped example and template as a gate-runner spec (`gates`), so
//! `kopercad-cli example verify | inventory | scorecard` builds them exactly as the app does.
//!
//! The command ids are the ones File > Templates and examples and the command palette use.

use crate::gates::{BuildFn, ExampleSpec, Kind};
use novo_core::Document;

use crate::gallery::template::plants::{Plant, PlantOptions, build_plant_template_on};
use crate::gallery::{self as example, EXAMPLE_NAME};

/// A builder that is a plain function.
type BuildPlain = fn(&mut Document) -> Result<(), String>;

/// A fixed issue date, so the template cover pages (and so the project JSON) do not depend on today.
const ISSUE_DATE: &str = "2026-01-01";

fn plain<T>(r: novo_core::Result<T>) -> Result<(), String> {
    r.map(|_| ()).map_err(|e| e.to_string())
}

fn starter(doc: &mut Document) -> Result<(), String> {
    plain(example::build_example(doc))
}
fn emc(doc: &mut Document) -> Result<(), String> {
    plain(crate::gallery::emc_demo::build_emc_example(doc))
}
fn mcc(doc: &mut Document) -> Result<(), String> {
    plain(example::mcc::build_mcc_example(doc))
}
fn plc(doc: &mut Document) -> Result<(), String> {
    plain(example::plc::build_plc_example(doc))
}
fn pump(doc: &mut Document) -> Result<(), String> {
    plain(example::pump::build_pump_example(doc))
}
fn site(doc: &mut Document) -> Result<(), String> {
    plain(example::site::build_site_example(doc))
}
fn process_site(doc: &mut Document) -> Result<(), String> {
    plain(example::process_site::build_process_site_example(doc))
}
fn door(doc: &mut Document) -> Result<(), String> {
    plain(example::door::build_door_example(doc))
}
fn live_demo(doc: &mut Document) -> Result<(), String> {
    plain(example::live_demo::build_live_demo_example(doc))
}
fn estop_machine(doc: &mut Document) -> Result<(), String> {
    plain(example::estop_machine::build_estop_machine_example(doc))
}
fn hoist_basic(doc: &mut Document) -> Result<(), String> {
    plain(example::hoist_basic::build_hoist_basic_example(doc))
}
fn conveyor(doc: &mut Document) -> Result<(), String> {
    plain(example::conveyor::build_conveyor_example(doc))
}
fn filling(doc: &mut Document) -> Result<(), String> {
    plain(example::filling::build_filling_example(doc))
}
fn ventilation(doc: &mut Document) -> Result<(), String> {
    plain(example::ventilation::build_ventilation_example(doc))
}
fn water(doc: &mut Document) -> Result<(), String> {
    plain(example::water::build_water_example(doc))
}
fn hall(doc: &mut Document) -> Result<(), String> {
    plain(example::hall::build_hall_example(doc))
}
fn pump_template(doc: &mut Document) -> Result<(), String> {
    plain(build_plant_template_on(
        doc,
        ISSUE_DATE,
        PlantOptions::new(Plant::PumpStation),
    ))
}
fn mcc_template(doc: &mut Document) -> Result<(), String> {
    plain(build_plant_template_on(
        doc,
        ISSUE_DATE,
        PlantOptions::new(Plant::ControlCentre),
    ))
}

fn palette(command: &str) -> Option<&'static str> {
    Some(match command {
        "file.example_starter" => "Open example: motor starter",
        "file.example_emc" => "Open EMC example",
        "file.example_mcc" => "Open example: motor control centre",
        "file.example_plc" => "Open example: PLC cabinet",
        "file.example_pump" => "Open example: pump station",
        "file.example_door" => "Open example: roller door",
        "file.example_hoist_basic" => "Open example: hoist",
        "file.example_live_demo" => "Open example: demo starter",
        "file.example_estop_machine" => "Open example: safety machine",
        "file.example_conveyor" => "Open example: conveyor line",
        "file.example_filling" => "Open example: bottle filling line",
        "file.example_site" => "Open example: site cabinet",
        "file.example_process_site" => "Open example: process site",
        "file.example_ventilation" => "Open example: ventilation unit",
        "file.example_water" => "Open example: water treatment plant",
        "file.example_hall" => "Open example: production hall MCC",
        _ => return None,
    })
}

/// The twelve examples and three templates, in the Start centre's order, motor starter first.
/// A build that ends with the planning values for the calculation inputs (walk row AC-12).
fn completed(build: BuildPlain) -> BuildFn {
    std::sync::Arc::new(move |doc: &mut Document| {
        build(doc)?;
        doc.transact("Open example", novo_terminals::face_cabinet)
            .map_err(|e| e.to_string())?;
        crate::calc_inputs::complete(doc)
    })
}

pub fn registry() -> Vec<ExampleSpec> {
    let ex = |id, name, cabinet, command: Option<&'static str>, keyword, build: BuildPlain| {
        ExampleSpec {
            id,
            name,
            kind: Kind::Example,
            cabinet,
            command,
            palette: command.and_then(palette),
            keyword,
            build: completed(build),
            dir: None,
        }
    };
    let tpl = |id, name, command: &'static str, keyword, build: BuildPlain| ExampleSpec {
        id,
        name,
        kind: Kind::Template,
        cabinet: None,
        command: Some(command),
        palette: palette(command),
        keyword,
        build: completed(build),
        dir: None,
    };
    vec![
        ex(
            "motor-starter",
            EXAMPLE_NAME,
            Some("+CAB"),
            Some("file.example_starter"),
            "motor starter",
            starter as fn(&mut Document) -> Result<(), String>,
        ),
        ex(
            "roller-door",
            example::door::DOOR_EXAMPLE_NAME,
            Some("+CAB"),
            Some("file.example_door"),
            "roller door",
            door,
        ),
        ex(
            "hoist-basic",
            example::hoist_basic::HOIST_BASIC_EXAMPLE_NAME,
            Some("+CAB"),
            Some("file.example_hoist_basic"),
            "hoist",
            hoist_basic,
        ),
        ex(
            "motor-starter-live",
            example::live_demo::LIVE_DEMO_EXAMPLE_NAME,
            Some("+CAB"),
            Some("file.example_live_demo"),
            "live demo",
            live_demo,
        ),
        ex(
            "estop-machine",
            example::estop_machine::ESTOP_MACHINE_EXAMPLE_NAME,
            Some("+CAB"),
            Some("file.example_estop_machine"),
            "safety machine",
            estop_machine,
        ),
        ex(
            "pump-station",
            example::pump::PUMP_EXAMPLE_NAME,
            Some("+CAB"),
            Some("file.example_pump"),
            "pump station",
            pump,
        ),
        ex(
            "conveyor-line",
            example::conveyor::CONVEYOR_EXAMPLE_NAME,
            Some("+CAB"),
            Some("file.example_conveyor"),
            "conveyor",
            conveyor,
        ),
        ex(
            "bottle-filling-line",
            example::filling::FILLING_EXAMPLE_NAME,
            Some("+CAB"),
            Some("file.example_filling"),
            "bottle filling",
            filling,
        ),
        ex(
            "ventilation-unit",
            example::ventilation::VENTILATION_EXAMPLE_NAME,
            Some("+CAB"),
            Some("file.example_ventilation"),
            "ventilation unit",
            ventilation,
        ),
        ex(
            "water-treatment-plant",
            example::water::WATER_EXAMPLE_NAME,
            Some("+CAB"),
            Some("file.example_water"),
            "water treatment",
            water,
        ),
        ex(
            "production-hall-mcc",
            example::hall::HALL_EXAMPLE_NAME,
            Some("+CAB1"),
            Some("file.example_hall"),
            "production hall",
            hall,
        ),
        ex(
            "plc-cabinet",
            example::plc::PLC_EXAMPLE_NAME,
            Some("+CAB"),
            Some("file.example_plc"),
            "plc cabinet",
            plc,
        ),
        ex(
            "motor-control-centre",
            example::mcc::MCC_EXAMPLE_NAME,
            Some("+CAB"),
            Some("file.example_mcc"),
            "motor control centre",
            mcc,
        ),
        ex(
            "site-plant",
            example::site::SITE_EXAMPLE_NAME,
            Some("+CAB1"),
            Some("file.example_site"),
            "site cabinet",
            site,
        ),
        ex(
            "process-site",
            example::process_site::PROCESS_SITE_EXAMPLE_NAME,
            Some("+CAB1"),
            Some("file.example_process_site"),
            "process site",
            process_site,
        ),
        ex(
            "emc",
            crate::gallery::emc_demo::EMC_EXAMPLE_NAME,
            None,
            Some("file.example_emc"),
            "emc example",
            emc,
        ),
        tpl(
            "template-pump-station",
            Plant::PumpStation.project_name(),
            "file.new_pump",
            "new pump station",
            pump_template,
        ),
        tpl(
            "template-motor-control-centre",
            Plant::ControlCentre.project_name(),
            "file.new_mcc",
            "new motor control centre",
            mcc_template,
        ),
    ]
}

/// The program's own examples and templates plus the examples add-ons carry in the repository
/// (the scorecard, the gates and the cross-example tests run on all of them).
pub fn all_examples(repo: &std::path::Path) -> Vec<ExampleSpec> {
    let mut all = registry();
    all.extend(external_registry(repo));
    all
}

/// The examples add-ons carry in the repository (`addons/<id>/pack/data/examples/<example>/`), as
/// gate-runner specs with their own folders for goldens and walk-throughs. An example whose id the
/// program's own [`registry`] already has is left out, so a move out of the program (the crane kit)
/// changes nothing on the scorecard until the program stops carrying it. Ids and names are kept for
/// the life of the process (a command-line run or a test), which is why they are leaked.
pub fn external_registry(repo: &std::path::Path) -> Vec<ExampleSpec> {
    let own: Vec<&str> = registry().iter().map(|s| s.id).collect();
    let mut dirs: Vec<std::path::PathBuf> = Vec::new();
    let Ok(addons) = std::fs::read_dir(repo.join("addons")) else {
        return Vec::new();
    };
    for addon in addons.flatten() {
        let base = addon.path().join("pack/data/examples");
        if let Ok(list) = std::fs::read_dir(&base) {
            dirs.extend(
                list.flatten()
                    .map(|e| e.path())
                    .filter(|p| p.join("example.toml").is_file()),
            );
        }
    }
    dirs.sort();
    let mut out = Vec::new();
    for dir in dirs {
        let read = |_: &str, path: &str| {
            let file = path.rsplit('/').next().unwrap_or(path);
            std::fs::read_to_string(dir.join(file)).map_err(|e| e.to_string())
        };
        let Ok(ex) = crate::external::load_one("repo", "example.toml", &read) else {
            continue;
        };
        if own.contains(&ex.id.as_str()) {
            continue;
        }
        let spec = ex.spec.clone();
        let cabinet = spec.example.cabinet.clone();
        let keyword = ex.id.replace('-', " ");
        out.push(ExampleSpec {
            id: Box::leak(ex.id.clone().into_boxed_str()),
            name: Box::leak(ex.name.clone().into_boxed_str()),
            kind: Kind::Example,
            cabinet: (!cabinet.is_empty()).then(|| &*Box::leak(cabinet.into_boxed_str())),
            command: None,
            palette: None,
            keyword: Box::leak(keyword.into_boxed_str()),
            build: std::sync::Arc::new(move |doc: &mut Document| {
                crate::build::build_spec(doc, &spec).map_err(|e| e.to_string())?;
                crate::calc_inputs::complete(doc)
            }),
            dir: Some(dir),
        });
    }
    out
}
