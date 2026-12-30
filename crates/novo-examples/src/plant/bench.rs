//! A plant assembled from elements, each bound to channel addresses.

use super::actuator::{Cylinder, CylinderDrive, Motor, Valve};
use super::fault::FieldFault;
use super::io::{IoImage, IoValue, Plant};
use super::process::Tank;
use super::sensor::{DigitalSensor, Transmitter, counts_from_ma};

/// One piece of the field side: reads what the PLC wrote, writes what the PLC will read.
pub trait Element {
    fn name(&self) -> &str;
    fn step(&mut self, dt_s: f64, outputs: &IoImage, inputs: &mut IoImage);
    fn reset(&mut self);
    /// Inject a fault on the named signal of this element (`"back"`, `"level"`, ...).
    /// Returns `false` when the element has no such signal.
    fn inject(&mut self, signal: &str, fault: FieldFault) -> bool;
    fn clear_faults(&mut self);
}

/// The plant: elements stepped in order, one shared clock.
#[derive(Default)]
pub struct Bench {
    elements: Vec<Box<dyn Element>>,
    time_s: f64,
}

impl Bench {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with(mut self, element: impl Element + 'static) -> Self {
        self.elements.push(Box::new(element));
        self
    }

    pub fn time_s(&self) -> f64 {
        self.time_s
    }

    /// Inject a fault into `signal` of the element called `element`; `false` if either is unknown.
    pub fn inject(&mut self, element: &str, signal: &str, fault: FieldFault) -> bool {
        self.elements
            .iter_mut()
            .find(|e| e.name() == element)
            .is_some_and(|e| e.inject(signal, fault))
    }

    pub fn clear_faults(&mut self) {
        for e in &mut self.elements {
            e.clear_faults();
        }
    }
}

impl Plant for Bench {
    fn step(&mut self, dt_s: f64, outputs: &IoImage) -> IoImage {
        self.time_s += dt_s;
        let mut inputs = IoImage::new();
        for e in &mut self.elements {
            e.step(dt_s, outputs, &mut inputs);
        }
        inputs
    }

    fn reset(&mut self) {
        self.time_s = 0.0;
        for e in &mut self.elements {
            e.reset();
        }
    }
}

/// A cylinder: extend (and retract) solenoids in, back and front switches out.
pub struct CylinderEl {
    pub name: String,
    pub cylinder: Cylinder,
    pub extend: String,
    pub retract: Option<String>,
    pub back: String,
    pub front: String,
    back_sensor: DigitalSensor,
    front_sensor: DigitalSensor,
}

impl CylinderEl {
    pub fn new(
        name: &str,
        cylinder: Cylinder,
        extend: &str,
        retract: Option<&str>,
        back: &str,
        front: &str,
    ) -> Self {
        Self {
            name: name.into(),
            cylinder,
            extend: extend.into(),
            retract: retract.map(String::from),
            back: back.into(),
            front: front.into(),
            back_sensor: DigitalSensor::new(),
            front_sensor: DigitalSensor::new(),
        }
    }

    /// Single-acting cylinder with one solenoid.
    pub fn single(
        name: &str,
        extend_s: f64,
        retract_s: f64,
        q: &str,
        back: &str,
        front: &str,
    ) -> Self {
        Self::new(
            name,
            Cylinder::new(CylinderDrive::SingleActing, extend_s, retract_s),
            q,
            None,
            back,
            front,
        )
    }
}

impl Element for CylinderEl {
    fn name(&self) -> &str {
        &self.name
    }

    fn step(&mut self, dt_s: f64, out: &IoImage, inp: &mut IoImage) {
        let ext = out.bool_at(&self.extend);
        let ret = self.retract.as_deref().is_some_and(|a| out.bool_at(a));
        self.cylinder.step(dt_s, ext, ret);
        let b = self.back_sensor.read(dt_s, self.cylinder.back_switch());
        let f = self.front_sensor.read(dt_s, self.cylinder.front_switch());
        inp.set_bool(&self.back, b);
        inp.set_bool(&self.front, f);
    }

    fn reset(&mut self) {
        self.cylinder.reset();
    }

    fn inject(&mut self, signal: &str, fault: FieldFault) -> bool {
        match signal {
            "back" => self.back_sensor.inject(fault),
            "front" => self.front_sensor.inject(fault),
            _ => return false,
        }
        true
    }

    fn clear_faults(&mut self) {
        self.back_sensor.clear_fault();
        self.front_sensor.clear_fault();
    }
}

/// A motorised valve, door leaf or damper: open command in, closed and open switches out.
pub struct ValveEl {
    pub name: String,
    pub valve: Valve,
    pub open_q: String,
    pub closed_i: String,
    pub open_i: String,
    closed_sensor: DigitalSensor,
    open_sensor: DigitalSensor,
}

