//! Checks on process plants: pump stations, booster sets, cooling water and dosing.
//!
//! A plant is a project property with its sizes as TOML (`process.pit`, `process.booster`,
//! `process.cooling`, `process.dosing`; with `@=C1+A1` behind it, the devices below that place belong
//! to it). Its switches say what they watch and its pump motors carry `process.pump`. Projects
//! without such a property are not looked at, and what a plant does not state is not judged.
//!
//! What is found: a plant without the switch that keeps its pumps from running dry or dosing into
//! nothing, two pumps behind one protective device, set points in the wrong order, and more starts in
//! an hour than the plant or a motor states.

use std::collections::BTreeMap;

use novo_core::{AnyId, Device, DeviceId, DeviceTag, Netlist, Project, Value};

use crate::protection::model::Study;
use crate::{Context, Problem, ProblemKind};

/// The device property of a pump motor: the kind of plant it pumps for.
const PUMP_KEY: &str = "process.pump";
/// Starts beyond the stated number before it is a finding: planning sizes are rounded.
const TOLERANCE: f64 = 1.1;
/// Standard atmosphere, bar.
const ATMOSPHERE_BAR: f64 = 1.01325;

/// One kind of plant.
struct Kind {
    /// The project property with the sizes.
    key: &'static str,
    /// The device property that says what a switch watches.
    watch: &'static str,
    /// What the plant cannot do without: the watch, and what goes wrong without it.
    needs: &'static [(&'static str, &'static str)],
    /// Set points that must rise, with their names.
    rising: &'static [(&'static str, &'static str)],
}

const KINDS: [Kind; 4] = [
    Kind {
        key: "process.pit",
        watch: "process.float",
        needs: &[
            ("dry", "no float stops the pumps before they run dry"),
            ("high", "no float reports a high level"),
        ],
        rising: &[
            ("dry_m", "dry-run level"),
            ("stop_m", "stop level"),
            ("start_m", "start level"),
            ("high_m", "high level"),
        ],
    },
    Kind {
        key: "process.booster",
        watch: "process.booster_watch",
        needs: &[(
            "inlet",
            "no switch at the inlet stops the pumps before they run dry",
        )],
        rising: &[
            ("lag_bar", "pressure of the second pump"),
            ("cut_in_bar", "start pressure"),
            ("cut_out_bar", "stop pressure"),
        ],
    },
    Kind {
        key: "process.cooling",
        watch: "process.cooling_watch",
        needs: &[
            ("basin", "no float stops the pumps when the basin is empty"),
            ("high", "no switch reports water that is too warm"),
        ],
        rising: &[
            ("stop_c", "stop temperature"),
            ("start_c", "start temperature"),
            ("high_c", "high temperature"),
        ],
    },
    Kind {
        key: "process.dosing",
        watch: "process.dosing_watch",
        needs: &[
            ("flow", "nothing stops the dosing when no water flows"),
            ("tank", "no float reports an empty dosing tank"),
        ],
        rising: &[],
    },
];

fn text<'a>(properties: &'a BTreeMap<String, Value>, key: &str) -> Option<&'a str> {
    match properties.get(key)? {
        Value::Text(t) => Some(t.trim()),
        _ => None,
    }
}

/// The part of the project one plant owns.
struct Plant<'a> {
    kind: &'static Kind,
    place: DeviceTag,
    sizes: toml::Table,
    devices: Vec<&'a Device>,
}

fn below(tag: &DeviceTag, place: &DeviceTag) -> bool {
    tag.function.starts_with(&place.function) && tag.location.starts_with(&place.location)
}

fn depth(place: &DeviceTag) -> usize {
    place.function.len() + place.location.len()
}

/// The plants of a project. A device belongs to the plant with the deepest place above it.
fn plants(project: &Project) -> Vec<Plant<'_>> {
    let properties = &project.info().properties;
    let mut out = Vec::new();
    for kind in &KINDS {
        let found: Vec<(DeviceTag, toml::Table)> = properties
            .keys()
            .filter_map(|k| {
                let place = match k.strip_prefix(kind.key)? {
                    "" => DeviceTag::default(),
                    rest => DeviceTag::parse(rest.strip_prefix('@')?).ok()?,
                };
                Some((place, text(properties, k)?.parse().ok()?))
            })
            .collect();
        for (place, sizes) in &found {
            let devices = project
                .devices()
                .filter(|d| {
                    below(&d.tag, place)
                        && !found
                            .iter()
                            .any(|(o, _)| depth(o) > depth(place) && below(&d.tag, o))
                })
                .collect();
            out.push(Plant {
                kind,
                place: place.clone(),
                sizes: sizes.clone(),
                devices,
            });
        }
    }
    out
}

