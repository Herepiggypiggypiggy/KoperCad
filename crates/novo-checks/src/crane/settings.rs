//! Thresholds and severities of the crane checks, read from the rule-set file.

use std::collections::BTreeMap;
use std::fmt;

use serde::Deserialize;

use super::{Severity, def};

/// The shipped defaults.
pub const DEFAULT_RULES: &str = include_str!("data/crane-checks.rules.toml");

/// Why a rules file was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsError {
    Parse(String),
    /// `[rule_set] id` is not `crane-checks`.
    WrongRuleSet(String),
    /// A `[severity]` key is not a catalogue id.
    UnknownCheck(String),
    /// A `[severity]` value is not info, warning or error.
    BadSeverity(String, String),
    /// A threshold is out of order or not a number we can use.
    BadValue(String),
}

impl fmt::Display for SettingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SettingsError::Parse(e) => write!(f, "rules file does not parse: {e}"),
            SettingsError::WrongRuleSet(id) => {
                write!(f, "rule set id `{id}` is not `crane-checks`")
            }
            SettingsError::UnknownCheck(id) => write!(f, "[severity] names unknown check `{id}`"),
            SettingsError::BadSeverity(id, v) => {
                write!(f, "[severity] {id} = `{v}` is not info, warning or error")
            }
            SettingsError::BadValue(what) => write!(f, "bad threshold: {what}"),
        }
    }
}

impl std::error::Error for SettingsError {}

#[derive(Debug, Clone, Deserialize)]
struct Raw {
    rule_set: RuleSet,
    #[serde(default)]
    severity: BTreeMap<String, String>,
    #[serde(default)]
    a: RawA,
    #[serde(default)]
    b: RawB,
    #[serde(default)]
    h: RawH,
    d: RawD,
}

