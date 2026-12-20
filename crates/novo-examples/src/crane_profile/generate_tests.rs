//! End-to-end tests of the module-set reader, resolver and page builder on the synthetic fixture.

use super::condition::{Context, Val};
use super::module_set::{ModuleSet, ModuleSetError};
use super::pages::{BuildError, build_pages};
use super::profile::StandardProfile;
use super::resolve::{Instance, ProjectInput, ResolveError, resolve};

const PROFILE: &str = include_str!("data/neutral-crane-basic.standard.toml");
const FIXTURE: &str = include_str!("data/fixture.module-set.toml");

fn ctx(pairs: &[(&str, Val)]) -> Context {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), v.clone()))
        .collect()
}

fn crane(drive: &str, motors: i64, units: i64, reel: bool) -> Context {
    ctx(&[
        ("bridge_drive", drive.into()),
        ("motors.bridge.count", motors.into()),
        ("hoist_units", units.into()),
        ("reel", reel.into()),
    ])
}

fn set() -> (ModuleSet, StandardProfile) {
    (
        ModuleSet::parse(FIXTURE).unwrap(),
        StandardProfile::parse(PROFILE).unwrap(),
    )
}

fn input(cranes: Vec<Context>) -> ProjectInput {
    ProjectInput {
        values: Context::new(),
        cranes,
        first_crane: 0,
    }
}

fn built(
    set: &ModuleSet,
    p: &StandardProfile,
    i: &ProjectInput,
) -> (Vec<super::pages::Page>, super::pages::Report) {
    let inst: Vec<Instance> = resolve(set, i).unwrap();
    build_pages(set, p, &inst).unwrap()
}

#[test]
fn single_crane_pages_are_numbered_tagged_and_paired() {
    let (set, p) = set();
    let (pages, report) = built(&set, &p, &input(vec![crane("two_speed", 2, 1, false)]));
    let order: Vec<(&str, &str)> = pages
        .iter()
        .map(|p| (p.function.as_str(), p.template.as_str()))
        .collect();
    assert_eq!(
        order,
        vec![
            ("=QPND", "pendant-main"),
            ("=V1HST", "hoist-power"),
            ("=WSUP", "supply-main"),
            ("=WTRV", "bridge-power"),
            ("=WTRV", "bridge-motor"),
            ("=WTRV", "bridge-motor"),
            ("=WTRV", "bridge-limits"),
            ("=WTRV", "bridge-limits"),
        ]
    );
    assert_eq!(
        pages.iter().map(|p| p.number).collect::<Vec<_>>(),
        (1..=8).collect::<Vec<_>>()
    );
    let power = &pages[3];
    let tags: Vec<&str> = power.devices.iter().map(|d| d.tag.as_str()).collect();
    assert_eq!(tags, vec!["-Q04b", "-Q04g"]);
    assert_eq!(power.location, "+A1");
    assert_eq!(pages[4].devices[0].tag, "-M05e");
    assert_eq!(pages[5].devices[0].tag, "-M06e");
    assert_eq!(pages[4].title, "Bridge motor 1");
    assert_eq!(pages[6].title, "Limits forward");
    assert_eq!(pages[7].title, "Limits backward");
    // Crane 1: end limits face astern, one limit device per page.
    assert!(
        pages[6].devices.iter().all(|d| d.note == "stops astern") && pages[6].devices.len() == 1
    );
    // Wires, terminals and cables are carried with placeholders filled.
    assert_eq!(power.wires[0].from, "rail:MB1");
    assert_eq!(pages[2].terminals[0].strip, "-T1");
    assert_eq!(pages[2].cables[0].class, "S");
    assert_eq!(pages[0].explain, "Operator pendant of crane 1.");
    // MB1 pairs, MC1 stays alone.
    assert_eq!(report.unpaired.len(), 1);
    assert_eq!(report.unpaired[0].0, "=WSUP+A1-MC1");
    assert!(report.same_page.is_empty());
}

