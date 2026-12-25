//! The rule-reference layer: which edition each set's clause pointers refer
//! to, and for every IEC 60204-1 rule where it was checked and what the
//! check found.
//!
//! Only pointers live here: clause numbers, a status and a short note in our
//! own words. No text of any standard is copied. A pointer is `Checked` when a
//! person read the clause in a licensed copy of the edition named by
//! [`edition_info`] and found the rule's claim there. Anything else stays
//! `Unchecked` and is shown that way.
//!
//! The national layer (NEN 1010, NEN 3140) is a *basis*, not a rule set: it
//! says which Dutch documents the IEC pointers sit next to and what KoperCAD
//! does and does not take from them.

use super::StandardSet;

/// The edition a set's clause pointers refer to.
#[derive(Debug, PartialEq, Eq)]
pub struct EditionInfo {
    pub set: StandardSet,
    /// Designation as it appears on the title page.
    pub designation: &'static str,
    /// Where the pointers were checked, or `None` when they were not.
    pub checked_against: Option<&'static str>,
    /// When the check was made (ISO date).
    pub checked_on: Option<&'static str>,
    /// Editions that may be mistaken for this one.
    pub not_this: &'static str,
}

pub static EDITIONS: &[EditionInfo] = &[
    EditionInfo {
        set: StandardSet::Iec60204,
        designation: "IEC 60204-1:2018 (EN IEC 60204-1:2018)",
        checked_against: Some(
            "NEN-EN-IEC 60204-1:2018, Dutch edition; clause numbers are language independent",
        ),
        checked_on: Some("2026-12-07"),
        not_this: "The 2005/2006 edition (with Amendment 1:2008) numbers some clauses differently, and the earlier label of this set (2016 with Amendment 1:2021) named no edition that exists.",
    },
    EditionInfo {
        set: StandardSet::Nfpa79,
        designation: "NFPA 79, 2021 edition",
        checked_against: None,
        checked_on: None,
        not_this: "",
    },
    EditionInfo {
        set: StandardSet::Ul508a,
        designation: "UL 508A, third edition (2018)",
        checked_against: None,
        checked_on: None,
        not_this: "",
    },
];

/// The edition record of a set.
pub fn edition_info(set: StandardSet) -> &'static EditionInfo {
    EDITIONS
        .iter()
        .find(|e| e.set == set)
        .expect("every set has an edition record")
}

/// How a clause pointer stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Read in the licensed edition; the clause says what the rule claims.
    Checked,
    /// Read in the licensed edition; the pointer was wrong or too loose and
    /// has been corrected. The note says what it was.
    Corrected,
    /// The clause only points on to another standard that is not at hand; the
    /// rule rests on that standard's content, which was not read.
    PointsElsewhere,
    /// Not checked against the edition.
    Unchecked,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Status::Checked => "Checked",
            Status::Corrected => "Corrected",
            Status::PointsElsewhere => "Points to another standard",
            Status::Unchecked => "Not checked",
        }
    }

    /// Whether a person read the clause in the edition.
    pub fn read(self) -> bool {
        !matches!(self, Status::Unchecked)
    }
}

/// One rule's pointer with the outcome of checking it.
#[derive(Debug, PartialEq, Eq)]
pub struct ClauseRef {
    pub rule_id: &'static str,
    /// The primary clause: equal to the rule's `clause`.
    pub clause: &'static str,
    /// Further clauses the rule leans on.
    pub also: &'static [&'static str],
    pub status: Status,
    /// What the check found, in our words.
    pub note: &'static str,
}

const fn r(
    rule_id: &'static str,
    clause: &'static str,
    also: &'static [&'static str],
    status: Status,
    note: &'static str,
) -> ClauseRef {
    ClauseRef {
        rule_id,
        clause,
        also,
        status,
        note,
    }
}

use Status::{Checked, Corrected, PointsElsewhere};

