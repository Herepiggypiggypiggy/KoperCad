//! Warehouse lane with a stacker crane: six rack columns of three levels, a dock where pallets come in
//! and leave, a travelling mast, a lifting carriage and a telescopic fork.
//!
//! Both axes are two-speed drives with ramps and a brake, and both report their position as an
//! encoder in counts (0..27648 over 12 m for the travel, over 4 m for the lift). The program decides
//! when to switch from fast to slow and when to stop, so the stopping distance (v^2 / 2a) matters:
//! it takes a program that gets it right to put the fork into a rack opening within 30 mm. A fork
//! that goes into a slot out of line counts a collision. A planted encoder offset shows exactly that.

use novo_scene3d::scene::{ItemKind, Scene};

use super::actuator::{Cylinder, CylinderDrive};
use super::cells::rows;
use super::demo::{Demo, DemoKind, FaultInfo, Operator, SignalRow};
use super::io::{IoImage, IoValue, Plant};
use super::scene::{Builder, colour, lit, on_off, signal_label};

const STACKER_ST: &str = "\
(* Stacker crane: Store takes the pallet from the dock to the next free rack slot, Retrieve brings the
   last stored pallet back to the dock. Position control on the two encoders: fast far away, slow
   near the target, stop inside 15 mm. The fork goes in below a pallet, lifts, comes back (pick) or
   goes in with the pallet high, lowers and comes back (place). Teaching example. *)
PROGRAM Stacker
VAR
    f_back  AT %IX0.0 : BOOL;
    f_front AT %IX0.1 : BOOL;
    dock    AT %IX0.2 : BOOL;
    loaded  AT %IX0.3 : BOOL;
    xc      AT %IW64 : INT;
    yc      AT %IW66 : INT;
    store   AT %IX1.0 : BOOL;
    fetch   AT %IX1.1 : BOOL;
    x_fwd   AT %QX0.0 : BOOL;
    x_rev   AT %QX0.1 : BOOL;
    x_fast  AT %QX0.2 : BOOL;
    y_up    AT %QX0.3 : BOOL;
    y_down  AT %QX0.4 : BOOL;
    y_fast  AT %QX0.5 : BOOL;
    fk_out  AT %QX0.6 : BOOL;
    fk_in   AT %QX0.7 : BOOL;
    x       : REAL;
    y       : REAL;
    ex      : REAL;
    ey      : REAL;
    xt      : REAL;
    yt      : REAL;
    xs      : REAL;
    ys      : REAL;
    xd      : REAL;
    yd      : REAL;
    col     : INT;
    lvl     : INT;
    stored  : INT;
    job     : INT;
    step    : INT;
    want    : INT;
    owed    : INT;
    have    : INT;
    out_on_dock : BOOL;
    store_edge : R_TRIG;
    store_q : BOOL;
    fetch_edge : R_TRIG;
    in_pos  : BOOL;
    pos_ok  : TON;
END_VAR

x := INT_TO_REAL(xc) * 12.0 / 27648.0;
y := INT_TO_REAL(yc) * 4.0 / 27648.0;
ex := xt - x;
ey := yt - y;

x_fwd := FALSE; x_rev := FALSE; x_fast := FALSE;
y_up := FALSE; y_down := FALSE; y_fast := FALSE;
IF step = 1 OR step = 3 OR step = 5 OR step = 7 THEN
    IF ex > 0.015 THEN
        x_fwd := TRUE;
        x_fast := ex > 0.9;
    END_IF;
    IF ex < -0.015 THEN
        x_rev := TRUE;
        x_fast := ex < -0.9;
    END_IF;
    IF ey > 0.01 THEN
        y_up := TRUE;
        y_fast := ey > 0.25;
    END_IF;
    IF ey < -0.01 THEN
        y_down := TRUE;
        y_fast := ey < -0.25;
    END_IF;
