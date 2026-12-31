//! The calculation report: every circuit of the Calculations sheet with its
//! inputs, the fault currents, and each question as formula, numbers and
//! verdict. Plain Markdown, so it pastes into a document or a mail.

use std::fmt::Write;

use crate::calc::Insulation;
use crate::calc::circuit::{CircuitDesign, CircuitReport, Status};
use crate::calc::drop::Supply;
use crate::calc::network::FaultLevels;
use crate::calc::num;
use crate::calc_view::{CalcSheet, CircuitEntry, clause};

/// The formula behind each report row, by row title, as the engine
/// computes it.
pub fn formula(title: &str) -> &'static str {
    match title {
        "Overload" => {
            "Ib <= In <= Iz and I2 <= 1.45 Iz, with Iz = table rating x ambient factor x grouping factor x parallel cables"
        }
        "Voltage drop" => {
            "u = k I (R cos φ + X sin φ), k = 2 for two wires and √3 for three phases; R = ρ L / S, X = λ L; u% = 100 u / U"
        }
        "Breaking capacity" => "Icu >= largest prospective current at the device",
        "Short-circuit (maximum)" => "I²t let through <= k² S²",
        "Short-circuit (minimum)" => "clearing time at Ik min <= k² S² / Ik min²",
        "Disconnection" => "clearing time at the earth fault current Ik1 min <= time required",
        "Protective conductor" => "S PE >= √(I²t) / k",
        "Cable current" => {
            "Ib <= Iz, and Ib <= In <= Iz with In the drive's output current; where In is not stated or above Iz, the motor protection set in the drive must be at most Iz"
        }
        _ => "",
    }
}

/// The whole report.
pub fn calculation_report(sheet: &CalcSheet) -> String {
    let mut out = String::from("# Calculation report\n\n");
    if sheet.planning_values {
        out.push_str(
            "**Planning values.** Ampacity tables and defaults are not checked against the standard. Read the clauses in your licensed copy before relying on a number.\n\n",
        );
    }
    let _ = writeln!(out, "- Tables: {}", sheet.tables);
    let _ = writeln!(
        out,
        "- Supply: {}",
        sheet.supply.as_deref().unwrap_or("not stated")
    );
    let _ = writeln!(
        out,
        "- Voltage drop limit: {} %",
        num(sheet.drop_limit_percent)
    );
    for m in &sheet.missing {
        let _ = writeln!(out, "- Missing: {m}");
    }
    for c in &sheet.circuits {
        circuit(&mut out, c);
    }
    out
}

fn circuit(out: &mut String, c: &CircuitEntry) {
    let wire = if c.wire_label.is_empty() {
        String::new()
    } else {
        format!(", {}", c.wire_label)
    };
    let _ = writeln!(out, "\n## Circuit {}{wire}\n", c.tag);
    match (&c.design, &c.report) {
        (Some(design), Some(report)) => {
            // A drive output without a stated rating is judged on its load; say so.
            let rating_stated = !c
                .missing
                .iter()
                .any(|m| m.starts_with("output current of the drive"));
            inputs(out, design, report, rating_stated);
            faults(out, report);
            results(out, report);
        }
        _ => out.push_str("Not judged.\n"),
    }
    smallest(out, c);
    for m in &c.missing {
        let _ = writeln!(out, "- Missing: {m}");
    }
    if !c.unchecked.is_empty() {
        let _ = writeln!(
            out,
            "\n**This circuit is not passing: these conductors were not checked.**\n"
        );
        for line in &c.unchecked {
            let _ = writeln!(out, "- Not checked: {line}");
        }
    }
}

