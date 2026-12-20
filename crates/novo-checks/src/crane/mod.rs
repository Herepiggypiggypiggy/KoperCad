//! Crane project checks (rule pack "crane checks", groups A to J).
//!
//! A pure engine over a plain-data [`Model`]: no project file, no UI. An adapter fills the model
//! from a project (or from an exported exchange file for group A) and calls [`run`]. Every check has
//! an id ([`CATALOGUE`]), a default severity that [`Settings`] can override from the rules file, and
//! a message that names the subject and the numbers behind the finding. Checks never edit anything.
//!
//! Thresholds live in one table per group in `data/crane-checks.rules.toml`: a recurring warning in a
//! good project is fixed by correcting the table, not by ignoring it. Where a check states no
//! severity the default is `warning` (`error` where a wrong result breaks an import or a function).
//!
//! Group I (manual checks) is not a check but a commissioning checklist ([`checklist`]); group J
//! (export lessons for generators) is documentation ([`LESSONS`]).

mod a_export;
pub mod adapter;
mod adapter_geometry;
mod adapter_nets;
mod adapter_paths;
mod b_drawing;
mod c_connections;
mod e_safety;
mod f_naming;
mod g_parts;
mod h_docs;
mod i_manual;
mod model;
mod report;
mod settings;
pub mod trace;

pub mod sizing;

pub use i_manual::{CHECKLIST, ChecklistItem, LESSONS, Lesson, checklist, checklist_markdown};
pub use model::*;
pub use report::{MAPPING, Mapping, ReportOptions, catalogue_markdown, report_markdown};
pub use settings::{ASettings, BSettings, DEFAULT_RULES, DSettings, Settings, SettingsError};

use std::fmt;

/// Check group letter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Group {
    /// File and integrity (exchange-file export only).
    A,
    /// Drawing rules.
    B,
    /// Connections.
    C,
    /// Electrical sizing.
    D,
    /// Safety functions.
    E,
    /// Naming.
    F,
    /// Parts.
    G,
    /// Documentation.
    H,
}

impl Group {
    pub fn letter(self) -> char {
        match self {
            Group::A => 'A',
            Group::B => 'B',
            Group::C => 'C',
            Group::D => 'D',
            Group::E => 'E',
            Group::F => 'F',
            Group::G => 'G',
            Group::H => 'H',
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Group::A => "File and integrity",
            Group::B => "Drawing rules",
            Group::C => "Connections",
            Group::D => "Electrical sizing",
            Group::E => "Safety functions",
            Group::F => "Naming",
            Group::G => "Parts",
            Group::H => "Documentation",
        }
    }
}

/// How serious a finding is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    Info,
    Warning,
    Error,
}

impl Severity {
    pub fn word(self) -> &'static str {
        match self {
            Severity::Info => "info",
            Severity::Warning => "warning",
            Severity::Error => "error",
        }
    }

    pub(crate) fn parse(s: &str) -> Option<Severity> {
        match s {
            "info" => Some(Severity::Info),
            "warning" => Some(Severity::Warning),
            "error" => Some(Severity::Error),
            _ => None,
        }
    }
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.word())
    }
}

/// One entry of the check catalogue.
#[derive(Debug, Clone, Copy)]
pub struct CheckDef {
    pub id: &'static str,
    pub group: Group,
    pub title: &'static str,
    pub severity: Severity,
}

/// One problem found.
#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    pub check: &'static str,
    pub group: Group,
    pub severity: Severity,
    /// What the finding is about: a tag, a page, an id.
    pub subject: String,
    pub message: String,
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} [{}] {}: {}",
            self.check, self.severity, self.subject, self.message
        )
    }
}

/// Collects findings with the severity of the active [`Settings`].
pub struct Sink<'a> {
    pub(crate) settings: &'a Settings,
    pub(crate) out: Vec<Finding>,
}

impl<'a> Sink<'a> {
    pub fn new(settings: &'a Settings) -> Self {
        Sink {
            settings,
            out: Vec::new(),
        }
    }

    /// Report a finding with the configured severity of `check`.
    pub fn add(
        &mut self,
        check: &'static str,
        subject: impl Into<String>,
        message: impl Into<String>,
    ) {
        let sev = self.settings.severity(check);
        self.add_as(check, sev, subject, message);
    }