END_IF;
in_pos := ex < 0.02 AND ex > -0.02 AND ey < 0.012 AND ey > -0.012;
pos_ok(IN := in_pos AND (step = 1 OR step = 3 OR step = 5 OR step = 7), PT := T#500ms);

(* Retrieves pressed while the crane is busy are counted and taken up one by one. An order is taken only while
   there is a pallet to give: the ones in the racks, plus the one the fork is bringing in, minus the one it
   has already put on the dock. owed counts the orders still to deliver. *)
owed := want;
IF job = 2 AND step <= 6 THEN
    owed := owed + 1;
END_IF;
have := stored;
IF job = 1 AND (step >= 4 OR loaded) THEN
    have := have + 1;
END_IF;
IF job = 2 AND step >= 7 THEN
    have := have - 1;
END_IF;
fetch_edge(CLK := fetch);
IF fetch_edge.Q AND NOT dock AND owed < have THEN
    want := want + 1;
END_IF;
(* A pallet the crane brought out is the customer's: Store does not take it back in. *)
IF NOT dock THEN
    out_on_dock := FALSE;
END_IF;
IF job = 2 AND step >= 7 THEN
    out_on_dock := TRUE;
END_IF;
(* A Store pressed while the crane is busy is remembered too: the pallet waits on the dock. *)
store_edge(CLK := store);
IF store_edge.Q THEN
    store_q := TRUE;
END_IF;
IF step = 0 THEN
    IF store_q AND dock AND NOT out_on_dock AND stored < 18 THEN
        store_q := FALSE;
        xs := 0.4; ys := 0.54;
        xd := 1.5 + 1.5 * INT_TO_REAL(col);
        yd := 0.66 + 1.2 * INT_TO_REAL(lvl);
        job := 1;
        xt := xs; yt := ys;
        step := 1;
    ELSIF want > 0 AND NOT dock AND stored > 0 THEN
        want := want - 1;
        IF lvl = 0 THEN
            col := col - 1;
            lvl := 2;
        ELSE
            lvl := lvl - 1;
        END_IF;
        xs := 1.5 + 1.5 * INT_TO_REAL(col);
        ys := 0.54 + 1.2 * INT_TO_REAL(lvl);
        xd := 0.4; yd := 0.66;
        job := 2;
        xt := xs; yt := ys;
        step := 1;
    END_IF;
END_IF;
IF step = 1 AND pos_ok.Q THEN
    step := 2;
END_IF;
fk_out := step = 2 OR step = 6;
IF step = 2 AND f_front THEN
    yt := ys + 0.12;
    step := 3;
END_IF;
IF step = 3 AND pos_ok.Q THEN
    step := 4;
END_IF;
fk_in := step = 4 OR step = 8;
IF step = 4 AND f_back AND loaded THEN
    xt := xd; yt := yd;
    step := 5;
END_IF;
IF step = 5 AND pos_ok.Q THEN
    step := 6;
END_IF;
IF step = 6 AND f_front THEN
    yt := yd - 0.12;
    step := 7;
END_IF;
IF step = 7 AND pos_ok.Q THEN
    step := 8;
END_IF;
IF step = 8 AND f_back AND NOT loaded THEN
    IF job = 1 THEN
        stored := stored + 1;
        lvl := lvl + 1;
        IF lvl = 3 THEN
            lvl := 0;
            col := col + 1;
        END_IF;
    ELSE
        stored := stored - 1;
    END_IF;
    job := 0;
    step := 0;
END_IF;
END_PROGRAM
";

const OPS: &[Operator] = &[
    Operator {
        label: "Store",
        address: "%IX1.0",
        momentary: true,
    },
    Operator {
        label: "Retrieve",
        address: "%IX1.1",
        momentary: true,
    },
];

const COLS: usize = 6;
const LEVELS: usize = 3;
const COL_X0_M: f64 = 1.5;
const COL_PITCH_M: f64 = 1.5;
const LEVEL_REST0_M: f64 = 0.6;
const LEVEL_PITCH_M: f64 = 1.2;
const DOCK_REST_M: f64 = 0.6;
const DOCK_X_M: f64 = 0.4;
const TRAVEL_M: f64 = 12.0;
const MAST_M: f64 = 4.0;
/// The fork rides this far under and over the pallet's rest height.
const FORK_CLEAR_M: f64 = 0.06;
/// How far an aligned fork may be off in x (m) when it goes into a slot.
const ALIGN_X_M: f64 = 0.03;
const ALIGN_Y_M: f64 = 0.10;

/// What stands on the dock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Dock {
    Empty,
    /// A pallet waiting to be stored.
    Inbound,
    /// A pallet the crane brought out; the customer takes it once the crane has left.
    Delivered,
}

/// A two-speed drive with ramps and a brake.
#[derive(Clone, Copy, Debug)]
struct Drive {
    pos: f64,
    v: f64,
    fast: f64,
    slow: f64,
    ramp: f64,
    brake: f64,
    max: f64,
}

impl Drive {
    fn new(fast: f64, slow: f64, ramp: f64, brake: f64, max: f64) -> Self {
        Self {
            pos: 0.0,
            v: 0.0,
            fast,
            slow,
            ramp,
            brake,
            max,
        }
    }

    fn step(&mut self, dt: f64, dir: f64, fast: bool) {
        if dir == 0.0 {
            let dv = self.brake * dt;
            self.v = if self.v.abs() <= dv {
                0.0
            } else {
                self.v - self.v.signum() * dv
            };
        } else {
            let target = dir * if fast { self.fast } else { self.slow };
            // Speeding up follows the acceleration ramp; slowing down (to the creep speed or round to
            // the other direction) follows the deceleration ramp, which is the brake figure.
            let slowing = target * self.v < 0.0 || target.abs() < self.v.abs();
            let dv = if slowing { self.brake } else { self.ramp } * dt;
            self.v += (target - self.v).clamp(-dv, dv);
        }
        self.pos = (self.pos + self.v * dt).clamp(0.0, self.max);
        if self.pos <= 0.0 && self.v < 0.0 || self.pos >= self.max && self.v > 0.0 {
            self.v = 0.0;
        }
    }
}

fn dir_of(plus: bool, minus: bool) -> f64 {
    match (plus, minus) {
        (true, false) => 1.0,
        (false, true) => -1.0,
        _ => 0.0,
    }
}

fn counts(value_m: f64, range_m: f64) -> i64 {
    ((value_m / range_m).clamp(0.0, 1.0) * 27648.0).round() as i64
}

/// The stacker lane.
pub struct Stacker {
    x: Drive,
    y: Drive,
    fork: Cylinder,
    slots: [[bool; LEVELS]; COLS],
    dock: Dock,
    on_fork: bool,
    stored: u32,
    shipped: u32,
    collisions: u32,
    in_slot: Option<(isize, isize)>,
    stroke_checked: bool,
    store_was_down: bool,
    fetch_was_down: bool,
    /// A Retrieve has been asked for and its pallet is not on the dock yet: nobody loads the dock.
    /// Retrieves the program will take up and the crane has not delivered yet.
    retrieves: u32,
    /// What happened to the last button press, so that an order that is not taken says why.
    last_order: String,
    dock_wait_s: f64,
    /// Fault: the travel encoder reads this many metres too far.
    pub x_encoder_offset_m: f64,
}

impl Stacker {
    pub fn new() -> Self {
        Self {
            x: Drive::new(1.5, 0.2, 0.6, 1.5, TRAVEL_M),
            y: Drive::new(0.5, 0.08, 0.5, 1.0, MAST_M),
            fork: Cylinder::new(CylinderDrive::DoubleActing, 1.5, 1.5),
            slots: [[false; LEVELS]; COLS],
            dock: Dock::Empty,
            on_fork: false,
            stored: 0,
            shipped: 0,
            collisions: 0,
            in_slot: None,
            stroke_checked: false,
            store_was_down: false,
            fetch_was_down: false,
            retrieves: 0,
            last_order: "none yet".to_owned(),
            dock_wait_s: 0.0,
            x_encoder_offset_m: 0.0,
        }
    }

    pub fn x_m(&self) -> f64 {
        self.x.pos
    }

    pub fn y_m(&self) -> f64 {
        self.y.pos
    }

    pub fn stored(&self) -> u32 {
        self.stored
    }

    pub fn shipped(&self) -> u32 {
        self.shipped
    }

    pub fn collisions(&self) -> u32 {
        self.collisions
    }

    /// How many of the 18 places hold a pallet.
    pub fn rack_count(&self) -> usize {
        self.slots.iter().flatten().filter(|p| **p).count()
    }

    pub fn occupied(&self, col: usize, level: usize) -> bool {
        self.slots[col][level]
    }

    pub fn slot_x(col: usize) -> f64 {
        COL_X0_M + COL_PITCH_M * col as f64
    }

    pub fn slot_rest(level: usize) -> f64 {
        LEVEL_REST0_M + LEVEL_PITCH_M * level as f64
    }

    /// The location the fork is in line with: Some(column, level), or the dock as (-1, 0).
    fn aligned(&self) -> Option<(isize, isize)> {
        if (self.x.pos - DOCK_X_M).abs() <= ALIGN_X_M
            && (self.y.pos - DOCK_REST_M).abs() <= ALIGN_Y_M
        {
            return Some((-1, 0));
        }
        for c in 0..COLS {
            for l in 0..LEVELS {
                if (self.x.pos - Self::slot_x(c)).abs() <= ALIGN_X_M
                    && (self.y.pos - Self::slot_rest(l)).abs() <= ALIGN_Y_M
                {
                    return Some((c as isize, l as isize));
                }
            }
        }
        None
    }

    fn rest_at(loc: (isize, isize)) -> f64 {
        if loc.0 < 0 {
            DOCK_REST_M
        } else {
            Self::slot_rest(loc.1 as usize)
        }
    }

    fn has_pallet(&self, loc: (isize, isize)) -> bool {
        if loc.0 < 0 {
            self.dock != Dock::Empty
        } else {
            self.slots[loc.0 as usize][loc.1 as usize]
        }
    }

    fn set_pallet(&mut self, loc: (isize, isize), on: bool) {
        if loc.0 < 0 {
            self.dock = if on { Dock::Delivered } else { Dock::Empty };
            if on {
                self.retrieves = self.retrieves.saturating_sub(1);
            }
        } else {
            self.slots[loc.0 as usize][loc.1 as usize] = on;
        }
    }
}

impl Default for Stacker {
    fn default() -> Self {
        Self::new()
    }
}

impl Plant for Stacker {
    fn step(&mut self, dt_s: f64, outputs: &IoImage) -> IoImage {
        self.x.step(
            dt_s,
            dir_of(outputs.bool_at("%QX0.0"), outputs.bool_at("%QX0.1")),
            outputs.bool_at("%QX0.2"),
        );
        self.y.step(
            dt_s,
            dir_of(outputs.bool_at("%QX0.3"), outputs.bool_at("%QX0.4")),
            outputs.bool_at("%QX0.5"),
        );
        self.fork
            .step(dt_s, outputs.bool_at("%QX0.6"), outputs.bool_at("%QX0.7"));

        // The fork going into a slot: once it is past a third of its stroke it is committed; if the
        // carriage is not in line with an opening it hits the rack.
        let reach = self.fork.position();
        if reach > 0.34 && !self.stroke_checked {
            self.stroke_checked = true;
            self.in_slot = self.aligned();
            if self.in_slot.is_none() {
                self.collisions += 1;
            }
        }
        if reach <= 0.02 {
            self.stroke_checked = false;
            self.in_slot = None;
        }
        if self.fork.front_switch()
            && let Some(loc) = self.in_slot
        {
            let rest = Self::rest_at(loc);
            if !self.on_fork && self.has_pallet(loc) && self.y.pos >= rest + FORK_CLEAR_M * 0.5 {
                // Lifted off its rest: the fork has the pallet.
                self.set_pallet(loc, false);
                self.on_fork = true;
            } else if self.on_fork
                && !self.has_pallet(loc)
                && self.y.pos <= rest - FORK_CLEAR_M * 0.5
            {
                // Lowered below its rest: the pallet is down.
                self.set_pallet(loc, true);
                self.on_fork = false;
                if loc.0 >= 0 {
                    self.stored += 1;
                }
            }
        }
        // A pallet put on the dock is taken away by the customer once the fork is back.
        if self.dock == Dock::Delivered && self.fork.back_switch() {
            self.dock_wait_s += dt_s;
            if self.dock_wait_s >= 3.0 {
                self.dock = Dock::Empty;
                self.shipped += 1;
                self.dock_wait_s = 0.0;
            }
        } else {
            self.dock_wait_s = 0.0;
        }

        let x_seen = self.x.pos + self.x_encoder_offset_m;
        let mut inp = IoImage::new();
        inp.set_bool("%IX0.0", self.fork.back_switch());
        inp.set_bool("%IX0.1", self.fork.front_switch());
        inp.set_bool("%IX0.2", self.dock != Dock::Empty);
        inp.set_bool("%IX0.3", self.on_fork);
        inp.set("%IW64", IoValue::Int(counts(x_seen, TRAVEL_M)));
        inp.set("%IW66", IoValue::Int(counts(self.y.pos, MAST_M)));
        inp
    }

    fn reset(&mut self) {
        let off = self.x_encoder_offset_m;
        *self = Self::new();
        self.x_encoder_offset_m = off;
    }
}

const IDS: u64 = 1500;
const ST_FLOOR: u64 = IDS;
const ST_RAIL: u64 = IDS + 1;
const ST_MAST: u64 = IDS + 2;
const ST_CARRIAGE: u64 = IDS + 3;
const ST_FORK: u64 = IDS + 4;
const ST_DRIVE: u64 = IDS + 5;
const ST_DOCK: u64 = IDS + 6;
const ST_SW: u64 = IDS + 7; // 4
const ST_RACK_POST: u64 = IDS + 20; // 6 posts x 2 rows = 12 (ids +1..+6 and +8..+13)
const ST_RACK_BEAM: u64 = IDS + 40; // 18 slots x 1
const ST_PALLET: u64 = IDS + 100; // 18 + dock + fork
const ST_DOCK_PALLET: u64 = IDS + 130;
const ST_FORK_PALLET: u64 = IDS + 131;
const ST_ENC: u64 = IDS + 132;
const ST_DOCK_LEG: u64 = IDS + 140; // 4

impl Demo for Stacker {
    fn kind(&self) -> DemoKind {
        DemoKind::Stacker
    }

    fn program(&self) -> &'static str {
        STACKER_ST
    }

    fn operators(&self) -> &'static [Operator] {
        OPS
    }

    fn operator_defaults(&self) -> IoImage {
        IoImage::new()
    }

    fn faults(&self) -> Vec<FaultInfo> {
        vec![FaultInfo::new(
            "Travel encoder offset",
            "The travel encoder reads 60 mm too far: the fork misses the slot and collides",
            self.x_encoder_offset_m != 0.0,
        )]
    }

    fn set_fault(&mut self, name: &str, on: bool) {
        if name == "Travel encoder offset" {
            self.x_encoder_offset_m = if on { 0.06 } else { 0.0 };
        }
    }

    fn operators_changed(&mut self, operator: &IoImage) {
        let down = operator.bool_at("%IX1.0");
        let fetch = operator.bool_at("%IX1.1");
        // A pallet on the fork or in the racks is stored by the time the crane is free again, so a Retrieve
        // pressed then is taken up too. Every open Retrieve is counted: the dock stays closed to a Store
        // until the last one is delivered. A press that is not taken says why in "Last order".
        let coming = self.rack_count() + usize::from(self.on_fork);
        if fetch && !self.fetch_was_down {
            if self.dock != Dock::Empty {
                self.last_order = "Retrieve refused: a pallet is on the dock".into();
            } else if (self.retrieves as usize) >= coming {
                self.last_order = if coming == 0 {
                    "Retrieve refused: nothing is stored"
                } else {
                    "Retrieve refused: every stored pallet is already ordered"
                }
                .into();
            } else {
                self.retrieves += 1;
                self.last_order = "Retrieve taken".into();
            }
        }
        self.fetch_was_down = fetch;
        // The customer brings a pallet to a free dock, but not while the crane is on its way with
        // one, and not when every place is taken (the program refuses it then, nobody would take
        // the pallet away).
        if down && !self.store_was_down {
            if self.dock != Dock::Empty || self.on_fork {
                self.last_order = "Store refused: the dock or the crane is busy".into();
            } else if self.retrieves > 0 {
                self.last_order = "Store refused: a Retrieve is still to be delivered".into();
            } else if self.rack_count() >= COLS * LEVELS {
                self.last_order = "Store refused: every place is taken".into();
            } else {
                self.dock = Dock::Inbound;
                self.last_order = "Store taken".into();
            }
        }
        self.store_was_down = down;
    }

    fn signals(&self, inputs: &IoImage, outputs: &IoImage) -> Vec<SignalRow> {
        let mut r = rows(
            &[
                ("B1 fork back", "%IX0.0", false),
                ("B2 fork front", "%IX0.1", false),
                ("B3 pallet at dock", "%IX0.2", false),
                ("B4 pallet on fork", "%IX0.3", false),
                ("M1 travel forward", "%QX0.0", true),
                ("M2 travel back", "%QX0.1", true),
                ("M3 travel fast", "%QX0.2", true),
                ("M4 lift up", "%QX0.3", true),
                ("M5 lift down", "%QX0.4", true),
                ("M6 lift fast", "%QX0.5", true),
                ("Y1 fork out", "%QX0.6", true),
                ("Y2 fork in", "%QX0.7", true),
            ],
            inputs,
            outputs,
        );
        r.push(SignalRow {
            name: "B5 travel encoder (0..12 m)",
            address: "%IW64",
            output: false,
            on: inputs.get("%IW64").is_some_and(|v| v.as_real() > 0.0),
        });
        r.push(SignalRow {
            name: "B6 lift encoder (0..4 m)",
            address: "%IW66",
            output: false,
            on: inputs.get("%IW66").is_some_and(|v| v.as_real() > 0.0),
        });
        r
    }

    fn scene(&self, inputs: &IoImage, outputs: &IoImage) -> Scene {
        // x along the aisle, y across it, z up. A box is placed by its middle in x, by its near edge
        // in y and by its base in z. The crane's mast stands on the aisle line y = 0; the racks and
        // the dock are one row on the line y = ROW_Y, which is where the fork reaches at full stroke.
        const ROW_Y: f32 = 1_500.0;
        let len = (TRAVEL_M * 1000.0) as f32;
        let mut b = Builder::new(len + 1_400.0, 4_800.0);
        b.nbx(
            ItemKind::Other,
            ST_FLOOR,
            (len / 2.0, -800.0, -40.0),
            (len + 1_000.0, 3_600.0, 40.0),
            colour::BELT_STOP,
            None,
        );
        b.nbx(
            ItemKind::Other,
            ST_RAIL,
            (len / 2.0, -50.0, 0.0),
            (len, 100.0, 60.0),
            colour::STEEL_DARK,
            None,
        );
        // Racks: six posts per side of the row, a beam under every slot. The first post stands
        // where the dock is, so the first slot's beam hangs from the posts to its right.
        for row in 0..2u64 {
            for p in 1..=COLS as u64 {
                let x =
                    (COL_X0_M * 1000.0) as f32 - 750.0 + p as f32 * (COL_PITCH_M * 1000.0) as f32;
                b.nbx(
                    ItemKind::Other,
                    ST_RACK_POST + row * 7 + p,
                    (x, ROW_Y - 590.0 + row as f32 * 1_080.0, 0.0),
                    (80.0, 80.0, 4_000.0),
                    colour::STEEL,
                    None,
                );
            }
        }
        for (c, column) in self.slots.iter().enumerate() {
            for (l, &filled) in column.iter().enumerate() {
                let x = (Self::slot_x(c) * 1000.0) as f32;
                let rest = (Self::slot_rest(l) * 1000.0) as f32;
                let left = (x - 750.0).max((DOCK_X_M * 1000.0) as f32 + 550.0);
                b.nbx(
                    ItemKind::Other,
                    ST_RACK_BEAM + (c * LEVELS + l) as u64,
                    // From post to post (one pitch wide); the first beam starts at the dock's edge.
                    ((left + x + 750.0) / 2.0, ROW_Y - 550.0, rest - 100.0),
                    (x + 750.0 - left, 1_100.0, 40.0),
                    colour::STEEL_DARK,
                    None,
                );
                if filled {
                    b.nbx(
                        ItemKind::Other,
                        ST_PALLET + (c * LEVELS + l) as u64,
                        (x, ROW_Y - 450.0, rest - 60.0),
                        (1_100.0, 900.0, 600.0),
                        colour::SHORT_PRODUCT,
                        None,
                    );
                }
            }
        }
        // The stacker: drive on the rail, mast on the drive, carriage on the mast, fork out to the row.
        let mx = (self.x.pos * 1000.0) as f32;
        let cz = (self.y.pos * 1000.0) as f32;
        b.nbx(
            ItemKind::Device,
            ST_DRIVE,
            (mx, -250.0, 60.0),
            (900.0, 500.0, 300.0),
            lit(outputs.bool_at("%QX0.0") || outputs.bool_at("%QX0.1")),
            Some(signal_label(
                "M1/M2 travel",
                "%QX0.0/1",
                &format!(
                    "{}/{} x {:.2} m, {:.2} m/s",
                    on_off(outputs.bool_at("%QX0.0")),
                    on_off(outputs.bool_at("%QX0.1")),
                    self.x.pos,
                    self.x.v
                ),
            )),
        );
        b.nbx(
            ItemKind::Other,
            ST_MAST,
            (mx, -330.0, 360.0),
            (160.0, 160.0, 4_000.0),
            colour::STEEL,
            None,
        );
        b.nbx(
            ItemKind::Device,
            ST_CARRIAGE,
            (mx, -300.0, cz - 120.0),
            (700.0, 600.0, 100.0),
            lit(outputs.bool_at("%QX0.3") || outputs.bool_at("%QX0.4")),
            Some(signal_label(
                "M4/M5 lift",
                "%QX0.3/4",
                &format!(
                    "{}/{} y {:.2} m",
                    on_off(outputs.bool_at("%QX0.3")),
                    on_off(outputs.bool_at("%QX0.4")),
                    self.y.pos
                ),
            )),
        );
        // The fork's middle is at 1500 mm x reach: at full stroke it is under the pallet in the row.
        let reach = self.fork.position() as f32;
        let fork_mid = reach * ROW_Y;
        b.nbx(
            ItemKind::Device,
            ST_FORK,
            (mx, fork_mid - 500.0, cz - 40.0),
            (140.0, 1_000.0, 40.0),
            lit(outputs.bool_at("%QX0.6") || outputs.bool_at("%QX0.7")),
            Some(signal_label(
                "Y1/Y2 fork",
                "%QX0.6/7",
                &format!(
                    "{}/{} {:.0} % out",
                    on_off(outputs.bool_at("%QX0.6")),
                    on_off(outputs.bool_at("%QX0.7")),
                    reach * 100.0
                ),
            )),
        );
        if self.on_fork {
            b.nbx(
                ItemKind::Other,
                ST_FORK_PALLET,
                (mx, fork_mid - 450.0, cz),
                (1_100.0, 900.0, 600.0),
                colour::SHORT_PRODUCT,
                None,
            );
        }
        // The dock: a stand at the crane's home end of the row with its pallet at the same height as
        // a pallet on the lowest rack level.
        let dock_x = (DOCK_X_M * 1000.0) as f32;
        let dock_base = (DOCK_REST_M * 1000.0) as f32 - 60.0;
        b.nbx(
            ItemKind::Other,
            ST_DOCK,
            (dock_x, ROW_Y - 550.0, dock_base - 40.0),
            (1_100.0, 1_100.0, 40.0),
            colour::STEEL,
            None,
        );
        for (n, (lx, ly)) in [
            (-500.0, -500.0),
            (500.0, -500.0),
            (-500.0, 500.0),
            (500.0, 500.0),
        ]
        .into_iter()
        .enumerate()
        {
            b.nbx(
                ItemKind::Other,
                ST_DOCK_LEG + n as u64,
                (dock_x + lx, ROW_Y + ly - 40.0, 0.0),
                (80.0, 80.0, dock_base - 40.0),
                colour::STEEL,
                None,
            );
        }
        if self.dock != Dock::Empty {
            b.nbx(
                ItemKind::Other,
                ST_DOCK_PALLET,
                (dock_x, ROW_Y - 450.0, dock_base),
                (1_100.0, 900.0, 600.0),
                colour::SHORT_PRODUCT,
                None,
            );
        }
        for (n, (name, address, x, z)) in [
            ("B1 fork back", "%IX0.0", 250.0, 0.0),
            ("B2 fork front", "%IX0.1", 330.0, 0.0),
            ("B3 dock", "%IX0.2", dock_x - 650.0, 0.0),
            ("B4 on fork", "%IX0.3", -250.0, 0.0),
        ]
        .into_iter()
        .enumerate()
        {
            let on = inputs.bool_at(address);
            // B3 stands on the floor beside the dock; the others sit on the carriage deck.
            let (px, py, pz) = if n == 2 {
                (x, ROW_Y - 35.0, z)
            } else {
                (mx + x, -35.0, cz - 20.0 + z)
            };
            b.nbx(
                ItemKind::Device,
                ST_SW + n as u64,
                (px, py, pz),
                (70.0, 70.0, 70.0),
                lit(on),
                Some(signal_label(name, address, on_off(on))),
            );
        }
        b.nbx(
            ItemKind::Device,
            ST_ENC,
            (mx - 400.0, -35.0, 360.0),
            (70.0, 70.0, 70.0),
            lit(self.x.pos > 0.0),
            Some(signal_label(
                "B5/B6 encoders",
                "%IW64/66",
                // What the encoders send (the travel encoder can read off), not the true position.
                &format!(
                    "x {:.2} m  y {:.2} m",
                    self.x.pos + self.x_encoder_offset_m,
                    self.y.pos
                ),
            )),
        );
        b.scene
    }

    fn status(&self) -> Vec<(String, String)> {
        vec![
            ("Stored".into(), self.stored.to_string()),
            ("Shipped".into(), self.shipped.to_string()),
            ("Last order".into(), self.last_order.clone()),
            ("Collisions".into(), self.collisions.to_string()),
            (
                "Now".into(),
                match (self.on_fork, self.dock) {
                    (true, _) => "carrying a pallet",
                    (false, Dock::Inbound) => "pallet at the dock",
                    (false, Dock::Delivered) => "pallet delivered to the dock",
                    _ => "waiting for an order",
                }
                .into(),
            ),
            (
                "In the racks".into(),
                self.slots
                    .iter()
                    .flatten()
                    .filter(|s| **s)
                    .count()
                    .to_string(),
            ),
            (
                "Position".into(),
                format!("x {:.2} m  y {:.2} m", self.x.pos, self.y.pos),
            ),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plant::demo::CoSim;

    fn press(sim: &mut CoSim, address: &str) {
        sim.set_operator(address, true);
        sim.advance(0.3);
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
    fn the_drive_brakes_in_v_squared_over_two_a() {
        // From 1.5 m/s with a brake of 1.5 m/s^2: 0.75 m; from the slow 0.2 m/s: 0.0133 m.
        let mut d = Drive::new(1.5, 0.2, 0.6, 1.5, 12.0);
        for _ in 0..3000 {
            d.step(0.001, 1.0, true);
        }
        assert!((d.v - 1.5).abs() < 1e-9);
        let at = d.pos;
        while d.v > 0.0 {
            d.step(0.001, 0.0, false);
        }
        assert!((d.pos - at - 0.75).abs() < 0.005, "{}", d.pos - at);
        let mut s = Drive::new(1.5, 0.2, 0.6, 1.5, 12.0);
        for _ in 0..1000 {
            s.step(0.001, 1.0, false);
        }
        let at = s.pos;
        while s.v > 0.0 {
            s.step(0.001, 0.0, false);
        }
        assert!((s.pos - at - 0.0133).abs() < 0.001, "{}", s.pos - at);
    }

    #[test]
    fn encoder_counts_scale_over_the_range() {
        // 6 m of 12 m is half of 27648; 2 m of 4 m is half as well.
        assert_eq!(counts(6.0, TRAVEL_M), 13_824);
        assert_eq!(counts(2.0, MAST_M), 13_824);
    }

    #[test]
    fn the_program_stores_a_pallet_in_the_first_slot() {
        let mut sim = CoSim::new(DemoKind::Stacker).unwrap();
        sim.advance(0.5);
        press(&mut sim, "%IX1.0");
        sim.advance(60.0);
        assert_eq!(get(&sim, "Stored"), "1", "{:?}", sim.demo.status());
        assert_eq!(get(&sim, "Collisions"), "0");
        assert_eq!(get(&sim, "In the racks"), "1");
    }

    #[test]
    fn store_then_retrieve_brings_the_same_pallet_back() {
        let mut sim = CoSim::new(DemoKind::Stacker).unwrap();
        sim.advance(0.5);
        press(&mut sim, "%IX1.0");
        sim.advance(60.0);
        press(&mut sim, "%IX1.1");
        sim.advance(60.0);
        assert_eq!(get(&sim, "Shipped"), "1", "{:?}", sim.demo.status());
        assert_eq!(get(&sim, "In the racks"), "0");
        assert_eq!(get(&sim, "Collisions"), "0");
    }

    #[test]
    fn three_pallets_fill_a_column_bottom_to_top() {
        let mut sim = CoSim::new(DemoKind::Stacker).unwrap();
        sim.advance(0.5);
        for _ in 0..3 {
            press(&mut sim, "%IX1.0");
            sim.advance(70.0);
        }
        assert_eq!(get(&sim, "In the racks"), "3", "{:?}", sim.demo.status());
        assert_eq!(get(&sim, "Collisions"), "0");
    }

    #[test]
    fn a_travel_encoder_that_reads_five_centimetres_off_hits_the_rack() {
        let mut p = Stacker::new();
        p.x_encoder_offset_m = 0.05;
        let mut sim = CoSim::with_demo(Box::new(p), STACKER_ST).unwrap();
        sim.advance(0.5);
        press(&mut sim, "%IX1.0");
        sim.advance(80.0);
        assert!(
            get(&sim, "Collisions").parse::<u32>().unwrap() >= 1,
            "{:?}",
            sim.demo.status()
        );
    }

    #[test]
    fn a_drive_slows_from_fast_to_creep_inside_the_slow_zone() {
        // The program goes slow 0.9 m before the target. From 1.5 m/s to 0.2 m/s at the brake of
        // 1.5 m/s^2 takes (1.5^2 - 0.2^2) / (2 x 1.5) = 0.74 m, so the creep speed is reached in time.
        let mut d = Drive::new(1.5, 0.2, 0.6, 1.5, 12.0);
        for _ in 0..3000 {
            d.step(0.001, 1.0, true);
        }
        let at = d.pos;
        while d.v > 0.2 + 1e-9 {
            d.step(0.001, 1.0, false);
        }
        assert!((d.pos - at - 0.7367).abs() < 0.01, "{}", d.pos - at);
        assert!(d.pos - at < 0.9);
    }

    #[test]
    fn the_fourth_pallet_goes_into_the_second_column_without_a_collision() {
        let mut sim = CoSim::new(DemoKind::Stacker).unwrap();
        sim.advance(0.5);
        for _ in 0..4 {
            press(&mut sim, "%IX1.0");
            sim.advance(90.0);
        }
        assert_eq!(get(&sim, "In the racks"), "4", "{:?}", sim.demo.status());
        assert_eq!(get(&sim, "Collisions"), "0", "{:?}", sim.demo.status());
    }

    #[test]
    fn the_crane_never_runs_far_past_the_column_it_is_sent_to() {
        // Second column: x = 3.0 m. The crane may creep a few centimetres past, not metres.
        let mut sim = CoSim::new(DemoKind::Stacker).unwrap();
        sim.advance(0.5);
        let mut worst = 0.0f64;
        for _ in 0..4 {
            press(&mut sim, "%IX1.0");
            for _ in 0..900 {
                sim.advance(0.1);
                let x = sim
                    .demo
                    .status()
                    .into_iter()
                    .find(|(k, _)| k == "Position")
                    .unwrap()
                    .1;
                let x: f64 = x[2..].split(' ').next().unwrap().parse().unwrap();
                worst = worst.max(x);
            }
        }
        assert!(
            worst < 3.0 + 0.1,
            "the crane ran to {worst} m, the column is at 3.0 m"
        );
    }

    #[test]
    fn a_store_pressed_during_a_retrieve_does_not_block_the_dock() {
        let mut sim = CoSim::new(DemoKind::Stacker).unwrap();
        sim.advance(0.5);
        press(&mut sim, "%IX1.0");
        sim.advance(60.0);
        press(&mut sim, "%IX1.1");
        sim.advance(0.5);
        press(&mut sim, "%IX1.0");
        sim.advance(90.0);
        assert_eq!(get(&sim, "Shipped"), "1", "{:?}", sim.demo.status());
        assert_eq!(get(&sim, "In the racks"), "0");
    }

    #[test]
    fn a_retrieve_pressed_while_the_crane_is_storing_is_remembered_and_done_afterwards() {
        let mut sim = CoSim::new(DemoKind::Stacker).unwrap();
        sim.advance(0.5);
        press(&mut sim, "%IX1.0");
        sim.advance(80.0);
        assert_eq!(get(&sim, "In the racks"), "1", "{:?}", sim.demo.status());
        // The second pallet is off the dock and on its way to the rack when Retrieve is pressed.
        press(&mut sim, "%IX1.0");
        for _ in 0..400 {
            sim.advance(0.1);
            if get(&sim, "Position").contains("x 0.4") {
                break;
            }
        }
        sim.advance(8.0);
        press(&mut sim, "%IX1.1");
        sim.advance(200.0);
        assert_eq!(get(&sim, "Shipped"), "1", "{:?}", sim.demo.status());
        assert_eq!(get(&sim, "In the racks"), "1", "{:?}", sim.demo.status());
        // And the dock is free for the next Store.
        press(&mut sim, "%IX1.0");
        sim.advance(80.0);
        assert_eq!(get(&sim, "In the racks"), "2", "{:?}", sim.demo.status());
    }

    /// Store then Retrieve, or Retrieve then Store, with the second press at fine steps around the first lift and coarse ones elsewhere of the first order's
    /// work, on an empty, a one-pallet and a partly filled rack. Whatever happens, no pallet is lost, the crane ends idle
    /// and a Store afterwards still goes through.
    #[test]
    fn the_other_button_pressed_at_every_moment_of_a_store_and_a_retrieve_never_jams_the_dock() {
        for stock in [0usize, 1, 3] {
            for first_is_store in [true, false] {
                if !first_is_store && stock == 0 {
                    continue;
                }
                let mut moment = 0.0;
                while moment <= 28.0 {
                    let mut sim = CoSim::new(DemoKind::Stacker).unwrap();
                    sim.advance(0.5);
                    for _ in 0..stock {
                        press(&mut sim, "%IX1.0");
                        sim.advance(90.0);
                    }
                    let (a, b) = if first_is_store {
                        ("%IX1.0", "%IX1.1")
                    } else {
                        ("%IX1.1", "%IX1.0")
                    };
                    press(&mut sim, a);
                    sim.advance(moment);
                    press(&mut sim, b);
                    sim.advance(160.0);
                    let ctx = format!(
                        "stock {stock}, {} first, other button {moment} s later: {:?}",
                        if first_is_store { "Store" } else { "Retrieve" },
                        sim.demo.status()
                    );
                    assert_eq!(get(&sim, "Collisions"), "0", "{ctx}");
                    assert_eq!(get(&sim, "Now"), "waiting for an order", "{ctx}");
                    let stored: u32 = get(&sim, "Stored").parse().unwrap();
                    let racks: u32 = get(&sim, "In the racks").parse().unwrap();
                    let shipped: u32 = get(&sim, "Shipped").parse().unwrap();
                    assert_eq!(racks + shipped, stored, "{ctx}");
                    press(&mut sim, "%IX1.0");
                    sim.advance(100.0);
                    let after: u32 = get(&sim, "Stored").parse().unwrap();
                    assert_eq!(after, stored + 1, "Store does nothing afterwards: {ctx}");
                    // Fine steps where the program and the plant once disagreed (the fork holding the pallet before the program's step 4).
                    let near = (5.0..=9.0).contains(&moment);
                    moment += match (stock == 0, near) {
                        (true, true) => 0.2,
                        (true, false) => 1.0,
                        (false, true) => 0.5,
                        (false, false) => 3.0,
                    };
                }
            }
        }
    }

    #[test]
    fn buttons_pressed_in_every_awkward_order_never_leave_an_order_lost_or_the_dock_dead() {
        let gaps = [0.4, 1.5, 4.0, 9.0, 17.0, 26.0];
        let mut seed: u64 = 12345;
        let mut next = move |n: usize| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((seed >> 33) as usize) % n
        };
        for case in 0..20 {
            let mut sim = CoSim::new(DemoKind::Stacker).unwrap();
            sim.advance(0.5);
            let stock = next(5);
            for _ in 0..stock {
                press(&mut sim, "%IX1.0");
                sim.advance(90.0);
            }
            let mut log = Vec::new();
            for _ in 0..(2 + next(5)) {
                let store = next(3) == 0;
                log.push((if store { "S" } else { "R" }, 0.0));
                press(&mut sim, if store { "%IX1.0" } else { "%IX1.1" });
                let g = gaps[next(gaps.len())];
                log.last_mut().unwrap().1 = g;
                sim.advance(g);
            }
            sim.advance(400.0);
            let st = sim.demo.status();
            let ctx = format!("case {case}: stock {stock}, presses {log:?}: {st:?}");
            assert_eq!(get(&sim, "Collisions"), "0", "{ctx}");
            assert_eq!(get(&sim, "Now"), "waiting for an order", "{ctx}");
            let stored: u32 = get(&sim, "Stored").parse().unwrap();
            let racks: u32 = get(&sim, "In the racks").parse().unwrap();
            let shipped: u32 = get(&sim, "Shipped").parse().unwrap();
            assert_eq!(racks + shipped, stored, "{ctx}");
            // The dock is alive: a Store after all this still goes through.
            press(&mut sim, "%IX1.0");
            sim.advance(120.0);
            let after: u32 = get(&sim, "Stored").parse().unwrap();
            assert_eq!(after, stored + 1, "{ctx}: Store did nothing afterwards");
        }
    }

    #[test]
    fn two_retrieves_and_a_store_in_between_never_jam_the_dock() {
        for gap in [4.0, 12.0, 18.0, 22.0, 27.0, 35.0] {
            let mut sim = CoSim::new(DemoKind::Stacker).unwrap();
            sim.advance(0.5);
            for _ in 0..3 {
                press(&mut sim, "%IX1.0");
                sim.advance(90.0);
            }
            press(&mut sim, "%IX1.1");
            sim.advance(2.0);
            press(&mut sim, "%IX1.1");
            sim.advance(gap);
            press(&mut sim, "%IX1.0");
            sim.advance(400.0);
            let st = sim.demo.status();
            assert_eq!(get(&sim, "Shipped"), "2", "gap {gap}: {st:?}");
            assert_eq!(get(&sim, "Collisions"), "0", "gap {gap}: {st:?}");
            assert_eq!(
                get(&sim, "Now"),
                "waiting for an order",
                "gap {gap}: {st:?}"
            );
        }
    }

    #[test]
    fn a_retrieve_pressed_while_the_very_first_pallet_is_going_in_is_kept() {
        for gap in [3.0, 8.0, 14.0, 16.5, 17.5, 18.5, 20.0] {
            let mut sim = CoSim::new(DemoKind::Stacker).unwrap();
            sim.advance(0.5);
            press(&mut sim, "%IX1.0");
            sim.advance(gap);
            press(&mut sim, "%IX1.1");
            sim.advance(300.0);
            let first = sim.demo.status();
            // The order is either taken (the pallet comes out) or refused; the dock stays alive in both cases,
            // and a second Store must be stored: two stores in all.
            press(&mut sim, "%IX1.0");
            sim.advance(120.0);
            assert_eq!(
                get(&sim, "Stored"),
                "2",
                "gap {gap}: {first:?} then {:?}",
                sim.demo.status()
            );
            assert_eq!(get(&sim, "Collisions"), "0", "gap {gap}: {first:?}");
        }
    }

    #[test]
    fn one_press_of_retrieve_ships_exactly_one_pallet_of_three() {
        let mut sim = CoSim::new(DemoKind::Stacker).unwrap();
        sim.advance(0.5);
        for _ in 0..3 {
            press(&mut sim, "%IX1.0");
            sim.advance(90.0);
        }
        assert_eq!(get(&sim, "In the racks"), "3", "{:?}", sim.demo.status());
        // A press held for 0.3 s must not order a second pallet when the first has left the rack.
        sim.set_operator("%IX1.1", true);
        sim.advance(0.3);
        sim.set_operator("%IX1.1", false);
        sim.advance(250.0);
        assert_eq!(get(&sim, "Shipped"), "1", "{:?}", sim.demo.status());
        assert_eq!(get(&sim, "In the racks"), "2", "{:?}", sim.demo.status());
    }

    #[test]
    fn nobody_loads_the_dock_when_every_place_is_taken() {
        let mut p = Stacker::new();
        for column in p.slots.iter_mut() {
            column.fill(true);
        }
        let mut op = IoImage::new();
        op.set_bool("%IX1.0", true);
        p.operators_changed(&op);
        assert_eq!(p.dock, Dock::Empty);
    }

    #[test]
    fn the_fork_reaches_the_pallet_in_the_rack_and_the_dock_stands_in_the_row() {
        let mut s = Stacker::new();
        s.slots[0][0] = true;
        s.dock = Dock::Inbound;
        s.on_fork = true;
        s.fork.step(5.0, true, false);
        assert!(s.fork.front_switch());
        let scene = s.scene(&IoImage::new(), &IoImage::new());
        let get = |raw: u64| {
            scene
                .items
                .iter()
                .find(|i| i.id.raw == raw)
                .unwrap_or_else(|| panic!("item {raw}"))
        };
        // The scene's z is the plant's y: compare middles along the aisle's cross line.
        let rack = get(ST_PALLET).pose.translation.z;
        let fork_pallet = get(ST_FORK_PALLET).pose.translation.z;
        let dock = get(ST_DOCK_PALLET).pose.translation.z;
        assert!(
            (rack - fork_pallet).abs() < 1.0,
            "rack {rack}, pallet on the fork at full reach {fork_pallet}"
        );
        assert!((rack - dock).abs() < 1.0, "rack {rack}, dock {dock}");
        // The fork runs under the pallet: fork top (scene y) is the pallet's base at the same height.
        let top = |raw: u64| get(raw).pose.translation.y + get(raw).size.y / 2.0;
        let base = |raw: u64| get(raw).pose.translation.y - get(raw).size.y / 2.0;
        assert!((top(ST_FORK) - base(ST_FORK_PALLET)).abs() < 1.0);
    }

    #[test]
    fn the_encoder_label_in_the_3d_scene_shows_the_sent_travel_not_the_true_one() {
        let mut p = Stacker::new();
        p.x_encoder_offset_m = 0.05;
        let scene = p.scene(&IoImage::new(), &IoImage::new());
        let label = scene
            .items
            .iter()
            .find(|i| i.id.raw == ST_ENC)
            .and_then(|i| i.label.clone())
            .unwrap();
        assert!(label.contains("x 0.05 m"), "{label}");
    }

    #[test]
    fn no_part_of_the_picture_stands_loose() {
        let p = Stacker::new();
        let scene = p.scene(&IoImage::new(), &IoImage::new());
        let loose = crate::plant::scene::loose_items(&scene, 30.0);
        assert!(loose.is_empty(), "items that touch nothing: {loose:?}");
    }

    #[test]
    fn scene_ids_are_unique() {
        let mut s = Stacker::new();
        for column in s.slots.iter_mut() {
            column.fill(true);
        }
        s.on_fork = true;
        s.dock = Dock::Inbound;
        let scene = s.scene(&IoImage::new(), &IoImage::new());
        let mut ids: Vec<_> = scene.items.iter().map(|i| format!("{:?}", i.id)).collect();
        let n = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), n);
    }
}
