//! Pin templates per device class: the standard connection designations a
//! device of a function type normally has (coil `A1 A2`, motor `U1 V1 W1`,
//! motor brake `BD1 BD2`, breaker poles `1 2 3 4 5 6`).
//!
//! A template lists one or more [`PinSet`]s, each a valid way to name the
//! pins of that class (a motor with three terminals, with six, a
//! pole-changing motor). Names are strings, never numbers: `1U`, `BD1`,
//! `1L1` and `A1` all occur. The names follow the generic IEC conventions
//! (IEC 61666 / EN 50005 for contactors and relays, IEC 60034-8 for
//! machines, IEC 60947 for switching devices and IEC 60076 for
//! transformers). Contacts are not here: their numbering is checked per
//! contact (novo-checks `ContactType`).
//!
//! The templates are used to keep the built-in library consistent (a test
//! walks every symbol), to check pins on the sheet and the terminal names of
//! an assigned part (novo-checks `PinNames`) and to name the right pins when
//! a deviation is reported.

use std::sync::OnceLock;

/// Other pin names a set accepts besides its listed ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Extra {
    /// Contact numbers: two digits, the first the position, the second 1 to 8
    /// (`13`, `24`, `41`).
    Contacts,
    /// A name that starts with this text and goes on with digits (`S11`,
    /// `Y2`).
    Series(&'static str),
    /// A plain number, optionally with a decimal point: a tap named after
    /// its nameplate (`115`, `2.3`).
    Number,
}

impl Extra {
    fn accepts(self, name: &str) -> bool {
        match self {
            Extra::Contacts => {
                let b = name.as_bytes();
                b.len() == 2 && (b'1'..=b'9').contains(&b[0]) && (b'1'..=b'8').contains(&b[1])
            }
            Extra::Number => {
                name.len() <= 6
                    && name.as_bytes().first().is_some_and(u8::is_ascii_digit)
                    && name.bytes().filter(|b| *b == b'.').count() <= 1
                    && !name.ends_with('.')
                    && name.bytes().all(|b| b.is_ascii_digit() || b == b'.')
            }
            Extra::Series(prefix) => name
                .strip_prefix(prefix)
                .is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit())),
        }
    }
}

/// One valid way to name the pins of a device class.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinSet {
    /// Plain name of the variant, for messages (`six terminals`).
    pub name: String,
    /// Pins that must be there.
    pub required: Vec<String>,
    /// Pins that may be there.
    pub optional: Vec<String>,
    /// Further names accepted by pattern.
    pub extras: Vec<Extra>,
}

impl PinSet {
    fn new(name: &str, required: &[&str], optional: &[&str]) -> PinSet {
        PinSet {
            name: name.to_owned(),
            required: required.iter().map(|s| (*s).to_owned()).collect(),
            optional: optional.iter().map(|s| (*s).to_owned()).collect(),
            extras: Vec::new(),
        }
    }

    fn with_extras(mut self, extras: &[Extra]) -> PinSet {
        self.extras = extras.to_vec();
        self
    }

    fn knows(&self, name: &str) -> bool {
        self.required.iter().any(|r| r == name)
            || self.optional.iter().any(|o| o == name)
            || self.extras.iter().any(|e| e.accepts(name))
    }

    /// Whether `pins` is a valid naming under this set.
    pub fn accepts(&self, pins: &[&str]) -> bool {
        self.required.iter().all(|r| pins.contains(&r.as_str()))
            && pins.iter().all(|p| self.knows(p))
    }

    /// The pin names of the set in plain text: required, then optional in
    /// brackets (`U1 V1 W1 [PE]`).
    pub fn describe(&self) -> String {
        let mut parts: Vec<String> = self.required.clone();
        if !self.optional.is_empty() {
            parts.push(format!("[{}]", self.optional.join(" ")));
        }
        parts.join(" ")
    }
}

