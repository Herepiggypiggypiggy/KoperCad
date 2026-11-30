//! Builds a thermal [`Scenario`] from a project: the placed devices of an
//! enclosure with their losses, depths and temperature limits, the rails and
//! ducts as obstacles, and a list of what the project does not say yet.
//!
//! The bridge never invents a loss. A device whose loss is unknown is placed
//! with 0 W (it still takes room and blocks air) and listed in
//! [`BridgeReport::without_loss`], so the UI can say "3 devices have no loss
//! data" instead of showing a cool, wrong cabinet.
//!
//! **Keys** (see [`keys`]; the part keys are the same as in
//! `novo_parts::keys`). A device property overrides the same key on its
//! parts; values that are not numbers, not finite or below zero count as
//! missing. The loss of a device with several parts is the sum over the parts
//! that give one, unless the device itself carries the key.
//!
//! **Frame.** The plate is centred in the interior sideways (the same rule as
//! `novo_layout::enclosure::Enclosure::plate_left`) and vertically; plate
//! coordinates are shifted by that origin into the interior frame of
//! [`crate::model`].
//!
//! **Depth.** A device's standoff from the plate is its `depth_mm`, device
//! property first, then the first part that has one. This is the shared rule
//! `novo_layout::model::device_depth`, the same one the door checks use.

use novo_core::{Device, DeviceId, Part, Project, Properties, StructureId, Value};
use novo_layout::model::{enclosure_of, load};
use novo_layout::sizing::{Installation, Material};
use novo_layout::{Placement, Rect};

use crate::model::{Device as ThermalDevice, Enclosure, Obstacle, ObstacleKind, Params, Scenario};

/// Property keys the bridge reads.
pub mod keys {
    /// Power loss at rated load, W.
    pub const POWER_LOSS_W: &str = "power_loss_w";
    /// Share of the rated loss that occurs in operation, 0 to 1 (default 1).
    pub const LOAD_FACTOR: &str = "load_factor";
    /// Highest air temperature around the device the maker allows, degrees C.
    pub const MAX_AMBIENT_C: &str = "max_ambient_c";
    /// Highest housing surface temperature allowed, degrees C.
    pub const MAX_SURFACE_C: &str = "max_surface_c";
    /// How far the device stands out from the plate, mm.
    pub const DEPTH_MM: &str = "depth_mm";
}

/// Width of a DIN rail as an obstacle, mm.
pub const RAIL_WIDTH_MM: f64 = 35.0;
/// Outside ambient used when the caller gives none, degrees C.
pub const DEFAULT_AMBIENT_C: f64 = 35.0;
/// Wall thickness used when the caller gives none, mm.
pub const DEFAULT_WALL_MM: f64 = 2.0;
/// The line for a run on the plate size as inside: a caveat behind the "?",
/// with the short (estimate) tag beside the result.
pub const INTERIOR_ASSUMED_LINE: &str = "Enclosure inside size not stored: the plate size and 250 mm depth are used. Set it in Cabinet > Inside and door.";
/// The thickest wall taken from a project file, mm: more is a typing mistake
/// or a hostile value, and the default wall is used instead.
pub const MAX_WALL_MM: f64 = 200.0;
/// Inside depth and plate setback assumed while none is stored, mm. The same
/// numbers the Cabinet "Inside and door" form starts from.
pub const ASSUMED_DEPTH_MM: f64 = 250.0;
pub const ASSUMED_SETBACK_MM: f64 = 20.0;

/// What the caller chooses about the surroundings; none of it is stored in
/// the project yet.
#[derive(Debug, Clone, PartialEq)]
pub struct BridgeOptions {
    /// Highest air temperature outside the enclosure, degrees C.
    pub ambient_c: f64,
    pub material: Material,
    pub installation: Installation,
    pub wall_mm: f64,
    pub params: Params,
    /// Heat of the wires lying in each duct, W, by duct (rail) id, from
    /// [`crate::wires`]. The caller finds the wires and their currents; the
    /// bridge only places the heat on the duct obstacle. Empty = none.
    pub duct_loss_w: std::collections::BTreeMap<u64, f64>,
}

