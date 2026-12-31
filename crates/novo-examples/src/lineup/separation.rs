//! Forms of separation and withdrawable units with their positions: a design aid.
//!
//! The wording of the forms and positions is our own plain-words summary, an estimate of what a
//! maker's catalogue states; the program does not verify a tested assembly (the product part of
//! IEC 61439 is not held). Planning articles `PLAN-MCC-FORM-<form>` exist for 2b, 3b and 4b.

use std::fmt::Write as _;

/// Form of separation, in the common numbering 1 to 4 with the letters a and b.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Form {
    F1,
    F2a,
    F2b,
    F3a,
    F3b,
    F4a,
    F4b,
}

impl Form {
    pub const ALL: [Form; 7] = [
        Form::F1,
        Form::F2a,
        Form::F2b,
        Form::F3a,
        Form::F3b,
        Form::F4a,
        Form::F4b,
    ];

    pub fn parse(s: &str) -> Option<Form> {
        let t = s.trim().to_ascii_lowercase().replace("form", "");
        Form::ALL.into_iter().find(|f| f.code() == t.trim())
    }

    pub fn code(self) -> &'static str {
        match self {
            Form::F1 => "1",
            Form::F2a => "2a",
            Form::F2b => "2b",
            Form::F3a => "3a",
            Form::F3b => "3b",
            Form::F4a => "4a",
            Form::F4b => "4b",
        }
    }

    fn number(self) -> u8 {
        match self {
            Form::F1 => 1,
            Form::F2a | Form::F2b => 2,
            Form::F3a | Form::F3b => 3,
            Form::F4a | Form::F4b => 4,
        }
    }

    /// Letter b: the terminals for the outside conductors sit in a compartment of their own or
    /// behind a shroud apart from the busbars (the exact meaning differs per number).
    fn letter_b(self) -> bool {
        matches!(self, Form::F2b | Form::F3b | Form::F4b)
    }

    /// What the form separates, in plain words.
    pub fn meaning(self) -> &'static str {
        match self {
            Form::F1 => "no internal separation: busbars, units and terminals share one space",
            Form::F2a => {
                "busbars are separated from the units; the terminals are not separated from the busbars"
            }
            Form::F2b => "busbars are separated from the units and from the terminals",
            Form::F3a => {
                "busbars are separated from the units, the units from each other; the terminals are not separated from the busbars"
            }
            Form::F3b => {
                "busbars are separated from the units, the units from each other, and the terminals from the busbars and from the units; the terminals of one unit are not separated from those of the other units"
            }
            Form::F4a => {
                "as 3, with the terminals of each unit separated from those of the other units, in the unit's own space"
            }
            Form::F4b => {
                "as 3, with the terminals of each unit in a compartment of their own, apart from the unit and from other units"
            }
        }
    }

    /// Extra width of the section against form 1, mm: a planning step (estimate).
    pub fn extra_width_mm(self) -> f64 {
        match self {
            Form::F1 => 0.0,
            Form::F2a => 0.0,
            Form::F2b => 100.0,
            Form::F3a => 100.0,
            Form::F3b => 200.0,
            Form::F4a => 200.0,
            Form::F4b => 300.0,
        }
    }

    /// The planning article for the partition kit of one section, when the kit has one.
    pub fn kit_article(self) -> Option<&'static str> {
        match self {
            Form::F2b => Some("PLAN-MCC-FORM-2b"),
            Form::F3b => Some("PLAN-MCC-FORM-3b"),
            Form::F4b => Some("PLAN-MCC-FORM-4b"),
            _ => None,
        }
    }
}

/// How a unit sits in its section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mounting {
    Fixed,
    /// Plug-in on the busbar side but fixed, removed with the power off.
    PlugIn,
    Withdrawable,
}

impl Mounting {
    pub fn parse(s: &str) -> Option<Mounting> {
        match s.trim().to_ascii_lowercase().as_str() {
            "fixed" => Some(Mounting::Fixed),
            "plug-in" | "plugin" => Some(Mounting::PlugIn),
            "withdrawable" | "drawer" => Some(Mounting::Withdrawable),
            _ => None,
        }
    }
}

/// Position of a withdrawable unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Position {
    Service,
    Test,
    Disconnected,
    Removed,
}

impl Position {
    pub const ALL: [Position; 4] = [
        Position::Service,
        Position::Test,
        Position::Disconnected,
        Position::Removed,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Position::Service => "Service",
            Position::Test => "Test",
            Position::Disconnected => "Disconnected",
            Position::Removed => "Removed",
        }
    }
    /// (main circuit, auxiliary circuit) connected, in this common arrangement.
    pub fn contacts(self) -> (bool, bool) {
        match self {
            Position::Service => (true, true),
            Position::Test => (false, true),
            Position::Disconnected | Position::Removed => (false, false),
        }
    }
    pub fn meaning(self) -> &'static str {
        match self {
            Position::Service => "main and auxiliary contacts made: the motor can run",
            Position::Test => {
                "main contacts open, auxiliary contacts made: the control can be tried without power to the motor"
            }
            Position::Disconnected => {
                "main and auxiliary contacts open, the unit is still in its compartment: isolation for work outside the unit; the isolating distance is a maker value"
            }
            Position::Removed => {
                "the unit is out of the section: the compartment shows the shutters or the open space"
            }
        }
    }
}