    /// Report a finding with an explicit severity (a check whose severity depends on the numbers).
    pub fn add_as(
        &mut self,
        check: &'static str,
        severity: Severity,
        subject: impl Into<String>,
        message: impl Into<String>,
    ) {
        let entry = def(check);
        debug_assert!(entry.is_some(), "check id {check} is not in the catalogue");
        let group = entry.map_or(Group::H, |d| d.group);
        self.out.push(Finding {
            check,
            group,
            severity,
            subject: subject.into(),
            message: message.into(),
        });
    }

    pub fn into_findings(self) -> Vec<Finding> {
        self.out
    }
}

/// Catalogue entry of a check id.
pub fn def(id: &str) -> Option<&'static CheckDef> {
    CATALOGUE.iter().find(|d| d.id == id)
}

use Group::*;
use Severity::*;

macro_rules! c {
    ($id:literal, $g:expr, $sev:expr, $title:literal) => {
        CheckDef {
            id: $id,
            group: $g,
            title: $title,
            severity: $sev,
        }
    };
}

/// Every check with its group, default severity and one-line title.
pub const CATALOGUE: &[CheckDef] = &[
    c!(
        "A01",
        A,
        Error,
        "Object ids unique; devices, cores, junctions and interruption points share one id space"
    ),
    c!("A02", A, Error, "No empty language-tagged text"),
    c!("A03", A, Error, "Every symbol is in the target library"),
    c!("A04", A, Error, "No semicolon inside a text"),
    c!(
        "A05",
        A,
        Warning,
        "Pages numbered continuously and uniquely"
    ),
    c!("A06", A, Error, "Project data filled, no placeholders left"),
    c!("A07", A, Warning, "Revision line filled"),
    c!("A08", A, Warning, "Every page has a title"),
    c!("A09", A, Warning, "Objects are on a page and inside it"),
    c!("A10", A, Warning, "No two symbols on one spot"),
    c!("A11", A, Warning, "File name does not end in a dot"),
    c!(
        "B01",
        B,
        Error,
        "Junction sides meet something; corner where the line ends, T where it continues"
    ),
    c!(
        "B02",
        B,
        Warning,
        "Facing connection points with nothing between connect over any distance"
    ),
    c!(
        "B03",
        B,
        Error,
        "Stacked terminals must not connect field sides of a device drawn with cores"
    ),
    c!(
        "B04",
        B,
        Error,
        "Height index present on every schematic page"
    ),
    c!(
        "B05",
        B,
        Error,
        "Displayed tag shows a foreign function code"
    ),
    c!(
        "B06",
        B,
        Error,
        "Every interruption point is paired by its full name"
    ),
    c!(
        "B07",
        B,
        Error,
        "Every interruption point is connected on its page"
    ),
    c!(
        "B08",
        B,
        Error,
        "Pairing name is the full explicit name (function, location, name)"
    ),
    c!("B09", B, Error, "A pair spans two pages"),
    c!("B10", B, Info, "Crossings without junction"),
    c!("B11", B, Info, "Texts inside the frame"),
    c!("C01", C, Warning, "Device connection points are connected"),
    c!("C02", C, Warning, "Terminals and plug pins are used"),
    c!(
        "C03",
        C,
        Warning,
        "Wire ends end on a facing connection point"
    ),
    c!(
        "C04",
        C,
        Error,
        "Every coil has contacts and every contact a coil"
    ),
    c!("C05", C, Error, "Contact numbers match NO or NC"),
    c!("C06", C, Error, "Contact numbers exist on the relay type"),
    c!("C07", C, Error, "A contact is drawn once"),
    c!("C08", C, Warning, "No larger relay than needed"),
    c!(
        "C09",
        C,
        Error,
        "No two sources or two voltages on one conductor"
    ),
    c!(
        "C10",
        C,
        Warning,
        "Supply voltage only on the supply code, control voltage only on the control code"
    ),
    c!("C11", C, Error, "PE and N continuous"),
    c!("C12", C, Warning, "Cable cores: count, size and use"),
    c!("C13", C, Warning, "Every terminal has a number and a strip"),
    c!(
        "C14",
        C,
        Error,
        "Every motor winding can get three different phases"
    ),
    c!(
        "C15",
        C,
        Warning,
        "Every coil between control voltage and 0 V"
    ),
    c!(
        "C16",
        C,
        Warning,
        "Neutral only at the supply and external devices"
    ),
    c!("C17", C, Warning, "Plug pins wired on both halves"),
    c!("C18", C, Info, "Plug pin overview"),
    c!(
        "D01",
        D,
        Warning,
        "Breaker setting against nameplate current (0.95-1.10 ok, 0.85-1.25 warning, else error)"
    ),
    c!(
        "D02",
        D,
        Error,
        "Setting inside the breaker's setting range"
    ),
    c!(
        "D03",
        D,
        Error,
        "Selectivity downwards: a downstream breaker is not larger than its upstream breaker"
    ),
    c!(
        "D04",
        D,
        Warning,
        "Main protection against the sum of its branches (below 0.6 x sum)"
    ),
    c!(
        "D05",
        D,
        Error,
        "Contactor AC-3 rating at least the motor current it switches"
    ),
    c!(
        "D06",
        D,
        Warning,
        "Contactor AC-3 rating at least the factor of the rule table"
    ),
    c!(
        "D07",
        D,
        Error,
        "Cable size against the upstream protection"
    ),
    c!(
        "D08",
        D,
        Warning,
        "Control transformer primary protection and coil load"
    ),
    c!("D09", D, Warning, "Plausible nameplate (speed and duty)"),
    c!(
        "D10",
        D,
        Warning,
        "Motor symbol type equals the nameplate type"
    ),
    c!("D11", D, Warning, "Every breaker shows its setting"),
    c!(
        "D12",
        D,
        Warning,
        "Drive output current at least the factor times the rated motor currents"
    ),
    c!(
        "E01",
        E,
        Error,
        "E-stop removes every motor's supply through a contactor only a safety relay can energise"
    ),
    c!("E02", E, Warning, "Faults block hoisting, not lowering"),
    c!("E03", E, Warning, "Thermal monitoring at every motor"),
    c!(
        "E04",
        E,
        Warning,
        "Lamp states in rest, E-stop and each fault"
    ),
    c!("E05", E, Info, "What each limit cuts"),
    c!(
        "E06",
        E,
        Warning,
        "Temperature relay supplied from the supply side"
    ),
    c!(
        "E07",
        E,
        Error,
        "Channels A and B of one function not in one moving cable"
    ),
    c!(
        "F01",
        F,
        Warning,
        "Device names follow the naming rule (letter, page, column)"
    ),
    c!("F02", F, Warning, "One tag has one type and one article"),
    c!("F03", F, Info, "A short tag under two codes"),
    c!(
        "F04",
        F,
        Warning,
        "Displayed tag letters equal the real tag"
    ),
    c!(
        "F05",
        F,
        Warning,
        "Plug and socket halves of one connection keep one number"
    ),
    c!("G01", G, Warning, "Every cabinet device has a part"),
    c!("G02", G, Warning, "Type text matches the part"),
    c!(
        "G03",
        G,
        Warning,
        "Coil voltage matches the control voltage"
    ),
    c!("G04", G, Info, "Unusual (not preferred) part"),
    c!(
        "H01",
        H,
        Warning,
        "Structure codes are standard codes and present in the structure table"
    ),
    c!(
        "H02",
        H,
        Warning,
        "Cable numbers and strips follow the standard"
    ),
    c!(
        "H03",
        H,
        Warning,
        "Every page has column titles or an explanation"
    ),
    c!("H04", H, Warning, "Open points list present"),
    c!(
        "H05",
        H,
        Warning,
        "The \"automatically generated\" stamp is removed"
    ),
    c!("H06", H, Warning, "Report pages present"),
    c!(
        "H07",
        H,
        Warning,
        "Design report and lists next to the project"
    ),
];