impl Plant<'_> {
    fn size(&self, key: &str) -> Option<f64> {
        let v = self.sizes.get(key)?;
        v.as_float()
            .or_else(|| v.as_integer().map(|i| i as f64))
            .filter(|v| v.is_finite())
    }

    /// The motors that pump, by tag.
    fn pumps(&self) -> Vec<&Device> {
        // The property names the plant kind without its prefix, as the generators write it.
        let word = &self.kind.key["process.".len()..];
        let mut out: Vec<&Device> = self
            .devices
            .iter()
            .copied()
            .filter(|d| text(&d.properties, PUMP_KEY) == Some(word))
            .collect();
        out.sort_by_key(|d| d.tag.to_string());
        out
    }

    /// `Pump station =C1+A1` or without a place.
    fn name(&self) -> String {
        let word = match self.kind.key {
            "process.booster" => "Booster set",
            "process.cooling" => "Cooling water station",
            "process.dosing" => "Dosing station",
            _ => "Pump station",
        };
        match self.place.to_string() {
            place if place.is_empty() => word.to_owned(),
            place => format!("{word} {place}"),
        }
    }

    /// Water a pump moves between its start and its stop, m3.
    fn between_starts_m3(&self) -> Option<f64> {
        match self.kind.key {
            "process.pit" => {
                Some(self.size("area_m2")? * (self.size("start_m")? - self.size("stop_m")?))
            }
            // What a membrane vessel gives between two pressures, at one temperature. A set on
            // drives starts on use and not on its vessel.
            "process.booster" if self.size("setpoint_bar").is_none() => {
                // Below the air pressure the vessel holds no water: its air fills it, at most.
                let vessel = self.size("vessel_m3")?;
                let air = vessel * (self.size("precharge_bar")? + ATMOSPHERE_BAR);
                Some(
                    (air / (self.size("cut_in_bar")? + ATMOSPHERE_BAR)).min(vessel)
                        - air / (self.size("cut_out_bar")? + ATMOSPHERE_BAR),
                )
            }
            _ => None,
        }
        .filter(|v| *v > 0.0)
    }
}

pub(crate) fn run(cx: &Context<'_>, netlist: &Netlist, out: &mut Vec<Problem>) {
    let plants = plants(cx.project);
    if plants.is_empty() {
        return;
    }
    let mut study = None;
    for plant in &plants {
        let pumps = plant.pumps();
        if pumps.is_empty() {
            continue;
        }
        let ids = |devices: &[&Device]| -> Vec<AnyId> {
            devices
                .iter()
                .flat_map(|d| marks(cx, d.id))
                .collect::<Vec<_>>()
        };
        missing_switches(plant, &ids(&pumps), out);
        order(plant, &ids(&pumps), out);
        starts(cx.project, plant, &pumps, &ids, out);
        if pumps.len() > 1 {
            let study = study.get_or_insert_with(|| Study::read(cx.project, netlist));
            shared_breakers(cx, plant, &pumps, study, out);
        }
    }
}

/// The drawn symbols of a device, or the device when it is drawn nowhere.
fn marks(cx: &Context<'_>, device: DeviceId) -> Vec<AnyId> {
    let drawn: Vec<AnyId> = cx
        .project
        .symbols_of_device(device)
        .iter()
        .take(1)
        .map(|s| AnyId::Symbol(s.id))
        .collect();
    if drawn.is_empty() {
        vec![AnyId::Device(device)]
    } else {
        drawn
    }
}

fn found(at: Vec<AnyId>, message: String, detail: Option<String>) -> Problem {
    Problem {
        detail,
        ..Problem::new(ProblemKind::ProcessPlant, at, message)
    }
}

fn missing_switches(plant: &Plant<'_>, at: &[AnyId], out: &mut Vec<Problem>) {
    for (watch, wrong) in plant.kind.needs {
        let there = plant
            .devices
            .iter()
            .any(|d| text(&d.properties, plant.kind.watch) == Some(watch));
        if !there {
            out.push(found(
                at.to_vec(),
                format!("{}: {wrong}", plant.name()),
                Some(format!(
                    "No device of this plant has {} = {watch}.",
                    plant.kind.watch
                )),
            ));
        }
    }
}

