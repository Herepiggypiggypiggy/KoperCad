//! The water treatment generator (process and pumping kit): a pressure filter with backwash, up to
//! two dosing pumps and a UV reactor, run by a small sequence controller, with a sized cabinet.
//!
//! The controller goes through UV warm-up, service, settling, backwash and rinse; its program runs
//! in the live view. The sizing comes from [`crate::pumping::treatment`]. Illustrative: not a
//! verified design; the UV dose, the water chemistry and dosing in proportion to the flow are not
//! covered.

use super::field::{
    self, FieldContact, FieldSide, LoadFeeder, MotorControl, Pins, Rung, estop_page, load_feeder,
    motor_column, relay_device,
};
use super::{
    Draft, Feeder, FeederRow, Lineup, LineupError, Part, SpecTexts, SupplyInput, lineup_from_rows,
    power_feeder, rows::incomer_for, zone_tag,
};
use crate::pumping::filter::{self, Drive, FilterSpec, Watch};
use crate::pumping::{Basis, hydraulics, sizing::pick_motor, treatment as calc, water};

const MAX_DOSING: usize = 2;
/// The smallest motor of the planning model; dosing pumps need less.
const DOSING_KW: f64 = 0.37;
/// Time the UV lamp may take to report ready before the controller calls it a fault, s.
const UV_WARM_UP_S: u32 = 120;
/// Valves closed, so the filter bed comes to rest before the backwash, s.
const SETTLE_S: u32 = 5;
/// The dirty-filter signal must last this long, s.
const DIRTY_S: u32 = 5;

/// One dosing pump: what it adds and the solution it takes it from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dosing {
    /// Active substance per litre of water, mg/l.
    pub dose_mg_l: f64,
    /// Active substance per litre of solution, g/l.
    pub solution_g_l: f64,
}

/// What the configurator asks.
#[derive(Debug, Clone, PartialEq)]
pub struct WaterTreatmentInput {
    pub name: String,
    /// The plant tag with its equals sign (`=WT`).
    pub plant: String,
    pub flow_m3h: f64,
    /// Filtration rate, m/h.
    pub filter_rate_mh: f64,
    /// Upward rate of the backwash, m/h.
    pub backwash_rate_mh: f64,
    pub backwash_min: f64,
    pub rinse_min: f64,
    /// Head the backwash pump delivers, m.
    pub backwash_head_m: f64,
    /// Efficiency of the backwash pump (0 to 1).
    pub efficiency: f64,
    /// Up to two dosing pumps.
    pub dosing: Vec<Dosing>,
    /// Power of the UV reactor in kW and its chamber volume in l; `None` without UV.
    pub uv: Option<(f64, f64)>,
    pub cable_m: f64,
    pub short_circuit_ka: f64,
}

impl Default for WaterTreatmentInput {
    fn default() -> Self {
        WaterTreatmentInput {
            name: "Water treatment (configured)".into(),
            plant: "=WT".into(),
            flow_m3h: 20.0,
            filter_rate_mh: 10.0,
            backwash_rate_mh: 40.0,
            backwash_min: 3.0,
            rinse_min: 2.0,
            backwash_head_m: 10.0,
            efficiency: 0.65,
            dosing: vec![
                Dosing {
                    dose_mg_l: 2.0,
                    solution_g_l: 10.0,
                };
                2
            ],
            uv: Some((0.5, 20.0)),
            cable_m: 10.0,
            short_circuit_ka: 10.0,
        }
    }
}

/// What was computed, for the screen and for the project's properties.
#[derive(Debug, Clone, PartialEq)]
pub struct WaterTreatmentReport {
    pub filter_area_m2: f64,
    pub vessel_diameter_m: f64,
    pub backwash_m3h: f64,
    pub backwash_volume_m3: f64,
    pub backwash_shaft_kw: f64,
    pub backwash_motor_kw: f64,
    /// Delivery of each dosing pump, l/h.
    pub dosing_lph: Vec<f64>,
    /// Mean time in the UV chamber, s; 0 without UV.
    pub uv_contact_s: f64,
    /// Plain sentences, each with its label.
    pub notes: Vec<(String, Basis)>,
}