fn inputs(out: &mut String, d: &CircuitDesign, report: &CircuitReport, rating_stated: bool) {
    let cable = &d.cable;
    let mut line = |name: &str, value: String| {
        let _ = writeln!(out, "| {name} | {value} |");
    };
    line("Input", "Value".to_owned());
    line("---", "---".to_owned());
    line("Load current Ib", format!("{} A", num(d.load_current_a)));
    line("Power factor cos φ", num(d.power_factor));
    let supply = match d.supply {
        Supply::ThreePhase => "three-phase",
        Supply::TwoWire => "two wires",
    };
    line("Voltage U", format!("{} V, {supply}", num(d.voltage)));
    let rating = if rating_stated {
        format!("{} A", num(d.device.rated_a))
    } else {
        "not stated".to_owned()
    };
    line("Device rating In", rating);
    if let Some(a) = d.overload_setting_a {
        line("Overload relay setting", format!("{} A", num(a)));
    }
    if let Some(i) = d.device.icu_ka {
        line("Breaking capacity Icu", format!("{} kA", num(i)));
    }
    if let Some(e) = d.device.let_through_i2t {
        line(
            "Let-through I²t",
            format!(
                "{} A²s ({})",
                num(e.round()),
                d.device.let_through_source.phrase()
            ),
        );
    }
    line("Cross-section S", format!("{} mm²", num(cable.section_mm2)));
    if let Some(pe) = cable.pe_mm2 {
        line("Protective conductor S PE", format!("{} mm²", num(pe)));
    }
    let insulation = match cable.insulation {
        Insulation::Pvc => "PVC, 70 °C",
        Insulation::Xlpe => "XLPE or EPR, 90 °C",
    };
    line("Insulation", insulation.to_owned());
    line("Installation method", cable.method.label().to_owned());
    line(
        "Ambient temperature",
        format!("{} °C", num(cable.ambient_c)),
    );
    line("Grouped circuits", cable.grouped_circuits.to_string());
    line("Length L", format!("{} m", num(cable.length_m)));
    if cable.parallel > 1 {
        line("Cables in parallel", cable.parallel.to_string());
    }
    if let Some((base, ambient, grouping)) = report.iz_factors {
        line("Table rating of one cable", format!("{} A", num(base)));
        line("Ambient factor", num(ambient));
        line("Grouping factor", num(grouping));
    }
    if let Some(iz) = report.iz_a {
        line("Cable rating Iz", format!("{} A", num(iz)));
    }
}

/// The smallest listed section that passes a failing circuit, and the check that decides it.
fn smallest(out: &mut String, c: &CircuitEntry) {
    match c.smallest_section_mm2 {
        Some(Some(s)) => {
            let _ = writeln!(out, "\nSmallest passing section: {} mm²", num(s));
            if let Some((below, failed)) = &c.decided_by {
                let _ = writeln!(
                    out,
                    "Decided by {}: {} mm² would still fail it",
                    failed.join(" and ").to_lowercase(),
                    num(*below)
                );
            }
        }
        Some(None) => out
            .push_str("\nNo listed section passes: change the device, the length or the method\n"),
        None => {}
    }
}

fn faults(out: &mut String, report: &CircuitReport) {
    // A drive output has neither level: no heading over nothing.
    if report.at_device.is_none() && report.at_load.is_none() {
        return;
    }
    out.push_str("\nShort-circuit currents (IEC 60909 method):\n\n");
    fault_line(out, "At the device", &report.at_device);
    fault_line(out, "At the cable end", &report.at_load);
}

fn fault_line(out: &mut String, name: &str, f: &Option<FaultLevels>) {
    let Some(f) = f else { return };
    let opt = |a: Option<f64>| a.map_or("unknown".to_owned(), |a| num(a.round()));
    let _ = writeln!(
        out,
        "- {name}: Ik3 max {} A, ip {} A, Ik1 max {} A, Ik2 min {} A, Ik1 min {} A, motor share {} %",
        num(f.ik3_max_a.round()),
        num(f.ip_a.round()),
        opt(f.ik1_max_a),
        num(f.ik2_min_a.round()),
        opt(f.ik1_min_a),
        num((f.motor_share * 100.0).round()),
    );
}

fn results(out: &mut String, report: &CircuitReport) {
    for row in &report.rows {
        let verdict = match row.status {
            Status::Pass => "pass",
            Status::Fail => "FAIL",
            Status::Warning => "warning",
            Status::Unknown => "unknown",
        };
        let _ = writeln!(out, "\n### {}: {verdict}\n", row.title);
        let f = formula(row.title);
        if !f.is_empty() {
            let _ = writeln!(out, "- Rule: {f} ({})", clause(row.title));
        }
        let _ = writeln!(out, "- Result: {}", row.text);
    }
    if !report.assumptions.is_empty() {
        out.push_str("\nAssumed:\n\n");
        for a in &report.assumptions {
            let _ = writeln!(out, "- {a}");
        }
    }
}
