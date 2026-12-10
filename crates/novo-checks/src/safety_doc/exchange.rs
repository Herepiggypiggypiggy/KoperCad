//! KoperCAD's safety exchange format (CSV, version 1): the safety functions
//! of a project, one row per part, readable in Excel, comparable with a
//! SISTEMA project by hand and importable again.
//!
//! **Not SISTEMA's own format.** SISTEMA's project and library files are
//! not publicly specified, so KoperCAD neither reads nor writes them. This
//! is an own, documented layout (below) that carries every number SISTEMA
//! asks for (category, DC, CCF, B10d or MTTFd, duty), so a function can be
//! typed over in a few minutes, and so a library of part data kept in a
//! spreadsheet can be imported ([`apply_parts_data`]).
//!
//! ```text
//! #kopercad-safety-exchange,1
//! function,route,kind,stop_category,stop_delay_s,reset,latching,restart_on_reset,
//! severity,frequency,avoidance,required_sil,days,hours,cycle_s,
//! role,block,category,dc_percent,ccf,channel,part,device,basis,value,response_ms
//! ```
//!
//! `role` is sensor, logic or actuator; `basis` is b10d or mttfd; `value`
//! may be empty (taken from the device); `response_ms` is the part's own response
//! time in ms, empty when it is taken from the device (a file without the
//! column, from an earlier KoperCAD, reads the same); `channel` is 1 or 2. Both `,` and
//! `;` separate fields on import; export uses `,`.

use crate::safety::{Basis, Block, PartRef, Role, SafetyFunction};

/// First line of every file.
pub const MAGIC: &str = "#kopercad-safety-exchange";
/// Version written.
pub const VERSION: u32 = 1;

/// The header row.
pub const COLUMNS: [&str; 26] = [
    "function",
    "route",
    "kind",
    "stop_category",
    "stop_delay_s",
    "reset",
    "latching",
    "restart_on_reset",
    "severity",
    "frequency",
    "avoidance",
    "required_sil",
    "days",
    "hours",
    "cycle_s",
    "role",
    "block",
    "category",
    "dc_percent",
    "ccf",
    "channel",
    "part",
    "device",
    "basis",
    "value",
    "response_ms",
];

