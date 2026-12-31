//! Build your own training plant from blocks, written as one line per block.
//!
//! ```text
//! cylinder press extend=%QX0.0 retract=%QX0.1 back=%IX0.0 front=%IX0.1 extend_s=0.6 retract_s=0.5
//! valve inlet open=%QX0.2 closed=%IX0.2 opened=%IX0.3 time_s=2
//! tank buffer pump=%QX0.3 outlet=%QX0.4 low=%IX0.4 high=%IX0.5 level=%IW64 area=0.5 height=2
//! button go address=%IX1.0
//! lamp ready address=%QX1.0
//! lag oven drive=%QW64 value=%IW65 gain=100 tau_s=150 ambient=20 max=120
//! servo arm setpoint=%QW66 position=%IW66 range_m=1.2 speed=1 accel=2
//! ```
//!
//! Every block binds its signals to channel addresses, so the PLC program sees exactly the I/O of the
//! machine you describe. The blocks are the same elements the ready-made training plants use
//! (cylinder with end switches, motorised valve, tank station with level switches and a 4-20 mA
//! transmitter, lag and servo), so they behave the same way. "Your own plant" has no fault list: plant a
//! fault in one of the ready-made plants, or change the blocks. A mistake in the text is
//! reported with its line number and nothing is built.

use std::collections::{BTreeMap, BTreeSet};

use novo_scene3d::scene::{ItemKind, Scene};

use super::actuator::{Cylinder, CylinderDrive, Valve};
use super::bench::{CylinderEl, Element, TankStation, ValveEl};
use super::cells::rows;
use super::demo::{Demo, DemoKind, Operator, SignalRow};
use super::io::{IoImage, IoValue, Plant};
use super::process::Tank;
use super::scene::{Builder, colour, lit, on_off, signal_label};

pub const SAMPLE: &str = "\
# A press and a buffer tank. Lines starting with # are notes.
cylinder press extend=%QX0.0 retract=%QX0.1 back=%IX0.0 front=%IX0.1 extend_s=0.6 retract_s=0.5
valve inlet open=%QX0.2 closed=%IX0.2 opened=%IX0.3 time_s=2
tank buffer pump=%QX0.3 outlet=%QX0.4 low=%IX0.4 high=%IX0.5 level=%IW64 area=0.5 height=2
button go address=%IX1.0
lamp ready address=%QX1.0
";

/// A program that matches the sample: the button strokes the press and the lamp says it is back.
pub const SAMPLE_PROGRAM: &str = "\
(* Custom plant sample: the button strokes the press, the lamp is on while it is back. *)
PROGRAM Sample
VAR
    back  AT %IX0.0 : BOOL;
    front AT %IX0.1 : BOOL;
    go    AT %IX1.0 : BOOL;
    ext   AT %QX0.0 : BOOL;
    ret   AT %QX0.1 : BOOL;
    ready AT %QX1.0 : BOOL;
    cycle : BOOL;
END_VAR

IF go AND back THEN
    cycle := TRUE;
END_IF;
IF front THEN
    cycle := FALSE;
END_IF;
ext := cycle;
ret := NOT cycle AND NOT back;
ready := back;
END_PROGRAM
";

#[derive(Debug, PartialEq, Eq)]
pub struct ParseError {
    pub line: usize,
    pub message: String,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for ParseError {}

enum Block {
    Cylinder(CylinderEl),
    Valve(ValveEl),
    Tank(TankStation),
    Lag(LagEl),
    Servo(ServoEl),
    Button { name: String, address: String },
    Lamp { name: String, address: String },
}

impl Block {
    fn name(&self) -> &str {
        match self {
            Block::Cylinder(c) => &c.name,
            Block::Valve(v) => &v.name,
            Block::Tank(t) => &t.name,
            Block::Lag(l) => &l.name,
            Block::Servo(v) => &v.name,
            Block::Button { name, .. } | Block::Lamp { name, .. } => name,
        }
    }
}

/// An analog first-order process, for instance an oven: the drive word is 0..27648 = 0..100 % and
/// the value settles at `ambient + gain x drive` with time constant `tau_s`. The value word is
/// scaled `min`..`max` = 0..27648 counts like a 4-20 mA transmitter.
pub struct LagEl {
    pub name: String,
    drive: String,
    value: String,
    gain: f64,
    tau_s: f64,
    ambient: f64,
    min: f64,
    max: f64,
    y: f64,
}

impl LagEl {
    pub fn value(&self) -> f64 {
        self.y
    }

    fn step(&mut self, dt: f64, outputs: &IoImage, inp: &mut IoImage) {
        let u = (outputs.real_at(&self.drive) / 27648.0).clamp(0.0, 1.0);
        // Exact step of a first-order lag over dt with the drive held.
        let target = self.ambient + self.gain * u;
        self.y = target + (self.y - target) * (-dt / self.tau_s).exp();
        let counts = ((self.y - self.min) / (self.max - self.min)).clamp(0.0, 1.0) * 27648.0;
        inp.set(&self.value, IoValue::Int(counts.round() as i64));
    }