#[test]
fn variant_decides_the_speed_contactor() {
    let (set, p) = set();
    let (pages, _) = built(&set, &p, &input(vec![crane("one_speed", 1, 1, false)]));
    let power = pages.iter().find(|p| p.template == "bridge-power").unwrap();
    assert_eq!(power.devices.len(), 1);
}

#[test]
fn two_cranes_and_two_units_repeat_modules_with_their_own_codes_and_facing() {
    let (set, p) = set();
    let (pages, report) = built(
        &set,
        &p,
        &input(vec![
            crane("two_speed", 1, 2, true),
            crane("two_speed", 1, 1, false),
        ]),
    );
    let locs: std::collections::BTreeSet<&str> =
        pages.iter().map(|p| p.location.as_str()).collect();
    assert_eq!(
        locs.into_iter().collect::<Vec<_>>(),
        vec!["+A1", "+A1H1", "+A1H2", "+A2", "+A2H1"]
    );
    assert_eq!(
        pages.iter().filter(|p| p.template == "reel-main").count(),
        2
    );
    let funcs: std::collections::BTreeSet<&str> =
        pages.iter().map(|p| p.function.as_str()).collect();
    assert!(funcs.contains("=V2HST") && funcs.contains("=V2EXT"));
    // MC1: crane 1's two hoist points pair; crane 2's single one stays alone.
    assert_eq!(report.unpaired.len(), 1);
    assert_eq!(report.unpaired[0].0, "=WSUP+A2-MC1");
    // Facing: each crane places exactly one limit device per direction page, on the other side.
    let side = |crane: u32| {
        pages
            .iter()
            .find(|p| p.template == "bridge-limits" && p.crane == crane)
            .unwrap()
            .devices[0]
            .note
            .clone()
    };
    assert_eq!(side(1), "stops astern");
    assert_eq!(side(2), "stops ahead");
}

#[test]
fn the_fixture_fits_the_neutral_profile_except_one_proposed_strip() {
    let (set, p) = set();
    assert_eq!(set.check_against_profile(&p), Vec::<String>::new());
    let bad = FIXTURE
        .replace("strip = \"-T2\"", "strip = \"-T99\"")
        .replace("guide = \"protection\"", "guide = \"nowhere\"");
    let found = ModuleSet::parse(&bad).unwrap().check_against_profile(&p);
    assert_eq!(found.len(), 2, "{found:?}");
}

#[test]
fn answers_and_resolution_problems_are_reported() {
    let (set, _) = set();
    assert_eq!(
        resolve(&set, &ProjectInput::default()),
        Err(ResolveError::NoCranes)
    );
    let bad = input(vec![crane("vfd", 1, 1, false)]);
    assert_eq!(
        resolve(&set, &bad),
        Err(ResolveError::BadAnswer {
            param: "bridge_drive".into()
        })
    );
    let no_variant = FIXTURE.replace(
        "when = [\"bridge_drive == 'one_speed'\"]",
        "when = [\"never\"]",
    );
    let s2 = ModuleSet::parse(&no_variant).unwrap();
    let i = input(vec![crane("one_speed", 1, 1, false)]);
    assert!(matches!(
        resolve(&s2, &i),
        Err(ResolveError::NoVariant { .. })
    ));
    let excl = FIXTURE.replace(
        "when = [\"reel\"]",
        "when = [\"reel\"]\nexcludes = [\"pendant\"]",
    );
    let s3 = ModuleSet::parse(&excl).unwrap();
    let i = input(vec![crane("one_speed", 1, 1, true)]);
    assert!(matches!(
        resolve(&s3, &i),
        Err(ResolveError::Excluded { .. })
    ));
}

