//! The pump station generator (process and pumping kit): a duty and standby pump station drawn as
//! supply, one feeder per pump, level sensing with float switches, a pump alternation controller
//! and one control column per pump (hand or automatic), with a sized cabinet.
//!
//! The feeders reuse the lineup's drawing and its planning articles, so a station is an ordinary
//! project that passes the same gates as a shipped example. The sizing comes from
//! [`crate::pumping`] and every number is labelled formula or estimate. Illustrative: not a verified
//! design; pipe drawing, water hammer and pump curve fitting are not covered.

use super::field::{
    self, FieldContact, FieldSide, MotorControl, Pins, Rung, estop_page, lamp_device, motor_column,
    relay_device, warning_lamp_device,
};
use super::{
    Draft, Feeder, FeederRow, Lineup, LineupError, Part, SpecTexts, SupplyInput, lineup_from_rows,
    power_feeder, zone_tag,
};
use crate::pumping::{
    Basis,
    booster::{self, BoosterSpec},
    cooling::{self, CoolingSpec},
    duty::{Scheme, wet_well_volume_m3},
    hydraulics::{self, Fluid, PumpCurve, System},
    pit::{self, PitSpec},
    sizing::{MOTOR_KW, pick_motor},
};

/// Most pumps one station draws (the alternation controller has four outputs).
const MAX_PUMPS: usize = 4;

/// What starts and stops the pumps.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Control {
    /// Float switches in a wet well or tank: the pumps empty it.
    Level,
    /// A booster set: pressure switches start the pumps below the cut-in pressure and stop them
    /// at the cut-out pressure. Gauge pressures in bar.
    Pressure { cut_in_bar: f64, cut_out_bar: f64 },
    /// Cooling water: temperature switches in a warm basin start the pumps, which lift the water over
    /// a cooling tower. The heat of the machines in kW, the temperatures and the wet bulb temperature
    /// of the air on the design day in degrees C.
    Cooling {
        load_kw: f64,
        start_c: f64,
        stop_c: f64,
        wet_bulb_c: f64,
    },
}

impl Control {
    /// What a pump motor carries as [`pit::PUMP_KEY`].
    fn place(self) -> &'static str {
        match self {
            Control::Level => "pit",
            Control::Pressure { .. } => "booster",
            Control::Cooling { .. } => "cooling",
        }
    }
}

/// The lag pump joins and the alarm comes this far above the start temperature, K (planning).
const HIGH_ABOVE_START_K: f64 = 2.0;

/// The membrane vessel is precharged this far below the cut-in pressure, bar (a common setting
/// rule; follow the vessel maker's).
const PRECHARGE_BELOW_CUT_IN_BAR: f64 = 0.2;
const ATMOSPHERE_BAR: f64 = 1.013;
const G: f64 = 9.80665;

/// The loop of the pressure transmitter: supply V, the least the transmitter needs V, the largest current mA.
const LOOP_SUPPLY_V: f64 = 24.0;
const TRANSMITTER_MIN_V: f64 = 12.0;
const LOOP_MAX_MA: f64 = 22.0;

/// Share of a membrane vessel's total volume that leaves it between cut-out and cut-in pressure
/// (Boyle's law at constant temperature, gauge pressures turned absolute).
fn drawdown_share(cut_in_bar: f64, cut_out_bar: f64) -> f64 {
    let precharge = cut_in_bar - PRECHARGE_BELOW_CUT_IN_BAR + ATMOSPHERE_BAR;
    precharge / (cut_in_bar + ATMOSPHERE_BAR) - precharge / (cut_out_bar + ATMOSPHERE_BAR)
}

/// The pressure drives hold between the switches, which then only start and stop the set: nearer to
/// cut-in, so the vessel can still fill when the set goes to sleep (planning).
fn setpoint(cut_in_bar: f64, cut_out_bar: f64) -> f64 {
    rounded(cut_in_bar + 0.4 * (cut_out_bar - cut_in_bar))
}

/// What the configurator asks.
#[derive(Debug, Clone, PartialEq)]
pub struct PumpStationInput {
    pub name: String,
    /// The plant tag with its equals sign (`=PS`).
    pub plant: String,
    /// Design flow of the whole station in m3/h (all duty pumps together).
    pub flow_m3h: f64,
    /// Static head, discharge pipe and fittings. A booster takes its static head from the
    /// cut-out pressure instead.
    pub system: System,
    pub control: Control,
    /// Pump efficiency at the duty point (0 to 1).
    pub efficiency: f64,
    pub scheme: Scheme,
    /// Pumps on frequency drives; else direct-on-line.
    pub vfd: bool,
    /// Submersible pumps with a thermostat in the winding and a leak sensor behind the shaft seal.
    pub monitoring: bool,
    /// Starts per hour the motors and contactors may take.
    pub starts_per_hour: f64,
    /// Motor cable length in m.
    pub cable_m: f64,
    pub short_circuit_ka: f64,
    /// Liquid level above the pump centre line at the lowest level, m (negative for a suction lift).
    pub suction_level_m: f64,
    /// Friction loss of the suction side at the duty flow, m.
    pub suction_loss_m: f64,
    /// NPSH the pump needs at the duty flow, m; 0 when not known (no check).
    pub npsh_required_m: f64,
    /// Input resistance of one drive's 4-20 mA input, ohm (an estimate until the data sheet is read).
    pub drive_input_ohm: f64,
}

impl Default for PumpStationInput {
    fn default() -> Self {
        PumpStationInput {
            name: "Pump station (configured)".into(),
            plant: "=PS".into(),
            flow_m3h: 36.0,
            system: System {
                static_head_m: 12.0,
                length_m: 120.0,
                diameter_mm: 100.0,
                roughness_mm: 0.046,
                minor_k: 8.0,
                temp_c: 15.0,
                fluid: Fluid::Water,
            },
            efficiency: 0.65,
            control: Control::Level,
            scheme: Scheme {
                duty: 1,
                standby: 1,
            },
            vfd: false,
            monitoring: false,
            starts_per_hour: 10.0,
            cable_m: 30.0,
            short_circuit_ka: 10.0,
            suction_level_m: 0.5,
            suction_loss_m: 0.3,
            npsh_required_m: 0.0,
            drive_input_ohm: 100.0,
        }
    }
}

/// What was computed, for the screen and for the project's properties.
#[derive(Debug, Clone, PartialEq)]
pub struct PumpStationReport {
    pub flow_per_pump_m3h: f64,
    pub head_m: f64,
    pub shaft_kw: f64,
    pub motor_kw: f64,
    pub velocity_ms: f64,
    /// Water between the start and the stop of a pump: the wet well's, or the vessel's drawdown.
    pub wet_well_m3: f64,
    /// Total volume of a booster's membrane vessel; 0 without one.
    pub vessel_m3: f64,
    pub npsh_available_m: f64,
    /// Plain sentences, each with its label.
    pub notes: Vec<(String, Basis)>,
}

