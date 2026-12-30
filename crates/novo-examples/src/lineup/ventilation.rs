//! The ventilation unit generator (process and pumping kit): an air handling unit with a supply
//! and an extract fan, dampers with end switches, a fire damper and frost release that latches, an
//! airflow proof, filter alarms and a water coil or electric heater, with a sized cabinet.
//!
//! The control is relay logic: every interlock can be followed on the drawing and in the live view.
//! The sizing comes from [`crate::pumping::air`]. Illustrative: not a verified design; duct
//! drawing, cooling, humidity and a control loop on the supply temperature are not covered.

use super::field::{
    self, FieldContact, FieldSide, LoadFeeder, MotorControl, Pins, Rung, estop_page, load_feeder,
    motor_column, relay_device,
};
use super::{
    Draft, Feeder, FeederRow, Lineup, LineupError, Part, SpecTexts, SupplyInput, lineup_from_rows,
    power_feeder, rows::incomer_for, zone_tag,
};
use crate::pumping::{
    Basis, air,
    air_unit::{self, AirSpec, Drive, Watch},
    sizing::pick_motor,
};

/// Tag number of the first electric heater stage; the fans are 11 and 12.
const FIRST_STAGE: usize = 13;
const MAX_STAGES: usize = 3;
/// The airflow must be proven this long after the fan contactor closes, s.
const FLOW_PROOF_S: f64 = 15.0;
/// The fans run on after an electric heater is switched off, s.
const RUN_ON_S: f64 = 120.0;
/// Motor efficiency behind the specific fan power (planning value).
const MOTOR_EFFICIENCY: f64 = 0.85;

/// What heats the supply air.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heater {
    None,
    /// A water coil: its valve opens on heat demand, and on a frost alarm whatever else happens.
    WaterCoil,
    /// Electric heater with 1 to 3 equal stages, each on its own contactor and thermostat.
    Electric {
        stages: usize,
    },
}

/// What the configurator asks.
#[derive(Debug, Clone, PartialEq)]
pub struct VentilationInput {
    pub name: String,
    /// The plant tag with its equals sign (`=AH`).
    pub plant: String,
    /// Supply air flow in m3/h.
    pub flow_m3h: f64,
    /// Extract flow as a share of the supply flow; 0 for a unit without an extract fan.
    pub extract_share: f64,
    /// Pressure loss of the ducts, Pa (each side).
    pub external_pa: f64,
    /// Pressure loss inside the unit without the filter, Pa (each side).
    pub internal_pa: f64,
    /// Filter loss at which the filter is changed, Pa; the fans are sized for it.
    pub filter_final_pa: f64,
    /// Fan efficiency at the duty point (0 to 1).
    pub fan_efficiency: f64,
    /// Fans on frequency drives; else direct-on-line.
    pub vfd: bool,
    /// Winter design temperature outdoors, C.
    pub outdoor_c: f64,
    /// Wanted supply air temperature, C.
    pub supply_c: f64,
    /// Extract air temperature, C.
    pub extract_c: f64,
    /// Temperature efficiency of the heat recovery (0 to 1); 0 without one.
    pub recovery: f64,
    pub heater: Heater,
    /// Cable length to the fans and field devices, m.
    pub cable_m: f64,
    pub short_circuit_ka: f64,
}

impl Default for VentilationInput {
    fn default() -> Self {
        VentilationInput {
            name: "Ventilation unit (configured)".into(),
            plant: "=AH".into(),
            flow_m3h: 3000.0,
            extract_share: 1.0,
            external_pa: 200.0,
            internal_pa: 250.0,
            filter_final_pa: 200.0,
            fan_efficiency: 0.55,
            vfd: true,
            outdoor_c: -10.0,
            supply_c: 20.0,
            extract_c: 21.0,
            recovery: 0.7,
            heater: Heater::WaterCoil,
            cable_m: 20.0,
            short_circuit_ka: 10.0,
        }
    }
}