impl Default for BridgeOptions {
    fn default() -> Self {
        BridgeOptions {
            ambient_c: DEFAULT_AMBIENT_C,
            material: Material::Steel,
            installation: Installation::Wall,
            wall_mm: DEFAULT_WALL_MM,
            params: Params::default(),
            duct_loss_w: std::collections::BTreeMap::new(),
        }
    }
}

/// Why no scenario could be built.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BridgeError {
    #[error("this is not an enclosure")]
    NotAnEnclosure,
    #[error("the enclosure has no mounting plate yet")]
    NoPlate,
    #[error("the enclosure interior (width, height, depth) is not set")]
    NoInterior,
    #[error("{0}")]
    SpecIncomplete(novo_layout::spec::Missing),
    #[error("{tag} loses {loss} W (over {max} W): check its loss value")]
    ImplausibleLoss {
        tag: String,
        loss: String,
        max: String,
    },
    #[error("{outside} of {placed} devices lie outside the enclosure: check its size")]
    MostlyOutside { outside: usize, placed: usize },
}

/// The most heat one device of a cabinet gives off, W. A large drive loses a
/// few kilowatts; more than this is a typing mistake, and a run with it
/// would answer with temperatures that mean nothing.
pub const MAX_PLAUSIBLE_DEVICE_LOSS_W: f64 = 50_000.0;

/// A device the report points at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceRef {
    pub id: u64,
    pub tag: String,
}

/// What the bridge found missing or guessed, for the UI to say plainly.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BridgeReport {
    /// Devices in the scenario.
    pub placed: usize,
    /// Placed devices with no loss data (placed with 0 W).
    pub without_loss: Vec<DeviceRef>,
    /// Placed devices whose footprint is the default guess (no size on the part).
    pub guessed_size: Vec<DeviceRef>,
    /// Placed devices with no depth anywhere (the engine assumes 60 mm).
    pub without_depth: Vec<DeviceRef>,
    /// Devices of this enclosure's location that are not placed on the plate
    /// and so are not part of the heat picture.
    pub unplaced: Vec<DeviceRef>,
    /// Placed devices whose footprint reaches outside the enclosure interior.
    pub outside: Vec<DeviceRef>,
    /// Sum of effective loss of the placed devices, W.
    pub total_loss_w: f64,
    /// Ducts with no height in the model (the solver takes the width).
    pub unsized_ducts: usize,
    /// Heat of the wires in this enclosure's ducts that went into the
    /// scenario, W (not part of `total_loss_w`).
    pub duct_loss_w: f64,
    /// The weakest source among the numbers taken from the chosen enclosure
    /// record (`novo_layout::spec`); `None` when the project has no record
    /// and the typed options were used.
    pub enclosure_source: Option<novo_layout::spec::Source>,
    /// Maker article of the chosen enclosure, empty without a record.
    pub enclosure_article: String,
    /// True while any number of the record is a catalogue or default value
    /// (not only the weakest one): the estimate notice is then shown.
    pub enclosure_estimate: bool,
    /// No inside size is stored: the plate size and the default depth were
    /// used. Store the real one in Cabinet > Inside and door.
    pub interior_assumed: bool,
}

