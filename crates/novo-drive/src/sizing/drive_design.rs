//! Electrical feeder design of one motor drive: protection setting and type, contactors, frequency
//! drive, brake module and temperature monitoring.
//!
//! Every value in the result carries its [`Basis`] and a reason, so a report can show where it came
//! from. All factors are plain data in [`RuleSet`] (defaults are adjustable starting values, not
//! norm values), and the part rows come from the caller's catalogue. A calculation
//! aid, not a design approval.

/// What a drive is used for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    BridgeTravel,
    CrabTravel,
    Hoist,
}

/// How the motors of the drive are controlled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DriveKind {
    OneSpeed,
    /// Pole-changing motor. `separate_windings` is true for two windings (for example 8/2, 12/2)
    /// and false for one winding switched at the star point (Dahlander).
    TwoSpeed {
        separate_windings: bool,
    },
    FrequencyDrive,
}

/// Rotor type, which decides whether a brake rectifier is needed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rotor {
    /// Conical rotor: the brake is released by the motor field, no rectifier.
    Conical,
    Cylindrical,
}

/// Where a value comes from. `Fixed` always wins over the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Basis {
    Chosen,
    Catalogue,
    Derived,
    Calculated,
    /// A fixed engineering rule for this configuration (always wins).
    Fixed,
    ToCheck,
}

/// One designed value with its basis.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub key: &'static str,
    pub text: String,
    pub number: Option<f64>,
    pub basis: Basis,
    pub reason: String,
    /// The table row the value was taken from (article and where its numbers come from); `None`
    /// for a calculated value or a row of a generic ladder.
    pub source: Option<String>,
}

/// Result of [`drive_design`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Decision {
    pub items: Vec<Item>,
}

impl Decision {
    pub fn get(&self, key: &str) -> Option<&Item> {
        self.items.iter().find(|i| i.key == key)
    }
    pub fn to_check(&self) -> impl Iterator<Item = &Item> {
        self.items.iter().filter(|i| i.basis == Basis::ToCheck)
    }
    fn push(
        &mut self,
        key: &'static str,
        text: impl Into<String>,
        number: Option<f64>,
        basis: Basis,
        reason: impl Into<String>,
    ) {
        self.items.push(Item {
            key,
            text: text.into(),
            number,
            basis,
            reason: reason.into(),
            source: None,
        });
    }

    /// Records the table row of the item pushed last. A value from a row with a source is a
    /// catalogue value ([`Basis::Catalogue`]); a generic ladder row stays derived.
    fn tag_row(&mut self, source: &Option<String>) {
        if let (Some(src), Some(i)) = (source, self.items.last_mut()) {
            i.source = Some(src.clone());
            if i.basis == Basis::Derived {
                i.basis = Basis::Catalogue;
            }
        }
    }
}

/// Factors, floors and thresholds. Names the factor in every reason line.
#[derive(Debug, Clone, PartialEq)]
pub struct RuleSet {
    /// Breaker setting as a multiple of the summed rated currents, per role.
    pub protection_factor_bridge: f64,
    pub protection_factor_crab: f64,
    pub protection_factor_hoist: f64,
    pub contactor_factor_bridge: f64,
    pub contactor_factor_crab: f64,
    pub contactor_factor_hoist: f64,
    pub contactor_min_a: f64,
    pub drive_factor: f64,
    pub line_contactor_min_a: f64,
    /// Small-frame breakers are used up to this setting (rows that state a frame).
    pub small_frame_max_a: f64,
    /// Large-frame breakers are used from this setting when preferred.
    pub large_frame_min_a: f64,
    /// Above this setting no breaker type is chosen.
    pub no_type_above_a: f64,
    /// Supply voltage used for the drive input current check.
    pub line_voltage_v: f64,
    /// Generic breaker ladder (rated currents) used when the parts files have no rows.
    pub ladder_breaker_a: Vec<f64>,
    /// A ladder breaker covers settings from `ladder_setting_low x In` up to `In`.
    pub ladder_setting_low: f64,
    pub ladder_contactor_ac3_a: Vec<f64>,
    /// External device load: `I = P / (sqrt3 x 400 V x k)`.
    pub external_k: f64,
    /// 230 V socket via own transformer: `I = P / (230 V x k)`.
    pub transformer_k: f64,
    pub transformer_primary_factor: f64,
    /// `[breaker A up to and including, wire mm2]`.
    pub wire_by_breaker: Vec<(f64, f64)>,
    /// Largest voltage drop of one cable at the load current, in percent of the line voltage. Our
    /// own planning limit: a supply cable and a motion's cable each stay below it.
    pub drop_limit_percent: f64,
    /// Copper at working temperature, ohm mm2 per metre (planning value).
    pub resistivity_ohm_mm2_per_m: f64,
    /// Power factor of the load for the drop (planning value).
    pub drop_power_factor: f64,
    /// Standard wire sections, ascending, from which the drop picks the next one up.
    pub section_ladder_mm2: Vec<f64>,
}

impl Default for RuleSet {
    fn default() -> Self {
        Self {
            protection_factor_bridge: 1.0,
            protection_factor_crab: 1.0,
            protection_factor_hoist: 1.0,
            contactor_factor_bridge: 2.5,
            contactor_factor_crab: 2.5,
            contactor_factor_hoist: 1.5,
            contactor_min_a: 12.0,
            drive_factor: 2.0,
            line_contactor_min_a: 9.0,
            small_frame_max_a: 32.0,
            large_frame_min_a: 9.0,
            no_type_above_a: 160.0,
            line_voltage_v: 380.0,
            ladder_breaker_a: vec![
                0.16, 0.25, 0.4, 0.63, 1.0, 1.6, 2.5, 4.0, 6.3, 10.0, 16.0, 25.0, 40.0, 63.0, 80.0,
                100.0, 125.0, 160.0,
            ],
            ladder_setting_low: 0.63,
            ladder_contactor_ac3_a: vec![
                9.0, 12.0, 16.0, 25.0, 32.0, 40.0, 63.0, 80.0, 100.0, 125.0, 160.0, 200.0, 250.0,
                315.0, 400.0, 630.0, 800.0,
            ],
            external_k: 0.55,
            transformer_k: 0.55,
            transformer_primary_factor: 1.2,
            wire_by_breaker: vec![
                (10.0, 1.5),
                (16.0, 2.5),
                (25.0, 4.0),
                (32.0, 6.0),
                (40.0, 10.0),
                (50.0, 16.0),
                (63.0, 25.0),
                (80.0, 35.0),
                (100.0, 35.0),
                (125.0, 50.0),
                (160.0, 70.0),
                (200.0, 95.0),
                (250.0, 120.0),
            ],
            drop_limit_percent: 2.5,
            resistivity_ohm_mm2_per_m: 1.0 / 48.0,
            drop_power_factor: 0.8,
            section_ladder_mm2: vec![
                1.5, 2.5, 4.0, 6.0, 10.0, 16.0, 25.0, 35.0, 50.0, 70.0, 95.0, 120.0, 150.0, 185.0,
                240.0, 300.0,
            ],
        }
    }
}