    fn reset(&mut self) {
        self.y = self.ambient;
    }
}

/// A servo axis: the setpoint word (0..27648 = 0..`range_m`) is followed at most at `speed` and
/// `accel`, the position word reports where it is.
pub struct ServoEl {
    pub name: String,
    setpoint: String,
    position: String,
    range_m: f64,
    speed: f64,
    accel: f64,
    pos: f64,
    v: f64,
}

impl ServoEl {
    pub fn position_m(&self) -> f64 {
        self.pos
    }

    fn step(&mut self, dt: f64, outputs: &IoImage, inp: &mut IoImage) {
        let target = (outputs.real_at(&self.setpoint) / 27648.0).clamp(0.0, 1.0) * self.range_m;
        let e = target - self.pos;
        // The speed from which the axis can still brake to the target with `accel`.
        let want = if e.abs() < 1e-5 {
            0.0
        } else {
            e.signum() * (2.0 * self.accel * e.abs()).sqrt().min(self.speed)
        };
        let dv = self.accel * dt;
        self.v += (want - self.v).clamp(-dv, dv);
        let next = self.pos + self.v * dt;
        if (target - self.pos) * (target - next) <= 0.0 {
            self.pos = target;
            self.v = 0.0;
        } else {
            self.pos = next;
        }
        let counts = (self.pos / self.range_m).clamp(0.0, 1.0) * 27648.0;
        inp.set(&self.position, IoValue::Int(counts.round() as i64));
    }

    fn reset(&mut self) {
        self.pos = 0.0;
        self.v = 0.0;
    }
}

/// A plant of blocks.
pub struct Custom {
    blocks: Vec<Block>,
    operators: &'static [Operator],
    defaults: IoImage,
    signals: Vec<(&'static str, &'static str, bool)>,
}

fn kv(words: &[&str], line: usize) -> Result<BTreeMap<String, String>, ParseError> {
    let mut map = BTreeMap::new();
    for w in words {
        let Some((k, v)) = w.split_once('=') else {
            return Err(ParseError {
                line,
                message: format!("expected key=value, found `{w}`"),
            });
        };
        if map.insert(k.to_string(), v.to_string()).is_some() {
            return Err(ParseError {
                line,
                message: format!("`{k}` is given twice"),
            });
        }
    }
    Ok(map)
}

/// The keys a block line may carry; a misspelt key is an error, not silently ignored.
fn allowed_keys(kind: &str) -> Option<&'static [&'static str]> {
    Some(match kind {
        "cylinder" => &[
            "extend",
            "retract",
            "back",
            "front",
            "extend_s",
            "retract_s",
        ],
        "valve" => &["open", "closed", "opened", "time_s"],
        "tank" => &["pump", "outlet", "low", "high", "level", "area", "height"],
        "lag" => &["drive", "value", "gain", "tau_s", "ambient", "min", "max"],
        "servo" => &["setpoint", "position", "range_m", "speed", "accel"],
        "switch" | "button" => &["address", "nc"],
        "lamp" => &["address"],
        _ => return None,
    })
}

/// `nc=true` makes an input rest TRUE (a normally closed contact); anything but true or false is an error.
fn nc_default(
    map: &BTreeMap<String, String>,
    line: usize,
    address: &str,
    defaults: &mut IoImage,
) -> Result<(), ParseError> {
    match map.get("nc").map(String::as_str) {
        None | Some("false") => Ok(()),
        Some("true") => {
            defaults.set_bool(address, true);
            Ok(())
        }
        Some(other) => Err(ParseError {
            line,
            message: format!("nc must be true or false, not `{other}`"),
        }),
    }
}

fn want<'a>(
    map: &'a BTreeMap<String, String>,
    key: &str,
    line: usize,
    kind: &str,
) -> Result<&'a str, ParseError> {
    map.get(key).map(String::as_str).ok_or(ParseError {
        line,
        message: format!("a {kind} needs {key}=..."),
    })
}

fn number(
    map: &BTreeMap<String, String>,
    key: &str,
    default: f64,
    line: usize,
) -> Result<f64, ParseError> {
    match map.get(key) {
        None => Ok(default),
        Some(v) => v
            .parse::<f64>()
            .ok()
            .filter(|x| x.is_finite() && *x > 0.0)
            .ok_or(ParseError {
                line,
                message: format!("{key}={v} is not a positive number"),
            }),
    }
}

/// A number that may be zero or negative (a temperature).
fn optional_number(
    map: &BTreeMap<String, String>,
    key: &str,
    default: f64,
    line: usize,
) -> Result<f64, ParseError> {
    match map.get(key) {
        None => Ok(default),
        Some(v) => v
            .parse::<f64>()
            .ok()
            .filter(|x| x.is_finite())
            .ok_or(ParseError {
                line,
                message: format!("{key}={v} is not a number"),
            }),
    }
}

