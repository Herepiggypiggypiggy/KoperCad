//! The crane picture's setup as the project keeps it: the size of the crane, where the bridge and
//! the trolley start and which travel axes drive them. The numbers live in the project info
//! properties (`crane3d.*`), so they travel with the file and undo like any other edit; a project
//! with none of them gets the defaults of the picture.

use novo_core::{Properties, Value};
use novo_view3d::crane::CraneLayout;
use novo_view3d::crane_model::{Orientation, PartRole, UpAxis};
use novo_view3d::crane_runway::ZoneLayout;

/// The crane model of the user's own that the picture shows instead of the generic crane: the path
/// of the STEP file (the project keeps no copy), how it lies, and the roles the user changed.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::app) struct ModelRef {
    pub path: String,
    pub orientation: Orientation,
    /// One role per solid in file order when the user changed any; empty keeps the guess from the
    /// names.
    pub roles: Vec<PartRole>,
}

impl ModelRef {
    pub(in crate::app) fn new(path: String) -> Self {
        Self {
            path,
            orientation: Orientation::default(),
            roles: Vec::new(),
        }
    }
}

/// A slewing jib crane instead of a bridge crane: its size and the slew axis that turns it. The
/// bridge and trolley numbers of the setup are not used then.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::app) struct JibSetup {
    /// Length of the jib from the mast axis, m.
    pub reach_m: f32,
    /// Where the hoist stands along the jib from the mast axis, m.
    pub outreach_m: f32,
    /// Height of the jib's underside above the floor, m.
    pub mast_m: f32,
    /// The motor (by tag) of a Drive run slew axis that turns the jib.
    pub slew_axis: Option<String>,
    /// The jib's angle at the start of a run, degrees clockwise seen from above.
    pub start_deg: f32,
}

impl Default for JibSetup {
    fn default() -> Self {
        Self {
            reach_m: 7.0,
            outreach_m: 5.0,
            mast_m: 6.0,
            slew_axis: None,
            start_deg: 0.0,
        }
    }
}

/// The relays of one crane's distance unit in the schematic (by device tag): the slow-down relay
/// and the stop relays. The unit's outputs are closed while the way is clear, so a relay that is
/// pulled in means "clear" and a relay that has dropped out means its zone.
#[derive(Debug, Clone, Default, PartialEq)]
pub(in crate::app) struct UnitRelays {
    pub slow: Option<String>,
    pub stop: Vec<String>,
}

impl UnitRelays {
    pub(in crate::app) fn is_set(&self) -> bool {
        self.slow.is_some() || !self.stop.is_empty()
    }

    fn read(props: &Properties, name: &str) -> Self {
        Self {
            slow: text(props, &format!("{name}.slow")),
            stop: text(props, &format!("{name}.stop"))
                .map(|t| {
                    t.split(',')
                        .map(|p| p.trim().to_owned())
                        .filter(|p| !p.is_empty())
                        .collect()
                })
                .unwrap_or_default(),
        }
    }

    fn write(&self, props: &mut Properties, name: &str) {
        if let Some(a) = &self.slow {
            props.insert(key(&format!("{name}.slow")), Value::Text(a.clone()));
        }
        if !self.stop.is_empty() {
            props.insert(
                key(&format!("{name}.stop")),
                Value::Text(self.stop.join(",")),
            );
        }
    }
}

/// A second bridge on the same runway: where it starts, which travel axes drive it and which hoist
/// its hook follows (by index in the window's list).
#[derive(Debug, Clone, PartialEq)]
pub(in crate::app) struct SecondBridge {
    pub bridge_m: f32,
    pub trolley_m: f32,
    pub bridge_axis: Option<String>,
    pub trolley_axis: Option<String>,
    pub follow: usize,
    /// Its distance unit's relays (`crane3d.second.unit.slow` / `.stop`).
    pub unit: UnitRelays,
}

impl SecondBridge {
    /// A bridge near the far end of the runway, trolley in the middle of the span.
    pub(in crate::app) fn new(layout: &CraneLayout) -> Self {
        Self {
            bridge_m: layout.runway_m * 0.8,
            trolley_m: layout.span_m * 0.5,
            bridge_axis: None,
            trolley_axis: None,
            follow: 0,
            unit: UnitRelays::default(),
        }
    }
}