fn q(s: &str) -> String {
    if s.contains([',', ';', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_owned()
    }
}

fn num(v: f64) -> String {
    format!("{v}")
}

/// The functions as exchange CSV.
pub fn export(list: &[SafetyFunction]) -> String {
    let mut out = format!("{MAGIC},{VERSION}\n{}\n", COLUMNS.join(","));
    for f in list {
        let head = [
            q(&f.name),
            f.route.clone(),
            f.kind.clone(),
            f.stop_category.map(|c| c.to_string()).unwrap_or_default(),
            f.stop_delay_s.map(num).unwrap_or_default(),
            f.reset.clone(),
            f.latching.to_string(),
            f.restart_on_reset.to_string(),
            f.severity.clone(),
            f.frequency.clone(),
            f.avoidance.clone(),
            f.required_sil.map(|n| n.to_string()).unwrap_or_default(),
            num(f.days),
            num(f.hours),
            num(f.cycle_s),
        ];
        for b in &f.blocks {
            let channels = [(1, &b.channel1), (2, &b.channel2)];
            let mut any = false;
            for (n, parts) in channels {
                for p in parts {
                    any = true;
                    push_row(&mut out, &head, b, n, Some(p));
                }
            }
            if !any {
                push_row(&mut out, &head, b, 1, None);
            }
        }
    }
    out
}

fn push_row(out: &mut String, head: &[String], b: &Block, channel: u8, p: Option<&PartRef>) {
    let mut row: Vec<String> = head.to_vec();
    row.extend([
        match b.role {
            Role::Sensor => "sensor",
            Role::Logic => "logic",
            Role::Actuator => "actuator",
        }
        .to_owned(),
        q(&b.name),
        b.category.clone(),
        num(b.dc_percent),
        b.ccf.to_string(),
        channel.to_string(),
        p.map(|p| q(&p.name)).unwrap_or_default(),
        p.and_then(|p| p.device.as_deref())
            .map(q)
            .unwrap_or_default(),
        p.map(|p| match p.basis {
            Basis::B10d => "b10d",
            Basis::Mttfd => "mttfd",
        })
        .unwrap_or("b10d")
        .to_owned(),
        p.and_then(|p| p.value).map(num).unwrap_or_default(),
        p.and_then(|p| p.response_ms).map(num).unwrap_or_default(),
    ]);
    out.push_str(&row.join(","));
    out.push('\n');
}

/// Splits CSV text into rows of fields, `,` or `;` separated, `"` quoted.
pub fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let first = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let first = first.trim_start_matches('\u{feff}');
    let sep = if first.matches(';').count() > first.matches(',').count() {
        ';'
    } else {
        ','
    };
    let mut rows = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.trim_start_matches('\u{feff}').chars().peekable();
    while let Some(c) = chars.next() {
        match (c, quoted) {
            ('"', true) if chars.peek() == Some(&'"') => {
                field.push('"');
                chars.next();
            }
            ('"', _) => quoted = !quoted,
            (c, false) if c == sep => row.push(std::mem::take(&mut field)),
            ('\r', false) => {}
            ('\n', false) => {
                row.push(std::mem::take(&mut field));
                if row.iter().any(|f| !f.trim().is_empty()) {
                    rows.push(std::mem::take(&mut row));
                } else {
                    row.clear();
                }
            }
            (c, _) => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        if row.iter().any(|f| !f.trim().is_empty()) {
            rows.push(row);
        }
    }
    rows
}

/// Result of an import.
#[derive(Debug, Default, PartialEq)]
pub struct Imported {
    pub functions: Vec<SafetyFunction>,
    /// Rows that could not be used, with the line number and why.
    pub problems: Vec<String>,
}

fn flag(s: &str, default: bool) -> bool {
    match s.trim().to_lowercase().as_str() {
        "true" | "1" | "yes" | "ja" => true,
        "false" | "0" | "no" | "nee" => false,
        _ => default,
    }
}

fn parse_f(s: &str) -> Option<f64> {
    let t = s.trim().replace(',', ".");
    (!t.is_empty()).then(|| t.parse().ok()).flatten()
}

/// Reads exchange CSV. Unusable rows are listed in `problems`, the rest is
/// kept; labels the method does not know are taken as written and then
/// reported by the usual checks (nothing is rated with them).
pub fn import(text: &str) -> Result<Imported, String> {
    let rows = parse_csv(text);
    let mut it = rows.iter().enumerate();
    let (_, first) = it.next().ok_or("the file is empty")?;
    let magic = first.first().map(|s| s.trim()).unwrap_or("");
    if magic != MAGIC {
        return Err(format!(
            "not a KoperCAD safety exchange file (it should start with {MAGIC})"
        ));
    }
    let version: u32 = first
        .get(1)
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(0);
    if version == 0 || version > VERSION {
        return Err(format!(
            "this file is version {}, this KoperCAD reads up to version {VERSION}",
            first.get(1).map(|s| s.trim()).unwrap_or("?")
        ));
    }
    let (_, header) = it.next().ok_or("the header row is missing")?;
    let idx = |name: &str| header.iter().position(|h| h.trim() == name);
    for c in ["function", "role", "block"] {
        if idx(c).is_none() {
            return Err(format!("the column \"{c}\" is missing"));
        }
    }
    let mut out = Imported::default();
    for (n, row) in it {
        let get = |name: &str| -> String {
            idx(name)
                .and_then(|i| row.get(i))
                .map(|s| s.trim().to_owned())
                .unwrap_or_default()
        };
        let line = n + 1;
        let name = get("function");
        if name.is_empty() {
            out.problems.push(format!("line {line}: no function name"));
            continue;
        }
        let role = match get("role").to_lowercase().as_str() {
            "sensor" => Role::Sensor,
            "logic" => Role::Logic,
            "actuator" => Role::Actuator,
            other => {
                out.problems.push(format!(
                    "line {line}: role \"{other}\" is not sensor, logic or actuator"
                ));
                continue;
            }
        };
        let fi = match out.functions.iter().position(|f| f.name == name) {
            Some(i) => i,
            None => {
                let mut f = SafetyFunction::new(name.clone());
                f.blocks.clear();
                let d =
                    |s: String, default: &str| if s.is_empty() { default.to_owned() } else { s };
                f.route = d(get("route"), "pl");
                f.kind = d(get("kind"), "other");
                f.stop_category = get("stop_category").parse().ok();
                f.stop_delay_s = parse_f(&get("stop_delay_s"));
                f.reset = d(get("reset"), "manual");
                f.latching = flag(&get("latching"), true);
                f.restart_on_reset = flag(&get("restart_on_reset"), false);
                f.severity = d(get("severity"), "S2");
                f.frequency = d(get("frequency"), "F1");
                f.avoidance = d(get("avoidance"), "P1");
                f.required_sil = get("required_sil").parse().ok();
                f.days = parse_f(&get("days")).unwrap_or(220.0);
                f.hours = parse_f(&get("hours")).unwrap_or(16.0);
                f.cycle_s = parse_f(&get("cycle_s")).unwrap_or(600.0);
                out.functions.push(f);
                out.functions.len() - 1
            }
        };
        let f = &mut out.functions[fi];
        let block_name = get("block");
        let bi = match f
            .blocks
            .iter()
            .position(|b| b.name == block_name && b.role == role)
        {
            Some(i) => i,
            None => {
                let mut b = Block::new(role, block_name);
                b.channel1.clear();
                if !get("category").is_empty() {
                    b.category = get("category");
                }
                b.dc_percent = parse_f(&get("dc_percent")).unwrap_or(b.dc_percent);
                b.ccf = get("ccf").parse().unwrap_or(b.ccf);
                f.blocks.push(b);
                f.blocks.len() - 1
            }
        };
        let part = get("part");
        if part.is_empty() {
            continue;
        }
        let basis = match get("basis").to_lowercase().as_str() {
            "mttfd" => Basis::Mttfd,
            _ => Basis::B10d,
        };
        let device = get("device");
        let p = PartRef {
            name: part,
            device: (!device.is_empty()).then_some(device),
            basis,
            value: parse_f(&get("value")),
            response_ms: parse_f(&get("response_ms")),
        };
        let b = &mut f.blocks[bi];
        if get("channel") == "2" {
            b.channel2.push(p);
        } else {
            b.channel1.push(p);
        }
    }
    if out.functions.is_empty() {
        out.problems
            .push("the file holds no safety function".into());
    }
    Ok(out)
}

/// What a parts-data import did.
#[derive(Debug, Default, PartialEq)]
pub struct PartsApplied {
    pub updated: usize,
    /// Rows that matched no part.
    pub unmatched: Vec<String>,
}

/// Sets the reliability value of parts from a parts data CSV with the
/// columns `name`, `device`, `b10d_cycles`, `mttfd_years` (any may be
/// empty; a row with both takes B10d) and optionally `response_ms`, the
/// part's own response time. A row matches a part by its device tag, else
/// by its name.
pub fn apply_parts_data(list: &mut [SafetyFunction], text: &str) -> Result<PartsApplied, String> {
    let rows = parse_csv(text);
    let header = rows.first().ok_or("the file is empty")?;
    let idx = |name: &str| header.iter().position(|h| h.trim() == name);
    if idx("name").is_none() && idx("device").is_none() {
        return Err("the file needs a \"name\" or a \"device\" column".into());
    }
    if idx("b10d_cycles").is_none() && idx("mttfd_years").is_none() && idx("response_ms").is_none()
    {
        return Err(
            "the file needs a \"b10d_cycles\", \"mttfd_years\" or \"response_ms\" column".into(),
        );
    }
    let mut done = PartsApplied::default();
    for row in &rows[1..] {
        let get = |name: &str| {
            idx(name)
                .and_then(|i| row.get(i))
                .map(|s| s.trim().to_owned())
                .unwrap_or_default()
        };
        let (name, device) = (get("name"), get("device"));
        let value = parse_f(&get("b10d_cycles"))
            .map(|v| (Basis::B10d, v))
            .or_else(|| parse_f(&get("mttfd_years")).map(|v| (Basis::Mttfd, v)))
            .filter(|(_, v)| *v > 0.0);
        let response = parse_f(&get("response_ms")).filter(|v| *v >= 0.0);
        if value.is_none() && response.is_none() {
            done.unmatched.push(format!(
                "{}: no usable value",
                if device.is_empty() { &name } else { &device }
            ));
            continue;
        }
        let mut hit = 0;
        for f in list.iter_mut() {
            for b in &mut f.blocks {
                for p in b.channel1.iter_mut().chain(b.channel2.iter_mut()) {
                    let by_device =
                        !device.is_empty() && p.device.as_deref() == Some(device.as_str());
                    let by_name = device.is_empty() && !name.is_empty() && p.name == name;
                    if by_device || by_name {
                        if let Some((basis, v)) = value {
                            p.basis = basis;
                            p.value = Some(v);
                        }
                        if response.is_some() {
                            p.response_ms = response;
                        }
                        hit += 1;
                    }
                }
            }
        }
        if hit == 0 {
            done.unmatched
                .push(if device.is_empty() { name } else { device });
        } else {
            done.updated += hit;
        }
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<SafetyFunction> {
        let mut f = SafetyFunction::new("Door, left");
        f.kind = "protective".into();
        f.stop_category = Some(1);
        f.stop_delay_s = Some(2.5);
        f.blocks[0].channel1[0].device = Some("-S1".into());
        f.blocks[0].channel1[0].value = Some(2_000_000.0);
        f.blocks[0].channel1[0].response_ms = Some(12.5);
        f.blocks[0].channel2.push(PartRef::new("Switch 2 \"B\""));
        f.blocks[2].dc_percent = 60.0;
        vec![f]
    }

    #[test]
    fn export_then_import_keeps_the_functions() {
        let list = sample();
        let back = import(&export(&list)).unwrap();
        assert!(back.problems.is_empty(), "{:?}", back.problems);
        assert_eq!(back.functions, list);
    }

    #[test]
    fn semicolon_files_from_excel_are_read() {
        let text = export(&sample())
            .replace("\"Door, left\"", "Door")
            .replace(',', ";");
        let first = text.lines().next().unwrap().to_owned();
        assert!(first.starts_with("#kopercad-safety-exchange;"));
        // The magic line carries the first separator; the semicolon file
        // still imports.
        let back = import(&text).unwrap();
        assert_eq!(back.functions[0].name, "Door");
    }

    #[test]
    fn other_files_and_newer_versions_are_refused() {
        assert!(import("a,b\n1,2\n").is_err());
        assert!(import("#kopercad-safety-exchange,9\nfunction,role,block\n").is_err());
    }

    #[test]
    fn bad_rows_are_listed_and_the_rest_kept() {
        let text = format!(
            "{MAGIC},1\nfunction,role,block,category,part\nA,sensor,S,3,Switch\nA,widget,X,3,P\n,sensor,S,3,P\n"
        );
        let got = import(&text).unwrap();
        assert_eq!(got.functions.len(), 1);
        assert_eq!(got.problems.len(), 2);
    }

    #[test]
    fn parts_data_matches_by_device_then_name() {
        let mut list = sample();
        let text = "name,device,b10d_cycles,mttfd_years\n,-S1,5000000,\n\"Switch 2 \"\"B\"\"\",,,40\nNobody,-X9,100,\n";
        let got = apply_parts_data(&mut list, text).unwrap();
        assert_eq!(got.updated, 2);
        assert_eq!(got.unmatched, vec!["-X9".to_string()]);
        assert_eq!(list[0].blocks[0].channel1[0].value, Some(5_000_000.0));
        assert_eq!(list[0].blocks[0].channel2[0].basis, Basis::Mttfd);
    }

    #[test]
    fn response_times_travel_and_older_files_read_without_them() {
        let back = import(&export(&sample())).unwrap();
        assert_eq!(
            back.functions[0].blocks[0].channel1[0].response_ms,
            Some(12.5)
        );
        assert_eq!(back.functions[0].blocks[0].channel2[0].response_ms, None);
        let old = format!(
            "{MAGIC},1\nfunction,role,block,category,part,value\nA,sensor,S,3,Switch,100\n"
        );
        let got = import(&old).unwrap();
        assert_eq!(got.functions[0].blocks[0].channel1[0].response_ms, None);
    }

    #[test]
    fn parts_data_can_set_response_times_alone_or_with_values() {
        let mut list = sample();
        let text = "device,response_ms\n-S1,30\n-X9,5\n";
        let got = apply_parts_data(&mut list, text).unwrap();
        assert_eq!(got.updated, 1);
        assert_eq!(list[0].blocks[0].channel1[0].response_ms, Some(30.0));
        // The reliability value stays when only the time is given.
        assert_eq!(list[0].blocks[0].channel1[0].value, Some(2_000_000.0));
        let text = "device,b10d_cycles,response_ms\n-S1,5000000,8\n";
        apply_parts_data(&mut list, text).unwrap();
        assert_eq!(list[0].blocks[0].channel1[0].value, Some(5_000_000.0));
        assert_eq!(list[0].blocks[0].channel1[0].response_ms, Some(8.0));
    }
}
