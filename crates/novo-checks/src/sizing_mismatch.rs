//! A sized value that the drawing does not carry.
//!
//! A project made from a sizing (the crane configurator) keeps what the sizing asked for in the
//! project property `crane.config.motors`, one `tag:kW` pair per motor, separated by `;`. This
//! check compares each listed motor with the `power_kw` the drawing gives that device and names
//! every difference, so a drawing edited away from the sizing, or drawn without it, is not read
//! as sized. A project without the property is not judged.

use crate::{Context, Problem, ProblemKind};

/// The project property that holds the sized motor powers.
pub const MOTORS_KEY: &str = "crane.config.motors";

/// The project property that holds the rated parts: `tag|property|value;...`, `none` for a part
/// no row covers.
pub const PARTS_KEY: &str = "crane.config.parts";

/// The text of the property for the given `(tag, kW)` pairs.
pub fn motors_text(pairs: &[(String, f64)]) -> String {
    pairs
        .iter()
        .map(|(tag, kw)| format!("{tag}:{kw}"))
        .collect::<Vec<_>>()
        .join(";")
}

pub(crate) fn run(cx: &Context<'_>, out: &mut Vec<Problem>) {
    motors(cx, out);
    parts(cx, out);
}

fn parts(cx: &Context<'_>, out: &mut Vec<Problem>) {
    let project = cx.project;
    let Some(novo_core::Value::Text(text)) = project.info().properties.get(PARTS_KEY) else {
        return;
    };
    for row in text.split(';').filter(|r| !r.trim().is_empty()) {
        let mut it = row.split('|');
        let (Some(tag), Some(prop), Some(value)) = (it.next(), it.next(), it.next()) else {
            continue;
        };
        let Ok(parsed) = novo_core::DeviceTag::parse(tag.trim()) else {
            continue;
        };
        let device = project.devices_by_tag(&parsed).first().copied();
        let at: Vec<novo_core::AnyId> = device.map(|d| vec![d.into()]).unwrap_or_default();
        let name = match prop {
            "setting_max_a" => "breaker setting",
            "ac3_current_a" => "contactor rating",
            "rated_current_a" => "motor current",
            "wire_mm2" => "wire section",
            other => other,
        };
        let Ok(sized) = value.trim().parse::<f64>() else {
            out.push(Problem::new(
                ProblemKind::SizingMismatch,
                at,
                format!("{tag}: no standard part covers the {name} of this motor, choose one"),
            ));
            continue;
        };
        if prop == "wire_mm2" {
            continue;
        }
        let Some(device) = device else {
            continue;
        };
        let drawn = match project.device(device).and_then(|d| d.properties.get(prop)) {
            Some(novo_core::Value::Float(f)) => Some(*f),
            Some(novo_core::Value::Int(i)) => Some(*i as f64),
            _ => None,
        };
        let text = match drawn {
            Some(d) if d + 1e-9 >= sized => continue,
            Some(d) => format!("{tag}: {name} {d} is below the {sized} the motor needs"),
            None => format!("{tag}: no {name} in the drawing, the motor needs {sized}"),
        };
        out.push(Problem::new(ProblemKind::SizingMismatch, at, text));
    }
}

fn motors(cx: &Context<'_>, out: &mut Vec<Problem>) {
    let project = cx.project;
    let Some(novo_core::Value::Text(text)) = project.info().properties.get(MOTORS_KEY) else {
        return;
    };
    for pair in text.split(';').filter(|p| !p.trim().is_empty()) {
        let Some((tag, kw)) = pair.rsplit_once(':') else {
            continue;
        };
        let Ok(sized) = kw.trim().parse::<f64>() else {
            continue;
        };
        let Ok(parsed) = novo_core::DeviceTag::parse(tag.trim()) else {
            continue;
        };
        let Some(device) = project.devices_by_tag(&parsed).first().copied() else {
            out.push(Problem::new(
                ProblemKind::SizingMismatch,
                Vec::new(),
                format!("{tag} was sized at {sized} kW but the drawing has no such motor"),
            ));
            continue;
        };
        let drawn = project.device(device).and_then(|d| {
            novo_util::power::stated_kw(|k| match d.properties.get(k) {
                Some(novo_core::Value::Float(f)) => Some(*f),
                Some(novo_core::Value::Int(i)) => Some(*i as f64),
                _ => None,
            })
        });
        let text = match drawn {
            Some(d) if (d - sized).abs() <= 1e-9 => continue,
            Some(d) => format!("{tag} is drawn with {d} kW but the sizing gives {sized} kW"),
            None => format!("{tag} has no power in the drawing but the sizing gives {sized} kW"),
        };
        out.push(Problem::new(
            ProblemKind::SizingMismatch,
            vec![device.into()],
            text,
        ));
    }
}