impl PumpStationReport {
    /// `(key, value)` text pairs the project keeps as `pump.config.<key>`.
    pub fn to_pairs(&self) -> Vec<(String, String)> {
        [
            ("flow_per_pump_m3h", self.flow_per_pump_m3h),
            ("head_m", self.head_m),
            ("shaft_kw", self.shaft_kw),
            ("motor_kw", self.motor_kw),
            ("velocity_ms", self.velocity_ms),
            ("wet_well_m3", self.wet_well_m3),
            ("vessel_m3", self.vessel_m3),
            ("npsh_available_m", self.npsh_available_m),
        ]
        .into_iter()
        .filter(|(k, v)| *k != "vessel_m3" || *v > 0.0)
        .map(|(k, v)| (k.to_owned(), format!("{v:.3}")))
        .collect()
    }
}

/// The generated station.
#[derive(Debug, Clone, PartialEq)]
pub struct PumpStation {
    pub lineup: Lineup,
    pub texts: SpecTexts,
    pub report: PumpStationReport,
}

/// Height between the start and the stop float of the pit the live view fills, m, and the distances
/// of the other levels. Planning values: the sizing gives a volume, not a shape.
const START_ABOVE_STOP_M: f64 = 1.0;
const STOP_M: f64 = 0.5;

/// Four decimals: the property is text a person can read.
fn rounded(v: f64) -> f64 {
    (v * 1e4).round() / 1e4
}

/// The pit the live view fills: the volume between start and stop is the sized one.
fn pit_spec(input: &PumpStationInput, report: &PumpStationReport) -> PitSpec {
    let s = &input.system;
    let start_m = STOP_M + START_ABOVE_STOP_M;
    PitSpec {
        area_m2: rounded(report.wet_well_m3 / START_ABOVE_STOP_M),
        height_m: start_m + 0.8,
        inlet_m: 0.2,
        dry_m: 0.3,
        stop_m: STOP_M,
        start_m,
        high_m: start_m + 0.3,
        pump_flow_m3h: rounded(report.flow_per_pump_m3h),
        pump_head_m: rounded(report.head_m),
        efficiency: input.efficiency,
        static_head_m: s.static_head_m,
        pipe_length_m: s.length_m,
        pipe_diameter_mm: s.diameter_mm,
        pipe_roughness_mm: s.roughness_mm,
        pipe_minor_k: s.minor_k,
        temp_c: s.temp_c,
        seed_oil: s.fluid == Fluid::SeedOil,
        curve: Vec::new(),
    }
}

/// The set the live view keeps under pressure.
fn booster_spec(
    input: &PumpStationInput,
    report: &PumpStationReport,
    (cut_in_bar, cut_out_bar): (f64, f64),
) -> BoosterSpec {
    let s = &input.system;
    BoosterSpec {
        cut_in_bar,
        cut_out_bar,
        lag_bar: rounded(cut_in_bar - PRECHARGE_BELOW_CUT_IN_BAR),
        setpoint_bar: input.vfd.then(|| setpoint(cut_in_bar, cut_out_bar)),
        vessel_m3: rounded(report.vessel_m3),
        precharge_bar: rounded(cut_in_bar - PRECHARGE_BELOW_CUT_IN_BAR),
        starts_per_hour: input.starts_per_hour,
        inlet_level_m: input.suction_level_m,
        pump_flow_m3h: rounded(report.flow_per_pump_m3h),
        pump_head_m: rounded(report.head_m),
        efficiency: input.efficiency,
        pipe_length_m: s.length_m,
        pipe_diameter_mm: s.diameter_mm,
        pipe_roughness_mm: s.roughness_mm,
        pipe_minor_k: s.minor_k,
        temp_c: s.temp_c,
        curve: Vec::new(),
    }
}

/// The basin and the tower the live view runs.
fn cooling_spec(
    input: &PumpStationInput,
    report: &PumpStationReport,
    control: Control,
) -> Option<CoolingSpec> {
    let Control::Cooling {
        load_kw,
        start_c,
        stop_c,
        wet_bulb_c,
    } = control
    else {
        return None;
    };
    let s = &input.system;
    let share =
        cooling::tower_share(load_kw, input.flow_m3h, (stop_c, start_c), wet_bulb_c).ok()?;
    Some(CoolingSpec {
        load_kw,
        basin_m3: rounded(report.wet_well_m3),
        stop_c,
        start_c,
        high_c: start_c + HIGH_ABOVE_START_K,
        wet_bulb_c,
        tower_share: rounded(share),
        design_flow_m3h: input.flow_m3h,
        starts_per_hour: input.starts_per_hour,
        pump_flow_m3h: rounded(report.flow_per_pump_m3h),
        pump_head_m: rounded(report.head_m),
        efficiency: input.efficiency,
        static_head_m: s.static_head_m,
        pipe_length_m: s.length_m,
        pipe_diameter_mm: s.diameter_mm,
        pipe_roughness_mm: s.roughness_mm,
        pipe_minor_k: s.minor_k,
        curve: Vec::new(),
    })
}

/// Sizes the pumps and draws the station; refuses in plain words what it cannot draw.
pub fn pump_station(input: &PumpStationInput) -> Result<PumpStation, LineupError> {
    let mut input = input.clone();
    if let Control::Cooling { start_c, .. } = input.control {
        // The basin says what the pumps lift and how warm it is.
        input.system.fluid = Fluid::Water;
        input.system.temp_c = start_c;
    }
    let input = &input;
    let report = size(input)?;
    let total = input.scheme.total();
    let row = FeederRow {
        name: "Pump".into(),
        count: total,
        power_kw: report.motor_kw,
        starter: if input.vfd { "drive" } else { "dol" }.into(),
        control: "local".into(),
        length_m: input.cable_m,
        heater: false,
        spare: false,
        section: String::new(),
    };
    let supply = SupplyInput {
        id: "pump-station-configured".into(),
        name: input.name.clone(),
        plant: input.plant.clone(),
        short_circuit_ka: input.short_circuit_ka,
        diversity: input.scheme.duty as f64 / total as f64,
    };
    let from = lineup_from_rows(&[row], &supply)?;
    let mut lineup = from.lineup;
    // A station is one enclosure. A larger demand comes back split into sections, which the
    // station drawing has no pages for.
    if lineup.groups.is_empty() {
        return Err(LineupError(format!(
            "{total} pumps of {} kW ask about {:.0} A, more than the incoming switch of one \
             cabinet carries (125 A). Use fewer or smaller pumps, or draw the station as two.",
            report.motor_kw, from.demand_a_estimate
        )));
    }
    let (kind, sensing) = match input.control {
        Control::Level => (
            "Pump station",
            format!(
                "Float switches start and stop the pumps and an alternation controller shares the \
                 running hours. Wet well between start and stop level at least {:.2} m3 (estimate).",
                report.wet_well_m3
            ),
        ),
        Control::Pressure {
            cut_in_bar,
            cut_out_bar,
        } => (
            "Booster set",
            format!(
                "Pressure switches start the pumps below {cut_in_bar:.1} bar and stop them at \
                 {cut_out_bar:.1} bar, and an alternation controller shares the running hours. \
                 {}Membrane vessel at least {:.2} m3 in total (estimate).",
                if input.vfd {
                    format!(
                        "In between the drives hold {:.1} bar with the signal of a pressure \
                         transmitter. ",
                        setpoint(cut_in_bar, cut_out_bar)
                    )
                } else {
                    String::new()
                },
                report.vessel_m3
            ),
        ),
        Control::Cooling {
            load_kw,
            start_c,
            stop_c,
            wet_bulb_c,
        } => (
            "Cooling water station",
            format!(
                "Temperature switches start the pumps at {start_c:.0} \u{b0}C and stop them at \
                 {stop_c:.0} \u{b0}C, and an alternation controller shares the running hours. The \
                 water takes {load_kw:.0} kW over a cooling tower at a wet bulb temperature of \
                 {wet_bulb_c:.0} \u{b0}C. Basin at least {:.1} m3 (estimate).",
                report.wet_well_m3
            ),
        ),
    };
    lineup.description = format!(
        "{kind}, {} pumps ({}), {:.1} m3/h per pump at {:.1} m: shaft {:.2} kW (estimate), \
         motor {} kW {}. {sensing} Planning values only, not a verified design.",
        total,
        input.scheme.label(),
        report.flow_per_pump_m3h,
        report.head_m,
        report.shaft_kw,
        report.motor_kw,
        if input.vfd {
            "on a frequency drive"
        } else {
            "direct-on-line"
        },
    );
    let texts = lineup.generate_with(|s| {
        draw(s, &lineup, input)?;
        let (key, sizes) = match input.control {
            Control::Level => (pit::PIT_KEY, pit_spec(input, &report).to_toml()),
            Control::Pressure {
                cut_in_bar,
                cut_out_bar,
            } => (
                booster::BOOSTER_KEY,
                booster_spec(input, &report, (cut_in_bar, cut_out_bar)).to_toml(),
            ),
            Control::Cooling { .. } => (
                cooling::COOLING_KEY,
                cooling_spec(input, &report, input.control)
                    .ok_or_else(|| LineupError("the cooling tower cannot be sized".into()))?
                    .to_toml(),
            ),
        };
        s.properties.push((key.into(), sizes));
        Ok(())
    })?;
    Ok(PumpStation {
        lineup,
        texts,
        report,
    })
}