/// What was computed, for the screen and for the project's properties.
#[derive(Debug, Clone, PartialEq)]
pub struct VentilationReport {
    pub fan_pressure_pa: f64,
    pub supply_shaft_kw: f64,
    pub supply_motor_kw: f64,
    /// 0 without an extract fan, like the next.
    pub extract_shaft_kw: f64,
    pub extract_motor_kw: f64,
    /// Air temperature at the heater, C.
    pub heater_inlet_c: f64,
    /// Heat the supply air needs at the winter design temperature.
    pub heating_kw: f64,
    /// Size of one electric stage; 0 without an electric heater.
    pub stage_kw: f64,
    /// Kilowatt per m3/s.
    pub specific_fan_power: f64,
    pub filter_face_m2: f64,
    /// Plain sentences, each with its label.
    pub notes: Vec<(String, Basis)>,
}

impl VentilationReport {
    /// `(key, value)` text pairs the project keeps as `ventilation.config.<key>`.
    pub fn to_pairs(&self) -> Vec<(String, String)> {
        [
            ("fan_pressure_pa", self.fan_pressure_pa),
            ("supply_shaft_kw", self.supply_shaft_kw),
            ("supply_motor_kw", self.supply_motor_kw),
            ("extract_shaft_kw", self.extract_shaft_kw),
            ("extract_motor_kw", self.extract_motor_kw),
            ("heater_inlet_c", self.heater_inlet_c),
            ("heating_kw", self.heating_kw),
            ("stage_kw", self.stage_kw),
            ("specific_fan_power", self.specific_fan_power),
            ("filter_face_m2", self.filter_face_m2),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), format!("{v:.3}")))
        .collect()
    }
}

/// The generated unit.
#[derive(Debug, Clone, PartialEq)]
pub struct VentilationUnit {
    pub lineup: Lineup,
    pub texts: SpecTexts,
    pub report: VentilationReport,
}

/// Sizes the fans and the heater and draws the unit; refuses in plain words what it cannot draw.
pub fn ventilation_unit(input: &VentilationInput) -> Result<VentilationUnit, LineupError> {
    let report = size(input)?;
    let fan = |name: &str, kw: f64| FeederRow {
        name: name.into(),
        count: 1,
        power_kw: kw,
        starter: if input.vfd { "drive" } else { "dol" }.into(),
        control: "local".into(),
        length_m: input.cable_m,
        heater: false,
        spare: false,
        section: String::new(),
    };
    let mut fans = vec![fan("Supply fan", report.supply_motor_kw)];
    if report.extract_motor_kw > 0.0 {
        fans.push(fan("Extract fan", report.extract_motor_kw));
    }
    let supply = SupplyInput {
        id: "ventilation-unit-configured".into(),
        name: input.name.clone(),
        plant: input.plant.clone(),
        short_circuit_ka: input.short_circuit_ka,
        diversity: 1.0,
    };
    let from = lineup_from_rows(&fans, &supply)?;
    let mut lineup = from.lineup;
    let stages: Vec<LoadFeeder> = match input.heater {
        Heater::Electric { stages } => (0..stages)
            .map(|i| LoadFeeder {
                n: FIRST_STAGE + i,
                name: format!("Heater stage {}", i + 1),
                kw: report.stage_kw,
                three_phase: true,
                cable_m: input.cable_m,
            })
            .collect(),
        _ => Vec::new(),
    };
    let demand = from.demand_a_estimate + stages.iter().map(LoadFeeder::amps).sum::<f64>();
    lineup.incomer = incomer_for(demand).ok_or_else(|| {
        LineupError(format!(
            "the unit takes about {demand:.0} A, above the largest planning incoming switch \
             (125 A): use a water coil, more heat recovery or two units"
        ))
    })?;
    lineup.description = format!(
        "Ventilation unit, {:.0} m3/h supply air{}: fans against {:.0} Pa with a dirty filter, motor{} {} kW {}. {} \
         Dampers with end switches, a latching fire and frost release, an airflow proof and filter \
         alarms. Planning values only, not a verified design.",
        input.flow_m3h,
        if fans.len() > 1 {
            format!(
                " and {:.0} m3/h extract",
                input.flow_m3h * input.extract_share
            )
        } else {
            String::new()
        },
        report.fan_pressure_pa,
        if fans.len() > 1 { "s" } else { "" },
        fans.iter()
            .map(|f| super::num(f.power_kw))
            .collect::<Vec<_>>()
            .join(" and "),
        if input.vfd {
            "on frequency drives"
        } else {
            "direct-on-line"
        },
        match input.heater {
            Heater::None => "No heater.".to_owned(),
            Heater::WaterCoil => format!("Water coil for {:.1} kW.", report.heating_kw),
            Heater::Electric { stages } => format!(
                "Electric heater, {stages} x {} kW for {:.1} kW.",
                super::num(report.stage_kw),
                report.heating_kw
            ),
        },
    );
    let texts = lineup.generate_with(|s| {
        draw(s, &lineup, input, &stages)?;
        let spec = air_spec(input, &report);
        s.properties
            .push((air_unit::AIR_KEY.into(), spec.to_toml()));
        Ok(())
    })?;
    Ok(VentilationUnit {
        lineup,
        texts,
        report,
    })
}