/// Every IEC 60204-1 rule, checked against the 2018 edition.
pub static IEC_CLAUSES: &[ClauseRef] = &[
    r(
        "iec60204.supply-disconnect",
        "5.3",
        &["5.3.2"],
        Checked,
        "Clause 5.3 requires a supply disconnecting device and 5.3.2 lists the types.",
    ),
    r(
        "iec60204.disconnect-lockable",
        "5.3.3",
        &["5.6"],
        Checked,
        "5.3.3 asks for a way to lock the device in the OFF position; 5.6 covers unauthorised or unintended closing.",
    ),
    r(
        "iec60204.pe-connection",
        "8.2",
        &["8.2.1"],
        Checked,
        "Chapter 8.2 is the protective bonding circuit.",
    ),
    r(
        "iec60204.pe-size",
        "8.2.2",
        &["5.2", "Table 1"],
        Corrected,
        "Was 8.2.2 alone. The size steps are Table 1, which 8.2.2 and 5.2 point to; 8.2.2 also sets 2.5 mm² (protected) or 4 mm² (unprotected) as the floor for a loose protective conductor.",
    ),
    r(
        "iec60204.conductor-ampacity",
        "12.4",
        &["12.2", "Table 5", "Table 6"],
        Checked,
        "12.4 covers permitted current in normal operation and gives Table 6 as an example for PVC at 40 °C; IEC 60364-5-52 is the broader source.",
    ),
    r(
        "iec60204.pe-colour",
        "13.2.2",
        &[],
        Checked,
        "Green-yellow over the whole length, reserved for protective conductors; PB bonding conductors may use PB or IEC 60417-5021.",
    ),
    r(
        "iec60204.neutral-colour",
        "13.2.3",
        &[],
        Checked,
        "Blue when colour is the only identification, light blue recommended.",
    ),
    r(
        "iec60204.conductor-colour",
        "13.2.4",
        &[],
        Checked,
        "Allowed colours are listed; black power, red ac control, blue dc control and orange for circuits not isolated per 5.3.5 are recommendations, and cables may deviate.",
    ),
    r(
        "iec60204.control-voltage",
        "9.1.2",
        &[],
        Corrected,
        "Was 277 V ac and 250 V dc as limits. The edition says preferably no higher than 230 V at 50 Hz, 277 V at 60 Hz and 220 V dc; it is a preference, so the rule is a warning and follows the project frequency.",
    ),
    r(
        "iec60204.control-supply",
        "9.1.1",
        &[],
        Checked,
        "AC control circuits come from a transformer with separate windings; a machine with one starter and at most two control devices is exempt.",
    ),
    r(
        "iec60204.control-protection",
        "7.2.4",
        &["9.1.3", "7.2.10"],
        Corrected,
        "Was 7.2.3, which is main circuits. Control circuits are 7.2.4, and 9.1.3 refers to it.",
    ),
    r(
        "iec60204.short-circuit-protection",
        "7.2.3",
        &["7.2.1", "7.2.10"],
        Corrected,
        "Was 7.2. Main circuits are 7.2.3.",
    ),
    r(
        "iec60204.motor-overload",
        "7.3.1",
        &["7.3.2", "7.3.3"],
        Corrected,
        "Was 7.3. 7.3.1 applies to motors above 0.5 kW and names overload (7.3.2), thermal (7.3.3) or current-limiting protection; the rule now skips a motor stated at or below 0.5 kW.",
    ),
    r(
        "iec60204.estop-present",
        "9.2.3.4.2",
        &["9.2.3.4.1", "ISO 13850"],
        Corrected,
        "Was 9.2.3.4. The emergency stop requirements are 9.2.3.4.2; ISO 13850 holds the functional detail.",
    ),
    r(
        "iec60204.estop-contact",
        "10.7.2",
        &["9.4.2"],
        PointsElsewhere,
        "10.7.2 requires emergency stop devices to meet IEC 60947-5-5, where the direct-opening contact requirement sits; that standard was not read.",
    ),
    r(
        "iec60204.estop-colour",
        "10.2.1",
        &["10.7.2"],
        Corrected,
        "Was 10.7.3, which is the disconnector used as emergency stop. Red with a yellow background is set in 10.2.1.",
    ),
    r(
        "iec60204.stop-category",
        "9.2.3.4.2",
        &["9.2.2"],
        Corrected,
        "Was 9.2.2, which only defines the categories. 9.2.3.4.2 says an emergency stop is category 0 or 1.",
    ),
    r(
        "iec60204.estop-reset",
        "9.2.3.4.2",
        &["10.7"],
        Checked,
        "9.2.3.4.2 makes the emergency stop category 0 or 1, gives it priority, says resetting must not restart the machine and refers to ISO 13850 for the function. 10.7 is only placement and device type.",
    ),
    r(
        "iec60204.estop-station",
        "9.2.3.4.2",
        &["10.7"],
        Checked,
        "Source is ISO 13850 4.4.2 (2006 edition, a newer edition exists): a device at every operating position unless the risk assessment says it is not needed. The rule needs `station` on the operating devices; placement and reach are not judged. 9.2.3.4.2 is the 60204-1 clause for the emergency stop function.",
    ),
    r(
        "iec60204.estop-label",
        "9.2.3.4.2",
        &["10.7"],
        Checked,
        "Source is ISO 13850 4.4.6 (2006 edition, a newer edition exists): the label carries symbol IEC 60417-5638. The rule reads the “Label symbol” of the device; the printed label itself is not checked.",
    ),
    r(
        "iec60204.estop-priority",
        "9.2.3.4.2",
        &["10.7"],
        Checked,
        "9.2.3.4.2 gives the emergency stop priority; ISO 13850 4.1.1 (2006 edition, a newer edition exists) says it overrides all other functions and modes in every operating mode and that a start command has no effect until the manual reset. The rule only finds a two-terminal switching element drawn across the emergency stop contact; software or safety-relay logic is not judged.",
    ),
    r(
        "iec60204.coil-return",
        "9.4.3.1.2",
        &["9.4.3.1"],
        Checked,
        "Method a) of 9.4.3.1: an earthed control circuit with the common conductor bonded at the supply, all switching in the other conductor and the coil's other terminal straight on the common. Contacts of a protective device directly on the contactor may sit in the return leg when the link is very short and in the same enclosure; the rule accepts a protective device (overload relay, motor protection breaker, breaker, fuse) there and notes that the length and enclosure are not checked.",
    ),
    r(
        "iec60204.pushbutton-colour",
        "10.2.1",
        &[],
        Checked,
        "Start: white preferred, grey, black or green, never red. Stop: black preferred, grey or white, red also allowed. Alternating: white, grey or black.",
    ),
    r(
        "iec60204.indicator-colour",
        "10.3.2",
        &["Table 4"],
        Corrected,
        "Was 10.3. The colour meanings are Table 4 under 10.3.2.",
    ),
    r(
        "iec60204.nameplate",
        "16.4",
        &[],
        Checked,
        "16.4 lists supplier name or trade mark, type, serial number, main document number (IEC 62023) where applicable, and rated voltage, phases, frequency and full-load current per incoming supply. The rule demands the supplier and the electrical data; type, serial number and main document number are entered in Project information and printed on the cover pages, not demanded.",
    ),
    r(
        "iec60204.phase-sequence",
        "7.8",
        &[],
        Checked,
        "Protection is required where a wrong phase sequence can be dangerous or damage the machine, for example a mobile machine or a changeover between supplies.",
    ),
    r(
        "iec60204.earth-fault-protection",
        "7.7",
        &["6.3"],
        Checked,
        "Additional earth-fault or residual-current protection is optional; a type B device may be needed where fault currents can have a dc component.",
    ),
    r(
        "iec60204.control-insulation-fault",
        "9.4.3.1",
        &["9.4.3.1.2", "9.4.3.1.3", "9.4.3.1.4", "9.4.3.1.5"],
        Checked,
        "Four methods (a to d) limit the effect of an insulation fault in control circuits; the rule asks that one is declared and traces the circuit for it: common conductor on protective earth (a), not on it with an insulation monitor (b), centre tap on it (c); d is accepted as declared.",
    ),
    r(
        "iec60204.supply-terminal-marking",
        "5.1",
        &["13.1"],
        PointsElsewhere,
        "Clause 5.1 asks for incoming supply terminals to be clearly marked per IEC 60445. The letter codes themselves are in 60445, which is not on file.",
    ),
    r(
        "iec60204.pe-terminal-marking",
        "5.2",
        &["13.2.2"],
        Checked,
        "5.2 asks for an external PE terminal per incoming supply, marked with the letters PE (IEC 60445). The rule checks the marking; presence and size of that terminal are not checked yet.",
    ),
    r(
        "iec60204.pe-terminal-present",
        "5.2",
        &["Table 1"],
        Checked,
        "Each incoming supply needs an external PE terminal in the same compartment, sized for the copper protective conductor of Table 1. The strip stands in for the compartment.",
    ),
    r(
        "iec60204.min-section",
        "12.2",
        &["Table 5"],
        Checked,
        "Table 5 gives the copper floors by kind (single-core flexible or solid, multicore), use (main, control, data) and place (inside or outside an enclosure). Data circuits (0.08 mm²) are not judged.",
    ),
    r(
        "iec60204.installation-data",
        "17.2",
        &["17.1"],
        Checked,
        "17.2 c) asks for the short-circuit current at each incoming supply, its voltage, phases, frequency, system type (TT, TN or IT) and full-load current. The voltage, phases, frequency and current are in iec60204.nameplate (16.4); the rule covers the other two. Extra supply requirements, space for servicing, environment and EMC limits are not judged.",
    ),
    r(
        "iec60204.main-document",
        "17.2",
        &["Annex I"],
        Checked,
        "17.2 a) asks for a main document that lists the other documents when there are several. Annex I points to IEC 62023 for document structure; that standard is not on file, so only the existence of a contents page is checked.",
    ),
    r(
        "iec60204.document-list",
        "17.3",
        &["Annex I"],
        Checked,
        "17.3 asks, unless agreed otherwise, for documents per IEC 61082-1, designations per IEC 61346 (81346 now), parts lists per IEC 62027 class B, and for the documents to be cross-referenced: each lists the others (under five documents), or the main documents are listed with number and title, or all documents of one level are in a parts list of that level. Read in the private summary of 60204-32:2008 and 60204-1:2018 Annex I. KoperCAD's main document is the contents page, which lists number and title, so only a missing title is judged. The form of the documents (61082-1) and the parts list class (62027) are not on file and not judged.",
    ),
    r(
        "iec60204.voltage-drop",
        "12.5",
        &[],
        Checked,
        "Main-circuit cable drop from the supply to the load at most 5 % of nominal voltage in normal operation; starting is not covered for main circuits.",
    ),
];