impl WaterTreatmentReport {
    /// `(key, value)` text pairs the project keeps as `treatment.config.<key>`.
    pub fn to_pairs(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, f64)> = [
            ("filter_area_m2", self.filter_area_m2),
            ("vessel_diameter_m", self.vessel_diameter_m),
            ("backwash_m3h", self.backwash_m3h),
            ("backwash_volume_m3", self.backwash_volume_m3),
            ("backwash_shaft_kw", self.backwash_shaft_kw),
            ("backwash_motor_kw", self.backwash_motor_kw),
        ]
        .map(|(k, v)| (k.to_owned(), v))
        .to_vec();
        for (i, v) in self.dosing_lph.iter().enumerate() {
            out.push((format!("dosing_{}_lph", i + 1), *v));
        }
        if self.uv_contact_s > 0.0 {
            out.push(("uv_contact_s".into(), self.uv_contact_s));
        }
        out.into_iter()
            .map(|(k, v)| (k, format!("{v:.3}")))
            .collect()
    }
}

/// The generated plant.
#[derive(Debug, Clone, PartialEq)]
pub struct WaterTreatment {
    pub lineup: Lineup,
    pub texts: SpecTexts,
    pub report: WaterTreatmentReport,
}

/// Sizes the filter, the backwash and the dosing and draws the plant; refuses in plain words what
/// it cannot draw.
pub fn water_treatment(input: &WaterTreatmentInput) -> Result<WaterTreatment, LineupError> {
    let report = size(input)?;
    let motor = |name: &str, count: usize, kw: f64| FeederRow {
        name: name.into(),
        count,
        power_kw: kw,
        starter: "dol".into(),
        control: "local".into(),
        length_m: input.cable_m,
        heater: false,
        spare: false,
        section: String::new(),
    };
    let mut motors = vec![motor("Backwash pump", 1, report.backwash_motor_kw)];
    if !input.dosing.is_empty() {
        motors.push(motor("Dosing pump", input.dosing.len(), DOSING_KW));
    }
    let supply = SupplyInput {
        id: "water-treatment-configured".into(),
        name: input.name.clone(),
        plant: input.plant.clone(),
        short_circuit_ka: input.short_circuit_ka,
        diversity: 1.0,
    };
    let from = lineup_from_rows(&motors, &supply)?;
    let mut lineup = from.lineup;
    let uv = input.uv.map(|(kw, _)| LoadFeeder {
        n: 12 + input.dosing.len(),
        name: "UV reactor".into(),
        kw,
        three_phase: false,
        cable_m: input.cable_m,
    });
    let demand = from.demand_a_estimate + uv.as_ref().map_or(0.0, LoadFeeder::amps);
    lineup.incomer = incomer_for(demand).ok_or_else(|| {
        LineupError(format!(
            "the plant takes about {demand:.0} A, above the largest planning incoming switch (125 A)"
        ))
    })?;
    lineup.description = format!(
        "Water treatment for {:.1} m3/h: a filter of {:.2} m2 with a {:.1} m3/h backwash (pump motor {} kW), \
         {} and {}. A sequence controller runs service, settling, backwash and rinse. Planning values \
         only, not a verified design.",
        input.flow_m3h,
        report.filter_area_m2,
        report.backwash_m3h,
        super::num(report.backwash_motor_kw),
        match input.dosing.len() {
            0 => "no dosing".to_owned(),
            1 => "one dosing pump".to_owned(),
            n => format!("{n} dosing pumps"),
        },
        if uv.is_some() {
            "a UV reactor that must report ready"
        } else {
            "no UV"
        },
    );
    let spec = filter_spec(input, &report);
    let texts = lineup.generate_with(|s| {
        draw(s, &lineup, input, uv.as_ref())?;
        s.properties
            .push((filter::FILTER_KEY.into(), spec.to_toml()));
        Ok(())
    })?;
    Ok(WaterTreatment {
        lineup,
        texts,
        report,
    })
}

/// The sand of the filter, mm, and its depth, m (planning values).
const GRAIN_MM: f64 = 0.9;
const BED_M: f64 = 1.0;
/// Pressure drop the dirty-filter switch is set to, kPa, and the dirt per m2 that gives it, kg
/// (planning values).
const DIRTY_KPA: f64 = 50.0;
const DIRT_KG_M2: f64 = 2.0;
/// The dosing tank holds the solution for this time, h, and at least this much, l (planning
/// values).
const TANK_H: f64 = 24.0;
const TANK_MIN_L: f64 = 50.0;