/// Mean temperature of the heating water, C (planning value).
const WATER_C: f64 = 50.0;
/// A clean filter's loss as a share of the loss it is changed at (planning value).
const CLEAN_SHARE: f64 = 0.4;
/// What the frost thermostat and the overheat limiter are set to, C (planning values).
const FROST_C: f64 = 5.0;
const OVERHEAT_C: f64 = 90.0;
/// Opening time of a damper, s (planning value).
const DAMPER_S: f64 = 60.0;

/// The unit the live view runs: the sizes from the report, the rest planning values.
fn air_spec(i: &VentilationInput, report: &VentilationReport) -> AirSpec {
    // Four decimals: the property is text a person can read.
    let round = |v: f64| (v * 1e4).round() / 1e4;
    let (coil, stages) = match i.heater {
        Heater::None => (0.0, 0),
        Heater::WaterCoil => (report.heating_kw, 0),
        Heater::Electric { stages } => (0.0, stages),
    };
    AirSpec {
        flow_m3h: i.flow_m3h,
        extract_share: i.extract_share,
        duct_pa: (i.external_pa + i.internal_pa).max(1.0),
        filter_clean_pa: round(CLEAN_SHARE * i.filter_final_pa),
        filter_final_pa: i.filter_final_pa.max(1.0),
        fan_efficiency: i.fan_efficiency,
        recovery: i.recovery,
        outdoor_c: i.outdoor_c,
        supply_c: i.supply_c,
        extract_c: i.extract_c,
        coil_kw: round(coil),
        water_c: WATER_C.max(i.supply_c + 20.0),
        stages,
        stage_kw: report.stage_kw,
        frost_c: FROST_C,
        overheat_c: OVERHEAT_C,
        damper_s: DAMPER_S,
    }
}

/// What a device of the unit watches or moves, by its number in the drawing: the live view finds
/// the parts of the unit by these properties.
fn air_role(code: &str, heater: Heater) -> Option<(&'static str, &'static str)> {
    let watch = |w: Watch| Some((air_unit::WATCH_KEY, w.key()));
    let drive = |d: Drive| Some((air_unit::DRIVE_KEY, d.key()));
    let electric = matches!(heater, Heater::Electric { .. });
    match code {
        "M11" => drive(Drive::SupplyFan),
        "M12" => drive(Drive::ExtractFan),
        "Y1" => drive(Drive::OutdoorDamper),
        "Y2" => drive(Drive::ExhaustDamper),
        "Y3" => drive(Drive::HeatingValve),
        "B1" => watch(Watch::FireDamperOpen),
        "B2" => watch(Watch::NoFrost),
        "B3" => watch(Watch::OutdoorDamperOpen),
        "B4" => watch(Watch::ExhaustDamperOpen),
        "B5" => watch(Watch::Airflow),
        "B6" => watch(Watch::SupplyFilter),
        "B7" => watch(Watch::ExtractFilter),
        "B8" if electric => watch(Watch::Overheat),
        "B8" => watch(Watch::SupplyWarm),
        _ => {
            let n: usize = code.get(1..)?.parse().ok()?;
            match code.as_bytes()[0] {
                b'E' if n >= FIRST_STAGE => drive(Drive::stage(n - FIRST_STAGE)),
                b'B' if (9..9 + MAX_STAGES).contains(&n) => watch(Watch::stage(n - 9)),
                _ => None,
            }
        }
    }
}

