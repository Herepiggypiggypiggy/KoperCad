//! The lineup documents of a motor control centre: the feeder schedule, the section schedule and
//! the nameplate sheet, read from the open project (T12 of the MCC kit plan).
//!
//! A feeder is found by its tags, the way the lineup generator names them: the motor protection
//! `-Q<n>` in a cabinet section, the contactor `-K<n>`, the frequency drive `-U<n>`, the motor
//! `-M<n>` (usually in the field) and, for a star-delta feeder, the contactors `-K<n>1` and
//! `-K<n>2`. Because everything is read from the project, the documents follow the edits made after
//! the lineup was generated. Currents are not computed here: the lineup check owns the estimates.
//! The outputs are plain [`ReportOutput`]s, so the same tables go to a sheet, a CSV file or a page.

use std::collections::BTreeMap;

use novo_core::{DeviceTag, Project};

use crate::order::{function_of, location_of, tag_cmp};
use crate::table::{Cell, Column, ReportOutput, Section};

/// How a feeder starts its motor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Starter {
    DirectOnLine,
    StarDelta,
    Drive,
    Reversing,
    SoftStarter,
}

impl Starter {
    pub fn text(self) -> &'static str {
        match self {
            Starter::DirectOnLine => "Direct on line",
            Starter::StarDelta => "Star-delta",
            Starter::Drive => "Frequency drive",
            Starter::Reversing => "Reversing",
            Starter::SoftStarter => "Soft starter",
        }
    }

    /// The starter a configurator row names (`dol`, `drive`, `star-delta`, `reversing`, `soft`);
    /// anything else reads as direct on line, as the configurator does for `dol`.
    pub fn from_row_key(key: &str) -> Starter {
        match key {
            "drive" => Starter::Drive,
            "star-delta" => Starter::StarDelta,
            "reversing" => Starter::Reversing,
            "soft" => Starter::SoftStarter,
            _ => Starter::DirectOnLine,
        }
    }
}

/// One feeder as the documents list it.
#[derive(Debug, Clone, PartialEq)]
pub struct Feeder {
    /// The structure of the plant, `=PHM`.
    pub plant: String,
    /// The cabinet section, `+CAB`, `+CAB2`.
    pub section: String,
    /// The title the section was given when the lineup was configured (`mcc.config.sections`),
    /// empty for a one-enclosure lineup or when the project keeps no answers.
    pub section_title: String,
    pub number: u32,
    pub name: String,
    pub starter: Starter,
    pub breaker_tag: String,
    pub breaker_article: String,
    /// Setting range of the motor protection, `3.5-5 A`, empty when the part gives none.
    pub setting: String,
    pub contactor_article: String,
    pub drive_article: String,
    pub motor_article: String,
    pub motor_kw: Option<f64>,
    pub cable_tag: String,
    pub cable_m: Option<f64>,
    pub cable_article: String,
    /// Conductor section of the motor cable from its cores, mm2; `None` when no core states one.
    pub cable_mm2: Option<f64>,
    /// Rated current of the motor from its part, when the part gives one.
    pub motor_current_a: Option<f64>,
    /// Power loss of the parts of the feeder (protection, contactors, drive or soft starter),
    /// W, summed over the parts that state one; `None` when none does.
    pub loss_w: Option<f64>,
    /// How many parts of the feeder state no power loss (the sum then leaves them out).
    pub loss_missing_parts: usize,
}

/// The number of a product level such as `Q12`: the letter and the digits after it.
fn level_number(level: &str, letter: char) -> Option<u32> {
    let rest = level.strip_prefix(letter)?;
    if rest.is_empty() || !rest.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    rest.parse().ok()
}

fn product_of(tag: &DeviceTag) -> &str {
    tag.product.first().map_or("", String::as_str)
}

fn num(v: &novo_core::Value) -> Option<f64> {
    match v {
        novo_core::Value::Float(f) => Some(*f),
        novo_core::Value::Int(i) => Some(*i as f64),
        _ => None,
    }
}

