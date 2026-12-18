//! Reader and validator of the `standard-profile` content kind.

use toml::{Table, Value};

/// The allowed values of every row's `basis`.
pub const BASES: [&str; 4] = ["default", "derived", "doc", "assumed"];

#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub ruler_columns: u32,
    pub origin_mm: f64,
    pub column_width_mm: f64,
    /// `(role, y in mm)` helper lines of the page template.
    pub guides: Vec<(String, f64)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Rail {
    /// One or more rail names written on one row.
    pub names: Vec<String>,
    pub zone: String,
    pub meaning: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Strip {
    pub name: String,
    pub meaning: String,
    pub terminals: Vec<String>,
    /// Feeder kinds (or other blocks) whose terminals take two positions.
    pub duplicate_positions: Vec<String>,
    pub directions: Vec<String>,
    /// Directions per motion (`bridge`, `crab`, `hoist`) when the strip lists them that way.
    pub directions_by_motion: std::collections::BTreeMap<String, Vec<String>>,
    /// Terminals that are allocated only when their option is chosen.
    pub optional_terminals: Vec<String>,
    /// Terminal kinds of a per-direction strip, with `{direction}`.
    pub kinds: Vec<String>,
    /// Templates with `{motion}` and `{n}` repeated per motor after the base terminals.
    pub motor_block: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CableClass {
    pub letter: String,
    pub meaning: String,
}

/// A legacy function code of an existing project and the profile function it maps to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alias {
    pub legacy: String,
    pub scope: String,
    pub role: String,
}

/// What mapping the function codes of an existing project found.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AliasReport {
    /// `(legacy code, profile code)` of every code that was mapped.
    pub mapped: Vec<(String, String)>,
    /// Codes that are already profile codes.
    pub kept: Vec<String>,
    /// Codes that are neither: the engineer assigns them.
    pub unknown: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StandardProfile {
    pub id: String,
    pub version: i64,
    pub frame: Frame,
    pub rails: Vec<Rail>,
    pub strips: Vec<Strip>,
    pub cable_classes: Vec<CableClass>,
    /// Device name letters with their use.
    pub letters: Vec<(String, String)>,
    /// Suffix number of the first duplicate (2 gives `-Q05c`, `-Q05c2`).
    pub duplicate_start: u32,
    /// Prefix of a cable name and the text before `{class}` in `cables.pattern` (default `-W`).
    pub cable_prefix: String,
    /// Prefix of a location code (`+`) and its part tokens (`A{n}`, `A{n}H{u}`, ...).
    pub location_prefix: String,
    pub location_tokens: Vec<String>,
    /// Legacy function codes per role, for importing an existing project (`[[structure.alias]]`).
    pub aliases: Vec<Alias>,
    /// Function scopes with their role mnemonics (`[[structure.scope]]`).
    pub structure_scopes: Vec<(String, Vec<String>)>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ProfileError {
    Syntax(String),
    Missing(&'static str),
    Bad(String),
    Duplicate(String),
}

impl std::fmt::Display for ProfileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Syntax(e) => write!(f, "profile is not valid TOML: {e}"),
            Self::Missing(k) => write!(f, "profile lacks `{k}`"),
            Self::Bad(k) => write!(f, "profile value `{k}` is not usable"),
            Self::Duplicate(k) => write!(f, "profile names `{k}` twice"),
        }
    }
}

impl std::error::Error for ProfileError {}

fn s(v: &Value, k: &str) -> Option<String> {
    v.get(k).and_then(Value::as_str).map(str::to_owned)
}

fn strs(v: &Value, k: &str) -> Vec<String> {
    v.get(k)
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

fn rows<'a>(root: &'a Value, path: &[&str]) -> Vec<&'a Value> {
    let mut v = root;
    for k in path {
        match v.get(k) {
            Some(n) => v = n,
            None => return Vec::new(),
        }
    }
    v.as_array().map(|a| a.iter().collect()).unwrap_or_default()
}

fn unique<I: IntoIterator<Item = String>>(items: I) -> Result<(), ProfileError> {
    let mut seen = std::collections::HashSet::new();
    for i in items {
        if !seen.insert(i.clone()) {
            return Err(ProfileError::Duplicate(i));
        }
    }
    Ok(())
}

/// Every table that has a `basis` key must hold an allowed value; every row of a list of tables is
/// checked too.
fn check_bases(v: &Value, path: &str) -> Result<(), ProfileError> {
    match v {
        Value::Table(t) => {
            if let Some(b) = t.get("basis")
                && !b.as_str().is_some_and(|b| BASES.contains(&b))
            {
                return Err(ProfileError::Bad(format!("{path}.basis")));
            }
            for (k, x) in t {
                check_bases(x, &format!("{path}.{k}"))?;
            }
        }
        Value::Array(a) => {
            for (i, x) in a.iter().enumerate() {
                check_bases(x, &format!("{path}[{i}]"))?;
            }
        }
        _ => {}
    }
    Ok(())
}