fn size(i: &VentilationInput) -> Result<VentilationReport, LineupError> {
    let bad = |m: &str| Err(LineupError(m.to_owned()));
    if !(i.flow_m3h.is_finite() && i.flow_m3h > 0.0) {
        return bad("the supply air flow must be above 0 m3/h");
    }
    if !(0.0..=1.5).contains(&i.extract_share) {
        return bad("the extract flow is 0 to 150 % of the supply flow");
    }
    if !(i.external_pa >= 0.0 && i.internal_pa >= 0.0 && i.filter_final_pa >= 0.0) {
        return bad("pressure losses must not be negative");
    }
    if !(0.1..=0.9).contains(&i.fan_efficiency) {
        return bad("the fan efficiency is a share between 0.1 and 0.9");
    }
    if !(0.0..=0.95).contains(&i.recovery) {
        return bad("the heat recovery efficiency is a share between 0 and 0.95");
    }
    if i.recovery > 0.0 && i.extract_share == 0.0 {
        return bad("heat recovery needs extract air: add the extract fan or set it to 0");
    }
    if let Heater::Electric { stages } = i.heater
        && !(1..=MAX_STAGES).contains(&stages)
    {
        return bad("an electric heater has 1 to 3 stages");
    }
    let pressure = i.external_pa + i.internal_pa + i.filter_final_pa;
    if pressure <= 0.0 || pressure > 2000.0 {
        return bad("the fan pressure must be above 0 and at most 2000 Pa");
    }
    let motor = |flow: f64, name: &str| -> Result<(f64, f64), LineupError> {
        if flow <= 0.0 {
            return Ok((0.0, 0.0));
        }
        let shaft = air::fan_shaft_kw(flow, pressure, i.fan_efficiency);
        pick_motor(shaft)
            .motor_kw
            .filter(|kw| *kw <= 37.0)
            .map(|kw| (shaft, kw))
            .ok_or_else(|| {
                LineupError(format!(
                    "the {name} needs about {shaft:.1} kW at the shaft; the planning model draws \
                     motors up to 37 kW. Use two units or less pressure."
                ))
            })
    };
    let extract_flow = i.flow_m3h * i.extract_share;
    let (supply_shaft, supply_motor) = motor(i.flow_m3h, "supply fan")?;
    let (extract_shaft, extract_motor) = motor(extract_flow, "extract fan")?;
    let inlet = air::after_recovery_c(i.outdoor_c, i.extract_c, i.recovery);
    let heating = air::heating_kw(i.flow_m3h, inlet, i.supply_c);
    let stage_kw = match i.heater {
        Heater::Electric { stages } => {
            if heating <= 0.0 {
                return bad("the air is warm enough without a heater: choose no heater");
            }
            // Up to the next half kilowatt.
            let kw = (heating / stages as f64 * 2.0).ceil() / 2.0;
            let stage = LoadFeeder {
                n: 0,
                name: String::new(),
                kw,
                three_phase: true,
                cable_m: 0.0,
            };
            if stage.sizes().is_none() {
                return Err(LineupError(format!(
                    "a heater stage of {kw} kW is above the largest planning breaker (63 A): use \
                     more stages, more heat recovery or a water coil"
                )));
            }
            kw
        }
        _ => 0.0,
    };
    let (sfp, _) = air::specific_fan_power(
        supply_shaft + extract_shaft,
        MOTOR_EFFICIENCY,
        i.flow_m3h.max(extract_flow),
    );
    let (face, _) = air::filter_face_m2(i.flow_m3h);
    let mut notes = vec![
        (
            format!(
                "Fan pressure {pressure:.0} Pa: ducts {:.0}, unit {:.0}, dirty filter {:.0}",
                i.external_pa, i.internal_pa, i.filter_final_pa
            ),
            Basis::Formula,
        ),
        (
            format!("Supply fan motor {supply_motor} kW for {supply_shaft:.2} kW at the shaft"),
            Basis::Estimate,
        ),
    ];
    if extract_motor > 0.0 {
        notes.push((
            format!("Extract fan motor {extract_motor} kW for {extract_shaft:.2} kW at the shaft"),
            Basis::Estimate,
        ));
    }
    notes.push((
        format!(
            "Specific fan power {sfp:.2} kW per m3/s with a dirty filter, at {:.0} % motor efficiency",
            MOTOR_EFFICIENCY * 100.0
        ),
        Basis::Estimate,
    ));
    notes.push((
        format!(
            "Filter face about {face:.2} m2 for {} m/s",
            air::FILTER_FACE_MS
        ),
        Basis::Estimate,
    ));
    if heating > 0.0 {
        notes.push((
            format!(
                "Heating {heating:.1} kW from {inlet:.1} to {:.1} C at {:.0} C outdoors (dry air, \
                 heat of the fans left out)",
                i.supply_c, i.outdoor_c
            ),
            Basis::Formula,
        ));
    }
    if heating > 0.0 && i.heater == Heater::None {
        notes.push((
            format!(
                "No heater chosen: at {:.0} C outdoors the supply air is only {inlet:.1} C",
                i.outdoor_c
            ),
            Basis::Formula,
        ));
    }
    if i.recovery > 0.0 {
        notes.push((
            format!(
                "Without the heat recovery (defrosting or bypassed) the same air needs {:.1} kW; \
                 the heater is not sized for that",
                air::heating_kw(i.flow_m3h, i.outdoor_c, i.supply_c)
            ),
            Basis::Formula,
        ));
    }
    Ok(VentilationReport {
        fan_pressure_pa: pressure,
        supply_shaft_kw: supply_shaft,
        supply_motor_kw: supply_motor,
        extract_shaft_kw: extract_shaft,
        extract_motor_kw: extract_motor,
        heater_inlet_c: inlet,
        heating_kw: heating,
        stage_kw,
        specific_fan_power: sfp,
        filter_face_m2: face,
        notes,
    })
}