fn address(
    map: &BTreeMap<String, String>,
    key: &str,
    line: usize,
    kind: &str,
    expect_output: bool,
    expect_analog: bool,
) -> Result<String, ParseError> {
    let text = want(map, key, line, kind)?;
    let Some(a) = novo_sim::program::Address::parse(text) else {
        return Err(ParseError {
            line,
            message: format!("{key}={text} is not an address like %IX0.0 or %IW64"),
        });
    };
    let area = text.trim_start_matches('%').to_uppercase();
    if !area.starts_with('I') && !area.starts_with('Q') {
        return Err(ParseError {
            line,
            message: format!(
                "{key}={text} is a marker or memory address; a plant block takes a PLC input %I or output %Q"
            ),
        });
    }
    let is_output = area.starts_with('Q');
    if is_output != expect_output {
        return Err(ParseError {
            line,
            message: format!(
                "{key} must be a PLC {} ({text})",
                if expect_output {
                    "output %Q"
                } else {
                    "input %I"
                }
            ),
        });
    }
    if a.is_bit() == expect_analog {
        return Err(ParseError {
            line,
            message: format!(
                "{key} must be {} ({text})",
                if expect_analog {
                    "an analog word like %IW64"
                } else {
                    "a bit like %IX0.0"
                }
            ),
        });
    }
    Ok(a.to_string())
}

