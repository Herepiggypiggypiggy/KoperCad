//! Fills the check [`Model`] from a [`novo_core::Project`].
//!
//! What the project model records directly (pages, devices, symbols, wires, junctions, terminals,
//! cables, parts) is read as it is. Crane facts that have no field of their own are read from
//! device, cable and text properties under the `crane.` prefix (see [`KEYS`]); a missing property
//! means "unknown" and the check says so, it is never replaced by a guess.
//!
//! Filled: the group E facts (traced through the netlist, see `adapter_paths`), the documentation and
//! structure facts when [`Extras`] are given, pages, junctions, interruption points, connection points, wire ends, relays, terminals,
//! plug pins, cable cores, motors, breakers, contactors, inverters, cables, control transformers,
//! tagged devices and parts. Not filled (the groups stay silent for them): the exchange file (group
//! A is run on the generated file), facing points, stacked terminals, displayed tags, crossings,
//! conductor nets and voltages, PE and N continuity, motor windings, coil supply, neutral use, the
//! safety paths of group E and the documentation facts. [`UNFILLED`] lists them.

use std::collections::{BTreeMap, BTreeSet};

use novo_core::{
    DeviceKind, DeviceTag, Endpoint, PageId, PageKind as CorePageKind, Project, SymbolInstance,
    SymbolRole, Value,
};

pub use super::adapter_paths::Extras;
use super::{
    Breaker, Cable, CableCores, CoilLoad, ContactKind, ContactUse, Contactor, ContactorFunction,
    ControlTransformer, CoreUse, DeviceClass, InterruptionPoint, Inverter, Junction, JunctionShape,
    Meets, Model, Motor, Page, PageKind, Pin, PinKind, PlugHalf, PlugPin, Protects, Relay, Role,
    Tagged, TerminalRef, WireEnd,
};

/// Property keys the adapter reads. All on devices unless noted.
pub const KEYS: &[(&str, &str)] = &[
    (
        "crane.kind",
        "motor | breaker | contactor | inverter | transformer | rcd | rcbo",
    ),
    ("crane.unit", "motion unit the device belongs to"),
    ("crane.role", "bridge | crab | hoist (motor)"),
    (
        "crane.fast_a / crane.slow_a",
        "nameplate currents of the windings (motor)",
    ),
    (
        "crane.rpm / crane.ed_percent",
        "nameplate speed and duty (motor)",
    ),
    (
        "crane.symbol_type / crane.nameplate_type",
        "type text on the symbol and on the nameplate (motor)",
    ),
    (
        "crane.rated_a / crane.range_min_a / crane.range_max_a / crane.setting_a",
        "breaker",
    ),
    (
        "crane.shows_setting",
        "the setting is printed on the sheet (breaker)",
    ),
    (
        "crane.protects",
        "unit:NAME | transformer:TAG | load:AMPS (breaker)",
    ),
    ("crane.upstream", "tag of the breaker upstream (breaker)"),
    (
        "crane.ac3_a / crane.function",
        "contactor rating and direction | slow | fast | large | small | line",
    ),
    ("crane.output_a / crane.input_a", "inverter currents"),
    (
        "crane.rated_va / crane.primary_a / crane.coil_loads",
        "control transformer; coil loads as `pull:hold;pull:hold`",
    ),
    (
        "crane.cross_section_mm2 / crane.protected_by",
        "cable (on the cable)",
    ),
    ("crane.half", "plug | socket (connector)"),
    (
        "crane.type_contacts / crane.family_sizes / crane.type_size",
        "relay type data, comma separated",
    ),
    (
        "crane.column / crane.type_text / crane.in_cabinet / crane.control_v",
        "naming and parts facts",
    ),
    (
        "crane.class / crane.switches_neutral / crane.neutral",
        "potential class (supply | control | ...), switch device opens the neutral, neutral use: supply | external | carrier (nets)",
    ),
    (
        "crane.guide or page crane.guides / crane.column_titles / crane.explanation",
        "on texts: height index guide name, ruler titles, explanation block",
    ),
];

/// Model fields the adapter leaves empty.
pub const UNFILLED: &[&str] = &[];

fn text(props: &novo_core::Properties, key: &str) -> Option<String> {
    match props.get(key)? {
        Value::Text(t) if !t.trim().is_empty() => Some(t.trim().to_owned()),
        _ => None,
    }
}