const RELEASE: &str = "K90";
const FROST_OK: &str = "K91";
const FLOW: &str = "K92";
const DEMAND: &str = "K93";
const SAFE: &str = "K96";
const NO_FLOW: &str = "K97";
const RUN_ON: &str = "K98";
const RUN_ON_TIMER: &str = "K99";
const REMOTE: &str = "K89";
const HEAT: &str = "K88";

const POSITION: (&str, &str) = ("iec/contacts/position_no", "13");
const PRESSURE: (&str, &str) = ("iec/sensors/pressure_no", "13");
/// Closed while colder than its set point.
const THERMOSTAT_NC: (&str, &str) = ("iec/sensors/temperature_nc", "21");
/// Closed while warmer than its set point.
const THERMOSTAT_NO: (&str, &str) = ("iec/sensors/temperature_no", "13");

fn contact<'a>(
    n: usize,
    kind: (&'a str, &'a str),
    what: &str,
    article: &'a str,
) -> FieldContact<'a> {
    FieldContact {
        n,
        symbol: kind.0,
        pins: (kind.1, if kind.1 == "21" { "22" } else { "14" }),
        what: what.to_owned(),
        article,
    }
}

fn draw(
    s: &mut Draft,
    lineup: &Lineup,
    input: &VentilationInput,
    stages: &[LoadFeeder],
) -> Result<(), LineupError> {
    field::articles(s);
    s.mains_v = Some(400.0);
    let electric = !stages.is_empty();
    let fans: Vec<Feeder> = lineup
        .groups
        .iter()
        .map(|g| Feeder {
            plan: None,
            name: g.name.clone(),
            kind: g.kind.clone(),
            length_m: g.cable_length_m,
        })
        .collect();
    let extract = fans.len() > 1;
    let field_article = |s: &mut Draft, id: &str, text: &str| {
        s.article(id, text, (80.0, 100.0, 80.0), 0.0, &[]);
    };
    field_article(
        s,
        "DAMPER-END-SWITCH",
        "Damper end switch, make contact, closed while the damper is open",
    );
    field_article(
        s,
        "AIR-DP-SWITCH",
        "Differential pressure switch for air, adjustable, 1 make contact",
    );
    field_article(
        s,
        "FROST-THERMOSTAT",
        "Frost thermostat with capillary, contact open below the set point",
    );
    field_article(
        s,
        "BMS-RUN-CONTACT",
        "Run contact of the building control, volt-free (by others)",
    );
    if input.heater != Heater::None {
        field_article(
            s,
            "DUCT-THERMOSTAT",
            "Duct thermostat, adjustable, contact open above the set point",
        );
    }

    let x1 = s.strip(1);
    let page = s.page(if extract {
        "Power: supply and extract fan"
    } else {
        "Power: supply fan"
    });
    for (j, f) in fans.iter().enumerate() {
        power_feeder(s, &page, 40.0 + 110.0 * j as f64, j + 11, &x1, f, None)?;
    }
    if electric {
        let page = s.page("Power: electric heater");
        for (j, f) in stages.iter().enumerate() {
            load_feeder(s, &page, 40.0 + 110.0 * j as f64, &x1, f)
                .ok_or_else(|| LineupError(format!("no planning breaker for {}", f.name)))?;
        }
    }

    let strip = s.strip(2);
    let side = FieldSide {
        strip: &strip,
        cable_m: input.cable_m,
    };
    let mut pins = Pins::default();
    // The dampers and the release of the fans follow the demand; behind an electric heater they
    // follow its run-on relay, so the fans carry the heat away first.
    let run = if electric { RUN_ON } else { DEMAND };

    release_page(s, side, extract, &mut pins);
    damper_page(s, side, extract, run, &mut pins);
    airflow_page(s, side, extract, &mut pins);
    match input.heater {
        Heater::None => {}
        Heater::WaterCoil => water_coil_page(s, side, &mut pins),
        Heater::Electric { .. } => electric_pages(s, side, stages, &mut pins),
    }

    let zone = zone_tag(1);
    let motors: Vec<usize> = (0..fans.len()).map(|j| j + 11).collect();
    estop_page(
        s,
        std::slice::from_ref(&zone),
        &motors,
        None,
        "RELAY-4CO-24VDC",
        &mut pins,
    );
    let page = s.page(if extract {
        "Control: supply and extract fan"
    } else {
        "Control: supply fan"
    });
    s.device(
        s.tag(&zone),
        "Emergency stop of the unit".into(),
        Part::Article("ESTOP-22MM-2NC".into()),
    );
    for (j, f) in fans.iter().enumerate() {
        let n = j + 11;
        motor_column(
            s,
            &page,
            &MotorControl {
                n,
                j,
                release: Some(RELEASE),
                call: None,
                guard: None,
            },
            &mut pins,
        );
        field::selector_devices(s, n, &f.name, false);
    }
    field::pilots_on_the_door(s);
    for d in &mut s.devices {
        let code = d.tag.rsplit('-').next().unwrap_or("");
        if d.tag.contains("+FLD")
            && let Some(role) = air_role(code, input.heater)
        {
            d.text_props.push(role);
        }
    }
    Ok(())
}