/// The filter the live view runs: the sizes from the report, the rest planning values.
fn filter_spec(i: &WaterTreatmentInput, report: &WaterTreatmentReport) -> FilterSpec {
    // Four decimals: the property is text a person can read.
    let round = |v: f64| (v * 1e4).round() / 1e4;
    let hourly: f64 = report.dosing_lph.iter().sum();
    let mut spec = FilterSpec {
        flow_m3h: i.flow_m3h,
        area_m2: round(report.filter_area_m2),
        bed_m: BED_M,
        grain_mm: GRAIN_MM,
        dirty_kpa: DIRTY_KPA,
        capacity_kg_m2: DIRT_KG_M2,
        backwash_m3h: round(report.backwash_m3h),
        dosing_lph: report.dosing_lph.iter().map(|q| round(*q)).collect(),
        solution_g_l: i.dosing.iter().map(|d| d.solution_g_l).collect(),
        tank_l: (hourly * TANK_H).max(TANK_MIN_L).round(),
        uv: i.uv.is_some(),
    };
    // At a very high filtration rate the switch has to stand above the clean bed.
    spec.dirty_kpa = round(
        spec.dirty_kpa
            .max(2.0 * spec.clean_kpa(spec.flow_m3h, 10.0)),
    );
    spec
}

/// What a device of the plant watches or moves, by its number in the drawing: the live view finds
/// the parts of the plant by these properties.
fn filter_role(code: &str, uv: Option<usize>) -> Option<(&'static str, &'static str)> {
    let watch = |w: Watch| Some((filter::WATCH_KEY, w.key()));
    let drive = |d: Drive| Some((filter::DRIVE_KEY, d.key()));
    match code {
        "B1" => watch(Watch::RawPressure),
        "B2" => watch(Watch::FilterDirty),
        "B3" => watch(Watch::UvReady),
        "B4" => watch(Watch::TankLevel),
        "Y1" => drive(Drive::RawValve),
        "Y2" => drive(Drive::WashValve),
        "Y3" => drive(Drive::RinseValve),
        "M11" => drive(Drive::WashPump),
        "M12" => drive(Drive::Dosing1),
        "M13" => drive(Drive::Dosing2),
        _ if uv.is_some_and(|n| code == format!("E{n}")) => drive(Drive::UvLamp),
        _ => None,
    }
}

