//! The heat set-up of an enclosure: openings (grilles, fans, filter fans),
//! the door seal, fans inside and the shell. These used to be JSON text
//! properties on the structure (`heat.openings`, `heat.inside_fans`,
//! `heat.shell`); they are plain model data now, so they validate, undo,
//! copy and diff like everything else.
//!
//! The types are plain data with no physics. `novo-thermal` and the Heat panel
//! turn them into a scenario. Their serde shapes are the same as the old JSON
//! on purpose: an old property text reads straight into these types, which is
//! how [`HeatSetup::from_legacy`] migrates a file. Every field defaults, so a
//! file written by a newer build with extra fields still opens.

use serde::{Deserialize, Serialize};

use crate::entity::{Properties, Value};

/// The structure property the openings were stored under before they became model data.
pub const LEGACY_OPENINGS_KEY: &str = "heat.openings";
/// Same, for the fans inside.
pub const LEGACY_INSIDE_FANS_KEY: &str = "heat.inside_fans";
/// Same, for the shell.
pub const LEGACY_SHELL_KEY: &str = "heat.shell";

/// The wall an opening sits in. The door is the front of the cabinet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HeatWall {
    Top,
    Bottom,
    Left,
    Right,
    Door,
}

/// What an opening is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OpeningKind {
    /// A passive grille or louvre.
    Grille,
    /// A fan in a cut-out.
    Fan,
    /// A fan with a filter mat in front.
    FilterFan,
}

/// Filter mat grade (EN 779 names).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FilterGrade {
    G3,
    G4,
    M5,
    F7,
}

/// Tightness class of the door seal and cable entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SealClass {
    Ip20,
    Ip43,
    Ip54,
    Ip55,
    Ip65,
    Ip66,
}

/// Which way a fan inside the cabinet blows, seen from the front.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlowDir {
    Right,
    Left,
    Up,
    Down,
    ToDoor,
    ToPlate,
}

/// Sheet material of the shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShellMaterial {
    Steel,
    Stainless,
    Aluminium,
    Plastic,
}

/// Outside finish of the shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShellFinish {
    PowderLight,
    PowderDark,
    Galvanised,
    StainlessBrushed,
    AluminiumNatural,
    Plastic,
}

/// One grille, fan or filter fan in a wall. Lengths in millimetres, flow in m3/h, pressure in Pa.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Opening {
    pub kind: OpeningKind,
    pub wall: HeatWall,
    /// A fan blows out instead of in (grilles ignore it).
    pub exhaust: bool,
    /// Centre along the wall, from the interior's left edge (top, bottom,
    /// door) or its top edge (left and right wall).
    pub u_mm: f64,
    /// Door only: centre from the interior's top edge.
    pub v_mm: f64,
    pub width_mm: f64,
    pub height_mm: f64,
    /// Free share of a grille's opening, 0 to 1.
    pub free_fraction: f64,
    /// A fan's free-air flow and shut-off pressure.
    pub flow_m3h: f64,
    pub pressure_pa: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filter: Option<FilterGrade>,
    /// Dust on the mat, 0 (new) to 1 (due for a change).
    pub filter_load: f64,
}

impl Default for Opening {
    fn default() -> Self {
        Opening {
            kind: OpeningKind::Grille,
            wall: HeatWall::Left,
            exhaust: false,
            u_mm: 0.0,
            v_mm: 0.0,
            width_mm: 150.0,
            height_mm: 100.0,
            free_fraction: 0.6,
            flow_m3h: 100.0,
            pressure_pa: 60.0,
            filter: None,
            filter_load: 0.0,
        }
    }
}

/// Door seal and cable entries.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HeatSeal {
    pub ip: SealClass,
    /// Cable glands and plate entries (each one a leak).
    pub glands: u32,
}

impl Default for HeatSeal {
    fn default() -> Self {
        HeatSeal {
            ip: SealClass::Ip54,
            glands: 0,
        }
    }
}

/// A circulation fan inside the cabinet.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct InsideFan {
    /// Centre from the inside's left edge, mm.
    pub x_mm: f64,
    /// Centre from the inside's top edge, mm (y runs down).
    pub y_mm: f64,
    /// Distance from the mounting plate, mm; 0 = half the depth.
    pub off_plate_mm: f64,
    pub diameter_mm: f64,
    pub dir: BlowDir,
    pub flow_m3h: f64,
    pub pressure_pa: f64,
    /// 100 = as the datasheet; less behind a guard or a bend.
    pub installed_pct: f64,
}

impl Default for InsideFan {
    fn default() -> Self {
        InsideFan {
            x_mm: 0.0,
            y_mm: 0.0,
            off_plate_mm: 0.0,
            diameter_mm: 120.0,
            dir: BlowDir::Right,
            flow_m3h: 100.0,
            pressure_pa: 60.0,
            installed_pct: 100.0,
        }
    }
}

