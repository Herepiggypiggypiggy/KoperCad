//! Cut lengths for the wire list: routed through the cabinet's ducts by
//! `novo-routing` where both ends are placed on one mounting plate,
//! estimated otherwise.

use novo_core::{PinRef, Project, StructureId};
use novo_routing::model::route_connections;
use novo_routing::{Kind, WireRules};

/// How a cut length was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Basis {
    /// Through the ducts of the mounting plate both devices are placed on.
    Routed,
    /// Routed, but a device has no depth: the wire is measured from the plate,
    /// so it is too short by the rise to the terminals.
    RoutedFlat,
    /// Both devices are placed on one plate but no duct reaches both: a
    /// straight Manhattan line, which the routing engine flags as a problem.
    FreeAir,
    /// One end is on the door or another surface: the plate leg is routed,
    /// the leg on the surface is measured from the opening, and the distance
    /// between plate and door and the hinge loop are left out.
    Door,
    /// As `Door`, with the plate-to-door distance from the enclosure spec.
    DoorDepth,
    /// As `DoorDepth`, but a number of the spec is a catalogue or default
    /// value: an estimate, not a measurement of the cabinet.
    DoorDepthEstimate,
    /// As `Door`, but the enclosure's spec lacks a number for the
    /// plate-to-door distance: the length is too short by it.
    DoorSpecGap,
    /// Routed through a duct or to the cabinet entry that comes from the
    /// enclosure's spec while a number of that spec is a catalogue or
    /// default value: an estimate, not a measurement of the cabinet.
    RoutedSpecEstimate,
    /// At least one device is not placed on a plate: see [`estimate`].
    Estimate,
    /// The cable's stated length: its cores run the whole cable, stripped ends
    /// included, so no loop is added.
    CableLength,
    /// Routed to the cabinet entry point, plus the stated length outside.
    ToEntryStated,
    /// A device at one end states its distance from the supply
    /// (`distance_m`): that distance plus the service loops.
    DeviceDistance,
    /// Between two sections of one cabinet line-up: both plate legs routed to the side-wall
    /// passages and the transit through the walls (`novo_routing::lineup`).
    AcrossSections,
    /// As `AcrossSections`, but a section's width is assumed (its enclosure is not known).
    AcrossSectionsAssumed,
}

impl Basis {
    pub(crate) fn text(self) -> &'static str {
        match self {
            Basis::Routed => "routed",
            Basis::RoutedFlat => "routed, no depth",
            Basis::FreeAir => "free air",
            Basis::Door => "door, no gap",
            Basis::RoutedSpecEstimate => "~ routed (catalogue)",
            Basis::DoorDepth => "door + depth (spec)",
            Basis::DoorDepthEstimate => "~ door + depth (catalogue)",
            Basis::DoorSpecGap => "~ door, spec has no depth",
            Basis::Estimate => "estimate",
            Basis::CableLength => "cable length",
            Basis::ToEntryStated => "to entry + stated outside",
            Basis::DeviceDistance => "stated distance",
            Basis::AcrossSections => "across sections",
            Basis::AcrossSectionsAssumed => "~ across sections (width assumed)",
        }
    }
}

/// The estimate for a wire whose route is unknown: the Manhattan distance
/// between its two pins on the schematic page in millimetres (at least
/// `wire.estimate_min_mm`), or `wire.estimate_across_pages_mm` when the pins are
/// on different pages, plus the service loop at each end. The drawing is not
/// to cabinet scale, so this is a planning figure only, and the report
/// labels it "estimate".
fn estimate(project: &Project, rules: &WireRules, from: PinRef, to: PinRef) -> f64 {
    let same_page = project
        .symbol(from.symbol)
        .zip(project.symbol(to.symbol))
        .is_some_and(|(a, b)| a.page == b.page);
    let base = match (
        same_page,
        project.endpoint_position(from.into()),
        project.endpoint_position(to.into()),
    ) {
        (true, Some(a), Some(b)) => {
            ((a.x - b.x).abs() + (a.y - b.y).abs()).max(rules.estimate_min_mm)
        }
        _ => rules.estimate_across_pages_mm,
    };
    base + 2.0 * rules.routing.slack_mm
}

/// The distance a device at either end of a connection states, plus the
/// service loop at each end, in mm. The longer distance wins.
fn stated_distance(project: &Project, rules: &WireRules, from: PinRef, to: PinRef) -> Option<f64> {
    [from, to]
        .into_iter()
        .filter_map(|p| novo_checks::plant::endpoint_device(project, p.into()))
        .filter_map(|d| novo_checks::plant::device_distance_m(project, d))
        .max_by(f64::total_cmp)
        .map(|m| m * 1000.0 + 2.0 * rules.routing.slack_mm)
}

/// One connection to measure: its two pins and the wire's cross-section.
pub(crate) struct Connection {
    pub from: PinRef,
    pub to: PinRef,
    pub cross_section_mm2: Option<f64>,
    /// The stated length of the cable the wire lies in, mm (`Cable.length_m`,
    /// the whole cable as bought).
    pub cable_mm: Option<f64>,
    /// How many equal cables run side by side as this connection (1 for a single wire).
    pub pieces: u32,
}

