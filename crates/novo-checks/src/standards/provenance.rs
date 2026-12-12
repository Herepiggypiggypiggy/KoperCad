//! Where the numbers behind the rules come from, and how far to trust them.
//!
//! Most rules are structural (is there a disconnecting device, is the wire
//! green-yellow) and need no number. A few compare against a limit or a
//! table value that was entered without access to the licensed text of the
//! standard. Those are listed here, each with the rules that use it, so the
//! compliance document can mark a pass that rests on one as resting on a
//! *planning value* instead of silently passing.
//!
//! Nothing in this register is "verified": verifying means reading the
//! licensed clause. The engineer does that, and records the outcome by
//! overriding the value in the project (`standards.<set>.<name>`), which the
//! document then shows as a project value.

use super::StandardSet;

/// What kind of basis a value has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BasisKind {
    /// A limit or table value entered from secondary knowledge, not checked
    /// against the licensed standard.
    Planning,
    /// A simplified calculation method, a model of what the standard asks.
    Model,
    /// Read in a licensed copy of the edition named on the set and found to
    /// agree with the clause.
    Checked,
}

impl BasisKind {
    pub fn label(self) -> &'static str {
        match self {
            BasisKind::Planning => "Planning value",
            BasisKind::Model => "Simplified model",
            BasisKind::Checked => "Checked against the edition",
        }
    }
}

/// One number, table or method that rules depend on.
#[derive(Debug, PartialEq, Eq)]
pub struct BasisItem {
    pub id: &'static str,
    pub kind: BasisKind,
    pub set: StandardSet,
    /// What the value is, in our words.
    pub what: &'static str,
    /// What was done to check it, and what was not.
    pub checked: &'static str,
    /// Rule ids that compare against it.
    pub used_by: &'static [&'static str],
}

const CHECKED_2018: &str =
    "Read in NEN-EN-IEC 60204-1:2018 (Dutch edition) on 2026-12-07 and found to agree.";

const NOT_LICENSED: &str = "Entered without the licensed text; compared by hand with independent recollection of the usual published values only. Not checked against the standard.";

