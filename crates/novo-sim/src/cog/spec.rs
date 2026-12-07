//! The `[behavior]` table of a device model, read strictly.
//!
//! A model file is shared between people, so it is untrusted input: unknown
//! keys, unknown kinds, a malformed address or terminal name, an oversized
//! table or a `program=` path that leaves the model's folder are all errors.
//! Nothing here touches the disk; see `files` for loading.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::program::{Address, Space};

/// Most bytes of TOML text a model may have.
pub const MAX_TOML_BYTES: usize = 32 * 1024;
/// Most bound inputs, outputs and parameters.
pub const MAX_BINDINGS: usize = 64;
/// Most terminal pairs in one binding.
pub const MAX_PAIRS: usize = 16;
/// Most terminal pairs in all the bindings of one cog.
pub const MAX_TOTAL_PAIRS: usize = 64;
/// Longest terminal designation.
pub const MAX_TERMINAL: usize = 16;
/// Longest `program=` path.
pub const MAX_PATH: usize = 128;

/// A model that cannot be used, with the reason a person can act on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CogError(pub String);

impl std::fmt::Display for CogError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for CogError {}

pub(crate) fn err<T>(text: impl Into<String>) -> Result<T, CogError> {
    Err(CogError(text.into()))
}

/// What an input bit senses on the device's terminals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sense {
    /// Two different potentials on the two terminals (a coil supply, a
    /// status supply).
    Powered { terminals: [String; 2] },
    /// Every pair is joined outside the device through closed contacts or
    /// wire (a dual-channel input loop, a start loop, an E-stop chain).
    ExternalPathsClosed { pairs: Vec<[String; 2]> },
}

/// What an output bit does on the device's terminals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Closes (or, at rest closed, opens) the contacts between the pairs.
    SwitchContacts {
        pairs: Vec<[String; 2]>,
        rest_closed: bool,
    },
    /// Puts the potential found on `source` onto `terminal` while the output
    /// is on and `reference` carries a different potential.
    DrivePotential {
        terminal: String,
        source: String,
        reference: String,
    },
}

/// A parameter the program can read: a number or a switch, set from the
/// model or, per device, from the device's `sim.cog.param.<name>` property.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Param {
    Number(f64),
    Bool(bool),
}

