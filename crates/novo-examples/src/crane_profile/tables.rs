//! Maker tables for the drive design: the kit's parts files read as the rows the sizing picks
//! from.
//!
//! The sizing ([`novo_drive::sizing::drive_design`]) never sees articles; it sees
//! [`Catalogue`] rows. This module turns parts rows into those rows by the data keys they carry:
//!
//! | Kind | Recognised by | Data keys read |
//! | --- | --- | --- |
//! | contactor | `function = "contactor"` or keyword `contactor` | `ac3_current_a` |
//! | motor protection breaker | keyword `mpcb` | `setting_min_a`, `setting_max_a`, optional `frame` (`small` or `large`) |
//! | frequency drive | keyword `drive` | `output_current_a`, `input_current_380v_a` |
//!
//! A row is used only when the key that decides the pick (the AC-3 current, the setting range, the
//! output and input current) is a number whose source is the maker's data sheet or a typed value;
//! an `estimated` deciding value never sizes anything and the row is listed in [`Tables::skipped`]
//! with the reason. Every used row carries a source line (article, deciding values, the document
//! it was read from), which the explain pane shows beside the value.
//!
//! Where a kind has no usable row the caller falls back to the generic ladders of the rule set
//! ([`Catalogue::from_ladders`]); the result then says so (basis derived, no source).

use novo_core::Value;
use novo_drive::sizing::drive_design::{BreakerRow, Catalogue, ContactorRow, DriveRow, RuleSet};
use novo_parts::{CatalogPart, DataSource};

/// The catalogue read from parts files, with the rows that were left out and why.
#[derive(Debug, Clone, PartialEq)]
pub struct Tables {
    pub catalogue: Catalogue,
    /// `(article, reason)` of every row of a recognised kind that was not used.
    pub skipped: Vec<(String, String)>,
}

fn num(p: &CatalogPart, key: &str) -> Option<f64> {
    match p.data.get(key)? {
        Value::Float(f) => Some(*f),
        Value::Int(i) => Some(*i as f64),
        _ => None,
    }
}

fn has_kw(p: &CatalogPart, word: &str) -> bool {
    p.keywords.iter().any(|k| k.eq_ignore_ascii_case(word))
}

/// `Ok(value)` when the key is a positive number from a data sheet or typed; else why not.
fn decisive(p: &CatalogPart, key: &str) -> Result<f64, String> {
    let v = num(p, key).filter(|v| v.is_finite() && *v > 0.0);
    let Some(v) = v else {
        return Err(format!("`{key}` is missing or not a positive number"));
    };
    match p.sources.get(key) {
        Some(DataSource::MakerDatasheet | DataSource::Typed) => Ok(v),
        _ => Err(format!(
            "`{key}` is not from a maker document or typed (estimated or unknown)"
        )),
    }
}

fn label(p: &CatalogPart) -> String {
    format!("{} {}", p.manufacturer, p.order_number)
}

/// The source line of a row: article, the deciding values and where they were read.
fn source_line(p: &CatalogPart, values: &[(&str, f64)]) -> String {
    let vals: Vec<String> = values.iter().map(|(k, v)| format!("{k} {v}")).collect();
    let doc = p
        .provenance
        .as_ref()
        .map(|x| x.file.as_str())
        .filter(|f| !f.is_empty())
        .unwrap_or("document not named");
    format!("{}: {} ({doc})", label(p), vals.join(", "))
}

