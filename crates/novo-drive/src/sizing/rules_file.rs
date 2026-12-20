//! Reader of the `rule-set` content kind (`*.rules.toml`): the factors, floors and ladders of
//! [`drive_design`](super::drive_design) as plain editable data.
//!
//! Missing keys keep the built-in default, so a rule file only lists what it changes. A key of the
//! wrong type is an error that names it. Unknown tables are ignored (the file may carry notes and
//! tables of other engines).

use super::drive_design::RuleSet;
use toml::Value;

/// Why a rule file was refused.
#[derive(Debug, Clone, PartialEq)]
pub enum RulesError {
    Syntax(String),
    /// The key holds a value of the wrong type or an impossible number.
    BadValue(String),
    /// `[rule_set]` is missing or its `id` is empty.
    NoHeader,
}

impl std::fmt::Display for RulesError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Syntax(e) => write!(f, "rule file is not valid TOML: {e}"),
            Self::BadValue(k) => write!(f, "rule file value `{k}` is not usable"),
            Self::NoHeader => write!(f, "rule file has no [rule_set] id"),
        }
    }
}

impl std::error::Error for RulesError {}

fn get<'a>(v: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.').try_fold(v, |v, k| v.get(k))
}

fn number(v: &Value, path: &str, min_exclusive: f64) -> Result<Option<f64>, RulesError> {
    let Some(x) = get(v, path) else {
        return Ok(None);
    };
    let n = x
        .as_float()
        .or_else(|| x.as_integer().map(|i| i as f64))
        .filter(|n| n.is_finite() && *n > min_exclusive)
        .ok_or_else(|| RulesError::BadValue(path.to_owned()))?;
    Ok(Some(n))
}

fn list(v: &Value, path: &str) -> Result<Option<Vec<f64>>, RulesError> {
    let Some(x) = get(v, path) else {
        return Ok(None);
    };
    let bad = || RulesError::BadValue(path.to_owned());
    let items = x.as_array().ok_or_else(bad)?;
    let mut out = Vec::with_capacity(items.len());
    for i in items {
        let n = i
            .as_float()
            .or_else(|| i.as_integer().map(|n| n as f64))
            .filter(|n| n.is_finite() && *n > 0.0)
            .ok_or_else(bad)?;
        out.push(n);
    }
    if out.is_empty() || out.windows(2).any(|w| w[0] >= w[1]) {
        return Err(bad());
    }
    Ok(Some(out))
}