/// The pin names of one device class.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinTemplate {
    /// Short id of the class (`coil`, `motor.ac3`).
    pub class: String,
    /// Plain name for messages (`coil`, `three-phase motor`).
    pub label: String,
    /// The symbol function types the template covers: the function itself
    /// and everything below it (`coil` covers `coil.relay`), unless a longer
    /// template matches.
    pub functions: Vec<String>,
    /// Valid pin namings, preferred first.
    pub sets: Vec<PinSet>,
}

/// How a pin list differs from the template of its class.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deviation {
    pub class: String,
    pub label: String,
    /// The set that is closest to the pins.
    pub closest: String,
    /// What that set looks like (`A1 A2`).
    pub closest_pins: String,
    /// Pins of the closest set that are missing.
    pub missing: Vec<String>,
    /// Pins the closest set does not know.
    pub unexpected: Vec<String>,
}

impl Deviation {
    /// One plain sentence: what is wrong and what the class normally uses.
    pub fn message(&self) -> String {
        let mut what = Vec::new();
        if !self.unexpected.is_empty() {
            what.push(format!("pin {} is not usual", self.unexpected.join(", ")));
        }
        if !self.missing.is_empty() {
            what.push(format!("pin {} is missing", self.missing.join(", ")));
        }
        format!(
            "{}: {}; a {} is usually {} ({})",
            self.label,
            what.join(" and "),
            self.label,
            self.closest_pins,
            self.closest
        )
    }
}

fn poles(max: usize, optional: &[&str]) -> Vec<PinSet> {
    let mut sets = Vec::new();
    for n in 1..=max {
        let plain: Vec<String> = (1..=2 * n).map(|i| i.to_string()).collect();
        let plain: Vec<&str> = plain.iter().map(String::as_str).collect();
        sets.push(PinSet::new(&format!("{n} pole"), &plain, optional));
    }
    for n in 1..=max {
        let marked: Vec<String> = (1..=n)
            .flat_map(|k| [format!("{}L{k}", 2 * k - 1), format!("{}T{k}", 2 * k)])
            .collect();
        let marked: Vec<&str> = marked.iter().map(String::as_str).collect();
        sets.push(PinSet::new(
            &format!("{n} pole, marked L and T"),
            &marked,
            optional,
        ));
    }
    sets
}