/// The latched release (fire dampers open and no frost, then reset), the demand and their lamps.
fn release_page(s: &mut Draft, side: FieldSide<'_>, extract: bool, pins: &mut Pins) {
    let page = s.page("Release: fire damper, frost and run command");
    let page = page.as_str();
    let (reset, hold) = (("13".to_owned(), "14".to_owned()), pins.no(SAFE));
    Rung::start(s, page, 48.0)
        .field(
            s,
            side,
            contact(1, POSITION, "Fire damper open", "DAMPER-END-SWITCH"),
        )
        .no(s, pins, FROST_OK)
        .either(
            s,
            ("iec/operators/pushbutton_no", "S91", reset),
            ("iec/contacts/no", SAFE, hold),
        )
        .relay(s, SAFE);
    Rung::start(s, page, 136.0)
        .field(
            s,
            side,
            contact(
                2,
                THERMOSTAT_NO,
                "Frost thermostat after the heater",
                "FROST-THERMOSTAT",
            ),
        )
        .relay(s, FROST_OK);
    Rung::start(s, page, 200.0)
        .field(
            s,
            side,
            contact(
                20,
                ("iec/controllers/output_dry", "13"),
                "Run command of the building control",
                "BMS-RUN-CONTACT",
            ),
        )
        .relay(s, REMOTE);
    let remote = pins.no(REMOTE);
    Rung::start(s, page, 264.0)
        .no(s, pins, SAFE)
        .either(
            s,
            (
                "iec/operators/selector_no",
                "S90",
                ("13".to_owned(), "14".to_owned()),
            ),
            ("iec/contacts/no", REMOTE, remote),
        )
        .relay(s, DEMAND);
    Rung::start(s, page, 328.0).nc(s, pins, SAFE).load(
        s,
        "iec/signalling/lamp_red",
        "H90",
        ("X1", "X2"),
    );
    let trip = |n: usize| {
        (
            "iec/contacts/thermal_no",
            format!("Q{n}"),
            ("97".to_owned(), "98".to_owned()),
        )
    };
    let rung = Rung::start(s, page, 368.0);
    let (a, b) = (trip(11), trip(12));
    let rung = if extract {
        rung.either(s, (a.0, &a.1, a.2), (b.0, &b.1, b.2))
    } else {
        rung.contact(s, a.0, &a.1, ("97", "98"))
    };
    rung.load(s, "iec/signalling/lamp_red", "H91", ("X1", "X2"));

    relay_device(s, SAFE, "Release latch: fire damper open and no frost");
    relay_device(s, FROST_OK, "No frost");
    relay_device(s, REMOTE, "Run command of the building control");
    relay_device(s, DEMAND, "Unit demand");
    s.device(
        s.tag("S91"),
        "Reset after a fire or frost alarm".into(),
        Part::Article("PB-22MM-RESET".into()),
    );
    s.device(
        s.tag("S90"),
        "Unit on, local".into(),
        Part::Article("SEL-22MM-HAND".into()),
    );
    field::lamp_device(s, "H90", "Fire damper or frost alarm");
    field::lamp_device(s, "H91", "Fan motor tripped");
}

