//! The "Assembly heat" tab of the Calculations window (Check > Calculations):
//! the heat the devices, wiring and busbars of one enclosure give off, the
//! temperature rise that makes in the enclosure, and what a verification by
//! calculation can and cannot say about it (IEC 61439-1 clause 10.10 style).
//! Devices, losses, ratings and the enclosure size come from the project;
//! wiring and busbars are typed. The numbers come from
//! [`novo_thermal::assembly`]; this file only reads the project and draws.
//!
//! An estimate, never a certificate: the surface-factor method, an assumed
//! rise at the top, planning stand-ins for breakers without maker data.

use eframe::egui;
use novo_core::{Project, StructureId, SymbolRole};
use novo_layout::sizing::Installation;
use novo_thermal::assembly::{
    self, BusbarRun, ConductorRun, Device, Input, Report, Statements, Status, Surface, Verdict,
};

use crate::app::model_labels::{Model, badge};

/// Device or part property: temperature rise of the device's terminals at
/// the rated current at 35 °C, K (maker or test). Re-rates the device above
/// 35 °C ambient (clause 10.10.3.6).
pub(in crate::app) const TESTED_RISE_KEY: &str = "tested_rise_k";

/// What the user chooses; devices and sizes come from the project.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::app) struct AssemblyForm {
    pub enclosure: Option<StructureId>,
    pub ambient_c: f64,
    pub diversity: f64,
    pub top_factor: f64,
    /// Rated current of the assembly, A; 0 takes the largest device rating.
    pub rated_a: f64,
    pub touched: bool,
    /// 0 wall, 1 wall in a row, 2 free standing.
    pub installation: usize,
    pub stated: [bool; 5],
    /// Annex L group rated currents: incoming circuits (sum) and main busbars, A; 0 = not stated.
    pub incoming_a: f64,
    pub busbar_group_a: f64,
    /// Enclosure maker's loss capability for the single-compartment route:
    /// W at K air rise; 0 = route not used.
    pub cap_loss_w: f64,
    pub cap_rise_k: f64,
    pub with_bars: bool,
    pub bar_width_mm: f64,
    pub bar_thickness_mm: f64,
    pub bar_length_m: f64,
    pub bar_current_a: f64,
    pub bar_count: f64,
    /// Displacement factor k3 and tabulated current of the bar size, both
    /// read from the licensed annex table; 0 means not typed.
    pub bar_k3: f64,
    pub bar_table_a: f64,
    pub bar_derate: bool,
    /// Use the power wires the routing engine put in this cabinet's ducts.
    pub project_wires: bool,
    pub with_wires: bool,
    pub wire_length_m: f64,
    pub wire_section_mm2: f64,
    pub wire_current_a: f64,
    pub wire_count: f64,
    /// 30 °C current of the wire size from the installation tables; 0 = not typed.
    pub wire_i30_a: f64,
    pub wire_grouping: assembly::Grouping,
}

impl Default for AssemblyForm {
    fn default() -> Self {
        AssemblyForm {
            enclosure: None,
            ambient_c: 35.0,
            diversity: 1.0,
            top_factor: assembly::DEFAULT_TOP_FACTOR,
            rated_a: 0.0,
            touched: false,
            installation: 0,
            stated: [false; 5],
            incoming_a: 0.0,
            busbar_group_a: 0.0,
            cap_loss_w: 0.0,
            cap_rise_k: 30.0,
            with_bars: false,
            bar_width_mm: 50.0,
            bar_thickness_mm: 5.0,
            bar_length_m: 1.0,
            bar_current_a: 400.0,
            bar_count: 3.0,
            bar_k3: 0.0,
            bar_table_a: 0.0,
            bar_derate: false,
            project_wires: true,
            with_wires: false,
            wire_length_m: 20.0,
            wire_section_mm2: 2.5,
            wire_current_a: 10.0,
            wire_count: 3.0,
            wire_i30_a: 0.0,
            wire_grouping: assembly::Grouping::Trunking,
        }
    }
}