/// Reads the rows of the parts files that the sizing uses.
pub fn tables_from_parts(parts: &[CatalogPart]) -> Tables {
    let mut cat = Catalogue::default();
    let mut skipped = Vec::new();
    for p in parts {
        let is_contactor = p.function == "contactor" || has_kw(p, "contactor");
        let is_breaker = has_kw(p, "mpcb");
        let is_drive = has_kw(p, "drive");
        let name = if p.type_number.is_empty() {
            p.order_number.clone()
        } else {
            p.type_number.clone()
        };
        if is_contactor {
            match decisive(p, "ac3_current_a") {
                Ok(a) => cat.contactors.push(ContactorRow {
                    name: p.order_number.clone(),
                    ac3_a: a,
                    source: Some(source_line(p, &[("AC-3 A", a)])),
                }),
                Err(why) => skipped.push((label(p), why)),
            }
        }
        if is_breaker {
            let r = decisive(p, "setting_min_a")
                .and_then(|lo| decisive(p, "setting_max_a").map(|hi| (lo, hi)));
            match r {
                Ok((lo, hi)) if lo < hi => {
                    let large = match p.data.get("frame") {
                        Some(Value::Text(t)) if t == "large" => Some(true),
                        Some(Value::Text(t)) if t == "small" => Some(false),
                        _ => None,
                    };
                    cat.breakers.push(BreakerRow {
                        name: name.clone(),
                        range_min_a: lo,
                        range_max_a: hi,
                        large_frame: large,
                        source: Some(source_line(
                            p,
                            &[("setting min A", lo), ("setting max A", hi)],
                        )),
                    });
                }
                Ok(_) => skipped.push((label(p), "setting range is empty".into())),
                Err(why) => skipped.push((label(p), why)),
            }
        }
        if is_drive {
            let r = decisive(p, "output_current_a")
                .and_then(|o| decisive(p, "input_current_380v_a").map(|i| (o, i)));
            match r {
                Ok((o, i)) => cat.drives.push(DriveRow {
                    name: p.order_number.clone(),
                    rated_output_a: o,
                    max_input_a: i,
                    source: Some(source_line(p, &[("output A", o), ("input A at 380 V", i)])),
                }),
                Err(why) => skipped.push((label(p), why)),
            }
        }
    }
    Tables {
        catalogue: cat,
        skipped,
    }
}

