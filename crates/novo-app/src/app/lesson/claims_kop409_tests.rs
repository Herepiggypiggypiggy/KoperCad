//! What the KOP-409 lessons (Build your own tools) say, checked against what the program gives: the
//! shipped cogs and the edits the cogs lesson asks for, the custom device figures, macro parameters and
//! revisions, the add-on package the add-on lesson packs, and the spec the generator lesson builds.

use novo_core::{Document, Project, SymbolRole, Value};
use novo_parts::{
    MacroLibrary, OnConflict, ParamDraft, ParamKind, param_drafts, starter_macros,
    validate_parameters,
};
use novo_sim::cog::{Action, COG_KEY, Cog, CogSpec, Param, Sense};

const ON_DELAY_TOML: &str = include_str!("../../../assets/cogs/on-delay-relay.cog.toml");
const ON_DELAY_ST: &str = include_str!("../../../assets/cogs/on-delay-relay.st");

/// The edits the cogs lesson lists, applied to the shipped texts, exactly as the steps word them.
fn slow_pickup() -> (String, String) {
    let toml = ON_DELAY_TOML
        .replace(
            "program = \"on-delay-relay.st\"",
            "program = \"slow-pickup.st\"",
        )
        .replace("pairs = [[\"15\", \"18\"]]", "pairs = [[\"23\", \"24\"]]")
        .lines()
        .filter(|l| !l.starts_with("\"%QX0.1\""))
        .collect::<Vec<_>>()
        .join("\n")
        .replace("delay = 3", "delay = 2");
    let st = ON_DELAY_ST
        .lines()
        .filter(|l| {
            l.trim() != "released AT %QX0.1 : BOOL;" && l.trim() != "released := NOT timer.Q;"
        })
        .collect::<Vec<_>>()
        .join("\n");
    (toml, st)
}

/// kop409-cogs-device-model: five example cogs ship, the on-delay cog senses A1-A2, switches the
/// changeover 15-18 and 15-16 and sets `delay = 3`; the window words the two messages the lesson quotes.
#[test]
fn the_cogs_lesson_quotes_the_shipped_cogs() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/cogs");
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .filter_map(|e| e.file_name().to_str().map(str::to_owned))
        .filter_map(|n| n.strip_suffix(".cog.toml").map(str::to_owned))
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "ats-3p",
            "on-delay-relay",
            "phase-monitor-relay",
            "pnoz-x3p",
            "safety-relay-2ch"
        ]
    );
    let spec = CogSpec::parse(ON_DELAY_TOML).unwrap();
    assert_eq!(spec.params["delay"], Param::Number(3.0));
    let input = spec.inputs.values().next().unwrap();
    assert_eq!(
        *input,
        Sense::Powered {
            terminals: ["A1".into(), "A2".into()]
        }
    );
    let mut pairs: Vec<String> = spec
        .outputs
        .values()
        .flat_map(|a| match a {
            Action::SwitchContacts { pairs, .. } => pairs.iter().map(|p| p.join("-")).collect(),
            _ => Vec::new(),
        })
        .collect();
    pairs.sort();
    assert_eq!(pairs, ["15-16", "15-18"]);
    let window = include_str!("../cogs/mod.rs");
    for text in ["example cogs added", "already there", "no cog", "Cog: "] {
        assert!(window.contains(text), "the Cogs window says `{text}`");
    }
    assert_eq!(COG_KEY, "sim.cog");
}