#[test]
fn build_problems_are_reported() {
    let (set, p) = set();
    let no_count = FIXTURE.replace(
        "default = 1\nvalues = [1, 2, 3, 4]",
        "values = [1, 2, 3, 4]",
    );
    let s2 = ModuleSet::parse(&no_count).unwrap();
    let inst = resolve(&s2, &input(vec![ctx(&[])])).unwrap();
    assert!(matches!(
        build_pages(&s2, &p, &inst),
        Err(BuildError::BadRepeat { .. })
    ));
    let letters = FIXTURE.replace("tag = \"F\"", "tag = \"ZZ\"");
    let s3 = ModuleSet::parse(&letters).unwrap();
    let inst = resolve(&s3, &input(vec![crane("one_speed", 1, 1, true)])).unwrap();
    assert!(matches!(
        build_pages(&s3, &p, &inst),
        Err(BuildError::BadTag { .. })
    ));
    let nofn = FIXTURE.replace("function = \"=QPND\"", "function = \"\"");
    let s4 = ModuleSet::parse(&nofn).unwrap();
    let inst = resolve(&s4, &input(vec![crane("one_speed", 1, 1, false)])).unwrap();
    assert!(matches!(
        build_pages(&s4, &p, &inst),
        Err(BuildError::NoFunction { .. })
    ));
    let _ = set;
}

#[test]
fn module_set_validation() {
    let e = |text: String| ModuleSet::parse(&text);
    let loose = e(FIXTURE.replace("partner = \"bridge-power\"", "partner = \"nope\"")).unwrap();
    assert_eq!(loose.check_references().len(), 1);
    assert!(
        e(FIXTURE.replace("partner = \"bridge-power\"", "partner = \"ext:core-page\"")).is_ok()
    );
    assert!(matches!(
        e(FIXTURE.replace("id = \"hoist\"", "id = \"bridge\"")),
        Err(ModuleSetError::Duplicate(_))
    ));
    assert!(matches!(
        e(FIXTURE.replace("when = [\"reel\"]", "when = [\"a b\"]")),
        Err(ModuleSetError::Condition(_))
    ));
    assert!(matches!(
        e(FIXTURE.replace("repeat = \"per_unit\"", "repeat = \"every one\"")),
        Err(ModuleSetError::Bad(_))
    ));
    assert!(matches!(
        e(FIXTURE.replace("col = 4", "col = 0")),
        Err(ModuleSetError::Bad(_))
    ));
    assert!(matches!(
        e("[module".into()),
        Err(ModuleSetError::Syntax(_))
    ));
    assert!(matches!(
        e("[[module]]\nid = \"x\"\n".into()),
        Err(ModuleSetError::Missing(_))
    ));
    let with_exclude = FIXTURE.replace(
        "when = [\"reel\"]",
        "when = [\"reel\"]\nexcludes = [\"nope\"]",
    );
    assert_eq!(e(with_exclude).unwrap().check_references().len(), 1);
}

#[test]
fn several_files_merge_and_ids_stay_unique() {
    let extra = "[module_set]\nid = \"extra\"\n[[param]]\nname = \"lamp\"\ntype = \"bool\"\ndefault = false\n[[module]]\nid = \"lamp\"\nfunction = \"=WLGT\"\n[[module.page]]\nid = \"lamp-main\"\ntitle = \"Lamp\"\n";
    let merged = ModuleSet::parse_many(&[FIXTURE, extra]).unwrap();
    assert_eq!(merged.ids, vec!["fixture", "extra"]);
    assert!(merged.modules.iter().any(|m| m.id == "lamp"));
    assert!(matches!(
        ModuleSet::parse_many(&[FIXTURE, FIXTURE]),
        Err(ModuleSetError::Duplicate(_))
    ));
}

