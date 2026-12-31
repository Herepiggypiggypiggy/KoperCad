//! The dosing station generator (process and pumping kit): one metering pump or a pair that stands in
//! for each other, a solution tank in a bund, a flow switch and an analyser behind a contact tank,
//! drawn on relays, with a sized cabinet.
//!
//! On drives the pumps follow a flow meter: its 4-20 mA signal runs through their analog inputs. The
//! sizing comes from [`crate::pumping::dosing`]. Illustrative: not a verified design; which chemical,
//! dose and contact time a water needs is not covered.

use super::field::{
    self, FieldContact, FieldSide, MotorControl, Pins, Rung, estop_page, motor_column, relay_device,
};
use super::{
    Draft, Feeder, FeederRow, Lineup, LineupError, Part, SpecTexts, SupplyInput, lineup_from_rows,
    power_feeder, zone_tag,
};
use crate::pumping::Basis;
use crate::pumping::dosing::{self as calc, DOSING_KEY, DosingSpec, WATCH_KEY, Watch};
use crate::pumping::pit::PUMP_KEY;

/// The smallest motor of the planning model; metering pumps need less.
const PUMP_KW: f64 = 0.37;
/// A pump is chosen a quarter larger than the design needs, so its signal has room (planning).
const PUMP_MARGIN: f64 = 1.25;

/// What the configurator asks.
#[derive(Debug, Clone, PartialEq)]
pub struct DosingStationInput {
    pub name: String,
    /// The plant tag with its equals sign (`=DS`).
    pub plant: String,
    pub flow_m3h: f64,
    /// Chemical per litre of water, mg/l, and per litre of solution, g/l.
    pub dose_mg_l: f64,
    pub solution_g_l: f64,
    /// A second pump takes over when the first trips.
    pub standby: bool,
    /// The pumps run on drives that follow a flow meter.
    pub proportional: bool,
    /// Days a full tank lasts at the design flow.
    pub tank_days: f64,
    /// Time the water stays in the contact tank at the design flow, minutes.
    pub contact_min: f64,
    /// Mixed cells that stand for the contact tank: 1 without baffles, 4 with some, 10 with many.
    pub cells: usize,
    /// What the water uses up at once, mg/l, and the share that decays in an hour.
    pub demand_mg_l: f64,
    pub decay_per_h: f64,
    pub min_residual_mg_l: f64,
    pub cable_m: f64,
    pub short_circuit_ka: f64,
}

impl Default for DosingStationInput {
    fn default() -> Self {
        DosingStationInput {
            name: "Dosing station (configured)".into(),
            plant: "=DS".into(),
            flow_m3h: 40.0,
            dose_mg_l: 2.0,
            solution_g_l: 25.0,
            standby: true,
            proportional: true,
            tank_days: 7.0,
            contact_min: 30.0,
            cells: 4,
            demand_mg_l: 0.6,
            decay_per_h: 0.4,
            min_residual_mg_l: 0.5,
            cable_m: 15.0,
            short_circuit_ka: 10.0,
        }
    }
}

/// What was computed, for the screen and for the project's properties.
#[derive(Debug, Clone, PartialEq)]
pub struct DosingStationReport {
    pub spec: DosingSpec,
    /// Chemical left at the outlet at the design flow, mg/l.
    pub residual_mg_l: f64,
    /// Plain sentences, each with its label.
    pub notes: Vec<(String, Basis)>,
}

impl DosingStationReport {
    /// `(key, value)` text pairs the project keeps as `dosing.config.<key>`.
    pub fn to_pairs(&self) -> Vec<(String, String)> {
        [
            ("delivery_lph", self.spec.design_lph()),
            ("pump_lph", self.spec.pump_lph),
            ("tank_l", self.spec.tank_l),
            ("contact_m3", self.spec.contact_m3),
            ("residual_mg_l", self.residual_mg_l),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), format!("{v:.3}")))
        .collect()
    }
}

/// The generated station.
#[derive(Debug, Clone, PartialEq)]
pub struct DosingStation {
    pub lineup: Lineup,
    pub texts: SpecTexts,
    pub report: DosingStationReport,
}