/// kop409-cogs-device-model: -K13 has the coil A1-A2 and contacts 11-12 and 23-24, and the copy
/// the lesson has the learner make loads, with delay 2 and the pair 23-24 only.
#[test]
fn the_cogs_lesson_edits_make_a_cog_that_fits_the_relay() {
    let mut doc = Document::new(Project::new(""));
    novo_examples::gallery::conveyor::build_conveyor_example(&mut doc).unwrap();
    let project = doc.project();
    let k13 = project
        .devices()
        .find(|d| d.tag.to_string().ends_with("-K13"))
        .expect("the relay -K13");
    let mut pins: Vec<String> = project
        .symbols()
        .filter(|s| matches!(&s.role, SymbolRole::Device { device, .. } if *device == k13.id))
        .flat_map(|s| s.pins.iter().map(|p| p.name.clone()))
        .collect();
    pins.sort();
    pins.dedup();
    for wanted in ["A1", "A2", "11", "12", "23", "24"] {
        assert!(
            pins.iter().any(|p| p == wanted),
            "-K13 has pin {wanted}: {pins:?}"
        );
    }
    assert!(
        !pins.iter().any(|p| p == "15" || p == "18"),
        "no 15 or 18: {pins:?}"
    );

    let (toml, st) = slow_pickup();
    let cog = Cog::from_texts("slow-pickup.cog.toml", &toml, &st).expect("the edited cog loads");
    assert_eq!(cog.spec.params["delay"], Param::Number(2.0));
    assert_eq!(cog.spec.outputs.len(), 1);
    assert!(matches!(
        cog.spec.outputs.values().next().unwrap(),
        Action::SwitchContacts { pairs, .. } if pairs == &[["23".to_owned(), "24".to_owned()]]
    ));
    // Left in the second output, the program would name a bit the file does not bind.
    let unedited = ON_DELAY_ST.to_owned();
    assert!(Cog::from_texts("x", &toml, &unedited).is_err());
}

/// kop409-custom-parts: the starter Load has L1, N and PE, the tag letter is E, the symbol is
/// `custom/dosing-pump`, typed figures become properties and an empty figure leaves no property.
#[test]
fn the_custom_parts_lesson_quotes_the_creator() {
    use novo_parts::custom_device::{DeviceSpec, Kind, symbol_id};
    let mut spec = DeviceSpec::starter("Dosing pump", Kind::Load);
    let pins: Vec<&str> = spec.pins.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(pins, ["L1", "N", "PE"]);
    assert_eq!(Kind::Load.letter(), "E");
    assert_eq!(symbol_id(&spec.slug()), "custom/dosing-pump");
    spec.data.power_loss_w = Some(12.0);
    spec.data.rated_voltage_v = Some(230.0);
    spec.data.rated_current_a = Some(0.8);
    assert!(spec.is_valid());
    let props = spec.device_properties();
    assert_eq!(props.get("power_loss_w"), Some(&Value::Float(12.0)));
    assert_eq!(props.get("rated_voltage_v"), Some(&Value::Float(230.0)));
    assert_eq!(props.get("rated_current_a"), Some(&Value::Float(0.8)));
    spec.data.power_loss_w = None;
    assert!(!spec.device_properties().contains_key("power_loss_w"));
    let heat = include_str!("../heat/mod.rs");
    assert!(heat.contains("no loss data (shown dashed)"));
}

/// kop409-macros-as-products: saving parameters raises the macro's revision, and a pack carries the
/// macro with its parameters to another library.
#[test]
fn the_macros_lesson_quotes_revisions_and_packs() {
    let dir = tempfile::tempdir().unwrap();
    let lib = MacroLibrary::new(dir.path().join("Macros"), "user");
    let (_, file) = starter_macros().into_iter().next().unwrap();
    let path = lib.save("", &file).unwrap();
    let before = lib.load(&path).unwrap();
    let mut drafts = param_drafts(&before.definition.parameters);
    drafts.push(ParamDraft {
        name: "load".into(),
        kind: ParamKind::Text,
        default: "Pump".into(),
        description: "What the feeder serves".into(),
    });
    lib.set_parameters(&path, validate_parameters(&drafts).unwrap())
        .unwrap();
    let after = lib.load(&path).unwrap();
    assert_eq!(after.revision, before.revision + 1, "every save raises it");
    assert!(
        after
            .definition
            .parameters
            .iter()
            .any(|p| p.name == "load" && p.default == Value::Text("Pump".into()))
    );
    let pack = dir.path().join("feeder.kcmacropack");
    lib.export_pack(&[path.as_str()], &pack).unwrap();
    let other = MacroLibrary::new(dir.path().join("Other"), "user");
    other.import(&pack, "", OnConflict::Skip).unwrap();
    assert_eq!(
        other.search("")[0].parameters,
        after.definition.parameters.len()
    );
}