/// The pointer record of a rule.
pub fn clause_ref(rule_id: &str) -> Option<&'static ClauseRef> {
    IEC_CLAUSES.iter().find(|c| c.rule_id == rule_id)
}

/// National documents the IEC pointers sit next to.
#[derive(Debug, PartialEq, Eq)]
pub struct NationalBasis {
    pub id: &'static str,
    pub title: &'static str,
    /// The edition at hand.
    pub edition_held: &'static str,
    /// What KoperCAD takes from it.
    pub used_for: &'static str,
    /// What it deliberately does not do with it.
    pub not_used_for: &'static str,
}

/// The Dutch layer. NEN 1010 and NEN 3140 are not rule sets of their own:
/// no rule is attributed to them unless a clause was read.
pub static NATIONAL: &[NationalBasis] = &[
    NationalBasis {
        id: "nen1010",
        title: "NEN 1010, low-voltage installations (Netherlands)",
        edition_held: "NEN 1010:2007 with C1:2008; a later edition may exist, confirm before quoting",
        used_for: "The fixed installation that feeds the machine: supply protection, earthing system and the voltage drop and ampacity of cables outside the machine (building side, lane B).",
        not_used_for: "Wiring inside the machine's electrical equipment, which IEC 60204-1 governs; no rule of the IEC 60204-1 set cites NEN 1010.",
    },
    NationalBasis {
        id: "nen3140",
        title: "NEN 3140, operation of low-voltage installations (Netherlands)",
        edition_held: "NEN 3140:2011; a later edition may exist, confirm before quoting",
        used_for: "Working on or near live parts: lock-off, isolation and verification of dead state, which the documents and checklists of the handover point to.",
        not_used_for: "Design checks: it governs how people work on the equipment, so it produces no schematic rule.",
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::standards::{RULES, rules_of};

    #[test]
    fn every_iec_rule_has_a_pointer_that_matches_the_table() {
        for rule in rules_of(StandardSet::Iec60204) {
            let c = clause_ref(rule.id).unwrap_or_else(|| panic!("{} has no pointer", rule.id));
            assert_eq!(c.clause, rule.clause, "{}", rule.id);
            assert!(!c.note.is_empty());
        }
        for c in IEC_CLAUSES {
            assert!(RULES.iter().any(|r| r.id == c.rule_id), "{}", c.rule_id);
        }
    }

    #[test]
    fn every_set_has_an_edition_record() {
        for set in StandardSet::ALL {
            assert_eq!(edition_info(set).designation, set.edition());
        }
    }

    #[test]
    fn checked_editions_name_where_and_when() {
        for e in EDITIONS {
            assert_eq!(e.checked_against.is_some(), e.checked_on.is_some());
        }
    }
}
