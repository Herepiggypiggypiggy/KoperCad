//! Adapter part 2: facts that need tracing through the netlist (group E) and documentation facts.

use std::collections::BTreeMap;

use novo_core::{
    DeviceId, Endpoint, PageKind as CorePageKind, Project, SymbolInstance, SymbolRole, TextContent,
};

use super::trace::{Graph, Paths};
use super::{
    Channel, Documentation, HoistFault, LampCoverage, LimitUse, Model, MotorSupply, PtcRelay,
    SafetyChannel, StructureUse, SupplyContactor, SupplySide,
};

/// Facts the project does not record and the caller supplies.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Extras {
    /// The exchange file the exporter is about to write (group A). The ids, language texts and
    /// library names are assigned by the exporter, so the project cannot supply them; `None`
    /// leaves group A silent.
    pub export: Option<super::ExportFile>,
    /// A design report and the lists sit next to the project: `(design report, lists)`. `None`
    /// leaves the documentation facts out of the model.
    pub documentation: Option<(bool, bool)>,
    /// The profile's standard structure codes; `None` leaves the structure facts out.
    pub standard_codes: Option<Vec<String>>,
    /// Codes of the project's structure table.
    pub structure_table: Vec<String>,
    /// Function codes that carry the supply voltage and the control voltage.
    pub codes: Option<(String, String)>,
}

fn prop_text(props: &novo_core::Properties, key: &str) -> Option<String> {
    match props.get(key)? {
        novo_core::Value::Text(t) if !t.trim().is_empty() => Some(t.trim().to_owned()),
        _ => None,
    }
}