impl AssemblyForm {
    /// The values as `key=value;...`, kept beside a stored heat result so the
    /// result can be compared with the inputs as they stand later.
    pub(in crate::app) fn to_text(&self) -> String {
        let b = |v: bool| u8::from(v);
        let grouping = match self.wire_grouping {
            assembly::Grouping::Trunking => "trunking",
            assembly::Grouping::Touching => "touching",
            assembly::Grouping::Spaced => "spaced",
        };
        let st = self.stated.map(|v| b(v).to_string()).join("");
        [
            format!("enclosure={}", self.enclosure.map_or(0, |e| e.raw())),
            format!("ambient={}", self.ambient_c),
            format!("diversity={}", self.diversity),
            format!("top={}", self.top_factor),
            format!("rated={}", self.rated_a),
            format!("touched={}", b(self.touched)),
            format!("install={}", self.installation),
            format!("stated={st}"),
            format!("bars={}", b(self.with_bars)),
            format!("bar_w={}", self.bar_width_mm),
            format!("bar_t={}", self.bar_thickness_mm),
            format!("bar_l={}", self.bar_length_m),
            format!("bar_i={}", self.bar_current_a),
            format!("bar_n={}", self.bar_count),
            format!("bar_k3={}", self.bar_k3),
            format!("bar_tab={}", self.bar_table_a),
            format!("bar_der={}", b(self.bar_derate)),
            format!("wires={}", b(self.with_wires)),
            format!("wire_l={}", self.wire_length_m),
            format!("wire_s={}", self.wire_section_mm2),
            format!("wire_i={}", self.wire_current_a),
            format!("wire_n={}", self.wire_count),
            format!("wire_i30={}", self.wire_i30_a),
            format!("wire_g={grouping}"),
            format!("pwires={}", b(self.project_wires)),
            format!("in_grp={}", self.incoming_a),
            format!("bar_grp={}", self.busbar_group_a),
            format!("cap_w={}", self.cap_loss_w),
            format!("cap_k={}", self.cap_rise_k),
        ]
        .join(";")
    }

    /// Reads [`AssemblyForm::to_text`]; keys that are missing or unreadable
    /// keep their default.
    pub(in crate::app) fn from_text(text: &str) -> AssemblyForm {
        let mut f = AssemblyForm::default();
        for (k, v) in text.split(';').filter_map(|kv| kv.split_once('=')) {
            let num = v.parse::<f64>().ok().filter(|x| x.is_finite());
            let flag = v == "1";
            match (k, num) {
                ("enclosure", Some(n)) if n >= 1.0 => {
                    f.enclosure = Some(StructureId::from(n as u64));
                }
                ("ambient", Some(n)) => f.ambient_c = n,
                ("diversity", Some(n)) => f.diversity = n,
                ("top", Some(n)) => f.top_factor = n,
                ("rated", Some(n)) => f.rated_a = n,
                ("install", Some(n)) => f.installation = n as usize,
                ("bar_w", Some(n)) => f.bar_width_mm = n,
                ("bar_t", Some(n)) => f.bar_thickness_mm = n,
                ("bar_l", Some(n)) => f.bar_length_m = n,
                ("bar_i", Some(n)) => f.bar_current_a = n,
                ("bar_n", Some(n)) => f.bar_count = n,
                ("bar_k3", Some(n)) => f.bar_k3 = n,
                ("bar_tab", Some(n)) => f.bar_table_a = n,
                ("wire_l", Some(n)) => f.wire_length_m = n,
                ("wire_s", Some(n)) => f.wire_section_mm2 = n,
                ("wire_i", Some(n)) => f.wire_current_a = n,
                ("wire_n", Some(n)) => f.wire_count = n,
                ("wire_i30", Some(n)) => f.wire_i30_a = n,
                ("touched", _) => f.touched = flag,
                ("bars", _) => f.with_bars = flag,
                ("bar_der", _) => f.bar_derate = flag,
                ("wires", _) => f.with_wires = flag,
                ("pwires", _) => f.project_wires = flag,
                ("in_grp", Some(n)) => f.incoming_a = n,
                ("bar_grp", Some(n)) => f.busbar_group_a = n,
                ("cap_w", Some(n)) => f.cap_loss_w = n,
                ("cap_k", Some(n)) => f.cap_rise_k = n,
                ("stated", _) => {
                    for (i, c) in v.chars().take(f.stated.len()).enumerate() {
                        f.stated[i] = c == '1';
                    }
                }
                ("wire_g", _) => {
                    f.wire_grouping = match v {
                        "touching" => assembly::Grouping::Touching,
                        "spaced" => assembly::Grouping::Spaced,
                        _ => assembly::Grouping::Trunking,
                    };
                }
                _ => {}
            }
        }
        f
    }
}