/// One device slot handed to a naming rule: the letters of its class, its page and ruler column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagSlot {
    pub letters: String,
    pub page: u32,
    pub column: u32,
}

/// The naming part of the active standard profile, as the checks need it. An adapter implements it
/// over the loaded profile; [`LetterPageColumn`] is a plain reference implementation.
pub trait StandardRule {
    /// Expected tag per slot, in slot order (a later device in the same page and column gets a
    /// duplicate suffix). `None`: the rule cannot name the slot.
    fn expected_tags(&self, slots: &[TagSlot]) -> Vec<Option<String>>;
    /// Whether a cable number follows the standard.
    fn cable_ok(&self, _name: &str) -> bool {
        true
    }
    /// Whether a terminal strip name follows the standard.
    fn strip_ok(&self, _name: &str) -> bool {
        true
    }
}

/// Inputs that are not plain data: the profile's naming rule. Without it F01 and H02 stay quiet.
#[derive(Clone, Copy, Default)]
pub struct Context<'a> {
    pub rule: Option<&'a dyn StandardRule>,
}

/// Reference naming rule: `-{letters}{page:02}{column letter}`, a later device in the same page
/// and column gets `{separator}{n}` counted from `duplicate_start`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LetterPageColumn {
    pub letters: Vec<String>,
    pub columns: u32,
    pub separator: String,
    pub duplicate_start: u32,
    pub cable_prefix: String,
    pub strip_prefixes: Vec<String>,
}