fn size(i: &WaterTreatmentInput) -> Result<WaterTreatmentReport, LineupError> {
    let bad = |m: &str| Err(LineupError(m.to_owned()));
    let above = |v: f64| v.is_finite() && v > 0.0;
    if !above(i.flow_m3h) {
        return bad("the flow must be above 0 m3/h");
    }
    if !(above(i.filter_rate_mh) && above(i.backwash_rate_mh)) {
        return bad("the filtration and backwash rates must be above 0 m/h");
    }
    if !(above(i.backwash_min) && above(i.rinse_min) && above(i.backwash_head_m)) {
        return bad("backwash time, rinse time and backwash head must be above 0");
    }
    if !(0.05..=0.9).contains(&i.efficiency) {
        return bad("the pump efficiency is a share between 0.05 and 0.9");
    }
    if i.dosing.len() > MAX_DOSING {
        return bad("the plant has at most two dosing pumps");
    }
    if i.dosing
        .iter()
        .any(|d| !(above(d.dose_mg_l) && above(d.solution_g_l)))
    {
        return bad("a dose and its solution strength must be above 0");
    }
    if let Some((kw, litres)) = i.uv
        && !(above(kw) && kw <= 5.0 && above(litres))
    {
        return bad("the UV reactor takes up to 5 kW and its chamber volume must be above 0 l");
    }
    let area = calc::filter_area_m2(i.flow_m3h, i.filter_rate_mh);
    let diameter = calc::vessel_diameter_m(area);
    let backwash = calc::backwash_flow_m3h(area, i.backwash_rate_mh);
    let volume = calc::backwash_volume_m3(backwash, i.backwash_min, i.flow_m3h, i.rinse_min);
    let shaft = hydraulics::shaft_power_kw(
        backwash,
        i.backwash_head_m,
        i.efficiency,
        water::density(15.0),
    );
    let picked = pick_motor(shaft).motor_kw;
    let motor = picked.filter(|kw| *kw <= 37.0).ok_or_else(|| {
        // 33.5 kW at the shaft against a 37 kW limit reads as a contradiction unless the motor
        // that the margin asks for is named (PW-A-044).
        let asks = picked.map_or(String::new(), |kw| {
            format!(", which with its margin takes a {kw} kW motor")
        });
        LineupError(format!(
            "the backwash pump needs about {shaft:.1} kW at the shaft{asks}; the planning model \
             draws motors up to 37 kW. Split the flow over more filters."
        ))
    })?;
    let dosing: Vec<f64> = i
        .dosing
        .iter()
        .map(|d| calc::dosing_lph(i.flow_m3h, d.dose_mg_l, d.solution_g_l))
        .collect();
    let mut notes = vec![
        (
            format!(
                "Filter {area:.2} m2 for {:.1} m/h: one round vessel of {diameter:.2} m",
                i.filter_rate_mh
            ),
            Basis::Formula,
        ),
        (
            format!(
                "Backwash {backwash:.1} m3/h at {:.0} m/h; one backwash with rinse sends {volume:.2} m3 to the drain",
                i.backwash_rate_mh
            ),
            Basis::Formula,
        ),
        (
            format!("Backwash pump motor {motor} kW for {shaft:.2} kW at the shaft"),
            Basis::Estimate,
        ),
    ];
    // Warm water lifts the sand last: it is the thinnest.
    let lifting = filter::lifting_mh(GRAIN_MM, 20.0);
    if i.backwash_rate_mh < lifting {
        notes.push((
            format!(
                "A backwash of {:.0} m/h does not lift {GRAIN_MM} mm sand at 20 °C, which takes about {lifting:.0} m/h: the bed stays dirty",
                i.backwash_rate_mh
            ),
            Basis::Estimate,
        ));
    }
    if diameter > 3.0 {
        notes.push((
            "A vessel over 3 m wide is hard to transport and to backwash evenly: use more filters"
                .into(),
            Basis::Estimate,
        ));
    }
    for (n, lph) in dosing.iter().enumerate() {
        notes.push((
            format!(
                "Dosing pump {}: {lph:.2} l/h for {} mg/l from a {} g/l solution, set on the pump",
                n + 1,
                i.dosing[n].dose_mg_l,
                i.dosing[n].solution_g_l
            ),
            Basis::Formula,
        ));
    }
    if !dosing.is_empty() {
        notes.push((
            format!(
                "Dosing pump motors are drawn as {DOSING_KW} kW, the smallest planning size; the real pump usually needs less"
            ),
            Basis::Estimate,
        ));
    }
    let contact =
        i.uv.map_or(0.0, |(_, l)| calc::uv_contact_s(l, i.flow_m3h).0);
    if contact > 0.0 {
        notes.push((
            format!(
                "The water is {contact:.1} s in the UV chamber. The UV dose is not calculated: take the maker's validated figure"
            ),
            Basis::Estimate,
        ));
    }
    Ok(WaterTreatmentReport {
        filter_area_m2: area,
        vessel_diameter_m: diameter,
        backwash_m3h: backwash,
        backwash_volume_m3: volume,
        backwash_shaft_kw: shaft,
        backwash_motor_kw: motor,
        dosing_lph: dosing,
        uv_contact_s: contact,
        notes,
    })
}

const INLET_OK: &str = "K90";
const DIRTY: &str = "K91";
const UV_READY: &str = "K92";
const DEMAND: &str = "K93";
const TANK_OK: &str = "K95";
const REMOTE: &str = "K89";
/// What the controller's outputs switch, in pin order.
const OUTPUTS: [(&str, &str, &str); 7] = [
    ("V1", "K81", "Service: raw water valve"),
    ("V2", "K82", "Backwash valve"),
    ("V3", "K83", "Rinse valve"),
    ("PB", "K84", "Backwash pump call"),
    ("PD", "K85", "Dosing call"),
    ("LU", "K86", "UV reactor call"),
    ("FA", "K87", "Fault"),
];