/// Reads a rule file. See the module doc.
pub fn parse_rule_set(text: &str) -> Result<RuleSet, RulesError> {
    let v = Value::Table(
        text.parse::<toml::Table>()
            .map_err(|e| RulesError::Syntax(e.message().to_owned()))?,
    );
    if get(&v, "rule_set.id")
        .and_then(Value::as_str)
        .is_none_or(str::is_empty)
    {
        return Err(RulesError::NoHeader);
    }
    let mut r = RuleSet::default();
    let set = |dst: &mut f64, path: &str, min: f64| -> Result<(), RulesError> {
        if let Some(n) = number(&v, path, min)? {
            *dst = n;
        }
        Ok(())
    };
    set(
        &mut r.protection_factor_bridge,
        "factors.protection_setting.bridge",
        0.0,
    )?;
    set(
        &mut r.protection_factor_crab,
        "factors.protection_setting.crab",
        0.0,
    )?;
    set(
        &mut r.protection_factor_hoist,
        "factors.protection_setting.hoist",
        0.0,
    )?;
    set(
        &mut r.contactor_factor_bridge,
        "factors.contactor.bridge",
        0.0,
    )?;
    set(&mut r.contactor_factor_crab, "factors.contactor.crab", 0.0)?;
    set(
        &mut r.contactor_factor_hoist,
        "factors.contactor.hoist",
        0.0,
    )?;
    set(
        &mut r.contactor_min_a,
        "factors.contactor.minimum_ac3_a",
        0.0,
    )?;
    set(&mut r.drive_factor, "factors.drive.value", 0.0)?;
    set(
        &mut r.external_k,
        "factors.external_device.k_cosphi_efficiency",
        0.0,
    )?;
    set(
        &mut r.transformer_k,
        "factors.external_device.transformer_230v_k",
        0.0,
    )?;
    set(
        &mut r.transformer_primary_factor,
        "factors.external_device.transformer_primary_factor",
        0.0,
    )?;
    set(&mut r.no_type_above_a, "ladder.breaker.above_a", 0.0)?;
    if let Some(l) = list(&v, "ladder.breaker.rated_a")? {
        r.ladder_breaker_a = l;
    }
    if let Some(l) = list(&v, "ladder.contactor.ac3_a")? {
        r.ladder_contactor_ac3_a = l;
    }
    if let Some(range) = list(&v, "ladder.breaker.setting_range")? {
        // `[low, 1.0]`: the breaker covers `low x In` up to `In`.
        if range.len() != 2 || range[1] != 1.0 || range[0] >= 1.0 {
            return Err(RulesError::BadValue("ladder.breaker.setting_range".into()));
        }
        r.ladder_setting_low = range[0];
    }
    if let Some(rows) = get(&v, "external_device.wire_size_by_breaker") {
        let bad = || RulesError::BadValue("external_device.wire_size_by_breaker".into());
        let rows = rows.as_array().ok_or_else(bad)?;
        let mut out = Vec::new();
        for row in rows {
            let pair = row.as_array().filter(|p| p.len() == 2).ok_or_else(bad)?;
            let n = |x: &Value| {
                x.as_float()
                    .or_else(|| x.as_integer().map(|i| i as f64))
                    .filter(|n| *n > 0.0)
            };
            out.push((n(&pair[0]).ok_or_else(bad)?, n(&pair[1]).ok_or_else(bad)?));
        }
        r.wire_by_breaker = out;
    }
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minimal_file_keeps_defaults() {
        let r = parse_rule_set("[rule_set]\nid = \"x\"\n").unwrap();
        assert_eq!(r, RuleSet::default());
    }

    #[test]
    fn overrides_are_read() {
        let r = parse_rule_set(
            "[rule_set]\nid = \"x\"\n[factors.contactor]\nbridge = 3.0\nhoist = 2\nminimum_ac3_a = 16\n\
             [factors.drive]\nvalue = 1.5\n[ladder.contactor]\nac3_a = [10, 20, 40]\n\
             [ladder.breaker]\nsetting_range = [0.7, 1.0]\n",
        )
        .unwrap();
        assert_eq!(r.contactor_factor_bridge, 3.0);
        assert_eq!(r.contactor_factor_hoist, 2.0);
        assert_eq!(r.contactor_min_a, 16.0);
        assert_eq!(r.drive_factor, 1.5);
        assert_eq!(r.ladder_contactor_ac3_a, vec![10.0, 20.0, 40.0]);
        assert_eq!(r.ladder_setting_low, 0.7);
        assert_eq!(r.contactor_factor_crab, 2.5);
    }

    #[test]
    fn bad_files_are_refused() {
        assert_eq!(
            parse_rule_set("[factors.drive]\nvalue = 2\n"),
            Err(RulesError::NoHeader)
        );
        assert!(matches!(
            parse_rule_set("[rule_set"),
            Err(RulesError::Syntax(_))
        ));
        let bad = |t: &str| parse_rule_set(&format!("[rule_set]\nid = \"x\"\n{t}"));
        assert!(matches!(
            bad("[factors.drive]\nvalue = \"two\"\n"),
            Err(RulesError::BadValue(_))
        ));
        assert!(matches!(
            bad("[factors.drive]\nvalue = -1\n"),
            Err(RulesError::BadValue(_))
        ));
        assert!(matches!(
            bad("[ladder.contactor]\nac3_a = [20, 10]\n"),
            Err(RulesError::BadValue(_))
        ));
    }

    /// The shipped reference rule file parses and equals the built-in defaults.
    #[test]
    fn reference_rule_file_matches_defaults() {
        let text = include_str!("../../tests/data/crane-drive.rules.toml");
        assert_eq!(parse_rule_set(text).unwrap(), RuleSet::default());
    }
}