/// Sizes and draws the station.
pub fn dosing_station(input: &DosingStationInput) -> Result<DosingStation, LineupError> {
    let report = size(input)?;
    let count = 1 + usize::from(input.standby);
    let motors = [FeederRow {
        name: "Dosing pump".into(),
        count,
        power_kw: PUMP_KW,
        starter: if input.proportional { "drive" } else { "dol" }.into(),
        control: "local".into(),
        length_m: input.cable_m,
        heater: false,
        spare: false,
        section: String::new(),
    }];
    let supply = SupplyInput {
        id: "dosing-station-configured".into(),
        name: input.name.clone(),
        plant: input.plant.clone(),
        short_circuit_ka: input.short_circuit_ka,
        // The pumps stand in for each other: one runs.
        diversity: 1.0 / count as f64,
    };
    let mut lineup = lineup_from_rows(&motors, &supply)?.lineup;
    lineup.description = format!(
        "Dosing station for {:.1} m3/h: {} mg/l out of a {} g/l solution, {:.2} l/h, {} {}. A contact \
         tank of {:.1} m3. Planning values only, not a verified design.",
        input.flow_m3h,
        input.dose_mg_l,
        input.solution_g_l,
        report.spec.design_lph(),
        if input.standby {
            "two pumps that stand in for each other,"
        } else {
            "one pump,"
        },
        if input.proportional {
            "in proportion to the flow"
        } else {
            "at a fixed rate"
        },
        report.spec.contact_m3,
    );
    let texts = lineup.generate_with(|s| {
        draw(s, &lineup, input)?;
        s.properties
            .push((DOSING_KEY.into(), report.spec.to_toml()));
        Ok(())
    })?;
    Ok(DosingStation {
        lineup,
        texts,
        report,
    })
}

fn size(i: &DosingStationInput) -> Result<DosingStationReport, LineupError> {
    let above = |v: f64| v.is_finite() && v > 0.0;
    if ![
        i.flow_m3h,
        i.dose_mg_l,
        i.solution_g_l,
        i.tank_days,
        i.contact_min,
    ]
    .into_iter()
    .all(above)
    {
        return Err(LineupError(
            "flow, dose, solution strength, tank time and contact time must be above 0".into(),
        ));
    }
    if i.demand_mg_l >= i.dose_mg_l {
        return Err(LineupError(format!(
            "the water uses up {} mg/l at once, so nothing is left of a dose of {} mg/l",
            i.demand_mg_l, i.dose_mg_l
        )));
    }
    // Four decimals: the property is text a person can read.
    let round = |v: f64| (v * 1e4).round() / 1e4;
    let lph = calc::delivery_lph(i.flow_m3h, i.dose_mg_l, i.solution_g_l);
    let spec = DosingSpec {
        design_flow_m3h: i.flow_m3h,
        dose_mg_l: i.dose_mg_l,
        solution_g_l: i.solution_g_l,
        pump_lph: round(lph * PUMP_MARGIN).max(1e-4),
        proportional: i.proportional,
        tank_l: (lph * 24.0 * i.tank_days / (1.0 - calc::EMPTY_SHARE))
            .ceil()
            .max(10.0),
        contact_m3: round(i.flow_m3h * i.contact_min / 60.0),
        cells: i.cells,
        demand_mg_l: i.demand_mg_l,
        decay_per_h: i.decay_per_h,
        min_residual_mg_l: i.min_residual_mg_l,
    };
    spec.check().map_err(LineupError)?;
    let residual = spec.settled_mg_l(i.flow_m3h, i.dose_mg_l);
    let t10 = calc::t10_share(i.cells);
    let mut notes = vec![
        (
            format!(
                "{lph:.2} l/h of solution give {} mg/l in {:.1} m3/h",
                i.dose_mg_l, i.flow_m3h
            ),
            Basis::Formula,
        ),
        (
            format!(
                "A pump of {:.2} l/h and a tank of {:.0} l, which lasts {} days at the design flow",
                spec.pump_lph, spec.tank_l, i.tank_days
            ),
            Basis::Estimate,
        ),
        (
            format!(
                "Contact tank {:.1} m3: a tenth of the water is out after {:.1} of the {:.0} minutes",
                spec.contact_m3,
                t10 * i.contact_min,
                i.contact_min
            ),
            Basis::Estimate,
        ),
        (
            format!("About {residual:.2} mg/l is left at the outlet at the design flow"),
            Basis::Estimate,
        ),
        (
            format!(
                "The pump motors are drawn as {PUMP_KW} kW, the smallest planning size; the real pump usually needs less"
            ),
            Basis::Estimate,
        ),
    ];
    if residual < i.min_residual_mg_l {
        notes.push((
            format!(
                "That is under the {} mg/l the analyser watches: the lamp would burn all day. Raise the dose or shorten the stay",
                i.min_residual_mg_l
            ),
            Basis::Estimate,
        ));
    }
    if !i.proportional {
        notes.push((
            "The pumps give the same whatever flows: at half the flow the dose is twice as high"
                .into(),
            Basis::Formula,
        ));
    }
    Ok(DosingStationReport {
        spec,
        residual_mg_l: residual,
        notes,
    })
}