fn number_text(v: f64) -> String {
    let t = format!("{v:.1}");
    t.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// The feeders of the project in section and number order.
pub fn feeders(project: &Project) -> Vec<Feeder> {
    // Devices by (plant, product code), so the lookups below are one step each.
    let mut by_code: BTreeMap<(String, String), &novo_core::Device> = BTreeMap::new();
    for d in project.devices() {
        by_code
            .entry((function_of(&d.tag), product_of(&d.tag).to_owned()))
            .or_insert(d);
    }
    let cable_of = |plant: &str, n: u32| {
        let want = format!("W{n}");
        project
            .cables()
            .find(|c| function_of(&c.tag) == plant && product_of(&c.tag) == want)
    };
    let part_of = |d: Option<&&novo_core::Device>| {
        d.and_then(|d| d.parts.first())
            .and_then(|p| project.part(*p))
    };
    let article = |d: Option<&&novo_core::Device>| {
        part_of(d).map_or(String::new(), |p| {
            if p.manufacturer.is_empty() || p.manufacturer == "Generic" {
                p.order_number.clone()
            } else {
                format!("{} {}", p.manufacturer, p.order_number)
            }
        })
    };
    let mut out = Vec::new();
    let mut qs: Vec<&novo_core::Device> = project
        .devices()
        .filter(|d| level_number(product_of(&d.tag), 'Q').is_some())
        // "<feeder> motor protection", with the setting after it where one is stated.
        .filter(|d| d.description.contains("motor protection"))
        .collect();
    qs.sort_by(|a, b| tag_cmp(&a.tag, &b.tag));
    for q in qs {
        let Some(n) = level_number(product_of(&q.tag), 'Q') else {
            continue;
        };
        let plant = function_of(&q.tag);
        let get = |code: String| by_code.get(&(plant.clone(), code));
        // The unit between contactor and motor, `-U<n>`, is a frequency drive or a soft starter
        // (its description says which); a second contactor `-K<n>1` is the reverse contactor, or
        // with `-K<n>2` as well the star contactor of a star-delta starter.
        let drive = get(format!("U{n}"));
        // `K<n>1` is the main contactor of feeder `<n>1` when that feeder has its own motor
        // protection (above ten feeders: K111 is feeder 111's, not a second contactor of 11).
        let second = |k: u8| get(format!("K{n}{k}")).is_some() && get(format!("Q{n}{k}")).is_none();
        let star = second(1) && second(2);
        let reversing = second(1) && !star;
        let starter = if let Some(u) = drive {
            if u.description.ends_with("soft starter") {
                Starter::SoftStarter
            } else {
                Starter::Drive
            }
        } else if star {
            Starter::StarDelta
        } else if reversing {
            Starter::Reversing
        } else {
            Starter::DirectOnLine
        };
        let motor = get(format!("M{n}"));
        let contactor = get(format!("K{n}"));
        let breaker_part = part_of(Some(&q));
        let setting = breaker_part
            .and_then(|p| {
                let min = p.properties.get("setting_min_a")?;
                let max = p.properties.get("setting_max_a")?;
                Some(format!(
                    "{}-{} A",
                    number_text(num(min)?),
                    number_text(num(max)?)
                ))
            })
            // A breaker without a setting range (a planning article) is set to the current of
            // its motor: the schedule says so instead of leaving the cell empty (PW-B-064).
            .or_else(|| {
                let amps = part_of(motor)?
                    .properties
                    .get("rated_current_a")
                    .and_then(num)?;
                Some(format!("{} A (motor current)", number_text(amps)))
            })
            .unwrap_or_default();
        // What the breaker is set to, after the range it can be set in.
        let setting = match q.properties.get("setting_a").and_then(num) {
            Some(a) if setting.is_empty() => format!("set {} A", number_text(a)),
            Some(a) => format!("{setting}, set {} A", number_text(a)),
            None => setting,
        };
        let kw = part_of(motor)
            .and_then(|p| p.properties.get("rated_power_kw"))
            .and_then(num);
        let name = q
            .description
            .split_once(" motor protection")
            .map_or(q.description.as_str(), |(name, _)| name)
            .to_owned();
        let cable = cable_of(&plant, n);
        let motor_current_a = part_of(motor)
            .and_then(|p| p.properties.get("rated_current_a"))
            .and_then(num);
        let mut loss_w: Option<f64> = None;
        let mut loss_missing = 0usize;
        for code in [
            format!("Q{n}"),
            format!("K{n}"),
            format!("K{n}1"),
            format!("K{n}2"),
            format!("U{n}"),
        ] {
            let d = get(code.clone()).filter(|_| {
                // A second contactor counts only where the same tag is no other feeder's main one.
                !(code == format!("K{n}1") && !second(1) || code == format!("K{n}2") && !second(2))
            });
            if d.is_none() {
                continue;
            }
            if let Some(w) = part_of(d)
                .and_then(|p| p.properties.get("power_loss_w"))
                .and_then(num)
            {
                *loss_w.get_or_insert(0.0) += w;
            } else {
                loss_missing += 1;
            }
        }
        out.push(Feeder {
            plant,
            section: location_of(&q.tag),
            section_title: String::new(),
            number: n,
            name,
            starter,
            breaker_tag: q.tag.to_string(),
            breaker_article: article(Some(&q)),
            setting,
            contactor_article: article(contactor),
            drive_article: article(drive),
            motor_article: article(motor),
            motor_kw: kw,
            cable_tag: cable.map_or(String::new(), |c| c.tag.to_string()),
            cable_m: cable.and_then(|c| c.length_m),
            cable_article: cable
                .and_then(|c| c.part)
                .and_then(|p| project.part(p))
                .map_or(String::new(), |p| p.order_number.clone()),
            cable_mm2: cable.and_then(|c| c.cores.iter().find_map(|k| k.cross_section_mm2)),
            motor_current_a,
            // A sum of floats is shown to 0.1 W, not as 6.960000000000001.
            loss_w: loss_w.map(|w| (w * 10.0).round() / 10.0),
            loss_missing_parts: loss_missing,
        });
    }
    out.sort_by(|a, b| {
        a.plant
            .cmp(&b.plant)
            .then_with(|| natural(&a.section).cmp(&natural(&b.section)))
            .then(a.number.cmp(&b.number))
    });
    assign_titles(project, &mut out);
    out
}

/// The titles the configurator kept, in section order, matched to the cabinet sections in their
/// natural order. Only when the numbers agree and the lineup has several sections.
fn assign_titles(project: &Project, feeders: &mut [Feeder]) {
    let Some(novo_core::Value::Text(kept)) = project.info().properties.get("mcc.config.sections")
    else {
        return;
    };
    let titles: Vec<&str> = kept.lines().filter_map(|l| l.split('|').next()).collect();
    let mut sections: Vec<(String, String)> = Vec::new();
    for f in feeders.iter() {
        let key = (f.plant.clone(), f.section.clone());
        if !sections.contains(&key) {
            sections.push(key);
        }
    }
    if titles.len() != sections.len() || titles.len() < 2 {
        return;
    }
    for f in feeders.iter_mut() {
        if let Some(i) = sections
            .iter()
            .position(|(p, s)| *p == f.plant && *s == f.section)
        {
            f.section_title = titles[i].to_owned();
        }
    }
}

/// `+CAB2` before `+CAB10`.
fn natural(s: &str) -> (String, u32) {
    let digits: String = s.chars().rev().take_while(char::is_ascii_digit).collect();
    let digits: String = digits.chars().rev().collect();
    let head = s[..s.len() - digits.len()].to_owned();
    (head, digits.parse().unwrap_or(0))
}

fn kw_cell(v: Option<f64>) -> Cell {
    v.map_or(Cell::Empty, Cell::Number)
}

/// The feeder schedule: one row per feeder with the article of each unit.
pub fn feeder_schedule(feeders: &[Feeder]) -> ReportOutput {
    let mut s = Section::new(
        "feeders",
        "Feeder schedule",
        vec![
            Column::new("section", "Section", 10.0),
            Column::new("title", "Section title", 18.0),
            Column::new("no", "No", 6.0).right(),
            Column::new("feeder", "Feeder", 28.0),
            Column::new("starter", "Starter", 16.0),
            Column::new("kw", "Motor kW", 10.0).right(),
            Column::new("breaker", "Motor protection", 26.0),
            Column::new("setting", "Setting", 12.0),
            Column::new("contactor", "Contactor", 26.0),
            Column::new("drive", "Drive", 24.0),
            Column::new("motor", "Motor", 26.0),
            Column::new("cable", "Cable", 14.0),
            Column::new("length", "Cable m", 9.0).right(),
        ],
    );
    for f in feeders {
        s.push(
            vec![
                Cell::text(f.section.clone()),
                Cell::text(f.section_title.clone()),
                Cell::Int(i64::from(f.number)),
                Cell::text(f.name.clone()),
                Cell::text(f.starter.text()),
                kw_cell(f.motor_kw),
                Cell::text(f.breaker_article.clone()),
                Cell::text(f.setting.clone()),
                Cell::text(f.contactor_article.clone()),
                Cell::text(f.drive_article.clone()),
                Cell::text(f.motor_article.clone()),
                Cell::text(f.cable_tag.clone()),
                kw_cell(f.cable_m),
            ],
            vec![],
        );
    }
    ReportOutput {
        report: "lineup-feeders".into(),
        title: "Feeder schedule".into(),
        revision: 0,
        sections: vec![s],
    }
}

/// The section schedule: feeders, drives and connected motor power per cabinet section.
pub fn section_schedule(feeders: &[Feeder]) -> ReportOutput {
    let mut s = Section::new(
        "sections",
        "Section schedule",
        vec![
            Column::new("section", "Section", 12.0),
            Column::new("title", "Section title", 18.0),
            Column::new("feeders", "Feeders", 9.0).right(),
            Column::new("dol", "Direct on line", 14.0).right(),
            Column::new("sd", "Star-delta", 12.0).right(),
            Column::new("drive", "Drives", 9.0).right(),
            Column::new("rev", "Reversing", 10.0).right(),
            Column::new("soft", "Soft starters", 13.0).right(),
            Column::new("kw", "Connected kW", 13.0).right(),
            Column::new("cable", "Motor cable m", 13.0).right(),
        ],
    );
    let mut order: Vec<(String, String)> = Vec::new();
    for f in feeders {
        let key = (f.plant.clone(), f.section.clone());
        if !order.contains(&key) {
            order.push(key);
        }
    }
    let (mut tn, mut tkw, mut tm) = (0i64, 0.0, 0.0);
    for (plant, section) in order {
        let mine: Vec<&Feeder> = feeders
            .iter()
            .filter(|f| f.plant == plant && f.section == section)
            .collect();
        let count = |st| mine.iter().filter(|f| f.starter == st).count() as i64;
        let kw: f64 = mine.iter().filter_map(|f| f.motor_kw).sum();
        let m: f64 = mine.iter().filter_map(|f| f.cable_m).sum();
        tn += mine.len() as i64;
        tkw += kw;
        tm += m;
        s.push(
            vec![
                Cell::text(section),
                Cell::text(mine[0].section_title.clone()),
                Cell::Int(mine.len() as i64),
                Cell::Int(count(Starter::DirectOnLine)),
                Cell::Int(count(Starter::StarDelta)),
                Cell::Int(count(Starter::Drive)),
                Cell::Int(count(Starter::Reversing)),
                Cell::Int(count(Starter::SoftStarter)),
                Cell::Number((kw * 10.0).round() / 10.0),
                Cell::Number((m * 10.0).round() / 10.0),
            ],
            vec![],
        );
    }
    s.push(
        vec![
            Cell::text("Total"),
            Cell::Empty,
            Cell::Int(tn),
            Cell::Empty,
            Cell::Empty,
            Cell::Empty,
            Cell::Empty,
            Cell::Empty,
            Cell::Number((tkw * 10.0).round() / 10.0),
            Cell::Number((tm * 10.0).round() / 10.0),
        ],
        vec![],
    );
    ReportOutput {
        report: "lineup-sections".into(),
        title: "Section schedule".into(),
        revision: 0,
        sections: vec![s],
    }
}

/// The nameplate sheet: the text of each unit's label, motor protection tag first.
pub fn nameplates(feeders: &[Feeder]) -> ReportOutput {
    let mut s = Section::new(
        "nameplates",
        "Nameplates",
        vec![
            Column::new("tag", "Tag", 22.0),
            Column::new("line1", "Line 1", 30.0),
            Column::new("line2", "Line 2", 30.0),
            Column::new("section", "Section", 10.0),
        ],
    );
    for f in feeders {
        let kw = f
            .motor_kw
            .map_or(String::new(), |k| format!(", {} kW", number_text(k)));
        s.push(
            vec![
                Cell::text(f.breaker_tag.clone()),
                Cell::text(f.name.clone()),
                Cell::text(format!("{}{kw}", f.starter.text())),
                Cell::text(f.section.clone()),
            ],
            vec![],
        );
    }
    ReportOutput {
        report: "lineup-nameplates".into(),
        title: "Nameplates".into(),
        revision: 0,
        sections: vec![s],
    }
}

/// Module size of a withdrawable feeder unit by motor power, from the kit's planning steps
/// (quarter to triple module); an estimate that a maker's catalogue replaces.
pub fn module_for_kw(kw: f64) -> &'static str {
    match kw {
        k if k <= 7.5 => "Quarter module",
        k if k <= 22.0 => "Half module",
        k if k <= 55.0 => "Full module",
        k if k <= 110.0 => "Double module",
        _ => "Triple module",
    }
}