#[derive(Debug, Clone, Deserialize)]
struct RuleSet {
    id: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct RawA {
    #[serde(default)]
    placeholder_markers: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct RawB {
    #[serde(default)]
    required_height_guides: Vec<String>,
    #[serde(default)]
    autoconnect_min_mm: f64,
    #[serde(default)]
    fan_out_min: usize,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct RawH {
    #[serde(default)]
    required_reports: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct Band {
    ok: [f64; 2],
    warning: [f64; 2],
}

#[derive(Debug, Clone, Deserialize)]
struct RawD {
    breaker_setting: Band,
    main_protection: MainProt,
    selectivity: Selectivity,
    contactor: RawContactor,
    drive: RawDrive,
    nameplate: RawNameplate,
    transformer: RawTransformer,
    ampacity_a: BTreeMap<String, toml::Value>,
}

#[derive(Debug, Clone, Deserialize)]
struct MainProt {
    min_ratio_to_branches: f64,
}

#[derive(Debug, Clone, Deserialize)]
struct Selectivity {
    min_upstream_to_downstream: f64,
}

#[derive(Debug, Clone, Deserialize)]
struct RawContactor {
    bridge: f64,
    crab: f64,
    hoist: f64,
    hoist_small: f64,
    minimum_ac3_a: f64,
}

#[derive(Debug, Clone, Deserialize)]
struct RawDrive {
    output_factor: f64,
}

#[derive(Debug, Clone, Deserialize)]
struct RawNameplate {
    min_rpm: f64,
    min_ed_percent: f64,
}

#[derive(Debug, Clone, Deserialize)]
struct RawTransformer {
    primary_protection_factor: f64,
}

/// Group A thresholds.
#[derive(Debug, Clone, PartialEq)]
pub struct ASettings {
    /// Lower-case fragments that mark a project field as a placeholder.
    pub placeholder_markers: Vec<String>,
}

/// Group B thresholds.
#[derive(Debug, Clone, PartialEq)]
pub struct BSettings {
    pub required_height_guides: Vec<String>,
    pub autoconnect_min_mm: f64,
    /// An interruption-point name that occurs this many times or more (and on different pages) is a
    /// deliberate fan-out: a source feeding several pages. 0 turns the allowance off.
    pub fan_out_min: usize,
}

/// Group H thresholds.
#[derive(Debug, Clone, PartialEq)]
pub struct HSettings {
    /// Report pages every project carries (lower case).
    pub required_reports: Vec<String>,
}

/// Group D thresholds.
#[derive(Debug, Clone, PartialEq)]
pub struct DSettings {
    /// Setting / nameplate current inside this range is fine.
    pub setting_ok: (f64, f64),
    /// Inside this range (but outside `setting_ok`) is a warning, outside an error.
    pub setting_warning: (f64, f64),
    pub main_min_ratio: f64,
    pub selectivity_min_ratio: f64,
    pub contactor_bridge: f64,
    pub contactor_crab: f64,
    pub contactor_hoist: f64,
    pub contactor_hoist_small: f64,
    pub contactor_minimum_a: f64,
    pub drive_output_factor: f64,
    pub min_rpm: f64,
    pub min_ed_percent: f64,
    pub transformer_primary_factor: f64,
    /// (cross-section mm2, ampacity A), ascending by cross-section.
    pub ampacity: Vec<(f64, f64)>,
}

/// Severities and thresholds of one run.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    severities: BTreeMap<String, Severity>,
    pub a: ASettings,
    pub b: BSettings,
    pub d: DSettings,
    pub h: HSettings,
    /// Tables of the rules file whose `basis` is `assumed`: shown as "to be confirmed" in reports.
    pub assumed: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings::parse(DEFAULT_RULES).expect("the shipped crane-checks rules file is valid")
    }
}

impl Settings {
    /// Read a rules file. Unknown tables are ignored so a later file version still loads.
    pub fn parse(text: &str) -> Result<Settings, SettingsError> {
        let raw: Raw = toml::from_str(text).map_err(|e| SettingsError::Parse(e.to_string()))?;
        let assumed = assumed_tables(text);
        if raw.rule_set.id != "crane-checks" {
            return Err(SettingsError::WrongRuleSet(raw.rule_set.id));
        }
        let mut severities = BTreeMap::new();
        for (id, value) in &raw.severity {
            if def(id).is_none() {
                return Err(SettingsError::UnknownCheck(id.clone()));
            }
            let s = Severity::parse(value)
                .ok_or_else(|| SettingsError::BadSeverity(id.clone(), value.clone()))?;
            severities.insert(id.clone(), s);
        }
        let d = &raw.d;
        let band = |name: &str, r: [f64; 2]| {
            if r[0] <= r[1] && r[0] > 0.0 {
                Ok((r[0], r[1]))
            } else {
                Err(SettingsError::BadValue(format!("{name} range {r:?}")))
            }
        };
        let ok = band("d.breaker_setting.ok", d.breaker_setting.ok)?;
        let warn = band("d.breaker_setting.warning", d.breaker_setting.warning)?;
        if warn.0 > ok.0 || warn.1 < ok.1 {
            return Err(SettingsError::BadValue(
                "d.breaker_setting.warning must contain d.breaker_setting.ok".into(),
            ));
        }
        let positive = |name: &str, v: f64| {
            if v.is_finite() && v > 0.0 {
                Ok(v)
            } else {
                Err(SettingsError::BadValue(format!("{name} = {v}")))
            }
        };
        let mut ampacity = Vec::new();
        for (k, v) in &d.ampacity_a {
            if k == "basis" {
                continue;
            }
            let size: f64 = k
                .parse()
                .map_err(|_| SettingsError::BadValue(format!("ampacity key `{k}`")))?;
            let amps = v
                .as_float()
                .or_else(|| v.as_integer().map(|i| i as f64))
                .ok_or_else(|| SettingsError::BadValue(format!("ampacity of {k} mm2")))?;
            ampacity.push((
                positive("ampacity size", size)?,
                positive("ampacity", amps)?,
            ));
        }
        ampacity.sort_by(|a, b| a.0.total_cmp(&b.0));
        let d = DSettings {
            setting_ok: ok,
            setting_warning: warn,
            main_min_ratio: positive(
                "main_protection.min_ratio_to_branches",
                d.main_protection.min_ratio_to_branches,
            )?,
            selectivity_min_ratio: positive(
                "selectivity.min_upstream_to_downstream",
                d.selectivity.min_upstream_to_downstream,
            )?,
            contactor_bridge: positive("contactor.bridge", d.contactor.bridge)?,
            contactor_crab: positive("contactor.crab", d.contactor.crab)?,
            contactor_hoist: positive("contactor.hoist", d.contactor.hoist)?,
            contactor_hoist_small: positive("contactor.hoist_small", d.contactor.hoist_small)?,
            contactor_minimum_a: positive("contactor.minimum_ac3_a", d.contactor.minimum_ac3_a)?,
            drive_output_factor: positive("drive.output_factor", d.drive.output_factor)?,
            min_rpm: positive("nameplate.min_rpm", d.nameplate.min_rpm)?,
            min_ed_percent: positive("nameplate.min_ed_percent", d.nameplate.min_ed_percent)?,
            transformer_primary_factor: positive(
                "transformer.primary_protection_factor",
                d.transformer.primary_protection_factor,
            )?,
            ampacity,
        };
        Ok(Settings {
            severities,
            a: ASettings {
                placeholder_markers: raw
                    .a
                    .placeholder_markers
                    .iter()
                    .map(|s| s.to_lowercase())
                    .collect(),
            },
            b: BSettings {
                required_height_guides: raw.b.required_height_guides,
                autoconnect_min_mm: raw.b.autoconnect_min_mm.max(0.0),
                fan_out_min: raw.b.fan_out_min,
            },
            d,
            assumed,
            h: HSettings {
                required_reports: raw
                    .h
                    .required_reports
                    .iter()
                    .map(|s| s.to_lowercase())
                    .collect(),
            },
        })
    }

    /// Configured severity of a check; the catalogue default when the file does not override it.
    pub fn severity(&self, id: &str) -> Severity {
        self.severities
            .get(id)
            .copied()
            .or_else(|| def(id).map(|d| d.severity))
            .unwrap_or(Severity::Warning)
    }
}

/// Paths (`d.contactor`) of the tables whose `basis` is `assumed`.
fn assumed_tables(text: &str) -> Vec<String> {
    fn walk(prefix: &str, value: &toml::Value, out: &mut Vec<String>) {
        let Some(table) = value.as_table() else {
            return;
        };
        if table.get("basis").and_then(toml::Value::as_str) == Some("assumed") {
            out.push(prefix.to_owned());
        }
        for (k, v) in table {
            if k != "basis" {
                walk(&format!("{prefix}.{k}"), v, out);
            }
        }
    }
    let Ok(root) = text.parse::<toml::Table>() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (k, v) in &root {
        if matches!(k.as_str(), "a" | "b" | "d" | "h") {
            walk(k, v, &mut out);
        }
    }
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shipped_file_loads_with_catalogue_defaults() {
        let s = Settings::default();
        assert_eq!(s.severity("D02"), Severity::Error);
        assert_eq!(s.severity("D04"), Severity::Warning);
        assert_eq!(s.d.setting_ok, (0.95, 1.10));
        assert_eq!(s.d.ampacity.first(), Some(&(1.5, 17.5)));
        assert_eq!(s.assumed, ["d.ampacity_a", "d.contactor"]);
    }

    #[test]
    fn severity_override_and_errors() {
        let text = format!("{DEFAULT_RULES}\n").replace(
            "# Left empty on purpose: the catalogue defaults apply. Example: D04 = \"error\"",
            "D04 = \"error\"",
        );
        assert_eq!(
            Settings::parse(&text).unwrap().severity("D04"),
            Severity::Error
        );
        let bad = DEFAULT_RULES.replace(
            "# Left empty on purpose: the catalogue defaults apply. Example: D04 = \"error\"",
            "D99 = \"error\"",
        );
        assert_eq!(
            Settings::parse(&bad),
            Err(SettingsError::UnknownCheck("D99".into()))
        );
        let bad = DEFAULT_RULES.replace(
            "# Left empty on purpose: the catalogue defaults apply. Example: D04 = \"error\"",
            "D04 = \"fatal\"",
        );
        assert!(matches!(
            Settings::parse(&bad),
            Err(SettingsError::BadSeverity(..))
        ));
        let bad = DEFAULT_RULES.replace("id = \"crane-checks\"", "id = \"other\"");
        assert!(matches!(
            Settings::parse(&bad),
            Err(SettingsError::WrongRuleSet(_))
        ));
        let bad = DEFAULT_RULES.replace("warning = [0.85, 1.25]", "warning = [0.97, 1.05]");
        assert!(matches!(
            Settings::parse(&bad),
            Err(SettingsError::BadValue(_))
        ));
        assert!(matches!(
            Settings::parse("not toml ["),
            Err(SettingsError::Parse(_))
        ));
    }
}