impl BridgeReport {
    /// The sentences the UI shows, most important first; empty when nothing
    /// is missing.
    pub fn messages(&self) -> Vec<String> {
        let line = |n: usize, what: &str| -> Option<String> {
            (n > 0).then(|| {
                let (noun, verb) = if n == 1 {
                    ("device", "has")
                } else {
                    ("devices", "have")
                };
                format!("{n} {noun} {verb} {what}")
            })
        };
        [
            line(self.without_loss.len(), "no loss data"),
            line(
                self.guessed_size.len(),
                "no size (a default footprint is used)",
            ),
            line(self.without_depth.len(), "no depth (60 mm is assumed)"),
            line(self.unplaced.len(), "not been placed on the plate"),
            line(
                self.outside.len(),
                "a footprint outside the enclosure interior (check the enclosure size)",
            ),
            (self.unsized_ducts > 0).then(|| {
                format!(
                    "{} wire duct{} no height (the width is used as the height off the plate)",
                    self.unsized_ducts,
                    if self.unsized_ducts == 1 {
                        " has"
                    } else {
                        "s have"
                    }
                )
            }),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// The messages plus, for a chosen enclosure, one line naming its
    /// article and the weakest source of the numbers used (the estimate
    /// notice while any is a catalogue or default value).
    pub fn messages_with_enclosure(&self) -> Vec<String> {
        let mut m = self.messages();
        if self.interior_assumed {
            m.push(INTERIOR_ASSUMED_LINE.to_owned());
            m.push(novo_layout::spec::ESTIMATE_NOTICE.to_owned());
        }
        if let Some(src) = self.enclosure_source {
            let article = if self.enclosure_article.is_empty() {
                "chosen enclosure"
            } else {
                self.enclosure_article.as_str()
            };
            m.push(format!("Enclosure {article}: {}", src.words()));
            if self.enclosure_estimate {
                m.push(novo_layout::spec::ESTIMATE_NOTICE.to_owned());
            }
        }
        m
    }

    pub fn is_complete(&self) -> bool {
        self.messages().is_empty()
    }
}

/// A scenario plus what is missing from it.
#[derive(Debug, Clone, PartialEq)]
pub struct Bridge {
    pub scenario: Scenario,
    pub report: BridgeReport,
}

fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Float(v) => Some(*v),
        Value::Int(v) => Some(*v as f64),
        _ => None,
    }
}

fn usable(properties: &Properties, key: &str) -> Option<f64> {
    properties
        .get(key)
        .and_then(number)
        .filter(|v| v.is_finite() && *v >= 0.0)
}

fn any_number(properties: &Properties, key: &str) -> Option<f64> {
    properties
        .get(key)
        .and_then(number)
        .filter(|v| v.is_finite())
}

fn parts<'a>(project: &'a Project, device: &Device) -> Vec<&'a Part> {
    device
        .parts
        .iter()
        .filter_map(|p| project.get::<Part>(*p))
        .collect()
}

/// A device's own value for `key`, else the first part that has one.
fn first_of(
    project: &Project,
    device: &Device,
    key: &str,
    read: fn(&Properties, &str) -> Option<f64>,
) -> Option<f64> {
    read(&device.properties, key).or_else(|| {
        parts(project, device)
            .iter()
            .find_map(|p| read(&p.properties, key))
    })
}

/// Rated loss of a device, W: its own, else the sum over its parts; `None`
/// when nothing gives one.
pub fn device_loss_w(project: &Project, device: &Device) -> Option<f64> {
    usable(&device.properties, keys::POWER_LOSS_W).or_else(|| {
        let values: Vec<f64> = parts(project, device)
            .iter()
            .filter_map(|p| usable(&p.properties, keys::POWER_LOSS_W))
            .collect();
        (!values.is_empty()).then(|| values.iter().sum())
    })
}

/// Property a part or device carries when its `power_loss_w` is a planning
/// estimate rather than a maker figure (value `"estimated"`).
pub const LOSS_SOURCE_PROPERTY: &str = "power_loss_source";

fn says_estimated(properties: &Properties) -> bool {
    matches!(properties.get(LOSS_SOURCE_PROPERTY), Some(Value::Text(t)) if t == "estimated")
}

/// Whether the loss [`device_loss_w`] reads is, in whole or in part, a
/// planning estimate. False when the device has no loss figure.
pub fn device_loss_estimated(project: &Project, device: &Device) -> bool {
    if usable(&device.properties, keys::POWER_LOSS_W).is_some() {
        return says_estimated(&device.properties);
    }
    parts(project, device).iter().any(|p| {
        usable(&p.properties, keys::POWER_LOSS_W).is_some() && says_estimated(&p.properties)
    })
}

/// Standoff of a device from the plate, mm: the one shared rule of
/// `novo_layout::model::device_depth` (the device's own `depth_mm` wins over
/// the first part that has one), the same number the door checks use.
pub fn device_depth_mm(project: &Project, device: &Device) -> Option<f64> {
    novo_layout::model::device_depth(project, device).filter(|d| d.is_finite())
}