const FLOW: &str = "K90";
const BUND: &str = "K91";
const RESIDUAL: &str = "K92";
const DEMAND: &str = "K93";
const RELEASE: &str = "K94";
const TANK: &str = "K95";
const LEAD: &str = "K96";
const CALLS: [&str; 2] = ["K84", "K85"];

fn draw(s: &mut Draft, lineup: &Lineup, input: &DosingStationInput) -> Result<(), LineupError> {
    field::articles(s);
    s.mains_v = Some(400.0);
    let count = 1 + usize::from(input.standby);
    s.article(
        "CTRL-RELAY-4NO-24VDC",
        "Control relay 24 V DC coil, up to 4 make contacts",
        (36.0, 85.0, 75.0),
        3.0,
        &[("max_ambient_c", 60.0)],
    );
    s.article(
        "ESTOP-22MM-4NC",
        "Emergency stop mushroom 22 mm, twist release, 4 break contacts",
        (40.0, 60.0, 80.0),
        0.0,
        &[("max_ambient_c", 60.0)],
    );
    for (id, text) in [
        (
            "FLOW-SWITCH-G",
            "Flow switch, adjustable set point, 1 make contact",
        ),
        (
            "FLOAT-DOSING-TANK",
            "Float switch for a dosing tank, contact closed while there is solution",
        ),
        (
            "FLOAT-BUND-NC",
            "Float switch for a bund, contact opens on liquid",
        ),
        (
            "ANALYSER-CONTACT",
            "Limit contact of the residual analyser, volt-free, closed above its set point",
        ),
    ] {
        s.article(id, text, (80.0, 120.0, 80.0), 0.0, &[]);
    }
    let kind = lineup.groups[0].kind.clone();
    let feeders: Vec<Feeder> = (0..count)
        .map(|i| Feeder {
            name: format!("Dosing pump {}", i + 1),
            kind: kind.clone(),
            length_m: input.cable_m,
            plan: None,
        })
        .collect();
    let x1 = s.strip(1);
    let page = s.page("Power: dosing pumps");
    for (j, f) in feeders.iter().enumerate() {
        power_feeder(s, &page, 40.0 + 110.0 * j as f64, j + 11, &x1, f, None)?;
    }

    let mut pins = Pins::default();
    signals_page(s, input, &mut pins);
    if input.proportional {
        field::loop_page(
            s,
            count,
            &field::Loop {
                page: "Speed control: flow meter",
                article: "FLOW-TX-2WIRE",
                article_text: "Flow meter, 2-wire, 4-20 mA".into(),
                device: "Flow meter: the flow the dosing pumps follow",
                cable: "Flow meter cable",
                cable_m: input.cable_m,
            },
        );
    }
    lamps_page(s, input.standby, &mut pins);

    let zone = zone_tag(1);
    let motors: Vec<usize> = (0..feeders.len()).map(|j| j + 11).collect();
    estop_page(
        s,
        std::slice::from_ref(&zone),
        &motors,
        Some(RELEASE),
        "CTRL-RELAY-4NO-24VDC",
        &mut pins,
    );
    let page = s.page("Control: dosing pumps");
    s.device(
        s.tag(&zone),
        "Emergency stop of the dosing pumps".into(),
        Part::Article("ESTOP-22MM-4NC".into()),
    );
    for (j, f) in feeders.iter().enumerate() {
        motor_column(
            s,
            &page,
            &MotorControl {
                n: j + 11,
                j,
                release: None,
                call: Some(if input.standby { CALLS[j] } else { DEMAND }),
                guard: None,
            },
            &mut pins,
        );
        field::selector_devices(s, j + 11, &f.name, true);
    }
    field::pilots_on_the_door(s);

    for d in &mut s.devices {
        if !d.tag.contains("+FLD") {
            continue;
        }
        let code = d.tag.rsplit('-').next().unwrap_or("");
        let role = match code {
            "B1" => (WATCH_KEY, Watch::Flow.key()),
            "B2" => (WATCH_KEY, Watch::Tank.key()),
            "B3" => (WATCH_KEY, Watch::Bund.key()),
            "B4" => (WATCH_KEY, Watch::Residual.key()),
            "M11" | "M12" => (PUMP_KEY, "dosing"),
            _ => continue,
        };
        d.text_props.push(role);
    }
    Ok(())
}