fn draw(
    s: &mut Draft,
    lineup: &Lineup,
    input: &WaterTreatmentInput,
    uv: Option<&LoadFeeder>,
) -> Result<(), LineupError> {
    field::articles(s);
    s.mains_v = Some(400.0);
    let dosing = !input.dosing.is_empty();
    let warm: &[(&'static str, f64)] = &[("max_ambient_c", 60.0)];
    s.article(
        "FILTER-CTRL-24VDC",
        "Programmable relay for the filter sequence, 24 V DC, 7 inputs and 7 outputs",
        (108.0, 90.0, 75.0),
        5.0,
        &[("max_ambient_c", 55.0)],
    );
    s.article(
        "ESTOP-22MM-4NC",
        "Emergency stop mushroom 22 mm, twist release, 4 break contacts",
        (40.0, 60.0, 80.0),
        0.0,
        warm,
    );
    for (id, text, used) in [
        (
            "PRESSURE-SWITCH-G",
            "Pressure switch, adjustable set point, one contact",
            true,
        ),
        (
            "FILTER-DP-SWITCH",
            "Differential pressure switch for water, adjustable, 1 make contact",
            true,
        ),
        (
            "BMS-RUN-CONTACT",
            "Run contact of the plant control, volt-free (by others)",
            true,
        ),
        (
            "UV-READY-CONTACT",
            "Lamp ready contact of the UV reactor's ballast, volt-free",
            uv.is_some(),
        ),
        (
            "FLOAT-DOSING-TANK",
            "Float switch for a dosing tank, contact closed while there is solution",
            dosing,
        ),
    ] {
        if used {
            s.article(id, text, (80.0, 120.0, 80.0), 0.0, &[]);
        }
    }

    let mut feeders = Vec::new();
    for g in &lineup.groups {
        for i in 0..g.count {
            feeders.push(Feeder {
                plan: None,
                name: if g.name == "Dosing pump" {
                    format!("{} {}", g.name, i + 1)
                } else {
                    g.name.clone()
                },
                kind: g.kind.clone(),
                length_m: g.cable_length_m,
            });
        }
    }
    let x1 = s.strip(1);
    let page = s.page("Power: backwash and dosing pumps");
    for (j, f) in feeders.iter().enumerate() {
        power_feeder(s, &page, 40.0 + 110.0 * j as f64, j + 11, &x1, f, None)?;
    }
    if let Some(uv) = uv {
        let page = s.page("Power: UV reactor");
        load_feeder(s, &page, 40.0, &x1, uv)
            .ok_or_else(|| LineupError("no planning breaker for the UV reactor".into()))?;
    }

    let strip = s.strip(2);
    let side = FieldSide {
        strip: &strip,
        cable_m: input.cable_m,
    };
    let mut pins = Pins::default();
    signals_page(s, side, uv.is_some(), dosing, &mut pins);
    controller_page(s, uv.is_some(), dosing, &mut pins);

    let page = s.page("Valves");
    for (n, what) in [
        (1, "Raw water to the filter"),
        (2, "Backwash water in and to the drain"),
        (3, "Rinse to the drain"),
    ] {
        Rung::start(s, &page, 64.0 + 88.0 * (n - 1) as f64)
            .no(s, &mut pins, &format!("K8{n}"))
            .valve(s, side, n, what);
    }

    let zone = zone_tag(1);
    let motors: Vec<usize> = (0..feeders.len()).map(|j| j + 11).collect();
    estop_page(
        s,
        std::slice::from_ref(&zone),
        &motors,
        Some(INLET_OK),
        "RELAY-4CO-24VDC",
        &mut pins,
    );
    let page = s.page("Control: backwash and dosing pumps");
    s.device(
        s.tag(&zone),
        "Emergency stop of the plant".into(),
        Part::Article("ESTOP-22MM-4NC".into()),
    );
    for (j, f) in feeders.iter().enumerate() {
        let n = j + 11;
        motor_column(
            s,
            &page,
            &MotorControl {
                n,
                j,
                release: None,
                call: Some(if j == 0 { "K84" } else { "K85" }),
                guard: None,
            },
            &mut pins,
        );
        field::selector_devices(s, n, &f.name, true);
    }
    if let Some(uv) = uv {
        let page = s.page("Control: UV reactor");
        let k = format!("K{}", uv.n);
        Rung::start_run(s, &page, 40.0)
            .no(s, &mut pins, "K86")
            .load(s, "iec/coils/contactor", &k, ("A1", "A2"));
        field::running_lamp(s, &page, 96.0, uv.n, &mut pins);
        s.device(
            s.tag(&format!("H{}", uv.n)),
            "UV reactor on".into(),
            Part::Catalog(("Generic", "GEN-LAMP-22-G")),
        );
    }
    field::pilots_on_the_door(s);

    s.device_with(
        s.tag("A1"),
        "Filter sequence controller".into(),
        Part::Article("FILTER-CTRL-24VDC".into()),
        &[("sim.cog", "filter-backwash.cog.toml")],
    );
    s.properties
        .push(("cog:filter-backwash.cog.toml".into(), cog_toml()));
    s.properties.push((
        "cog:filter-backwash.cog.toml:st".into(),
        cog_st(input, uv.is_some(), dosing),
    ));
    for d in &mut s.devices {
        let code = d.tag.rsplit('-').next().unwrap_or("");
        if d.tag.contains("+FLD")
            && let Some(role) = filter_role(code, uv.map(|u| u.n))
        {
            d.text_props.push(role);
        }
    }
    Ok(())
}

/// The field signals, each on its relay, and the demand.
fn signals_page(s: &mut Draft, side: FieldSide<'_>, uv: bool, dosing: bool, pins: &mut Pins) {
    let page = s.page("Signals: pressure, filter, UV and run command");
    let page = page.as_str();
    let pressure = ("iec/sensors/pressure_no", ("13", "14"));
    let dry = ("iec/controllers/output_dry", ("13", "14"));
    let float = ("iec/sensors/float_no", ("13", "14"));
    // Where two part names face each other the rungs stand further apart.
    let mut x = 48.0;
    for (n, relay, (symbol, contact), what, article, relay_text, used) in [
        (
            1,
            INLET_OK,
            pressure,
            "Raw water pressure",
            "PRESSURE-SWITCH-G",
            "Raw water pressure present",
            true,
        ),
        (
            2,
            DIRTY,
            pressure,
            "Filter pressure drop high",
            "FILTER-DP-SWITCH",
            "Filter dirty",
            true,
        ),
        (
            3,
            UV_READY,
            dry,
            "UV lamp ready",
            "UV-READY-CONTACT",
            "UV lamp ready",
            uv,
        ),
        (
            4,
            TANK_OK,
            float,
            "Dosing tank level",
            "FLOAT-DOSING-TANK",
            "Dosing tank not empty",
            dosing,
        ),
        (
            20,
            REMOTE,
            dry,
            "Run command of the plant control",
            "BMS-RUN-CONTACT",
            "Run command of the plant control",
            true,
        ),
    ] {
        if !used {
            continue;
        }
        Rung::start(s, page, x)
            .field(
                s,
                side,
                FieldContact {
                    n,
                    symbol,
                    pins: contact,
                    what: what.into(),
                    article,
                },
            )
            .relay(s, relay);
        relay_device(s, relay, relay_text);
        x += match n {
            1 => 72.0,
            2 => 56.0,
            3 => 80.0,
            _ => 52.0,
        };
    }
    let remote = pins.no(REMOTE);
    Rung::start(s, page, 364.0)
        .no(s, pins, INLET_OK)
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
    relay_device(s, DEMAND, "Plant demand");
    s.device(
        s.tag("S90"),
        "Plant on, local".into(),
        Part::Article("SEL-22MM-HAND".into()),
    );
}

/// The sequence controller: its inputs along the top, one relay per output below.
fn controller_page(s: &mut Draft, uv: bool, dosing: bool, pins: &mut Pins) {
    let page = s.page("Filter sequence controller");
    let page = page.as_str();
    // Pin spacing of the controller symbol, and its height.
    const STEP: f64 = 12.0;
    const BOX: (f64, f64) = (296.0, 112.0);
    const HEIGHT: f64 = 32.0;
    let ctrl = s.sym(page, "iec/controllers/filter_backwash", BOX, s.tag("A1"));
    let w =
        |s: &mut Draft, a: &str, b: &str, via: &[(f64, f64)]| s.wire(page, a, b, 0.75, via, None);
    let (no, button, trip) = (
        "iec/contacts/no",
        "iec/operators/pushbutton_no",
        "iec/contacts/thermal_no",
    );
    for (m, (pin, contact, used)) in [
        ("A1", None, true),
        ("EN", Some((no, DEMAND)), true),
        ("DF", Some((no, DIRTY)), true),
        ("MB", Some((button, "S92")), true),
        ("UV", Some((no, UV_READY)), uv),
        ("TK", Some((no, TANK_OK)), dosing),
        ("TP", Some((trip, "Q11")), true),
        ("RS", Some((button, "S91")), true),
    ]
    .into_iter()
    .enumerate()
    {
        if !used {
            continue;
        }
        let x = 40.0 + 32.0 * m as f64;
        // The leads nest: the first input runs lowest, so no lead crosses another.
        let y = 104.0 - 6.0 * m as f64;
        let px = BOX.0 + STEP * m as f64;
        let f = s.feed(page, "+24V", (x, 24.0), false);
        let from = match contact {
            None => format!("{f}:1"),
            Some((symbol, tag)) => {
                let (a, b) = if symbol == no {
                    pins.no(tag)
                } else if symbol == trip {
                    ("97".to_owned(), "98".to_owned())
                } else {
                    ("13".to_owned(), "14".to_owned())
                };
                let c = s.sym(page, symbol, (x, 36.0), s.tag(tag));
                w(s, &format!("{f}:1"), &format!("{c}:{a}"), &[]);
                format!("{c}:{b}")
            }
        };
        w(s, &from, &format!("{ctrl}:{pin}"), &[(x, y), (px, y)]);
    }
    let bottom = BOX.1 + HEIGHT;
    let z = s.feed_dir(page, "0V", (BOX.0, bottom + 12.0), false, true);
    w(s, &format!("{ctrl}:A2"), &format!("{z}:1"), &[]);
    for (i, (pin, relay, what)) in OUTPUTS.iter().enumerate() {
        if (*pin == "LU" && !uv) || (*pin == "PD" && !dosing) {
            continue;
        }
        let cx = 40.0 + 32.0 * i as f64;
        let px = BOX.0 + STEP * (i + 1) as f64;
        let y = 172.0 + 7.0 * i as f64;
        let coil = s.sym(page, "iec/coils/relay", (cx, 228.0), s.tag(relay));
        w(
            s,
            &format!("{ctrl}:{pin}"),
            &format!("{coil}:A1"),
            &[(px, y), (cx, y)],
        );
        let z = s.feed_dir(page, "0V", (cx, 252.0), false, true);
        w(s, &format!("{coil}:A2"), &format!("{z}:1"), &[]);
        relay_device(s, relay, what);
    }
    // The fault lamp, clear of the output leads.
    Rung::start(s, page, 392.0).no(s, pins, "K87").load(
        s,
        "iec/signalling/lamp_red",
        "H90",
        ("X1", "X2"),
    );
    field::lamp_device(s, "H90", "Water treatment fault");
    for (tag, what) in [("S91", "Fault reset"), ("S92", "Start a backwash")] {
        s.device(
            s.tag(tag),
            what.into(),
            Part::Article("PB-22MM-RESET".into()),
        );
    }
}

/// The controller's terminals: which input senses what and which relay each output drives.
fn cog_toml() -> String {
    let mut t = String::from(
        "# Filter sequence controller: service, settling, backwash and rinse. Simulation aid.\n\
         [behavior]\nkind = \"plc_program\"\nprogram = \"filter-backwash.st\"\n\n[behavior.inputs]\n",
    );
    for (k, pin) in ["A1", "EN", "DF", "MB", "UV", "TK", "TP", "RS"]
        .iter()
        .enumerate()
    {
        t.push_str(&format!(
            "\"%IX0.{k}\" = {{ sense = \"powered\", terminals = [\"{pin}\", \"A2\"] }}\n"
        ));
    }
    t.push_str("\n[behavior.outputs]\n");
    for (k, (pin, _, _)) in OUTPUTS.iter().enumerate() {
        t.push_str(&format!(
            "\"%QX0.{k}\" = {{ action = \"switch_contacts\", pairs = [[\"A1\", \"{pin}\"]], rest = \"open\" }}\n"
        ));
    }
    t
}

/// The controller's program, with the times of this plant.
fn cog_st(input: &WaterTreatmentInput, uv: bool, dosing: bool) -> String {
    let seconds = |min: f64| (min * 60.0).round().max(1.0) as u32;
    // Without the part the plant leaves out, its signal counts as good.
    let uv_ready = if uv { "uv_ready" } else { "TRUE" };
    let tank_ok = if dosing { "tank_ok" } else { "TRUE" };
    format!(
        "(* Filter sequence: 0 off, 1 waiting for the UV lamp, 2 service, 3 settling, 4 backwash,\n   \
         5 rinse. A fault stays until the reset. Generated for this plant; simulation aid. *)\n\
PROGRAM FilterBackwash
VAR
    supply_ok     AT %IX0.0 : BOOL;
    run           AT %IX0.1 : BOOL;
    filter_dirty  AT %IX0.2 : BOOL;
    manual        AT %IX0.3 : BOOL;
    uv_ready      AT %IX0.4 : BOOL;
    tank_ok       AT %IX0.5 : BOOL;
    pump_trip     AT %IX0.6 : BOOL;
    reset         AT %IX0.7 : BOOL;
    service_valve AT %QX0.0 : BOOL;
    wash_valve    AT %QX0.1 : BOOL;
    rinse_valve   AT %QX0.2 : BOOL;
    wash_pump     AT %QX0.3 : BOOL;
    dosing        AT %QX0.4 : BOOL;
    uv_lamp       AT %QX0.5 : BOOL;
    fault         AT %QX0.6 : BOOL;
    state         : INT := 0;
    uv_fault      : BOOL := FALSE;
    wash_fault    : BOOL := FALSE;
    pump_fault    : BOOL := FALSE;
    t_uv          : TON;
    t_dirty       : TON;
    t_settle      : TON;
    t_wash        : TON;
    t_rinse       : TON;
END_VAR

IF reset THEN
    uv_fault := FALSE;
    wash_fault := FALSE;
    pump_fault := FALSE;
END_IF;
(* A tripped backwash pump is reported whenever it trips, not only during a wash. *)
IF pump_trip THEN
    pump_fault := TRUE;
END_IF;

t_uv(IN := state = 1 AND NOT {uv_ready}, PT := T#{UV_WARM_UP_S}s);
t_dirty(IN := state = 2 AND filter_dirty, PT := T#{DIRTY_S}s);
t_settle(IN := state = 3, PT := T#{SETTLE_S}s);
t_wash(IN := state = 4, PT := T#{wash}s);
t_rinse(IN := state = 5, PT := T#{rinse}s);

IF NOT supply_ok OR NOT run THEN
    state := 0;
ELSIF state = 0 THEN
    state := 1;
ELSIF state = 1 THEN
    IF t_uv.Q THEN
        uv_fault := TRUE;
    ELSIF {uv_ready} AND NOT uv_fault THEN
        state := 2;
    END_IF;
ELSIF state = 2 THEN
    IF NOT {uv_ready} THEN
        uv_fault := TRUE;
        state := 1;
    ELSIF NOT pump_fault AND (manual OR (t_dirty.Q AND NOT wash_fault)) THEN
        state := 3;
    END_IF;
ELSIF state = 3 THEN
    IF t_settle.Q THEN
        state := 4;
    END_IF;
ELSIF state = 4 THEN
    IF pump_trip THEN
        pump_fault := TRUE;
        state := 1;
    ELSIF t_wash.Q THEN
        state := 5;
    END_IF;
ELSIF t_rinse.Q THEN
    (* Still a high pressure drop with water flowing: the backwash did not clean the filter. *)
    wash_fault := filter_dirty;
    state := 1;
END_IF;

service_valve := state = 2;
wash_valve := state = 4;
rinse_valve := state = 5;
wash_pump := state = 4;
dosing := state = 2 AND {tank_ok};
uv_lamp := state > 0;
fault := uv_fault OR wash_fault OR pump_fault OR (state = 2 AND NOT {tank_ok});
END_PROGRAM
",
        wash = seconds(input.backwash_min),
        rinse = seconds(input.rinse_min),
    )
}