/// The most one pump takes at the shaft with its planning curve: alone on the pipe, and with a booster
/// at the cut-in pressure.
fn most_shaft_kw(i: &PumpStationInput, q_pump: f64, head: f64, design_kw: f64) -> f64 {
    let static_head_m = match i.control {
        Control::Level => i.system.static_head_m - START_ABOVE_STOP_M,
        Control::Cooling { .. } => i.system.static_head_m,
        Control::Pressure { cut_in_bar, .. } => {
            cut_in_bar * 1e5 / (i.system.fluid.density(i.system.temp_c) * G) - i.suction_level_m
        }
    };
    let easy = System {
        static_head_m: static_head_m.max(0.0),
        ..i.system.clone()
    };
    let curve = PumpCurve::planning(q_pump, head);
    hydraulics::duty_point(&curve, &easy).map_or(design_kw, |(q, _)| {
        design_kw * hydraulics::planning_power_share(q / q_pump).max(1.0)
    })
}

fn size(i: &PumpStationInput) -> Result<PumpStationReport, LineupError> {
    let bad = |m: &str| Err(LineupError(m.to_owned()));
    let s = &i.system;
    let total = i.scheme.total();
    if !(2..=MAX_PUMPS).contains(&total) {
        return bad("a station has 2 to 4 pumps (1+1, 2+1, 3+1 or 2+2)");
    }
    if !(i.flow_m3h.is_finite() && i.flow_m3h > 0.0) {
        return bad("the design flow must be above 0 m3/h");
    }
    if !(s.static_head_m >= 0.0 && s.length_m >= 0.0 && s.diameter_mm > 0.0 && s.minor_k >= 0.0) {
        return bad("static head and pipe values must not be negative, and the diameter above 0");
    }
    if !(0.05..=0.9).contains(&i.efficiency) {
        return bad("the pump efficiency is a share between 0.05 and 0.9");
    }
    if i.starts_per_hour.is_nan() || i.starts_per_hour <= 0.0 {
        return bad("the allowed starts per hour must be above 0");
    }
    let q_pump = i.flow_m3h / i.scheme.duty as f64;
    // All duty pumps discharge into the one pipe. A booster has to reach its cut-out pressure
    // there, less the level that already stands above the pumps.
    let head = match i.control {
        Control::Level | Control::Cooling { .. } => s.head(i.flow_m3h),
        Control::Pressure {
            cut_in_bar,
            cut_out_bar,
        } => {
            if !(cut_in_bar > PRECHARGE_BELOW_CUT_IN_BAR
                && cut_out_bar >= cut_in_bar + 0.5
                && cut_out_bar <= 16.0)
            {
                return bad(
                    "the cut-out pressure must be at least 0.5 bar above the cut-in pressure and \
                     at most 16 bar, and the cut-in pressure above 0.2 bar",
                );
            }
            let pressure_head = cut_out_bar * 1e5 / (s.fluid.density(s.temp_c) * G);
            (pressure_head - i.suction_level_m).max(0.0) + s.loss_m(i.flow_m3h)
        }
    };
    let shaft = hydraulics::shaft_power_kw(q_pump, head, i.efficiency, s.fluid.density(s.temp_c));
    let pick = pick_motor(shaft);
    // Alone on the pipe, or at the cut-in pressure, a pump gives more water and takes more power.
    let most_shaft = most_shaft_kw(i, q_pump, head, shaft);
    let motor_kw = pick
        .motor_kw
        .and_then(|kw| {
            MOTOR_KW
                .iter()
                .copied()
                .find(|m| *m >= kw && *m >= most_shaft)
        })
        .filter(|kw| *kw <= 37.0)
        .ok_or_else(|| {
            // In a pipe that is too small nearly all of the head is friction: more pumps or a
            // lower static head would not help there.
            let shaft = shaft.max(most_shaft);
            let friction = s.loss_m(i.flow_m3h);
            LineupError(if friction > 0.5 * head {
                format!(
                    "a pump would need about {shaft:.1} kW at the shaft, because the pipe is too \
                     small for this flow: {friction:.0} of the {head:.0} m of head are friction, \
                     with water at {:.1} m/s. Use a larger pipe.",
                    s.velocity(i.flow_m3h)
                )
            } else {
                format!(
                    "a pump needs about {shaft:.1} kW at the shaft; the planning model draws \
                     motors up to 37 kW. Use more duty pumps or a lower head."
                )
            })
        })?
        .max(0.37);
    let velocity = s.velocity(i.flow_m3h);
    let wet_well = match i.control {
        Control::Cooling {
            load_kw,
            start_c,
            stop_c,
            wet_bulb_c,
        } => {
            if !(load_kw.is_finite() && load_kw > 0.0) {
                return bad("the heat to remove must be above 0 kW");
            }
            if !(start_c >= stop_c + 1.0 && start_c + HIGH_ABOVE_START_K < 90.0) {
                return bad(
                    "the start temperature must be at least 1 K above the stop temperature and \
                     below 88 \u{b0}C",
                );
            }
            cooling::tower_share(load_kw, i.flow_m3h, (stop_c, start_c), wet_bulb_c)
                .map_err(LineupError)?;
            cooling::basin_m3(
                load_kw / i.scheme.duty as f64,
                start_c - stop_c,
                i.starts_per_hour,
                start_c,
            )
        }
        _ => wet_well_volume_m3(q_pump, i.starts_per_hour).0,
    };
    let vessel = match i.control {
        Control::Level | Control::Cooling { .. } => 0.0,
        Control::Pressure {
            cut_in_bar,
            cut_out_bar,
        } => wet_well / drawdown_share(cut_in_bar, cut_out_bar),
    };
    let npsh = hydraulics::npsh_available(101.325, s.temp_c, i.suction_level_m, i.suction_loss_m);
    let mut notes = vec![
        (
            format!(
                "Head {head:.1} m at {:.1} m3/h: {} {:.1} m plus {:.1} m pipe and fittings",
                i.flow_m3h,
                match i.control {
                    Control::Level => "static",
                    Control::Cooling { .. } => "tower height",
                    Control::Pressure { .. } => "cut-out pressure above the inlet level",
                },
                head - s.loss_m(i.flow_m3h),
                s.loss_m(i.flow_m3h)
            ),
            Basis::Formula,
        ),
        (
            format!(
                "Motor {motor_kw} kW for {shaft:.2} kW at the shaft with {:.0} % margin",
                pick.margin * 100.0
            ),
            Basis::Estimate,
        ),
    ];
    if most_shaft > 1.02 * shaft {
        notes.push((
            format!(
                "One pump alone on the easy pipe takes up to {most_shaft:.2} kW at the shaft; the \
                 motor covers that too"
            ),
            Basis::Estimate,
        ));
    }
    if let Control::Cooling {
        load_kw,
        start_c,
        stop_c,
        wet_bulb_c,
    } = i.control
    {
        let range = cooling::cooling_range_k(load_kw, i.flow_m3h, start_c);
        let middle = 0.5 * (start_c + stop_c);
        notes.push((
            format!(
                "{load_kw:.0} kW in {:.1} m3/h cools the water by {range:.1} K, from {middle:.1} to \
                 {:.1} \u{b0}C; the tower has to bring it {:.0} % of the way to the wet bulb",
                i.flow_m3h,
                middle - range,
                range / (middle - wet_bulb_c) * 100.0
            ),
            Basis::Formula,
        ));
        notes.push((
            format!(
                "Basin at least {wet_well:.1} m3, so that a pump starts no more than {:.0} times an \
                 hour at half the load",
                i.starts_per_hour
            ),
            Basis::Estimate,
        ));
    }
    if vessel > 0.0 {
        notes.push((
            format!(
                "Membrane vessel {vessel:.2} m3 in total for {wet_well:.2} m3 between start and \
                 stop (Boyle's law, precharge {PRECHARGE_BELOW_CUT_IN_BAR} bar below cut-in); \
                 the starts limit behind it is a rule of thumb"
            ),
            Basis::Estimate,
        ));
    }
    if s.fluid == Fluid::SeedOil {
        notes.push((
            "Oil: pipe losses and power use oil properties; the pump curve is not corrected for viscosity, so pick the pump from a maker curve for this oil".into(),
            Basis::Estimate,
        ));
    }
    if velocity > 3.0 {
        notes.push((
            format!("Pipe velocity {velocity:.1} m/s is high (over 3 m/s): use a larger pipe"),
            Basis::Estimate,
        ));
    } else if velocity < 0.7 {
        notes.push((
            format!("Pipe velocity {velocity:.1} m/s is low (under 0.7 m/s): solids may settle"),
            Basis::Estimate,
        ));
    }
    if i.npsh_required_m > 0.0 {
        let (ok, basis) = hydraulics::npsh_ok(npsh, i.npsh_required_m);
        notes.push((
            format!(
                "NPSH available {npsh:.1} m against {:.1} m required: {}",
                i.npsh_required_m,
                if ok {
                    "enough"
                } else {
                    "not enough margin, cavitation risk"
                }
            ),
            basis,
        ));
    }
    if i.vfd && matches!(i.control, Control::Pressure { .. }) {
        // Every drive reads the pressure from its own analog input, all in series in one 2-wire 4-20 mA loop.
        let inputs = i.scheme.duty + i.scheme.standby;
        let ohm = i.drive_input_ohm;
        let used = inputs as f64 * ohm;
        let allowed = (LOOP_SUPPLY_V - TRANSMITTER_MIN_V) / (LOOP_MAX_MA / 1000.0);
        notes.push((
            if used <= allowed {
                format!(
                    "Pressure loop: {inputs} drive inputs of {ohm:.0} ohm in series use {used:.0} of the \
                     {allowed:.0} ohm the loop allows ({LOOP_SUPPLY_V:.0} V, transmitter minimum {TRANSMITTER_MIN_V:.0} V, \
                     {LOOP_MAX_MA:.0} mA); the wires come on top. Take the input resistance from the drive's data sheet"
                )
            } else {
                format!(
                    "Warning: pressure loop: {inputs} drive inputs of {ohm:.0} ohm in series need {used:.0} ohm, but the \
                     loop allows {allowed:.0} ohm ({LOOP_SUPPLY_V:.0} V, transmitter minimum {TRANSMITTER_MIN_V:.0} V, \
                     {LOOP_MAX_MA:.0} mA): the transmitter would not get its voltage. Use a signal splitter or fewer drives \
                     on one transmitter"
                )
            },
            Basis::Estimate,
        ));
    }
    Ok(PumpStationReport {
        flow_per_pump_m3h: q_pump,
        head_m: head,
        shaft_kw: shaft,
        motor_kw,
        velocity_ms: velocity,
        wet_well_m3: wet_well,
        vessel_m3: vessel,
        npsh_available_m: npsh,
        notes,
    })
}

