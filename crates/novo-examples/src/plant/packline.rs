//! Packaging line: a belt carries cases through three stations, each held by its own stopper.
//!
//! Station 1 loads four products with a cylinder, station 2 seals the case with a press and station 3
//! sticks a label on. A case is only good when it left with four products, a seal and a label, in
//! that order. Faults to plant: the sealer press does not come down, the loader short-stokes, a
//! station takes longer than the program expects. A stalled station backs the cases up behind it, and
//! the program raises an alarm after 6 s without progress at the loader or the press (the labeller
//! has no end switch to wait for).

use novo_scene3d::scene::{ItemKind, Scene};

use super::actuator::{Cylinder, CylinderDrive};
use super::cells::rows;
use super::demo::{Demo, DemoKind, FaultInfo, Operator, SignalRow};
use super::io::{IoImage, Plant};
use super::scene::{Builder, colour, lit, on_off, signal_label};

const PACKLINE_ST: &str = "\
(* Packaging line: three stations, each with a stopper (TRUE = raised, holds the case). A case that
   reaches a station is worked, the stopper drops, the case leaves, and the stopper rises again as soon
   as the case has left its eye (the 1 s timer after that only waits before the next case is taken). Station 1 loads 4 products (cylinder), station 2 seals (press),
   station 3 labels (1 s). If a station waits more than 6 s for its end switch, or for the case to
   leave once the stopper is down, the alarm lamp lights. Teaching example. *)
PROGRAM Packline
VAR
    eye1   AT %IX0.0 : BOOL;
    eye2   AT %IX0.1 : BOOL;
    eye3   AT %IX0.2 : BOOL;
    ld_back AT %IX0.3 : BOOL;   (* loader back *)
    ld_front AT %IX0.4 : BOOL;  (* loader front *)
    pr_up   AT %IX0.5 : BOOL;   (* press up *)
    pr_down AT %IX0.6 : BOOL;   (* press down *)
    start   AT %IX1.0 : BOOL;
    stop_ok AT %IX1.1 : BOOL;   (* stop, NC *)
    belt    AT %QX0.0 : BOOL;
    stop1   AT %QX0.1 : BOOL;
    stop2   AT %QX0.2 : BOOL;
    stop3   AT %QX0.3 : BOOL;
    loader  AT %QX0.4 : BOOL;
    press   AT %QX0.5 : BOOL;
    label   AT %QX0.6 : BOOL;
    alarm   AT %QX0.7 : BOOL;
    started : R_TRIG;
    run     : BOOL;
    s1      : INT;
    s2      : INT;
    s3      : INT;
    h1      : TON;
    h2      : TON;
    h3      : TON;
    c1      : TON;
    c2      : TON;
    c3      : TON;
    w1      : TON;
    w2      : TON;
    w3      : TON;
END_VAR

started(CLK := start);
run := (started.Q OR run) AND stop_ok;
belt := run;