impl RuleSet {
    fn protection_factor(&self, role: Role) -> f64 {
        match role {
            Role::BridgeTravel => self.protection_factor_bridge,
            Role::CrabTravel => self.protection_factor_crab,
            Role::Hoist => self.protection_factor_hoist,
        }
    }
}

/// Motor data needed for the design (per motor).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotorData {
    /// Rated current of the fast (or only) winding, in A.
    pub current_fast_a: f64,
    /// Rated current of the slow winding of a pole-changing motor, in A.
    pub current_slow_a: Option<f64>,
    pub rotor: Rotor,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BreakerRow {
    pub name: String,
    pub range_min_a: f64,
    pub range_max_a: f64,
    /// `None` when the row does not state a frame size (generic ladder rows).
    pub large_frame: Option<bool>,
    /// Where the row's numbers come from (maker document); `None` for a generic ladder row.
    pub source: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContactorRow {
    pub name: String,
    pub ac3_a: f64,
    pub source: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DriveRow {
    pub name: String,
    pub rated_output_a: f64,
    /// Maximum input current at the rule set's line voltage, in A.
    pub max_input_a: f64,
    pub source: Option<String>,
}

/// Part rows the design picks from. Sorted order is not required.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Catalogue {
    pub breakers: Vec<BreakerRow>,
    pub contactors: Vec<ContactorRow>,
    pub drives: Vec<DriveRow>,
}

impl Catalogue {
    /// Breakers and contactors from the generic ladders of the rule set (no drives).
    pub fn from_ladders(rules: &RuleSet) -> Self {
        Self {
            breakers: rules
                .ladder_breaker_a
                .iter()
                .map(|&i| BreakerRow {
                    name: format!("In {i} A"),
                    range_min_a: rules.ladder_setting_low * i,
                    range_max_a: i,
                    large_frame: None,
                    source: None,
                })
                .collect(),
            contactors: rules
                .ladder_contactor_ac3_a
                .iter()
                .map(|&a| ContactorRow {
                    name: format!("{a} A"),
                    ac3_a: a,
                    source: None,
                })
                .collect(),
            drives: Vec::new(),
        }
    }
}

/// Which brake rectifier module a cylindrical-rotor motor gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrakeModuleKind {
    /// DC-side fast switch-off, for pole-changing mains-fed motors.
    CombinedFastSwitchOff,
    /// Normal half-wave excitation, for single speed.
    HalfWave,
    /// Fast three-phase excitation, for large motors.
    FastThreePhase,
    /// Controlled from a system or a drive (24 V).
    Controlled24V,
}

/// Errors of [`drive_design`].
#[derive(Debug, Clone, PartialEq)]
pub enum DesignError {
    /// Motor count is zero.
    NoMotors,
    /// A rated current is zero, negative or not a number: never copied from another motor.
    UnknownMotorCurrent,
}

impl std::fmt::Display for DesignError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoMotors => write!(f, "motor count must be at least 1"),
            Self::UnknownMotorCurrent => write!(f, "rated current of the motor is unknown"),
        }
    }
}

impl std::error::Error for DesignError {}