fn t(
    class: &'static str,
    label: &'static str,
    functions: &[&'static str],
    sets: Vec<PinSet>,
) -> PinTemplate {
    PinTemplate {
        class: class.to_owned(),
        label: label.to_owned(),
        functions: functions.iter().map(|f| (*f).to_owned()).collect(),
        sets,
    }
}

fn build() -> Vec<PinTemplate> {
    let motor_extra = ["PE", "T1", "T2", "BD1", "BD2"];
    vec![
        t(
            "coil.brake",
            "brake coil",
            &["coil.brake"],
            vec![
                PinSet::new("coil", &["A1", "A2"], &[]),
                PinSet::new("motor brake", &["BD1", "BD2"], &[]),
            ],
        ),
        t(
            "coil",
            "coil",
            &["coil"],
            vec![PinSet::new("coil", &["A1", "A2"], &["A3", "PE"])],
        ),
        t(
            "motor.ac3",
            "three-phase motor",
            &["motor.ac3"],
            vec![
                PinSet::new("three terminals", &["U1", "V1", "W1"], &motor_extra),
                PinSet::new(
                    "six terminals, star or delta",
                    &["U1", "V1", "W1", "U2", "V2", "W2"],
                    &motor_extra,
                ),
                PinSet::new(
                    "pole-changing, two windings",
                    &["1U", "1V", "1W", "2U", "2V", "2W"],
                    &motor_extra,
                ),
            ],
        ),
        t(
            "motor.ac1",
            "single-phase motor",
            &["motor.ac1"],
            vec![
                PinSet::new("main winding", &["U1", "U2"], &["PE"]),
                PinSet::new(
                    "main and auxiliary winding",
                    &["U1", "U2", "Z1", "Z2"],
                    &["PE"],
                ),
            ],
        ),
        t(
            "motor.dc",
            "DC motor",
            &["motor.dc"],
            vec![PinSet::new(
                "armature",
                &["A1", "A2"],
                &[
                    "B1", "B2", "C1", "C2", "D1", "D2", "E1", "E2", "F1", "F2", "PE",
                ],
            )],
        ),
        t(
            "contact.main",
            "main contact",
            &["contact.main"],
            poles(4, &[]),
        ),
        t(
            "protection.neutral",
            "breaker with neutral",
            &["protection.mcb", "protection.rcd", "protection.rcbo"],
            poles(4, &["N", "N'"]),
        ),
        t(
            "protection.overload",
            "overload relay",
            &["protection.overload"],
            poles(3, &["95", "96", "97", "98"]),
        ),
        t(
            "protection.poles",
            "protective device",
            &[
                "protection.fuse",
                "protection.fuse_switch",
                "protection.mpcb",
                "protection.mcp",
            ],
            poles(4, &[]),
        ),
        t(
            "switch.poles",
            "switch",
            &[
                "switch.disconnector",
                "switch.switch_disconnector",
                "switch.main",
            ],
            poles(4, &[]),
        ),
        t(
            "converter.vfd",
            "frequency drive",
            &["converter.vfd"],
            vec![PinSet::new(
                "mains and motor",
                &["L1", "L2", "L3", "U", "V", "W"],
                &["PE", "PE2", "DC+", "DC-"],
            )],
        ),
        t(
            "converter.soft_starter",
            "soft starter",
            &["converter.soft_starter"],
            vec![PinSet::new(
                "marked L and T",
                &["1L1", "3L2", "5L3", "2T1", "4T2", "6T3"],
                &["PE"],
            )],
        ),
        t(
            "converter.ac_dc",
            "power supply",
            &["converter.ac_dc", "converter.ac_dc.dual"],
            vec![
                PinSet::new("single phase in, DC out", &["L", "N", "L+", "L-"], &["PE"]),
                PinSet::new(
                    "three phase in, DC out",
                    &["L1", "L2", "L3", "L+", "L-"],
                    &["N", "PE"],
                ),
                PinSet::new(
                    "single phase in, dual rail out",
                    &["L", "N", "L+", "M", "L-"],
                    &["PE"],
                ),
                PinSet::new(
                    "single phase in, DC out (M)",
                    &["L", "N", "L+", "M"],
                    &["PE"],
                ),
                PinSet::new(
                    "three phase in, DC out (M)",
                    &["L1", "L2", "L3", "L+", "M"],
                    &["N", "PE"],
                ),
            ],
        ),
        t(
            "transformer.1ph",
            "single-phase transformer",
            &["transformer.1ph", "transformer.1ph.ct"],
            vec![
                PinSet::new(
                    "primary 1.1, secondary L+ L-",
                    &["1.1", "1.2", "L+", "L-"],
                    // M: centre tap; 380, 415, 115: tap marks of a multi-tap coil drawing.
                    &["PE", "M", "380", "415", "115"],
                )
                // Taps the user added to a device (novo-wiring `taps`).
                .with_extras(&[Extra::Number]),
                PinSet::new(
                    "primary 1U, secondary L+ L-",
                    &["1U1", "1U2", "L+", "L-"],
                    &["PE"],
                ),
                PinSet::new("centre tap", &["1.1", "1.2", "L+", "M", "L-"], &["PE"]),
                PinSet::new(
                    "primary 1U, secondary 2U",
                    &["1U1", "1U2", "2U1", "2U2"],
                    &["PE"],
                ),
                PinSet::new("winding 1 and 2", &["1.1", "1.2", "2.1", "2.2"], &["PE"]),
            ],
        ),
        t(
            "transformer.3ph",
            "three-phase transformer",
            &["transformer.3ph"],
            vec![PinSet::new(
                "primary 1, secondary 2",
                &["1U", "1V", "1W", "2U", "2V", "2W"],
                &["1N", "2N", "3U", "3V", "3W", "PE"],
            )],
        ),
        t(
            "transformer.current",
            "current transformer",
            &["transformer.current"],
            vec![PinSet::new(
                "primary P, secondary S",
                &["P1", "P2", "S1", "S2"],
                &[],
            )],
        ),
        t(
            "passive.diode",
            "diode",
            &["passive.diode"],
            vec![PinSet::new("anode, cathode", &["A", "K"], &[])],
        ),
        t(
            "passive.thyristor",
            "thyristor",
            &["passive.thyristor"],
            vec![PinSet::new("anode, cathode, gate", &["A", "K", "G"], &[])],
        ),
        t(
            "passive.rectifier",
            "rectifier",
            &["passive.rectifier"],
            vec![PinSet::new("bridge", &["~1", "~2", "+", "-"], &[])],
        ),
        t(
            "sensor.proximity",
            "three-wire sensor",
            &[
                "sensor.inductive",
                "sensor.capacitive",
                "sensor.photoelectric",
            ],
            vec![PinSet::new("supply and output", &["1", "3", "4"], &["2"])],
        ),
        t(
            "signal.lamp",
            "lamp",
            &["signal.lamp", "signal.beacon"],
            vec![PinSet::new("lamp", &["X1", "X2"], &[])],
        ),
        t(
            "safety.relay",
            "safety relay",
            &["safety.relay"],
            vec![
                PinSet::new("supply and contacts", &["A1", "A2"], &[]).with_extras(&[
                    Extra::Contacts,
                    Extra::Series("S"),
                    Extra::Series("Y"),
                    Extra::Series("X"),
                ]),
            ],
        ),
    ]
}

/// Every template, in the order they are listed here.
pub fn templates() -> &'static [PinTemplate] {
    static ALL: OnceLock<Vec<PinTemplate>> = OnceLock::new();
    ALL.get_or_init(build)
}