/// Everything about the picture that the project remembers.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::app) struct CraneSetup {
    pub layout: CraneLayout,
    pub bridge_m: f32,
    pub trolley_m: f32,
    pub bridge_axis: Option<String>,
    pub trolley_axis: Option<String>,
    pub model: Option<ModelRef>,
    /// A slewing jib crane; `None` is the bridge crane.
    pub jib: Option<JibSetup>,
    /// A second bridge on the runway; `None` for the single crane.
    pub second: Option<SecondBridge>,
    /// The slow-down and stop distances drawn between two bridges (estimate).
    pub zones: ZoneLayout,
    /// The first crane's distance unit relays (`crane3d.unit.slow` / `.stop`).
    pub unit: UnitRelays,
}

impl Default for CraneSetup {
    fn default() -> Self {
        let layout = CraneLayout::default();
        Self {
            // Near one end, so a travel drive that runs forward has room to go.
            bridge_m: layout.runway_m * 0.2,
            trolley_m: layout.span_m * 0.5,
            layout,
            bridge_axis: None,
            trolley_axis: None,
            model: None,
            jib: None,
            second: None,
            zones: ZoneLayout::default(),
            unit: UnitRelays::default(),
        }
    }
}

const PREFIX: &str = "crane3d.";
const NUMBERS: [&str; 6] = [
    "runway_m",
    "span_m",
    "rail_m",
    "hook_start_m",
    "bridge_m",
    "trolley_m",
];

fn key(name: &str) -> String {
    format!("{PREFIX}{name}")
}

fn number(props: &Properties, name: &str) -> Option<f32> {
    let v = match props.get(&key(name))? {
        Value::Float(f) => *f,
        Value::Int(i) => *i as f64,
        _ => return None,
    };
    v.is_finite().then_some(v as f32)
}

fn text(props: &Properties, name: &str) -> Option<String> {
    match props.get(&key(name))? {
        Value::Text(t) if !t.trim().is_empty() => Some(t.clone()),
        _ => None,
    }
}

/// The jib the properties describe (`crane3d.kind` is `jib`), numbers outside what the window
/// allows falling back to the defaults.
fn jib_of(props: &Properties) -> Option<JibSetup> {
    if text(props, "kind").as_deref() != Some("jib") {
        return None;
    }
    let d = JibSetup::default();
    let pick = |name: &str, default: f32, lo: f32, hi: f32| {
        number(props, name)
            .filter(|v| (lo..=hi).contains(v))
            .unwrap_or(default)
    };
    let reach_m = pick("reach_m", d.reach_m, 2.0, 30.0);
    Some(JibSetup {
        reach_m,
        outreach_m: pick("outreach_m", d.outreach_m.min(reach_m - 1.0), 0.5, reach_m),
        mast_m: pick("mast_m", d.mast_m, 2.0, 30.0),
        slew_axis: text(props, "slew_axis"),
        start_deg: pick("slew_start_deg", 0.0, -720.0, 720.0),
    })
}

/// The model the properties name, with how it lies and the roles the user set.
fn model_of(props: &Properties) -> Option<ModelRef> {
    let path = text(props, "model")?;
    let up = match text(props, "model_up").as_deref() {
        Some("y") => UpAxis::Y,
        _ => UpAxis::Z,
    };
    let turns = match props.get(&key("model_turns")) {
        Some(Value::Int(t)) => (*t).rem_euclid(4) as u8,
        _ => 0,
    };
    // A word that is not a role spoils the whole list: the guess from the names stands instead.
    let roles = text(props, "model_roles")
        .and_then(|t| {
            t.split(',')
                .map(PartRole::from_code)
                .collect::<Option<Vec<_>>>()
        })
        .unwrap_or_default();
    Some(ModelRef {
        path,
        orientation: Orientation { up, turns },
        roles,
    })
}