/// Fingerprint of everything the calculation takes in: the complete input
/// (enclosure size and wall, devices with their losses, ratings and load
/// shares, wiring, busbars, statements, ambient, ...). FNV-1a over its debug
/// text, so any changed number changes it.
pub(in crate::app) fn input_hash(input: &Input) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in format!("{input:?}").bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// The fingerprint of the input the form builds from the project now, `None`
/// when none can be built (no enclosure, no plate, ...).
pub(in crate::app) fn current_hash(project: &Project, form: &AssemblyForm) -> Option<String> {
    build_input(project, form).ok().map(|i| input_hash(&i))
}

const GROUPINGS: [(assembly::Grouping, &str); 3] = [
    (assembly::Grouping::Trunking, "In trunking"),
    (assembly::Grouping::Touching, "Touching, free air"),
    (assembly::Grouping::Spaced, "Spaced"),
];

const INSTALLATIONS: [(usize, &str); 3] = [(0, "Wall"), (1, "Wall in a row"), (2, "Free standing")];

fn installation_of(i: usize) -> Installation {
    match i {
        1 => Installation::WallInRow,
        2 => Installation::FreeStanding,
        _ => Installation::Wall,
    }
}

/// Enclosures of the project with their tags.
pub(in crate::app) fn enclosures(project: &Project) -> Vec<(StructureId, String)> {
    project
        .structures()
        .filter(|s| s.enclosure)
        .map(|s| (s.id, s.tag.to_string()))
        .collect()
}

fn is_breaker_key(key: &str) -> bool {
    let name = key.rsplit('/').next().unwrap_or_default();
    key.contains("/protection/")
        && (name.starts_with("mcb")
            || name.starts_with("rcbo")
            || name.starts_with("motor_protection_breaker")
            || name.starts_with("motor_circuit_protector"))
}

/// The devices placed in an enclosure as heat sources.
pub(in crate::app) fn devices_of(project: &Project, enclosure: StructureId) -> Vec<Device> {
    let Some(layout) = novo_layout::model::load(project, enclosure) else {
        return Vec::new();
    };
    let breakers: std::collections::BTreeSet<u64> = project
        .symbols()
        .filter_map(|s| match s.role {
            SymbolRole::Device { device, .. } if is_breaker_key(s.symbol.0.as_str()) => {
                Some(device.raw())
            }
            _ => None,
        })
        .collect();
    let mut ids: Vec<u64> = layout.placements.iter().map(|p| p.id).collect();
    ids.sort_unstable();
    ids.dedup();
    let mut out = Vec::new();
    for id in ids {
        let did = novo_core::DeviceId::from(id);
        let Some(dev) = project.get::<novo_core::Device>(did) else {
            continue;
        };
        let mut d = Device::new(&dev.tag.to_string());
        d.rated_loss_w = novo_thermal::bridge::device_loss_w(project, dev);
        d.loss_is_estimate = novo_thermal::bridge::device_loss_estimated(project, dev);
        d.rated_current_a = project.rated_current_a(did);
        d.is_breaker = breakers.contains(&id);
        d.tested_rise_k = [&dev.properties]
            .into_iter()
            .chain(
                dev.parts
                    .iter()
                    .filter_map(|p| project.get::<novo_core::Part>(*p).map(|p| &p.properties)),
            )
            .find_map(|props| match props.get(TESTED_RISE_KEY) {
                Some(novo_core::Value::Float(f)) if f.is_finite() && *f > 0.0 => Some(*f),
                Some(novo_core::Value::Int(i)) if *i > 0 => Some(*i as f64),
                _ => None,
            });
        d.max_ambient_c = match dev
            .properties
            .get(novo_thermal::bridge::keys::MAX_AMBIENT_C)
        {
            Some(novo_core::Value::Float(f)) if f.is_finite() => Some(*f),
            Some(novo_core::Value::Int(i)) => Some(*i as f64),
            _ => None,
        };
        // The project's load factor is a share of the *loss*; the loss goes
        // with the current squared, so the current share is its square root.
        d.load_share = match dev.properties.get(novo_thermal::bridge::keys::LOAD_FACTOR) {
            Some(novo_core::Value::Float(f)) if f.is_finite() => Some(f.clamp(0.0, 1.0).sqrt()),
            Some(novo_core::Value::Int(i)) => Some((*i as f64).clamp(0.0, 1.0).sqrt()),
            _ => None,
        };
        out.push(d);
    }
    out
}

