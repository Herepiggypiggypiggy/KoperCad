//! Online change: a new program text replaces the running one and the state carries over.

use novo_sim::program::{Controller, IoImage, Program, ScanConfig, Signal};

const V1: &str = "PROGRAM P\nVAR n : INT; keep : INT; old_only : INT; t : TON; kind : INT; END_VAR\nn := n + 1;\nold_only := 5;\nt(IN := TRUE, PT := T#1s);\nEND_PROGRAM";
const V2: &str = "PROGRAM P\nVAR n : INT; keep : INT; fresh : INT := 9; t : TON; kind : REAL; END_VAR\nn := n + 10;\nfresh := fresh + 1;\nt(IN := TRUE, PT := T#1s);\nEND_PROGRAM";

fn ctrl(src: &str) -> Controller {
    Controller::running(Program::parse(src).unwrap(), ScanConfig::cyclic_ms(100))
}

fn num(c: &Controller, name: &str) -> f64 {
    c.read(&Signal::parse(name)).unwrap_or(f64::NAN)
}

#[test]
fn variables_and_timers_keep_their_state_across_the_change() {
    let mut c = ctrl(V1);
    for _ in 0..5 {
        c.scan(&IoImage::new());
    }
    assert_eq!(num(&c, "n"), 5.0);
    c.runtime_mut().write_text("keep", "77").unwrap();
    let r = c.online_change(Program::parse(V2).unwrap());
    assert_eq!(
        num(&c, "keep"),
        77.0,
        "an untouched variable keeps its value"
    );
    assert_eq!(num(&c, "n"), 5.0, "the counter did not restart");
    assert_eq!(r.added, ["fresh"]);
    assert_eq!(r.removed, ["old_only"]);
    assert_eq!(r.retyped, ["kind"]);
    assert_eq!(r.kept, 3, "n, keep and the timer");
    assert!(r.summary().contains("new: fresh") && r.summary().contains("removed: old_only"));
    c.scan(&IoImage::new());
    assert_eq!(num(&c, "n"), 15.0, "the new body runs on the old value");
    assert_eq!(
        num(&c, "fresh"),
        10.0,
        "a new variable starts from its initial value"
    );
    // The timer had run for 5 scans of 100 ms; it finishes soon, not a full second later.
    assert_eq!(num(&c, "t.Q"), 0.0);
    for _ in 0..6 {
        c.scan(&IoImage::new());
    }
    assert_eq!(num(&c, "t.Q"), 1.0, "the timer's elapsed time carried over");
}

#[test]
fn mode_forces_and_trend_are_untouched() {
    let mut c = ctrl(V1);
    c.trend_add("n");
    assert!(c.force("%IX0.0", novo_sim::program::IoValue::Bool(true)));
    for _ in 0..3 {
        c.scan(&IoImage::new());
    }
    let samples = c.trend().samples().count();
    let forces = c.forces().len();
    c.online_change(Program::parse(V2).unwrap());
    assert!(c.is_running());
    assert_eq!(c.forces().len(), forces);
    assert_eq!(c.trend().samples().count(), samples);
    assert_eq!(c.trend().channels.len(), 1);
}

#[test]
fn a_snapshot_brings_back_values_and_timers_but_not_forces() {
    let mut c = ctrl(V1);
    for _ in 0..4 {
        c.scan(&IoImage::new());
    }
    let snap = c.snapshot_state();
    assert_eq!(snap.scans(), 4);
    for _ in 0..8 {
        c.scan(&IoImage::new());
    }
    assert_eq!(num(&c, "n"), 12.0);
    assert_eq!(num(&c, "t.Q"), 1.0);
    assert!(c.force("%IX0.0", novo_sim::program::IoValue::Bool(true)));
    assert!(c.restore_state(&snap));
    assert_eq!(num(&c, "n"), 4.0);
    assert_eq!(num(&c, "t.Q"), 0.0, "the timer is back at 400 ms");
    assert_eq!(c.forces().len(), 1, "forces are not part of a snapshot");
    c.scan(&IoImage::new());
    assert_eq!(num(&c, "n"), 5.0, "it runs on from there");
}