fn covers(prefix: &str, function: &str) -> bool {
    function == prefix
        || function
            .strip_prefix(prefix)
            .is_some_and(|rest| rest.starts_with('.'))
}

fn best_in<'a>(list: &'a [PinTemplate], function: &str) -> Option<&'a PinTemplate> {
    list.iter()
        .filter_map(|tpl| {
            tpl.functions
                .iter()
                .filter(|f| covers(f, function))
                .map(String::len)
                .max()
                .map(|len| (len, tpl))
        })
        .max_by_key(|(len, _)| *len)
        .map(|(_, tpl)| tpl)
}

/// The built-in template of a symbol function type: the one with the longest
/// matching function, so `coil.brake` wins over `coil` for a brake coil.
pub fn template_for(function: &str) -> Option<&'static PinTemplate> {
    best_in(templates(), function)
}

/// Like [`template_for`], but a company template that covers `function`
/// replaces the built-in one, whatever its function length.
pub fn template_with<'a>(company: &'a [PinTemplate], function: &str) -> Option<&'a PinTemplate> {
    best_in(company, function).or_else(|| template_for(function))
}

/// How `pins` differs from the template of `function`, or `None` when it
/// follows the template (any of its sets) or the function has no template.
pub fn check_pins(function: &str, pins: &[&str]) -> Option<Deviation> {
    check_pins_with(&[], function, pins)
}

/// [`check_pins`] with the company templates of a project in front of the
/// built-in ones.
pub fn check_pins_with(
    company: &[PinTemplate],
    function: &str,
    pins: &[&str],
) -> Option<Deviation> {
    let tpl = template_with(company, function)?;
    if tpl.sets.iter().any(|s| s.accepts(pins)) {
        return None;
    }
    let (set, missing, unexpected) = tpl
        .sets
        .iter()
        .map(|s| {
            let missing: Vec<String> = s
                .required
                .iter()
                .filter(|r| !pins.contains(&r.as_str()))
                .cloned()
                .collect();
            let unexpected: Vec<String> = pins
                .iter()
                .filter(|p| !s.knows(p))
                .map(|p| (*p).to_owned())
                .collect();
            (s, missing, unexpected)
        })
        .min_by_key(|(_, m, u)| m.len() + u.len())?;
    Some(Deviation {
        class: tpl.class.clone(),
        label: tpl.label.clone(),
        closest: set.name.clone(),
        closest_pins: set.describe(),
        missing,
        unexpected,
    })
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct FileSet {
    name: String,
    #[serde(default)]
    required: Vec<String>,
    #[serde(default)]
    optional: Vec<String>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct FileClass {
    id: String,
    #[serde(default)]
    label: String,
    functions: Vec<String>,
    set: Vec<FileSet>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default)]
    class: Vec<FileClass>,
}