/// What the person set about the shell; `None` (or 0 for insulation and
/// window) leaves the default.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct HeatShell {
    pub material: Option<ShellMaterial>,
    pub wall_mm: Option<f64>,
    pub paint: Option<ShellFinish>,
    /// Mineral wool inside walls and door, mm; 0 = none.
    pub insulation_mm: f64,
    /// Door frame bridge, W per metre of edge and kelvin.
    pub gasket_psi: Option<f64>,
    /// Door window, per cent of the door area; 0 = none.
    pub window_pct: f64,
    /// Air gap between plate and rear wall, mm.
    pub setback_mm: Option<f64>,
    /// Fields the person marked as measured.
    pub measured: Vec<String>,
    /// Fields the enclosure's record fills.
    pub catalogue: Vec<String>,
}

impl HeatShell {
    /// Nothing set.
    pub fn is_default(&self) -> bool {
        *self == HeatShell::default()
    }
}

/// Everything the heat simulation reads from an enclosure's own data.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct HeatSetup {
    pub openings: Vec<Opening>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seal: Option<HeatSeal>,
    pub inside_fans: Vec<InsideFan>,
    #[serde(skip_serializing_if = "HeatShell::is_default")]
    pub shell: HeatShell,
}

/// What the old `heat.openings` text held: the bare list or an object.
#[derive(Deserialize)]
#[serde(untagged)]
enum LegacyOpenings {
    List(Vec<Opening>),
    Both {
        #[serde(default)]
        vents: Vec<Opening>,
        #[serde(default)]
        seal: Option<HeatSeal>,
    },
}

fn text<'a>(props: &'a Properties, key: &str) -> Option<&'a str> {
    match props.get(key) {
        Some(Value::Text(t)) if !t.trim().is_empty() => Some(t),
        _ => None,
    }
}

impl HeatSetup {
    pub fn is_empty(&self) -> bool {
        *self == HeatSetup::default()
    }

    /// Reads the three old property texts. `None` when there are none or none can
    /// be read (a damaged text is left for the caller to keep as it is).
    pub fn from_legacy(props: &Properties) -> Option<HeatSetup> {
        Self::read_legacy(props).map(|(h, _)| h)
    }

    /// Like [`Self::from_legacy`], and the keys whose text was read.
    pub fn read_legacy(props: &Properties) -> Option<(HeatSetup, Vec<&'static str>)> {
        let mut out = HeatSetup::default();
        let mut found = false;
        let mut keys = Vec::new();
        if let Some(t) = text(props, LEGACY_OPENINGS_KEY) {
            match serde_json::from_str::<LegacyOpenings>(t) {
                Ok(LegacyOpenings::List(v)) => {
                    out.openings = v;
                    found = true;
                    keys.push(LEGACY_OPENINGS_KEY);
                }
                Ok(LegacyOpenings::Both { vents, seal }) => {
                    out.openings = vents;
                    out.seal = seal;
                    found = true;
                    keys.push(LEGACY_OPENINGS_KEY);
                }
                Err(_) => {}
            }
        }
        if let Some(t) = text(props, LEGACY_INSIDE_FANS_KEY)
            && let Ok(v) = serde_json::from_str::<Vec<InsideFan>>(t)
        {
            out.inside_fans = v;
            found = true;
            keys.push(LEGACY_INSIDE_FANS_KEY);
        }
        if let Some(t) = text(props, LEGACY_SHELL_KEY)
            && let Ok(s) = serde_json::from_str::<HeatShell>(t)
        {
            out.shell = s;
            found = true;
            keys.push(LEGACY_SHELL_KEY);
        }
        found.then(|| {
            out.sanitize();
            (out, keys)
        })
    }

    /// Whether a legacy property is present at all (readable or not).
    pub fn has_legacy(props: &Properties) -> bool {
        [
            LEGACY_OPENINGS_KEY,
            LEGACY_INSIDE_FANS_KEY,
            LEGACY_SHELL_KEY,
        ]
        .iter()
        .any(|k| props.contains_key(*k))
    }