impl Custom {
    pub fn parse(text: &str) -> Result<Custom, ParseError> {
        let mut blocks: Vec<Block> = Vec::new();
        let mut operators = Vec::new();
        let mut defaults = IoImage::new();
        let mut signals: Vec<(String, String, bool)> = Vec::new();
        let mut used_out: BTreeSet<String> = BTreeSet::new();
        let mut used_in: BTreeSet<String> = BTreeSet::new();
        for (n, raw) in text.lines().enumerate() {
            let line = n + 1;
            let l = raw.trim();
            if l.is_empty() || l.starts_with('#') {
                continue;
            }
            let words: Vec<&str> = l.split_whitespace().collect();
            if words.len() < 2 {
                return Err(ParseError {
                    line,
                    message: "a block is `kind name key=value ...`".into(),
                });
            }
            let (kind, name) = (words[0], words[1]);
            if blocks.iter().any(|b| b.name() == name) {
                return Err(ParseError {
                    line,
                    message: format!("there is already a block called {name}"),
                });
            }
            let map = kv(&words[2..], line)?;
            if let Some(allowed) = allowed_keys(kind)
                && let Some(k) = map.keys().find(|k| !allowed.contains(&k.as_str()))
            {
                return Err(ParseError {
                    line,
                    message: format!(
                        "`{k}` is not a key of a {kind} (it takes {})",
                        allowed.join(", ")
                    ),
                });
            }
            let mut claim_out = |a: &str, signals: &mut Vec<(String, String, bool)>, what: &str| {
                if !used_out.insert(a.to_string()) {
                    return Err(ParseError {
                        line,
                        message: format!("{a} is already driven by another block"),
                    });
                }
                signals.push((format!("{name} {what}"), a.to_string(), true));
                Ok(())
            };
            let mut claims_in: Vec<(String, String)> = Vec::new();
            match kind {
                "cylinder" => {
                    let extend = address(&map, "extend", line, kind, true, false)?;
                    let retract = match map.get("retract") {
                        Some(_) => Some(address(&map, "retract", line, kind, true, false)?),
                        None => None,
                    };
                    let back = address(&map, "back", line, kind, false, false)?;
                    let front = address(&map, "front", line, kind, false, false)?;
                    let es = number(&map, "extend_s", 0.6, line)?;
                    let rs = number(&map, "retract_s", 0.5, line)?;
                    claim_out(&extend, &mut signals, "extend")?;
                    if let Some(r) = &retract {
                        claim_out(r, &mut signals, "retract")?;
                    }
                    claims_in.push((back.clone(), format!("{name} back")));
                    claims_in.push((front.clone(), format!("{name} front")));
                    let drive = if retract.is_some() {
                        CylinderDrive::DoubleActing
                    } else {
                        CylinderDrive::SingleActing
                    };
                    blocks.push(Block::Cylinder(CylinderEl::new(
                        name,
                        Cylinder::new(drive, es, rs),
                        &extend,
                        retract.as_deref(),
                        &back,
                        &front,
                    )));
                }
                "valve" => {
                    let open = address(&map, "open", line, kind, true, false)?;
                    let closed = address(&map, "closed", line, kind, false, false)?;
                    let opened = address(&map, "opened", line, kind, false, false)?;
                    let t = number(&map, "time_s", 2.0, line)?;
                    claim_out(&open, &mut signals, "open")?;
                    claims_in.push((closed.clone(), format!("{name} closed")));
                    claims_in.push((opened.clone(), format!("{name} open")));
                    blocks.push(Block::Valve(ValveEl::new(
                        name,
                        Valve::new(t, t),
                        &open,
                        &closed,
                        &opened,
                    )));
                }
                "tank" => {
                    let pump = address(&map, "pump", line, kind, true, false)?;
                    let outlet = address(&map, "outlet", line, kind, true, false)?;
                    let low = address(&map, "low", line, kind, false, false)?;
                    let high = address(&map, "high", line, kind, false, false)?;
                    let level = address(&map, "level", line, kind, false, true)?;
                    let area = number(&map, "area", 0.5, line)?;
                    let height = number(&map, "height", 2.0, line)?;
                    claim_out(&pump, &mut signals, "pump")?;
                    claim_out(&outlet, &mut signals, "outlet")?;
                    claims_in.push((low.clone(), format!("{name} low")));
                    claims_in.push((high.clone(), format!("{name} high")));
                    claims_in.push((level.clone(), format!("{name} level")));
                    // The pump fills the tank in about two minutes; the outlet drains a full tank in about
                    // the same time: q = k sqrt(h), so emptying from h takes 2 A sqrt(h) / k.
                    let tank = Tank::new(area, height, 2.0 * area * height.sqrt() / 120.0);
                    blocks.push(Block::Tank(TankStation::new(
                        name,
                        tank,
                        area * height / 120.0,
                        &pump,
                        &outlet,
                        &low,
                        &high,
                        &level,
                    )));
                }
                "lag" => {
                    let drive = address(&map, "drive", line, kind, true, true)?;
                    let value = address(&map, "value", line, kind, false, true)?;
                    let gain = number(&map, "gain", 100.0, line)?;
                    let tau = number(&map, "tau_s", 150.0, line)?;
                    let ambient = optional_number(&map, "ambient", 20.0, line)?;
                    let min = optional_number(&map, "min", ambient, line)?;
                    let max = optional_number(&map, "max", ambient + gain, line)?;
                    if max <= min {
                        return Err(ParseError {
                            line,
                            message: format!("max={max} must be above min={min}"),
                        });
                    }
                    claim_out(&drive, &mut signals, "drive")?;
                    claims_in.push((value.clone(), format!("{name} value")));
                    blocks.push(Block::Lag(LagEl {
                        name: name.into(),
                        drive,
                        value,
                        gain,
                        tau_s: tau,
                        ambient,
                        min,
                        max,
                        y: ambient,
                    }));
                }
                "servo" => {
                    let setpoint = address(&map, "setpoint", line, kind, true, true)?;
                    let position = address(&map, "position", line, kind, false, true)?;
                    let range_m = number(&map, "range_m", 1.0, line)?;
                    let speed = number(&map, "speed", 1.0, line)?;
                    let accel = number(&map, "accel", 2.0, line)?;
                    claim_out(&setpoint, &mut signals, "setpoint")?;
                    claims_in.push((position.clone(), format!("{name} position")));
                    blocks.push(Block::Servo(ServoEl {
                        name: name.into(),
                        setpoint,
                        position,
                        range_m,
                        speed,
                        accel,
                        pos: 0.0,
                        v: 0.0,
                    }));
                }
                "button" => {
                    let a = address(&map, "address", line, kind, false, false)?;
                    claims_in.push((a.clone(), format!("{name} button")));
                    operators.push(Operator {
                        label: Box::leak(name.to_string().into_boxed_str()),
                        address: Box::leak(a.clone().into_boxed_str()),
                        momentary: true,
                    });
                    // A normally closed button rests TRUE and reads FALSE only while it is held.
                    nc_default(&map, line, &a, &mut defaults)?;
                    blocks.push(Block::Button {
                        name: name.into(),
                        address: a,
                    });
                }
                "switch" => {
                    let a = address(&map, "address", line, kind, false, false)?;
                    claims_in.push((a.clone(), format!("{name} switch")));
                    operators.push(Operator {
                        label: Box::leak(name.to_string().into_boxed_str()),
                        address: Box::leak(a.clone().into_boxed_str()),
                        momentary: false,
                    });
                    nc_default(&map, line, &a, &mut defaults)?;
                    blocks.push(Block::Button {
                        name: name.into(),
                        address: a,
                    });
                }
                "lamp" => {
                    let a = address(&map, "address", line, kind, true, false)?;
                    claim_out(&a, &mut signals, "lamp")?;
                    blocks.push(Block::Lamp {
                        name: name.into(),
                        address: a,
                    });
                }
                other => {
                    return Err(ParseError {
                        line,
                        message: format!(
                            "unknown block `{other}` (cylinder, valve, tank, lag, servo, button, switch, lamp)"
                        ),
                    });
                }
            }
            for (a, what) in claims_in {
                if !used_in.insert(a.clone()) {
                    return Err(ParseError {
                        line,
                        message: format!("{a} is already used by another block"),
                    });
                }
                signals.push((what, a, false));
            }
        }
        if blocks.is_empty() {
            return Err(ParseError {
                line: 1,
                message: "no blocks: start with a line like `cylinder press extend=%QX0.0 back=%IX0.0 front=%IX0.1`".into(),
            });
        }
        // A plant is built once per run, so the few strings the viewer borrows for its whole life
        // are leaked once here instead of on every frame.
        let signals = signals
            .into_iter()
            .map(|(n, a, o)| {
                (
                    &*Box::leak(n.into_boxed_str()),
                    &*Box::leak(a.into_boxed_str()),
                    o,
                )
            })
            .collect();
        Ok(Custom {
            blocks,
            operators: Box::leak(operators.into_boxed_slice()),
            defaults,
            signals,
        })
    }

