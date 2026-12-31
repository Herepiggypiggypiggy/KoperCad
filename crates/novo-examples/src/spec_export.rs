//! The other direction of the spec pipeline: a built project written back as spec files, so a
//! hand-written builder (or a project someone drew) can become `examples/<id>/` and be edited as
//! data from then on (design `docs/examples/PIPELINE.md`).
//!
//! Only what the spec can say is written: library symbols without rotation or mirroring (a feed may
//! be upside down), terminals, interruption points, junctions, wires with their corners and
//! cross-sections, cables with cores and screens, device descriptions, numeric properties and one
//! part per device. Everything else is listed in [`Exported::notes`]; rungs come out as plain
//! elements and wires. The result is meant to be read and tidied by a person, not to be minimal.

use std::collections::{BTreeMap, BTreeSet};

use novo_core::{
    Device, DeviceKind, Endpoint, PotentialKind, Project, Rotation, SymbolInstance, SymbolRole,
    Value,
};
use novo_parts::{Catalog, PartKey};

use crate::spec::{
    ArticleSpec, CabinetFile, CablePartSpec, CableSpec, CardSpec, DeviceSpec, DevicesFile,
    DrawingFile, Element, ExampleFile, PageSpec, PotentialKind as SpecKind, PotentialSpec, SCHEMA,
    StripSpec, WireSpec, WiringFile,
};

/// The five spec files as text, and what could not be written.
#[derive(Debug, Clone)]
pub struct Exported {
    pub example: String,
    pub devices: String,
    pub drawing: String,
    pub wiring: String,
    pub cabinet: String,
    /// Things the spec cannot hold, one per line (dropped, or written as the nearest thing).
    pub notes: Vec<String>,
}

fn page_name(project: &Project, id: novo_core::PageId) -> String {
    project
        .get::<novo_core::Page>(id)
        .map_or_else(String::new, |p| p.name.clone())
}

fn num(v: &Value) -> Option<f64> {
    match v {
        Value::Float(f) => Some(*f),
        Value::Int(i) => Some(*i as f64),
        _ => None,
    }
}

