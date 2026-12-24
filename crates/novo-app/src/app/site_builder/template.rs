//! Empty site skeletons: the rooms and halls of a kind of plant, ready for machines.

use novo_site::model::{AreaKind, Rect, Site};

/// Name, code, kind, outline (x, y, width, height in mm).
type Room = (&'static str, &'static str, AreaKind, (f64, f64, f64, f64));

pub(in crate::app) struct Template {
    pub name: &'static str,
    pub rooms: &'static [Room],
}

pub(in crate::app) const TEMPLATES: &[Template] = &[
    Template {
        name: "Control room and MCC room",
        rooms: &[
            (
                "Control room",
                "CR",
                AreaKind::ControlRoom,
                (0.0, 0.0, 6000.0, 5000.0),
            ),
            (
                "MCC room",
                "MCC",
                AreaKind::MccRoom,
                (7000.0, 0.0, 6000.0, 5000.0),
            ),
        ],
    },
    Template {
        name: "Process site",
        rooms: &[
            (
                "Control room",
                "CR",
                AreaKind::ControlRoom,
                (0.0, 0.0, 6000.0, 5000.0),
            ),
            (
                "MCC room",
                "MCC",
                AreaKind::MccRoom,
                (0.0, 6000.0, 6000.0, 5000.0),
            ),
            (
                "Process hall",
                "PH",
                AreaKind::ProcessHall,
                (7000.0, 0.0, 18000.0, 11000.0),
            ),
            (
                "Tank yard",
                "TY",
                AreaKind::Yard,
                (26000.0, 0.0, 12000.0, 11000.0),
            ),
        ],
    },
    Template {
        name: "Line and crane",
        rooms: &[
            (
                "Control room",
                "CR",
                AreaKind::ControlRoom,
                (0.0, 0.0, 6000.0, 5000.0),
            ),
            (
                "MCC room",
                "MCC",
                AreaKind::MccRoom,
                (0.0, 6000.0, 6000.0, 5000.0),
            ),
            (
                "Production hall",
                "PR",
                AreaKind::ProcessHall,
                (7000.0, 0.0, 20000.0, 11000.0),
            ),
            (
                "Warehouse",
                "WH",
                AreaKind::Warehouse,
                (28000.0, 0.0, 14000.0, 11000.0),
            ),
            (
                "Crane bay",
                "CB",
                AreaKind::CraneBay,
                (28000.0, 12000.0, 14000.0, 9000.0),
            ),
        ],
    },
];

/// Adds the rooms of `template` to an empty site.
pub(in crate::app) fn apply(site: &mut Site, template: &Template) -> Result<(), String> {
    if !site.instances.is_empty() || !site.areas.is_empty() {
        return Err("A template is loaded into an empty site".into());
    }
    for &(name, code, kind, (x, y, w, h)) in template.rooms {
        site.add_area(name, code, kind, None, Some(Rect::new(x, y, w, h)))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