    /// Every number finite (a NaN would be stored as null and lose the
    /// record), shares clamped to their range. Returns whether anything changed.
    pub fn sanitize(&mut self) -> bool {
        let before = self.clone();
        fn fin(v: &mut f64, fallback: f64) {
            if !v.is_finite() {
                *v = fallback;
            }
        }
        let od = Opening::default();
        for o in &mut self.openings {
            fin(&mut o.u_mm, 0.0);
            fin(&mut o.v_mm, 0.0);
            fin(&mut o.width_mm, od.width_mm);
            fin(&mut o.height_mm, od.height_mm);
            fin(&mut o.free_fraction, od.free_fraction);
            fin(&mut o.flow_m3h, od.flow_m3h);
            fin(&mut o.pressure_pa, od.pressure_pa);
            fin(&mut o.filter_load, 0.0);
            o.free_fraction = o.free_fraction.clamp(0.0, 1.0);
            o.filter_load = o.filter_load.clamp(0.0, 1.0);
        }
        let fd = InsideFan::default();
        for f in &mut self.inside_fans {
            fin(&mut f.x_mm, 0.0);
            fin(&mut f.y_mm, 0.0);
            fin(&mut f.off_plate_mm, fd.off_plate_mm);
            fin(&mut f.diameter_mm, fd.diameter_mm);
            fin(&mut f.flow_m3h, fd.flow_m3h);
            fin(&mut f.pressure_pa, fd.pressure_pa);
            fin(&mut f.installed_pct, fd.installed_pct);
        }
        let s = &mut self.shell;
        fin(&mut s.insulation_mm, 0.0);
        fin(&mut s.window_pct, 0.0);
        for v in [&mut s.wall_mm, &mut s.gasket_psi, &mut s.setback_mm] {
            if v.is_some_and(|x| !x.is_finite()) {
                *v = None;
            }
        }
        before != *self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn props(pairs: &[(&str, &str)]) -> Properties {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), Value::Text((*v).to_owned())))
            .collect()
    }

    #[test]
    fn a_bare_list_from_before_seals_reads() {
        let p = props(&[(
            LEGACY_OPENINGS_KEY,
            r#"[{"kind":"FilterFan","wall":"Door","filter":"G4","filter_load":0.4,"future":1}]"#,
        )]);
        let h = HeatSetup::from_legacy(&p).unwrap();
        assert_eq!(h.openings.len(), 1);
        assert_eq!(h.openings[0].kind, OpeningKind::FilterFan);
        assert_eq!(h.openings[0].filter, Some(FilterGrade::G4));
        assert_eq!(h.openings[0].width_mm, Opening::default().width_mm);
        assert_eq!(h.seal, None);
    }

    #[test]
    fn the_object_form_keeps_the_seal_under_its_old_name() {
        let p = props(&[(
            LEGACY_OPENINGS_KEY,
            r#"{"vents":[],"seal":{"ip":"Ip65","glands":5}}"#,
        )]);
        let h = HeatSetup::from_legacy(&p).unwrap();
        assert_eq!(
            h.seal,
            Some(HeatSeal {
                ip: SealClass::Ip65,
                glands: 5
            })
        );
    }

    #[test]
    fn fans_and_shell_read_and_a_damaged_text_is_skipped() {
        let p = props(&[
            (LEGACY_INSIDE_FANS_KEY, r#"[{"dir":"Up","flow_m3h":250}]"#),
            (
                LEGACY_SHELL_KEY,
                r#"{"material":"aluminium","wall_mm":2.0,"paint":"powder_dark","insulation_mm":20,"measured":["wall"]}"#,
            ),
            (LEGACY_OPENINGS_KEY, "{not json"),
        ]);
        let h = HeatSetup::from_legacy(&p).unwrap();
        assert_eq!(h.inside_fans[0].dir, BlowDir::Up);
        assert_eq!(h.inside_fans[0].flow_m3h, 250.0);
        assert_eq!(h.shell.material, Some(ShellMaterial::Aluminium));
        assert_eq!(h.shell.paint, Some(ShellFinish::PowderDark));
        assert!(h.openings.is_empty());
        assert!(HeatSetup::from_legacy(&props(&[(LEGACY_OPENINGS_KEY, "{x")])).is_none());
        assert!(HeatSetup::from_legacy(&Properties::new()).is_none());
    }

    #[test]
    fn sanitize_replaces_nan_and_clamps_shares() {
        let mut h = HeatSetup {
            openings: vec![Opening {
                u_mm: f64::NAN,
                free_fraction: 3.0,
                ..Opening::default()
            }],
            ..HeatSetup::default()
        };
        h.shell.wall_mm = Some(f64::INFINITY);
        assert!(h.sanitize());
        assert_eq!(h.openings[0].u_mm, 0.0);
        assert_eq!(h.openings[0].free_fraction, 1.0);
        assert_eq!(h.shell.wall_mm, None);
        assert!(!h.sanitize());
        let back: HeatSetup = serde_json::from_str(&serde_json::to_string(&h).unwrap()).unwrap();
        assert_eq!(back, h);
    }

    #[test]
    fn an_empty_setup_writes_nothing_extra() {
        assert_eq!(
            serde_json::to_string(&HeatSetup::default()).unwrap(),
            r#"{"openings":[],"inside_fans":[]}"#
        );
    }
}