/// Writes `project` as spec files with the given example id.
pub fn export(project: &Project, id: &str) -> Exported {
    let mut notes = Vec::new();
    let library = novo_symbols::Library::builtin().expect("the built-in library loads");
    let info = project.info();
    let first_structure = project
        .pages()
        .next()
        .map(|p| p.structure.to_string())
        .unwrap_or_default();
    let (plant, cabinet) = match first_structure.find('+') {
        Some(i) => (
            first_structure[..i].to_owned(),
            first_structure[i..].to_owned(),
        ),
        None => (first_structure.clone(), "+CAB".into()),
    };

    let mut potentials = Vec::new();
    for p in project.potentials() {
        let kind = match p.kind {
            PotentialKind::Line => SpecKind::Line,
            PotentialKind::Neutral => SpecKind::Neutral,
            PotentialKind::ProtectiveEarth => SpecKind::ProtectiveEarth,
            PotentialKind::DcPositive => SpecKind::DcPositive,
            PotentialKind::DcNegative => SpecKind::DcNegative,
            PotentialKind::Signal => SpecKind::Signal,
            PotentialKind::Pen => {
                notes.push(format!(
                    "potential {} is PEN: written as protective earth",
                    p.name
                ));
                SpecKind::ProtectiveEarth
            }
        };
        potentials.push(PotentialSpec {
            name: p.name.clone(),
            kind,
        });
    }
    let pages: Vec<PageSpec> = project
        .pages()
        .map(|p| PageSpec {
            properties: p
                .properties
                .iter()
                .filter(|(k, _)| k.starts_with("crane."))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
            name: p.name.clone(),
            title: p.title.clone(),
            structure: p.structure.to_string(),
        })
        .collect();

    // Strips and their block counts.
    let mut strip_tags: BTreeMap<novo_core::DeviceId, String> = BTreeMap::new();
    let mut strip_blocks: BTreeMap<String, usize> = BTreeMap::new();
    for d in project
        .devices()
        .filter(|d| d.kind == DeviceKind::TerminalStrip)
    {
        strip_tags.insert(d.id, d.tag.to_string());
        // Spare blocks count too: the strip is as wide as the example made it.
        let spare = d
            .properties
            .get("width_mm")
            .and_then(num)
            .map_or(0, |w| ((w - 4.4) / 5.2).round().max(0.0) as usize);
        strip_blocks.insert(d.tag.to_string(), spare);
    }
    for t in project.terminals() {
        if let Some(tag) = strip_tags.get(&t.strip) {
            *strip_blocks.entry(tag.clone()).or_default() += 1;
        }
    }
    // The terminals were added on top of the width-derived count: take the larger of the two.
    for d in project
        .devices()
        .filter(|d| d.kind == DeviceKind::TerminalStrip)
    {
        let n = project
            .terminals()
            .filter(|t| strip_tags.get(&t.strip) == Some(&d.tag.to_string()))
            .count();
        let spare = d
            .properties
            .get("width_mm")
            .and_then(num)
            .map_or(0, |w| ((w - 4.4) / 5.2).round().max(0.0) as usize);
        strip_blocks.insert(d.tag.to_string(), if spare > 0 { spare } else { n });
    }
    let strips: Vec<StripSpec> = strip_blocks
        .into_iter()
        .map(|(tag, blocks)| {
            let conductor_mm2 = strip_tags
                .iter()
                .find(|(_, t)| **t == tag)
                .and_then(|(id, _)| project.device(*id))
                .and_then(|d| {
                    let key = novo_terminals::strip_part_key(novo_core::TerminalKind::Feedthrough);
                    match d.properties.get(&key) {
                        Some(Value::Int(part)) => project
                            .parts()
                            .find(|p| i64::try_from(p.id.0).ok() == Some(*part)),
                        _ => None,
                    }
                })
                .and_then(|p| {
                    novo_parts::TERMINAL_SIZES
                        .iter()
                        .find(|s| s.feed_through == p.order_number)
                })
                .filter(|s| s.nominal_mm2 > 2.5)
                .map(|s| s.nominal_mm2);
            StripSpec {
                tag,
                blocks,
                conductor_mm2,
                direct: false,
            }
        })
        .collect();

    // PLC cards: a Plc device whose part carries the channel layout.
    let mut card_specs = Vec::new();
    let mut card_tags: BTreeMap<novo_core::DeviceId, String> = BTreeMap::new();
    for d in project.devices().filter(|d| d.kind == DeviceKind::Plc) {
        let Some(part) = d
            .parts
            .first()
            .and_then(|p| project.get::<novo_core::Part>(*p))
        else {
            continue;
        };
        let Some(channels) = part
            .properties
            .get(novo_plc::card::CHANNELS)
            .and_then(|v| match v {
                Value::Text(t) => Some(t.clone()),
                _ => None,
            })
        else {
            continue;
        };
        let station = match d.properties.get(novo_plc::card::STATION) {
            Some(Value::Text(t)) => t.clone(),
            _ => String::new(),
        };
        let slot = match d.properties.get(novo_plc::card::SLOT) {
            Some(Value::Int(i)) => u16::try_from(*i).ok(),
            _ => None,
        };
        card_tags.insert(d.id, d.tag.to_string());
        // A card of a named station keeps its addresses: they need not start at zero there.
        let start = |space| match d.properties.get(novo_plc::card::start_key(space)) {
            Some(Value::Int(i)) if !station.is_empty() => u32::try_from(*i).ok(),
            _ => None,
        };
        let (start_input, start_output) = (
            start(novo_plc::Space::Input),
            start(novo_plc::Space::Output),
        );
        card_specs.push(CardSpec {
            tag: d.tag.to_string(),
            description: d.description.clone(),
            channels,
            order: part.order_number.clone(),
            part_description: part.description.clone(),
            loss_w: part
                .properties
                .get("power_loss_w")
                .and_then(num)
                .unwrap_or(0.0),
            station,
            slot,
            start_input,
            start_output,
        });
    }

    // Elements.
    let key = |s: &SymbolInstance| s.symbol.0.clone();
    let mut elements = Vec::new();
    let mut symbol_ids: BTreeMap<novo_core::SymbolId, String> = BTreeMap::new();
    for pg in project.pages() {
        let page = pg.name.clone();
        let mut symbols: Vec<&SymbolInstance> = project
            .all::<SymbolInstance>()
            .filter(|s| s.page == pg.id)
            .collect();
        symbols.sort_by_key(|s| s.id);
        for s in symbols {
            let el_id = format!("s{}", s.id.raw());
            symbol_ids.insert(s.id, el_id.clone());
            let o = s.placement.origin;
            let plain = s.placement.rotation == Rotation::R0 && !s.placement.mirrored;
            let flipped = s.placement.rotation == Rotation::R180 && !s.placement.mirrored;
            match &s.role {
                SymbolRole::PotentialFeed { potential } => {
                    let name = project
                        .get::<novo_core::Potential>(*potential)
                        .map_or_else(String::new, |p| p.name.clone());
                    if !(plain || flipped) {
                        notes.push(format!(
                            "feed {el_id} on page {page} is rotated: written upright"
                        ));
                    }
                    elements.push(Element::Feed {
                        page: page.clone(),
                        id: el_id,
                        potential: name,
                        at: [o.x, if flipped { o.y - 8.0 } else { o.y }],
                        down: flipped,
                        pe: key(s).ends_with("potential_feed_pe"),
                    });
                }
                SymbolRole::Terminal { terminals } => {
                    let t = terminals
                        .first()
                        .and_then(|t| project.get::<novo_core::Terminal>(*t));
                    let (strip, name) = t.map_or((String::new(), String::new()), |t| {
                        (
                            strip_tags.get(&t.strip).cloned().unwrap_or_default(),
                            t.name.clone(),
                        )
                    });
                    if terminals.len() > 1 {
                        notes.push(format!(
                            "terminal {el_id} has several levels: only the first is written"
                        ));
                    }
                    elements.push(Element::Terminal {
                        page: page.clone(),
                        id: el_id,
                        strip,
                        name,
                        symbol: key(s)
                            .strip_prefix("iec/terminals/")
                            .unwrap_or("terminal")
                            .to_owned(),
                        at: [o.x, o.y],
                        part: None,
                    });
                }
                SymbolRole::Interruption { name } => {
                    elements.push(Element::Interruption {
                        page: page.clone(),
                        id: el_id,
                        name: name.clone(),
                        at: [o.x, o.y],
                        leaves_down: flipped,
                    });
                }
                SymbolRole::Device { device, .. }
                    if card_tags.contains_key(device)
                        && s.properties.contains_key(novo_plc::card::CHANNEL) =>
                {
                    let channel = match s.properties.get(novo_plc::card::CHANNEL) {
                        Some(Value::Text(t)) => t.clone(),
                        _ => String::new(),
                    };
                    if s.placement.mirrored {
                        notes.push(format!("channel {el_id} is mirrored: written unmirrored"));
                    }
                    elements.push(Element::Channel {
                        page: page.clone(),
                        id: el_id,
                        card: card_tags[device].clone(),
                        channel,
                        symbol: key(s),
                        at: [o.x, o.y],
                        rotation: match s.placement.rotation {
                            Rotation::R0 => 0,
                            Rotation::R90 => 90,
                            Rotation::R180 => 180,
                            Rotation::R270 => 270,
                        },
                        signal: match s.properties.get(novo_plc::card::SIGNAL) {
                            Some(Value::Text(t)) => t.clone(),
                            _ => String::new(),
                        },
                        labelled: s.properties.contains_key(novo_plc::card::ADDRESS_TEXT),
                    });
                }
                role => {
                    if !plain {
                        notes.push(format!(
                            "symbol {el_id} ({}) on page {page} is rotated or mirrored: written upright",
                            key(s)
                        ));
                    }
                    let tag = match role {
                        SymbolRole::Device { device, .. } => project
                            .device(*device)
                            .map_or_else(String::new, |d| d.tag.to_string()),
                        _ => String::new(),
                    };
                    // A further function of a device whose library symbol would be a main function:
                    // written with its pin names, so the builder places it the same way.
                    let further = matches!(role, SymbolRole::Device { main: false, .. })
                        && library.get(&key(s)).is_some_and(|sym| {
                            matches!(
                                novo_wiring::catalog::classify(sym),
                                novo_wiring::catalog::SymbolClass::Main { .. }
                            )
                        });
                    // Contacts keep their numbers: auto numbering (13-14, then 23-24) goes by
                    // drawing order, which the files do not keep.
                    let contact = key(s).starts_with("iec/contacts/");
                    elements.push(Element::Symbol {
                        page: page.clone(),
                        id: el_id,
                        symbol: key(s),
                        at: [o.x, o.y],
                        tag,
                        pins: if further || contact {
                            s.pins.iter().map(|p| p.name.clone()).collect()
                        } else {
                            Vec::new()
                        },
                        channel: symbol_text(project, s, novo_plc::card::CHANNEL),
                        signal: symbol_text(project, s, novo_plc::card::SIGNAL),
                        optional_pins: s
                            .pins
                            .iter()
                            .filter(|p| p.optional)
                            .map(|p| p.name.clone())
                            .collect(),
                        pass: Vec::new(),
                    });
                }
            }
        }
        let mut junctions: Vec<_> = project.junctions().filter(|j| j.page == pg.id).collect();
        junctions.sort_by_key(|j| j.id);
        for j in junctions {
            elements.push(Element::Junction {
                page: page.clone(),
                id: format!("j{}", j.id.raw()),
                at: [j.position.x, j.position.y],
            });
        }
    }

    // Wires.
    let end = |e: Endpoint, notes: &mut Vec<String>| -> String {
        match e {
            Endpoint::Pin { symbol, pin } => {
                let name = symbol_ids.get(&symbol).cloned().unwrap_or_default();
                let inst = project.get::<SymbolInstance>(symbol);
                let pin_name =
                    inst.and_then(|i| i.pins.get(usize::from(pin)).map(|p| p.name.clone()));
                let unique = inst.is_some_and(|i| {
                    pin_name
                        .as_ref()
                        .is_some_and(|n| i.pins.iter().filter(|p| &p.name == n).count() == 1)
                });
                match pin_name {
                    Some(n) if unique && !n.is_empty() && !n.contains(':') => format!("{name}:{n}"),
                    _ => format!("{name}:#{pin}"),
                }
            }
            Endpoint::Junction { junction } => format!("j{}", junction.raw()),
            _ => {
                notes.push("a wire has an open end: written to nothing".into());
                String::new()
            }
        }
    };
    let mut wires = Vec::new();
    let mut wire_cable: BTreeMap<novo_core::WireId, String> = BTreeMap::new();
    let mut cable_specs = Vec::new();
    let mut cables: Vec<_> = project.cables().collect();
    cables.sort_by_key(|c| c.id);
    for c in &cables {
        for core in &c.cores {
            if let Some(w) = core.wire {
                wire_cable.insert(w, c.tag.to_string());
            }
        }
    }
    let mut all_wires: Vec<_> = project.wires().collect();
    all_wires.sort_by_key(|w| w.id);
    let mut order: BTreeMap<String, Vec<(novo_core::WireId, String, bool)>> = BTreeMap::new();
    for w in &all_wires {
        wires.push(WireSpec {
            page: page_name(project, w.page),
            from: end(w.from, &mut notes),
            to: end(w.to, &mut notes),
            mm2: w.cross_section_mm2,
            via: w.route.iter().map(|p| [p.x, p.y]).collect(),
            cable: wire_cable.get(&w.id).cloned(),
            potential: w.potential.and_then(|id| {
                project
                    .get::<novo_core::Potential>(id)
                    .map(|p| p.name.to_string())
            }),
        });
        if let Some(c) = wire_cable.get(&w.id) {
            for cable in cables.iter().filter(|k| k.tag.to_string() == *c) {
                if let Some(core) = cable.cores.iter().find(|k| k.wire == Some(w.id)) {
                    order.entry(c.clone()).or_default().push((
                        w.id,
                        core.name.clone(),
                        core.shield,
                    ));
                }
            }
        }
    }
    for c in &cables {
        let tag = c.tag.to_string();
        let cores = order.remove(&tag).unwrap_or_default();
        let unassigned = c.cores.iter().filter(|k| k.wire.is_none()).count();
        if unassigned > 0 {
            notes.push(format!(
                "cable {tag}: {unassigned} cores carry no wire and are not written"
            ));
        }
        cable_specs.push(CableSpec {
            tag,
            mm2: c
                .cores
                .iter()
                .find_map(|k| k.cross_section_mm2)
                .unwrap_or(0.75),
            length_m: c.length_m.unwrap_or(0.0),
            description: c.description.clone(),
            shields: cores.iter().filter(|c| c.2).map(|c| c.1.clone()).collect(),
            cores: cores.into_iter().map(|c| c.1).collect(),
        });
    }

    // Devices, parts and articles.
    let catalog = Catalog::starter();
    let mut articles: BTreeMap<String, ArticleSpec> = BTreeMap::new();
    let mut article_of = |project: &Project, part: novo_core::PartId, notes: &mut Vec<String>| {
        let p = project.get::<novo_core::Part>(part)?;
        let known = catalog
            .get(&PartKey::new(&p.manufacturer, &p.order_number))
            .is_some();
        if known {
            return Some((None, Some([p.manufacturer.clone(), p.order_number.clone()])));
        }
        let get = |k: &str| p.properties.get(k).and_then(num).unwrap_or(0.0);
        let reserved = [
            "width_mm",
            "height_mm",
            "depth_mm",
            "power_loss_w",
            "max_ambient_c",
            novo_thermal::bridge::LOSS_SOURCE_PROPERTY,
        ];
        articles.entry(p.order_number.clone()).or_insert_with(|| {
            notes.push(format!(
                "part {} {} is not in the starter catalogue: written as a generic article",
                p.manufacturer, p.order_number
            ));
            ArticleSpec {
                id: p.order_number.clone(),
                description: p.description.clone(),
                size: [get("width_mm"), get("height_mm"), get("depth_mm")],
                loss_w: get("power_loss_w"),
                props: p
                    .properties
                    .iter()
                    .filter(|(k, _)| !reserved.contains(&k.as_str()))
                    .filter_map(|(k, v)| num(v).map(|n| (k.clone(), n)))
                    .collect(),
                text_props: p
                    .properties
                    .iter()
                    .filter(|(k, _)| k.starts_with("plc."))
                    .filter_map(|(k, v)| match v {
                        novo_core::Value::Text(t) => Some((k.clone(), t.clone())),
                        _ => None,
                    })
                    .collect(),
                generic: true,
                reason: "exported from a built project: replace with a catalogue part".into(),
            }
        });
        Some((Some(p.order_number.clone()), None))
    };
    let mut devices = Vec::new();
    let mut tags_seen = BTreeSet::new();
    let mut all_devices: Vec<&Device> = project
        .devices()
        .filter(|d| d.kind != DeviceKind::TerminalStrip && !card_tags.contains_key(&d.id))
        .collect();
    all_devices.sort_by_key(|d| d.id);
    for d in all_devices {
        if !tags_seen.insert(d.tag.to_string()) {
            continue;
        }
        let part = d
            .parts
            .first()
            .and_then(|p| article_of(project, *p, &mut notes));
        let (article, catalog_part) = part.unzip();
        devices.push(DeviceSpec {
            tag: d.tag.to_string(),
            description: d.description.clone(),
            props: d
                .properties
                .iter()
                .filter(|(k, _)| !k.starts_with("plc."))
                .filter_map(|(k, v)| num(v).map(|n| (k.clone(), n)))
                .collect(),
            text_props: d
                .properties
                .iter()
                .filter_map(|(k, v)| match v {
                    novo_core::Value::Text(t) => Some((k.clone(), t.clone())),
                    _ => None,
                })
                .collect(),
            flag_props: d
                .properties
                .iter()
                .filter_map(|(k, v)| match v {
                    novo_core::Value::Bool(b) => Some((k.clone(), *b)),
                    _ => None,
                })
                .collect(),
            article: article.flatten(),
            catalog: catalog_part.flatten(),
            plc: (d.kind == novo_core::DeviceKind::Plc).then(|| plc_card(&d.properties)),
            connector: d.kind == novo_core::DeviceKind::Connector,
        });
    }
    let mut cable_parts = Vec::new();
    for c in &cables {
        if let Some(part) = c.part
            && let Some((article, catalog)) = article_of(project, part, &mut notes)
        {
            cable_parts.push(CablePartSpec {
                tag: c.tag.to_string(),
                article,
                catalog,
            });
        }
    }

    let example = ExampleFile {
        schema: SCHEMA,
        id: id.to_owned(),
        name: info.name.clone(),
        description: info.description.clone(),
        plant,
        cabinet,
        supply_v: info
            .properties
            .get(novo_checks::calc_view::inputs::SUPPLY_VOLTAGE_V)
            .and_then(num)
            .unwrap_or(400.0),
        short_circuit_ka: info
            .properties
            .get(novo_checks::standards::keys::SUPPLY_SHORT_CIRCUIT_KA)
            .and_then(num)
            .unwrap_or(10.0),
        default_mm2: None,
        potentials,
        continues: novo_sim::same::statements(project)
            .into_iter()
            .filter(|s| s.holds.is_ok())
            .filter_map(|s| {
                let (name, earlier) = (project.potential(s.name)?, project.potential(s.earlier)?);
                Some((name.name.clone(), earlier.name.clone()))
            })
            .collect(),
        pages,
        strips,
        safety_functions: novo_checks::safety::functions(project),
        properties: info
            .properties
            .iter()
            .filter(|(k, _)| {
                ![
                    novo_checks::calc_view::inputs::SUPPLY_VOLTAGE_V,
                    novo_checks::standards::keys::SUPPLY_SHORT_CIRCUIT_KA,
                    novo_checks::safety::FUNCTIONS_KEY,
                ]
                .contains(&k.as_str())
            })
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
        reports: false,
        split_fanouts: false,
        route_detours: false,
        addon_blocks: info
            .addon_data
            .addons()
            .flat_map(|a| {
                info.addon_data
                    .blocks(a)
                    .map(|(b, blk)| crate::spec::AddonBlockSpec {
                        addon: a.to_owned(),
                        block: b.to_owned(),
                        format: blk.format,
                        text: blk.text.clone(),
                    })
            })
            .collect(),
    };
    let text =
        |r: Result<String, toml::ser::Error>| tidy(&r.unwrap_or_else(|e| format!("# {e}\n")));
    Exported {
        example: text(toml::to_string(&example)),
        devices: text(toml::to_string(&DevicesFile {
            articles: articles.into_values().collect(),
            devices,
            cable_parts,
            cards: card_specs,
        })),
        drawing: text(toml::to_string(&DrawingFile {
            elements,
            rungs: Vec::new(),
            blocks: Vec::new(),
        })),
        wiring: text(toml::to_string(&WiringFile {
            wires,
            cables: cable_specs,
        })),
        cabinet: text(toml::to_string(&CabinetFile::default())),
        notes,
    }
}