/// The verification input for the form, or why none can be built.
pub(in crate::app) fn build_input(project: &Project, form: &AssemblyForm) -> Result<Input, String> {
    let id = form
        .enclosure
        .or_else(|| enclosures(project).first().map(|e| e.0))
        .ok_or("The project has no enclosure")?;
    let opts = novo_thermal::bridge::BridgeOptions {
        installation: installation_of(form.installation),
        ..Default::default()
    };
    let bridge = novo_thermal::bridge::scenario_from_project(project, id, &opts)
        .map_err(|e| e.to_string())?;
    let e = &bridge.scenario.enclosure;
    let mut input = Input::new(e.width_mm, e.height_mm, e.depth_mm);
    input.wall = e.material;
    input.installation = installation_of(form.installation);
    input.ambient_c = form.ambient_c;
    input.diversity = form.diversity;
    input.top_factor = form.top_factor;
    input.surface = if form.touched {
        Surface::Touched
    } else {
        Surface::NotTouched
    };
    input.devices = devices_of(project, id);
    let largest = input
        .devices
        .iter()
        .filter_map(|d| d.rated_current_a)
        .fold(0.0_f64, f64::max);
    input.incoming_group_a = if form.incoming_a > 0.0 {
        vec![form.incoming_a]
    } else {
        Vec::new()
    };
    input.main_busbar_group_a = (form.busbar_group_a > 0.0).then_some(form.busbar_group_a);
    input.enclosure_capability = (form.cap_loss_w > 0.0 && form.cap_rise_k > 0.0)
        .then_some((form.cap_loss_w, form.cap_rise_k));
    input.rated_current_a = if form.rated_a > 0.0 {
        Some(form.rated_a)
    } else if largest > 0.0 {
        Some(largest)
    } else {
        None
    };
    input.statements = Statements {
        even_distribution: form.stated[0].then_some(true),
        air_circulation: form.stated[1].then_some(true),
        conductors_sized: form.stated[2].then_some(true),
        large_currents_laid_out: form.stated[3].then_some(true),
        partitions_open: form.stated[4].then_some(true),
    };
    if form.with_bars {
        input.busbars.push(BusbarRun {
            label: "Busbars (typed)".into(),
            bar: assembly::copper_bar(form.bar_width_mm, form.bar_thickness_mm, form.bar_length_m),
            current_a: form.bar_current_a,
            frequency_hz: 50.0,
            temperature_c: assembly::BUSBAR_TEMP_C,
            bars: form.bar_count.round().max(1.0) as u32,
            displacement_k3: (form.bar_k3 > 0.0).then_some(form.bar_k3),
            table_current_a: (form.bar_table_a > 0.0).then_some(form.bar_table_a),
            derate_orientation: form.bar_derate,
        });
    }
    let (bars, _) = crate::app::heat::busbars::cabinet_busbar_runs(project, id);
    input.busbars.extend(bars);
    if form.project_wires {
        let (runs, _) = crate::app::heat::wires::cabinet_wire_runs(project, id);
        input.conductors.extend(runs);
    }
    if form.with_wires {
        input.conductors.push(ConductorRun {
            label: "Wiring (typed)".into(),
            section_mm2: form.wire_section_mm2,
            length_m: form.wire_length_m,
            current_a: form.wire_current_a,
            conductors: form.wire_count.round().max(1.0) as u32,
            i30_a: (form.wire_i30_a > 0.0).then_some(form.wire_i30_a),
            grouping: form.wire_grouping,
        });
    }
    Ok(input)
}

const HELP: &str = "Estimate by calculation, not a certificate. Device losses are the maker's figures scaled with the load squared; a breaker without one gets a planning stand-in, other devices without one are listed as missing. Wiring and busbars are typed. The air rise uses the surface-factor method with an assumed top-to-mean factor. Tick a statement only when it is true for your layout.";