/// Reads company pin templates from TOML text, one `[[class]]` per device
/// class with `id`, `label`, the symbol `functions` it covers and one or more
/// `[[class.set]]` with `name`, `required` and `optional` pin names:
///
/// ```toml
/// [[class]]
/// id = "motor.brake"
/// label = "brake motor"
/// functions = ["motor.ac3"]
/// [[class.set]]
/// name = "three terminals and brake"
/// required = ["U1", "V1", "W1", "BD1", "BD2"]
/// optional = ["PE"]
/// ```
///
/// A class replaces the built-in template for the functions it covers. The
/// error names what is wrong in plain words, for the person who typed it.
pub fn parse_company_templates(text: &str) -> Result<Vec<PinTemplate>, String> {
    let file: File = toml::from_str(text).map_err(|e| e.message().to_owned())?;
    let mut out = Vec::new();
    for class in file.class {
        let id = class.id.trim().to_owned();
        if id.is_empty() {
            return Err("a class has no id".into());
        }
        if class.functions.is_empty() || class.functions.iter().any(|f| f.trim().is_empty()) {
            return Err(format!(
                "class {id} needs at least one function, like coil.relay"
            ));
        }
        if class.set.is_empty() {
            return Err(format!("class {id} needs at least one [[class.set]]"));
        }
        let mut sets = Vec::new();
        for set in class.set {
            let clean = |names: Vec<String>| -> Vec<String> {
                names.into_iter().map(|n| n.trim().to_owned()).collect()
            };
            let (required, optional) = (clean(set.required), clean(set.optional));
            if required.is_empty() {
                return Err(format!(
                    "set {} of class {id} has no required pins",
                    set.name
                ));
            }
            let mut seen = std::collections::HashSet::new();
            for name in required.iter().chain(&optional) {
                if name.is_empty() {
                    return Err(format!(
                        "set {} of class {id} has an empty pin name",
                        set.name
                    ));
                }
                if !seen.insert(name.as_str()) {
                    return Err(format!(
                        "set {} of class {id} lists pin {name} twice",
                        set.name
                    ));
                }
            }
            sets.push(PinSet {
                name: set.name,
                required,
                optional,
                extras: Vec::new(),
            });
        }
        out.push(PinTemplate {
            label: if class.label.trim().is_empty() {
                id.clone()
            } else {
                class.label.trim().to_owned()
            },
            class: id,
            functions: class
                .functions
                .iter()
                .map(|f| f.trim().to_owned())
                .collect(),
            sets,
        });
    }
    Ok(out)
}

/// Pins to rename so that a pin list follows the template of its class.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Renames {
    /// The valid set the names are renamed to.
    pub set: String,
    /// `(old, new)` for each pin to rename.
    pub renames: Vec<(String, String)>,
}