    pub fn block_names(&self) -> Vec<&str> {
        self.blocks.iter().map(Block::name).collect()
    }

    /// The cylinder block of that name, for tests and the picture.
    pub fn cylinder(&self, name: &str) -> Option<&CylinderEl> {
        self.blocks.iter().find_map(|b| match b {
            Block::Cylinder(c) if c.name == name => Some(c),
            _ => None,
        })
    }

    pub fn tank(&self, name: &str) -> Option<&TankStation> {
        self.blocks.iter().find_map(|b| match b {
            Block::Tank(t) if t.name == name => Some(t),
            _ => None,
        })
    }
}

impl Plant for Custom {
    fn step(&mut self, dt_s: f64, outputs: &IoImage) -> IoImage {
        let mut inp = IoImage::new();
        for b in &mut self.blocks {
            match b {
                Block::Cylinder(e) => e.step(dt_s, outputs, &mut inp),
                Block::Valve(e) => e.step(dt_s, outputs, &mut inp),
                Block::Tank(e) => e.step(dt_s, outputs, &mut inp),
                Block::Lag(e) => e.step(dt_s, outputs, &mut inp),
                Block::Servo(e) => e.step(dt_s, outputs, &mut inp),
                Block::Button { .. } | Block::Lamp { .. } => {}
            }
        }
        inp
    }

    fn reset(&mut self) {
        for b in &mut self.blocks {
            match b {
                Block::Cylinder(e) => e.reset(),
                Block::Valve(e) => e.reset(),
                Block::Tank(e) => e.reset(),
                Block::Lag(e) => e.reset(),
                Block::Servo(e) => e.reset(),
                Block::Button { .. } | Block::Lamp { .. } => {}
            }
        }
    }
}

const IDS: u64 = 1800;

impl Demo for Custom {
    fn kind(&self) -> DemoKind {
        DemoKind::Custom
    }

