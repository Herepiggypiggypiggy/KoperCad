//! Group I: manual checks, kept as a commissioning checklist, and group J: export lessons.

use std::fmt::Write as _;

/// One manual check for the person commissioning a generated project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChecklistItem {
    pub id: &'static str,
    pub text: &'static str,
    /// Only relevant when the project has two cranes on one runway.
    pub two_cranes_only: bool,
}

const fn item(id: &'static str, text: &'static str) -> ChecklistItem {
    ChecklistItem {
        id,
        text,
        two_cranes_only: false,
    }
}

/// Every manual check of group I, in order.
pub const CHECKLIST: &[ChecklistItem] = &[
    item(
        "I01",
        "Open the project without messages from the target program",
    ),
    item(
        "I02",
        "Cross references: follow a few contacts to their coils",
    ),
    item(
        "I03",
        "Reports: regenerate and read the terminal, cable, plug and device reports",
    ),
    item("I04", "Print preview of every changed page"),
    item("I05", "Export a PDF and look at it page by page"),
    item(
        "I06",
        "Terminal strips and cables agreed with the panel builder",
    ),
    item("I07", "Parts lists read against the drawing"),
    item("I08", "Cabinet layout: fit, spacing, earth rail"),
    item("I09", "Motor data against the maker documentation"),
    item("I10", "Breaker settings against the motor data"),
    item("I11", "E-stop walked through on paper"),
    item("I12", "Faults walked through on paper"),
    item(
        "I13",
        "Lamps walked through on paper: rest, E-stop and each fault",
    ),
    ChecklistItem {
        id: "I14",
        text: "Two-crane facing rule: collision protection faces the other crane, end limits face the rail ends",
        two_cranes_only: true,
    },
    item("I15", "Earthing"),
    item(
        "I16",
        "IP class and glands chosen from the parts rows by cable outer diameter",
    ),
    item("I17", "Open points list read and answered"),
    item("I18", "Assembly dashed boxes drawn and complete"),
    item("I19", "Version and backup of the project"),
];

/// The checklist for a project: group I without the items that do not apply.
pub fn checklist(two_cranes: bool) -> Vec<ChecklistItem> {
    CHECKLIST
        .iter()
        .copied()
        .filter(|i| two_cranes || !i.two_cranes_only)
        .collect()
}

/// The checklist as a Markdown task list.
pub fn checklist_markdown(two_cranes: bool) -> String {
    let mut out = String::from("## Commissioning checklist (manual checks)\n\n");
    for i in checklist(two_cranes) {
        let _ = writeln!(out, "- [ ] {} {}", i.id, i.text);
    }
    out
}

/// One export lesson for generators (group J). Documentation, not a check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lesson {
    pub number: u8,
    pub text: &'static str,
    /// Check ids that detect a violation of the lesson in an exported file or project.
    pub detected_by: &'static [&'static str],
}

/// The export lessons J1 to J11.
pub const LESSONS: &[Lesson] = &[
    Lesson {
        number: 1,
        text: "Object ids are unique in the whole file; new objects get an id above every existing id.",
        detected_by: &["A01"],
    },
    Lesson {
        number: 2,
        text: "When renumbering, touch reference fields only, never coordinates.",
        detected_by: &[],
    },
    Lesson {
        number: 3,
        text: "An empty multilingual text is written empty or as a dash.",
        detected_by: &["A02"],
    },
    Lesson {
        number: 4,
        text: "Symbols from a newer symbol library show as crosses: check the library date.",
        detected_by: &["A03"],
    },
    Lesson {
        number: 5,
        text: "A file name ending in a dot loses the dot.",
        detected_by: &["A11"],
    },
    Lesson {
        number: 6,
        text: "A semicolon in a text truncates it.",
        detected_by: &["A04"],
    },
    Lesson {
        number: 7,
        text: "Interruption-point pairing and cross references need fully explicit names.",
        detected_by: &["B06", "B08"],
    },
    Lesson {
        number: 8,
        text: "Generated cross references are static: move-test a few objects.",
        detected_by: &[],
    },
    Lesson {
        number: 9,
        text: "After a build compare the page count with what was generated and net-compare against the previous accepted version.",
        detected_by: &["A05"],
    },
    Lesson {
        number: 10,
        text: "The only error count that counts is the target program's own message list.",
        detected_by: &[],
    },
    Lesson {
        number: 11,
        text: "Render every changed page and look at it.",
        detected_by: &[],
    },
];
