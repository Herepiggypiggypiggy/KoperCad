//! Handover documents of a crane (crane kit K16): the data sheet, the test and inspection
//! checklist and the class table, written from the answers the configurator keeps.
//!
//! The checklist is a plain list of things to look at and test, in our own words; it copies no
//! standard text and is not an inspection record that satisfies a national rule (ISO 9927, EN
//! 13001 and local law apply). The test loads are the typical ones and are tagged as such. The
//! figures of the data sheet are the sizing estimates, with their tags.

use super::TableStatus;
use super::class_tables::ClassTables;
use super::crane_config::{CraneInputs, size_crane_default};
use crate::error::InputError;

/// Which handover document to write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Document {
    DataSheet,
    Checklist,
    ClassTable,
    /// All three, one after the other.
    All,
}

impl Document {
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "data_sheet" => Some(Self::DataSheet),
            "checklist" => Some(Self::Checklist),
            "class_table" => Some(Self::ClassTable),
            "all" => Some(Self::All),
            _ => None,
        }
    }
}

/// Typical proof load factors of the load test: static and dynamic, as a share of the rated load.
/// Typical figures; the rule that applies to the crane decides.
pub const STATIC_TEST_FACTOR: f64 = 1.25;
pub const DYNAMIC_TEST_FACTOR: f64 = 1.10;

/// The chosen document(s) as text.
pub fn handover(inputs: &CraneInputs, which: Document) -> Result<String, InputError> {
    match which {
        Document::DataSheet => data_sheet(inputs),
        Document::Checklist => Ok(checklist(inputs)),
        Document::ClassTable => Ok(class_table(&ClassTables::unverified_default())),
        Document::All => Ok(format!(
            "{}\n{}\n{}",
            data_sheet(inputs)?,
            checklist(inputs),
            class_table(&ClassTables::unverified_default())
        )),
    }
}

fn data_sheet(i: &CraneInputs) -> Result<String, InputError> {
    let sizing = size_crane_default(i)?;
    let mut out = String::from(
        "Crane data sheet (estimate, a calculation aid; not a design approval or a certification)\n",
    );
    out.push_str(&format!(
        "Rated load: {:.0} kg\nLifting height: {} m at {} m/min on {} falls\n\
Span: {} m, runway {} m\nTrolley {} m/min, bridge {} m/min\n\
Duty: load spectrum Q{}, {} lifts per hour, {} h per day, {} days per year, {} years\n",
        i.capacity_kg,
        i.hoist_height_m,
        i.hoist_speed_m_min,
        i.falls,
        i.span_m,
        i.runway_m,
        i.trolley_speed_m_min,
        i.bridge_speed_m_min,
        i.spectrum,
        i.lifts_per_hour,
        i.hours_per_day,
        i.days_per_year,
        i.years
    ));
    // The sizing report minus its own title line: the lines carry their tags.
    for line in sizing.report().lines().skip(1) {
        out.push_str(line);
        out.push('\n');
    }
    Ok(out)
}