/// The damper actuators and the fan release their end switches give.
fn damper_page(s: &mut Draft, side: FieldSide<'_>, extract: bool, run: &str, pins: &mut Pins) {
    let page = s.page("Dampers and fan release");
    let page = page.as_str();
    for (n, x, what) in [
        (1, 64.0, "Outdoor air damper"),
        (2, 152.0, "Exhaust air damper"),
    ] {
        if n == 1 || extract {
            Rung::start(s, page, x)
                .no(s, pins, run)
                .actuator(s, side, n, what);
        }
    }
    let mut rung = Rung::start(s, page, 248.0).no(s, pins, run).field(
        s,
        side,
        contact(3, POSITION, "Outdoor air damper open", "DAMPER-END-SWITCH"),
    );
    if extract {
        rung = rung.field(
            s,
            side,
            contact(4, POSITION, "Exhaust air damper open", "DAMPER-END-SWITCH"),
        );
    }
    rung.relay(s, RELEASE);
    relay_device(s, RELEASE, "Dampers open: fans released");
}

/// Airflow proof with its alarm and the filter lamps.
fn airflow_page(s: &mut Draft, side: FieldSide<'_>, extract: bool, pins: &mut Pins) {
    let page = s.page("Airflow proof and filters");
    let page = page.as_str();
    let dp = "AIR-DP-SWITCH";
    Rung::start(s, page, 48.0)
        .field(s, side, contact(5, PRESSURE, "Supply fan airflow", dp))
        .relay(s, FLOW);
    Rung::start(s, page, 128.0)
        .no(s, pins, "K11")
        .nc(s, pins, FLOW)
        .load(s, "iec/coils/timer_on_delay", NO_FLOW, ("A1", "A2"));
    Rung::start(s, page, 192.0)
        .contact(s, "iec/contacts/no_delay_on", NO_FLOW, ("17", "18"))
        .load(s, "iec/signalling/lamp_red", "H92", ("X1", "X2"));
    let mut filters = vec![(6, 256.0, "H93", "Supply filter")];
    if extract {
        filters.push((7, 336.0, "H94", "Extract filter"));
    }
    for (n, x, lamp, what) in filters {
        Rung::start(s, page, x)
            .field(s, side, contact(n, PRESSURE, &format!("{what} dirty"), dp))
            .load(s, "iec/signalling/lamp_amber", lamp, ("X1", "X2"));
        field::warning_lamp_device(s, lamp, &format!("{what}: change it"));
    }
    relay_device(s, FLOW, "Airflow proven");
    s.device_num(
        s.tag(NO_FLOW),
        "Airflow missing, delay".into(),
        Part::Article("TIMER-ON-24VDC".into()),
        &[("delay", FLOW_PROOF_S)],
    );
    field::lamp_device(s, "H92", "No airflow");
}

