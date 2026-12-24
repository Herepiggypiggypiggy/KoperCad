//! Cogs beyond the safety relay (timed relay, fault output) and the checks
//! that keep untrusted cog files from doing harm.

use novo_sim::cog::{Cog, CogBench, CogError, list_cogs, load_cog, valid_file_name};
use novo_sim::program::{Address, Value};

fn a(t: &str) -> Address {
    Address::parse(t).unwrap()
}

const TIMED_TOML: &str = r#"
[behavior]
kind = "plc_program"
program = "on-delay.st"

[behavior.inputs]
"%IX0.0" = { sense = "powered", terminals = ["A1", "A2"] }

[behavior.outputs]
"%QX0.0" = { action = "switch_contacts", pairs = [["15", "18"]], rest = "open" }
"%QX0.1" = { action = "switch_contacts", pairs = [["15", "16"]], rest = "closed" }

[behavior.params]
delay = 3
"#;

const TIMED_ST: &str = r#"
PROGRAM OnDelay
VAR
    coil AT %IX0.0 : BOOL;
    no   AT %QX0.0 : BOOL;
    nc   AT %QX0.1 : BOOL;
    delay : TIME := T#1s;
    t : TON;
END_VAR
t(IN := coil, PT := delay);
no := t.Q;
nc := NOT t.Q;
END_PROGRAM
"#;

fn scan_secs(r: &mut novo_sim::program::Runtime, s: f64) {
    for _ in 0..(s / 0.02).round() as usize {
        r.scan(20_000).unwrap();
    }
}

fn timed() -> Cog {
    Cog::from_texts("on-delay.cog.toml", TIMED_TOML, TIMED_ST).unwrap()
}

#[test]
fn a_timed_relay_waits_its_parameter_in_seconds() {
    let cog = timed();
    let mut r = cog.runtime();
    // The parameter table is applied by the bench; here set it the same way.
    assert!(r.set("delay", Value::Int(3_000_000)));
    r.set_input_bool(a("%IX0.0"), true);
    scan_secs(&mut r, 2.9);
    assert!(!r.output_bool(a("%QX0.0")), "not yet");
    assert!(r.output_bool(a("%QX0.1")));
    scan_secs(&mut r, 0.3);
    assert!(r.output_bool(a("%QX0.0")), "operated after 3 s");
    assert!(!r.output_bool(a("%QX0.1")));
    r.set_input_bool(a("%IX0.0"), false);
    scan_secs(&mut r, 0.1);
    assert!(!r.output_bool(a("%QX0.0")), "drops at once");
}

const FAULT_ST: &str = r#"
PROGRAM Phase
VAR
    ok AT %IX0.0 : BOOL;
    relay AT %QX0.0 : BOOL;
    fault AT %QX0.1 : BOOL;
    t : TON;