fn prop_list(props: &novo_core::Properties, key: &str) -> Vec<String> {
    prop_text(props, key)
        .map(|t| {
            t.split(',')
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

fn prop_flag(props: &novo_core::Properties, key: &str) -> Option<bool> {
    match props.get(key)? {
        novo_core::Value::Bool(b) => Some(*b),
        novo_core::Value::Text(t) => match t.trim().to_lowercase().as_str() {
            "true" | "yes" | "1" => Some(true),
            "false" | "no" | "0" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

struct Ctx<'a> {
    project: &'a Project,
    graph: Graph<'a>,
    /// Symbols drawn per device.
    drawn: BTreeMap<DeviceId, Vec<&'a SymbolInstance>>,
}

impl Ctx<'_> {
    fn kind(&self, d: DeviceId) -> Option<String> {
        prop_text(&self.project.device(d)?.properties, "crane.kind")
    }

    fn tag(&self, d: DeviceId) -> String {
        self.project
            .device(d)
            .map(|d| d.tag.to_string())
            .unwrap_or_default()
    }

    fn paths_from_pin(&self, s: &SymbolInstance, pin: usize) -> Paths {
        match self.graph.netlist.net_of(Endpoint::pin(s.id, pin as u16)) {
            Some(net) => self.graph.paths_to_feed(net),
            None => Paths::default(),
        }
    }

    /// Alternative series paths that energise the coil of a device: one path per combination of
    /// a route from each coil side to a potential. Empty if the device has no coil drawn or a side
    /// reaches no potential.
    fn enable_paths(&self, device: DeviceId) -> Vec<Vec<String>> {
        let Some(coil) = self
            .drawn
            .get(&device)
            .and_then(|v| v.iter().find(|s| s.symbol.0.contains("coil")))
        else {
            return Vec::new();
        };
        let (a, b) = (self.paths_from_pin(coil, 0), self.paths_from_pin(coil, 1));
        let mut out: Vec<Vec<String>> = Vec::new();
        for pa in &a.paths {
            for pb in &b.paths {
                let mut tags: Vec<String> = pa.iter().chain(pb).map(|d| self.tag(*d)).collect();
                tags.sort();
                tags.dedup();
                if !out.contains(&tags) {
                    out.push(tags);
                }
            }
        }
        out
    }
}

/// Fills the group E facts and, when asked, the documentation and structure facts.
pub(super) fn fill(project: &Project, extras: &Extras, model: &mut Model) {
    let netlist = project.netlist();
    let mut drawn: BTreeMap<DeviceId, Vec<&SymbolInstance>> = BTreeMap::new();
    for s in project.symbols() {
        if let SymbolRole::Device { device, .. } = &s.role {
            drawn.entry(*device).or_default().push(s);
        }
    }
    let cx = Ctx {
        project,
        graph: Graph::build(project, &netlist),
        drawn,
    };

    let mut ptc_monitors: Option<Vec<String>> = None;
    for d in project.devices() {
        let props = &d.properties;
        let tag = d.tag.to_string();
        match cx.kind(d.id).as_deref() {
            Some("safety_relay") => model.safety_relays.push(tag),
            Some("ptc_relay") => {
                ptc_monitors
                    .get_or_insert_with(Vec::new)
                    .extend(prop_list(props, "crane.monitors"));
                let supplied = match prop_text(props, "crane.supplied").as_deref() {
                    Some("before") => Some(SupplySide::Before),
                    Some("after") => Some(SupplySide::After),
                    _ => None,
                };
                if let Some(supplied) = supplied {
                    model.ptc_relays.push(PtcRelay { tag, supplied });
                }
            }
            Some("lamp") => model.lamps.push(LampCoverage {
                lamp: tag,
                required: prop_list(props, "crane.required_states"),
                defined: prop_list(props, "crane.states"),
            }),
            Some("limit") => model.limits.push(LimitUse {
                tag,
                cuts: prop_list(props, "crane.cuts"),
            }),
            Some("safety_contact") => {
                let channel = match prop_text(props, "crane.channel").as_deref() {
                    Some("A") => Some(Channel::A),
                    Some("B") => Some(Channel::B),
                    _ => None,
                };
                if let (Some(channel), Some(function), Some(cable)) = (
                    channel,
                    prop_text(props, "crane.function"),
                    prop_text(props, "crane.cable"),
                ) {
                    model.safety_channels.push(SafetyChannel {
                        function,
                        channel,
                        cable,
                        moving: prop_flag(props, "crane.moving").unwrap_or(true),
                        deviation_recorded: prop_flag(props, "crane.deviation").unwrap_or(false),
                    });
                }
            }
            _ => {}
        }
    }
    model.monitored_motors = ptc_monitors;

    model.export = extras.export.clone();
    super::adapter_nets::fill(project, extras, model);
    super::adapter_geometry::fill(project, model);
    motor_supplies(&cx, model);
    hoist_faults(&cx, model);

    if let Some((design_report_present, lists_present)) = extras.documentation {
        model.documentation = Some(documentation(project, design_report_present, lists_present));
    }
    if let Some(standard) = &extras.standard_codes {
        let mut used: Vec<String> = Vec::new();
        for t in project
            .devices()
            .map(|d| &d.tag)
            .chain(project.pages().map(|p| &p.structure))
        {
            for (prefix, levels) in [("=", &t.function), ("+", &t.location)] {
                for l in levels {
                    let code = format!("{prefix}{l}");
                    if !used.contains(&code) {
                        used.push(code);
                    }
                }
            }
        }
        used.sort();
        model.structure = Some(StructureUse {
            standard: standard.clone(),
            table: extras.structure_table.clone(),
            used,
        });
    }
}

/// E01: per motor, the contactors every supply path crosses, with the ways their coils are energised.
fn motor_supplies(cx: &Ctx<'_>, model: &mut Model) {
    for d in cx.project.devices() {
        if cx.kind(d.id).as_deref() != Some("motor") {
            continue;
        }
        let Some(symbols) = cx.drawn.get(&d.id) else {
            continue;
        };
        let mut common: Option<Vec<DeviceId>> = None;
        let mut any_path = false;
        for s in symbols {
            for (i, pin) in s.pins.iter().enumerate() {
                if pin.name.eq_ignore_ascii_case("pe") {
                    continue;
                }
                for path in cx.paths_from_pin(s, i).paths {
                    any_path = true;
                    let here: Vec<DeviceId> = path
                        .into_iter()
                        .filter(|x| cx.kind(*x).as_deref() == Some("contactor"))
                        .collect();
                    common = Some(match common {
                        None => here,
                        Some(c) => c.into_iter().filter(|x| here.contains(x)).collect(),
                    });
                }
            }
        }
        if !any_path {
            continue;
        }
        let mut contactors: Vec<SupplyContactor> = common
            .unwrap_or_default()
            .into_iter()
            .map(|c| SupplyContactor {
                tag: cx.tag(c),
                enable_paths: cx.enable_paths(c),
            })
            .collect();
        contactors.dedup_by(|a, b| a.tag == b.tag);
        model.motor_supplies.push(MotorSupply {
            motor: d.tag.to_string(),
            contactors,
        });
    }
}

/// E02: whether a fault contact sits in every way the up (or down) contactors can be energised.
fn hoist_faults(cx: &Ctx<'_>, model: &mut Model) {
    for f in cx
        .project
        .devices()
        .filter(|d| cx.kind(d.id).as_deref() == Some("fault_contact"))
    {
        let (Some(unit), Some(fault)) = (
            prop_text(&f.properties, "crane.unit"),
            prop_text(&f.properties, "crane.fault"),
        ) else {
            continue;
        };
        let blocks = |direction: &str| -> Option<bool> {
            let paths: Vec<Vec<Vec<String>>> = cx
                .project
                .devices()
                .filter(|c| {
                    cx.kind(c.id).as_deref() == Some("contactor")
                        && prop_text(&c.properties, "crane.unit").as_deref() == Some(unit.as_str())
                        && prop_text(&c.properties, "crane.direction").as_deref() == Some(direction)
                })
                .map(|c| cx.enable_paths(c.id))
                .collect();
            if paths.is_empty() {
                return None;
            }
            let ftag = f.tag.to_string();
            Some(
                paths
                    .iter()
                    .all(|p| !p.is_empty() && p.iter().all(|path| path.contains(&ftag))),
            )
        };
        if let (Some(up), Some(down)) = (blocks("up"), blocks("down")) {
            model.hoist_faults.push(HoistFault {
                hoist: unit,
                fault,
                blocks_hoisting: up,
                blocks_lowering: down,
            });
        }
    }
}

fn documentation(
    project: &Project,
    design_report_present: bool,
    lists_present: bool,
) -> Documentation {
    let mut doc = Documentation {
        design_report_present,
        lists_present,
        ..Documentation::default()
    };
    for p in project.pages() {
        let title = p.title.to_lowercase();
        let name = p.name.to_lowercase();
        if title.contains("open point") || name.contains("open point") {
            doc.open_points_page = true;
        }
        if matches!(p.kind, CorePageKind::Generated { .. }) || title.contains("contents") {
            doc.report_pages.push(p.title.clone());
        }
    }
    doc.generated_stamp_left = project.texts().any(|t| {
        matches!(&t.content, TextContent::Literal { text } if text.to_lowercase().contains("automatically generated"))
    });
    doc
}