/// Input of [`drive_design`].
#[derive(Debug, Clone, PartialEq)]
pub struct DriveInput {
    pub role: Role,
    pub kind: DriveKind,
    pub motor: MotorData,
    pub count: u32,
    /// Prefer large-frame breakers (drive feeds and hoists).
    pub prefer_large_frame: bool,
    /// The hoist brings its own controller and monitoring (feed only).
    pub own_controller: bool,
    /// Override of the brake module kind (default follows the rotor and the drive kind).
    pub brake_module: Option<BrakeModuleKind>,
    /// Optional fixed rows: `(key, text)` that replace the calculated item and win.
    pub fixed: Vec<(&'static str, String)>,
}

fn current_per_motor(m: &MotorData) -> f64 {
    // With two windings the slow winding can draw the most, so take the larger current.
    m.current_slow_a
        .map_or(m.current_fast_a, |s| s.max(m.current_fast_a))
}

fn smallest_at_least<T, F: Fn(&T) -> f64>(rows: &[T], need: f64, f: F) -> Option<&T> {
    rows.iter()
        .filter(|r| f(r) >= need)
        .min_by(|a, b| f(a).partial_cmp(&f(b)).unwrap_or(std::cmp::Ordering::Equal))
}

/// Picks the smallest breaker whose range contains `setting`. With `prefer_large` set, rows that
/// state a frame size are first filtered to the preferred frame; a row of the other frame is
/// returned with `false` (the caller marks it "to check").
fn pick_breaker<'a>(
    setting: f64,
    prefer_large: bool,
    rules: &RuleSet,
    cat: &'a Catalogue,
) -> Option<(&'a BreakerRow, bool)> {
    let fits = |b: &&BreakerRow| b.range_min_a <= setting && setting <= b.range_max_a;
    let frame_ok = |b: &&BreakerRow| match b.large_frame {
        None => true,
        Some(true) => prefer_large && setting >= rules.large_frame_min_a,
        Some(false) => !prefer_large && setting <= rules.small_frame_max_a,
    };
    let smallest = |only_frame: bool| {
        cat.breakers
            .iter()
            .filter(fits)
            .filter(|b| !only_frame || frame_ok(b))
            .min_by(|a, b| {
                a.range_max_a
                    .partial_cmp(&b.range_max_a)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    };
    smallest(true)
        .map(|b| (b, true))
        .or_else(|| smallest(false).map(|b| (b, false)))
}

fn push_breaker(
    d: &mut Decision,
    key: &'static str,
    setting: f64,
    prefer_large: bool,
    rules: &RuleSet,
    cat: &Catalogue,
) {
    if setting > rules.no_type_above_a {
        d.push(
            key,
            "only the current",
            None,
            Basis::ToCheck,
            format!("setting above {} A: no type chosen", rules.no_type_above_a),
        );
        return;
    }
    match pick_breaker(setting, prefer_large, rules, cat) {
        Some((b, true)) => {
            d.push(
                key,
                b.name.clone(),
                Some(b.range_max_a),
                Basis::Derived,
                "smallest breaker (of the preferred frame) whose range contains the setting",
            );
            d.tag_row(&b.source);
        }
        Some((b, false)) => d.push(
            key,
            b.name.clone(),
            Some(b.range_max_a),
            Basis::ToCheck,
            "no breaker of the preferred frame fits; this one is of the other frame size",
        ),
        None => d.push(
            key,
            "none in catalogue",
            None,
            Basis::ToCheck,
            "no breaker range contains the setting",
        ),
    }
}

/// Designs the feeder of one drive. See the module doc and each item's `reason`.
pub fn drive_design(
    input: &DriveInput,
    rules: &RuleSet,
    cat: &Catalogue,
) -> Result<Decision, DesignError> {
    if input.count == 0 {
        return Err(DesignError::NoMotors);
    }
    let m = &input.motor;
    let known = |a: f64| a.is_finite() && a > 0.0;
    if !known(m.current_fast_a) || m.current_slow_a.is_some_and(|s| !known(s)) {
        return Err(DesignError::UnknownMotorCurrent);
    }
    let mut d = Decision::default();
    let n = f64::from(input.count);

    if input.kind == DriveKind::FrequencyDrive {
        design_frequency(input, rules, cat, n, &mut d);
    } else {
        design_direct(input, rules, cat, n, &mut d);
    }

    // Wire section of the motion's power wires and motor cable, from the protection setting.
    let protected = d
        .get("protection_setting_a")
        .or_else(|| d.get("feed_breaker_setting_a"))
        .and_then(|i| i.number);
    if let Some(a) = protected {
        match rules.wire_by_breaker.iter().find(|(up_to, _)| a <= *up_to) {
            Some((_, mm2)) => d.push(
                "wire_mm2",
                format!("{mm2} mm2"),
                Some(*mm2),
                Basis::Derived,
                format!(
                    "our estimate: smallest section of the wire table for the {a:.2} A protection setting; drop over the real cable length is not judged"
                ),
            ),
            None => d.push(
                "wire_mm2",
                "choose outside the table",
                None,
                Basis::ToCheck,
                "protection setting above the wire table",
            ),
        }
    }

    // Brake module (per motor).
    let kind = input.brake_module;
    let (text, why): (&str, &str) = if input.own_controller {
        ("inside the hoist", "brake module comes with the hoist")
    } else if input.kind == DriveKind::FrequencyDrive {
        (
            "brake contactor",
            "drive-fed: brake fed separately, switched by the drive's brake relay output",
        )
    } else if m.rotor == Rotor::Conical {
        ("none", "conical rotor: brake released by the motor field")
    } else {
        match kind {
            Some(BrakeModuleKind::FastThreePhase) => (
                "fast three-phase module",
                "fast three-phase excitation, one per motor (large motors)",
            ),
            Some(BrakeModuleKind::Controlled24V) => (
                "24 V controlled module",
                "controlled from a system or a drive, one per motor",
            ),
            Some(BrakeModuleKind::HalfWave) => (
                "half-wave module",
                "normal half-wave excitation, one per motor",
            ),
            Some(BrakeModuleKind::CombinedFastSwitchOff) => (
                "combined module, DC-side fast switch-off",
                "one per motor, pole-changing mains-fed motor",
            ),
            None => match input.kind {
                DriveKind::TwoSpeed { .. } => (
                    "combined module, DC-side fast switch-off",
                    "one per motor, pole-changing mains-fed motor",
                ),
                _ => ("half-wave module", "one per motor, single speed"),
            },
        }
    };
    d.push("brake_module", text, None, Basis::Derived, why);
    let per_motor = !matches!(text, "none" | "inside the hoist" | "brake contactor");
    if per_motor {
        d.push(
            "brake_module_count",
            input.count.to_string(),
            Some(n),
            Basis::Derived,
            "one per motor",
        );
    }

    // Temperature monitoring.
    if input.own_controller {
        d.push(
            "temperature_monitoring",
            "inside the hoist",
            None,
            Basis::Derived,
            "hoist with its own controller",
        );
    } else {
        d.push(
            "temperature_monitoring",
            "one PTC relay with phase monitoring, PTCs of all motors in series",
            Some(n),
            Basis::Derived,
            "one relay per drive (value = PTCs in series); no breaker per motor when PTC monitoring is present",
        );
    }

    // Fixed rows win.
    for (key, text) in &input.fixed {
        if let Some(i) = d.items.iter_mut().find(|i| i.key == *key) {
            i.text = text.clone();
            i.number = None;
            i.basis = Basis::Fixed;
            i.reason = "fixed rule for this configuration".into();
        }
    }
    Ok(d)
}

fn design_direct(input: &DriveInput, rules: &RuleSet, cat: &Catalogue, n: f64, d: &mut Decision) {
    let sum = n * current_per_motor(&input.motor);
    let factor_p = rules.protection_factor(input.role);
    let setting = factor_p * sum;
    d.push(
        "protection_setting_a",
        format!("{setting:.2} A"),
        Some(setting),
        Basis::Calculated,
        format!("factor {factor_p} x summed rated current {sum:.2} A"),
    );
    push_breaker(
        d,
        "protection_type",
        setting,
        input.prefer_large_frame,
        rules,
        cat,
    );

    // Contactors. The size follows the fast winding current (the slow winding only matters for
    // the breaker setting).
    let factor = match input.role {
        Role::BridgeTravel => rules.contactor_factor_bridge,
        Role::CrabTravel => rules.contactor_factor_crab,
        Role::Hoist => rules.contactor_factor_hoist,
    };
    let need = (factor * n * input.motor.current_fast_a).max(rules.contactor_min_a);
    match smallest_at_least(&cat.contactors, need, |c| c.ac3_a) {
        Some(c) => {
            d.push(
                "contactor",
                c.name.clone(),
                Some(c.ac3_a),
                Basis::Derived,
                format!(
                    "AC-3 >= {need:.2} A (factor {factor} x {n} x fast current, floor {} A)",
                    rules.contactor_min_a
                ),
            );
            d.tag_row(&c.source);
        }
        None => d.push(
            "contactor",
            "choose outside the table",
            Some(need),
            Basis::ToCheck,
            format!("needs AC-3 >= {need:.2} A"),
        ),
    }
    let two_speed_hoist =
        matches!(input.kind, DriveKind::TwoSpeed { .. }) && input.role == Role::Hoist;
    let single_winding_travel = input.kind
        == (DriveKind::TwoSpeed {
            separate_windings: false,
        })
        && input.role != Role::Hoist;
    if single_winding_travel {
        // Direction pair, fast and star-point contactors follow the fast group size above; the
        // slow (delta) contactor carries the slow current only.
        if let Some(slow) = input.motor.current_slow_a {
            let slow_need = (n * slow).max(rules.contactor_min_a);
            match smallest_at_least(&cat.contactors, slow_need, |c| c.ac3_a) {
                Some(c) => {
                    d.push(
                        "contactor_slow",
                        c.name.clone(),
                        Some(c.ac3_a),
                        Basis::Derived,
                        format!(
                            "AC-3 >= {slow_need:.2} A (count x slow current, floor {} A)",
                            rules.contactor_min_a
                        ),
                    );
                    d.tag_row(&c.source);
                }
                None => d.push(
                    "contactor_slow",
                    "choose outside the table",
                    Some(slow_need),
                    Basis::ToCheck,
                    format!("needs AC-3 >= {slow_need:.2} A"),
                ),
            }
        }
        if let Some(c) = d.get("contactor").cloned() {
            d.push(
                "contactor_star_point",
                c.text,
                c.number,
                c.basis,
                "same size as the fast group (count x fast current x factor)",
            );
        }
    }
    if two_speed_hoist && let Some(slow) = input.motor.current_slow_a {
        // One small contactor for the slow winding, three large ones for the fast winding.
        let small_need = (n * slow).max(rules.contactor_min_a);
        match smallest_at_least(&cat.contactors, small_need, |c| c.ac3_a) {
            Some(c) => {
                d.push(
                    "contactor_small",
                    c.name.clone(),
                    Some(c.ac3_a),
                    Basis::Derived,
                    format!(
                        "AC-3 >= {small_need:.2} A (count x slow current, floor {} A)",
                        rules.contactor_min_a
                    ),
                );
                d.tag_row(&c.source);
            }
            None => d.push(
                "contactor_small",
                "choose outside the table",
                Some(small_need),
                Basis::ToCheck,
                format!("needs AC-3 >= {small_need:.2} A"),
            ),
        }
    }
    let set = match (input.kind, input.role) {
        (DriveKind::OneSpeed, _) => "2 direction contactors",
        (
            DriveKind::TwoSpeed {
                separate_windings: false,
            },
            Role::Hoist,
        ) => "1 small + 3 large contactors",
        (
            DriveKind::TwoSpeed {
                separate_windings: false,
            },
            _,
        ) => "2 direction + slow (delta) + fast (double star) + star-point contactors",
        (
            DriveKind::TwoSpeed {
                separate_windings: true,
            },
            Role::Hoist,
        ) => "1 small (slow winding) + 3 large contactors",
        (
            DriveKind::TwoSpeed {
                separate_windings: true,
            },
            _,
        ) => "direction pair + slow and fast contactors, no star-point contactor",
        (DriveKind::FrequencyDrive, _) => "none, drive output",
    };
    d.push(
        "contactor_set",
        set,
        None,
        Basis::Derived,
        "by drive kind and winding layout",
    );
}

fn design_frequency(
    input: &DriveInput,
    rules: &RuleSet,
    cat: &Catalogue,
    n: f64,
    d: &mut Decision,
) {
    let sum = n * input.motor.current_fast_a;
    let need = rules.drive_factor * sum;
    // One drive, else split over k drives where k divides the motor count.
    let mut chosen: Option<(u32, &DriveRow)> = None;
    for k in 1..=input.count {
        if !input.count.is_multiple_of(k) {
            continue;
        }
        let per = need / f64::from(k);
        if let Some(r) = smallest_at_least(&cat.drives, per, |r| r.rated_output_a) {
            chosen = Some((k, r));
            break;
        }
    }
    let Some((k, r)) = chosen else {
        d.push(
            "drive",
            "choose outside the table",
            Some(need),
            Basis::ToCheck,
            format!("no drive with output >= {need:.2} A, also not when split"),
        );
        return;
    };
    let (basis, why) = if k == 1 {
        (Basis::Derived, "one drive for all motors".to_string())
    } else {
        (
            Basis::ToCheck,
            format!("split over {k} drives (k divides the motor count): review the split"),
        )
    };
    d.push("drive_count", k.to_string(), Some(f64::from(k)), basis, why);
    d.push(
        "drive",
        r.name.clone(),
        Some(r.rated_output_a),
        basis,
        format!(
            "output >= {:.2} A (factor {} x summed rated current / {k})",
            need / f64::from(k),
            rules.drive_factor
        ),
    );
    if basis == Basis::Derived {
        d.tag_row(&r.source);
    } else if let Some(i) = d.items.last_mut() {
        i.source.clone_from(&r.source);
    }
    let line_need = r.max_input_a.max(rules.line_contactor_min_a);
    match smallest_at_least(&cat.contactors, line_need, |c| c.ac3_a) {
        Some(c) => {
            d.push(
                "line_contactor",
                c.name.clone(),
                Some(c.ac3_a),
                Basis::Derived,
                format!(
                    "AC-3 >= drive input current {:.2} A at {} V, floor {} A",
                    r.max_input_a, rules.line_voltage_v, rules.line_contactor_min_a
                ),
            );
            d.tag_row(&c.source);
        }
        None => d.push(
            "line_contactor",
            "choose outside the table",
            Some(line_need),
            Basis::ToCheck,
            "no contactor large enough",
        ),
    }
    d.push(
        "feed_breaker_setting_a",
        format!("{:.2} A", r.max_input_a),
        Some(r.max_input_a),
        Basis::Calculated,
        "setting = drive input current",
    );
    push_breaker(d, "feed_breaker_type", r.max_input_a, true, rules, cat);
}

/// The supply side of a crane: the incoming wires, main switch, main contactor and distribution
/// carry every motion at once, so they follow the sum of the motions' protection settings (our
/// estimate: no diversity is assumed).
pub fn supply_design(settings_a: &[f64], cable_m: f64, rules: &RuleSet) -> Decision {
    let mut d = Decision::default();
    let sum: f64 = settings_a.iter().sum();
    d.push(
        "supply_current_a",
        format!("{sum:.2} A"),
        Some(sum),
        Basis::Calculated,
        "sum of the protection settings of all motions, no diversity",
    );
    match rules.wire_by_breaker.iter().find(|(up_to, _)| sum <= *up_to) {
        Some((_, mm2)) => d.push(
            "wire_mm2",
            format!("{mm2} mm2"),
            Some(*mm2),
            Basis::Derived,
            "our estimate: smallest section of the wire table for the summed setting; drop over the real cable length is not judged",
        ),
        None => d.push(
            "wire_mm2",
            "choose outside the table",
            None,
            Basis::ToCheck,
            "summed setting above the wire table",
        ),
    }
    apply_cable_drop(&mut d, sum, cable_m, rules);
    d
}

/// Voltage drop of a three-phase cable in percent of the line voltage:
/// `sqrt3 x I x L x (rho / S) x cos(phi) / U`.
pub fn drop_percent(current_a: f64, length_m: f64, mm2: f64, rules: &RuleSet) -> f64 {
    3f64.sqrt()
        * current_a
        * length_m
        * (rules.resistivity_ohm_mm2_per_m / mm2)
        * rules.drop_power_factor
        / rules.line_voltage_v
        * 100.0
}

/// Takes the cable length into the wire section of a design: the section from the protection stays
/// when the drop at `current_a` over `length_m` is within the limit, else the next standard section
/// that keeps it. A length of 0 is "not given": the section stays and its reason says the drop was
/// not judged. Everything is our estimate (planning resistivity and power factor).
pub fn apply_cable_drop(d: &mut Decision, current_a: f64, length_m: f64, rules: &RuleSet) {
    let Some(i) = d.items.iter().position(|i| i.key == "wire_mm2") else {
        return;
    };
    let Some(by_protection) = d.items[i].number else {
        return;
    };
    if length_m.is_nan() || length_m <= 0.0 || current_a.is_nan() || current_a <= 0.0 {
        // The reason of the protection section already says the drop is not judged.
        return;
    }
    let pick = rules
        .section_ladder_mm2
        .iter()
        .copied()
        .filter(|s| *s >= by_protection)
        .find(|s| drop_percent(current_a, length_m, *s, rules) <= rules.drop_limit_percent);
    match pick {
        Some(mm2) => {
            let drop = drop_percent(current_a, length_m, mm2, rules);
            d.items[i].text = format!("{mm2} mm2");
            d.items[i].number = Some(mm2);
            d.items[i].reason = format!(
                "our estimate: {by_protection} mm2 for the protection; drop {drop:.1} % at {current_a:.1} A over {length_m} m with {mm2} mm2 (limit {} %)",
                rules.drop_limit_percent
            );
            d.push(
                "voltage_drop_percent",
                format!("{drop:.1} %"),
                Some(drop),
                Basis::Calculated,
                format!(
                    "sqrt3 x {current_a:.1} A x {length_m} m x rho/{mm2} mm2 x cos phi {} / {} V (our estimate)",
                    rules.drop_power_factor, rules.line_voltage_v
                ),
            );
        }
        None => {
            d.items[i].text = "choose outside the table".into();
            d.items[i].number = None;
            d.items[i].basis = Basis::ToCheck;
            d.items[i].reason = format!(
                "drop over {length_m} m at {current_a:.1} A is above {} % even at the largest standard section",
                rules.drop_limit_percent
            );
        }
    }
}

/// What an external device (cable reel, socket box) needs.
#[derive(Debug, Clone, PartialEq)]
pub struct ExternalDevice {
    pub power_kw: f64,
    /// A 230 V socket fed through its own transformer.
    pub via_transformer_230v: bool,
}

/// Breaker and wire for an external device; for a 230 V socket also the transformer and its
/// primary protection.
pub fn external_device_design(
    dev: &ExternalDevice,
    rules: &RuleSet,
    cat: &Catalogue,
) -> Result<Decision, DesignError> {
    if !dev.power_kw.is_finite() || dev.power_kw <= 0.0 {
        return Err(DesignError::UnknownMotorCurrent);
    }
    let p = dev.power_kw * 1000.0;
    let mut d = Decision::default();
    if dev.via_transformer_230v {
        let i = p / (230.0 * rules.transformer_k);
        d.push(
            "load_current_a",
            format!("{i:.2} A"),
            Some(i),
            Basis::Calculated,
            format!("P / (230 V x {})", rules.transformer_k),
        );
        push_breaker(&mut d, "secondary_breaker", i, false, rules, cat);
        let va = p / rules.transformer_k;
        d.push(
            "transformer_va",
            format!("{va:.0} VA"),
            Some(va),
            Basis::Calculated,
            format!("P / {}", rules.transformer_k),
        );
        let primary = va / 400.0;
        let setting = rules.transformer_primary_factor * primary;
        d.push(
            "primary_current_a",
            format!("{primary:.2} A"),
            Some(primary),
            Basis::Calculated,
            "transformer power / 400 V",
        );
        d.push(
            "primary_setting_a",
            format!("{setting:.2} A"),
            Some(setting),
            Basis::Calculated,
            format!(
                "{} x primary rated current",
                rules.transformer_primary_factor
            ),
        );
        push_breaker(&mut d, "primary_breaker", setting, false, rules, cat);
    } else {
        let i = p / (3f64.sqrt() * 400.0 * rules.external_k);
        d.push(
            "load_current_a",
            format!("{i:.2} A"),
            Some(i),
            Basis::Calculated,
            format!("P / (sqrt3 x 400 V x {})", rules.external_k),
        );
        push_breaker(&mut d, "breaker", i, false, rules, cat);
        if let Some(b) = d.get("breaker").and_then(|b| b.number) {
            match rules.wire_by_breaker.iter().find(|(up_to, _)| b <= *up_to) {
                Some((_, mm2)) => d.push(
                    "wire_mm2",
                    format!("{mm2} mm2"),
                    Some(*mm2),
                    Basis::Derived,
                    "wire size from the breaker rating",
                ),
                None => d.push(
                    "wire_mm2",
                    "choose outside the table",
                    None,
                    Basis::ToCheck,
                    "breaker above the wire table",
                ),
            }
        }
    }
    Ok(d)
}

/// The kinds of external device the crane kit offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExternalKind {
    /// 5-pole 16 A socket box on a spring cable reel.
    Cee16,
    /// 5-pole 32 A socket box with residual-current protection on a cable reel.
    Cee32,
    /// 230 V socket on a cable reel, fed through an own transformer.
    Socket230,
    /// Fixed 400 V connection to a device outside the crane: breaker, terminals, field cable.
    Fixed,
    /// 400 V cable reel for a grab, switched by a selector: motor protection and contactor.
    Grab,
}

impl ExternalKind {
    /// The kind a wizard row names (`16a`, `32a`, `230v`, `fixed`, `grab`).
    pub fn from_row(text: &str) -> Option<Self> {
        Some(match text {
            "16a" => Self::Cee16,
            "32a" => Self::Cee32,
            "230v" => Self::Socket230,
            "fixed" => Self::Fixed,
            "grab" => Self::Grab,
            _ => return None,
        })
    }

    /// The largest current the socket or the reel carries, when there is such a limit.
    pub fn socket_limit_a(self) -> Option<f64> {
        match self {
            Self::Cee16 | Self::Socket230 => Some(16.0),
            Self::Cee32 => Some(32.0),
            Self::Fixed | Self::Grab => None,
        }
    }
}

/// Design of one external device of any kind: the load current from the power, the breaker, the
/// wire by the breaker, and what is special to the kind (the cabinet breaker one ladder step above
/// the socket-box breaker of the 32 A kind; the transformer of the 230 V kind). A current above
/// what the socket carries is flagged to check, never refused.
pub fn external_design(
    kind: ExternalKind,
    power_kw: f64,
    rules: &RuleSet,
    cat: &Catalogue,
) -> Result<Decision, DesignError> {
    let mut d = external_device_design(
        &ExternalDevice {
            power_kw,
            via_transformer_230v: kind == ExternalKind::Socket230,
        },
        rules,
        cat,
    )?;
    let load = d
        .get("load_current_a")
        .and_then(|i| i.number)
        .unwrap_or(0.0);
    if let Some(limit) = kind.socket_limit_a()
        && load > limit
    {
        d.push(
            "socket_limit",
            format!("{load:.1} A above {limit:.0} A"),
            None,
            Basis::ToCheck,
            "the load current is more than the socket or its cable carries: change the power or the kind",
        );
    }
    match kind {
        ExternalKind::Cee32 => {
            let below = d.get("breaker").and_then(|b| b.number).unwrap_or(0.0);
            let socket_box = rules
                .ladder_breaker_a
                .iter()
                .copied()
                .find(|r| *r >= load)
                .unwrap_or(below);
            let above = rules
                .ladder_breaker_a
                .iter()
                .copied()
                .find(|r| *r > socket_box);
            d.push(
                "socket_box_breaker_a",
                format!("{socket_box} A"),
                Some(socket_box),
                Basis::Derived,
                "smallest ladder rating that carries the load current",
            );
            match above {
                Some(a) => {
                    d.push(
                        "cabinet_breaker_a",
                        format!("{a} A"),
                        Some(a),
                        Basis::Derived,
                        "one ladder step above the socket-box breaker",
                    );
                    // The feed wire is protected by the cabinet breaker, so it follows that rating.
                    d.items.retain(|i| i.key != "wire_mm2");
                    match rules.wire_by_breaker.iter().find(|(up_to, _)| a <= *up_to) {
                        Some((_, mm2)) => d.push(
                            "wire_mm2",
                            format!("{mm2} mm2"),
                            Some(*mm2),
                            Basis::Derived,
                            "wire size from the cabinet breaker rating",
                        ),
                        None => d.push(
                            "wire_mm2",
                            "choose outside the table",
                            None,
                            Basis::ToCheck,
                            "cabinet breaker above the wire table",
                        ),
                    }
                }
                None => d.push(
                    "cabinet_breaker_a",
                    "choose outside the ladder",
                    None,
                    Basis::ToCheck,
                    "no ladder rating above the socket-box breaker",
                ),
            }
        }
        ExternalKind::Grab => {
            d.push(
                "contactor_ac3_a",
                match rules.ladder_contactor_ac3_a.iter().find(|c| **c >= load) {
                    Some(c) => format!("{c} A"),
                    None => "choose outside the ladder".to_owned(),
                },
                rules
                    .ladder_contactor_ac3_a
                    .iter()
                    .copied()
                    .find(|c| *c >= load),
                if rules.ladder_contactor_ac3_a.iter().any(|c| *c >= load) {
                    Basis::Derived
                } else {
                    Basis::ToCheck
                },
                "smallest AC-3 rating of the contactor ladder that carries the grab current",
            );
        }
        _ => {}
    }
    Ok(d)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cat_with(drives: Vec<DriveRow>) -> Catalogue {
        let mut c = Catalogue::from_ladders(&RuleSet::default());
        c.drives = drives;
        c
    }

    fn drive(out: f64, inp: f64) -> DriveRow {
        DriveRow {
            name: format!("drive {out} A"),
            rated_output_a: out,
            max_input_a: inp,
            source: None,
        }
    }

    fn input(
        role: Role,
        kind: DriveKind,
        fast: f64,
        slow: Option<f64>,
        rotor: Rotor,
        count: u32,
    ) -> DriveInput {
        DriveInput {
            role,
            kind,
            motor: MotorData {
                current_fast_a: fast,
                current_slow_a: slow,
                rotor,
            },
            count,
            prefer_large_frame: false,
            own_controller: false,
            brake_module: None,
            fixed: vec![],
        }
    }

    fn run(i: &DriveInput, c: &Catalogue) -> Decision {
        drive_design(i, &RuleSet::default(), c).unwrap()
    }

    fn num(d: &Decision, key: &str) -> f64 {
        d.get(key).unwrap().number.unwrap()
    }

    const SEP: DriveKind = DriveKind::TwoSpeed {
        separate_windings: true,
    };

    #[test]
    fn case_t1_bridge_two_speed_separate_windings() {
        // setting 1.0 x 2 x max(2.1, 2.6) = 5.2 A; contactor 2.5 x 2 x 2.1 = 10.5 A < floor 12 A.
        let i = input(
            Role::BridgeTravel,
            SEP,
            2.1,
            Some(2.6),
            Rotor::Cylindrical,
            2,
        );
        let d = run(&i, &cat_with(vec![]));
        assert!((num(&d, "protection_setting_a") - 5.2).abs() < 1e-9);
        assert_eq!(num(&d, "protection_type"), 6.3); // In 6.3 A, range 3.97 to 6.3
        assert_eq!(num(&d, "contactor"), 12.0);
        assert!(
            d.get("contactor_set")
                .unwrap()
                .text
                .contains("no star-point")
        );
        assert_eq!(num(&d, "brake_module_count"), 2.0);
        assert_eq!(num(&d, "temperature_monitoring"), 2.0);
    }

    #[test]
    fn case_h1_hoist_two_speed() {
        // setting 14 A; large 1.5 x 14 = 21 -> 25 A; small max(4.2, 12) = 12 A; breaker In 16 A.
        let i = input(Role::Hoist, SEP, 14.0, Some(4.2), Rotor::Conical, 1);
        let d = run(&i, &cat_with(vec![]));
        assert!((num(&d, "protection_setting_a") - 14.0).abs() < 1e-9);
        assert_eq!(num(&d, "protection_type"), 16.0);
        assert_eq!(num(&d, "contactor"), 25.0);
        assert_eq!(num(&d, "contactor_small"), 12.0);
        assert_eq!(d.get("brake_module").unwrap().text, "none");
    }

    #[test]
    fn case_d1_bridge_drive() {
        // sum 17.4 A, need 2.0 x 17.4 = 34.8 A <= 40 A; feed setting 34 A -> In 40 A; line 40 A.
        let i = input(
            Role::BridgeTravel,
            DriveKind::FrequencyDrive,
            8.7,
            None,
            Rotor::Cylindrical,
            2,
        );
        let d = run(&i, &cat_with(vec![drive(40.0, 34.0)]));
        assert_eq!(num(&d, "drive"), 40.0);
        assert_eq!(num(&d, "feed_breaker_setting_a"), 34.0);
        assert_eq!(num(&d, "feed_breaker_type"), 40.0);
        assert_eq!(num(&d, "line_contactor"), 40.0);
        assert_eq!(d.get("brake_module").unwrap().text, "brake contactor");
        assert_eq!(num(&d, "temperature_monitoring"), 2.0);
        assert_eq!(d.get("drive").unwrap().basis, Basis::Derived);
    }

    #[test]
    fn case_d2_split_over_two_drives() {
        // 4 x 90 A = 360 A, need 720 A > 616 A; n = 2 gives 360 A per drive.
        let i = input(
            Role::Hoist,
            DriveKind::FrequencyDrive,
            90.0,
            None,
            Rotor::Cylindrical,
            4,
        );
        let d = run(&i, &cat_with(vec![drive(616.0, 560.0)]));
        assert_eq!(num(&d, "drive_count"), 2.0);
        assert_eq!(d.get("drive").unwrap().basis, Basis::ToCheck);
    }

    #[test]
    fn case_s1_crab_drive() {
        // need 2.0 x 3.0 = 6 A <= 7 A; feed setting 11 A -> In 16 A; line contactor max(11, 9) -> 12 A.
        let i = input(
            Role::CrabTravel,
            DriveKind::FrequencyDrive,
            3.0,
            None,
            Rotor::Cylindrical,
            1,
        );
        let d = run(&i, &cat_with(vec![drive(7.0, 11.0)]));
        assert_eq!(num(&d, "feed_breaker_type"), 16.0);
        assert_eq!(num(&d, "line_contactor"), 12.0);
    }

    #[test]
    fn case_e1_external_device() {
        // I = P / (sqrt3 x 400 x 0.55)
        let c = cat_with(vec![]);
        for (kw, amps, breaker) in [
            (0.75, 1.97, 2.5),
            (1.0, 2.62, 4.0),
            (1.5, 3.94, 4.0),
            (3.0, 7.87, 10.0),
        ] {
            let dev = ExternalDevice {
                power_kw: kw,
                via_transformer_230v: false,
            };
            let d = external_device_design(&dev, &RuleSet::default(), &c).unwrap();
            assert!((num(&d, "load_current_a") - amps).abs() < 0.005, "{kw} kW");
            assert_eq!(num(&d, "breaker"), breaker, "{kw} kW");
            assert_eq!(num(&d, "wire_mm2"), if breaker <= 10.0 { 1.5 } else { 2.5 });
        }
    }

    #[test]
    fn case_e2_socket_via_transformer() {
        // I = 2000 / (230 x 0.55) = 15.81 A; transformer 3636 VA; primary 9.09 A; setting 10.91 A.
        let dev = ExternalDevice {
            power_kw: 2.0,
            via_transformer_230v: true,
        };
        let d = external_device_design(&dev, &RuleSet::default(), &cat_with(vec![])).unwrap();
        assert!((num(&d, "load_current_a") - 15.81).abs() < 0.005);
        assert_eq!(num(&d, "secondary_breaker"), 16.0);
        assert!((num(&d, "transformer_va") - 3636.36).abs() < 0.01);
        assert!((num(&d, "primary_current_a") - 9.09).abs() < 0.005);
        assert!((num(&d, "primary_setting_a") - 10.91).abs() < 0.005);
        assert_eq!(num(&d, "primary_breaker"), 16.0);
    }

    #[test]
    fn edge_zero_motors_and_unknown_current_are_errors() {
        let c = cat_with(vec![]);
        let r = RuleSet::default();
        let zero = input(
            Role::Hoist,
            DriveKind::OneSpeed,
            4.0,
            None,
            Rotor::Conical,
            0,
        );
        assert_eq!(drive_design(&zero, &r, &c), Err(DesignError::NoMotors));
        let unknown = input(
            Role::Hoist,
            DriveKind::OneSpeed,
            0.0,
            None,
            Rotor::Conical,
            1,
        );
        assert_eq!(
            drive_design(&unknown, &r, &c),
            Err(DesignError::UnknownMotorCurrent)
        );
    }

    #[test]
    fn edge_setting_above_ladder_and_contactor_above_largest() {
        let c = cat_with(vec![]);
        let big = input(
            Role::Hoist,
            DriveKind::OneSpeed,
            170.0,
            None,
            Rotor::Conical,
            1,
        );
        let d = run(&big, &c);
        assert_eq!(d.get("protection_type").unwrap().basis, Basis::ToCheck);
        assert_eq!(d.get("protection_type").unwrap().text, "only the current");
        let huge = input(
            Role::BridgeTravel,
            DriveKind::OneSpeed,
            400.0,
            None,
            Rotor::Conical,
            1,
        );
        assert_eq!(
            run(&huge, &c).get("contactor").unwrap().basis,
            Basis::ToCheck
        );
    }

    #[test]
    fn edge_one_speed_has_direction_contactors_only() {
        let i = input(
            Role::CrabTravel,
            DriveKind::OneSpeed,
            3.0,
            None,
            Rotor::Conical,
            1,
        );
        assert_eq!(
            run(&i, &cat_with(vec![]))
                .get("contactor_set")
                .unwrap()
                .text,
            "2 direction contactors"
        );
    }

    #[test]
    fn case_t2_single_winding_four_two() {
        // setting 5.0 A -> In 6.3; fast group 2.5 x 5.0 = 12.5 -> 16 A; slow 4.4 A -> floor 12 A.
        let i = input(
            Role::BridgeTravel,
            DriveKind::TwoSpeed {
                separate_windings: false,
            },
            5.0,
            Some(4.4),
            Rotor::Cylindrical,
            1,
        );
        let d = run(&i, &cat_with(vec![]));
        assert!((num(&d, "protection_setting_a") - 5.0).abs() < 1e-9);
        assert_eq!(num(&d, "protection_type"), 6.3);
        assert_eq!(num(&d, "contactor"), 16.0);
        assert_eq!(num(&d, "contactor_star_point"), 16.0);
        assert_eq!(num(&d, "contactor_slow"), 12.0);
        assert_eq!(num(&d, "brake_module_count"), 1.0);
    }

    #[test]
    fn dahlander_set_has_star_point_contactor() {
        let i = input(
            Role::BridgeTravel,
            DriveKind::TwoSpeed {
                separate_windings: false,
            },
            3.0,
            Some(2.0),
            Rotor::Conical,
            1,
        );
        assert!(
            run(&i, &cat_with(vec![]))
                .get("contactor_set")
                .unwrap()
                .text
                .contains("star-point")
        );
    }

    #[test]
    fn brake_module_kinds() {
        let c = cat_with(vec![]);
        let mut i = input(Role::Hoist, SEP, 4.0, Some(1.0), Rotor::Cylindrical, 1);
        assert!(
            run(&i, &c)
                .get("brake_module")
                .unwrap()
                .text
                .starts_with("combined")
        );
        i.brake_module = Some(BrakeModuleKind::FastThreePhase);
        assert_eq!(
            run(&i, &c).get("brake_module").unwrap().text,
            "fast three-phase module"
        );
        i.brake_module = Some(BrakeModuleKind::Controlled24V);
        assert_eq!(
            run(&i, &c).get("brake_module").unwrap().text,
            "24 V controlled module"
        );
        let s = input(
            Role::CrabTravel,
            DriveKind::OneSpeed,
            1.0,
            None,
            Rotor::Cylindrical,
            1,
        );
        assert_eq!(
            run(&s, &c).get("brake_module").unwrap().text,
            "half-wave module"
        );
        let mut own = input(
            Role::Hoist,
            DriveKind::OneSpeed,
            1.0,
            None,
            Rotor::Cylindrical,
            1,
        );
        own.own_controller = true;
        let d = run(&own, &c);
        assert_eq!(
            d.get("temperature_monitoring").unwrap().text,
            "inside the hoist"
        );
        assert_eq!(d.get("brake_module").unwrap().text, "inside the hoist");
        assert!(d.get("brake_module_count").is_none());
    }

    #[test]
    fn wrong_frame_breaker_is_flagged() {
        let mut c = cat_with(vec![]);
        c.breakers = vec![BreakerRow {
            name: "S 1.6-2.5".into(),
            range_min_a: 1.6,
            range_max_a: 2.5,
            large_frame: Some(false),
            source: None,
        }];
        let mut h = input(
            Role::Hoist,
            DriveKind::OneSpeed,
            2.0,
            None,
            Rotor::Conical,
            1,
        );
        h.prefer_large_frame = true;
        let d = run(&h, &c);
        assert_eq!(d.get("protection_type").unwrap().text, "S 1.6-2.5");
        assert_eq!(d.get("protection_type").unwrap().basis, Basis::ToCheck);
    }

    #[test]
    fn fixed_rule_wins() {
        let mut i = input(
            Role::Hoist,
            DriveKind::OneSpeed,
            4.0,
            None,
            Rotor::Conical,
            1,
        );
        i.fixed.push(("contactor", "40 A".into()));
        let d = run(&i, &cat_with(vec![]));
        let c = d.get("contactor").unwrap();
        assert_eq!((c.text.as_str(), c.basis), ("40 A", Basis::Fixed));
    }

    #[test]
    fn external_kinds_size_the_breaker_wire_and_what_is_special_to_them() {
        let c = cat_with(vec![]);
        let r = RuleSet::default();
        let design = |k, kw| external_design(k, kw, &r, &c).unwrap();
        // Fixed connection: breaker and wire from the power, no socket limit.
        let d = design(ExternalKind::Fixed, 3.0);
        assert_eq!(d.get("load_current_a").unwrap().text, "7.87 A");
        assert_eq!(num(&d, "wire_mm2"), 1.5);
        assert!(d.get("socket_limit").is_none());
        // 32 A reel: socket-box breaker, cabinet breaker one ladder step above, wire by the cabinet breaker.
        let d = design(ExternalKind::Cee32, 5.5);
        assert_eq!(num(&d, "socket_box_breaker_a"), 16.0);
        assert_eq!(num(&d, "cabinet_breaker_a"), 25.0);
        assert_eq!(num(&d, "wire_mm2"), 4.0);
        assert_eq!(d.items.iter().filter(|i| i.key == "wire_mm2").count(), 1);
        // Grab reel: contactor from the AC-3 ladder.
        let d = design(ExternalKind::Grab, 7.5);
        assert_eq!(num(&d, "contactor_ac3_a"), 25.0);
        // A current above what the socket carries is flagged, never refused.
        for (k, kw) in [
            (ExternalKind::Cee16, 11.0),
            (ExternalKind::Cee32, 22.0),
            (ExternalKind::Socket230, 4.0),
        ] {
            let d = design(k, kw);
            assert!(
                d.get("socket_limit")
                    .is_some_and(|i| i.basis == Basis::ToCheck),
                "{k:?}"
            );
        }
        assert!(external_design(ExternalKind::Fixed, 0.0, &r, &c).is_err());
        assert_eq!(ExternalKind::from_row("grab"), Some(ExternalKind::Grab));
        assert_eq!(ExternalKind::from_row("x"), None);
    }

    #[test]
    fn a_motion_gets_a_wire_section_from_its_protection_and_the_supply_from_the_sum() {
        let rules = RuleSet::default();
        let c = Catalogue::from_ladders(&rules);
        let i = input(
            Role::Hoist,
            DriveKind::OneSpeed,
            12.0,
            None,
            Rotor::Cylindrical,
            1,
        );
        let d = run(&i, &c);
        assert_eq!(num(&d, "wire_mm2"), 2.5);
        assert!(
            d.get("wire_mm2")
                .unwrap()
                .reason
                .starts_with("our estimate")
        );
        let supply = supply_design(&[24.0, 12.0, 12.0], 0.0, &rules);
        assert_eq!(num(&supply, "supply_current_a"), 48.0);
        assert_eq!(num(&supply, "wire_mm2"), 16.0);
        let huge = supply_design(&[100.0], 0.0, &rules);
        assert_eq!(huge.get("wire_mm2").unwrap().basis, Basis::ToCheck);
    }

    #[test]
    fn a_long_cable_takes_the_next_section_up_and_a_missing_length_is_not_judged() {
        let rules = RuleSet::default();
        // 12 A on 2.5 mm2: 100 m drops 12 x 100 x 0.0208 / 2.5 x 0.8 x 1.732 / 380 = 3.6 %.
        let mut d = supply_design(&[12.0], 0.0, &rules);
        assert!(d.get("wire_mm2").unwrap().reason.contains("is not judged"));
        assert_eq!(num(&d, "wire_mm2"), 2.5);
        apply_cable_drop(&mut d, 12.0, 100.0, &rules);
        assert!(num(&d, "wire_mm2") > 2.5);
        assert!(num(&d, "voltage_drop_percent") <= rules.drop_limit_percent);
        // A short cable keeps the protection section.
        let mut e = supply_design(&[12.0], 0.0, &rules);
        apply_cable_drop(&mut e, 12.0, 10.0, &rules);
        assert_eq!(num(&e, "wire_mm2"), 2.5);
        // An absurd length is flagged, not guessed.
        let mut f = supply_design(&[12.0], 0.0, &rules);
        apply_cable_drop(&mut f, 12.0, 100_000.0, &rules);
        assert_eq!(f.get("wire_mm2").unwrap().basis, Basis::ToCheck);
    }
}