/// What the check needs.
#[derive(Debug, Clone, PartialEq)]
pub struct SeparationInput {
    pub form: Form,
    pub mounting: Mounting,
    /// Units in the section.
    pub units: usize,
    /// Work on one unit or its cable is done while the rest of the section stays live.
    pub work_on_live_section: bool,
    /// The units are fed with power from more than one source (a unit has a foreign voltage).
    pub foreign_voltage: bool,
    pub sections: usize,
}

impl Default for SeparationInput {
    fn default() -> Self {
        SeparationInput {
            form: Form::F3b,
            mounting: Mounting::Withdrawable,
            units: 8,
            work_on_live_section: true,
            foreign_voltage: false,
            sections: 1,
        }
    }
}

/// One finding: text and whether it needs attention.
#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    pub text: String,
    pub attention: bool,
}

/// The check: consistency of the form with the mounting and the way the lineup is worked on.
pub fn check(i: &SeparationInput) -> Vec<Finding> {
    let mut v = Vec::new();
    let mut add = |text: String, attention: bool| v.push(Finding { text, attention });
    if i.work_on_live_section && i.form.number() < 3 {
        add(
            format!(
                "Form {} does not separate the units from each other: working on one unit with the rest of the section live is not supported by this form; choose form 3 or 4, or switch the section off",
                i.form.code()
            ),
            true,
        );
    }
    if i.work_on_live_section && i.form.number() == 3 && !i.form.letter_b() {
        add(
            "Form 3a leaves the terminals of the units next to the busbars: work on a cable needs the busbars off; form 3b or 4 separates them".into(),
            true,
        );
    }
    if i.work_on_live_section && i.form == Form::F3b {
        add(
            "Form 3b separates the terminals from the busbars and from the units, but not the terminals of one unit from those of the others: cable work beside live terminals of another unit needs care; form 4 separates them".into(),
            true,
        );
    }
    if i.mounting == Mounting::Withdrawable && i.form.number() == 1 {
        add(
            "Withdrawable units in form 1: with a unit out the busbars are open to the space; at least form 2 is meant for a withdrawable section".into(),
            true,
        );
    }
    if i.mounting == Mounting::Withdrawable && i.form.number() >= 2 {
        add(
            "Withdrawable units with the busbars separated: the unit can be racked out with the busbars live, if the shutters close the contacts (maker feature, check the data sheet)".into(),
            false,
        );
    }
    if i.mounting == Mounting::Fixed && i.form.number() == 4 {
        add(
            if i.form.letter_b() {
                "Fixed units in form 4b: every unit needs its own cable compartment apart from the unit; the section gets wider and the cable entries count per unit"
            } else {
                "Fixed units in form 4a: the terminals of every unit sit in that unit's own space, apart from those of the other units; the section gets wider and the cable entries count per unit"
            }
            .into(),
            false,
        );
    }
    if i.mounting == Mounting::PlugIn && i.form.number() < 3 {
        add(
            "Plug-in units are removed with the power off; form 3 or 4 keeps the neighbours covered while a unit is out".into(),
            false,
        );
    }
    if i.foreign_voltage && i.form.number() < 4 {
        add(
            "A unit carries a foreign voltage (for example a heater supply): form 4 keeps its terminals apart from the others; mark the terminals otherwise".into(),
            true,
        );
    }
    if i.units == 0 {
        add("The section has no units".into(), true);
    }
    v
}

/// Extra width of one section against form 1, mm (estimate): the form's step plus, for fixed units in
/// form 4, a cable compartment beside each unit.
pub fn extra_width_per_section_mm(i: &SeparationInput) -> f64 {
    let per_unit = if i.mounting == Mounting::Fixed && i.form.number() == 4 {
        i.units as f64 * 10.0
    } else {
        0.0
    };
    i.form.extra_width_mm() + per_unit
}

/// Extra width of the lineup against form 1, mm (estimate).
pub fn extra_width_mm(i: &SeparationInput) -> f64 {
    extra_width_per_section_mm(i) * i.sections as f64
}