fn draw(s: &mut Draft, lineup: &Lineup, input: &PumpStationInput) -> Result<(), LineupError> {
    let PumpStationInput {
        scheme,
        control,
        monitoring,
        ..
    } = *input;
    let total = scheme.total();
    s.mains_v = Some(400.0);
    s.article(
        "CTRL-RELAY-4NO-24VDC",
        "Control relay 24 V DC coil, up to 4 make contacts",
        (36.0, 85.0, 75.0),
        3.0,
        &[("max_ambient_c", 60.0)],
    );
    s.article(
        "PUMP-CTRL-24VDC",
        "Pump alternation controller, 24 V DC, programmable",
        (72.0, 90.0, 75.0),
        4.0,
        &[("max_ambient_c", 55.0)],
    );
    s.article(
        "SEL-22MM-AUTO",
        "Selector switch 22 mm, 2 position, 1 make and 1 break contact",
        (40.0, 60.0, 60.0),
        0.0,
        &[("max_ambient_c", 60.0)],
    );
    s.article(
        "SEL-22MM-HAND",
        "Selector switch 22 mm, 2 position, 1 make contact",
        (40.0, 60.0, 60.0),
        0.0,
        &[("max_ambient_c", 60.0)],
    );
    if !matches!(control, Control::Pressure { .. }) {
        s.article(
            "FLOAT-NO-10M",
            "Float switch, make contact (closed when the water is above it), 10 m cable",
            (100.0, 100.0, 140.0),
            0.0,
            &[],
        );
    }
    if matches!(control, Control::Cooling { .. }) {
        s.article(
            "TEMP-SWITCH-POCKET",
            "Temperature switch for a pocket in the water, adjustable set point, one make contact",
            (80.0, 120.0, 80.0),
            0.0,
            &[],
        );
    }
    if matches!(control, Control::Pressure { .. }) {
        s.article(
            "PRESSURE-SWITCH-G",
            "Pressure switch, adjustable set point, one contact",
            (80.0, 120.0, 80.0),
            0.0,
            &[],
        );
    }
    s.article(
        "CABLE-2X0.75",
        &format!("{} cable 2x0.75 mm\u{b2}", sensor_word(control)),
        (0.0, 0.0, 0.0),
        0.0,
        &[],
    );

    let mut feeders = Vec::new();
    for g in &lineup.groups {
        for i in 0..g.count {
            feeders.push(Feeder {
                plan: None,
                name: format!("{} {}", g.name, i + 1),
                kind: g.kind.clone(),
                length_m: g.cable_length_m,
            });
        }
    }
    let x1 = s.strip(1);
    for (ci, chunk) in feeders.chunks(3).enumerate() {
        let first = ci * 3;
        let page = s.page(&format!(
            "Power: pumps {} to {}",
            first + 1,
            first + chunk.len()
        ));
        for (j, f) in chunk.iter().enumerate() {
            power_feeder(
                s,
                &page,
                40.0 + 110.0 * j as f64,
                first + j + 11,
                &x1,
                f,
                None,
            )?;
        }
    }

    // The feeder drawing lists stop, start and running lamp of its own manual control; a station
    // has hand and automatic selectors instead.
    let manual: Vec<String> = (0..total)
        .flat_map(|i| {
            let n = i + 11;
            [format!("S{n}1"), format!("S{n}2"), format!("H{n}")].map(|t| s.tag(&t))
        })
        .collect();
    s.devices.retain(|d| !manual.contains(&d.tag));

    let mut pins = Pins::default();
    // Drives hold a pressure below the cut-out, so a lag latch that lets go only at the cut-out would
    // stay on for good after the first dip; with drives the lag call follows the pressure itself.
    let lag_latches = !(input.vfd && matches!(control, Control::Pressure { .. }));
    level_page(
        s,
        lineup.groups[0].cable_length_m,
        control,
        lag_latches,
        &mut pins,
    );
    if input.vfd && matches!(control, Control::Pressure { .. }) {
        // Each drive reads the pressure itself, so the set goes on when one of them is off.
        // The transmitter's range covers the cut-out pressure with room to spare.
        let range_bar = match control {
            Control::Pressure { cut_out_bar, .. } if cut_out_bar > 10.0 => 16,
            _ => 10,
        };
        field::loop_page(
            s,
            total,
            &field::Loop {
                page: "Speed control: pressure transmitter",
                article: "PRESSURE-TX-2WIRE",
                article_text: format!(
                    "Pressure transmitter, 2-wire, 4-20 mA, 0 to {range_bar} bar"
                ),
                device: "Pressure transmitter: the pressure the drives hold",
                cable: "Pressure transmitter cable",
                cable_m: lineup.groups[0].cable_length_m,
            },
        );
    }
    controller_page(s, total, monitoring, &mut pins);
    if monitoring {
        protection_pages(s, total, lineup.groups[0].cable_length_m, &mut pins);
    }
    let stops: Vec<String> = (0..total.div_ceil(3)).map(|ci| zone_tag(ci + 1)).collect();
    let motors: Vec<usize> = (0..total).map(|i| i + 11).collect();
    estop_page(
        s,
        &stops,
        &motors,
        Some("K90"),
        "CTRL-RELAY-4NO-24VDC",
        &mut pins,
    );
    for (ci, chunk) in (0..total).collect::<Vec<_>>().chunks(3).enumerate() {
        let page = s.page(&format!(
            "Control: pumps {} to {}",
            ci * 3 + 1,
            ci * 3 + chunk.len()
        ));
        let zone = zone_tag(ci + 1);
        s.device(
            s.tag(&zone),
            format!("Emergency stop bay {}", ci + 1),
            Part::Article("ESTOP-22MM-2NC".into()),
        );
        for (j, &i) in chunk.iter().enumerate() {
            let guard = temperature_relay(i);
            motor_column(
                s,
                &page,
                &MotorControl {
                    n: i + 11,
                    j,
                    release: None,
                    call: Some(&format!("K{}", 94 + i)),
                    guard: monitoring.then_some(guard.as_str()),
                },
                &mut pins,
            );
        }
    }

    for (tag, what) in [
        ("K90", "Dry-run protection relay"),
        ("K91", "Lead pump call"),
        (
            "K92",
            match control {
                Control::Level => "Lag pump and high level",
                Control::Pressure { .. } => "Lag pump and low pressure",
                Control::Cooling { .. } => "Lag pump and high temperature",
            },
        ),
    ] {
        s.device(
            s.tag(tag),
            what.into(),
            Part::Article("CTRL-RELAY-4NO-24VDC".into()),
        );
    }
    for i in 0..total {
        let n = i + 11;
        s.device(
            s.tag(&format!("K{}", 94 + i)),
            format!("Pump {} call", i + 1),
            Part::Article("CTRL-RELAY-4NO-24VDC".into()),
        );
        for (tag, what, article) in [
            (format!("S{n}1"), "hand", "SEL-22MM-HAND"),
            (format!("S{n}2"), "auto", "SEL-22MM-AUTO"),
        ] {
            s.device(
                s.tag(&tag),
                format!("Pump {} {what}", i + 1),
                Part::Article(article.into()),
            );
        }
        s.device(
            s.tag(&format!("H{n}")),
            format!("Pump {} running", i + 1),
            Part::Catalog(("Generic", "GEN-LAMP-22-G")),
        );
    }
    s.device(
        s.tag("H90"),
        match control {
            Control::Level => "High level alarm".into(),
            Control::Pressure { .. } => "Low pressure alarm".into(),
            Control::Cooling { .. } => "High temperature alarm".into(),
        },
        Part::Catalog(("Generic", "GEN-LAMP-22-R")),
    );
    // Lamps, selectors and the emergency stop are mounted on the door; the planner keeps pilot
    // devices on the plate unless they say so.
    for d in &mut s.devices {
        let code = d.tag.rsplit('-').next().unwrap_or("");
        if code.starts_with('H') || code.starts_with('S') {
            d.text_props.push(("mounting_site", "door"));
        }
        if code.starts_with('M') {
            d.text_props.push((pit::PUMP_KEY, control.place()));
        }
    }
    s.device_with(
        s.tag("A1"),
        format!("Pump alternation controller ({})", scheme.label()),
        Part::Article("PUMP-CTRL-24VDC".into()),
        &[("sim.cog", "pump-alternation.cog.toml")],
    );
    s.properties
        .push(("cog:pump-alternation.cog.toml".into(), cog_toml(total)));
    s.properties.push((
        "cog:pump-alternation.cog.toml:st".into(),
        cog_st(total, scheme.duty),
    ));
    Ok(())
}