/// The unit data sheets: for every feeder the facts of its unit, one row per fact with where it
/// comes from (`part`: the value of the article in the project, `estimate`: our planning step,
/// `project`: the drawing). A blank value means the part gives none; nothing is guessed.
pub fn unit_data_sheets(feeders: &[Feeder]) -> ReportOutput {
    let mut s = Section::new(
        "units",
        "Unit data sheets",
        vec![
            Column::new("unit", "Unit", 12.0),
            Column::new("name", "Load", 22.0),
            Column::new("item", "Item", 26.0),
            Column::new("value", "Value", 34.0),
            Column::new("unit_of", "Unit of value", 10.0),
            Column::new("basis", "Basis", 10.0),
        ],
    );
    for f in feeders {
        let mut rows: Vec<(&str, Cell, &str, &str)> = vec![
            ("Section", Cell::text(f.section.clone()), "", "project"),
            ("Starter", Cell::text(f.starter.text()), "", "project"),
            (
                "Motor power",
                kw_cell(f.motor_kw),
                "kW",
                if f.motor_kw.is_some() { "part" } else { "" },
            ),
            (
                "Motor current",
                kw_cell(f.motor_current_a),
                "A",
                if f.motor_current_a.is_some() {
                    "part"
                } else {
                    ""
                },
            ),
            (
                "Motor article",
                Cell::text(f.motor_article.clone()),
                "",
                "part",
            ),
            (
                "Motor protection",
                Cell::text(f.breaker_article.clone()),
                "",
                "part",
            ),
            ("Setting range", Cell::text(f.setting.clone()), "", "part"),
            (
                "Contactor",
                Cell::text(f.contactor_article.clone()),
                "",
                "part",
            ),
        ];
        if !f.drive_article.is_empty() {
            rows.push((
                "Drive or soft starter",
                Cell::text(f.drive_article.clone()),
                "",
                "part",
            ));
        }
        rows.push((
            "Motor cable",
            Cell::text(f.cable_article.clone()),
            "",
            "part",
        ));
        rows.push(("Cable length", kw_cell(f.cable_m), "m", "project"));
        rows.push((
            "Power loss of the parts that state one",
            kw_cell(f.loss_w),
            "W",
            match (f.loss_w.is_some(), f.loss_missing_parts) {
                (false, _) => "",
                (true, 0) => "part",
                (true, _) => "part, incomplete",
            },
        ));
        if let Some(kw) = f.motor_kw {
            rows.push((
                "Module size if the unit is withdrawable",
                Cell::text(module_for_kw(kw)),
                "",
                "estimate",
            ));
        }
        for (item, value, unit_of, basis) in rows {
            if value.is_empty() {
                continue;
            }
            s.push(
                vec![
                    Cell::text(f.breaker_tag.clone()),
                    Cell::text(f.name.clone()),
                    Cell::text(item),
                    value,
                    Cell::text(unit_of),
                    Cell::text(basis),
                ],
                vec![],
            );
        }
    }
    ReportOutput {
        report: "lineup-units".into(),
        title: "Unit data sheets".into(),
        revision: 0,
        sections: vec![s],
    }
}