impl CraneSetup {
    /// The setup the properties describe. A number that is missing, not a number or outside what
    /// the window allows falls back to the default, so a hand-edited file cannot break the picture.
    pub(in crate::app) fn from_properties(props: &Properties) -> Self {
        let d = Self::default();
        let pick = |name: &str, default: f32, lo: f32, hi: f32| {
            number(props, name)
                .filter(|v| (lo..=hi).contains(v))
                .unwrap_or(default)
        };
        let mut layout = d.layout;
        layout.runway_m = pick("runway_m", layout.runway_m, 4.0, 80.0);
        layout.span_m = pick("span_m", layout.span_m, 2.0, 40.0);
        layout.rail_m = pick("rail_m", layout.rail_m, 3.0, 30.0);
        layout.hook_start_m = pick("hook_start_m", layout.hook_start_m, 0.5, 25.0);
        layout.load_m = match props.get(&key("load")) {
            Some(Value::Bool(false)) => None,
            _ => layout.load_m,
        };
        let second = matches!(props.get(&key("second")), Some(Value::Bool(true))).then(|| {
            let s2 = |name: &str, default: f32, hi: f32| {
                number(props, name)
                    .filter(|v| (0.0..=hi).contains(v))
                    .unwrap_or(default)
            };
            let d2 = SecondBridge::new(&layout);
            SecondBridge {
                bridge_m: s2("second.bridge_m", d2.bridge_m, layout.runway_m),
                trolley_m: s2("second.trolley_m", d2.trolley_m, layout.span_m),
                bridge_axis: text(props, "second.bridge_axis"),
                trolley_axis: text(props, "second.trolley_axis"),
                follow: match props.get(&key("second.follow")) {
                    Some(Value::Int(i)) if (0..64).contains(i) => *i as usize,
                    _ => 0,
                },
                unit: UnitRelays::read(props, "second.unit"),
            }
        });
        let zones = ZoneLayout {
            slow_m: pick("zone_slow_m", d.zones.slow_m, 0.1, 40.0),
            stop_m: pick("zone_stop_m", d.zones.stop_m, 0.1, 40.0),
        };
        let zones = if zones.stop_m > zones.slow_m {
            d.zones
        } else {
            zones
        };
        Self {
            second,
            zones,
            unit: UnitRelays::read(props, "unit"),
            bridge_m: pick("bridge_m", layout.runway_m * 0.2, 0.0, layout.runway_m),
            trolley_m: pick("trolley_m", layout.span_m * 0.5, 0.0, layout.span_m),
            layout,
            bridge_axis: text(props, "bridge_axis"),
            trolley_axis: text(props, "trolley_axis"),
            model: model_of(props),
            jib: jib_of(props),
        }
    }

    /// Writes the setup into the properties, replacing what was there.
    pub(in crate::app) fn write_properties(&self, props: &mut Properties) {
        props.retain(|k, _| !k.starts_with(PREFIX));
        let l = &self.layout;
        let values = [
            l.runway_m,
            l.span_m,
            l.rail_m,
            l.hook_start_m,
            self.bridge_m,
            self.trolley_m,
        ];
        for (name, v) in NUMBERS.iter().zip(values) {
            props.insert(key(name), Value::Float(f64::from(v)));
        }
        props.insert(key("load"), Value::Bool(l.load_m.is_some()));
        for (name, axis) in [
            ("bridge_axis", &self.bridge_axis),
            ("trolley_axis", &self.trolley_axis),
        ] {
            if let Some(a) = axis {
                props.insert(key(name), Value::Text(a.clone()));
            }
        }
        self.unit.write(props, "unit");
        if let Some(j) = &self.jib {
            props.insert(key("kind"), Value::Text("jib".into()));
            for (name, v) in [
                ("reach_m", j.reach_m),
                ("outreach_m", j.outreach_m),
                ("mast_m", j.mast_m),
                ("slew_start_deg", j.start_deg),
            ] {
                props.insert(key(name), Value::Float(f64::from(v)));
            }
            if let Some(a) = &j.slew_axis {
                props.insert(key("slew_axis"), Value::Text(a.clone()));
            }
        }
        if let Some(b) = &self.second {
            props.insert(key("second"), Value::Bool(true));
            props.insert(key("second.bridge_m"), Value::Float(f64::from(b.bridge_m)));
            props.insert(
                key("second.trolley_m"),
                Value::Float(f64::from(b.trolley_m)),
            );
            props.insert(key("second.follow"), Value::Int(b.follow as i64));
            b.unit.write(props, "second.unit");
            for (name, axis) in [
                ("second.bridge_axis", &b.bridge_axis),
                ("second.trolley_axis", &b.trolley_axis),
            ] {
                if let Some(a) = axis {
                    props.insert(key(name), Value::Text(a.clone()));
                }
            }
            props.insert(
                key("zone_slow_m"),
                Value::Float(f64::from(self.zones.slow_m)),
            );
            props.insert(
                key("zone_stop_m"),
                Value::Float(f64::from(self.zones.stop_m)),
            );
        }
        if let Some(m) = &self.model {
            props.insert(key("model"), Value::Text(m.path.clone()));
            let up = match m.orientation.up {
                UpAxis::Y => "y",
                UpAxis::Z => "z",
            };
            props.insert(key("model_up"), Value::Text(up.into()));
            props.insert(
                key("model_turns"),
                Value::Int(i64::from(m.orientation.turns)),
            );
            if !m.roles.is_empty() {
                let codes: Vec<&str> = m.roles.iter().map(|r| r.code()).collect();
                props.insert(key("model_roles"), Value::Text(codes.join(",")));
            }
        }
    }