fn order(plant: &Plant<'_>, at: &[AnyId], out: &mut Vec<Problem>) {
    for pair in plant.kind.rising.windows(2) {
        let [(low, low_name), (high, high_name)] = pair else {
            continue;
        };
        if let (Some(a), Some(b)) = (plant.size(low), plant.size(high))
            && a >= b
        {
            out.push(found(
                at.to_vec(),
                format!(
                    "{}: the {low_name} ({a}) is not below the {high_name} ({b})",
                    plant.name()
                ),
                None,
            ));
        }
    }
}

/// The most starts in an hour one pump can come to: water comes in, or is used, half as fast as the
/// pump moves it, so filling and emptying take as long. Formula on the stated sizes.
fn starts(
    project: &Project,
    plant: &Plant<'_>,
    pumps: &[&Device],
    ids: &impl Fn(&[&Device]) -> Vec<AnyId>,
    out: &mut Vec<Problem>,
) {
    let (Some(volume), Some(flow)) = (plant.between_starts_m3(), plant.size("pump_flow_m3h"))
    else {
        return;
    };
    let most = flow / (4.0 * volume);
    // Pumps that take turns share the starts.
    let each = most / pumps.len() as f64;
    let detail = format!(
        "{volume:.3} m3 between start and stop, {flow:.1} m3/h a pump: {most:.1} starts an hour at \
         worst, {each:.1} a pump when {} take turns.",
        pumps.len()
    );
    if let Some(stated) = plant.size("starts_per_hour").filter(|s| *s > 0.0)
        && most > stated * TOLERANCE
    {
        out.push(found(
            ids(pumps),
            format!(
                "{}: up to {most:.0} starts an hour, sized for {stated:.0}",
                plant.name()
            ),
            Some(detail.clone()),
        ));
    }
    for pump in pumps {
        let stated = [
            crate::motor_start::MAX_STARTS_PER_HOUR,
            crate::motor_start::STARTS_PER_HOUR,
        ]
        .into_iter()
        .find_map(|key| crate::calc_checks::device_number(project, pump.id, key))
        .filter(|s| *s > 0.0);
        if let Some(stated) = stated.filter(|s| each > s * TOLERANCE) {
            out.push(found(
                ids(&[pump]),
                format!(
                    "{} may start {stated:.0} times an hour and comes to {each:.0}",
                    pump.tag
                ),
                Some(detail.clone()),
            ));
        }
    }
}