fn checklist(i: &CraneInputs) -> String {
    let stat = i.capacity_kg * STATIC_TEST_FACTOR;
    let dynamic = i.capacity_kg * DYNAMIC_TEST_FACTOR;
    let mut out = String::from(
        "Crane test and inspection checklist (a worksheet of what to look at; not an inspection \
record and not a certification)\n",
    );
    let sections: [(&str, Vec<String>); 6] = [
        (
            "Documents and marking",
            vec![
                "Data sheet, circuit diagrams and cabinet drawings are on site".into(),
                format!(
                    "Rated load {:.0} kg is marked on the crane and on the hook block",
                    i.capacity_kg
                ),
                "Operating instructions are with the crane".into(),
            ],
        ),
        (
            "Structure, rope and hook",
            vec![
                "Girder, end carriages and runway: no cracks, loose bolts or damage".into(),
                format!(
                    "Rope: {} falls reeved correctly, no broken wires or kinks",
                    i.falls
                ),
                "Hook latch closes; hook has no wear or opening".into(),
            ],
        ),
        (
            "Limits and stops",
            vec![
                "Upper hoist limit stops the hook before the block meets the trolley".into(),
                "Lower hoist limit leaves turns of rope on the drum".into(),
                "Upper and lower ultimate limits cut the hoist power without the working limit"
                    .into(),
                "Trolley and bridge end limits stop before the buffers".into(),
                "Buffers and end stops are fixed".into(),
            ],
        ),
        (
            "Brakes and drives",
            vec![
                "Hoist brake holds the rated load at standstill".into(),
                "Brake opens fully and does not drag (listen, feel the temperature)".into(),
                "Travel brakes stop the crane without a hard knock".into(),
                "Direction of each motion matches its button".into(),
            ],
        ),
        (
            "Control and safety",
            vec![
                "Emergency stop on the radio and on the cabinet cuts the main contactor".into(),
                "Reset is needed after an emergency stop and after a radio loss".into(),
                "Radio loss stops every motion".into(),
                "Overload cut-out stops lifting above the setting".into(),
                "Phase monitor trips on a lost phase".into(),
            ],
        ),
        (
            "Load test (typical factors, confirm with the rule that applies)",
            vec![
                format!(
                    "Dynamic test at about {dynamic:.0} kg ({:.0} % of rated): all motions, limits and brakes",
                    DYNAMIC_TEST_FACTOR * 100.0
                ),
                format!(
                    "Static test at about {stat:.0} kg ({:.0} % of rated): hold, then check for deformation",
                    STATIC_TEST_FACTOR * 100.0
                ),
                "Deflection and brake holding noted in the record".into(),
            ],
        ),
    ];
    for (title, items) in sections {
        out.push_str(&format!("{title}\n"));
        for item in items {
            out.push_str(&format!("  [ ] {item}\n"));
        }
    }
    out.push_str("Inspector, date and signature: ____________________\n");
    out
}

fn class_table(t: &ClassTables) -> String {
    let mut out = String::from(
        "Crane group table: group A1..A8 by load spectrum Q and utilization class U\n",
    );
    out.push_str("      ");
    for u in 0..10 {
        out.push_str(&format!(" U{u}"));
    }
    out.push('\n');
    for (q, row) in t.group_matrix.iter().enumerate() {
        out.push_str(&format!("  Q{}  ", q + 1));
        for g in row {
            out.push_str(&format!("  A{g}"));
        }
        out.push('\n');
    }
    out.push_str(&format!(
        "Spectrum limits (km): Q1 up to {}, Q2 up to {}, Q3 up to {}, Q4 above\n",
        t.spectrum_limits[0], t.spectrum_limits[1], t.spectrum_limits[2]
    ));
    out.push_str(match t.status {
        TableStatus::Unverified => "Tables unverified: compare with EN 13001, EN 15011, ISO 4301\n",
        TableStatus::Verified => "Tables checked\n",
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_checklist_names_the_test_loads_of_the_crane() {
        let i = CraneInputs {
            capacity_kg: 8000.0,
            ..CraneInputs::default()
        };
        let text = handover(&i, Document::Checklist).unwrap();
        assert!(text.contains("10000 kg"), "static 125 % of 8000: {text}");
        assert!(text.contains("8800 kg"), "dynamic 110 % of 8000: {text}");
        assert!(text.contains("Rated load 8000 kg"));
        assert!(text.contains("[ ] Radio loss stops every motion"));
    }

    #[test]
    fn the_data_sheet_keeps_the_sizing_tags_and_the_answers() {
        let text = handover(&CraneInputs::default(), Document::DataSheet).unwrap();
        assert!(text.starts_with("Crane data sheet"));
        assert!(text.contains("Rated load: 5000 kg"));
        assert!(text.contains("table unverified") || text.contains("(estimate)"));
        assert!(text.contains("not a design approval"));
    }

    #[test]
    fn the_class_table_shows_the_matrix_and_its_status() {
        let text = handover(&CraneInputs::default(), Document::ClassTable).unwrap();
        assert!(text.contains("Q1"));
        assert!(text.contains("A8"));
        assert!(text.contains("unverified"));
    }

    #[test]
    fn all_is_the_three_in_a_row_and_a_bad_answer_is_an_error() {
        let all = handover(&CraneInputs::default(), Document::All).unwrap();
        assert!(
            all.contains("data sheet") && all.contains("checklist") && all.contains("group table")
        );
        let bad = CraneInputs {
            capacity_kg: 0.0,
            ..CraneInputs::default()
        };
        assert!(handover(&bad, Document::DataSheet).is_err());
        assert_eq!(Document::from_id("all"), Some(Document::All));
        assert_eq!(Document::from_id("x"), None);
    }
}