/// Builds the scenario of one enclosure.
pub fn scenario_from_project(
    project: &Project,
    enclosure: StructureId,
    options: &BridgeOptions,
) -> Result<Bridge, BridgeError> {
    let structure = project
        .get::<novo_core::Structure>(enclosure)
        .filter(|s| s.enclosure)
        .ok_or(BridgeError::NotAnEnclosure)?;
    if structure.plate.is_none() {
        return Err(BridgeError::NoPlate);
    }
    // A chosen enclosure (`encl.` record) gives outside size and wall; a
    // missing field fails loudly instead of falling back to a default.
    let spec = novo_layout::spec::EnclosureSpec::read(&structure.properties);
    let from_spec = !spec.is_empty();
    let mut interior = enclosure_of(project, enclosure);
    let mut spec_wall = None;
    if from_spec {
        let inner = spec.interior().map_err(BridgeError::SpecIncomplete)?;
        spec_wall = spec.wall.map(|f| f.value);
        let mut e = interior.unwrap_or(novo_layout::enclosure::Enclosure {
            width: 0.0,
            height: 0.0,
            depth: 0.0,
            plate_setback: 0.0,
            door: None,
            front_clearance: None,
            hinge_side_clearance: None,
        });
        e.width = inner.width;
        e.height = inner.height;
        e.depth = inner.depth;
        if let Some(s) = spec.plate_setback {
            e.plate_setback = s.value.max(0.0);
        }
        interior = Some(e);
    }
    let layout = load(project, enclosure).ok_or(BridgeError::NoPlate)?;
    // No inside size stored and no chosen enclosure: the inside follows the
    // plate (the same default the Cabinet "Inside and door" form shows), so
    // a run never dead-ends on a number nobody typed. The report says so.
    let mut interior_assumed = false;
    let interior = match interior {
        Some(i) => i,
        None if !from_spec && layout.plate.width > 0.0 && layout.plate.height > 0.0 => {
            interior_assumed = true;
            novo_layout::enclosure::Enclosure {
                width: layout.plate.width,
                height: layout.plate.height,
                depth: ASSUMED_DEPTH_MM,
                plate_setback: ASSUMED_SETBACK_MM,
                door: None,
                front_clearance: None,
                hinge_side_clearance: None,
            }
        }
        None => return Err(BridgeError::NoInterior),
    };

    let plate_x = interior.plate_left(&layout.plate);
    let plate_y = ((interior.height - layout.plate.height) / 2.0).max(0.0);
    let shift = |r: Rect| Rect {
        x: r.x + plate_x,
        y: r.y + plate_y,
        w: r.w,
        h: r.h,
    };

    let stored_wall = structure
        .properties
        .get(novo_layout::model::keys::WALL_THICKNESS)
        .and_then(number)
        .filter(|w| w.is_finite() && *w > 0.0 && *w <= MAX_WALL_MM);
    let wall = spec_wall
        .or(stored_wall)
        .unwrap_or(options.wall_mm)
        .max(0.0);
    let enclosure_model = Enclosure {
        width_mm: interior.width + 2.0 * wall,
        height_mm: interior.height + 2.0 * wall,
        depth_mm: interior.depth + 2.0 * wall,
        wall_mm: wall,
        material: options.material,
        installation: options.installation,
        plate: shift(Rect {
            x: 0.0,
            y: 0.0,
            w: layout.plate.width,
            h: layout.plate.height,
        }),
    };

    let mut report = BridgeReport {
        interior_assumed,
        ..BridgeReport::default()
    };
    if from_spec {
        report.enclosure_source = spec.weakest();
        report.enclosure_article = spec.article.clone();
        report.enclosure_estimate = spec.notice().is_some();
    }
    let mut devices = Vec::new();
    let mut placements: Vec<&Placement> = layout.placements.iter().collect();
    placements.sort_by_key(|p| p.id);
    for p in placements {
        let Some(device) = project.get::<Device>(DeviceId::from(p.id)) else {
            continue;
        };
        let who = DeviceRef {
            id: p.id,
            tag: device.tag.to_string(),
        };
        let loss = device_loss_w(project, device);
        let depth = device_depth_mm(project, device);
        if loss.is_none() {
            report.without_loss.push(who.clone());
        }
        if p.size.guessed {
            report.guessed_size.push(who.clone());
        }
        if depth.is_none() {
            report.without_depth.push(who.clone());
        }
        let factor = first_of(project, device, keys::LOAD_FACTOR, usable)
            .unwrap_or(1.0)
            .min(1.0);
        let loss_w = loss.unwrap_or(0.0) * factor;
        if loss_w > MAX_PLAUSIBLE_DEVICE_LOSS_W {
            return Err(BridgeError::ImplausibleLoss {
                tag: who.tag,
                loss: format!("{loss_w:.0}"),
                max: format!("{MAX_PLAUSIBLE_DEVICE_LOSS_W:.0}"),
            });
        }
        let footprint = shift(p.footprint());
        if footprint.x < -0.5
            || footprint.y < -0.5
            || footprint.x + footprint.w > interior.width + 0.5
            || footprint.y + footprint.h > interior.height + 0.5
        {
            report.outside.push(who.clone());
        }
        report.total_loss_w += loss_w;
        devices.push(ThermalDevice {
            id: p.id,
            footprint: shift(p.footprint()),
            height_mm: depth,
            loss_w,
            rated_max_ambient_c: first_of(project, device, keys::MAX_AMBIENT_C, any_number),
            rated_max_surface_c: first_of(project, device, keys::MAX_SURFACE_C, any_number),
            heat_capacity_j_per_k: None,
        });
    }
    report.placed = devices.len();
    if report.placed > 0 && report.outside.len() * 2 > report.placed {
        return Err(BridgeError::MostlyOutside {
            outside: report.outside.len(),
            placed: report.placed,
        });
    }

    let placed: std::collections::HashSet<u64> = layout.placements.iter().map(|p| p.id).collect();
    if !structure.tag.location.is_empty() {
        let mut unplaced: Vec<DeviceRef> = project
            .all::<Device>()
            .filter(|d| d.tag.location == structure.tag.location && !placed.contains(&d.id.raw()))
            .map(|d| DeviceRef {
                id: d.id.raw(),
                tag: d.tag.to_string(),
            })
            .collect();
        unplaced.sort_by_key(|d| d.id);
        report.unplaced = unplaced;
    }

    let mut obstacles = Vec::new();
    // A duct stands on the plate as high as its cross-section says, not as
    // high as a typical share of the air depth: the solver gets the real
    // height as a share of the air in front of the plate.
    let air_depth = (interior.depth - options.params.plate_thickness_mm).max(1.0);
    for duct in &layout.ducts {
        let height = project
            .get::<novo_core::Rail>(novo_core::RailId::from(duct.id))
            .map(|r| r.height)
            .filter(|h| *h > 0.0);
        if height.is_none() {
            report.unsized_ducts += 1;
        }
        let wire_loss = options.duct_loss_w.get(&duct.id).copied().unwrap_or(0.0);
        let wire_loss = if wire_loss.is_finite() && wire_loss > 0.0 {
            wire_loss
        } else {
            0.0
        };
        report.duct_loss_w += wire_loss;
        obstacles.push(Obstacle {
            kind: ObstacleKind::Duct,
            rect: shift(duct.footprint()),
            blockage: Some((height.unwrap_or(duct.width) / air_depth).clamp(0.01, 1.0)),
            loss_w: wire_loss,
        });
    }
    for rail in &layout.rails {
        let (w, h) = if rail.vertical {
            (RAIL_WIDTH_MM, rail.length)
        } else {
            (rail.length, RAIL_WIDTH_MM)
        };
        let (x, y) = if rail.vertical {
            (rail.x - RAIL_WIDTH_MM / 2.0, rail.y)
        } else {
            (rail.x, rail.y - RAIL_WIDTH_MM / 2.0)
        };
        obstacles.push(Obstacle {
            kind: ObstacleKind::Rail,
            rect: shift(Rect { x, y, w, h }),
            blockage: None,
            loss_w: 0.0,
        });
    }

    Ok(Bridge {
        scenario: Scenario {
            enclosure: enclosure_model,
            ambient_c: options.ambient_c,
            devices,
            obstacles,
            vents: Vec::new(),
            fans: Vec::new(),
            params: options.params.clone(),
        },
        report,
    })
}