/// What the field switches of a station share.
#[derive(Clone, Copy)]
struct Sensors {
    cable_m: f64,
    control: Control,
}

/// A float or pressure switch in the field between two terminals of the sensor strip, drawn at
/// column `x` from `top`: `n` is 1 (dry run or inlet), 2 (start), 3 (stop) or 4 (high or lag). Returns the two cabinet-side terminal pins (in, out).
fn sensor_loop(
    s: &mut Draft,
    page: &str,
    strip: &str,
    n: usize,
    x: f64,
    top: f64,
    run: Sensors,
) -> (String, String) {
    let Sensors { cable_m, control } = run;
    let plant = s.plant.clone();
    let a = s.term(page, strip, &format!("{n}A"), (x, top), false);
    let b = s.term(page, strip, &format!("{n}B"), (x, top + 56.0), false);
    let tag = format!("{plant}+FLD-B{n}");
    let (symbol, first, second) = match control {
        Control::Level => ("iec/sensors/float_no", "13", "14"),
        Control::Cooling { .. } if n == 1 => ("iec/sensors/float_no", "13", "14"),
        Control::Cooling { .. } => ("iec/sensors/temperature_no", "13", "14"),
        // The dry-run switch closes on inlet pressure; the others open when their pressure is
        // reached, so they call for a pump below it.
        Control::Pressure { .. } if n == 1 => ("iec/sensors/pressure_no", "13", "14"),
        Control::Pressure { .. } => ("iec/sensors/pressure_nc", "21", "22"),
    };
    let f = s.sym(page, symbol, (x, top + 24.0), tag.clone());
    let cable = format!("{plant}-W{}", 80 + n);
    s.wire(
        page,
        &format!("{a}:2"),
        &format!("{f}:{first}"),
        0.75,
        &[],
        Some(&cable),
    );
    s.wire(
        page,
        &format!("{f}:{second}"),
        &format!("{b}:1"),
        0.75,
        &[],
        Some(&cable),
    );
    s.cables.push(super::CableRow {
        tag: cable.clone(),
        cores: vec!["BN", "BU"],
        mm2: 0.75,
        length_m: cable_m,
        description: format!("{} {n} cable", sensor_word(control)),
        shields: Vec::new(),
    });
    s.cable_parts
        .push((cable, Part::Article("CABLE-2X0.75".into())));
    let (what, article) = match control {
        Control::Level => (
            match n {
                1 => "Low level: dry-run float",
                2 => "Start level float",
                3 => "Stop level float",
                _ => "High level float",
            }
            .to_owned(),
            "FLOAT-NO-10M",
        ),
        Control::Pressure {
            cut_in_bar,
            cut_out_bar,
        } => (
            match n {
                1 => "Inlet pressure: dry-run switch".to_owned(),
                2 => format!("Cut-in pressure switch, set {cut_in_bar:.1} bar"),
                3 => format!("Cut-out pressure switch, set {cut_out_bar:.1} bar"),
                _ => format!(
                    "Lag pump pressure switch, set {:.1} bar",
                    cut_in_bar - PRECHARGE_BELOW_CUT_IN_BAR
                ),
            },
            "PRESSURE-SWITCH-G",
        ),
        Control::Cooling {
            start_c, stop_c, ..
        } => {
            let set = |what: &str, c: f64| {
                (
                    format!("{what} temperature switch, set {c:.0} \u{b0}C"),
                    "TEMP-SWITCH-POCKET",
                )
            };
            match n {
                1 => ("Low basin level: dry-run float".to_owned(), "FLOAT-NO-10M"),
                2 => set("Start", start_c),
                3 => set("Stop", stop_c),
                _ => set("High", start_c + HIGH_ABOVE_START_K),
            }
        }
    };
    let float = match n {
        1 => pit::Float::Dry,
        2 => pit::Float::Start,
        3 => pit::Float::Stop,
        _ => pit::Float::High,
    };
    let watch = match n {
        1 => booster::Watch::Inlet,
        2 => booster::Watch::CutIn,
        3 => booster::Watch::CutOut,
        _ => booster::Watch::Lag,
    };
    let warmth = match n {
        1 => cooling::Watch::Basin,
        2 => cooling::Watch::Start,
        3 => cooling::Watch::Stop,
        _ => cooling::Watch::High,
    };
    let props: &[(&str, &str)] = match control {
        Control::Level => &[(pit::FLOAT_KEY, float.key())],
        Control::Cooling { .. } => &[(cooling::WATCH_KEY, warmth.key())],
        Control::Pressure { .. } => &[(booster::WATCH_KEY, watch.key())],
    };
    s.device_with(tag, what, Part::Article(article.into()), props);
    (format!("{a}:1"), format!("{b}:2"))
}