/// Every planning value and model the rules use.
pub static BASIS: &[BasisItem] = &[
    BasisItem {
        id: "iec.pe-steps",
        kind: BasisKind::Checked,
        set: StandardSet::Iec60204,
        what: "Protective conductor size steps for copper: equal up to 16 mm2, then 16 mm2, then half above 35 mm2 (Table 1).",
        checked: CHECKED_2018,
        used_by: &["iec60204.pe-size"],
    },
    BasisItem {
        id: "iec.min-sections",
        kind: BasisKind::Checked,
        set: StandardSet::Iec60204,
        what: "Smallest copper cross-sections (12.2, Table 5): inside enclosures 0.75 mm2 main and 0.2 mm2 control; outside 1.0 mm2 main and 1.0 mm2 control for single conductors, 0.75 mm2 and 0.2 mm2 for cable cores.",
        checked: CHECKED_2018,
        used_by: &["iec60204.min-section"],
    },
    BasisItem {
        id: "iec.drop-limit",
        kind: BasisKind::Checked,
        set: StandardSet::Iec60204,
        what: "Voltage drop limit of the main-circuit cables (12.5): 5 % of nominal voltage from the supply to the load in normal operation.",
        checked: CHECKED_2018,
        used_by: &["iec60204.voltage-drop"],
    },
    BasisItem {
        id: "iec.supply-marking",
        kind: BasisKind::Planning,
        set: StandardSet::Iec60204,
        what: "Letter codes of supply terminals (L1 L2 L3 N PE; L+, L- or M for dc) as IEC 60445 gives them. Clause 5.1 asking for the marking was read; the 60445 table was not.",
        checked: "IEC 60445 is not on file; the codes are the usual ones. Not checked against the standard.",
        used_by: &["iec60204.supply-terminal-marking"],
    },
    BasisItem {
        id: "iec.documentation",
        kind: BasisKind::Checked,
        set: StandardSet::Iec60204,
        what: "Content asked of the technical documentation (17.2: main document, supply data, system type, short-circuit current) and of the equipment marking (16.4).",
        checked: "Clauses 16.4, 17.1 and 17.2 and Annex I read in NEN-EN-IEC 60204-1:2018 (Dutch edition) on 2026-12-07. The standards Annex I names for document structure (IEC 62023), parts lists (IEC 62027) and diagrams (IEC 61082-1) are not on file, so only the existence of the lists is judged, not their form.",
        used_by: &[
            "iec60204.installation-data",
            "iec60204.main-document",
            "iec60204.document-list",
        ],
    },
    BasisItem {
        id: "iec.colours",
        kind: BasisKind::Checked,
        set: StandardSet::Iec60204,
        what: "Conductor colours by circuit type (power, ac control, dc control, live with supply off); recommendations in 13.2.4, cables may deviate.",
        checked: CHECKED_2018,
        used_by: &["iec60204.conductor-colour"],
    },
    BasisItem {
        id: "iec.control-voltage",
        kind: BasisKind::Checked,
        set: StandardSet::Iec60204,
        what: "Preferred control circuit voltage limits (9.1.2): 230 V ac at 50 Hz, 277 V ac at 60 Hz, 220 V dc.",
        checked: "Read in NEN-EN-IEC 60204-1:2018 (Dutch edition) on 2026-12-07. The earlier values (277 V ac, 250 V dc) did not match it and were replaced.",
        used_by: &["iec60204.control-voltage"],
    },
    BasisItem {
        id: "iec.ampacity-tables",
        kind: BasisKind::Planning,
        set: StandardSet::Iec60204,
        what: "Conductor ampacities of copper cables by installation method (B1, B2, C), insulation (PVC, XLPE) and loaded conductors, with the ambient temperature and grouping correction factors, in the layout of IEC 60364-5-52. Methods and combinations without a value are reported as not checkable, never guessed.",
        checked: "Entered without the licensed text; the cells agree with independent recollection of the usual published values, with no discrepancy seen. Not checked against the standard. Load your licensed copy through the CSV table loader to replace them.",
        used_by: &["iec60204.conductor-ampacity"],
    },
    BasisItem {
        id: "nfpa.ground-steps",
        kind: BasisKind::Planning,
        set: StandardSet::Nfpa79,
        what: "Smallest equipment grounding conductor per overcurrent device rating (copper steps, 14 AWG up to 4/0 AWG).",
        checked: NOT_LICENSED,
        used_by: &["nfpa79.ground-size", "ul508a.ground-size"],
    },
    BasisItem {
        id: "nfpa.colours",
        kind: BasisKind::Planning,
        set: StandardSet::Nfpa79,
        what: "Conductor colours by circuit type.",
        checked: NOT_LICENSED,
        used_by: &["nfpa79.conductor-colour"],
    },
    BasisItem {
        id: "nfpa.control-voltage",
        kind: BasisKind::Planning,
        set: StandardSet::Nfpa79,
        what: "Control circuit voltage limit: 120 V ac.",
        checked: NOT_LICENSED,
        used_by: &["nfpa79.control-voltage"],
    },
    BasisItem {
        id: "awg.ampacity",
        kind: BasisKind::Planning,
        set: StandardSet::Nfpa79,
        what: "Copper conductor ampacities in AWG at 60 and 75 degrees C terminations (18 to 4/0 AWG), and the metric to AWG mapping (a wire counts as the largest AWG size it covers).",
        checked: NOT_LICENSED,
        used_by: &["nfpa79.conductor-ampacity", "ul508a.conductor-ampacity"],
    },
    BasisItem {
        id: "motor.branch-percent",
        kind: BasisKind::Planning,
        set: StandardSet::Nfpa79,
        what: "Motor branch protection limits as a percentage of full-load current (300 % fuse, 175 % time-delay fuse, 250 % inverse-time breaker, 800 % instantaneous).",
        checked: NOT_LICENSED,
        used_by: &["nfpa79.motor-branch-size", "ul508a.motor-branch-size"],
    },
    BasisItem {
        id: "motor.overload-percent",
        kind: BasisKind::Planning,
        set: StandardSet::Ul508a,
        what: "Motor overload setting limits as a percentage of the nameplate current.",
        checked: NOT_LICENSED,
        used_by: &["ul508a.overload-setting"],
    },
    BasisItem {
        id: "sccr.method",
        kind: BasisKind::Model,
        set: StandardSet::Ul508a,
        what: "Short-circuit current rating: lowest component rating, raised behind a current-limiting device within that component's rating. Combination ratings and transformer secondaries are not modelled. Unmarked-component defaults are not built in.",
        checked: "A simplified model of the Supplement SB method, tested against hand-worked cases. Not a substitute for the full method.",
        used_by: &[
            "nfpa79.sccr",
            "ul508a.sccr-components",
            "ul508a.sccr-adequate",
            "ul508a.sccr-marking",
        ],
    },
];

/// Items a rule rests on.
pub fn basis_of(rule_id: &str) -> Vec<&'static BasisItem> {
    BASIS
        .iter()
        .filter(|b| b.used_by.contains(&rule_id))
        .collect()
}

/// The project's overrides for a set: keys `standards.<set>.<name>`, which
/// replace a built-in limit with a value the engineer entered.
pub fn overrides(project: &novo_core::Project, set: StandardSet) -> Vec<String> {
    let prefix = format!("{}{}.", super::keys::OVERRIDE_PREFIX, set.id());
    let mut keys: Vec<String> = project
        .info()
        .properties
        .keys()
        .filter(|k| k.starts_with(&prefix))
        .cloned()
        .collect();
    keys.sort();
    keys
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::standards::RULES;

    #[test]
    fn every_basis_rule_exists() {
        for b in BASIS {
            for id in b.used_by {
                assert!(RULES.iter().any(|r| r.id == *id), "{id} in {}", b.id);
            }
        }
    }

    #[test]
    fn every_rule_that_asks_for_confirmation_has_a_basis() {
        for r in RULES.iter().filter(|r| r.verify.is_some()) {
            assert!(!basis_of(r.id).is_empty(), "{} has no basis entry", r.id);
        }
    }
}