/// The routine test record sheet: every section of the lineup is a unit, and each routine item of
/// IEC 61439-1 clause 11 is a row with what is checked, and the result, value, tester and date
/// already recorded in the project's assembly records (`assembly.routine.*`). Items not recorded
/// yet are blank, to be filled in by hand or in the assembly records window.
pub fn test_records(project: &Project, feeders: &[Feeder]) -> ReportOutput {
    use novo_checks::assembly::{routine::ITEMS, store::read_routine};
    let mut s = Section::new(
        "records",
        "Routine test records",
        vec![
            Column::new("unit", "Unit", 10.0),
            Column::new("clause", "Clause", 8.0),
            Column::new("item", "Item", 40.0),
            Column::new("checks", "What is checked", 48.0),
            Column::new("value", "Value", 12.0),
            Column::new("result", "Result", 10.0),
            Column::new("by", "By", 14.0),
            Column::new("date", "Date", 12.0),
        ],
    );
    let mut units: Vec<&str> = Vec::new();
    for f in feeders {
        if !units.contains(&f.section.as_str()) {
            units.push(&f.section);
        }
    }
    for unit in units {
        for item in ITEMS {
            let rec = read_routine(project, unit, item.id);
            s.push(
                vec![
                    Cell::text(unit),
                    Cell::text(item.clause),
                    Cell::text(item.title),
                    Cell::text(item.checks),
                    Cell::text(rec.as_ref().map_or("", |r| r.value.as_str())),
                    Cell::text(rec.as_ref().map_or("", |r| r.result.label())),
                    Cell::text(rec.as_ref().map_or("", |r| r.by.as_str())),
                    Cell::text(rec.as_ref().map_or("", |r| r.date.as_str())),
                ],
                vec![],
            );
        }
    }
    ReportOutput {
        report: "lineup-records".into(),
        title: "Routine test records".into(),
        revision: 0,
        sections: vec![s],
    }
}