fn drag(
    ui: &mut egui::Ui,
    label: &str,
    v: &mut f64,
    range: std::ops::RangeInclusive<f64>,
    unit: &str,
) {
    ui.label(label);
    ui.add(
        novo_theme::kit::NumberField::new(v)
            .range(range)
            .unit(unit)
            .step(1.0),
    );
}

fn status_colour(s: Status) -> (&'static str, egui::Color32) {
    let p = crate::theme::ui_palette();
    match s {
        Status::Pass => ("Pass", p.success),
        Status::Fail => ("Fail", p.error),
        Status::NotStated => ("Open", p.warning),
    }
}

pub(in crate::app) fn verdict_colour(v: Verdict) -> egui::Color32 {
    let p = crate::theme::ui_palette();
    match v {
        Verdict::VerifiedByCalculation => p.success,
        Verdict::Fails => p.error,
        Verdict::Incomplete => p.warning,
    }
}

pub(in crate::app) fn tab(
    ui: &mut egui::Ui,
    project: &Project,
    form: &mut AssemblyForm,
    copy: &mut Option<String>,
) {
    let list = enclosures(project);
    if form
        .enclosure
        .is_none_or(|id| !list.iter().any(|e| e.0 == id))
    {
        form.enclosure = list.first().map(|e| e.0);
    }
    ui.horizontal(|ui| {
        ui.label("Assembly heat");
        badge(ui, Model::Heat);
        crate::app::dialog_ui::help(ui, HELP);
    });
    if list.is_empty() {
        ui.label("The project has no enclosure.");
        return;
    }
    let unconfirmed = novo_checks::assembly::analysis::unconfirmed_loss_devices(project);
    if unconfirmed > 0 {
        ui.weak(format!(
            "{unconfirmed} devices take their loss from figures that are not confirmed: \
             no second reader has checked them."
        ));
    }
    let choices: Vec<(Option<StructureId>, String)> = list
        .iter()
        .map(|(id, tag)| (Some(*id), tag.clone()))
        .collect();
    egui::Grid::new("assembly_heat_form")
        .num_columns(4)
        .show(ui, |ui| {
            ui.label("Enclosure");
            novo_theme::kit::dropdown_of(
                ui,
                "assembly_heat_enclosure",
                &mut form.enclosure,
                &choices,
            );
            ui.label("Installation");
            novo_theme::kit::dropdown_of(
                ui,
                "assembly_heat_install",
                &mut form.installation,
                &INSTALLATIONS,
            );
            ui.end_row();
            drag(ui, "Ambient", &mut form.ambient_c, -20.0..=60.0, " °C");
            drag(ui, "Diversity", &mut form.diversity, 0.1..=1.0, "");
            ui.end_row();
            drag(
                ui,
                "Assembly rating (0 = largest device)",
                &mut form.rated_a,
                0.0..=10000.0,
                " A",
            );
            drag(
                ui,
                "Top-to-mean factor",
                &mut form.top_factor,
                1.0..=2.0,
                "",
            );
            ui.end_row();
        });
    ui.horizontal(|ui| {
        ui.checkbox(&mut form.touched, "Surface is touched in service");
        ui.checkbox(&mut form.with_bars, "Add busbars");
        ui.checkbox(&mut form.project_wires, "Wires from the project");
        ui.checkbox(&mut form.with_wires, "Add wiring");
    });
    if form.with_bars {
        egui::Grid::new("assembly_heat_bars")
            .num_columns(6)
            .show(ui, |ui| {
                drag(ui, "Width", &mut form.bar_width_mm, 5.0..=300.0, " mm");
                drag(
                    ui,
                    "Thickness",
                    &mut form.bar_thickness_mm,
                    1.0..=50.0,
                    " mm",
                );
                drag(ui, "Length", &mut form.bar_length_m, 0.1..=20.0, " m");
                ui.end_row();
                drag(ui, "Current", &mut form.bar_current_a, 0.0..=10000.0, " A");
                drag(ui, "Bars", &mut form.bar_count, 1.0..=4.0, "");
                ui.end_row();
                drag(ui, "k3 (annex table)", &mut form.bar_k3, 0.0..=3.0, "");
                drag(
                    ui,
                    "Table current",
                    &mut form.bar_table_a,
                    0.0..=10000.0,
                    " A",
                );
                ui.checkbox(&mut form.bar_derate, "Large face horizontal");
                ui.end_row();
            });
    }
    if form.with_wires {
        egui::Grid::new("assembly_heat_wires")
            .num_columns(6)
            .show(ui, |ui| {
                drag(
                    ui,
                    "Total length",
                    &mut form.wire_length_m,
                    0.1..=2000.0,
                    " m",
                );
                drag(
                    ui,
                    "Section",
                    &mut form.wire_section_mm2,
                    0.5..=300.0,
                    " mm²",
                );
                drag(ui, "Current", &mut form.wire_current_a, 0.0..=1000.0, " A");
                ui.end_row();
                drag(ui, "Conductors", &mut form.wire_count, 1.0..=100.0, "");
                drag(ui, "I30 (table)", &mut form.wire_i30_a, 0.0..=1000.0, " A");
                novo_theme::kit::dropdown_of(
                    ui,
                    "assembly_heat_grouping",
                    &mut form.wire_grouping,
                    &GROUPINGS,
                );
                ui.end_row();
            });
    }
    egui::CollapsingHeader::new("Group currents and single compartment route")
        .id_salt("assembly_heat_annex_l")
        .default_open(false)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                drag(
                    ui,
                    "Incoming groups",
                    &mut form.incoming_a,
                    0.0..=10000.0,
                    " A",
                );
                drag(
                    ui,
                    "Main bars group",
                    &mut form.busbar_group_a,
                    0.0..=10000.0,
                    " A",
                );
                drag(
                    ui,
                    "Enclosure dissipates",
                    &mut form.cap_loss_w,
                    0.0..=5000.0,
                    " W",
                );
                drag(ui, "at air rise", &mut form.cap_rise_k, 1.0..=60.0, " K");
            });
        });
    ui.label("Stated true for this layout:");
    ui.horizontal_wrapped(|ui| {
        for (i, name) in [
            "Heat evenly spread",
            "Air circulates freely",
            "Conductors sized",
            "Currents above 200 A laid out",
            "Horizontal partitions half open or none",
        ]
        .into_iter()
        .enumerate()
        {
            ui.checkbox(&mut form.stated[i], name);
        }
    });
    ui.separator();
    let input = match build_input(project, form) {
        Ok(i) => i,
        Err(e) => {
            ui.colored_label(crate::theme::ui_palette().warning, e);
            return;
        }
    };
    let r = assembly::verify(&input);
    show(ui, &input, &r, copy);
}