END_VAR
t(IN := NOT ok, PT := T#500ms);
fault := t.Q;
relay := ok AND NOT t.Q;
END_PROGRAM
"#;

const FAULT_TOML: &str = r#"
[behavior]
kind = "plc_program"
program = "phase.st"
[behavior.inputs]
"%IX0.0" = { sense = "powered", terminals = ["L1", "N"] }
[behavior.outputs]
"%QX0.0" = { action = "switch_contacts", pairs = [["13", "14"]], rest = "open" }
"%QX0.1" = { action = "drive_potential", terminal = "F", source = "S", reference = "R" }
"#;

#[test]
fn a_fault_output_rises_after_its_delay() {
    let cog = Cog::from_texts("phase.cog.toml", FAULT_TOML, FAULT_ST).unwrap();
    let mut r = cog.runtime();
    r.set_input_bool(a("%IX0.0"), true);
    scan_secs(&mut r, 0.2);
    assert!(r.output_bool(a("%QX0.0")) && !r.output_bool(a("%QX0.1")));
    r.set_input_bool(a("%IX0.0"), false);
    scan_secs(&mut r, 0.7);
    assert!(!r.output_bool(a("%QX0.0")) && r.output_bool(a("%QX0.1")));
}

fn spec_err(toml: &str) -> String {
    match Cog::from_texts(
        "x.cog.toml",
        toml,
        "VAR a AT %QX0.0 : BOOL; END_VAR a := TRUE;",
    ) {
        Ok(_) => panic!("accepted:\n{toml}"),
        Err(CogError(e)) => e,
    }
}

fn with(extra: &str) -> String {
    format!(
        "[behavior]\nkind = \"plc_program\"\nprogram = \"x.st\"\n{extra}\n\
         [behavior.outputs]\n\"%QX0.0\" = {{ action = \"switch_contacts\", pairs = [[\"13\",\"14\"]], rest = \"open\" }}\n"
    )
}

#[test]
fn the_toml_is_validated_strictly() {
    assert!(
        Cog::from_texts(
            "x.cog.toml",
            &with(""),
            "VAR a AT %QX0.0 : BOOL; END_VAR a := TRUE;"
        )
        .is_ok()
    );
    // Unknown keys at every level.
    assert!(spec_err(&with("surprise = 1")).contains("TOML"));
    assert!(spec_err(&format!("extra = 1\n{}", with(""))).contains("TOML"));
    assert!(
        spec_err(&with("").replace("rest = \"open\"", "rest = \"open\", x = 1")).contains("TOML")
    );
    // Unknown kinds, senses, actions, rests.
    assert!(spec_err(&with("").replace("plc_program", "shell")).contains("kind"));
    assert!(spec_err(&with("").replace("switch_contacts", "run_command")).contains("TOML"));
    assert!(spec_err(&with("").replace("\"open\"", "\"half\"")).contains("rest"));
    // Addresses must be canonical bit addresses of the right space.
    for bad in [
        "%QX0.8", "QX0.0", "%Q0.0", "%QW0", "%IX0.0", "%MX0.0", " %QX0.0",
    ] {
        assert!(
            spec_err(&with("").replace("%QX0.0", bad)).contains("address"),
            "{bad}"
        );
    }
    // Terminals: characters, length, pair size, count.
    for bad in [
        "",
        "a b",
        "x;y",
        "\u{e9}",
        "0123456789abcdefg",
        "..",
        "a\"b",
    ] {
        let t = with("").replace("\"13\"", &format!("\"{bad}\""));
        assert!(!t.is_empty());
        if bad.contains('"') {
            assert!(spec_err(&t).contains("TOML"), "{bad}");
        } else if bad != ".." {
            assert!(spec_err(&t).contains("terminal"), "{bad}");
        }
    }
    assert!(
        spec_err(&with("").replace("[\"13\",\"14\"]", "[\"13\",\"14\",\"15\"]")).contains("pair")
    );
    let many = (0..17)
        .map(|i| format!("[\"{i}\",\"x\"]"))
        .collect::<Vec<_>>()
        .join(",");
    assert!(
        spec_err(&with("").replace("[[\"13\",\"14\"]]", &format!("[{many}]"))).contains("pairs")
    );
    // No outputs at all, and an oversized file.
    assert!(
        spec_err("[behavior]\nkind=\"plc_program\"\nprogram=\"x.st\"\n").contains("no outputs")
    );
    assert!(spec_err(&format!("# {}\n{}", "x".repeat(40_000), with(""))).contains("bytes"));
    // Duplicate keys are a TOML error.
    assert!(spec_err(&format!("{}\"%QX0.0\" = {{ action = \"switch_contacts\", pairs = [[\"1\",\"2\"]], rest = \"open\" }}\n", with(""))).contains("TOML"));
}

#[test]
fn program_paths_cannot_leave_the_folder() {
    for bad in [
        "../x.st",
        "a/../../x.st",
        "/etc/passwd.st",
        "\\\\server\\share\\x.st",
        "C:/x.st",
        "C:\\x.st",
        "..\\x.st",
        "a\\b.st",
        "~/x.st",
        ".hidden.st",
        "dir/.hidden/x.st",
        "x.txt",
        "x",
        "CON.st",
        "aux.st",
        "COM1.st",
        "lpt9.st",
        "a//b.st",
        "./x.st",
        "x.st.",
        "a b /x.st",
        "x\0.st",
        "x\u{2215}y.st",
        "%2e%2e/x.st",
        "",
    ] {
        let t = with("").replace("program = \"x.st\"", &format!("program = {bad:?}"));
        let e = spec_err(&t);
        assert!(e.contains("program"), "{bad:?} gave {e}");
    }
    let long = format!("{}.st", "a".repeat(200));
    assert!(spec_err(&with("").replace("x.st", &long)).contains("program"));
    for good in ["x.st", "sub/dir/x.st", "my cog-1_a.ST"] {
        let t = with("").replace("x.st", good);
        assert!(
            Cog::from_texts(
                "x.cog.toml",
                &t,
                "VAR a AT %QX0.0 : BOOL; END_VAR a := TRUE;"
            )
            .is_ok(),
            "{good}"
        );
    }
}

#[test]
fn the_program_may_only_use_what_the_cog_binds() {
    let toml = with("");
    let e = Cog::from_texts(
        "x.cog.toml",
        &toml,
        "VAR a AT %QX0.0 : BOOL; b AT %QX0.5 : BOOL; END_VAR a := TRUE;",
    )
    .unwrap_err();
    assert!(e.0.contains("%QX0.5"), "{e}");
    let e = Cog::from_texts(
        "x.cog.toml",
        &toml,
        "VAR a AT %QX0.0 : BOOL; i AT %IX1.1 : BOOL; END_VAR a := i;",
    )
    .unwrap_err();
    assert!(e.0.contains("%IX1.1"), "{e}");
    // Word addresses are not bound by any cog.
    assert!(Cog::from_texts("x.cog.toml", &toml, "VAR w AT %QW0 : INT; END_VAR w := 1;").is_err());
    // A parameter must be a plain variable.
    let e = Cog::from_texts(
        "x.cog.toml",
        &with("[behavior.params]\nghost = 1\n"),
        "VAR a AT %QX0.0 : BOOL; END_VAR a := TRUE;",
    );
    assert!(e.is_err());
}

fn hostile(st: &str) -> Result<Cog, CogError> {
    Cog::from_texts("x.cog.toml", &with(""), st)
}

#[test]
fn runaway_programs_are_stopped_not_waited_for() {
    let spin =
        hostile("VAR a AT %QX0.0 : BOOL; END_VAR WHILE TRUE DO a := NOT a; END_WHILE").unwrap();
    let mut r = spin.runtime();
    let started = std::time::Instant::now();
    let e = r.scan(1000).unwrap_err();
    assert!(
        e.message.contains("watchdog") || e.message.contains("long"),
        "{e}"
    );
    assert!(started.elapsed().as_secs() < 2);
    // Nested loops multiply, the statement budget catches them.
    let nested = hostile(
        "VAR a AT %QX0.0 : BOOL; i : INT; j : INT; k : INT; END_VAR \
         FOR i := 1 TO 1000 DO FOR j := 1 TO 1000 DO FOR k := 1 TO 1000 DO a := NOT a; END_FOR END_FOR END_FOR",
    )
    .unwrap();
    let mut r = nested.runtime();
    assert!(r.scan(1000).is_err());
    // Repeat until never true.
    let rep = hostile("VAR a AT %QX0.0 : BOOL; END_VAR REPEAT a := TRUE; UNTIL FALSE END_REPEAT")
        .unwrap();
    assert!(rep.runtime().scan(1000).is_err());
}

#[test]
fn oversized_and_deeply_nested_sources_are_rejected_not_crashed() {
    let big = format!("(* {} *)", "x".repeat(70_000));
    assert!(hostile(&format!("VAR a AT %QX0.0 : BOOL; END_VAR {big}")).is_err());
    let vars: String = (0..300).map(|i| format!("v{i} : BOOL; ")).collect();
    assert!(
        hostile(&format!(
            "VAR a AT %QX0.0 : BOOL; {vars} END_VAR a := TRUE;"
        ))
        .is_err()
    );
    let nest = "(".repeat(5000) + "TRUE" + &")".repeat(5000);
    assert!(hostile(&format!("VAR a AT %QX0.0 : BOOL; END_VAR a := {nest};")).is_err());
    let ifs = "IF TRUE THEN ".repeat(2000) + "a := TRUE;" + &" END_IF;".repeat(2000);
    assert!(hostile(&format!("VAR a AT %QX0.0 : BOOL; END_VAR {ifs}")).is_err());
    let ops = (0..2000).map(|_| "TRUE").collect::<Vec<_>>().join(" AND ");
    assert!(hostile(&format!("VAR a AT %QX0.0 : BOOL; END_VAR a := {ops};")).is_err());
}

#[test]
fn the_language_has_no_way_to_reach_files_or_the_network() {
    for call in [
        "OPEN(\"/etc/passwd\")",
        "FILE_OPEN(1)",
        "EXEC(\"ls\")",
        "SYSTEM(\"ls\")",
        "TCP_CONNECT(1)",
        "READ_FILE(1)",
        "GETENV(1)",
        "TIME_NOW()",
        "RANDOM()",
    ] {
        let st = format!("VAR a AT %QX0.0 : BOOL; x : INT; END_VAR x := {call};");
        assert!(hostile(&st).is_err(), "{call} must not parse or bind");
    }
}

#[test]
fn garbage_never_panics() {
    // Mutate the sample program byte by byte: every result is Ok or Err.
    let base = include_str!("../cog_data/pnoz-x3p.st");
    let toml = include_str!("../cog_data/pnoz-x3p.cog.toml");
    let bytes = base.as_bytes();
    let mut seed = 0x1234_5678_u64;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for _ in 0..3000 {
        let mut b = bytes.to_vec();
        for _ in 0..(1 + next() % 4) {
            let i = (next() as usize) % b.len();
            match next() % 3 {
                0 => b[i] = (next() % 128) as u8,
                1 => {
                    b.remove(i);
                }
                _ => b.insert(
                    i,
                    b"(*;:=%\"'#.".get((next() % 10) as usize).copied().unwrap(),
                ),
            }
        }
        let text = String::from_utf8_lossy(&b).into_owned();
        if let Ok(cog) = Cog::from_texts("x.cog.toml", toml, &text) {
            let mut r = cog.runtime();
            for _ in 0..3 {
                let _ = r.scan(10_000);
            }
        }
    }
    let t = toml.as_bytes();
    for _ in 0..3000 {
        let mut b = t.to_vec();
        for _ in 0..(1 + next() % 4) {
            let i = (next() as usize) % b.len();
            match next() % 3 {
                0 => b[i] = (next() % 128) as u8,
                1 => {
                    b.remove(i);
                }
                _ => b.insert(i, b"[]{}=,\"'\\#"[(next() % 10) as usize]),
            }
        }
        let _ = Cog::from_texts("x.cog.toml", &String::from_utf8_lossy(&b), base);
    }
}

#[test]
fn a_bench_with_a_missing_cog_reports_it_and_runs_nothing() {
    let mut doc = novo_core::Document::default();
    let (d, _) = doc
        .transact("Draw", |tx| {
            let d = tx.add_device(novo_core::DeviceTag::product("K1"), "")?;
            tx.set_property(
                d,
                novo_sim::cog::COG_KEY,
                Some(novo_core::Value::Text("nope.cog.toml".into())),
            )?;
            Ok(d)
        })
        .unwrap();
    let mut bench = CogBench::new();
    bench.sync(doc.project(), &|n| Err(format!("{n} was not found")));
    assert!(bench.is_empty());
    assert_eq!(bench.problems().len(), 1);
    assert_eq!(bench.problems()[0].device, d);
}

// ---- the loader ---------------------------------------------------------

fn temp(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("kc-cog-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn file_names_are_plain() {
    assert!(valid_file_name("pnoz-x3p.cog.toml"));
    for bad in [
        "x.toml",
        ".cog.toml",
        "a/b.cog.toml",
        "../x.cog.toml",
        "x.cog.toml.txt",
        "CON.cog.toml",
    ] {
        assert!(!valid_file_name(bad), "{bad}");
    }
}

#[test]
fn loading_reads_inside_the_folder_and_lists_what_it_finds() {
    let dir = temp("load");
    std::fs::write(dir.join("t.cog.toml"), TIMED_TOML).unwrap();
    std::fs::write(dir.join("on-delay.st"), TIMED_ST).unwrap();
    assert!(load_cog(&dir, "t.cog.toml").is_ok());
    // A program in a sub folder is fine.
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    std::fs::write(dir.join("sub").join("on-delay.st"), TIMED_ST).unwrap();
    std::fs::write(
        dir.join("s.cog.toml"),
        TIMED_TOML.replace("on-delay.st", "sub/on-delay.st"),
    )
    .unwrap();
    assert!(load_cog(&dir, "s.cog.toml").is_ok());
    // Missing, oversized and non UTF-8 programs.
    std::fs::write(
        dir.join("m.cog.toml"),
        TIMED_TOML.replace("on-delay.st", "gone.st"),
    )
    .unwrap();
    assert!(load_cog(&dir, "m.cog.toml").is_err());
    std::fs::write(dir.join("big.st"), vec![b'x'; 70_000]).unwrap();
    std::fs::write(
        dir.join("b.cog.toml"),
        TIMED_TOML.replace("on-delay.st", "big.st"),
    )
    .unwrap();
    assert!(load_cog(&dir, "b.cog.toml").unwrap_err().0.contains("over"));
    std::fs::write(dir.join("bin.st"), [0xff, 0xfe, 0x00]).unwrap();
    std::fs::write(
        dir.join("n.cog.toml"),
        TIMED_TOML.replace("on-delay.st", "bin.st"),
    )
    .unwrap();
    assert!(
        load_cog(&dir, "n.cog.toml")
            .unwrap_err()
            .0
            .contains("UTF-8")
    );
    // A directory named like a program is not a file.
    std::fs::create_dir_all(dir.join("d.st")).unwrap();
    std::fs::write(
        dir.join("d.cog.toml"),
        TIMED_TOML.replace("on-delay.st", "d.st"),
    )
    .unwrap();
    assert!(load_cog(&dir, "d.cog.toml").is_err());
    let listed = list_cogs(&dir);
    let names: Vec<&str> = listed.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        names,
        [
            "b.cog.toml",
            "d.cog.toml",
            "m.cog.toml",
            "n.cog.toml",
            "s.cog.toml",
            "t.cog.toml"
        ]
    );
    assert!(listed.iter().filter(|(_, r)| r.is_ok()).count() == 2);
    // Traversal in the TOML never reaches a file outside, even one that exists.
    let outside = dir
        .parent()
        .unwrap()
        .join(format!("kc-outside-{}.st", std::process::id()));
    std::fs::write(&outside, TIMED_ST).unwrap();
    let rel = format!("../{}", outside.file_name().unwrap().to_string_lossy());
    std::fs::write(
        dir.join("o.cog.toml"),
        TIMED_TOML.replace("on-delay.st", &rel),
    )
    .unwrap();
    assert!(load_cog(&dir, "o.cog.toml").is_err());
    let _ = std::fs::remove_file(outside);
    assert!(list_cogs(&dir.join("absent")).is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(unix)]
#[test]
fn symbolic_links_are_refused() {
    let dir = temp("link");
    let elsewhere = temp("link-target");
    std::fs::write(elsewhere.join("secret.st"), TIMED_ST).unwrap();
    std::os::unix::fs::symlink(elsewhere.join("secret.st"), dir.join("on-delay.st")).unwrap();
    std::fs::write(dir.join("t.cog.toml"), TIMED_TOML).unwrap();
    assert!(load_cog(&dir, "t.cog.toml").unwrap_err().0.contains("link"));
    // A linked sub folder too.
    std::os::unix::fs::symlink(&elsewhere, dir.join("sub")).unwrap();
    std::fs::write(
        dir.join("s.cog.toml"),
        TIMED_TOML.replace("on-delay.st", "sub/secret.st"),
    )
    .unwrap();
    assert!(load_cog(&dir, "s.cog.toml").unwrap_err().0.contains("link"));
    // And a linked .cog.toml.
    std::fs::write(elsewhere.join("x.cog.toml"), TIMED_TOML).unwrap();
    std::fs::write(dir.join("on-delay.st"), TIMED_ST).ok();
    std::os::unix::fs::symlink(elsewhere.join("x.cog.toml"), dir.join("l.cog.toml")).unwrap();
    assert!(load_cog(&dir, "l.cog.toml").is_err());
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(elsewhere);
}

#[cfg(any(unix, windows))]
#[test]
fn hard_links_are_refused() {
    let dir = temp("hard");
    let elsewhere = temp("hard-target");
    std::fs::write(elsewhere.join("secret.st"), TIMED_ST).unwrap();
    std::fs::hard_link(elsewhere.join("secret.st"), dir.join("on-delay.st")).unwrap();
    std::fs::write(dir.join("t.cog.toml"), TIMED_TOML).unwrap();
    assert!(
        load_cog(&dir, "t.cog.toml")
            .unwrap_err()
            .0
            .contains("hard link")
    );
    // A model file that is a second name of another file too.
    std::fs::write(elsewhere.join("x.cog.toml"), TIMED_TOML).unwrap();
    std::fs::hard_link(elsewhere.join("x.cog.toml"), dir.join("h.cog.toml")).unwrap();
    assert!(load_cog(&dir, "h.cog.toml").is_err());
    // A plain file next to them still loads.
    std::fs::remove_file(dir.join("on-delay.st")).unwrap();
    std::fs::write(dir.join("on-delay.st"), TIMED_ST).unwrap();
    assert!(load_cog(&dir, "t.cog.toml").is_ok());
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(elsewhere);
}

/// The Windows main thread has 1 MiB of stack and the app parses on it. The deepest legal nesting
/// (everything a 64 KiB program can hold) must be answered with an error, not a stack overflow.
#[test]
fn deep_nesting_does_not_overflow_a_one_mib_stack() {
    let run = |st: String| {
        std::thread::Builder::new()
            .stack_size(1 << 20)
            .spawn(move || {
                let _ = Cog::from_texts("t.cog.toml", TIMED_TOML, &st);
            })
            .unwrap()
            .join()
            .is_ok()
    };
    let n = 60_000;
    assert!(run(format!(
        "PROGRAM P\nx := {}1{};\nEND_PROGRAM",
        "(".repeat(n),
        ")".repeat(n)
    )));
    assert!(run(format!(
        "PROGRAM P\nx := {}TRUE;\nEND_PROGRAM",
        "NOT ".repeat(15_000)
    )));
    assert!(run(format!(
        "PROGRAM P\n{}END_IF;\nEND_PROGRAM",
        "IF TRUE THEN\n".repeat(4_000)
    )));
    assert!(run(format!(
        "PROGRAM P\n{}END_FOR;\nEND_PROGRAM",
        "FOR i := 1 TO 2 DO\n".repeat(3_000)
    )));
    assert!(run("(".repeat(60_000)));
}

// ---- findings of the security review ------------------------------------

#[test]
fn empty_loops_count_as_work() {
    let inner = "FOR j := 1 TO 1000 DO END_FOR; ".repeat(9);
    let st = format!(
        "VAR a AT %QX0.0 : BOOL; i : INT; j : INT; END_VAR FOR i := 1 TO 1000 DO {inner} END_FOR; a := TRUE;"
    );
    let cog = hostile(&st).unwrap();
    let started = std::time::Instant::now();
    assert!(
        cog.runtime().scan(1000).is_err(),
        "the budget counts loop rounds"
    );
    assert!(started.elapsed().as_millis() < 500);
}

#[test]
fn names_and_memory_and_pairs_are_bounded() {
    for bad in ["x~1.st", "CON .st", "con  .st", "a/PRN .st"] {
        let t = with("").replace("program = \"x.st\"", &format!("program = {bad:?}"));
        assert!(spec_err(&t).contains("program"), "{bad}");
    }
    let mem: String = (0..70)
        .map(|i| format!("m{i} AT %MX{i}.0 : BOOL; "))
        .collect();
    assert!(
        hostile(&format!("VAR a AT %QX0.0 : BOOL; {mem} END_VAR a := TRUE;"))
            .unwrap_err()
            .0
            .contains("memory")
    );
    // The same pair written twice is one pair.
    let t = with("").replace("[[\"13\",\"14\"]]", "[[\"13\",\"14\"],[\"13\",\"14\"]]");
    let cog = Cog::from_texts(
        "x.cog.toml",
        &t,
        "VAR a AT %QX0.0 : BOOL; END_VAR a := TRUE;",
    )
    .unwrap();
    match &cog.spec.outputs.values().next().unwrap() {
        novo_sim::cog::Action::SwitchContacts { pairs, .. } => assert_eq!(pairs.len(), 1),
        _ => panic!(),
    }
    // Too many pairs over the whole cog.
    let ins: String = (0..8)
        .map(|i| {
            let pairs: Vec<String> = (0..16).map(|k| format!("[\"a{i}{k}\",\"b\"]")).collect();
            format!(
                "\"%IX0.{i}\" = {{ sense = \"external_paths_closed\", pairs = [{}] }}\n",
                pairs.join(",")
            )
        })
        .collect();
    let t = format!(
        "[behavior]\nkind = \"plc_program\"\nprogram = \"x.st\"\n[behavior.inputs]\n{ins}[behavior.outputs]\n\"%QX0.0\" = {{ action = \"switch_contacts\", pairs = [[\"13\",\"14\"]], rest = \"open\" }}\n"
    );
    assert!(spec_err(&t).contains("pairs"));
}

#[test]
fn problems_are_capped_and_texts_are_clean() {
    let mut doc = novo_core::Document::default();
    doc.transact("Draw", |tx| {
        for i in 0..300 {
            let d = tx.add_device(novo_core::DeviceTag::product(format!("K{i}")), "")?;
            tx.set_property(
                d,
                novo_sim::cog::COG_KEY,
                Some(novo_core::Value::Text(format!("n{i}\u{202e}.cog.toml"))),
            )?;
        }
        Ok(())
    })
    .unwrap();
    let mut bench = CogBench::new();
    bench.sync(doc.project(), &|_| Err("bad".repeat(1000)));
    assert!(bench.problems().len() <= 66, "{}", bench.problems().len());
    assert!(
        bench
            .problems()
            .iter()
            .all(|p| p.text.chars().count() <= 201)
    );
    assert!(
        bench
            .problems()
            .iter()
            .all(|p| !p.text.contains('\u{202e}'))
    );
    assert!(bench.problems().last().unwrap().text.contains("more"));
}
