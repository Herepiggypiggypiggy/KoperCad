//! The documents of a distribution board, read from the open project (Building kit): the circuit
//! schedule, the schedule per room, the group devices and the user card for the board door.
//!
//! Circuits are the breakers `-F<n>` (n below 100) with their load `+FLD-E<n>` and cable `-W<n>`, as
//! the board generator names them; the group residual current devices are `-F101` and up. Values
//! come from the drawing: a hand edit shows in the documents, a missing value is a blank cell.

use novo_core::{Device, Project, Value};

use crate::table::{Cell, Column, ReportOutput, Section};

/// One circuit as drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct Circuit {
    pub n: u32,
    /// Room or purpose: the breaker's description.
    pub name: String,
    pub kind: String,
    pub breaker: String,
    pub curve: String,
    pub in_a: Option<f64>,
    pub rcd: String,
    pub load_w: Option<f64>,
    pub cable_mm2: Option<f64>,
    pub length_m: Option<f64>,
}

/// One group residual current device.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub tag: String,
    pub rating: String,
    pub circuits: String,
}

fn last_level(tag: &novo_core::DeviceTag) -> &str {
    tag.product.first().map_or("", String::as_str)
}

fn level_number(level: &str, letter: char) -> Option<u32> {
    let rest = level.strip_prefix(letter)?;
    if rest.is_empty() || !rest.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    rest.parse().ok()
}

fn num(v: &Value) -> Option<f64> {
    match v {
        Value::Float(f) => Some(*f),
        Value::Int(i) => Some(*i as f64),
        _ => None,
    }
}

fn text(d: &Device, key: &str) -> String {
    match d.properties.get(key) {
        Some(Value::Text(t)) => t.clone(),
        _ => String::new(),
    }
}

/// The circuits of the board, in number order.
pub fn circuits(project: &Project) -> Vec<Circuit> {
    let mut out = Vec::new();
    for d in project.devices() {
        let Some(n) = level_number(last_level(&d.tag), 'F').filter(|n| *n < 100) else {
            continue;
        };
        let load = project.devices().find(|l| {
            l.tag.location.iter().any(|x| x == "FLD")
                && level_number(last_level(&l.tag), 'E') == Some(n)
        });
        let part = d.parts.first().and_then(|p| project.part(*p));
        let rated = part
            .and_then(|p| p.properties.get("rated_current_a"))
            .and_then(num);
        let kind = load
            .and_then(|l| {
                let (_, rest) = l.description.rsplit_once('(')?;
                Some(rest.trim_end_matches(')').to_owned())
            })
            .unwrap_or_default();
        let cable = project
            .cables()
            .find(|c| level_number(last_level(&c.tag), 'W') == Some(n));
        let rcd = match d.properties.get("rcd_ma").and_then(num) {
            Some(ma) => format!("{ma:.0} mA type {}", text(d, "rcd_type")),
            // A circuit behind a group device names that device and its rating (PW-B-245).
            None => {
                let group = text(d, "layout.group");
                project
                    .devices()
                    .find(|g| {
                        !group.is_empty()
                            && g.id != d.id
                            && g.tag.function == d.tag.function
                            && g.tag.location == d.tag.location
                            && text(g, "layout.group") == group
                            && g.properties.contains_key("rcd_ma")
                    })
                    .and_then(|g| {
                        let ma = g.properties.get("rcd_ma").and_then(num)?;
                        Some(format!(
                            "{ma:.0} mA type {}, group {}",
                            text(g, "rcd_type"),
                            last_level(&g.tag)
                        ))
                    })
                    .unwrap_or_default()
            }
        };
        out.push(Circuit {
            n,
            name: d.description.clone(),
            kind,
            breaker: part.map(|p| p.order_number.clone()).unwrap_or_default(),
            curve: text(d, "trip_curve"),
            in_a: rated,
            rcd,
            load_w: load.and_then(|l| l.properties.get("power_w")).and_then(num),
            cable_mm2: cable.and_then(|c| c.cores.iter().find_map(|k| k.cross_section_mm2)),
            length_m: d.properties.get("circuit_length_m").and_then(num),
        });
    }
    out.sort_by_key(|c| c.n);
    out
}

/// The group residual current devices, in number order.
pub fn groups(project: &Project) -> Vec<Group> {
    let mut out: Vec<(u32, Group)> = project
        .devices()
        .filter_map(|d| {
            let n = level_number(last_level(&d.tag), 'F').filter(|n| *n >= 100)?;
            let part = d.parts.first().and_then(|p| project.part(*p));
            let list = d
                .description
                .split_once(": ")
                .map_or(String::new(), |(_, names)| names.to_owned());
            Some((
                n,
                Group {
                    tag: d.tag.to_string(),
                    rating: part.map(|p| p.order_number.clone()).unwrap_or_default(),
                    circuits: list,
                },
            ))
        })
        .collect();
    out.sort_by_key(|(n, _)| *n);
    out.into_iter().map(|(_, g)| g).collect()
}