    fn program(&self) -> &'static str {
        SAMPLE_PROGRAM
    }

    fn operators(&self) -> &'static [Operator] {
        self.operators
    }

    fn operator_defaults(&self) -> IoImage {
        self.defaults.clone()
    }

    fn signals(&self, inputs: &IoImage, outputs: &IoImage) -> Vec<SignalRow> {
        rows(&self.signals, inputs, outputs)
    }

    fn scene(&self, inputs: &IoImage, outputs: &IoImage) -> Scene {
        let n = self.blocks.len() as f32;
        let mut b = Builder::new(900.0 * n + 400.0, 1_800.0);
        b.bx(
            ItemKind::Other,
            IDS,
            (450.0 * (n - 1.0) + 100.0, 0.0, -40.0),
            (900.0 * n + 400.0, 1_000.0, 40.0),
            colour::BELT_STOP,
            None,
        );
        for (i, block) in self.blocks.iter().enumerate() {
            let x = 900.0 * i as f32;
            let id = IDS + 10 + 20 * i as u64;
            match block {
                Block::Cylinder(c) => {
                    let pos = c.cylinder.position() as f32;
                    let on = outputs.bool_at(&c.extend)
                        || c.retract.as_deref().is_some_and(|r| outputs.bool_at(r));
                    b.bx(
                        ItemKind::Device,
                        id,
                        (x, 0.0, 0.0),
                        (200.0, 200.0, 500.0),
                        lit(on),
                        Some(signal_label(
                            &format!("{} cylinder", c.name),
                            &c.extend,
                            on_off(outputs.bool_at(&c.extend)),
                        )),
                    );
                    b.bx(
                        ItemKind::Other,
                        id + 1,
                        (x, 0.0, 500.0),
                        (50.0, 50.0, 100.0 + pos * 600.0),
                        colour::STEEL,
                        None,
                    );
                    for (k, (addr, label)) in [(&c.back, "back"), (&c.front, "front")]
                        .into_iter()
                        .enumerate()
                    {
                        let on = inputs.bool_at(addr);
                        b.bx(
                            ItemKind::Device,
                            id + 2 + k as u64,
                            (x + 130.0, 0.0, 60.0 + 350.0 * k as f32),
                            (60.0, 60.0, 60.0),
                            lit(on),
                            Some(signal_label(
                                &format!("{} {label}", c.name),
                                addr,
                                on_off(on),
                            )),
                        );
                    }
                }
                Block::Valve(v) => {
                    let open = v.opening() as f32;
                    b.bx(
                        ItemKind::Other,
                        id,
                        (x, 0.0, 300.0),
                        (500.0, 100.0, 100.0),
                        colour::STEEL_DARK,
                        None,
                    );
                    b.bx(
                        ItemKind::Device,
                        id + 1,
                        (x, 0.0, 250.0),
                        (200.0, 200.0, 200.0),
                        lit(open > 0.5),
                        Some(signal_label(
                            &format!("{} valve", v.name),
                            &v.open_q,
                            &format!("{:.0} % open", open * 100.0),
                        )),
                    );
                }
                Block::Tank(t) => {
                    let fill = (t.tank.level_m() / t.tank.height_m).clamp(0.0, 1.0) as f32;
                    // A vessel open at the front (a sight window) so that the level can be seen: floor,
                    // back and two side walls.
                    b.bx(
                        ItemKind::Other,
                        id,
                        (x, -300.0, 0.0),
                        (600.0, 600.0, 20.0),
                        colour::STEEL,
                        Some(format!("{} {:.2} m", t.name, t.tank.level_m())),
                    );
                    for (k, (wx, wy, sx, sy)) in [
                        (x, 280.0 - 300.0, 600.0, 20.0),
                        (x - 290.0, -300.0, 20.0, 600.0),
                        (x + 290.0, -300.0, 20.0, 600.0),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        b.bx(
                            ItemKind::Other,
                            id + 5 + k as u64,
                            (wx, wy, 20.0),
                            (sx, sy, 880.0),
                            colour::STEEL,
                            None,
                        );
                    }
                    if fill > 0.01 {
                        b.bx(
                            ItemKind::Other,
                            id + 1,
                            (x, -270.0, 20.0),
                            (560.0, 540.0, 850.0 * fill),
                            colour::LONG_PRODUCT,
                            None,
                        );
                    }
                    for (k, (addr, label)) in [(&t.low_i, "low"), (&t.high_i, "high")]
                        .into_iter()
                        .enumerate()
                    {
                        let on = inputs.bool_at(addr);
                        b.bx(
                            ItemKind::Device,
                            id + 2 + k as u64,
                            (x + 330.0, -30.0, 200.0 + 500.0 * k as f32),
                            (60.0, 60.0, 60.0),
                            lit(on),
                            Some(signal_label(
                                &format!("{} {label}", t.name),
                                addr,
                                on_off(on),
                            )),
                        );
                    }
                }
                Block::Lag(l) => {
                    let heat = ((l.y - l.min) / (l.max - l.min)).clamp(0.0, 1.0) as f32;
                    b.bx(
                        ItemKind::Device,
                        id,
                        (x, 0.0, 0.0),
                        (500.0, 500.0, 500.0),
                        lit(heat > 0.5),
                        Some(signal_label(
                            &format!("{} value", l.name),
                            &l.value,
                            &format!("{:.1}", l.y),
                        )),
                    );
                    b.bx(
                        ItemKind::Other,
                        id + 1,
                        (x + 330.0, -30.0, 0.0),
                        (60.0, 60.0, 500.0 * heat.max(0.02)),
                        colour::LIT,
                        None,
                    );
                }
                Block::Servo(v) => {
                    // The stroke is drawn as 500 mm so that the sled at full stroke stays inside its own 900 mm.
                    let along = (v.pos / v.range_m) as f32 * 500.0;
                    b.bx(
                        ItemKind::Other,
                        id,
                        (x + 250.0, -50.0, 100.0),
                        (660.0, 100.0, 60.0),
                        colour::STEEL_DARK,
                        None,
                    );
                    b.bx(
                        ItemKind::Device,
                        id + 1,
                        (x + along, -80.0, 160.0),
                        (160.0, 160.0, 160.0),
                        lit(v.v.abs() > 0.01),
                        Some(signal_label(
                            &format!("{} position", v.name),
                            &v.position,
                            &format!("{:.3} m", v.pos),
                        )),
                    );
                }
                Block::Button { name, address } => {
                    let on = inputs.bool_at(address);
                    b.bx(
                        ItemKind::Device,
                        id,
                        (x, 0.0, 0.0),
                        (200.0, 200.0, 150.0),
                        lit(on),
                        Some(signal_label(name, address, on_off(on))),
                    );
                }
                Block::Lamp { name, address } => {
                    let on = outputs.bool_at(address);
                    b.bx(
                        ItemKind::Device,
                        id,
                        (x, 0.0, 0.0),
                        (200.0, 200.0, 200.0),
                        if on { colour::LIT } else { colour::DARK },
                        Some(signal_label(name, address, on_off(on))),
                    );
                }
            }
        }
        b.scene
    }

    fn status(&self) -> Vec<(String, String)> {
        let mut s = vec![("Blocks".to_string(), self.blocks.len().to_string())];
        for b in &self.blocks {
            match b {
                Block::Cylinder(c) => s.push((
                    c.name.clone(),
                    format!("{:.0} % out", c.cylinder.position() * 100.0),
                )),
                Block::Valve(v) => {
                    s.push((v.name.clone(), format!("{:.0} % open", v.opening() * 100.0)))
                }
                Block::Tank(t) => s.push((t.name.clone(), format!("{:.2} m", t.tank.level_m()))),
                Block::Lag(l) => s.push((l.name.clone(), format!("{:.1}", l.y))),
                Block::Servo(v) => s.push((v.name.clone(), format!("{:.3} m", v.pos))),
                _ => {}
            }
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plant::demo::CoSim;

    #[test]
    fn a_lag_block_reaches_63_percent_of_its_step_after_one_time_constant() {
        // Full drive, gain 100 K, tau 150 s: after 150 s the value is 20 + 100 x (1 - 1/e) = 83.2,
        // which is (83.2 - 20) / 100 x 27648 = 17476 counts.
        let text = "lag oven drive=%QW64 value=%IW65 gain=100 tau_s=150 ambient=20 max=120";
        let mut c = Custom::parse(text).unwrap();
        let mut out = IoImage::new();
        out.set("%QW64", IoValue::Int(27648));
        let mut inp = IoImage::new();
        for _ in 0..15_000 {
            inp = c.step(0.01, &out);
        }
        let counts = inp.real_at("%IW65");
        assert!((counts - 17_476.0).abs() < 5.0, "{counts}");
    }

    #[test]
    fn a_servo_block_covers_a_metre_in_one_and_a_half_seconds() {
        // 1 m/s and 2 m/s2: 0.5 s accelerating over 0.25 m, 0.5 s braking over 0.25 m, 0.5 m at 1 m/s.
        let text = "servo arm setpoint=%QW66 position=%IW66 range_m=1 speed=1 accel=2";
        let mut c = Custom::parse(text).unwrap();
        let mut out = IoImage::new();
        out.set("%QW66", IoValue::Int(27648));
        let mut t = 0.0_f64;
        let mut counts = 0.0_f64;
        while counts < 27648.0 && t < 5.0 {
            counts = c.step(0.001, &out).real_at("%IW66");
            t += 0.001;
        }
        assert!((t - 1.5_f64).abs() < 0.03, "{t}");
    }

    #[test]
    fn an_analog_block_needs_analog_addresses() {
        let e = Custom::parse("lag oven drive=%QX0.0 value=%IW65")
            .err()
            .unwrap();
        assert!(e.message.contains("analog word"), "{e}");
        let e = Custom::parse("servo a setpoint=%QW1 position=%IW1\nlag b drive=%QW1 value=%IW2")
            .err()
            .unwrap();
        assert_eq!(e.line, 2);
        assert!(e.message.contains("already driven"), "{e}");
    }

    #[test]
    fn the_sample_parses_into_five_blocks() {
        let c = Custom::parse(SAMPLE).unwrap();
        assert_eq!(c.block_names(), ["press", "inlet", "buffer", "go", "ready"]);
        assert_eq!(c.operators.len(), 1);
    }

    #[test]
    fn mistakes_are_reported_with_the_line_number() {
        let e = Custom::parse("cylinder a extend=%QX0.0 back=%IX0.0\n")
            .err()
            .unwrap();
        assert_eq!(e.line, 1);
        assert!(e.message.contains("front"), "{e}");
        let e = Custom::parse("# note\nmotor m run=%QX0.0\n").err().unwrap();
        assert_eq!(e.line, 2);
        assert!(e.message.contains("unknown block"), "{e}");
        let e = Custom::parse("cylinder a extend=%IX0.0 back=%IX0.1 front=%IX0.2\n")
            .err()
            .unwrap();
        assert!(e.message.contains("PLC output"), "{e}");
        let e =
            Custom::parse("tank t pump=%QX0.0 outlet=%QX0.1 low=%IX0.0 high=%IX0.1 level=%IX0.2\n")
                .err()
                .unwrap();
        assert!(e.message.contains("analog"), "{e}");
        assert!(Custom::parse("").is_err());
    }

    #[test]
    fn two_blocks_cannot_share_an_output_or_an_input() {
        let two = "cylinder a extend=%QX0.0 back=%IX0.0 front=%IX0.1\ncylinder b extend=%QX0.0 back=%IX0.2 front=%IX0.3\n";
        assert!(
            Custom::parse(two)
                .err()
                .unwrap()
                .message
                .contains("already driven")
        );
        let two = "cylinder a extend=%QX0.0 back=%IX0.0 front=%IX0.1\ncylinder b extend=%QX0.1 back=%IX0.0 front=%IX0.3\n";
        assert!(
            Custom::parse(two)
                .err()
                .unwrap()
                .message
                .contains("already used")
        );
        let twice = "lamp a address=%QX0.0\nlamp a address=%QX0.1\n";
        assert!(
            Custom::parse(twice)
                .err()
                .unwrap()
                .message
                .contains("already a block")
        );
    }

    #[test]
    fn the_sample_program_strokes_the_press_when_the_button_is_pressed() {
        let c = Custom::parse(SAMPLE).unwrap();
        let mut sim = CoSim::with_demo(Box::new(c), SAMPLE_PROGRAM).unwrap();
        sim.advance(0.5);
        sim.set_operator("%IX1.0", true);
        sim.advance(0.2);
        sim.set_operator("%IX1.0", false);
        // 0.6 s out, then the program retracts for 0.5 s.
        sim.advance(0.8);
        let out = sim.demo.status();
        assert!(
            out.iter().any(|(k, v)| k == "press" && v != "0 % out"),
            "{out:?}"
        );
        sim.advance(2.0);
        assert!(sim.inputs().bool_at("%IX0.0"), "back switch is on again");
        assert!(sim.outputs().bool_at("%QX1.0"), "ready lamp is on");
    }

    #[test]
    fn a_tank_block_fills_when_its_pump_is_driven() {
        let text = "tank t pump=%QX0.0 outlet=%QX0.1 low=%IX0.0 high=%IX0.1 level=%IW64 area=0.5 height=2\n";
        let mut c = Custom::parse(text).unwrap();
        let mut out = IoImage::new();
        out.set_bool("%QX0.0", true);
        for _ in 0..3000 {
            c.step(0.01, &out);
        }
        assert!(c.tank("t").unwrap().tank.level_m() > 0.3);
    }

    #[test]
    fn a_misspelt_key_and_a_marker_address_are_errors() {
        let e = Custom::parse("cylinder c1 extend=%QX0.0 back=%IX0.0 front=%IX0.1 extnd_s=2")
            .err()
            .unwrap();
        assert!(e.message.contains("not a key"), "{e}");
        let e = Custom::parse("lamp h1 address=%MX0.0").err().unwrap();
        assert!(e.message.contains("marker"), "{e}");
    }

    #[test]
    fn the_tank_outlet_empties_a_full_tank_in_about_two_minutes() {
        let t = Tank::new(0.5, 2.0, 2.0 * 0.5 * 2.0_f64.sqrt() / 120.0);
        let mut t = t.with_level(2.0);
        let mut s = 0.0;
        while t.level_m() > 0.01 && s < 1000.0 {
            t.step(0.1, 0.0, 1.0);
            s += 0.1;
        }
        assert!((100.0..=140.0).contains(&s), "{s}");
    }

    #[test]
    fn an_invalid_nc_value_is_an_error() {
        let e = Custom::parse("switch s address=%IX0.0 nc=yes\n")
            .err()
            .unwrap();
        assert!(
            e.message.contains("nc must be true or false"),
            "{}",
            e.message
        );
        assert!(Custom::parse("switch s address=%IX0.0 nc=true\n").is_ok());
    }

    #[test]
    fn no_part_of_the_picture_stands_loose() {
        let p = Custom::parse(SAMPLE).unwrap();
        let scene = p.scene(&IoImage::new(), &IoImage::new());
        let loose = crate::plant::scene::loose_items(&scene, 30.0);
        assert!(loose.is_empty(), "items that touch nothing: {loose:?}");
    }

    #[test]
    fn a_servo_at_full_stroke_stays_inside_its_own_900_mm_and_the_floor() {
        let mut p = Custom::parse(
            "servo arm setpoint=%QW66 position=%IW66 range_m=1.2\nlag oven drive=%QW64 value=%IW65 gain=100 tau_s=150\nservo last setpoint=%QW68 position=%IW68 range_m=1.0",
        )
        .unwrap();
        for b in p.blocks.iter_mut() {
            if let Block::Servo(v) = b {
                v.pos = v.range_m;
            }
        }
        let scene = p.scene(&IoImage::new(), &IoImage::new());
        let span = |n: usize| {
            let lo = IDS + 10 + 20 * n as u64;
            let (mut a, mut z) = (f32::MAX, f32::MIN);
            for i in scene
                .items
                .iter()
                .filter(|i| (lo..lo + 20).contains(&i.id.raw))
            {
                let w = scene.world_bounds(i);
                a = a.min(w.min.x);
                z = z.max(w.max.x);
            }
            (a, z)
        };
        for n in 0..2 {
            assert!(
                span(n).1 <= span(n + 1).0 + 1e-3,
                "block {n} reaches into the next one: {:?} {:?}",
                span(n),
                span(n + 1)
            );
        }
        let floor = scene.world_bounds(scene.items.iter().find(|i| i.id.raw == IDS).unwrap());
        assert!(
            span(2).1 <= floor.max.x + 1e-3,
            "the last servo hangs beside the floor: {:?} {floor:?}",
            span(2)
        );
    }

    #[test]
    fn scene_ids_are_unique() {
        let c = Custom::parse(SAMPLE).unwrap();
        let scene = c.scene(&IoImage::new(), &IoImage::new());
        let mut ids: Vec<_> = scene.items.iter().map(|i| format!("{:?}", i.id)).collect();
        let n = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), n);
    }
}