fn sensor_word(control: Control) -> &'static str {
    match control {
        Control::Level => "Float switch",
        Control::Pressure { .. } => "Pressure switch",
        Control::Cooling { .. } => "Temperature switch",
    }
}

/// Level sensing: the dry-run float holds K90; the stop float feeds the lead latch K91 (set by the
/// start float) and the lag latch K92 (set by the high float); K92 lights the high level alarm.
fn level_page(s: &mut Draft, cable_m: f64, control: Control, lag_latches: bool, pins: &mut Pins) {
    let page = s.page(match control {
        Control::Level => "Level sensing: float switches",
        Control::Pressure { .. } => "Pressure sensing: pressure switches",
        Control::Cooling { .. } => "Temperature sensing: temperature switches",
    });
    let page = page.as_str();
    let strip = s.strip(2);
    let run = Sensors { cable_m, control };
    let w =
        |s: &mut Draft, a: &str, b: &str, via: &[(f64, f64)]| s.wire(page, a, b, 0.75, via, None);

    // Dry run.
    let f = s.feed(page, "+24V", (40.0, 24.0), false);
    let (i1, o1) = sensor_loop(s, page, &strip, 1, 40.0, 40.0, run);
    w(s, &format!("{f}:1"), &i1, &[]);
    let c90 = s.sym(page, "iec/coils/relay", (40.0, 128.0), s.tag("K90"));
    w(s, &o1, &format!("{c90}:A1"), &[]);
    let z = s.feed_dir(page, "0V", (40.0, 152.0), false, true);
    w(s, &format!("{c90}:A2"), &format!("{z}:1"), &[]);

    // Stop level float, then the two latches.
    let f = s.feed(page, "+24V", (128.0, 24.0), false);
    let (i3, o3) = sensor_loop(s, page, &strip, 3, 128.0, 40.0, run);
    w(s, &format!("{f}:1"), &i3, &[]);
    let j1 = s.junction(page, (128.0, 112.0));
    w(s, &o3, &j1, &[]);
    let mut head = j1.clone();
    let mut head_tee: Option<String> = None;
    for (n, relay, x) in [(2usize, "K91", 128.0), (4, "K92", 224.0)] {
        if x > 128.0 {
            let j3 = s.junction(page, (x, 112.0));
            w(s, head_tee.as_deref().unwrap_or(&head), &j3, &[]);
            head = j3;
        }
        let (i, o) = sensor_loop(s, page, &strip, n, x, 128.0, run);
        w(s, &head, &i, &[]);
        let j2 = s.junction(page, (x, 208.0));
        w(s, &o, &j2, &[]);
        if relay != "K92" || lag_latches {
            let (p13, p14) = pins.no(relay);
            let hold = s.sym(page, "iec/contacts/no", (x + 32.0, 152.0), s.tag(relay));
            let tee = s.junction(page, (x + 32.0, 112.0));
            w(s, &head, &tee, &[]);
            w(s, &tee, &format!("{hold}:{p13}"), &[]);
            head_tee = Some(tee);
            w(s, &format!("{hold}:{p14}"), &j2, &[(x + 32.0, 208.0)]);
        }
        let coil = s.sym(page, "iec/coils/relay", (x, 224.0), s.tag(relay));
        w(s, &j2, &format!("{coil}:A1"), &[]);
        let z = s.feed_dir(page, "0V", (x, 248.0), false, true);
        w(s, &format!("{coil}:A2"), &format!("{z}:1"), &[]);
    }

    // High level alarm lamp.
    let f = s.feed(page, "+24V", (312.0, 24.0), false);
    let (p13, p14) = pins.no("K92");
    let k = s.sym(page, "iec/contacts/no", (312.0, 48.0), s.tag("K92"));
    let h = s.sym(page, "iec/signalling/lamp_red", (312.0, 80.0), s.tag("H90"));
    let z = s.feed_dir(page, "0V", (312.0, 112.0), false, true);
    w(s, &format!("{f}:1"), &format!("{k}:{p13}"), &[]);
    w(s, &format!("{k}:{p14}"), &format!("{h}:X1"), &[]);
    w(s, &format!("{h}:X2"), &format!("{z}:1"), &[]);
}