fn show(ui: &mut egui::Ui, input: &Input, r: &Report, copy: &mut Option<String>) {
    ui.horizontal(|ui| {
        ui.colored_label(verdict_colour(r.verdict), r.verdict.label());
        if ui.button("Copy assembly heat result").clicked() {
            *copy = Some(assembly::report_text(input, r));
        }
    });
    ui.label(format!(
        "Total {:.0} W: devices {:.0}, wiring {:.0}, busbars {:.0}. Air rise {:.1} K mean, {:.1} K at the top ({:.0} °C), shell surface {:.1} K (estimate).",
        r.total_w, r.devices_w, r.conductors_w, r.busbars_w, r.rise_mean_k, r.rise_top_k, r.air_top_c, r.surface_rise_k
    ));
    ui.label(format!(
        "The shell can give off about {:.0} W before the weakest device's air limit.",
        r.allowed_loss_w
    ));
    egui::Grid::new("assembly_heat_lines")
        .striped(true)
        .show(ui, |ui| {
            for l in &r.lines {
                ui.label(&l.label);
                ui.label(format!("{:.1} W", l.loss_w));
                ui.label(l.source.label());
                ui.end_row();
            }
        });
    ui.separator();
    for c in &r.checks {
        let (word, colour) = status_colour(c.status);
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(colour, word);
            ui.label(format!("{}: {}", c.label, c.detail));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breaker_keys_are_recognised() {
        assert!(is_breaker_key("iec/protection/mcb_3p"));
        assert!(!is_breaker_key("iec/contactors/main_3p"));
    }

    #[test]
    fn an_empty_project_has_no_enclosure_to_verify() {
        let p = Project::new("t");
        assert!(enclosures(&p).is_empty());
        assert!(build_input(&p, &AssemblyForm::default()).is_err());
    }
}
