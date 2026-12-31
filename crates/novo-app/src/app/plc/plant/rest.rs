//! What the drawing says about an input at rest (moved word for word out of `plant.rs`).

use novo_examples::plant::from_io::DrawnRest;

/// What the drawing says about an input at rest, from the contact or relay wired to its channel: a normally closed
/// contact rests TRUE, a normally open one FALSE, and the output of a safety relay is TRUE while it is healthy.
/// `None` when no contact is wired to the channel or its kind is not known.
pub(in crate::app) fn drawn_rest(
    project: &novo_core::Project,
    row: &novo_plc::IoRow,
) -> Option<DrawnRest> {
    for (_, id) in &row.connected {
        let novo_core::AnyId::Symbol(sid) = id else {
            continue;
        };
        let Some(sym) = project.symbol(*sid) else {
            continue;
        };
        let novo_core::SymbolRole::Device { device, .. } = &sym.role else {
            continue;
        };
        let Some(d) = project.device(*device) else {
            continue;
        };
        let relay = d.description.to_lowercase().contains("safety relay")
            || d.parts.iter().filter_map(|p| project.part(*p)).any(|p| {
                let t = format!("{} {} {}", p.order_number, p.type_number, p.description)
                    .to_lowercase();
                t.contains("safety relay") || t.contains("safety-relay")
            });
        let key = sym.symbol.0.as_str();
        if relay {
            return Some(DrawnRest {
                closed: true,
                latching: true,
                why: format!("safety relay {}", d.tag),
            });
        }
        match contact_rest(key) {
            Some(true) => {
                return Some(DrawnRest {
                    closed: true,
                    latching: false,
                    why: format!("normally closed contact {}", d.tag),
                });
            }
            Some(false) => {
                return Some(DrawnRest {
                    closed: false,
                    latching: false,
                    why: format!("normally open contact {}", d.tag),
                });
            }
            None => {}
        }
    }
    None
}

/// Whether a symbol key is a contact that rests closed (`Some(true)`), open (`Some(false)`), or neither or not known
/// (`None`: a changeover, or something that is not a contact). Looks at the words of the last part of the key:
/// `nc`, `pushbutton_nc`, `nc_delay_on` and `position_nc` are normally closed, `no`, `no_delay_off` ... normally open;
/// an emergency stop is a normally closed contact.
pub(in crate::app) fn contact_rest(key: &str) -> Option<bool> {
    let last = key.rsplit('/').next().unwrap_or(key);
    let words: Vec<&str> = last.split('_').collect();
    if words.contains(&"nc") || last == "emergency_stop" {
        Some(true)
    } else if words.contains(&"no") {
        Some(false)
    } else {
        None
    }
}