/// The relay that is held as long as the winding of pump `i` is cool.
fn temperature_relay(i: usize) -> String {
    format!("K{}", 21 + i)
}

/// The sensors inside the pumps. The thermostat holds a relay that stops its pump, lights a red lamp
/// and tells the controller that the pump is not available; the leak sensor holds one that only
/// lights a yellow lamp: the pump may go on until its seal is replaced. A broken wire reports too.
fn protection_pages(s: &mut Draft, total: usize, cable_m: f64, pins: &mut Pins) {
    const HOT: [&str; MAX_PUMPS] = ["hot:1", "hot:2", "hot:3", "hot:4"];
    const LEAK: [&str; MAX_PUMPS] = ["leak:1", "leak:2", "leak:3", "leak:4"];
    s.article(
        "RELAY-4CO-24VDC",
        "Control relay 4 changeover, 24 V DC coil",
        (27.0, 78.0, 70.0),
        1.0,
        &[("max_ambient_c", 60.0)],
    );
    for (id, text) in [
        (
            "THERM-NC",
            "Thermostat in the motor winding, opens when hot, part of the pump",
        ),
        (
            "LEAK-NC",
            "Leak sensor in the seal chamber, opens on water, part of the pump",
        ),
    ] {
        s.article(id, text, (40.0, 40.0, 40.0), 0.0, &[]);
    }
    for (ci, chunk) in (0..total).collect::<Vec<_>>().chunks(3).enumerate() {
        let page = s.page(&format!(
            "Pump monitoring: pumps {} to {}",
            ci * 3 + 1,
            ci * 3 + chunk.len()
        ));
        let page = page.as_str();
        let strip = s.strip(2);
        let side = FieldSide {
            strip: &strip,
            cable_m,
        };
        for (j, &i) in chunk.iter().enumerate() {
            let x0 = 40.0 + 124.0 * j as f64;
            let pump = i + 1;
            let hot = temperature_relay(i);
            let leak = format!("K{}", 31 + i);
            for (x, n, symbol, what, article, relay, watch) in [
                (
                    x0,
                    5 + 2 * i,
                    "iec/sensors/temperature_nc",
                    format!("Pump {pump} winding thermostat"),
                    "THERM-NC",
                    &hot,
                    HOT[i],
                ),
                (
                    x0 + 40.0,
                    6 + 2 * i,
                    "iec/sensors/float_nc",
                    format!("Pump {pump} seal leak sensor"),
                    "LEAK-NC",
                    &leak,
                    LEAK[i],
                ),
            ] {
                let rung = Rung::start(s, page, x).field(
                    s,
                    side,
                    FieldContact {
                        n,
                        symbol,
                        pins: ("21", "22"),
                        what,
                        article,
                    },
                );
                if let Some(d) = s.devices.last_mut() {
                    d.text_props.push((pit::PUMP_WATCH_KEY, watch));
                }
                rung.relay(s, relay);
            }
            for (x, relay, symbol, lamp) in [
                (
                    x0 + 72.0,
                    &hot,
                    "iec/signalling/lamp_red",
                    format!("H{}", 21 + i),
                ),
                (
                    x0 + 96.0,
                    &leak,
                    "iec/signalling/lamp_amber",
                    format!("H{}", 31 + i),
                ),
            ] {
                Rung::start(s, page, x)
                    .nc(s, pins, relay)
                    .load(s, symbol, &lamp, ("X1", "X2"));
            }
            relay_device(s, &hot, &format!("Pump {pump} winding is cool"));
            relay_device(s, &leak, &format!("Pump {pump} seal is dry"));
            lamp_device(
                s,
                &format!("H{}", 21 + i),
                &format!("Pump {pump} motor hot"),
            );
            warning_lamp_device(
                s,
                &format!("H{}", 31 + i),
                &format!("Pump {pump} seal leaks"),
            );
        }
    }
}