fn number(props: &novo_core::Properties, key: &str) -> Option<f64> {
    match props.get(key)? {
        Value::Float(f) => Some(*f),
        Value::Int(i) => Some(*i as f64),
        Value::Text(t) => t.trim().replace(',', ".").parse().ok(),
        Value::Bool(_) => None,
    }
}

fn flag(props: &novo_core::Properties, key: &str) -> Option<bool> {
    match props.get(key)? {
        Value::Bool(b) => Some(*b),
        Value::Text(t) => match t.trim().to_lowercase().as_str() {
            "true" | "yes" | "1" => Some(true),
            "false" | "no" | "0" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

fn list(props: &novo_core::Properties, key: &str) -> Vec<String> {
    text(props, key)
        .map(|t| {
            t.split(',')
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

fn function_of(tag: &DeviceTag) -> String {
    DeviceTag {
        function: tag.function.clone(),
        ..DeviceTag::default()
    }
    .to_string()
}

fn last_segment(key: &str) -> &str {
    key.rsplit('/').next().unwrap_or(key)
}

/// Reads a project into the model of the crane checks.
pub fn from_project(project: &Project) -> Model {
    from_project_with(project, &Extras::default())
}

/// [`from_project`] with the facts the project does not record.
pub fn from_project_with(project: &Project, extras: &Extras) -> Model {
    let mut model = Model::default();

    // Page numbers: the page name when it is a number, else the position.
    let mut numbers: BTreeMap<PageId, u32> = BTreeMap::new();
    for (i, p) in project.pages().enumerate() {
        let n = p.name.trim().parse::<u32>().unwrap_or(i as u32 + 1);
        numbers.insert(p.id, n);
    }
    let number_of = |id: PageId| numbers.get(&id).copied().unwrap_or(0);

    // Texts carrying page-level facts.
    let mut guides: BTreeMap<PageId, Vec<String>> = BTreeMap::new();
    let mut titles: BTreeSet<PageId> = BTreeSet::new();
    let mut explained: BTreeSet<PageId> = BTreeSet::new();
    for t in project.texts() {
        if let Some(g) = text(&t.properties, "crane.guide") {
            guides.entry(t.page).or_default().push(g);
        }
        if flag(&t.properties, "crane.column_titles") == Some(true) {
            titles.insert(t.page);
        }
        if flag(&t.properties, "crane.explanation") == Some(true) {
            explained.insert(t.page);
        }
    }
    // The same facts kept on the page itself, which draws nothing.
    for p in project.pages() {
        if let Some(all) = text(&p.properties, "crane.guides") {
            guides
                .entry(p.id)
                .or_default()
                .extend(all.split_whitespace().map(str::to_owned));
        }
        if flag(&p.properties, "crane.column_titles") == Some(true) {
            titles.insert(p.id);
        }
    }
    for p in project.pages() {
        model.pages.push(Page {
            number: number_of(p.id),
            title: p.title.clone(),
            kind: match p.kind {
                CorePageKind::Schematic => PageKind::Schematic,
                CorePageKind::Overview => PageKind::Other,
                CorePageKind::Generated { .. } => PageKind::Report,
            },
            function_code: function_of(&p.structure),
            height_guides: guides.remove(&p.id).unwrap_or_default(),
            has_column_titles: titles.contains(&p.id),
            has_explanation: explained.contains(&p.id),
            ..Page::default()
        });
    }

    // Which pins carry a wire, and what is at each wire end.
    let symbols: BTreeMap<_, &SymbolInstance> = project.symbols().map(|s| (s.id, s)).collect();
    let mut wired: BTreeSet<(novo_core::SymbolId, u16)> = BTreeSet::new();
    let mut at_junction: BTreeMap<novo_core::JunctionId, Vec<Meets>> = BTreeMap::new();
    let meets = |e: &Endpoint| match e {
        Endpoint::Pin { symbol, .. } => match symbols.get(symbol).map(|s| &s.role) {
            Some(SymbolRole::Interruption { .. }) => Meets::InterruptionPoint,
            _ => Meets::Symbol,
        },
        Endpoint::Junction { .. } => Meets::Junction,
        Endpoint::Free { .. } => Meets::Nothing,
    };
    for w in project.wires() {
        for (a, b) in [(&w.from, &w.to), (&w.to, &w.from)] {
            if let Endpoint::Pin { symbol, pin } = a {
                wired.insert((*symbol, *pin));
            }
            if let Endpoint::Junction { junction } = a {
                at_junction.entry(*junction).or_default().push(meets(b));
            }
        }
        if matches!(w.from, Endpoint::Free { .. }) || matches!(w.to, Endpoint::Free { .. }) {
            model.wire_ends.push(WireEnd {
                wire: w.number.clone().unwrap_or_else(|| format!("{}", w.id)),
                page: number_of(w.page),
                ends_on_facing_point: false,
            });
        }
    }
    for j in project.junctions() {
        let sides = at_junction.remove(&j.id).unwrap_or_default();
        let (shape, sides) = match sides.len() {
            0 | 1 => (JunctionShape::Corner, {
                let mut s = sides;
                s.resize(2, Meets::Nothing);
                s
            }),
            2 => (JunctionShape::Corner, sides),
            3 => (JunctionShape::Tee, sides),
            _ => (JunctionShape::Cross, sides.into_iter().take(4).collect()),
        };
        model.junctions.push(Junction {
            id: model.junctions.len() as u64 + 1,
            page: number_of(j.page),
            shape,
            sides,
            line_continues: false,
        });
    }

    // Devices.
    let mut by_device: BTreeMap<novo_core::DeviceId, Vec<&SymbolInstance>> = BTreeMap::new();
    for s in project.symbols() {
        match &s.role {
            SymbolRole::Device { device, .. } => by_device.entry(*device).or_default().push(s),
            SymbolRole::Interruption { name } => {
                let parsed = DeviceTag::parse(name).ok();
                let (function, location, short) = match &parsed {
                    Some(t) => (
                        function_of(t),
                        DeviceTag {
                            location: t.location.clone(),
                            ..DeviceTag::default()
                        }
                        .to_string(),
                        t.product.join("."),
                    ),
                    None => (String::new(), String::new(), name.clone()),
                };
                model.interruption_points.push(InterruptionPoint {
                    id: model.interruption_points.len() as u64 + 1,
                    page: number_of(s.page),
                    function,
                    location,
                    name: if short.is_empty() {
                        name.clone()
                    } else {
                        short
                    },
                    connected: (0..s.pins.len()).any(|p| wired.contains(&(s.id, p as u16))),
                });
            }
            _ => {}
        }
    }

    for d in project.devices() {
        let props = &d.properties;
        let tag = d.tag.to_string();
        let unit = text(props, "crane.unit").unwrap_or_default();
        let part = d.parts.iter().filter_map(|p| project.part(*p)).next();
        match text(props, "crane.kind").as_deref() {
            Some("motor") => model.motors.push(Motor {
                tag: tag.clone(),
                unit: unit.clone(),
                role: match text(props, "crane.role").as_deref() {
                    Some("bridge") => Role::Bridge,
                    Some("crab") => Role::Crab,
                    Some("hoist") => Role::Hoist,
                    _ => Role::Other,
                },
                fast_a: number(props, "crane.fast_a"),
                slow_a: number(props, "crane.slow_a"),
                rpm: number(props, "crane.rpm"),
                ed_percent: number(props, "crane.ed_percent"),
                symbol_type: text(props, "crane.symbol_type").unwrap_or_default(),
                nameplate_type: text(props, "crane.nameplate_type").unwrap_or_default(),
            }),
            Some("breaker") => {
                if let Some(rated_a) = number(props, "crane.rated_a") {
                    let range_a = match (
                        number(props, "crane.range_min_a"),
                        number(props, "crane.range_max_a"),
                    ) {
                        (Some(lo), Some(hi)) => Some((lo, hi)),
                        _ => None,
                    };
                    let protects = match text(props, "crane.protects")
                        .as_deref()
                        .and_then(|t| t.split_once(':'))
                    {
                        Some(("unit", u)) => Protects::Unit(u.trim().to_owned()),
                        Some(("transformer", t)) => Protects::Transformer(t.trim().to_owned()),
                        Some(("load", a)) => a
                            .trim()
                            .replace(',', ".")
                            .parse()
                            .map_or(Protects::Unspecified, Protects::Load),
                        _ => Protects::Unspecified,
                    };
                    model.breakers.push(Breaker {
                        tag: tag.clone(),
                        rated_a,
                        range_a,
                        setting_a: number(props, "crane.setting_a"),
                        shows_setting: flag(props, "crane.shows_setting").unwrap_or(false),
                        protects,
                        upstream: text(props, "crane.upstream"),
                    });
                }
            }
            Some("contactor") => {
                let function = match text(props, "crane.function").as_deref() {
                    Some("direction") => Some(ContactorFunction::Direction),
                    Some("slow") => Some(ContactorFunction::Slow),
                    Some("fast") => Some(ContactorFunction::Fast),
                    Some("large") => Some(ContactorFunction::Large),
                    Some("small") => Some(ContactorFunction::Small),
                    Some("line") => Some(ContactorFunction::Line),
                    _ => None,
                };
                if let (Some(function), Some(ac3_a)) = (function, number(props, "crane.ac3_a")) {
                    model.contactors.push(Contactor {
                        tag: tag.clone(),
                        unit: unit.clone(),
                        function,
                        ac3_a,
                    });
                }
            }
            Some("inverter") => {
                if let (Some(output_a), Some(input_a)) = (
                    number(props, "crane.output_a"),
                    number(props, "crane.input_a"),
                ) {
                    model.inverters.push(Inverter {
                        tag: tag.clone(),
                        unit: unit.clone(),
                        output_a,
                        input_a,
                    });
                }
            }
            Some("transformer") => {
                if let (Some(rated_va), Some(primary_rated_a)) = (
                    number(props, "crane.rated_va"),
                    number(props, "crane.primary_a"),
                ) {
                    let coils = text(props, "crane.coil_loads")
                        .map(|t| {
                            t.split(';')
                                .filter_map(|c| {
                                    let (p, h) = c.split_once(':')?;
                                    Some(CoilLoad {
                                        pull_in_va: p.trim().parse().ok()?,
                                        hold_va: h.trim().parse().ok()?,
                                    })
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    model.transformers.push(ControlTransformer {
                        tag: tag.clone(),
                        rated_va,
                        primary_rated_a,
                        coils,
                    });
                }
            }
            _ => {}
        }

        let drawn = by_device.get(&d.id).map(Vec::as_slice).unwrap_or_default();
        let page = drawn.first().map_or(0, |s| number_of(s.page));
        let class = match d.kind {
            DeviceKind::TerminalStrip => DeviceClass::TerminalStrip,
            _ => DeviceClass::Device,
        };
        let letters: String = d
            .tag
            .product
            .first()
            .map(|p| p.chars().take_while(|c| c.is_alphabetic()).collect())
            .unwrap_or_default();
        model.tagged.push(Tagged {
            tag: tag.clone(),
            class,
            letters,
            page,
            column: number(props, "crane.column").map_or(0, |c| c as u32),
            function_code: function_of(&d.tag),
            displayed_tag: None,
            type_text: text(props, "crane.type_text").unwrap_or_default(),
            article: part
                .map(|p| p.order_number.clone())
                .filter(|a| !a.is_empty()),
            in_cabinet: flag(props, "crane.in_cabinet").unwrap_or(d.kind == DeviceKind::General),
            part_type: part
                .map(|p| p.type_number.clone())
                .filter(|a| !a.is_empty()),
            part_preferred: part.and_then(|p| flag(&p.properties, "preferred")),
            part_coil_voltage: part.and_then(|p| number(&p.properties, "coil_voltage_v")),
            control_voltage: number(props, "crane.control_v"),
        });

        // Relay facts from the symbols drawn for the device.
        if d.kind == DeviceKind::General {
            let mut relay = Relay {
                tag: tag.clone(),
                ..Relay::default()
            };
            // A device with a drawn body that is no relay symbol (a breaker with auxiliary contacts,
            // a brake coil) is not a relay: C04 only compares the coil and contacts of relays.
            let mut other_body = false;
            for s in drawn {
                let seg = last_segment(&s.symbol.0);
                let kind = match seg {
                    "no" => Some(ContactKind::No),
                    "nc" => Some(ContactKind::Nc),
                    "co" | "changeover" => Some(ContactKind::Changeover),
                    k if k.starts_with("main") => Some(ContactKind::Main),
                    _ => None,
                };
                // Switch-disconnectors and main switches are operated by hand: no coil to find.
                if s.symbol.0.contains("/switches/")
                    || s.symbol.0.contains("disconnector")
                    || s.symbol.0.contains("main_switch")
                {
                    other_body = true;
                } else if s.symbol.0.contains("coil") {
                    if matches!(seg, "brake" | "valve" | "solenoid" | "magnet" | "clutch") {
                        other_body = true;
                    } else {
                        relay.coil_drawn = true;
                    }
                } else if let Some(kind) = kind {
                    let names: Vec<&str> = s.pins.iter().map(|p| p.name.as_str()).collect();
                    relay.contacts.push(ContactUse {
                        number: names.join("-"),
                        kind,
                    });
                } else {
                    other_body = true;
                }
            }
            if !other_body && (relay.coil_drawn || !relay.contacts.is_empty()) {
                let tc = list(props, "crane.type_contacts");
                relay.type_contacts = (!tc.is_empty()).then_some(tc);
                relay.type_size = number(props, "crane.type_size").map(|n| n as usize);
                relay.family_sizes = list(props, "crane.family_sizes")
                    .iter()
                    .filter_map(|s| s.parse().ok())
                    .collect();
                model.relays.push(relay);
            }
        }

        // Connection points and plug pins.
        for s in drawn {
            for (i, p) in s.pins.iter().enumerate() {
                let is_wired = wired.contains(&(s.id, i as u16));
                if d.kind == DeviceKind::Connector {
                    model.plug_pins.push(PlugPin {
                        plug: tag.clone(),
                        pin: p.name.clone(),
                        half: if text(props, "crane.half").as_deref() == Some("socket") {
                            PlugHalf::Socket
                        } else {
                            PlugHalf::Plug
                        },
                        wired: is_wired,
                    });
                } else if !p.optional {
                    model.pins.push(Pin {
                        owner: tag.clone(),
                        pin: p.name.clone(),
                        kind: PinKind::Device,
                        page: number_of(s.page),
                        wired: is_wired,
                    });
                }
            }
        }
    }

    // Terminals: drawn through terminal symbols.
    let mut terminal_pins: BTreeMap<novo_core::TerminalId, (u32, bool)> = BTreeMap::new();
    for s in project.symbols() {
        if let SymbolRole::Terminal { terminals } = &s.role {
            let any = (0..s.pins.len()).any(|p| wired.contains(&(s.id, p as u16)));
            for t in terminals {
                let e = terminal_pins
                    .entry(*t)
                    .or_insert((number_of(s.page), false));
                e.1 |= any;
            }
        }
    }
    for (i, t) in project.terminals().enumerate() {
        let strip = project
            .device(t.strip)
            .map(|d| d.tag.to_string())
            .unwrap_or_default();
        let (page, used) = terminal_pins.get(&t.id).copied().unwrap_or((0, false));
        model.terminals.push(TerminalRef {
            id: i as u64 + 1,
            strip: strip.clone(),
            number: t.name.clone(),
            page,
        });
        if terminal_pins.contains_key(&t.id) {
            model.pins.push(Pin {
                owner: strip,
                pin: t.name.clone(),
                kind: PinKind::Terminal,
                page,
                wired: used,
            });
        }
    }

    // Cables.
    for c in project.cables() {
        let tag = c.tag.to_string();
        let size = number(&c.properties, "crane.cross_section_mm2");
        model.cable_cores.push(CableCores {
            tag: tag.clone(),
            declared_cores: c.cores.len(),
            cross_section_mm2: size,
            cores: c
                .cores
                .iter()
                .filter(|k| !k.shield)
                .map(|k| CoreUse {
                    name: k.name.clone(),
                    size_mm2: k.cross_section_mm2,
                    used: k.wire.is_some(),
                    use_text: k
                        .wire
                        .and_then(|w| project.wire(w))
                        .map(|w| w.number.clone().unwrap_or_else(|| "wire".to_owned()))
                        .unwrap_or_default(),
                })
                .collect(),
        });
        if let Some(by) = text(&c.properties, "crane.protected_by") {
            model.cables.push(Cable {
                tag,
                cross_section_mm2: size,
                protected_by: Some(by),
            });
        }
    }
    super::adapter_paths::fill(project, extras, &mut model);
    model
}