/// The report as plain text.
pub fn report_text(i: &SeparationInput) -> String {
    let mut out = String::new();
    out.push_str(
        "Forms of separation (design aid from our own table, estimate, not a verified assembly)\n",
    );
    let _ = writeln!(out, "Form {}: {}", i.form.code(), i.form.meaning());
    let _ = writeln!(
        out,
        "{} {}, {} {} per section, units {}",
        i.sections,
        if i.sections == 1 {
            "section"
        } else {
            "sections"
        },
        i.units,
        if i.units == 1 { "unit" } else { "units" },
        match i.mounting {
            Mounting::Fixed => "fixed",
            Mounting::PlugIn => "plug-in",
            Mounting::Withdrawable => "withdrawable",
        }
    );
    let _ = writeln!(
        out,
        "Extra width against form 1 about {:.0} mm in total (estimate, per section {:.0} mm)",
        extra_width_mm(i),
        extra_width_per_section_mm(i)
    );
    match i.form.kit_article() {
        Some(a) => {
            let _ = writeln!(
                out,
                "Partition kit per section: {a} (planning article), {} in all",
                i.sections
            );
        }
        None => {
            let _ = writeln!(
                out,
                "No planning article for partitions of form {}",
                i.form.code()
            );
        }
    }
    if i.mounting == Mounting::Withdrawable {
        out.push_str("\nPositions of a withdrawable unit:\n");
        for p in Position::ALL {
            let (m, a) = p.contacts();
            let _ = writeln!(
                out,
                "- {}: main {}, auxiliary {}; {}",
                p.name(),
                if m { "made" } else { "open" },
                if a { "made" } else { "open" },
                p.meaning()
            );
        }
    }
    out.push_str("\nFindings:\n");
    let found = check(i);
    if found.is_empty() {
        out.push_str("- none\n");
    }
    for f in found {
        let _ = writeln!(
            out,
            "- {}: {}",
            if f.attention { "ATTENTION" } else { "Note" },
            f.text
        );
    }
    out.push_str("\nThe form is a design choice agreed with the maker; the tested form of a real assembly comes from the maker's documentation.\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forms_parse_and_round_trip() {
        for f in Form::ALL {
            assert_eq!(Form::parse(f.code()), Some(f));
            assert_eq!(
                Form::parse(&format!("Form {}", f.code().to_uppercase())),
                Some(f)
            );
        }
        assert_eq!(Form::parse("5"), None);
    }

    #[test]
    fn width_grows_with_the_form() {
        let mut last = -1.0;
        for f in Form::ALL {
            let w = f.extra_width_mm();
            assert!(w >= last, "{f:?}");
            last = w;
        }
    }

    #[test]
    fn positions_open_the_contacts_in_order() {
        assert_eq!(Position::Service.contacts(), (true, true));
        assert_eq!(Position::Test.contacts(), (false, true));
        assert_eq!(Position::Disconnected.contacts(), (false, false));
        assert_eq!(Position::Removed.contacts(), (false, false));
    }

    #[test]
    fn live_work_needs_separation_between_units() {
        let f = check(&SeparationInput {
            form: Form::F2b,
            ..SeparationInput::default()
        });
        assert!(f.iter().any(|x| x.attention && x.text.contains("Form 2b")));
        let f = check(&SeparationInput {
            form: Form::F4b,
            ..SeparationInput::default()
        });
        assert!(f.iter().all(|x| !x.attention), "{f:?}");
    }

    #[test]
    fn one_section_is_not_called_sections() {
        let one = report_text(&SeparationInput {
            sections: 1,
            ..SeparationInput::default()
        });
        assert!(one.contains("1 section,"), "{one}");
        assert!(!one.contains("1 sections"), "{one}");
        let two = report_text(&SeparationInput {
            sections: 2,
            ..SeparationInput::default()
        });
        assert!(two.contains("2 sections,"), "{two}");
    }

    #[test]
    fn withdrawable_in_form_one_is_flagged_and_fixed_form_four_widens() {
        let f = check(&SeparationInput {
            form: Form::F1,
            work_on_live_section: false,
            ..SeparationInput::default()
        });
        assert!(f.iter().any(|x| x.attention && x.text.contains("form 1")));
        let fixed = SeparationInput {
            form: Form::F4b,
            mounting: Mounting::Fixed,
            units: 8,
            sections: 2,
            ..SeparationInput::default()
        };
        let drawer = SeparationInput {
            mounting: Mounting::Withdrawable,
            ..fixed.clone()
        };
        assert_eq!(extra_width_mm(&drawer), 600.0);
        assert_eq!(extra_width_mm(&fixed), 760.0);
        assert_eq!(extra_width_per_section_mm(&fixed), 380.0);
        assert!(report_text(&fixed).contains("per section 380 mm"));
    }

    #[test]
    fn report_lists_positions_and_the_kit() {
        let t = report_text(&SeparationInput::default());
        assert!(t.contains("PLAN-MCC-FORM-3b"));
        assert!(t.contains("Disconnected"));
        assert!(t.contains("estimate"));
        let t = report_text(&SeparationInput {
            mounting: Mounting::Fixed,
            form: Form::F3a,
            ..SeparationInput::default()
        });
        assert!(!t.contains("Positions of a withdrawable"));
        assert!(t.contains("No planning article"));
    }
}