/// All lineup documents of the project; empty when it has no feeder.
pub fn lineup_documents(project: &Project) -> Vec<ReportOutput> {
    let f = feeders(project);
    if f.is_empty() {
        return Vec::new();
    }
    vec![
        feeder_schedule(&f),
        section_schedule(&f),
        nameplates(&f),
        unit_data_sheets(&f),
        test_records(project, &f),
    ]
}

/// The cells of a feeder schedule file as text, row by row: an `.xlsx` workbook (the sheet
/// "Feeder schedule", else the first sheet) or a CSV text (`;` or `,` separated, with or without a
/// byte order mark). The first row is the header. This is the way back from Excel: the feeder
/// schedule written by [`feeder_schedule`] reads back, and so does a hand-made table with the same
/// headers.
pub fn read_table(bytes: &[u8]) -> Result<Vec<Vec<String>>, String> {
    use calamine::{Data, Reader, Xlsx, open_workbook_from_rs};
    if bytes.starts_with(b"PK") {
        let mut book: Xlsx<_> = open_workbook_from_rs(std::io::Cursor::new(bytes.to_vec()))
            .map_err(|e: calamine::XlsxError| format!("the workbook could not be read: {e}"))?;
        let names = book.sheet_names();
        let name = names
            .iter()
            .find(|n| n.as_str() == "Feeder schedule")
            .or_else(|| names.first())
            .cloned()
            .ok_or("the workbook has no sheet")?;
        let range = book
            .worksheet_range(&name)
            .map_err(|e| format!("the sheet {name} could not be read: {e}"))?;
        return Ok(range
            .rows()
            .map(|row| {
                row.iter()
                    .map(|c| match c {
                        Data::Empty => String::new(),
                        Data::Float(f) => number_text(*f),
                        Data::Int(i) => i.to_string(),
                        other => other.to_string(),
                    })
                    .collect()
            })
            .collect());
    }
    let text = String::from_utf8_lossy(bytes);
    let text = text.trim_start_matches('\u{feff}');
    let delimiter = if text.lines().next().is_some_and(|l| l.contains(';')) {
        ';'
    } else {
        ','
    };
    Ok(text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            l.split(delimiter)
                .map(|c| c.trim().trim_matches('"').to_owned())
                .collect()
        })
        .collect())
}