/// The number of equal wires a connection stands for: the largest `parallel` of its wires.
pub(crate) fn pieces_of(wires: &[&novo_core::Wire]) -> u32 {
    wires
        .iter()
        .map(|w| novo_core::parallel_count(&w.properties))
        .max()
        .unwrap_or(1)
}

/// Shortest and longest cable length, in metres, the reports take as stated.
/// A file value outside it (a negative, 1e9 or a millimetre) is not a cable
/// as bought: the core falls back to its routed length or an estimate, and
/// the report says so.
pub const CABLE_M_MIN: f64 = 0.05;
pub const CABLE_M_MAX: f64 = 5000.0;

/// Whether a stated cable length can be believed.
pub fn usable_cable_m(m: f64) -> bool {
    m.is_finite() && (CABLE_M_MIN..=CABLE_M_MAX).contains(&m)
}

/// The stated length in mm of the cable a connection's wires lie in. When
/// its wires are on several cables the longest cable wins (the connection is
/// one wire to cut, and the longer cable is the safer length). `None` when no
/// wire is on a cable that states a positive finite length.
pub(crate) fn cable_mm(project: &Project, wires: &[&novo_core::Wire]) -> Option<f64> {
    wires
        .iter()
        .filter_map(|w| project.core_of_wire(w.id))
        .filter_map(|(cable, _)| project.cable(cable)?.length_m)
        .filter(|m| usable_cable_m(*m))
        .map(|m| m * 1000.0)
        .max_by(f64::total_cmp)
}

/// A measured connection.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CutLength {
    pub mm: f64,
    pub basis: Basis,
    /// The ducts the wire lies in, in order (empty when not ducted).
    pub ducts: Vec<u64>,
}

/// Where a routed connection runs on its plate, for drawing it.
#[derive(Debug, Clone, PartialEq)]
pub struct RunPath {
    /// The enclosure whose plate it lies on.
    pub plate: StructureId,
    /// The path on the plate in mm, terminal to terminal (to the cabinet
    /// entry for a wire that leaves the enclosure), without the slack loops.
    pub points: Vec<(f64, f64)>,
    /// No duct reaches both ends: a straight line.
    pub free_air: bool,
}

/// The lengths of a set of connections and the plans they were routed in.
pub(crate) struct Measurement {
    pub lengths: Vec<CutLength>,
    /// The path of each connection, in the order given; `None` when it was
    /// not routed on a plate.
    pub paths: Vec<Option<RunPath>>,
    /// Per enclosure the duct fill after routing all of its wires.
    pub plans: Vec<(StructureId, novo_routing::Plan)>,
}

/// The cut length of every connection, in the given order. Connections
/// between devices placed on the same plate are routed by
/// [`route_connections`] (duct fill steers later wires); the rest get
/// [`estimate`]. A length is rounded up to a whole millimetre and is never
/// zero.
pub(crate) fn cut_lengths(project: &Project, connections: &[Connection]) -> Vec<CutLength> {
    measure(project, connections).lengths
}