/// The validated behaviour of one model.
#[derive(Debug, Clone, PartialEq)]
pub struct CogSpec {
    /// Relative path of the Structured Text program, as written.
    pub program: String,
    pub inputs: BTreeMap<Address, Sense>,
    pub outputs: BTreeMap<Address, Action>,
    pub params: BTreeMap<String, Param>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Root {
    behavior: RawBehavior,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawBehavior {
    kind: String,
    program: String,
    #[serde(default)]
    inputs: BTreeMap<String, RawSense>,
    #[serde(default)]
    outputs: BTreeMap<String, RawAction>,
    #[serde(default)]
    params: BTreeMap<String, RawParam>,
}

#[derive(Deserialize)]
#[serde(tag = "sense", rename_all = "snake_case", deny_unknown_fields)]
enum RawSense {
    Powered { terminals: Vec<String> },
    ExternalPathsClosed { pairs: Vec<Vec<String>> },
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum RawAction {
    SwitchContacts {
        pairs: Vec<Vec<String>>,
        rest: String,
    },
    DrivePotential {
        terminal: String,
        source: String,
        reference: String,
    },
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RawParam {
    Bool(bool),
    Int(i64),
    Float(f64),
}

/// A terminal designation: 1 to 16 letters, digits and `_ + - . /`.
pub fn valid_terminal(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_TERMINAL
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_+-./".contains(c))
}

/// A parameter or variable name: a letter or `_`, then letters, digits, `_`.
fn valid_ident(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && name.len() <= 32
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn terminal(name: &str, what: &str) -> Result<String, CogError> {
    if valid_terminal(name) {
        Ok(name.to_owned())
    } else {
        err(format!("{what}: `{name}` is not a terminal designation"))
    }
}

fn two(list: &[String], what: &str) -> Result<[String; 2], CogError> {
    match list {
        [a, b] => Ok([terminal(a, what)?, terminal(b, what)?]),
        _ => err(format!("{what}: a pair needs exactly two terminals")),
    }
}

fn pairs(list: &[Vec<String>], what: &str) -> Result<Vec<[String; 2]>, CogError> {
    if list.is_empty() {
        return err(format!("{what}: no pairs"));
    }
    if list.len() > MAX_PAIRS {
        return err(format!("{what}: more than {MAX_PAIRS} pairs"));
    }
    let mut out: Vec<[String; 2]> = Vec::new();
    for p in list {
        let pair = two(p, what)?;
        // The same pair twice adds nothing.
        if !out.contains(&pair) {
            out.push(pair);
        }
    }
    Ok(out)
}

fn address(text: &str, space: Space, what: &str) -> Result<Address, CogError> {
    match Address::parse(text) {
        Some(a) if a.space == space && a.is_bit() && a.to_string() == text => Ok(a),
        _ => err(format!(
            "{what} `{text}` is not a bit address like {}",
            if space == Space::Input {
                "%IX0.0"
            } else {
                "%QX0.0"
            }
        )),
    }
}

impl CogSpec {
    /// Reads and validates the model's TOML text.
    pub fn parse(text: &str) -> Result<CogSpec, CogError> {
        if text.len() > MAX_TOML_BYTES {
            return err(format!("the model file is over {MAX_TOML_BYTES} bytes"));
        }
        let root: Root = toml::from_str(text).map_err(|e| CogError(format!("TOML: {e}")))?;
        let raw = root.behavior;
        if raw.kind != "plc_program" {
            return err(format!(
                "kind `{}` is not known (only `plc_program`)",
                raw.kind
            ));
        }
        validate_path(&raw.program)?;
        if raw.inputs.len() + raw.outputs.len() + raw.params.len() > MAX_BINDINGS {
            return err(format!("more than {MAX_BINDINGS} bindings and parameters"));
        }
        if raw.outputs.is_empty() {
            return err("the model has no outputs");
        }
        let mut inputs = BTreeMap::new();
        for (key, sense) in &raw.inputs {
            let a = address(key, Space::Input, "input")?;
            let what = format!("input {key}");
            let sense = match sense {
                RawSense::Powered { terminals } => Sense::Powered {
                    terminals: two(terminals, &what)?,
                },
                RawSense::ExternalPathsClosed { pairs: p } => Sense::ExternalPathsClosed {
                    pairs: pairs(p, &what)?,
                },
            };
            if inputs.insert(a, sense).is_some() {
                return err(format!("input {key} is written twice"));
            }
        }
        let mut outputs = BTreeMap::new();
        for (key, action) in &raw.outputs {
            let a = address(key, Space::Output, "output")?;
            let what = format!("output {key}");
            let action = match action {
                RawAction::SwitchContacts { pairs: p, rest } => Action::SwitchContacts {
                    pairs: pairs(p, &what)?,
                    rest_closed: match rest.as_str() {
                        "open" => false,
                        "closed" => true,
                        other => {
                            return err(format!(
                                "{what}: rest `{other}` is not `open` or `closed`"
                            ));
                        }
                    },
                },
                RawAction::DrivePotential {
                    terminal: t,
                    source,
                    reference,
                } => Action::DrivePotential {
                    terminal: terminal(t, &what)?,
                    source: terminal(source, &what)?,
                    reference: terminal(reference, &what)?,
                },
            };
            if outputs.insert(a, action).is_some() {
                return err(format!("output {key} is written twice"));
            }
        }
        let mut params = BTreeMap::new();
        for (name, value) in &raw.params {
            if !valid_ident(name) {
                return err(format!("parameter `{name}` is not a name"));
            }
            let value = match *value {
                RawParam::Bool(b) => Param::Bool(b),
                RawParam::Int(i) => Param::Number(i as f64),
                RawParam::Float(f) if f.is_finite() => Param::Number(f),
                RawParam::Float(_) => return err(format!("parameter `{name}` is not finite")),
            };
            params.insert(name.clone(), value);
        }
        let total: usize = inputs
            .values()
            .map(|s| match s {
                Sense::Powered { .. } => 1,
                Sense::ExternalPathsClosed { pairs } => pairs.len(),
            })
            .chain(outputs.values().map(|a| match a {
                Action::SwitchContacts { pairs, .. } => pairs.len(),
                Action::DrivePotential { .. } => 1,
            }))
            .sum();
        if total > MAX_TOTAL_PAIRS {
            return err(format!("more than {MAX_TOTAL_PAIRS} terminal pairs in all"));
        }
        Ok(CogSpec {
            program: raw.program,
            inputs,
            outputs,
            params,
        })
    }
}

/// The rules for `program=`: a relative path of plain names that stays in
/// the model's own folder and ends in `.st`. Checked on the text, before the
/// disk is looked at; loading checks again what the disk resolves to.
pub fn validate_path(path: &str) -> Result<(), CogError> {
    if path.is_empty() {
        return err("program= is empty");
    }
    if path.len() > MAX_PATH {
        return err(format!("program= is longer than {MAX_PATH} characters"));
    }
    if path.starts_with('/') || path.starts_with('\\') || path.starts_with('~') {
        return err("program= must be a path inside the model's folder, not an absolute one");
    }
    if path.contains(':') || path.contains('\\') || path.contains('\0') {
        return err("program= may only use `/` between folder names, and no drive letter");
    }
    for part in path.split('/') {
        if part.is_empty() || part == "." || part == ".." {
            return err("program= may not contain empty, `.` or `..` parts");
        }
        if part.starts_with('.') && part != ".." {
            // Hidden files are never programs.
            return err("program= may not name a hidden file or folder");
        }
        if !part
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_-. ".contains(c))
        {
            return err(format!("program= part `{part}` has characters not allowed"));
        }
        if part.ends_with('.') || part.ends_with(' ') {
            // Windows drops these, so two names would mean one file.
            return err("program= parts may not end with a dot or a space");
        }
        if part.contains('~') {
            // 8.3 short names: one file, two spellings.
            return err("program= may not use `~` in a name");
        }
        let stem = part
            .split('.')
            .next()
            .unwrap_or("")
            .trim_end()
            .to_ascii_uppercase();
        if matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || (stem.len() == 4
                && (stem.starts_with("COM") || stem.starts_with("LPT"))
                && stem.as_bytes()[3].is_ascii_digit())
        {
            return err("program= names a reserved device name");
        }
    }
    if !path.to_ascii_lowercase().ends_with(".st") {
        return err("program= must be a `.st` file");
    }
    Ok(())
}