(* Station 1: loader *)
IF s1 = 0 AND eye1 THEN s1 := 1; END_IF;
IF s1 = 1 AND ld_front THEN s1 := 2; END_IF;
h1(IN := s1 = 2, PT := T#300ms);
IF s1 = 2 AND h1.Q THEN s1 := 3; END_IF;
IF s1 = 3 AND ld_back THEN s1 := 4; END_IF;
IF s1 = 4 AND NOT eye1 THEN s1 := 5; END_IF;
c1(IN := s1 = 5, PT := T#1s);
IF s1 = 5 AND c1.Q THEN s1 := 0; END_IF;
loader := (s1 = 1 OR s1 = 2) AND run;
stop1 := NOT (s1 = 4);
w1(IN := (s1 = 1 OR s1 = 3 OR s1 = 4) AND run, PT := T#6s);

(* Station 2: sealing press *)
IF s2 = 0 AND eye2 THEN s2 := 1; END_IF;
IF s2 = 1 AND pr_down THEN s2 := 2; END_IF;
h2(IN := s2 = 2, PT := T#300ms);
IF s2 = 2 AND h2.Q THEN s2 := 3; END_IF;
IF s2 = 3 AND pr_up THEN s2 := 4; END_IF;
IF s2 = 4 AND NOT eye2 THEN s2 := 5; END_IF;
c2(IN := s2 = 5, PT := T#1s);
IF s2 = 5 AND c2.Q THEN s2 := 0; END_IF;
press := (s2 = 1 OR s2 = 2) AND run;
stop2 := NOT (s2 = 4);
w2(IN := (s2 = 1 OR s2 = 3 OR s2 = 4) AND run, PT := T#6s);

(* Station 3: labeller *)
IF s3 = 0 AND eye3 THEN s3 := 1; END_IF;
h3(IN := s3 = 1, PT := T#1s);
IF s3 = 1 AND h3.Q THEN s3 := 4; END_IF;
IF s3 = 4 AND NOT eye3 THEN s3 := 5; END_IF;
c3(IN := s3 = 5, PT := T#1s);
IF s3 = 5 AND c3.Q THEN s3 := 0; END_IF;
label := s3 = 1;
stop3 := NOT (s3 = 4);
w3(IN := s3 = 4 AND run, PT := T#6s);

alarm := w1.Q OR w2.Q OR w3.Q;
END_PROGRAM
";

const OPS: &[Operator] = &[
    Operator {
        label: "Start",
        address: "%IX1.0",
        momentary: true,
    },
    Operator {
        label: "Stop",
        address: "%IX1.1",
        momentary: true,
    },
    Operator {
        label: "Feed case",
        address: "%IX1.2",
        momentary: true,
    },
];

const BELT_LEN_M: f64 = 6.5;
const BELT_V: f64 = 0.25;
const CASE_LEN_M: f64 = 0.30;
const STATION_X: [f64; 3] = [1.5, 3.2, 4.9];
const STOP_OFFSET_M: f64 = 0.15;
const MIN_GAP_M: f64 = 0.05;
const FEED_X: f64 = 0.15;

#[derive(Clone, Copy, Debug)]
struct Case {
    /// Centre, m.
    x: f64,
    items: u32,
    sealed: bool,
    labelled: bool,
    /// Items were put in after the case was already sealed (wrong order).
    sealed_empty: bool,
}

/// The line.
pub struct PackLine {
    cases: Vec<Case>,
    loader: Cylinder,
    press: Cylinder,
    label_s: f64,
    good: u32,
    bad: u32,
    fed: u32,
    feed_was_down: bool,
    /// Fault: the press never comes down (valve stuck).
    pub press_stuck: bool,
    /// Fault: the loader only reaches this fraction of its stroke before the front switch.
    pub loader_weak: bool,
    /// Fault: the labeller's stopper stays up: the case never leaves station 3.
    pub stopper3_stuck: bool,
}

impl PackLine {
    pub fn new() -> Self {
        Self {
            cases: Vec::new(),
            loader: Cylinder::new(CylinderDrive::SingleActing, 0.8, 0.6),
            press: Cylinder::new(CylinderDrive::SingleActing, 0.6, 0.5),
            label_s: 0.0,
            good: 0,
            bad: 0,
            fed: 0,
            feed_was_down: false,
            press_stuck: false,
            loader_weak: false,
            stopper3_stuck: false,
        }
    }

    pub fn good(&self) -> u32 {
        self.good
    }

    pub fn bad(&self) -> u32 {
        self.bad
    }

    pub fn queue(&self) -> usize {
        self.cases.len()
    }

    fn at_station(&self, n: usize) -> Option<usize> {
        self.cases
            .iter()
            .position(|c| (c.x - STATION_X[n]).abs() < 0.12)
    }

    fn move_cases(&mut self, dt_s: f64, belt: bool, stoppers: [bool; 3]) {
        if !belt {
            return;
        }
        // Front to back: a case stops at a raised stopper or behind the case ahead.
        let mut order: Vec<usize> = (0..self.cases.len()).collect();
        order.sort_by(|&a, &b| self.cases[b].x.total_cmp(&self.cases[a].x));
        let mut ahead_rear: Option<f64> = None;
        for i in order {
            let mut limit = f64::INFINITY;
            for (n, raised) in stoppers.iter().enumerate() {
                let stop_front = STATION_X[n] + STOP_OFFSET_M;
                // A raised stopper holds a case whose front is not yet past it.
                if *raised && self.cases[i].x + CASE_LEN_M / 2.0 <= stop_front + 1e-9 {
                    limit = limit.min(stop_front - CASE_LEN_M / 2.0);
                }
            }
            if let Some(rear) = ahead_rear {
                limit = limit.min(rear - MIN_GAP_M - CASE_LEN_M / 2.0);
            }
            let c = &mut self.cases[i];
            c.x = (c.x + BELT_V * dt_s).min(limit.max(c.x));
            ahead_rear = Some(c.x - CASE_LEN_M / 2.0);
        }
    }
}

impl Default for PackLine {
    fn default() -> Self {
        Self::new()
    }
}

impl Plant for PackLine {
    fn step(&mut self, dt_s: f64, outputs: &IoImage) -> IoImage {
        let belt = outputs.bool_at("%QX0.0");
        let stoppers = [
            outputs.bool_at("%QX0.1"),
            outputs.bool_at("%QX0.2"),
            outputs.bool_at("%QX0.3") || self.stopper3_stuck,
        ];
        let load_cmd = outputs.bool_at("%QX0.4");
        let press_cmd = outputs.bool_at("%QX0.5") && !self.press_stuck;
        self.move_cases(dt_s, belt, stoppers);
        // A weak loader stalls at 60 % of its stroke and never reaches its front switch.
        let stop = if self.loader_weak { 0.6 } else { 1.0 };
        self.loader.step_to_stop(dt_s, load_cmd, false, stop);
        self.press.step(dt_s, press_cmd, false);

        // The loader front switch: a weak loader does not push far enough, and the switch does not
        // answer either. With a healthy loader the products drop into the case on reaching the front.
        if self.loader.front_switch()
            && let Some(i) = self.at_station(0)
            && self.cases[i].items == 0
        {
            self.cases[i].items = 4;
            if self.cases[i].sealed {
                self.cases[i].sealed_empty = true;
            }
        }
        if self.press.front_switch()
            && let Some(i) = self.at_station(1)
        {
            self.cases[i].sealed = true;
        }
        if outputs.bool_at("%QX0.6") {
            self.label_s += dt_s;
            if self.label_s >= 0.8
                && let Some(i) = self.at_station(2)
            {
                self.cases[i].labelled = true;
            }
        } else {
            self.label_s = 0.0;
        }
        // Cases leave at the end of the belt.
        let (gone, kept): (Vec<Case>, Vec<Case>) = self
            .cases
            .iter()
            .partition(|c| c.x - CASE_LEN_M / 2.0 >= BELT_LEN_M);
        self.cases = kept;
        for c in gone {
            if c.items == 4 && c.sealed && c.labelled && !c.sealed_empty {
                self.good += 1;
            } else {
                self.bad += 1;
            }
        }

        let mut inp = IoImage::new();
        for n in 0..3 {
            inp.set_bool(&format!("%IX0.{n}"), self.at_station(n).is_some());
        }
        inp.set_bool("%IX0.3", self.loader.back_switch());
        inp.set_bool("%IX0.4", self.loader.front_switch());
        inp.set_bool("%IX0.5", self.press.back_switch());
        inp.set_bool("%IX0.6", self.press.front_switch());
        inp
    }

    fn reset(&mut self) {
        let (p, l, t) = (self.press_stuck, self.loader_weak, self.stopper3_stuck);
        *self = Self::new();
        self.press_stuck = p;
        self.loader_weak = l;
        self.stopper3_stuck = t;
    }
}

const IDS: u64 = 1400;
const PK_BELT: u64 = IDS;
const PK_RAIL: u64 = IDS + 1; // 2
const PK_LEG: u64 = IDS + 3; // 4
const PK_STOP: u64 = IDS + 8; // 3
const PK_EYE: u64 = IDS + 12; // 3
const PK_LOADER: u64 = IDS + 16;
const PK_LOADROD: u64 = IDS + 17;
const PK_MAGAZINE: u64 = IDS + 18;
const PK_PRESS: u64 = IDS + 19;
const PK_PRESSROD: u64 = IDS + 20;
const PK_PRESSARM: u64 = IDS + 21;
const PK_LABEL: u64 = IDS + 22;
const PK_SW: u64 = IDS + 24; // 4
const PK_LOADTUBE: u64 = IDS + 28;
const PK_LAMP: u64 = IDS + 30; // + 31 post
const PK_CASE: u64 = IDS + 40; // up to 12 cases x 5 ids = 60 ids
/// The most cases on the belt: the picture has ids for this many, and the feed refuses a case beyond it.
const MAX_CASES: usize = 12;

impl Demo for PackLine {
    fn kind(&self) -> DemoKind {
        DemoKind::PackLine
    }

    fn program(&self) -> &'static str {
        PACKLINE_ST
    }

    fn operators(&self) -> &'static [Operator] {
        OPS
    }

    fn operator_defaults(&self) -> IoImage {
        let mut i = IoImage::new();
        i.set_bool("%IX1.1", true);
        i
    }

    fn faults(&self) -> Vec<FaultInfo> {
        vec![
            FaultInfo::new(
                "Press stuck up",
                "The press valve never opens: the case is never sealed",
                self.press_stuck,
            ),
            FaultInfo::new(
                "Loader weak",
                "The loader stalls at 60 % of its stroke: it never reaches its front switch, the case stays empty and the alarm comes after 6 s",
                self.loader_weak,
            ),
            FaultInfo::new(
                "Labeller stopper stuck up",
                "The stopper at station 3 never lets the case go: the labeller finishes, the case does not leave and the alarm comes after 6 s",
                self.stopper3_stuck,
            ),
        ]
    }

    fn set_fault(&mut self, name: &str, on: bool) {
        match name {
            "Press stuck up" => self.press_stuck = on,
            "Loader weak" => self.loader_weak = on,
            "Labeller stopper stuck up" => self.stopper3_stuck = on,
            _ => {}
        }
    }

    fn operators_changed(&mut self, operator: &IoImage) {
        let down = operator.bool_at("%IX1.2");
        if down && !self.feed_was_down {
            let room = self
                .cases
                .iter()
                .all(|c| c.x - CASE_LEN_M / 2.0 > FEED_X + CASE_LEN_M / 2.0 + MIN_GAP_M);
            if room && self.cases.len() < MAX_CASES {
                self.cases.push(Case {
                    x: FEED_X,
                    items: 0,
                    sealed: false,
                    labelled: false,
                    sealed_empty: false,
                });
                self.fed += 1;
            }
        }
        self.feed_was_down = down;
    }

    fn signals(&self, inputs: &IoImage, outputs: &IoImage) -> Vec<SignalRow> {
        rows(
            &[
                ("B1 case at loader", "%IX0.0", false),
                ("B2 case at press", "%IX0.1", false),
                ("B3 case at labeller", "%IX0.2", false),
                ("B4 loader back", "%IX0.3", false),
                ("B5 loader front", "%IX0.4", false),
                ("B6 press up", "%IX0.5", false),
                ("B7 press down", "%IX0.6", false),
                ("M1 belt", "%QX0.0", true),
                ("Y1 stopper 1", "%QX0.1", true),
                ("Y2 stopper 2", "%QX0.2", true),
                ("Y3 stopper 3", "%QX0.3", true),
                ("Y4 loader", "%QX0.4", true),
                ("Y5 press", "%QX0.5", true),
                ("Y6 labeller", "%QX0.6", true),
                ("H1 alarm", "%QX0.7", true),
            ],
            inputs,
            outputs,
        )
    }

    fn scene(&self, inputs: &IoImage, outputs: &IoImage) -> Scene {
        let len = (BELT_LEN_M * 1000.0) as f32;
        let mut b = Builder::new(len + 600.0, 2_600.0);
        let x_mid = len / 2.0;
        let belt_on = outputs.bool_at("%QX0.0");
        b.bx(
            ItemKind::Other,
            PK_BELT,
            (x_mid, 0.0, 600.0),
            (len, 500.0, 60.0),
            if belt_on {
                colour::BELT_RUN
            } else {
                colour::BELT_STOP
            },
            Some(signal_label("M1 belt", "%QX0.0", on_off(belt_on))),
        );
        for (n, y) in [-290.0_f32, 290.0].into_iter().enumerate() {
            b.bx(
                ItemKind::Other,
                PK_RAIL + n as u64,
                (x_mid, y, 660.0),
                (len, 30.0, 70.0),
                colour::STEEL,
                None,
            );
        }
        for (n, x) in [200.0_f32, len - 200.0].into_iter().enumerate() {
            for (m, y) in [-250.0_f32, 250.0].into_iter().enumerate() {
                b.bx(
                    ItemKind::Other,
                    PK_LEG + (n * 2 + m) as u64,
                    (x, y, 0.0),
                    (60.0, 60.0, 600.0),
                    colour::STEEL_DARK,
                    None,
                );
            }
        }
        for (n, station_x) in STATION_X.iter().enumerate() {
            let sx = (station_x * 1000.0) as f32;
            let raised =
                outputs.bool_at(&format!("%QX0.{}", 1 + n)) || (n == 2 && self.stopper3_stuck);
            let eye = inputs.bool_at(&format!("%IX0.{n}"));
            b.bx(
                ItemKind::Device,
                PK_STOP + n as u64,
                (
                    sx + (STOP_OFFSET_M * 1000.0) as f32 + 20.0,
                    0.0,
                    660.0 + if raised { 0.0 } else { -90.0 },
                ),
                (40.0, 300.0, 200.0),
                lit(raised),
                Some(signal_label(
                    &format!("Y{} stopper {}", n + 1, n + 1),
                    &format!("%QX0.{}", 1 + n),
                    &format!(
                        "{} ({})",
                        on_off(outputs.bool_at(&format!("%QX0.{}", 1 + n))),
                        if raised { "RAISED" } else { "down" }
                    ),
                )),
            );
            b.bx(
                ItemKind::Device,
                PK_EYE + n as u64,
                (sx, -335.0, 700.0),
                (60.0, 60.0, 60.0),
                lit(eye),
                Some(signal_label(
                    &format!("B{} case", n + 1),
                    &format!("%IX0.{n}"),
                    on_off(eye),
                )),
            );
        }
        // Loader: magazine and a cylinder at station 1 pushing across the belt.
        let lx = (STATION_X[0] * 1000.0) as f32;
        let ld = self.loader.position() as f32;
        b.bx(
            ItemKind::Other,
            PK_MAGAZINE,
            (lx, 700.0, 640.0),
            (260.0, 200.0, 360.0),
            colour::LONG_PRODUCT,
            None,
        );
        b.bx(
            ItemKind::Device,
            PK_LOADER,
            (lx, 620.0, 660.0),
            (120.0, 120.0, 100.0),
            lit(outputs.bool_at("%QX0.4")),
            Some(signal_label(
                "Y4 loader",
                "%QX0.4",
                on_off(outputs.bool_at("%QX0.4")),
            )),
        );
        b.bx(
            ItemKind::Other,
            PK_LOADROD,
            (lx, 600.0 - ld * 260.0, 700.0),
            (40.0, 40.0 + ld * 220.0, 40.0),
            colour::STEEL,
            None,
        );
        // Press at station 2 comes down on the case.
        let px = (STATION_X[1] * 1000.0) as f32;
        let pd = self.press.position() as f32;
        for (n, y) in [-240.0_f32, 240.0].into_iter().enumerate() {
            b.bx(
                ItemKind::Other,
                PK_PRESS + n as u64 * (PK_PRESSROD - PK_PRESS),
                (px, y, 660.0),
                (60.0, 60.0, 900.0),
                colour::STEEL,
                None,
            );
        }
        b.bx(
            ItemKind::Device,
            PK_PRESSARM,
            (px, 10.0, 1_500.0 - pd * 680.0),
            (240.0, 480.0, 70.0),
            lit(outputs.bool_at("%QX0.5")),
            Some(signal_label(
                "Y5 press",
                "%QX0.5",
                on_off(outputs.bool_at("%QX0.5")),
            )),
        );
        // Labeller at station 3: a dispenser that flashes while it works, held over the belt by a post.
        let tx = (STATION_X[2] * 1000.0) as f32;
        b.bx(
            ItemKind::Other,
            PK_LABEL + 1,
            (tx, 630.0, 0.0),
            (60.0, 60.0, 1_100.0),
            colour::STEEL_DARK,
            None,
        );
        b.bx(
            ItemKind::Device,
            PK_LABEL,
            (tx, 520.0, 900.0),
            (200.0, 160.0, 200.0),
            lit(outputs.bool_at("%QX0.6")),
            Some(signal_label(
                "Y6 labeller",
                "%QX0.6",
                on_off(outputs.bool_at("%QX0.6")),
            )),
        );
        b.bx(
            ItemKind::Other,
            PK_LOADTUBE,
            (lx - 70.0, 400.0, 690.0),
            (20.0, 300.0, 20.0),
            colour::STEEL,
            None,
        );
        for (n, (name, address, on)) in [
            ("B4 loader back", "%IX0.3", inputs.bool_at("%IX0.3")),
            ("B5 loader front", "%IX0.4", inputs.bool_at("%IX0.4")),
            ("B6 press up", "%IX0.5", inputs.bool_at("%IX0.5")),
            ("B7 press down", "%IX0.6", inputs.bool_at("%IX0.6")),
        ]
        .into_iter()
        .enumerate()
        {
            // The loader's switches sit on a tube along its stroke, the press's on its right post.
            let (x, y, z) = match n {
                0 => (lx - 70.0, 630.0, 700.0),
                1 => (lx - 70.0, 400.0, 700.0),
                2 => (px + 55.0, 240.0, 1_400.0),
                _ => (px + 55.0, 240.0, 800.0),
            };
            b.bx(
                ItemKind::Device,
                PK_SW + n as u64,
                (x, y, z),
                (50.0, 50.0, 50.0),
                lit(on),
                Some(signal_label(name, address, on_off(on))),
            );
        }
        let alarm = outputs.bool_at("%QX0.7");
        b.bx(
            ItemKind::Other,
            PK_LAMP + 1,
            (len - 100.0, 500.0, 0.0),
            (30.0, 30.0, 700.0),
            colour::STEEL_DARK,
            None,
        );
        b.bx(
            ItemKind::Device,
            PK_LAMP,
            (len - 100.0, 500.0, 700.0),
            (80.0, 80.0, 120.0),
            if alarm {
                colour::BEAM_BLOCKED
            } else {
                colour::DARK
            },
            Some(signal_label("H1 alarm", "%QX0.7", on_off(alarm))),
        );
        // Cases with their contents, seal strip and label.
        for (n, c) in self.cases.iter().take(MAX_CASES).enumerate() {
            let id = PK_CASE + (n * 5) as u64;
            let cx = (c.x * 1000.0) as f32;
            b.bx(
                ItemKind::Other,
                id,
                (cx, 120.0, 660.0),
                (300.0, 260.0, 160.0),
                colour::SHORT_PRODUCT,
                None,
            );
            if c.items == 4 {
                b.bx(
                    ItemKind::Other,
                    id + 1,
                    (cx, 150.0, 700.0),
                    (230.0, 200.0, 110.0),
                    colour::LONG_PRODUCT,
                    None,
                );
            }
            if c.sealed {
                b.bx(
                    ItemKind::Other,
                    id + 2,
                    (cx, 215.0, 820.0),
                    (300.0, 70.0, 10.0),
                    colour::STEEL,
                    None,
                );
            }
            if c.labelled {
                b.bx(
                    ItemKind::Other,
                    id + 3,
                    (cx, -14.0, 700.0),
                    (160.0, 8.0, 90.0),
                    colour::LIT,
                    None,
                );
            }
        }
        b.scene
    }

    fn status(&self) -> Vec<(String, String)> {
        vec![
            ("Good cases".into(), self.good.to_string()),
            ("Bad cases".into(), self.bad.to_string()),
            ("On the belt".into(), self.cases.len().to_string()),
            ("Fed".into(), self.fed.to_string()),
            (
                "Now".into(),
                if self.press.position() > 0.5 {
                    "sealing a case"
                } else if self.loader.position() > 0.3 {
                    "loading a case"
                } else {
                    "waiting for a case"
                }
                .into(),
            ),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plant::demo::CoSim;

    fn press_button(sim: &mut CoSim, address: &str) {
        sim.set_operator(address, true);
        sim.advance(0.2);
        sim.set_operator(address, false);
    }

    fn get(sim: &CoSim, key: &str) -> String {
        sim.demo
            .status()
            .into_iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v)
            .unwrap_or_default()
    }

    #[test]
    fn a_case_goes_through_all_three_stations_and_leaves_good() {
        // Hand count: 1.35 m to station 1 at 0.25 m/s is 5.4 s; loader 0.8 s out + 0.3 s + 0.6 s
        // back; the stopper drops, the case needs 1.7 m (6.8 s) to station 2; press 0.6 + 0.3 +
        // 0.5; 6.8 s to station 3; label 1 s; and 6.5 - 4.9 + 0.15 = 1.75 m to leave: about 7 s.
        // About 38 s from feeding in all.
        let mut sim = CoSim::new(DemoKind::PackLine).unwrap();
        sim.advance(0.3);
        press_button(&mut sim, "%IX1.0");
        press_button(&mut sim, "%IX1.2");
        let mut t = 0.0;
        while get(&sim, "Good cases") == "0" && t < 80.0 {
            sim.advance(0.5);
            t += 0.5;
        }
        assert_eq!(get(&sim, "Good cases"), "1", "t = {t}");
        assert!(t > 28.0 && t < 50.0, "{t}");
        assert_eq!(get(&sim, "Bad cases"), "0");
    }

    /// Start held while Stop is pressed and let go again does not start the belt: a start is one press.
    #[test]
    fn a_held_start_does_not_restart_the_line_when_stop_is_let_go() {
        let mut sim = CoSim::new(DemoKind::PackLine).unwrap();
        sim.advance(0.3);
        press_button(&mut sim, "%IX1.0");
        sim.advance(1.0);
        assert!(sim.outputs().bool_at("%QX0.0"), "the belt runs after Start");
        sim.set_operator("%IX1.0", true);
        sim.advance(0.5);
        sim.set_operator("%IX1.1", false);
        sim.advance(1.0);
        assert!(!sim.outputs().bool_at("%QX0.0"), "Stop stops the belt");
        sim.set_operator("%IX1.1", true);
        sim.advance(2.0);
        assert!(
            !sim.outputs().bool_at("%QX0.0"),
            "the belt must stay off while Start is only held"
        );
    }

    #[test]
    fn three_cases_fed_together_all_come_out_good() {
        let mut sim = CoSim::new(DemoKind::PackLine).unwrap();
        sim.advance(0.3);
        press_button(&mut sim, "%IX1.0");
        for _ in 0..3 {
            press_button(&mut sim, "%IX1.2");
            sim.advance(2.5);
        }
        sim.advance(120.0);
        assert_eq!(get(&sim, "Good cases"), "3");
        assert_eq!(get(&sim, "Bad cases"), "0");
    }

    #[test]
    fn a_weak_loader_stalls_part_way_and_the_alarm_comes() {
        let mut p = PackLine::new();
        p.loader_weak = true;
        let mut sim = CoSim::with_demo(Box::new(p), PACKLINE_ST).unwrap();
        sim.advance(0.3);
        press_button(&mut sim, "%IX1.0");
        press_button(&mut sim, "%IX1.2");
        sim.advance(25.0);
        assert!(
            !sim.inputs().bool_at("%IX0.4"),
            "the front switch of a stalled loader"
        );
        assert!(
            !sim.inputs().bool_at("%IX0.3"),
            "the loader is out, not at its back switch"
        );
        assert!(sim.outputs().bool_at("%QX0.7"), "alarm lamp");
        assert_eq!(get(&sim, "Good cases"), "0");
    }

    #[test]
    fn a_stuck_labeller_stopper_holds_the_case_and_the_alarm_comes() {
        let mut p = PackLine::new();
        p.stopper3_stuck = true;
        let mut sim = CoSim::with_demo(Box::new(p), PACKLINE_ST).unwrap();
        sim.advance(0.3);
        press_button(&mut sim, "%IX1.0");
        press_button(&mut sim, "%IX1.2");
        sim.advance(60.0);
        assert!(
            sim.inputs().bool_at("%IX0.2"),
            "the case still stands at station 3"
        );
        assert!(sim.outputs().bool_at("%QX0.7"), "alarm lamp");
        assert_eq!(get(&sim, "Good cases"), "0");
    }

    #[test]
    fn stopping_the_line_with_cases_at_the_stations_gives_no_alarm_and_holds_the_loader_and_press()
    {
        for delay in [0.5, 1.5, 3.0, 5.0, 7.0, 9.0, 11.0] {
            let mut sim = CoSim::new(DemoKind::PackLine).unwrap();
            sim.advance(0.3);
            press_button(&mut sim, "%IX1.0");
            press_button(&mut sim, "%IX1.2");
            sim.advance(delay);
            sim.set_operator("%IX1.1", false); // Stop is a normally closed contact
            for _ in 0..200 {
                sim.advance(0.1);
                let o = sim.outputs();
                assert!(
                    !o.bool_at("%QX0.7"),
                    "delay {delay}: alarm after a deliberate stop, {:?}",
                    sim.demo.status()
                );
                assert!(
                    !o.bool_at("%QX0.4") && !o.bool_at("%QX0.5"),
                    "delay {delay}: loader or press driven while stopped"
                );
            }
        }
    }

    #[test]
    fn a_healthy_line_raises_no_alarm_while_it_runs_cases() {
        let mut sim = CoSim::new(DemoKind::PackLine).unwrap();
        sim.advance(0.3);
        press_button(&mut sim, "%IX1.0");
        for _ in 0..3 {
            press_button(&mut sim, "%IX1.2");
            for _ in 0..200 {
                sim.advance(0.1);
                assert!(
                    !sim.outputs().bool_at("%QX0.7"),
                    "alarm on a healthy line: {:?}, outputs {:?}",
                    sim.demo.status(),
                    sim.outputs()
                );
            }
        }
        for _ in 0..300 {
            sim.advance(0.1);
            assert!(!sim.outputs().bool_at("%QX0.7"), "alarm on a healthy line");
        }
        assert_eq!(get(&sim, "Good cases"), "3");
    }

    #[test]
    fn a_stuck_press_stalls_the_line_and_lights_the_alarm() {
        let mut p = PackLine::new();
        p.press_stuck = true;
        let mut sim = CoSim::with_demo(Box::new(p), PACKLINE_ST).unwrap();
        sim.advance(0.3);
        press_button(&mut sim, "%IX1.0");
        for _ in 0..3 {
            press_button(&mut sim, "%IX1.2");
            sim.advance(2.5);
        }
        sim.advance(60.0);
        assert_eq!(get(&sim, "Good cases"), "0");
        assert!(sim.outputs().bool_at("%QX0.7"), "alarm lamp");
        // The cases queue up behind the stalled one.
        assert_eq!(get(&sim, "On the belt"), "3");
    }

    #[test]
    fn a_program_that_seals_before_loading_makes_bad_cases() {
        // Swap the loader's trigger onto station 2's eye: the case is sealed with nothing in it
        // and then loaded: a case that fails the order check.
        let mut line = PackLine::new();
        line.cases.push(Case {
            x: 1.5,
            items: 0,
            sealed: true,
            labelled: false,
            sealed_empty: false,
        });
        line.loader.step(1.0, true, false);
        let out = IoImage::new();
        line.step(0.01, &out);
        assert!(line.cases[0].sealed_empty);
    }

    #[test]
    fn stopper_holds_a_case_at_its_station() {
        let mut p = PackLine::new();
        p.cases.push(Case {
            x: 1.0,
            items: 0,
            sealed: false,
            labelled: false,
            sealed_empty: false,
        });
        let mut out = IoImage::new();
        out.set_bool("%QX0.0", true);
        out.set_bool("%QX0.1", true);
        for _ in 0..2000 {
            p.step(0.01, &out);
        }
        // Front at 1.5 + 0.15 = 1.65 m, centre 0.15 m behind: 1.5 m.
        assert!((p.cases[0].x - 1.5).abs() < 1e-6, "{}", p.cases[0].x);
    }

    #[test]
    fn no_part_of_the_picture_stands_loose() {
        let mut p = PackLine::new();
        p.cases.push(Case {
            x: 1.0,
            items: 4,
            sealed: true,
            labelled: true,
            sealed_empty: false,
        });
        let scene = p.scene(&IoImage::new(), &IoImage::new());
        let loose = crate::plant::scene::loose_items(&scene, 30.0);
        assert!(loose.is_empty(), "items that touch nothing: {loose:?}");
    }

    #[test]
    fn the_feed_stops_at_twelve_cases_and_every_one_is_drawn() {
        let mut p = PackLine::new();
        // Twelve cases fill the belt behind a stuck stopper; a thirteenth is asked for.
        for n in 0..MAX_CASES {
            p.cases.push(Case {
                x: 0.6 + n as f64 * 0.12,
                items: 0,
                sealed: false,
                labelled: false,
                sealed_empty: false,
            });
        }
        let mut op = IoImage::new();
        op.set_bool("%IX1.2", true);
        p.operators_changed(&op);
        assert_eq!(
            p.cases.len(),
            MAX_CASES,
            "a case beyond the picture's room was fed"
        );
        let drawn = |q: &PackLine| q.scene(&IoImage::new(), &IoImage::new()).items.len();
        let mut fewer = PackLine::new();
        fewer.cases = p.cases[1..].to_vec();
        assert_eq!(
            drawn(&p) - drawn(&fewer),
            drawn_per_case(),
            "the last case is not drawn"
        );
    }

    /// Items one more case adds to the picture.
    fn drawn_per_case() -> usize {
        let mut a = PackLine::new();
        let before = a.scene(&IoImage::new(), &IoImage::new()).items.len();
        a.cases.push(Case {
            x: 1.0,
            items: 0,
            sealed: false,
            labelled: false,
            sealed_empty: false,
        });
        a.scene(&IoImage::new(), &IoImage::new()).items.len() - before
    }

    #[test]
    fn a_label_stands_on_the_front_of_its_case_and_the_products_stay_inside() {
        let mut p = PackLine::new();
        p.cases.push(Case {
            x: 1.0,
            items: 4,
            sealed: true,
            labelled: true,
            sealed_empty: false,
        });
        let scene = p.scene(&IoImage::new(), &IoImage::new());
        let b = |raw: u64| {
            let i = scene.items.iter().find(|i| i.id.raw == raw).unwrap();
            scene.world_bounds(i)
        };
        let (case, products, label) = (b(PK_CASE), b(PK_CASE + 1), b(PK_CASE + 3));
        // Plant y runs away from the viewer; scene z is minus y. The label is in front of the case's front face.
        assert!(
            label.min.z >= case.max.z - 1.0 && label.max.z > case.max.z,
            "label {label:?} case {case:?}"
        );
        assert!(
            products.max.y <= case.max.y - 1.0,
            "products {products:?} case {case:?}"
        );
    }

    #[test]
    fn a_stuck_up_labeller_stopper_is_drawn_raised() {
        let mut p = PackLine::new();
        p.stopper3_stuck = true;
        let scene = p.scene(&IoImage::new(), &IoImage::new());
        let stop = scene
            .items
            .iter()
            .find(|i| i.id.raw == PK_STOP + 2)
            .unwrap();
        assert!(
            stop.label.as_deref().unwrap().contains("off (RAISED)"),
            "{:?}",
            stop.label
        );
        let mut ok = PackLine::new();
        let scene = ok.scene(&IoImage::new(), &IoImage::new());
        ok.stopper3_stuck = false;
        let stop = scene
            .items
            .iter()
            .find(|i| i.id.raw == PK_STOP + 2)
            .unwrap();
        assert!(stop.label.as_deref().unwrap().contains("off (down)"));
    }

    #[test]
    fn scene_ids_are_unique() {
        let mut p = PackLine::new();
        for k in 0..4 {
            p.cases.push(Case {
                x: 0.5 + k as f64,
                items: 4,
                sealed: true,
                labelled: true,
                sealed_empty: false,
            });
        }
        let scene = p.scene(&IoImage::new(), &IoImage::new());
        let mut ids: Vec<_> = scene.items.iter().map(|i| format!("{:?}", i.id)).collect();
        let n = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), n);
    }
}