/// [`cut_lengths`] with the duct fill of each plate the wires were routed on.
pub(crate) fn measure(project: &Project, connections: &[Connection]) -> Measurement {
    let jobs: Vec<novo_routing::model::Connection> = connections
        .iter()
        .enumerate()
        .map(|(i, c)| novo_routing::model::Connection {
            id: i as u64,
            from: c.from,
            to: c.to,
            // Equal wires side by side take the room of one wire of the summed area.
            diameter_mm: novo_routing::model::wire_diameter_mm(c.cross_section_mm2)
                .map(|d| d * f64::from(c.pieces.max(1)).sqrt()),
        })
        .collect();
    let rules = WireRules::of(project);
    let routed = route_connections(project, &jobs, &rules.routing);
    let lengths = connections
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let to_entry = routed.entry_legs.get(&(i as u64)).copied();
            let by_cable = c.cable_mm.map(|mm| CutLength {
                mm,
                basis: Basis::CableLength,
                ducts: Vec::new(),
            });
            let across = routed.whole_length(i as u64).map(|mm| {
                let assumed = routed.transits[&(i as u64)].estimate;
                // A cable states its run: it wins when it is long enough to cover the way.
                match by_cable.clone() {
                    Some(cut) if cut.mm >= mm => cut,
                    _ => CutLength {
                        mm,
                        basis: if assumed {
                            Basis::AcrossSectionsAssumed
                        } else {
                            Basis::AcrossSections
                        },
                        ducts: routed
                            .transits
                            .get(&(i as u64))
                            .map(|t| {
                                t.ends
                                    .iter()
                                    .filter_map(|s| routed.cross_routes.get(&(i as u64, *s)))
                                    .flat_map(|r| r.ducts.clone())
                                    .collect()
                            })
                            .unwrap_or_default(),
                    },
                }
            });
            let found = match routed.routes.get(&(i as u64)) {
                _ if across.is_some() => across.clone().unwrap_or(CutLength {
                    mm: 0.0,
                    basis: Basis::Estimate,
                    ducts: Vec::new(),
                }),
                // A wire that leaves the enclosure on a cable is as long as
                // the cable (stated by the designer); the route to the entry
                // only fills the duct.
                // A cable shorter than the inside route cannot reach the
                // entry: the figure is wrong, so the inside route stands as
                // an estimate.
                Some(route) if to_entry.is_some() && by_cable.is_some() => {
                    let mut cut = by_cable.clone().unwrap_or(CutLength {
                        mm: 0.0,
                        basis: Basis::Estimate,
                        ducts: Vec::new(),
                    });
                    if cut.mm < route.length_mm {
                        // The whole wire, not only its inside part: the page
                        // estimate, which the designer measures on the plate.
                        cut = CutLength {
                            mm: estimate(project, &rules, c.from, c.to).max(route.length_mm),
                            basis: Basis::Estimate,
                            ducts: Vec::new(),
                        };
                    }
                    cut.ducts = route.ducts.clone();
                    cut
                }
                // Routed to the cabinet entry without a cable: the inside
                // is routed (loops at the terminal and at the entry), the
                // outside is the length the designer states for the
                // enclosure. Without it the length stays the estimate.
                Some(route) if to_entry.is_some() => {
                    match to_entry.and_then(|plate| novo_routing::entry::outside_mm(project, plate))
                    {
                        Some(outside) => CutLength {
                            mm: route.length_mm + outside,
                            basis: Basis::ToEntryStated,
                            ducts: route.ducts.clone(),
                        },
                        None => stated_distance(project, &rules, c.from, c.to).map_or_else(
                            || CutLength {
                                mm: estimate(project, &rules, c.from, c.to),
                                basis: Basis::Estimate,
                                ducts: Vec::new(),
                            },
                            |mm| CutLength {
                                mm: route.length_mm.max(mm),
                                basis: Basis::DeviceDistance,
                                ducts: route.ducts.clone(),
                            },
                        ),
                    }
                }
                Some(route) => CutLength {
                    mm: route.length_mm,
                    basis: match route.kind {
                        // Through an opening to the door: a model, the gap and
                        // the hinge loop are not in the length.
                        _ if routed
                            .surface_legs
                            .get(&(i as u64))
                            .is_some_and(|leg| leg.opening.is_some()) =>
                        {
                            let leg = &routed.surface_legs[&(i as u64)];
                            if leg.spec_gap.is_some() {
                                Basis::DoorSpecGap
                            } else if leg.depth_mm > 0.0 && leg.estimate {
                                Basis::DoorDepthEstimate
                            } else if leg.depth_mm > 0.0 {
                                Basis::DoorDepth
                            } else {
                                Basis::Door
                            }
                        }
                        Kind::Ducted if routed.unknown_height.contains(&(i as u64)) => {
                            Basis::RoutedFlat
                        }
                        Kind::Ducted => Basis::Routed,
                        Kind::FreeAir => Basis::FreeAir,
                    },
                    ducts: route.ducts.clone(),
                },
                None => by_cable.unwrap_or_else(|| {
                    stated_distance(project, &rules, c.from, c.to).map_or_else(
                        || CutLength {
                            mm: estimate(project, &rules, c.from, c.to),
                            basis: Basis::Estimate,
                            ducts: Vec::new(),
                        },
                        |mm| CutLength {
                            mm,
                            basis: Basis::DeviceDistance,
                            ducts: Vec::new(),
                        },
                    )
                }),
            };
            let spec_estimate = routed.spec_estimate.contains(&(i as u64))
                && matches!(
                    found.basis,
                    Basis::Routed | Basis::RoutedFlat | Basis::ToEntryStated
                );
            CutLength {
                mm: found.mm.ceil().max(1.0),
                basis: if spec_estimate {
                    Basis::RoutedSpecEstimate
                } else {
                    found.basis
                },
                ..found
            }
        })
        .collect();
    let paths = (0..connections.len())
        .map(|i| {
            let route = routed.routes.get(&(i as u64))?;
            let plate = routed
                .plans
                .iter()
                .find(|(_, plan)| plan.routes.iter().any(|r| r.job == i as u64))?
                .0;
            Some(RunPath {
                plate,
                points: route.points.iter().map(|p| (p.x, p.y)).collect(),
                free_air: route.kind == Kind::FreeAir,
            })
        })
        .collect();
    Measurement {
        lengths,
        paths,
        plans: routed.plans,
    }
}

impl Basis {
    /// Whether a length of this basis is an estimate from the enclosure
    /// spec: the report then prints [`novo_layout::spec::ESTIMATE_NOTICE`].
    pub(crate) fn is_spec_estimate(self) -> bool {
        matches!(
            self,
            Basis::DoorDepthEstimate | Basis::DoorSpecGap | Basis::RoutedSpecEstimate
        )
    }
}