fn sheet(report: &str, title: &str, section: Section) -> ReportOutput {
    ReportOutput {
        report: report.into(),
        title: title.into(),
        revision: 0,
        sections: vec![section],
    }
}

fn number(v: Option<f64>) -> Cell {
    v.map_or(Cell::Empty, Cell::Number)
}

fn columns() -> Vec<Column> {
    vec![
        Column::new("way", "Way", 7.0),
        Column::new("name", "Room or purpose", 30.0),
        Column::new("kind", "Kind", 14.0),
        Column::new("breaker", "Breaker", 26.0),
        Column::new("in", "In A", 7.0).right(),
        Column::new("rcd", "Residual current", 18.0),
        Column::new("load", "Load W", 9.0).right(),
        Column::new("cable", "Cable mm2", 10.0).right(),
        Column::new("length", "Cable m", 9.0).right(),
    ]
}

fn row(c: &Circuit) -> Vec<Cell> {
    vec![
        Cell::text(format!("F{}", c.n)),
        Cell::text(c.name.clone()),
        Cell::text(c.kind.clone()),
        Cell::text(c.breaker.clone()),
        number(c.in_a),
        Cell::text(c.rcd.clone()),
        number(c.load_w),
        number(c.cable_mm2),
        number(c.length_m),
    ]
}

/// The circuit schedule: one row per circuit in way order.
pub fn circuit_schedule(circuits: &[Circuit]) -> ReportOutput {
    let mut s = Section::new("circuits", "Circuit schedule", columns());
    for c in circuits {
        s.push(row(c), vec![]);
    }
    sheet("circuit-schedule", "Circuit schedule", s)
}

/// The room a circuit name belongs to: the name without a trailing counter (`Bedroom sockets 2`).
fn room_of(name: &str) -> String {
    let trimmed = name
        .trim_end_matches(|c: char| c.is_ascii_digit())
        .trim_end();
    if trimmed.is_empty() { name } else { trimmed }.to_owned()
}

/// The schedule per room: circuits sorted by room name, then by way.
pub fn room_schedule(circuits: &[Circuit]) -> ReportOutput {
    let mut sorted: Vec<&Circuit> = circuits.iter().collect();
    sorted.sort_by(|a, b| {
        room_of(&a.name)
            .to_lowercase()
            .cmp(&room_of(&b.name).to_lowercase())
            .then(a.n.cmp(&b.n))
    });
    let mut s = Section::new("rooms", "Schedule per room", columns());
    for c in sorted {
        s.push(row(c), vec![]);
    }
    sheet("room-schedule", "Schedule per room", s)
}

/// The group residual current devices and the circuits behind each.
pub fn group_list(groups: &[Group]) -> ReportOutput {
    let mut s = Section::new(
        "groups",
        "Group devices",
        vec![
            Column::new("tag", "Device", 22.0),
            Column::new("article", "Article", 28.0),
            Column::new("circuits", "Circuits behind it", 60.0),
        ],
    );
    for g in groups {
        s.push(
            vec![
                Cell::text(g.tag.clone()),
                Cell::text(g.rating.clone()),
                Cell::text(g.circuits.clone()),
            ],
            vec![],
        );
    }
    sheet("group-devices", "Group devices", s)
}

/// The user card for the board door: one line per way with the label the owner reads.
pub fn user_card(circuits: &[Circuit]) -> ReportOutput {
    let mut s = Section::new(
        "card",
        "User card",
        vec![
            Column::new("way", "Way", 7.0),
            Column::new("label", "Label", 34.0),
            Column::new("protection", "Protection", 26.0),
        ],
    );
    for c in circuits {
        let curve = if c.curve.is_empty() {
            String::new()
        } else {
            c.in_a
                .map_or(String::new(), |a| format!("{}{a:.0}", c.curve))
        };
        let protection = match (curve.is_empty(), c.rcd.is_empty()) {
            (true, _) => c.rcd.clone(),
            (false, true) => curve,
            (false, false) => format!("{curve}, {}", c.rcd),
        };
        s.push(
            vec![
                Cell::text(format!("F{}", c.n)),
                Cell::text(c.name.clone()),
                Cell::text(protection),
            ],
            vec![],
        );
    }
    sheet("user-card", "User card", s)
}

/// All board documents; empty when the project has no circuit breaker `-F<n>`.
pub fn board_documents(project: &Project) -> Vec<ReportOutput> {
    let c = circuits(project);
    if c.is_empty() {
        return Vec::new();
    }
    let mut out = vec![circuit_schedule(&c), room_schedule(&c)];
    let g = groups(project);
    if !g.is_empty() {
        out.push(group_list(&g));
    }
    out.push(user_card(&c));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rooms_lose_their_counter() {
        assert_eq!(room_of("Bedroom sockets 2"), "Bedroom sockets");
        assert_eq!(room_of("Oven"), "Oven");
        assert_eq!(room_of("12"), "12");
    }
}