/// Pumps that stand in for each other and hang on one protective device go out together.
fn shared_breakers(
    cx: &Context<'_>,
    plant: &Plant<'_>,
    pumps: &[&Device],
    study: &Study,
    out: &mut Vec<Problem>,
) {
    for device in &study.devices {
        let behind: Vec<&Device> = pumps
            .iter()
            .copied()
            .filter(|p| {
                let tag = p.tag.to_string();
                device.motors.iter().any(|m| m.tag == tag)
            })
            .collect();
        if behind.len() < 2 {
            continue;
        }
        let tags: Vec<String> = behind.iter().map(|d| d.tag.to_string()).collect();
        let mut at = marks(cx, device.id);
        at.extend(behind.iter().flat_map(|d| marks(cx, d.id)));
        out.push(found(
            at,
            format!(
                "{}: {} hang on one protective device, {}: when it trips they stop together",
                plant.name(),
                tags.join(" and "),
                device.tag
            ),
            Some("Give each pump its own protection, so the other one can take over.".into()),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_core::Document;

    const PIT: &str = "area_m2 = 2.0\ndry_m = 0.3\nstop_m = 0.5\nstart_m = 1.0\nhigh_m = 1.4\npump_flow_m3h = 40.0\n";

    fn project(key: &str, sizes: &str, devices: &[(&str, &str, &str)]) -> Document {
        let mut doc = Document::default();
        doc.transact("plant", |tx| {
            tx.set_info(|i| {
                i.properties.insert(key.into(), Value::Text(sizes.into()));
            })?;
            for (tag, property, value) in devices {
                let id = tx.add_device(DeviceTag::parse(tag).unwrap(), "")?;
                tx.set_property(id, *property, Some(Value::Text((*value).into())))?;
            }
            Ok::<_, novo_core::ModelError>(())
        })
        .unwrap();
        doc
    }

    fn found_in(doc: &Document) -> Vec<String> {
        crate::check(doc.project())
            .into_iter()
            .filter(|p| p.kind == ProblemKind::ProcessPlant)
            .map(|p| p.message)
            .collect()
    }

    #[test]
    fn a_pit_needs_its_floats_and_its_levels_in_order() {
        let pumps = [
            ("=PS+FLD-M11", PUMP_KEY, "pit"),
            ("=PS+FLD-B1", "process.float", "dry"),
            ("=PS+FLD-B4", "process.float", "high"),
        ];
        assert_eq!(
            found_in(&project("process.pit", PIT, &pumps)),
            Vec::<String>::new()
        );
        assert_eq!(
            found_in(&project("process.pit", PIT, &pumps[..2])),
            ["Pump station: no float reports a high level"]
        );
        let upside_down = PIT.replace("start_m = 1.0", "start_m = 0.4");
        assert_eq!(
            found_in(&project("process.pit", &upside_down, &pumps)),
            ["Pump station: the stop level (0.5) is not below the start level (0.4)"]
        );
        // Without a pump there is no station to judge.
        assert!(found_in(&project("process.pit", PIT, &pumps[1..])).is_empty());
    }

    /// 40 m3/h over 1 m3: ten starts an hour at worst, five for each of two pumps.
    #[test]
    fn a_motor_that_starts_too_often_is_named() {
        let mut doc = project(
            "process.pit@=PS",
            PIT,
            &[
                ("=PS+FLD-M11", PUMP_KEY, "pit"),
                ("=PS+FLD-M12", PUMP_KEY, "pit"),
                ("=PS+FLD-B1", "process.float", "dry"),
                ("=PS+FLD-B4", "process.float", "high"),
                // Another plant's float is not this one's.
                ("=X+FLD-B1", "process.float", "dry"),
            ],
        );
        assert!(found_in(&doc).is_empty());
        let motor = doc
            .project()
            .devices()
            .find(|d| d.tag.to_string() == "=PS+FLD-M12")
            .unwrap()
            .id;
        doc.transact("plate", |tx| {
            tx.set_property(motor, "max_starts_per_hour", Some(Value::Float(4.0)))
        })
        .unwrap();
        assert_eq!(
            found_in(&doc),
            ["=PS+FLD-M12 may start 4 times an hour and comes to 5"]
        );
    }

    /// 100 l with 2.7 bar of air give 13.6 l between 3 and 4.5 bar: 12 m3/h start a pump often.
    #[test]
    fn a_small_vessel_makes_a_booster_start_often() {
        let sizes = "cut_in_bar = 3.0\ncut_out_bar = 4.5\nlag_bar = 2.8\nvessel_m3 = 0.1\nprecharge_bar = 2.7\nstarts_per_hour = 15.0\npump_flow_m3h = 12.0\n";
        let devices = [
            ("=PS+FLD-M11", PUMP_KEY, "booster"),
            ("=PS+FLD-B1", "process.booster_watch", "inlet"),
        ];
        let got = found_in(&project("process.booster", sizes, &devices));
        assert_eq!(got.len(), 1, "{got:?}");
        assert!(got[0].contains("sized for 15"), "{got:?}");
        // On drives the vessel does not set the pace.
        let driven = format!("{sizes}setpoint_bar = 3.6\n");
        assert!(found_in(&project("process.booster", &driven, &devices)).is_empty());
    }

    /// A cut-in below the air pressure cannot give more water than the vessel holds: 100 l with
    /// 2.7 bar of air between 2 and 4.5 bar give 100 l * (1 - 3.713 / 5.513) = 32.6 l, not 55.8 l.
    #[test]
    fn a_cut_in_below_the_air_pressure_counts_only_the_water_the_vessel_holds() {
        let sizes = "cut_in_bar = 2.0\ncut_out_bar = 4.5\nlag_bar = 1.8\nvessel_m3 = 0.1\nprecharge_bar = 2.7\nstarts_per_hour = 15.0\npump_flow_m3h = 12.0\n";
        let devices = [
            ("=PS+FLD-M11", PUMP_KEY, "booster"),
            ("=PS+FLD-B1", "process.booster_watch", "inlet"),
        ];
        let got = found_in(&project("process.booster", sizes, &devices));
        // 12 / (4 * 0.0326) = 92 starts an hour; the unclamped 55.8 l would say 54.
        assert_eq!(got.len(), 1, "{got:?}");
        assert!(got[0].contains("up to 92 starts"), "{got:?}");
    }
}