impl StandardProfile {
    pub fn parse(text: &str) -> Result<Self, ProfileError> {
        let root = Value::Table(
            text.parse::<Table>()
                .map_err(|e| ProfileError::Syntax(e.message().to_owned()))?,
        );
        check_bases(&root, "")?;
        let prof = root
            .get("profile")
            .ok_or(ProfileError::Missing("[profile]"))?;
        let id = s(prof, "id")
            .filter(|i| !i.is_empty())
            .ok_or(ProfileError::Missing("profile.id"))?;
        let version = prof.get("version").and_then(Value::as_integer).unwrap_or(1);

        let fr = root.get("frame").ok_or(ProfileError::Missing("[frame]"))?;
        let num = |k: &str| {
            fr.get(k)
                .and_then(|x| x.as_float().or_else(|| x.as_integer().map(|i| i as f64)))
        };
        let cols = fr
            .get("ruler_columns")
            .and_then(Value::as_integer)
            .unwrap_or(0);
        let width = num("column_width_mm").unwrap_or(0.0);
        if !(1..=26).contains(&cols) {
            return Err(ProfileError::Bad("frame.ruler_columns".into()));
        }
        if width <= 0.0 {
            return Err(ProfileError::Bad("frame.column_width_mm".into()));
        }
        let guides = rows(&root, &["frame", "guide"])
            .into_iter()
            .filter_map(|g| {
                Some((
                    s(g, "role")?,
                    g.get("y_mm")
                        .and_then(|y| y.as_float().or_else(|| y.as_integer().map(|i| i as f64)))?,
                ))
            })
            .collect();
        let frame = Frame {
            ruler_columns: cols as u32,
            origin_mm: num("ruler_origin_mm").unwrap_or(0.0),
            column_width_mm: width,
            guides,
        };

        let rails: Vec<Rail> = rows(&root, &["rails", "rail"])
            .into_iter()
            .map(|r| Rail {
                names: s(r, "names")
                    .unwrap_or_default()
                    .split_whitespace()
                    .map(str::to_owned)
                    .collect(),
                zone: s(r, "zone").unwrap_or_default(),
                meaning: s(r, "meaning").unwrap_or_default(),
            })
            .collect();
        unique(rails.iter().flat_map(|r| r.names.iter().cloned()))?;

        let strips: Vec<Strip> = rows(&root, &["terminals", "strip"])
            .into_iter()
            .filter_map(|t| {
                Some(Strip {
                    name: s(t, "name")?,
                    meaning: s(t, "meaning").unwrap_or_default(),
                    terminals: strs(t, "terminals"),
                    duplicate_positions: strs(t, "duplicate_positions"),
                    directions: strs(t, "directions"),
                    directions_by_motion: t
                        .get("directions")
                        .and_then(Value::as_table)
                        .map(|m| {
                            m.iter()
                                .map(|(k, v)| {
                                    let list = v
                                        .as_array()
                                        .map(|a| {
                                            a.iter()
                                                .filter_map(|x| x.as_str().map(str::to_owned))
                                                .collect()
                                        })
                                        .unwrap_or_default();
                                    (k.clone(), list)
                                })
                                .collect()
                        })
                        .unwrap_or_default(),
                    optional_terminals: strs(t, "optional_terminals"),
                    kinds: strs(t, "kinds"),
                    motor_block: strs(t, "motor_block"),
                })
            })
            .collect();
        unique(strips.iter().map(|t| t.name.clone()))?;

        let cable_classes: Vec<CableClass> = rows(&root, &["cables", "class"])
            .into_iter()
            .filter_map(|c| {
                Some(CableClass {
                    letter: s(c, "letter")?,
                    meaning: s(c, "meaning").unwrap_or_default(),
                })
            })
            .collect();
        unique(cable_classes.iter().map(|c| c.letter.clone()))?;

        let letters: Vec<(String, String)> = rows(&root, &["naming", "letters"])
            .into_iter()
            .filter_map(|l| Some((s(l, "letter")?, s(l, "use").unwrap_or_default())))
            .collect();
        unique(letters.iter().map(|l| l.0.clone()))?;
        let duplicate_start = root
            .get("naming")
            .and_then(|n| n.get("duplicate_start"))
            .and_then(Value::as_integer)
            .unwrap_or(2)
            .max(2) as u32;

        let cable_prefix = root
            .get("cables")
            .and_then(|c| s(c, "pattern"))
            .and_then(|pat| pat.split("{class}").next().map(str::to_owned))
            .filter(|x| !x.is_empty())
            .unwrap_or_else(|| "-W".into());
        let location_prefix = root
            .get("location")
            .and_then(|l| s(l, "prefix"))
            .unwrap_or_else(|| "+".into());
        let location_tokens = rows(&root, &["location", "part"])
            .into_iter()
            .filter_map(|t| s(t, "token"))
            .collect();
        let aliases: Vec<Alias> = rows(&root, &["structure", "alias"])
            .into_iter()
            .filter_map(|a| {
                Some(Alias {
                    legacy: s(a, "legacy")?,
                    scope: s(a, "scope")?,
                    role: s(a, "role")?,
                })
            })
            .collect();
        unique(aliases.iter().map(|a| a.legacy.clone()))?;
        let structure_scopes = rows(&root, &["structure", "scope"])
            .into_iter()
            .filter_map(|sc| {
                let roles = sc
                    .get("roles")
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(Value::as_str)
                            .filter_map(|r| r.split_whitespace().next().map(str::to_owned))
                            .collect()
                    })
                    .unwrap_or_default();
                Some((s(sc, "scope")?, roles))
            })
            .collect();
        Ok(Self {
            id,
            version,
            frame,
            rails,
            strips,
            cable_classes,
            letters,
            duplicate_start,
            cable_prefix,
            location_prefix,
            location_tokens,
            aliases,
            structure_scopes,
        })
    }

    /// The profile function code (`{scope}{role}`) of a legacy code, if the profile lists it.
    pub fn alias(&self, legacy: &str) -> Option<String> {
        self.aliases
            .iter()
            .find(|a| a.legacy == legacy)
            .map(|a| format!("{}{}", a.scope, a.role))
    }

    /// Maps the function codes of an existing project and reports what could not be mapped.
    pub fn map_codes<'a>(&self, codes: impl IntoIterator<Item = &'a str>) -> AliasReport {
        let known: Vec<String> = self
            .structure_scopes
            .iter()
            .flat_map(|(scope, roles)| roles.iter().map(move |r| format!("{scope}{r}")))
            .collect();
        let mut out = AliasReport::default();
        for c in codes {
            if let Some(to) = self.alias(c) {
                out.mapped.push((c.to_owned(), to));
            } else if known.iter().any(|k| k == c) {
                out.kept.push(c.to_owned());
            } else {
                out.unknown.push(c.to_owned());
            }
        }
        out
    }

    pub fn strip(&self, name: &str) -> Option<&Strip> {
        self.strips.iter().find(|s| s.name == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub const NEUTRAL: &str = include_str!("data/neutral-crane-basic.standard.toml");

    #[test]
    fn neutral_profile_parses() {
        let p = StandardProfile::parse(NEUTRAL).unwrap();
        assert_eq!(p.id, "crane-basic");
        assert_eq!(p.frame.ruler_columns, 11);
        assert_eq!(p.frame.origin_mm, 24.0);
        assert_eq!(p.strips.len(), 11);
        assert!(p.strip("-T7").is_some());
        assert_eq!(
            p.strip("-T7").unwrap().directions_by_motion["bridge"],
            vec!["backward", "forward"]
        );
        assert_eq!(
            p.strip("-T2").unwrap().optional_terminals,
            vec!["BRK 1", "BRK 2"]
        );
        assert_eq!(p.cable_classes.len(), 13);
        assert!(p.rails.len() > 10);
        assert_eq!(p.duplicate_start, 2);
    }

    #[test]
    fn legacy_codes_map_through_the_aliases_and_the_rest_is_reported() {
        let text = format!(
            "{NEUTRAL}\n[[structure.alias]]\nlegacy = \"=OLD1\"\nscope = \"W\"\nrole = \"SUP\"\n"
        );
        let p = StandardProfile::parse(&text).unwrap();
        assert_eq!(p.alias("=OLD1").as_deref(), Some("WSUP"));
        let r = p.map_codes(["=OLD1", "WCTL", "=ZZZ"]);
        assert_eq!(r.mapped, vec![("=OLD1".to_owned(), "WSUP".to_owned())]);
        assert_eq!(r.kept, vec!["WCTL".to_owned()]);
        assert_eq!(r.unknown, vec!["=ZZZ".to_owned()]);
        let twice = format!(
            "{text}\n[[structure.alias]]\nlegacy = \"=OLD1\"\nscope = \"W\"\nrole = \"CTL\"\n"
        );
        assert!(StandardProfile::parse(&twice).is_err());
        assert!(StandardProfile::parse(NEUTRAL).unwrap().aliases.is_empty());
    }

    #[test]
    fn broken_profiles_are_refused() {
        assert!(matches!(
            StandardProfile::parse("[profile"),
            Err(ProfileError::Syntax(_))
        ));
        assert_eq!(
            StandardProfile::parse(""),
            Err(ProfileError::Missing("[profile]"))
        );
        let bad_basis = NEUTRAL.replacen("basis = \"default\"", "basis = \"guess\"", 1);
        assert!(matches!(
            StandardProfile::parse(&bad_basis),
            Err(ProfileError::Bad(_))
        ));
        let dup = format!(
            "{NEUTRAL}\n[[rails.rail]]\nnames = \"CE\"\nzone = \"x\"\nmeaning = \"x\"\nbasis = \"default\"\n"
        );
        assert_eq!(
            StandardProfile::parse(&dup),
            Err(ProfileError::Duplicate("CE".into()))
        );
        let cols = NEUTRAL.replace("ruler_columns = 11", "ruler_columns = 0");
        assert!(matches!(
            StandardProfile::parse(&cols),
            Err(ProfileError::Bad(_))
        ));
    }
}