    /// The same setup with the axes that the project no longer has taken out.
    pub(in crate::app) fn without_missing_axes(mut self, axes: &[String]) -> Self {
        let mut slots = vec![&mut self.bridge_axis, &mut self.trolley_axis];
        if let Some(b) = &mut self.second {
            slots.push(&mut b.bridge_axis);
            slots.push(&mut b.trolley_axis);
        }
        for a in slots {
            if a.as_ref().is_some_and(|t| !axes.contains(t)) {
                *a = None;
            }
        }
        if let Some(j) = &mut self.jib
            && j.slew_axis.as_ref().is_some_and(|t| !axes.contains(t))
        {
            j.slew_axis = None;
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> CraneSetup {
        let mut s = CraneSetup::default();
        s.layout.runway_m = 22.0;
        s.layout.span_m = 12.5;
        s.layout.rail_m = 9.0;
        s.layout.load_m = None;
        s.bridge_m = 3.5;
        s.trolley_m = 1.25;
        s.bridge_axis = Some("=A1+FLD-M1".into());
        s.trolley_axis = Some("=A1+FLD-M2".into());
        s
    }

    #[test]
    fn a_setup_written_to_the_project_reads_back_the_same() {
        let mut props = Properties::new();
        sample().write_properties(&mut props);
        assert_eq!(CraneSetup::from_properties(&props), sample());
    }

    #[test]
    fn a_jib_setup_travels_with_the_project_and_a_bridge_setup_has_none() {
        let mut s = sample();
        s.jib = Some(JibSetup {
            reach_m: 8.0,
            outreach_m: 6.0,
            mast_m: 5.5,
            slew_axis: Some("=CRN+FLD-M21".into()),
            start_deg: -30.0,
        });
        let mut props = Properties::new();
        s.write_properties(&mut props);
        assert_eq!(CraneSetup::from_properties(&props), s);
        let mut plain = s.clone();
        plain.jib = None;
        plain.write_properties(&mut props);
        assert!(!props.contains_key(&key("kind")) && !props.contains_key(&key("slew_axis")));
        // An axis the project no longer has is dropped from the jib too.
        assert_eq!(s.without_missing_axes(&[]).jib.unwrap().slew_axis, None);
    }

    #[test]
    fn a_project_without_a_setup_gets_the_defaults() {
        let props = Properties::new();
        assert_eq!(CraneSetup::from_properties(&props), CraneSetup::default());
    }

    #[test]
    fn numbers_a_hand_edit_made_nonsense_fall_back_one_by_one() {
        let mut props = Properties::new();
        sample().write_properties(&mut props);
        props.insert(key("runway_m"), Value::Float(f64::NAN));
        props.insert(key("span_m"), Value::Text("wide".into()));
        props.insert(key("rail_m"), Value::Float(900.0));
        let s = CraneSetup::from_properties(&props);
        let d = CraneSetup::default();
        assert_eq!(s.layout.runway_m, d.layout.runway_m);
        assert_eq!(s.layout.span_m, d.layout.span_m);
        assert_eq!(s.layout.rail_m, d.layout.rail_m);
        assert_eq!(s.layout.hook_start_m, sample().layout.hook_start_m);
        assert_eq!(s.bridge_axis, sample().bridge_axis);
    }

    #[test]
    fn a_second_bridge_and_its_zones_travel_with_the_project() {
        let mut s = sample();
        s.second = Some(SecondBridge {
            bridge_m: 17.5,
            trolley_m: 4.0,
            bridge_axis: Some("=A1+FLD2-M1".into()),
            trolley_axis: None,
            follow: 1,
            unit: UnitRelays {
                slow: Some("=A1+CAB2-K91".into()),
                stop: vec!["=A1+CAB2-K92".into(), "=A1+CAB2-K93".into()],
            },
        });
        s.unit = UnitRelays {
            slow: Some("=A1+CAB1-K91".into()),
            stop: vec!["=A1+CAB1-K92".into()],
        };
        s.zones = ZoneLayout {
            slow_m: 4.5,
            stop_m: 1.5,
        };
        let mut props = Properties::new();
        s.write_properties(&mut props);
        assert_eq!(CraneSetup::from_properties(&props), s);
        // Dropping the second bridge takes its keys away.
        s.second = None;
        s.write_properties(&mut props);
        assert!(!props.contains_key(&key("second")));
        assert_eq!(CraneSetup::from_properties(&props).second, None);
    }

    #[test]
    fn unit_relays_are_read_from_a_comma_list_and_blanks_are_ignored() {
        let mut props = Properties::new();
        props.insert(key("unit.stop"), Value::Text(" =A-K1 , ,=A-K2 ".into()));
        let u = CraneSetup::from_properties(&props).unit;
        assert_eq!(u.slow, None);
        assert_eq!(u.stop, vec!["=A-K1".to_string(), "=A-K2".to_string()]);
        assert!(u.is_set());
        assert!(!CraneSetup::default().unit.is_set());
    }

    #[test]
    fn zones_where_stop_lies_beyond_slow_fall_back() {
        let mut props = Properties::new();
        let mut s = sample();
        s.second = Some(SecondBridge::new(&s.layout));
        s.write_properties(&mut props);
        props.insert(key("zone_slow_m"), Value::Float(1.0));
        props.insert(key("zone_stop_m"), Value::Float(2.0));
        assert_eq!(
            CraneSetup::from_properties(&props).zones,
            ZoneLayout::default()
        );
    }

    #[test]
    fn a_start_beyond_the_runway_falls_back_to_the_default_start() {
        let mut props = Properties::new();
        let mut s = sample();
        s.bridge_m = 40.0;
        s.write_properties(&mut props);
        let back = CraneSetup::from_properties(&props);
        assert_eq!(back.bridge_m, back.layout.runway_m * 0.2);
    }

    #[test]
    fn writing_replaces_the_old_setup_and_leaves_other_properties_alone() {
        let mut props = Properties::new();
        props.insert("tag.rule".into(), Value::Text("x".into()));
        sample().write_properties(&mut props);
        let mut plain = sample();
        plain.bridge_axis = None;
        plain.write_properties(&mut props);
        assert!(!props.contains_key(&key("bridge_axis")));
        assert!(props.contains_key("tag.rule"));
    }

    #[test]
    fn a_crane_model_and_its_changes_travel_with_the_project() {
        let mut s = sample();
        s.model = Some(ModelRef {
            path: "C:\\Cranes\\mine.stp".into(),
            orientation: Orientation {
                up: UpAxis::Y,
                turns: 3,
            },
            roles: vec![PartRole::Wheel, PartRole::HookBlock, PartRole::Other],
        });
        let mut props = Properties::new();
        s.write_properties(&mut props);
        assert_eq!(CraneSetup::from_properties(&props), s);
        // Without a model the keys are gone again.
        let mut plain = s.clone();
        plain.model = None;
        plain.write_properties(&mut props);
        assert!(!props.contains_key(&key("model")) && !props.contains_key(&key("model_roles")));
        assert_eq!(CraneSetup::from_properties(&props).model, None);
    }

    #[test]
    fn a_hand_edited_model_entry_falls_back_to_the_guess() {
        let mut props = Properties::new();
        props.insert(key("model"), Value::Text("a.stp".into()));
        props.insert(key("model_roles"), Value::Text("wheel,banana".into()));
        props.insert(key("model_turns"), Value::Int(-1));
        let m = CraneSetup::from_properties(&props).model.unwrap();
        assert!(m.roles.is_empty());
        assert_eq!(m.orientation.turns, 3);
        assert_eq!(m.orientation.up, UpAxis::Z);
    }

    #[test]
    fn an_axis_the_project_no_longer_has_is_dropped() {
        let s = sample().without_missing_axes(&["=A1+FLD-M2".to_owned()]);
        assert_eq!(s.bridge_axis, None);
        assert_eq!(s.trolley_axis.as_deref(), Some("=A1+FLD-M2"));
    }
}