/// The alternation controller: supply, lead and lag calls and each pump's "not available" signal come in,
/// one call relay per pump goes out.
fn controller_page(s: &mut Draft, total: usize, monitoring: bool, pins: &mut Pins) {
    let page = s.page("Pump alternation controller");
    let page = page.as_str();
    const BOX_X: f64 = 296.0;
    // Pin spacing of the controller symbol.
    const STEP: f64 = 12.0;
    const TOP: f64 = 136.0;
    let ctrl = s.sym(
        page,
        "iec/controllers/pump_alternation",
        (BOX_X, TOP),
        s.tag("A1"),
    );
    let w =
        |s: &mut Draft, a: &str, b: &str, via: &[(f64, f64)]| s.wire(page, a, b, 0.75, via, None);
    // Inputs along the top: supply, lead call, lag call, one "not available" input per pump.
    for (m, (contact, pin)) in [(None, "A1"), (Some("K91"), "LD"), (Some("K92"), "LG")]
        .into_iter()
        .enumerate()
    {
        let x = 32.0 + 24.0 * m as f64;
        let y = 80.0 + 6.0 * m as f64;
        let px = BOX_X + STEP * m as f64;
        let f = s.feed(page, "+24V", (x, 24.0), false);
        let from = match contact {
            Some(tag) => {
                let (p13, p14) = pins.no(tag);
                let c = s.sym(page, "iec/contacts/no", (x, 40.0), s.tag(tag));
                w(s, &format!("{f}:1"), &format!("{c}:{p13}"), &[]);
                format!("{c}:{p14}")
            }
            None => format!("{f}:1"),
        };
        w(s, &from, &format!("{ctrl}:{pin}"), &[(x, y), (px, y)]);
    }
    // A pump is not available when its breaker has tripped (97-98, the trip signal: a 13-14
    // contact would be closed while the pump may run) or its selector is not on automatic (the
    // selector's break contact 11-12). The two are in parallel, with the break contact of the
    // temperature relay beside them when the pumps have one.
    for i in 0..total {
        let m = i + 3;
        let x = 120.0 + if monitoring { 72.0 } else { 48.0 } * i as f64;
        let y = 80.0 + 6.0 * m as f64;
        let px = BOX_X + STEP * m as f64;
        let f = s.feed(page, "+24V", (x, 24.0), false);
        let top = s.junction(page, (x, 36.0));
        let trip = s.sym(
            page,
            "iec/contacts/thermal_no",
            (x, 40.0),
            s.tag(&format!("Q{}", i + 11)),
        );
        let (o1, o2) = pins.nc(&format!("S{}2", i + 11));
        let off = s.sym(
            page,
            "iec/contacts/nc",
            (x + 24.0, 40.0),
            s.tag(&format!("S{}2", i + 11)),
        );
        let bottom = s.junction(page, (x, 64.0));
        w(s, &format!("{f}:1"), &top, &[]);
        w(s, &top, &format!("{trip}:97"), &[]);
        let beside = x + 24.0;
        if monitoring {
            w(s, &format!("{trip}:98"), &bottom, &[]);
            // The contact of the temperature relay hangs on the same two lines, one step further.
            let relay = temperature_relay(i);
            let (h1, h2) = pins.nc(&relay);
            let far = beside + 24.0;
            let hot = s.sym(page, "iec/contacts/nc", (far, 40.0), s.tag(&relay));
            for (from, tee_y, off_pin, hot_pin) in
                [(&top, 36.0, &o1, &h1), (&bottom, 64.0, &o2, &h2)]
            {
                let tee = s.junction(page, (beside, tee_y));
                w(s, from, &tee, &[]);
                w(s, &tee, &format!("{off}:{off_pin}"), &[]);
                w(s, &tee, &format!("{hot}:{hot_pin}"), &[(far, tee_y)]);
            }
        } else {
            w(s, &top, &format!("{off}:{o1}"), &[(beside, 36.0)]);
            w(s, &format!("{trip}:98"), &bottom, &[]);
            w(s, &format!("{off}:{o2}"), &bottom, &[(beside, 64.0)]);
        }
        w(
            s,
            &bottom,
            &format!("{ctrl}:T{}", i + 1),
            &[(x, y), (px, y)],
        );
    }
    // With a fourth relay the row reaches further left, past the usual place of this 0 V.
    let zero_x = if total > 3 { 96.0 } else { BOX_X - 72.0 };
    let n0 = s.feed_dir(page, "0V", (zero_x, 216.0), false, true);
    w(
        s,
        &format!("{ctrl}:A2"),
        &format!("{n0}:1"),
        &[(BOX_X, 188.0), (zero_x, 188.0)],
    );
    // A fourth relay stands beside the title block, so the row of relays sits higher then.
    let coil_y = if total > 3 { 216.0 } else { 232.0 };
    for i in 0..total {
        let cx = 176.0 + 32.0 * i as f64;
        let px = BOX_X + STEP * (i + 1) as f64;
        let y = 196.0 + 6.0 * i as f64;
        let coil = s.sym(
            page,
            "iec/coils/relay",
            (cx, coil_y),
            s.tag(&format!("K{}", 94 + i)),
        );
        w(
            s,
            &format!("{ctrl}:Q{}", i + 1),
            &format!("{coil}:A1"),
            &[(px, y), (cx, y)],
        );
        let z = s.feed_dir(page, "0V", (cx, coil_y + 24.0), false, true);
        w(s, &format!("{coil}:A2"), &format!("{z}:1"), &[]);
    }
}

/// The controller's terminals: which input senses what and which relay each output drives.
fn cog_toml(total: usize) -> String {
    let mut t = String::from(
        "# Pump alternation controller: lead and lag calls and, per pump, \"not available\" (tripped\n\
         # or not on automatic) in, one call relay per pump out. Simulation aid.\n[behavior]\nkind = \"plc_program\"\n\
         program = \"pump-alternation.st\"\n\n[behavior.inputs]\n",
    );
    let mut pins = vec!["A1".to_owned(), "LD".to_owned(), "LG".to_owned()];
    pins.extend((1..=total).map(|i| format!("T{i}")));
    for (k, pin) in pins.iter().enumerate() {
        t.push_str(&format!(
            "\"%IX0.{k}\" = {{ sense = \"powered\", terminals = [\"{pin}\", \"A2\"] }}\n"
        ));
    }
    t.push_str("\n[behavior.outputs]\n");
    for i in 0..total {
        t.push_str(&format!(
            "\"%QX0.{i}\" = {{ action = \"switch_contacts\", pairs = [[\"A1\", \"Q{}\"]], rest = \"open\" }}\n",
            i + 1
        ));
    }
    t
}

/// The controller's program: every new lead call moves the lead on by one pump; the lag call asks
/// for all duty pumps; a tripped pump is skipped, so the standby takes over.
fn cog_st(total: usize, duty: usize) -> String {
    let mut p = String::from(
        "(* Pump alternation with standby takeover: trip_n means pump n is not available (tripped or\n   not on automatic). Generated for this station; simulation aid. *)\n\
         PROGRAM PumpAlternation\nVAR\n    supply_ok AT %IX0.0 : BOOL;\n    lead_call AT %IX0.1 : BOOL;\n    \
         lag_call AT %IX0.2 : BOOL;\n",
    );
    for i in 0..total {
        p.push_str(&format!("    trip_{} AT %IX0.{} : BOOL;\n", i + 1, i + 3));
        p.push_str(&format!("    call_{} AT %QX0.{i} : BOOL;\n", i + 1));
    }
    p.push_str("    lead_was : BOOL := FALSE;\n    turn : INT := 0;\n    need : INT;\n    used : INT;\nEND_VAR\n\n");
    // A new start moves the lead on; the turn does not move on the first start.
    p.push_str(&format!(
        "IF lead_call AND NOT lead_was THEN\n    turn := turn + 1;\n    IF turn > {total} THEN\n        turn := 1;\n    END_IF;\nEND_IF;\nlead_was := lead_call;\n\n"
    ));
    p.push_str(&format!(
        "need := 0;\nIF supply_ok AND lead_call THEN\n    need := 1;\nEND_IF;\nIF supply_ok AND lag_call THEN\n    need := {duty};\nEND_IF;\nused := 0;\n"
    ));
    for i in 0..total {
        p.push_str(&format!("call_{} := FALSE;\n", i + 1));
    }
    for t in 1..=total {
        p.push_str(&format!(
            "IF turn {} THEN\n",
            if t == 1 {
                "<= 1".to_owned()
            } else {
                format!("= {t}")
            }
        ));
        for k in 0..total {
            let i = (t - 1 + k) % total + 1;
            p.push_str(&format!(
                "    IF used < need AND NOT trip_{i} THEN\n        call_{i} := TRUE;\n        used := used + 1;\n    END_IF;\n"
            ));
        }
        p.push_str("END_IF;\n");
    }
    p.push_str("END_PROGRAM\n");
    p
}