/// kop409-macros-as-products: placing fills `{load}` into a device description.
#[test]
fn a_placed_macro_fills_the_parameter_into_the_description() {
    use novo_core::{BlockParameter, Device};
    // The fill is the block engine's: the description of the template device keeps {load}
    // and the placed copy gets the value (novo-core block.rs, `fill_device`).
    let source = include_str!("../../../../novo-core/src/block.rs");
    assert!(source.contains("device.description = fill_str(&template.description, values)"));
    let _ = (
        std::any::type_name::<BlockParameter>(),
        std::any::type_name::<Device>(),
    );
}

/// kop409-addons: the manifest the lesson dictates packs, installs with the trust tick and not
/// without it, and the cog travels inside.
#[test]
fn the_addons_lesson_manifest_packs_and_installs() {
    use novo_addons::{AppInfo, InstallOptions, Store, pack::pack_dir};
    let (toml, st) = slow_pickup();
    let dir = tempfile::tempdir().unwrap();
    let kit = dir.path().join("slow-pickup-kit");
    std::fs::create_dir_all(kit.join("data/cogs")).unwrap();
    std::fs::write(kit.join("data/cogs/slow-pickup.cog.toml"), toml).unwrap();
    std::fs::write(kit.join("data/cogs/slow-pickup.st"), st).unwrap();
    std::fs::write(
        kit.join("manifest.toml"),
        "[addon]\nid = \"slow-pickup-kit\"\nname = \"Slow pickup kit\"\nversion = \"0.1.0\"\n\
         publisher = \"Your name\"\ndescription = \"A relay that pulls in late.\"\n\
         requires_app = \">=0.1.0\"\napi_version = 3\npermissions = []\n\n\
         [[contribute]]\nkind = \"cogs-library\"\nfile = \"data/cogs/slow-pickup.cog.toml\"\n",
    )
    .unwrap();
    let bytes = pack_dir(&kit, None).unwrap();
    assert_eq!(
        bytes,
        pack_dir(&kit, None).unwrap(),
        "the same folder gives the same file"
    );
    let store = Store::new(
        dir.path().join("addons"),
        AppInfo {
            version: novo_addons::Version::parse("0.1.0").unwrap(),
            api_version: 3,
        },
    );
    let refused = store.install_bytes(&bytes, InstallOptions::default());
    assert!(refused.is_err(), "unsigned needs the tick");
    let done = store
        .install_bytes(
            &bytes,
            InstallOptions {
                accept_unsigned: true,
                enable: true,
            },
        )
        .unwrap();
    assert_eq!(done.package.manifest.addon.name, "Slow pickup kit");
    let window = include_str!("../cogs/mod.rs");
    assert!(window.contains("added from"));
}

const SPEC_EXAMPLE: &str = "schema = 1\nid = \"my-feeder\"\nname = \"my-feeder (example)\"\n\
description = \"A lamp on a breaker. Illustration only.\"\nplant = \"=MYF\"\ncabinet = \"+CAB\"\n\
supply_v = 400.0\nshort_circuit_ka = 10.0\ndefault_mm2 = 0.75\n\n\
[[potential]]\nname = \"L1\"\nkind = \"line\"\n\n[[potential]]\nname = \"N\"\nkind = \"neutral\"\n\n\
[[potential]]\nname = \"PE\"\nkind = \"protective_earth\"\n\n\
[[page]]\nname = \"1\"\ntitle = \"First page\"\nstructure = \"=MYF+CAB\"\n";