impl ValveEl {
    pub fn new(name: &str, valve: Valve, open_q: &str, closed_i: &str, open_i: &str) -> Self {
        Self {
            name: name.into(),
            valve,
            open_q: open_q.into(),
            closed_i: closed_i.into(),
            open_i: open_i.into(),
            closed_sensor: DigitalSensor::new(),
            open_sensor: DigitalSensor::new(),
        }
    }

    /// Closed and open switch states as the PLC input sees them (after faults), set by `step`.
    pub fn opening(&self) -> f64 {
        self.valve.opening()
    }
}

impl Element for ValveEl {
    fn name(&self) -> &str {
        &self.name
    }

    fn step(&mut self, dt_s: f64, out: &IoImage, inp: &mut IoImage) {
        self.valve.step(dt_s, out.bool_at(&self.open_q));
        let c = self.closed_sensor.read(dt_s, self.valve.is_closed());
        let o = self.open_sensor.read(dt_s, self.valve.is_open());
        inp.set_bool(&self.closed_i, c);
        inp.set_bool(&self.open_i, o);
    }

    fn reset(&mut self) {
        self.valve.reset();
    }

    fn inject(&mut self, signal: &str, fault: FieldFault) -> bool {
        match signal {
            "closed" => self.closed_sensor.inject(fault),
            "open" => self.open_sensor.inject(fault),
            _ => return false,
        }
        true
    }

    fn clear_faults(&mut self) {
        self.closed_sensor.clear_fault();
        self.open_sensor.clear_fault();
    }
}

/// A pump station: a tank with a fill pump (a motor on `pump_q`, `flow_m3s` at full speed), an
/// outlet valve (`outlet_q`, opened by the PLC), level switches low and high and an analog level
/// transmitter (4-20 mA over `0..height`, raw counts at `level_ai`).
pub struct TankStation {
    pub name: String,
    pub tank: Tank,
    pub pump: Motor,
    pub flow_m3s: f64,
    pub outlet: Valve,
    pub pump_q: String,
    pub outlet_q: String,
    pub low_i: String,
    pub high_i: String,
    pub level_ai: String,
    pub low_at_m: f64,
    pub high_at_m: f64,
    low_sensor: DigitalSensor,
    high_sensor: DigitalSensor,
    transmitter: Transmitter,
    start_level_m: f64,
}

#[allow(clippy::too_many_arguments)]
impl TankStation {
    pub fn new(
        name: &str,
        tank: Tank,
        flow_m3s: f64,
        pump_q: &str,
        outlet_q: &str,
        low_i: &str,
        high_i: &str,
        level_ai: &str,
    ) -> Self {
        let h = tank.height_m;
        Self {
            name: name.into(),
            tank,
            pump: Motor::new(2.0, 3.0),
            flow_m3s,
            outlet: Valve::solenoid(),
            pump_q: pump_q.into(),
            outlet_q: outlet_q.into(),
            low_i: low_i.into(),
            high_i: high_i.into(),
            level_ai: level_ai.into(),
            low_at_m: 0.2 * h,
            high_at_m: 0.8 * h,
            low_sensor: DigitalSensor::new(),
            high_sensor: DigitalSensor::new(),
            transmitter: Transmitter::new(0.0, h, 1),
            start_level_m: 0.0,
        }
    }

    pub fn starting_at(mut self, level_m: f64) -> Self {
        self.start_level_m = level_m;
        self.tank.reset(level_m);
        self
    }
}

impl Element for TankStation {
    fn name(&self) -> &str {
        &self.name
    }

    fn step(&mut self, dt_s: f64, out: &IoImage, inp: &mut IoImage) {
        self.pump.step(dt_s, out.bool_at(&self.pump_q));
        self.outlet.step(dt_s, out.bool_at(&self.outlet_q));
        let q_in = self.flow_m3s * self.pump.speed();
        self.tank.step(dt_s, q_in, self.outlet.opening());
        let level = self.tank.level_m();
        // Level switches: NC-style low (on while the level is above), NO-style high.
        let low = self.low_sensor.read(dt_s, level > self.low_at_m);
        let high = self.high_sensor.read(dt_s, level >= self.high_at_m);
        inp.set_bool(&self.low_i, low);
        inp.set_bool(&self.high_i, high);
        let ma = self.transmitter.current_ma(level);
        inp.set(&self.level_ai, IoValue::Int(counts_from_ma(ma)));
    }

    fn reset(&mut self) {
        self.tank.reset(self.start_level_m);
        self.pump.reset();
        self.outlet.reset();
    }

    fn inject(&mut self, signal: &str, fault: FieldFault) -> bool {
        match signal {
            "low" => self.low_sensor.inject(fault),
            "high" => self.high_sensor.inject(fault),
            "level" => self.transmitter.inject(fault),
            _ => return false,
        }
        true
    }