/// Takes the empty defaults the serializer writes out of the text, so the files read like the ones
/// written by hand.
fn tidy(text: &str) -> String {
    let mut out = String::new();
    let lines: Vec<&str> = text.lines().collect();
    for (i, line) in lines.iter().enumerate() {
        let empty_default = matches!(
            *line,
            "via = []"
                | "auto_entries = false"
                | "down = false"
                | "pe = false"
                | "leaves_down = false"
                | "rung = []"
                | "block = []"
                | "article = []"
                | "cable_part = []"
                | "shields = []"
        );
        // `[device.props]` with nothing under it.
        let empty_table = *line == "[device.props]"
            && lines
                .get(i + 1)
                .is_none_or(|n| n.is_empty() || n.starts_with('['));
        if !empty_default && !empty_table {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// A text property of a symbol, or empty.
fn symbol_text(project: &Project, symbol: &SymbolInstance, key: &str) -> String {
    let _ = project;
    match symbol.properties.get(key) {
        Some(novo_core::Value::Text(t)) => t.clone(),
        _ => String::new(),
    }
}

/// The card data of a PLC device.
fn plc_card(p: &novo_core::Properties) -> crate::spec::PlcCardSpec {
    use novo_plc::card as c;
    let int = |k: &str| match p.get(k) {
        Some(novo_core::Value::Int(n)) => Some(*n),
        _ => None,
    };
    let text = |k: &str| match p.get(k) {
        Some(novo_core::Value::Text(t)) => Some(t.clone()),
        _ => None,
    };
    crate::spec::PlcCardSpec {
        station: text(c::STATION).unwrap_or_default(),
        slot: int(c::SLOT),
        start_i: int(c::START_INPUT),
        start_q: int(c::START_OUTPUT),
        channels: text(c::CHANNELS),
    }
}