/// The field contacts, each on its relay.
fn signals_page(s: &mut Draft, input: &DosingStationInput, pins: &mut Pins) {
    let page = s.page("Signals: flow, tank, bund and residual");
    let page = page.as_str();
    let strip = s.strip(2);
    let side = FieldSide {
        strip: &strip,
        cable_m: input.cable_m,
    };
    for (i, (relay, symbol, contact, what, article, relay_text)) in [
        (
            FLOW,
            "iec/sensors/flow_no",
            ("13", "14"),
            "Water flows",
            "FLOW-SWITCH-G",
            "Water flows in the pipe",
        ),
        (
            TANK,
            "iec/sensors/float_no",
            ("13", "14"),
            "Dosing tank level",
            "FLOAT-DOSING-TANK",
            "Dosing tank not empty",
        ),
        (
            BUND,
            "iec/sensors/float_nc",
            ("21", "22"),
            "Liquid in the bund",
            "FLOAT-BUND-NC",
            "Bund dry",
        ),
        (
            RESIDUAL,
            "iec/controllers/output_dry",
            ("13", "14"),
            "Residual analyser",
            "ANALYSER-CONTACT",
            "Residual above its set point",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        Rung::start(s, page, 48.0 + 64.0 * i as f64)
            .field(
                s,
                side,
                FieldContact {
                    n: i + 1,
                    symbol,
                    pins: contact,
                    what: what.into(),
                    article,
                },
            )
            .relay(s, relay);
        relay_device(s, relay, relay_text);
    }
    Rung::start(s, page, 312.0)
        .no(s, pins, TANK)
        .no(s, pins, BUND)
        .relay(s, RELEASE);
    relay_device(s, RELEASE, "Dosing released: solution there, bund dry");
    Rung::start(s, page, 368.0)
        .no(s, pins, RELEASE)
        .no(s, pins, FLOW)
        .relay(s, DEMAND);
    relay_device(s, DEMAND, "Dosing wanted: water flows");
}

/// Which pump runs, and the lamps.
fn lamps_page(s: &mut Draft, standby: bool, pins: &mut Pins) {
    let page = s.page(if standby {
        "Changeover and warnings"
    } else {
        "Warnings"
    });
    let page = page.as_str();
    let mut x = 40.0;
    if standby {
        Rung::start(s, page, x)
            .contact(s, "iec/operators/selector_no", "S90", ("13", "14"))
            .relay(s, LEAD);
        s.device(
            s.tag("S90"),
            "Pump 2 leads".into(),
            Part::Article("SEL-22MM-HAND".into()),
        );
        relay_device(s, LEAD, "Pump 2 leads");
        // The pump that leads runs; the other one when its breaker says it is out.
        let trip = |breaker| {
            (
                "iec/contacts/thermal_no",
                breaker,
                ("97".to_owned(), "98".to_owned()),
            )
        };
        x += 56.0;
        let rest = pins.nc(LEAD);
        Rung::start(s, page, x)
            .no(s, pins, DEMAND)
            .either(s, ("iec/contacts/nc", LEAD, rest), trip("Q12"))
            .relay(s, CALLS[0]);
        relay_device(s, CALLS[0], "Call pump 1");
        x += 72.0;
        let on = pins.no(LEAD);
        Rung::start(s, page, x)
            .no(s, pins, DEMAND)
            .either(s, ("iec/contacts/no", LEAD, on), trip("Q11"))
            .relay(s, CALLS[1]);
        relay_device(s, CALLS[1], "Call pump 2");
        x += 72.0;
    }
    for (lamp, relay, what, red) in [
        ("H90", TANK, "Dosing tank empty", true),
        ("H91", BUND, "Liquid in the bund", true),
        ("H92", RESIDUAL, "Residual low", false),
    ] {
        let mut rung = Rung::start(s, page, x);
        if !red {
            // Without a flow nothing has to be left.
            rung = rung.no(s, pins, DEMAND);
        }
        rung.nc(s, pins, relay).load(
            s,
            if red {
                "iec/signalling/lamp_red"
            } else {
                "iec/signalling/lamp_amber"
            },
            lamp,
            ("X1", "X2"),
        );
        if red {
            field::lamp_device(s, lamp, what);
        } else {
            field::warning_lamp_device(s, lamp, what);
        }
        x += 56.0;
    }
}
