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

/// The text of the property for the given `(tag, kW)` pairs.
pub fn motors_text(pairs: &[(String, f64)]) -> String {
    pairs
        .iter()
        .map(|(tag, kw)| format!("{tag}:{kw}"))
        .collect::<Vec<_>>()
        .join(";")
}

pub(crate) fn run(cx: &Context<'_>, out: &mut Vec<Problem>) {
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
        let drawn = match project
            .device(device)
            .and_then(|d| d.properties.get("power_kw"))
        {
            Some(novo_core::Value::Float(f)) => Some(*f),
            Some(novo_core::Value::Int(i)) => Some(*i as f64),
            _ => None,
        };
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