/// The heating valve: open on heat demand while air moves, and always on a frost alarm.
fn water_coil_page(s: &mut Draft, side: FieldSide<'_>, pins: &mut Pins) {
    let page = s.page("Heating: water coil valve");
    let page = page.as_str();
    Rung::start(s, page, 48.0)
        .no(s, pins, FLOW)
        .field(
            s,
            side,
            contact(8, THERMOSTAT_NC, "Supply air thermostat", "DUCT-THERMOSTAT"),
        )
        .relay(s, HEAT);
    let (heat, frost) = (pins.no(HEAT), pins.nc(FROST_OK));
    Rung::start(s, page, 152.0)
        .either(
            s,
            ("iec/contacts/no", HEAT, heat),
            ("iec/contacts/nc", FROST_OK, frost),
        )
        .valve(s, side, 3, "Heating water valve");
    relay_device(s, HEAT, "Heat demand");
}

/// The electric heater: fan run-on, the overheat limiter and one thermostat per stage.
fn electric_pages(s: &mut Draft, side: FieldSide<'_>, stages: &[LoadFeeder], pins: &mut Pins) {
    let page = s.page("Heating: release and fan run-on");
    let page = page.as_str();
    Rung::start(s, page, 48.0).no(s, pins, DEMAND).load(
        s,
        "iec/coils/timer_off_delay",
        RUN_ON_TIMER,
        ("A1", "A2"),
    );
    Rung::start(s, page, 128.0)
        .no(s, pins, SAFE)
        .contact(s, "iec/contacts/no_delay_off", RUN_ON_TIMER, ("17", "18"))
        .relay(s, RUN_ON);
    Rung::start(s, page, 208.0)
        .no(s, pins, DEMAND)
        .no(s, pins, FLOW)
        .field(
            s,
            side,
            contact(
                8,
                THERMOSTAT_NC,
                "Heater overheat limiter",
                "OVERHEAT-LIMITER",
            ),
        )
        .relay(s, HEAT);
    let page = s.page("Heating: electric stages");
    let page = page.as_str();
    for (i, f) in stages.iter().enumerate() {
        let x = 48.0 + 110.0 * i as f64;
        let k = format!("K{}", f.n);
        let what = format!("Thermostat of stage {}", i + 1);
        Rung::start(s, page, x)
            .no(s, pins, HEAT)
            .field(
                s,
                side,
                contact(9 + i, THERMOSTAT_NC, &what, "DUCT-THERMOSTAT"),
            )
            .load(s, "iec/coils/contactor", &k, ("A1", "A2"));
        field::running_lamp(s, page, x + 56.0, f.n, pins);
        s.device(
            s.tag(&format!("H{}", f.n)),
            format!("{} on", f.name),
            Part::Catalog(("Generic", "GEN-LAMP-22-G")),
        );
    }
    s.article(
        "TIMER-OFF-24VDC",
        "Time relay, off-delay 1 to 300 s, 24 V DC, 1 changeover",
        (22.5, 78.0, 100.0),
        1.0,
        &[("max_ambient_c", 60.0)],
    );
    s.article(
        "OVERHEAT-LIMITER",
        "Safety temperature limiter in the heater, manual reset, contact open when too hot",
        (80.0, 100.0, 80.0),
        0.0,
        &[],
    );
    s.device_num(
        s.tag(RUN_ON_TIMER),
        "Fan run-on after heating".into(),
        Part::Article("TIMER-OFF-24VDC".into()),
        &[("delay", RUN_ON_S)],
    );
    relay_device(s, RUN_ON, "Dampers and fans, with run-on");
    relay_device(s, HEAT, "Heater released: airflow and no overheating");
}