fn squash(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// The renames that bring `pins` to the closest valid set of the template
/// of `function`, or `None` when there is nothing to rename (the pins already
/// follow it, or the function has no template) or when the right names cannot
/// be told with certainty.
///
/// A pin is renamed only where the match is clear: an unusual name that
/// differs from a missing one only in case, spacing or punctuation (`a1`,
/// `U 1`), a name the missing one starts with (`U` for `U1`) when that is the
/// only candidate, or the single unusual pin against the single missing one.
/// Several guesses by position are never made, and every missing pin must be
/// covered, so a rename never leaves the pins half way.
pub fn suggest_renames(function: &str, pins: &[&str]) -> Option<Renames> {
    suggest_renames_with(&[], function, pins)
}

/// [`suggest_renames`] with the company templates of a project.
pub fn suggest_renames_with(
    company: &[PinTemplate],
    function: &str,
    pins: &[&str],
) -> Option<Renames> {
    let dev = check_pins_with(company, function, pins)?;
    if dev.missing.is_empty() || dev.unexpected.len() < dev.missing.len() {
        return None;
    }
    let mut missing = dev.missing.clone();
    let mut unexpected = dev.unexpected.clone();
    let mut renames: Vec<(String, String)> = Vec::new();
    let mut take =
        |old: &str, new: &str, missing: &mut Vec<String>, unexpected: &mut Vec<String>| {
            renames.push((old.to_owned(), new.to_owned()));
            missing.retain(|m| m != new);
            unexpected.retain(|u| u != old);
        };
    // Same letters and digits.
    for m in missing.clone() {
        let hits: Vec<String> = unexpected
            .iter()
            .filter(|u| squash(u) == squash(&m))
            .cloned()
            .collect();
        if let [one] = hits.as_slice() {
            take(one, &m, &mut missing, &mut unexpected);
        }
    }
    // The unusual name is the start of exactly one missing name.
    for u in unexpected.clone() {
        let hits: Vec<String> = missing
            .iter()
            .filter(|m| squash(m).starts_with(&squash(&u)) && !squash(&u).is_empty())
            .cloned()
            .collect();
        let rivals = unexpected
            .iter()
            .filter(|o| squash(&hits.first().cloned().unwrap_or_default()).starts_with(&squash(o)))
            .count();
        if let [one] = hits.as_slice()
            && rivals == 1
        {
            take(&u, one, &mut missing, &mut unexpected);
        }
    }
    // One left on each side.
    if let ([m], [u]) = (missing.clone().as_slice(), unexpected.clone().as_slice()) {
        take(u, m, &mut missing, &mut unexpected);
    }
    if !missing.is_empty() {
        return None;
    }
    // The renamed list must now follow the template.
    let renamed: Vec<String> = pins
        .iter()
        .map(|p| {
            renames
                .iter()
                .find(|(old, _)| old == p)
                .map_or((*p).to_owned(), |(_, new)| new.clone())
        })
        .collect();
    let renamed: Vec<&str> = renamed.iter().map(String::as_str).collect();
    check_pins_with(company, function, &renamed)
        .is_none()
        .then_some(Renames {
            set: dev.closest,
            renames,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coil_and_brake() {
        assert!(check_pins("coil.contactor", &["A1", "A2"]).is_none());
        assert!(check_pins("coil.brake", &["BD1", "BD2"]).is_none());
        let d = check_pins("coil.relay", &["A1", "B2"]).unwrap();
        assert_eq!(d.missing, ["A2"]);
        assert_eq!(d.unexpected, ["B2"]);
        assert!(d.message().contains("coil"));
    }

    #[test]
    fn motor_sets_and_optional_pins() {
        assert!(check_pins("motor.ac3", &["U1", "V1", "W1"]).is_none());
        assert!(check_pins("motor.ac3", &["U1", "V1", "W1", "PE", "BD1", "BD2"]).is_none());
        assert!(check_pins("motor.ac3", &["1U", "1V", "1W", "2U", "2V", "2W", "PE"]).is_none());
        let d = check_pins("motor.ac3", &["U", "V", "W"]).unwrap();
        assert_eq!(d.missing, ["U1", "V1", "W1"]);
    }

    #[test]
    fn poles_either_numbering() {
        assert!(check_pins("protection.mcb", &["1", "2", "3", "4", "5", "6"]).is_none());
        assert!(check_pins("protection.mcb", &["1L1", "2T1", "3L2", "4T2"]).is_none());
        assert!(check_pins("protection.mcb", &["1", "2", "3"]).is_some());
    }

    #[test]
    fn contacts_have_no_template_and_unknown_functions_pass() {
        assert!(template_for("contact.no").is_none());
        assert!(check_pins("misc.thing", &["Q"]).is_none());
    }

    #[test]
    fn longest_function_wins() {
        assert_eq!(template_for("coil.brake").unwrap().class, "coil.brake");
        assert_eq!(template_for("coil.timer.on_delay").unwrap().class, "coil");
    }

    #[test]
    fn renames_only_where_the_match_is_clear() {
        let r = suggest_renames("motor.ac3", &["U", "V", "W", "PE"]).unwrap();
        assert_eq!(
            r.renames,
            [("U", "U1"), ("V", "V1"), ("W", "W1")].map(|(a, b)| (a.to_owned(), b.to_owned()))
        );
        let r = suggest_renames("coil.relay", &["a1", "A2"]).unwrap();
        assert_eq!(r.renames, [("a1".to_owned(), "A1".to_owned())]);
        let r = suggest_renames("coil.relay", &["A1", "B2"]).unwrap();
        assert_eq!(r.renames, [("B2".to_owned(), "A2".to_owned())]);
        // Following the template, no template, or a guess by position.
        assert!(suggest_renames("coil.relay", &["A1", "A2"]).is_none());
        assert!(suggest_renames("contact.no", &["x", "y"]).is_none());
        assert!(suggest_renames("transformer.1ph", &["P", "Q", "R", "S"]).is_none());
    }

    #[test]
    fn company_templates_replace_the_built_in_ones() {
        let text = r#"
[[class]]
id = "motor.brake"
label = "brake motor"
functions = ["motor.ac3"]
[[class.set]]
name = "three terminals and brake"
required = ["U1", "V1", "W1", "BD1", "BD2"]
optional = ["PE"]
"#;
        let company = parse_company_templates(text).unwrap();
        // The built-in template takes three terminals alone; the company one wants the brake.
        assert!(check_pins("motor.ac3", &["U1", "V1", "W1"]).is_none());
        let d = check_pins_with(&company, "motor.ac3", &["U1", "V1", "W1"]).unwrap();
        assert_eq!(d.missing, ["BD1", "BD2"]);
        assert_eq!(d.label, "brake motor");
        assert!(
            check_pins_with(&company, "motor.ac3", &["U1", "V1", "W1", "BD1", "BD2"]).is_none()
        );
        // Other functions keep the built-in templates.
        assert!(check_pins_with(&company, "coil.relay", &["A1", "A2"]).is_none());
    }

    #[test]
    fn company_template_text_errors_are_plain() {
        let err = |t: &str| parse_company_templates(t).unwrap_err();
        assert!(
            err(
                "[[class]]\nid = \"x\"\nfunctions = []\n[[class.set]]\nname=\"a\"\nrequired=[\"1\"]"
            )
            .contains("function")
        );
        assert!(err("[[class]]\nid = \"x\"\nfunctions = [\"coil\"]").contains("set"));
        assert!(err("[[class]]\nid = \"x\"\nfunctions = [\"coil\"]\n[[class.set]]\nname=\"a\"\nrequired=[\"1\",\"1\"]").contains("twice"));
        assert!(err("not toml at all [").len() > 3);
        assert!(parse_company_templates("").unwrap().is_empty());
    }

    #[test]
    fn safety_relay_takes_contacts_and_inputs() {
        let pins = ["A1", "S11", "S12", "A2", "13", "14", "23", "24", "41", "42"];
        assert!(check_pins("safety.relay", &pins).is_none());
        assert!(check_pins("safety.relay", &["A1", "S11"]).is_some());
    }
}

#[cfg(test)]
mod inline_tests {
    use super::*;

    #[test]
    fn inline_tables_are_read() {
        let t = "class = [{ id = 'motor.brake', label = 'brake motor', functions = ['motor.ac3'], set = [{ name = 'with brake', required = ['U1', 'V1', 'W1', 'BD1', 'BD2'] }] }]";
        let c = parse_company_templates(t).unwrap();
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].sets[0].required.len(), 5);
    }
}