#[test]
fn going_back_to_a_snapshot_drops_the_trend_samples_after_it() {
    let mut c = ctrl(V1);
    c.trend_add("n");
    for _ in 0..4 {
        c.scan(&IoImage::new());
    }
    let snap = c.snapshot_state();
    for _ in 0..4 {
        c.scan(&IoImage::new());
    }
    assert!(c.restore_state(&snap));
    for _ in 0..2 {
        c.scan(&IoImage::new());
    }
    let scans: Vec<u64> = c.trend().samples().map(|s| s.scan).collect();
    assert!(
        scans.windows(2).all(|w| w[0] < w[1]),
        "scan numbers only go up: {scans:?}"
    );
    assert_eq!(*scans.last().unwrap(), 6);
}

#[test]
fn a_snapshot_of_another_program_is_refused() {
    let mut c = ctrl(V1);
    c.scan(&IoImage::new());
    let snap = c.snapshot_state();
    c.online_change(Program::parse(V2).unwrap());
    assert!(!c.restore_state(&snap), "the program changed since");
}

fn out_on(c: &Controller, address: &str) -> bool {
    use novo_sim::program::Address;
    c.runtime().output_bool(Address::parse(address).unwrap())
}

#[test]
fn an_output_the_new_text_no_longer_has_goes_off() {
    let v1 = "PROGRAM P\nVAR run AT %QX0.0 : BOOL; lamp AT %QX0.1 : BOOL; END_VAR\nrun := TRUE;\nlamp := TRUE;\nEND_PROGRAM";
    let v2 = "PROGRAM P\nVAR run AT %QX0.0 : BOOL; END_VAR\nrun := TRUE;\nEND_PROGRAM";
    let mut c = ctrl(v1);
    c.scan(&IoImage::new());
    assert!(out_on(&c, "%QX0.0") && out_on(&c, "%QX0.1"));
    let r = c.online_change(Program::parse(v2).unwrap());
    c.scan(&IoImage::new());
    assert!(
        out_on(&c, "%QX0.0"),
        "the output that is still there keeps running"
    );
    assert!(
        !out_on(&c, "%QX0.1"),
        "a contactor whose line was deleted must not stay on"
    );
    assert_eq!(r.outputs_off, ["%QX0.1"]);
    assert!(
        r.summary().contains("output gone, now off: %QX0.1"),
        "{}",
        r.summary()
    );
}

#[test]
fn a_changed_constant_uses_the_new_value_and_is_listed() {
    let v1 = "PROGRAM P\nVAR CONSTANT limit : INT := 5; END_VAR\nVAR out : INT; END_VAR\nout := limit;\nEND_PROGRAM";
    let v2 = "PROGRAM P\nVAR CONSTANT limit : INT := 9; END_VAR\nVAR out : INT; END_VAR\nout := limit;\nEND_PROGRAM";
    let mut c = ctrl(v1);
    c.scan(&IoImage::new());
    assert_eq!(num(&c, "out"), 5.0);
    let r = c.online_change(Program::parse(v2).unwrap());
    c.scan(&IoImage::new());
    assert_eq!(num(&c, "out"), 9.0, "the constant is part of the text");
    assert_eq!(r.constants, ["limit"]);
}

#[test]
fn an_edge_contact_keeps_its_memory_when_the_contacts_are_the_same_and_the_reset_is_listed_when_not()
 {
    let ladder = |extra: &str| {
        format!(
            "PROGRAM P\nVAR start AT %IX0.0 : BOOL; other AT %IX0.1 : BOOL; hits : INT; pulse : BOOL; END_VAR\nRUNG \"edge\"\n  {{ [P start] }} -- (pulse);\n{extra}\nEND_PROGRAM"
        )
    };
    let v1 = ladder("");
    let mut c = ctrl(&v1);
    let mut io = IoImage::new();
    io.insert("%IX0.0".into(), novo_sim::program::IoValue::Bool(true));
    c.scan(&io);
    c.scan(&io);
    // Same contacts: start is held, so no new edge after the change.
    let r = c.online_change(Program::parse(&ladder("(* a comment *)")).unwrap());
    assert!(!r.edge_memory_reset, "{}", r.summary());
    c.scan(&io);
    assert_eq!(num(&c, "pulse"), 0.0, "the held input gave no false edge");
    // A second edge contact before the first moves the numbering: listed, not silent.
    let v3 = "PROGRAM P\nVAR start AT %IX0.0 : BOOL; other AT %IX0.1 : BOOL; pulse : BOOL; p2 : BOOL; END_VAR\nRUNG \"a\"\n  { [P other] } -- (p2);\nRUNG \"edge\"\n  { [P start] } -- (pulse);\nEND_PROGRAM";
    let r = c.online_change(Program::parse(v3).unwrap());
    assert!(r.edge_memory_reset);
    assert!(
        r.summary().contains("edge contacts restarted"),
        "{}",
        r.summary()
    );
}