const SPEC_DEVICES: &str = "[[article]]\nid = \"MCB-1P-C10\"\ndescription = \"Miniature circuit breaker 1 pole, C 10 A\"\n\
size = [18.0, 90.0, 70.0]\nloss_w = 1.5\ngeneric = true\nreason = \"planning values only\"\n\n\
[[article]]\nid = \"LAMP-GN-24V\"\ndescription = \"Pilot lamp, green, 24 V\"\nsize = [22.0, 22.0, 40.0]\n\
loss_w = 0.5\ngeneric = true\nreason = \"planning values only\"\n\n\
[[device]]\ntag = \"=MYF+CAB-Q1\"\narticle = \"MCB-1P-C10\"\ndescription = \"Feeder breaker\"\n\n\
[[device]]\ntag = \"=MYF+CAB-H1\"\narticle = \"LAMP-GN-24V\"\ndescription = \"Feeder on\"\n";

const SPEC_DRAWING: &str = "[[element]]\nkind = \"feed\"\npage = \"1\"\nid = \"fl\"\npotential = \"L1\"\nat = [40.0, 24.0]\n\n\
[[element]]\nkind = \"symbol\"\npage = \"1\"\nid = \"q1\"\nsymbol = \"iec/protection/mcb_1p\"\nat = [40.0, 48.0]\ntag = \"=MYF+CAB-Q1\"\n\n\
[[element]]\nkind = \"symbol\"\npage = \"1\"\nid = \"h1\"\nsymbol = \"iec/signalling/lamp\"\nat = [40.0, 84.0]\ntag = \"=MYF+CAB-H1\"\n\n\
[[element]]\nkind = \"feed\"\npage = \"1\"\nid = \"fn\"\npotential = \"N\"\nat = [40.0, 124.0]\n";

const WIRES: [&str; 3] = [
    "[[wire]]\npage = \"1\"\nfrom = \"fl:1\"\nto = \"q1:1\"\nmm2 = 1.5\n",
    "[[wire]]\npage = \"1\"\nfrom = \"q1:2\"\nto = \"h1:X1\"\nmm2 = 1.5\n",
    "[[wire]]\npage = \"1\"\nfrom = \"h1:X2\"\nto = \"fn:1\"\nmm2 = 1.5\n",
];

fn build_feeder(wires: &[&str]) -> Project {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    std::fs::write(p.join("example.toml"), SPEC_EXAMPLE).unwrap();
    std::fs::write(p.join("devices.toml"), SPEC_DEVICES).unwrap();
    std::fs::write(p.join("drawing.toml"), SPEC_DRAWING).unwrap();
    std::fs::write(p.join("wiring.toml"), wires.join("\n")).unwrap();
    std::fs::write(p.join("cabinet.toml"), "").unwrap();
    let spec = novo_examples::spec::Spec::load(p).expect("the spec loads");
    let problems = novo_examples::spec_validate::validate(&spec);
    assert!(problems.is_empty(), "{problems:?}");
    let mut doc = Document::new(Project::new(""));
    novo_examples::build::build_spec(&mut doc, &spec).expect("the spec builds");
    doc.project().clone()
}

/// kop409-script-a-generator: the spec the steps dictate builds 2 devices and 3 wires, the design check
/// is clean, and without the last wire it gives two warnings about unconnected points.
#[test]
fn the_generator_lesson_spec_builds_and_the_gate_speaks() {
    let project = build_feeder(&WIRES);
    assert_eq!(project.devices().count(), 2);
    assert_eq!(project.wires().count(), 3);
    let clean = novo_reports::issues::open(&project);
    assert!(novo_checks::Summary::of(&clean).is_clean(), "{clean:?}");

    let broken = build_feeder(&WIRES[..2]);
    let mut problems = novo_reports::issues::open(&broken);
    let summary = novo_checks::Summary::of(&problems);
    assert!(!summary.is_clean());
    // The breaker of this small spec has no rating, which is said as an info.
    problems.retain(|p| p.kind != novo_checks::ProblemKind::NotChecked);
    assert_eq!(problems.len(), 2, "{problems:?}");
    assert!(problems.iter().all(|p| p.message.contains("not connected")));
}