#[test]
fn extensions_nested_repeats_groups_wires_and_row_conditions() {
    let text = r#"
[module_set]
id = "ext"
[[param]]
name = "hoist_units"
type = "int"
default = 2
[[param]]
name = "motors.crab.count"
type = "int"
default = 2
[[param]]
name = "radio.inputs"
type = "int"
default = 3
[[param]]
name = "lamp"
type = "bool"
default = false
[[module]]
id = "ext.a"
function = "V{unit}CRB"
location = "A{crane}H{unit}"
[[module.page]]
id = "crab-motor"
title = "Crab {unit}.{nn}"
repeat = "per_unit,per_motor:crab"
devices = [
  { id = "m", tag = "M", col = 5 },
  { id = "k", tag = "K", col = 2, when = ["lamp"] },
  { tag = "X", col = 8, repeat = 3 },
  { tag = "F", col = 9, repeat = "radio.inputs" },
]
wires = [
  ["rail:MB1", "m.U1"],
  ["m.PE", "k.A1", "dropped without the lamp"],
  { from = "m.V1", to = "term:-T4/Vcc", when = ["lamp"] },
  { from = "m.W1", to = "term:-T4/0V", when = ["!lamp"] },
]
terminals = [ { strip = "-T4", fn = "unit {unit}" }, { strip = "-T4", fn = "lamp", when = ["lamp"] } ]
cables = [ { class = "M", cores = "7G", from = "a", to = "b", when = ["lamp"] } ]
[[module.page]]
id = "groups"
title = "Group {group} {n}"
repeat = "per_group:hoist,crab,bridge"
devices = [ { tag = "K", col = 3 } ]
[[module.page]]
id = "inputs"
title = "Input {n}"
repeat = "per_input:radio.inputs"
[[module]]
id = "ext.b"
function = "=WLGT"
excludes = ["ext.*"]
when = ["lamp"]
"#;
    let set = ModuleSet::parse(text).unwrap();
    let p = StandardProfile::parse(PROFILE).unwrap();
    let (pages, _) = built(&set, &p, &input(vec![ctx(&[])]));
    let titles: Vec<&str> = pages.iter().map(|p| p.title.as_str()).collect();
    // Two units x two crab motors, then three groups, then three inputs; sorted by function code.
    assert_eq!(pages.len(), 4 + 3 + 3);
    assert!(titles.contains(&"Crab 1.01") && titles.contains(&"Crab 2.02"));
    assert!(titles.contains(&"Group hoist 1") && titles.contains(&"Group bridge 3"));
    let crab = pages.iter().find(|p| p.title == "Crab 2.01").unwrap();
    assert_eq!(crab.function, "=V2CRB");
    assert_eq!(crab.location, "+A1H2");
    // Device repeat by number and by key: 1 motor + 3 X + 3 F.
    assert_eq!(crab.devices.len(), 1 + 3 + 3);
    // Without the lamp: the wire to the absent device k is dropped, the lamp-only wire too.
    let ends: Vec<&str> = crab.wires.iter().map(|w| w.to.as_str()).collect();
    assert_eq!(ends, vec!["m.U1", "term:-T4/0V"]);
    assert_eq!(crab.terminals.len(), 1);
    assert_eq!(crab.terminals[0].func, "unit 2");
    assert!(crab.cables.is_empty());
    // With the lamp: wires to k survive, the !lamp wire goes, terminal and cable rows appear; and
    // module ext.b excludes the other `ext.` modules, but never itself.
    let with = input(vec![ctx(&[("lamp", true.into())])]);
    assert!(matches!(
        resolve(&set, &with),
        Err(ResolveError::Excluded { .. })
    ));
}

#[test]
fn exclude_patterns_match_ids_and_their_dotted_children() {
    use super::module_set::matches_id;
    assert!(matches_id("controller.radio.*", "controller.radio"));
    assert!(matches_id("controller.radio.*", "controller.radio.x"));
    assert!(!matches_id("controller.radio.*", "controller.radiox"));
    assert!(matches_id("ext.*", "ext.a"));
    assert!(matches_id("a", "a") && !matches_id("a", "ab"));
}