fn chart(initial: &str, second: &str) -> String {
    format!(
        "PROGRAM P\nVAR go AT %IX0.0 : BOOL; valve AT %QX0.0 : BOOL; END_VAR\nSFC \"Seq\"\n    INITIAL STEP {initial};\n    STEP {second};\n    ACTION {second}: valve := TRUE; END_ACTION\n    TRANSITION {initial} -> {second} WHEN go;\n    TRANSITION {second} -> {initial} WHEN NOT go;\nEND_SFC;\nEND_PROGRAM"
    )
}

#[test]
fn renaming_the_active_step_of_a_chart_restarts_it_instead_of_leaving_no_step_active() {
    let mut c = ctrl(&chart("idle", "run"));
    let mut on = IoImage::new();
    on.insert("%IX0.0".into(), novo_sim::program::IoValue::Bool(true));
    c.scan(&on);
    c.scan(&on);
    assert!(
        c.runtime()
            .output_bool(novo_sim::program::Address::parse("%QX0.0").unwrap()),
        "the second step is active and drives the valve"
    );
    // The active step is renamed.
    let r = c.online_change(Program::parse(&chart("idle", "working")).unwrap());
    assert_eq!(r.charts_restarted, ["Seq"]);
    assert!(r.summary().contains("chart restarted"), "{}", r.summary());
    let mut off = IoImage::new();
    off.insert("%IX0.0".into(), novo_sim::program::IoValue::Bool(false));
    c.scan(&off);
    c.scan(&off);
    assert!(
        !c.runtime()
            .output_bool(novo_sim::program::Address::parse("%QX0.0").unwrap()),
        "the chart is at its initial step, the valve is off"
    );
    c.scan(&on);
    c.scan(&on);
    assert!(
        c.runtime()
            .output_bool(novo_sim::program::Address::parse("%QX0.0").unwrap()),
        "and it still runs"
    );
    // Renaming the initial step while another is active gives one active step, not two.
    let mut c = ctrl(&chart("idle", "run"));
    c.scan(&on);
    c.scan(&on);
    let r = c.online_change(Program::parse(&chart("start", "run")).unwrap());
    assert_eq!(r.charts_restarted, ["Seq"]);
    let active = ["start_X", "run_X"]
        .iter()
        .filter(|n| num(&c, n) != 0.0)
        .count();
    assert_eq!(active, 1, "one step active after the change");
}

#[test]
fn a_chart_that_did_not_change_keeps_its_active_step() {
    let mut c = ctrl(&chart("idle", "run"));
    let mut on = IoImage::new();
    on.insert("%IX0.0".into(), novo_sim::program::IoValue::Bool(true));
    c.scan(&on);
    c.scan(&on);
    let r = c.online_change(
        Program::parse(&chart("idle", "run").replace("valve := TRUE", "valve := go")).unwrap(),
    );
    assert!(r.charts_restarted.is_empty());
    assert_eq!(num(&c, "run_X"), 1.0);
}

#[test]
fn two_edge_contacts_swapped_are_not_the_same_contacts() {
    let two = |first: &str, second: &str| {
        format!(
            "PROGRAM P\nVAR a AT %IX0.0 : BOOL; b AT %IX0.1 : BOOL; pa : BOOL; pb : BOOL; END_VAR\nRUNG \"one\"\n  {{ [P {first}] }} -- (pa);\nRUNG \"two\"\n  {{ [P {second}] }} -- (pb);\nEND_PROGRAM"
        )
    };
    let mut c = ctrl(&two("a", "b"));
    let mut io = IoImage::new();
    io.insert("%IX0.0".into(), novo_sim::program::IoValue::Bool(true));
    c.scan(&io);
    c.scan(&io);
    // The contacts' inputs swap places: the first rung now reads b, which is off.
    let r = c.online_change(Program::parse(&two("b", "a")).unwrap());
    let _ = r;
    c.scan(&io);
    assert_eq!(num(&c, "pb"), 0.0, "a held input gives no false edge");
}