    fn clear_faults(&mut self) {
        self.low_sensor.clear_fault();
        self.high_sensor.clear_fault();
        self.transmitter.clear_fault();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plant::sensor::value_from_counts;

    fn run(bench: &mut Bench, outputs: &IoImage, seconds: f64, dt: f64) -> IoImage {
        let mut last = IoImage::new();
        for _ in 0..(seconds / dt).round() as usize {
            last = bench.step(dt, outputs);
        }
        last
    }

    #[test]
    fn cylinder_element_closes_the_loop_through_addresses() {
        let mut bench = Bench::new().with(CylinderEl::single(
            "Y1", 0.5, 0.5, "%Q0.0", "%I0.0", "%I0.1",
        ));
        let mut q = IoImage::new();
        let idle = run(&mut bench, &q, 0.1, 0.01);
        assert!(idle.bool_at("%I0.0") && !idle.bool_at("%I0.1"));
        q.set_bool("%Q0.0", true);
        let mid = run(&mut bench, &q, 0.25, 0.01);
        assert!(!mid.bool_at("%I0.0") && !mid.bool_at("%I0.1"));
        let out = run(&mut bench, &q, 0.3, 0.01);
        assert!(out.bool_at("%I0.1") && !out.bool_at("%I0.0"));
    }

    #[test]
    fn stuck_front_switch_is_what_a_program_with_a_timeout_must_catch() {
        let mut bench = Bench::new().with(CylinderEl::single(
            "Y1", 0.5, 0.5, "%Q0.0", "%I0.0", "%I0.1",
        ));
        assert!(bench.inject("Y1", "front", FieldFault::Stuck(false)));
        assert!(!bench.inject("Y1", "nonsense", FieldFault::WireBreak));
        let mut q = IoImage::new();
        q.set_bool("%Q0.0", true);
        let after = run(&mut bench, &q, 2.0, 0.01);
        assert!(
            !after.bool_at("%I0.1"),
            "cylinder is out but the input never says so"
        );
        bench.clear_faults();
        assert!(run(&mut bench, &q, 0.01, 0.01).bool_at("%I0.1"));
    }

    #[test]
    fn pump_station_fills_to_the_high_switch_under_a_bang_bang_program() {
        // 1 m2, 2 m high, 4 L/s: high switch at 1.6 m, low at 0.4 m. Full-speed fill from 0.4 m
        // takes (1.6-0.4)/0.004 = 300 s plus the run-up (2 s at half the flow = 2 s lost... the
        // pump delivers 0.5*0.004*2 = 0.004 m3 less than the straight fill).
        let tank = Tank::new(1.0, 2.0, 0.0);
        let mut bench = Bench::new().with(
            TankStation::new(
                "T1", tank, 0.004, "%Q0.0", "%Q0.1", "%I0.0", "%I0.1", "%IW64",
            )
            .starting_at(0.4),
        );
        let mut q = IoImage::new();
        q.set_bool("%Q0.0", true);
        let mut stopped_at = None;
        for step in 0..60_000 {
            let inp = bench.step(0.01, &q);
            if inp.bool_at("%I0.1") {
                q.set_bool("%Q0.0", false);
                stopped_at = Some(f64::from(step + 1) * 0.01);
                break;
            }
        }
        let t = stopped_at.expect("the high switch must trip");
        // Needed volume 1.2 m3 / 1 m2 minus the run-up shortfall: t = 300 + 1 s (shortfall volume
        // 0.004 m3 = 1 s of full flow).
        assert!((t - 301.0).abs() < 0.05, "{t}");
        // The pump coasts down for 3 s at half the flow on average: 0.004 * 1.5 = 0.006 m (+).
        let coast = run(&mut bench, &q, 5.0, 0.01);
        let level = value_from_counts(
            match coast.get("%IW64") {
                Some(IoValue::Int(c)) => c,
                _ => panic!("no level count"),
            },
            0.0,
            2.0,
        );
        assert!((level - 1.606).abs() < 0.002, "{level}");
    }

    #[test]
    fn level_wire_break_reads_underflow() {
        let tank = Tank::new(1.0, 2.0, 0.0);
        let mut bench = Bench::new().with(
            TankStation::new(
                "T1", tank, 0.004, "%Q0.0", "%Q0.1", "%I0.0", "%I0.1", "%IW64",
            )
            .starting_at(1.0),
        );
        let q = IoImage::new();
        let ok = run(&mut bench, &q, 0.1, 0.01);
        assert_eq!(ok.get("%IW64"), Some(IoValue::Int(13824)));
        bench.inject("T1", "level", FieldFault::WireBreak);
        let broken = run(&mut bench, &q, 0.1, 0.01);
        assert_eq!(broken.get("%IW64"), Some(IoValue::Int(-32768)));
    }

    #[test]
    fn reset_restores_the_start_state_and_the_clock() {
        let mut bench = Bench::new().with(CylinderEl::single(
            "Y1", 0.5, 0.5, "%Q0.0", "%I0.0", "%I0.1",
        ));
        let mut q = IoImage::new();
        q.set_bool("%Q0.0", true);
        run(&mut bench, &q, 1.0, 0.01);
        bench.reset();
        assert_eq!(bench.time_s(), 0.0);
        assert!(bench.step(0.01, &IoImage::new()).bool_at("%I0.0"));
    }
}