/// The catalogue the sizing uses: table rows where a kind has some, the generic ladders where
/// not. Drives have no ladder: without a table row a drive pick says "choose outside the table".
pub fn catalogue_with_tables(rules: &RuleSet, parts: &[CatalogPart]) -> Tables {
    let mut t = tables_from_parts(parts);
    let ladders = Catalogue::from_ladders(rules);
    if t.catalogue.breakers.is_empty() {
        t.catalogue.breakers = ladders.breakers;
    }
    if t.catalogue.contactors.is_empty() {
        t.catalogue.contactors = ladders.contactors;
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_drive::sizing::drive_design::{
        Basis, DriveInput, DriveKind, MotorData, Role, Rotor, drive_design,
    };

    const KIT_TABLES: &str =
        include_str!("../../../../addons/crane-kit/pack/data/parts/crane-tables.parts.toml");

    /// The kit's planning rows as shipped: every deciding value is estimated.
    fn shipped() -> Tables {
        let parts = novo_parts::parse_parts_file(KIT_TABLES).expect("kit tables read");
        catalogue_with_tables(&RuleSet::default(), &parts)
    }

    /// The same rows as a person would enter them: the deciding values typed in, so they are used.
    fn tables() -> Tables {
        let typed = KIT_TABLES.replace("\"estimated\"", "\"typed\"");
        let parts = novo_parts::parse_parts_file(&typed).expect("kit tables read");
        catalogue_with_tables(&RuleSet::default(), &parts)
    }

    fn input(role: Role, kind: DriveKind, fast: f64, count: u32) -> DriveInput {
        DriveInput {
            role,
            kind,
            motor: MotorData {
                current_fast_a: fast,
                current_slow_a: None,
                rotor: Rotor::Cylindrical,
            },
            count,
            prefer_large_frame: false,
            own_controller: false,
            brake_module: None,
            fixed: Vec::new(),
        }
    }

    #[test]
    fn the_shipped_planning_rows_are_estimated_and_never_used() {
        let t = shipped();
        // 11 contactors, 15 breakers and 12 drives are listed as skipped; the ladders take over.
        assert_eq!(t.skipped.len(), 38, "{:?}", t.skipped);
        assert!(t.skipped.iter().all(|(_, why)| why.contains("estimated")));
        assert!(t.catalogue.drives.is_empty());
        assert!(t.catalogue.breakers.iter().all(|b| b.source.is_none()));
    }

    #[test]
    fn kit_tables_are_all_used_when_typed() {
        let t = tables();
        assert!(t.skipped.is_empty(), "{:?}", t.skipped);
        assert_eq!(t.catalogue.contactors.len(), 11);
        assert_eq!(t.catalogue.breakers.len(), 15);
        assert_eq!(t.catalogue.drives.len(), 12);
    }

    /// Hand calculation: one-speed bridge, 2 motors of 3.1 A.
    /// Setting = 1.0 x 6.2 A -> the 4 to 6.3 A range, the smallest one that holds 6.2 A
    /// (MPCB-4-6.3 covers 4..6.3; MPCB-6-10 also holds it but is larger).
    /// Contactor: 2.5 x 2 x 3.1 = 15.5 A, above the 12 A floor -> smallest AC-3 >= 15.5 A is the 18 A row.
    #[test]
    fn hand_case_one_speed_bridge() {
        let t = tables();
        let d = drive_design(
            &input(Role::BridgeTravel, DriveKind::OneSpeed, 3.1, 2),
            &RuleSet::default(),
            &t.catalogue,
        )
        .unwrap();
        let b = d.get("protection_type").unwrap();
        assert_eq!(b.text, "MPCB-4-6.3");
        assert_eq!(b.basis, Basis::Catalogue);
        assert!(b.source.as_deref().unwrap().contains("setting max A 6.3"));
        let c = d.get("contactor").unwrap();
        assert_eq!(c.text, "CONTACTOR-AC3-18");
        assert_eq!(c.number, Some(18.0));
        assert_eq!(c.basis, Basis::Catalogue);
        assert!(c.source.as_deref().unwrap().contains("AC-3 A 18"));
    }

    /// Hand calculation: frequency-drive hoist, 1 motor of 9.5 A (rows as typed by a person).
    /// Drive output >= 2.0 x 9.5 = 19 A -> smallest row with In >= 19 A is the 11 kW row (20.8 A);
    /// its line current at 380 V is 27.0 A -> line contactor AC-3 >= 27.0 A -> the 32 A row;
    /// feed breaker setting 27.0 A -> the 24 to 32 A range.
    #[test]
    fn hand_case_drive_hoist() {
        let t = tables();
        let d = drive_design(
            &input(Role::Hoist, DriveKind::FrequencyDrive, 9.5, 1),
            &RuleSet::default(),
            &t.catalogue,
        )
        .unwrap();
        assert_eq!(d.get("drive").unwrap().text, "DRIVE-11000W");
        assert_eq!(d.get("drive").unwrap().number, Some(20.8));
        assert_eq!(d.get("line_contactor").unwrap().text, "CONTACTOR-AC3-32");
        assert_eq!(d.get("feed_breaker_setting_a").unwrap().number, Some(27.0));
        assert_eq!(d.get("feed_breaker_type").unwrap().text, "MPCB-24-32");
    }

    /// Too large for any row: the pick says so and never invents a part.
    #[test]
    fn oversize_drive_is_flagged_not_invented() {
        let t = tables();
        let d = drive_design(
            &input(Role::Hoist, DriveKind::FrequencyDrive, 60.0, 1),
            &RuleSet::default(),
            &t.catalogue,
        )
        .unwrap();
        assert_eq!(d.get("drive").unwrap().text, "choose outside the table");
        assert_eq!(d.get("drive").unwrap().basis, Basis::ToCheck);
    }

    fn row(extra: &str) -> Vec<CatalogPart> {
        let text = format!(
            "format = 1\n[[part]]\nmanufacturer = \"X\"\norder_number = \"C1\"\nkeywords = [\"contactor\"]\n{extra}\n"
        );
        novo_parts::parse_parts_file(&text).unwrap()
    }

    #[test]
    fn estimated_deciding_value_is_never_used() {
        let t = tables_from_parts(&row(
            "data = { ac3_current_a = 25.0 }\nsources = { ac3_current_a = \"estimated\" }\nprovenance = { source = \"authored\" }",
        ));
        assert!(t.catalogue.contactors.is_empty());
        assert_eq!(t.skipped.len(), 1);
        assert!(t.skipped[0].1.contains("estimated"));
    }

    #[test]
    fn typed_value_is_used_and_row_without_source_line_names_it() {
        let t = tables_from_parts(&row(
            "data = { ac3_current_a = 25.0 }\nsources = { ac3_current_a = \"typed\" }\nprovenance = { source = \"authored\" }",
        ));
        assert_eq!(t.catalogue.contactors.len(), 1);
        let s = t.catalogue.contactors[0].source.clone().unwrap();
        assert!(
            s.contains("X C1") && s.contains("document not named"),
            "{s}"
        );
    }

    #[test]
    fn empty_tables_fall_back_to_ladders() {
        let t = catalogue_with_tables(&RuleSet::default(), &[]);
        assert!(!t.catalogue.breakers.is_empty());
        assert!(!t.catalogue.contactors.is_empty());
        assert!(t.catalogue.drives.is_empty());
        assert!(t.catalogue.breakers[0].source.is_none());
    }
}