impl StandardRule for LetterPageColumn {
    fn expected_tags(&self, slots: &[TagSlot]) -> Vec<Option<String>> {
        let mut seen = std::collections::BTreeMap::<String, u32>::new();
        slots
            .iter()
            .map(|d| {
                if !self.letters.contains(&d.letters)
                    || d.column == 0
                    || d.column > self.columns.min(26)
                {
                    return None;
                }
                let col = char::from(b'a' + (d.column - 1) as u8);
                let base = format!("-{}{:02}{}", d.letters, d.page, col);
                let n = seen.entry(base.clone()).or_insert(0);
                *n += 1;
                Some(if *n == 1 {
                    base
                } else {
                    format!("{base}{}{}", self.separator, *n - 2 + self.duplicate_start)
                })
            })
            .collect()
    }

    fn cable_ok(&self, name: &str) -> bool {
        name.strip_prefix(self.cable_prefix.as_str())
            .is_some_and(|rest| {
                rest.chars().next().is_some_and(|c| c.is_ascii_uppercase())
                    && rest.chars().last().is_some_and(|c| c.is_ascii_digit())
            })
    }

    fn strip_ok(&self, name: &str) -> bool {
        self.strip_prefixes
            .iter()
            .any(|p| name.strip_prefix(p.as_str()).is_some_and(|r| !r.is_empty()))
    }
}

/// Run every check for which the model has data. Naming-rule checks (F01, H02) need a [`Context`];
/// use [`run_with`] to supply one.
pub fn run(model: &Model, settings: &Settings) -> Vec<Finding> {
    run_with(model, settings, &Context::default())
}

/// [`run`] with the profile's naming rule.
pub fn run_with(model: &Model, settings: &Settings, ctx: &Context<'_>) -> Vec<Finding> {
    let mut sink = Sink::new(settings);
    a_export::check(model, &mut sink);
    b_drawing::check(model, &mut sink);
    c_connections::check(model, &mut sink);
    sizing::check(model, &mut sink);
    e_safety::check(model, &mut sink);
    f_naming::check(model, ctx, &mut sink);
    f_naming::standard_names(model, ctx, &mut sink);
    g_parts::check(model, &mut sink);
    h_docs::check(model, &mut sink);
    let mut out = sink.into_findings();
    out.sort_by(|a, b| {
        (a.group, a.check, &a.subject, &a.message).cmp(&(b.group, b.check, &b.subject, &b.message))
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogue_ids_are_unique_and_match_their_group() {
        let mut seen = std::collections::BTreeSet::new();
        for d in CATALOGUE {
            assert!(seen.insert(d.id), "duplicate id {}", d.id);
            assert_eq!(d.id.chars().next(), Some(d.group.letter()), "{}", d.id);
            assert!(d.id[1..].parse::<u32>().is_ok(), "{}", d.id);
            assert!(!d.title.is_empty());
        }
    }
}
