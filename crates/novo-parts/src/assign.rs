//! Device-to-part assignment, as commands.
//!
//! Everything here returns a [`Command`] instead of editing the project, so
//! the caller runs it through `Document::execute` and the whole assignment
//! (copying the catalog part into the project and assigning it to every
//! selected device) is one undo step. Scripts (WS-28) and the AI assistant
//! (WS-23) use the same functions.

use novo_core::{
    AnyId, Cable, CableCore, CableId, Command, Device, DeviceId, DeviceKind, Part, PartId, Project,
    Record, Terminal, TerminalId, TerminalKind, Value,
};

use crate::catalog::{Catalog, CatalogPart, PartKey};
use crate::fit::{DeviceNeed, Fit, PartFacts, Role, fit};
use crate::rating::Sizing;
use std::collections::{BTreeMap, HashMap};

/// How a part is assigned to a device that may already have parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AssignMode {
    /// The part becomes the device's only part (the usual case: picking the
    /// contactor for `-K1`).
    #[default]
    Replace,
    /// The part is added next to the existing ones (an auxiliary contact
    /// block on a contactor).
    Add,
}

/// The project part equal to a catalog part (same manufacturer and order
/// number), if the project already has one.
pub fn find_project_part(project: &Project, key: &PartKey) -> Option<PartId> {
    project
        .parts()
        .find(|p| &PartKey::of_model(p) == key)
        .map(|p| p.id)
}

/// Every project part record of the article with this key: a project can hold several.
fn project_parts(project: &Project, key: &PartKey) -> Vec<PartId> {
    project
        .parts()
        .filter(|p| &PartKey::of_model(p) == key)
        .map(|p| p.id)
        .collect()
}

/// Allocates project parts for a batch of commands. Ids handed out by
/// `Insert` must be unused, so a batch that inserts several parts counts
/// them up from the project's next id.
pub(crate) struct PartAllocator<'a> {
    project: &'a Project,
    next: u64,
    added: Vec<(PartKey, PartId)>,
}

impl<'a> PartAllocator<'a> {
    pub(crate) fn new(project: &'a Project) -> Self {
        PartAllocator {
            project,
            next: project.next_id(),
            added: Vec::new(),
        }
    }

    /// The project part for `part`, inserting a copy (via `commands`) if the
    /// project does not have one yet.
    pub(crate) fn part_id(&mut self, part: &CatalogPart, commands: &mut Vec<Command>) -> PartId {
        let key = part.key();
        if let Some(id) = find_project_part(self.project, &key) {
            return id;
        }
        if let Some((_, id)) = self.added.iter().find(|(k, _)| *k == key) {
            return *id;
        }
        let id = PartId::from(self.next);
        self.next += 1;
        commands.push(Command::Insert {
            record: Record::Part(part.to_model(id)),
        });
        self.added.push((key, id));
        id
    }
}

/// Assigns a catalog part to devices as one command (one undo step).
///
/// The part is copied into the project once, or reused if the project
/// already has it. Returns `None` if there is nothing to change.
///
/// A terminal block ([`is_terminal_block`]) given to a terminal strip becomes the
/// strip's part for the terminal kind it suits ([`terminal_kind_of`]), so
/// every terminal of that kind is built with it and the bill of materials
/// orders one per terminal. It never lands in the strip device's own part
/// list, which is for end plates and accessories.
pub fn assign_part(
    project: &Project,
    devices: &[DeviceId],
    part: &CatalogPart,
    mode: AssignMode,
) -> Option<Command> {
    let mut commands = Vec::new();
    let mut parts = PartAllocator::new(project);
    let part_id = parts.part_id(part, &mut commands);
    let mut changed = 0;
    for &device in devices {
        let Some(current) = project.device(device) else {
            continue;
        };
        if current.kind == DeviceKind::TerminalStrip && is_terminal_block(part) {
            let kind = terminal_kind_of(part);
            if novo_terminals::strip_style(project, device, kind).part != Some(part_id) {
                commands.push(Command::SetProperty {
                    target: device.into(),
                    key: novo_terminals::strip_part_key(kind),
                    value: Some(Value::Int(
                        i64::try_from(part_id.raw()).expect("part ids fit in i64"),
                    )),
                });
                changed += 1;
            }
            continue;
        }
        let mut next = current.clone();
        match mode {
            AssignMode::Replace => next.parts = vec![part_id],
            AssignMode::Add => {
                if !next.parts.contains(&part_id) {
                    next.parts.push(part_id);
                }
            }
        }
        if next != *current {
            commands.push(Command::Replace {
                record: Record::Device(next),
            });
            changed += 1;
        }
    }
    if changed == 0 {
        return None;
    }
    Some(Command::Batch {
        label: format!("Assign {part} to {}", count(changed, "device")),
        commands,
    })
}

/// How much of the project carries the part with one key.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Users {
    pub devices: usize,
    pub cables: usize,
    pub terminals: usize,
    /// Strip styles that name it (a style can stand with no terminal of its kind yet).
    pub styles: usize,
}

impl Users {
    pub fn any(self) -> bool {
        self != Users::default()
    }

    /// "2 devices and 6 terminals", or `None` when nothing carries the part.
    pub fn words(self) -> Option<String> {
        let mut said: Vec<String> = [
            (self.devices, "device"),
            (self.cables, "cable"),
            (self.terminals, "terminal"),
        ]
        .into_iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, what)| count(n, what))
        .collect();
        if said.is_empty() && self.styles > 0 {
            said.push(count(self.styles, "strip style"));
        }
        let last = said.pop()?;
        Some(if said.is_empty() {
            last
        } else {
            format!("{} and {last}", said.join(", "))
        })
    }
}

/// What carries the part with this key.
pub fn users_of(project: &Project, key: &PartKey) -> Users {
    let ids = project_parts(project, key);
    if ids.is_empty() {
        return Users::default();
    }
    Users {
        devices: project
            .devices()
            .filter(|d| d.parts.iter().any(|p| ids.contains(p)))
            .count(),
        cables: project
            .cables()
            .filter(|c| c.part.is_some_and(|p| ids.contains(&p)))
            .count(),
        terminals: project
            .terminals()
            .filter(|t| {
                novo_terminals::terminal_part(project, t.id).is_some_and(|p| ids.contains(&p))
            })
            .count(),
        styles: strip_styles(project)
            .iter()
            .filter(|s| ids.contains(&s.2))
            .count(),
    }
}

/// Puts `part` where the part with `old` is, as one undo step: on every device, cable and
/// terminal that has it and in every strip style that names it. Devices keep their other
/// parts. `None` when nothing has `old`.
pub fn swap_part(project: &Project, old: &PartKey, part: &CatalogPart) -> Option<Command> {
    let old_ids = project_parts(project, old);
    if old_ids.is_empty() {
        return None;
    }
    let mut commands = Vec::new();
    let new_id = PartAllocator::new(project).part_id(part, &mut commands);
    if old_ids.contains(&new_id) {
        return None;
    }
    let added = commands.len();
    let styles = strip_styles(project);
    let as_value = i64::try_from(new_id.raw()).unwrap_or(i64::MAX);
    for device in project.devices() {
        let mut next = device.clone();
        for id in &mut next.parts {
            if old_ids.contains(id) {
                *id = new_id;
            }
        }
        for (_, kind, _) in styles
            .iter()
            .filter(|s| s.0 == device.id && old_ids.contains(&s.2))
        {
            next.properties
                .insert(novo_terminals::strip_part_key(*kind), Value::Int(as_value));
        }
        // A device that already carried the new part must not list it twice.
        if let Some(first) = next.parts.iter().position(|id| *id == new_id)
            && device.parts.iter().any(|id| old_ids.contains(id))
        {
            let mut at = 0;
            next.parts.retain(|id| {
                let keep = at <= first || *id != new_id;
                at += 1;
                keep
            });
        }
        if next != *device {
            commands.push(Command::Replace {
                record: Record::Device(next),
            });
        }
    }
    for cable in project
        .cables()
        .filter(|c| c.part.is_some_and(|p| old_ids.contains(&p)))
    {
        let mut next = cable.clone();
        next.part = Some(new_id);
        commands.push(Command::Replace {
            record: Record::Cable(next),
        });
    }
    for terminal in project
        .terminals()
        .filter(|t| t.part.is_some_and(|p| old_ids.contains(&p)))
    {
        let mut next = terminal.clone();
        next.part = Some(new_id);
        commands.push(Command::Replace {
            record: Record::Terminal(next),
        });
    }
    (commands.len() > added).then(|| Command::Batch {
        label: "Replace a part".to_owned(),
        commands,
    })
}

/// Whether a catalog part is a terminal block: letter code `X` and
/// connection points (`connections` in its technical data). End covers,
/// end brackets, markers and other strip accessories are coded `X` too but
/// connect nothing, so they stay in the strip device's own part list.
///
/// A catalog pasted without a `connections` column says nothing either
/// way; such a part is a terminal block unless its description or keywords
/// name an accessory ("end cover", "end bracket", "marker", ...) before any
/// "with" or "for", so "terminal block with marker groove" stays a block.
/// `connections` of 0 in any form (`0`, `0,0`, text "0") is an accessory.
pub fn is_terminal_block(part: &CatalogPart) -> bool {
    if !part.fits("X") {
        return false;
    }
    match part.data.get("connections") {
        Some(Value::Int(n)) => *n != 0,
        Some(Value::Float(f)) => *f != 0.0,
        Some(Value::Text(t)) if t.trim().is_empty() => !names_an_accessory(part),
        Some(Value::Text(t)) => crate::sheet::parse_number(t) != Some(0.0),
        Some(_) => true,
        None => !names_an_accessory(part),
    }
}

/// Words that mark a strip accessory rather than a terminal block.
const ACCESSORY_WORDS: &[&str] = &[
    "cover", "bracket", "plate", "stop", "marker", "marking", "bridge", "jumper",
];

fn names_an_accessory(part: &CatalogPart) -> bool {
    let head_names_one = |text: &str| {
        let text = text.to_lowercase();
        words(&text)
            .take_while(|w| !QUALIFIER_WORDS.contains(w))
            .any(|w| ACCESSORY_WORDS.contains(&w))
    };
    let head = part.description.split([',', ';', '(']).next().unwrap_or("");
    head_names_one(head) || part.keywords.iter().any(|k| head_names_one(k))
}

/// Words after which a description lists features rather than naming the
/// part: "terminal block with marker groove" is a block, "end cover for
/// UT 2,5" a cover.
const QUALIFIER_WORDS: &[&str] = &["with", "for", "mit", "für", "fur", "met", "voor"];

/// The terminal kind a terminal block is for: a protective conductor block
/// is for PE terminals, any other block for feed-through terminals.
///
/// A block is a PE block when its type number has `PE` as a word or a
/// one-letter prefix to it (`UT 2,5-PE`, Weidmüller `WPE 2.5`), or its
/// description or keywords name it (`PE`, protective) before any "with"
/// or "for", or say green-yellow or earth conductor (WAGO `2002-1207`, "gn/ye").
pub fn terminal_kind_of(part: &CatalogPart) -> TerminalKind {
    let type_number = part.type_number.to_lowercase();
    let pe_type = words(&type_number).any(|w| {
        w == "pe" || (w.len() == 3 && w.ends_with("pe") && w.chars().all(char::is_alphabetic))
    });
    // PE words name the block only in the description's head, before a
    // comma or "with"/"for" ("terminal block with protective cover" is not
    // a PE block); the colour counts anywhere.
    let says_pe = |text: &str| {
        let text = text.to_lowercase();
        let head = text.split([',', ';', '(']).next().unwrap_or("");
        words(head)
            .take_while(|w| !QUALIFIER_WORDS.contains(w))
            .any(|w| PE_WORDS.contains(&w))
            || PE_PHRASES.iter().any(|p| text.contains(p))
    };
    if pe_type || says_pe(&part.description) || part.keywords.iter().any(|k| says_pe(k)) {
        TerminalKind::ProtectiveEarth
    } else {
        TerminalKind::Feedthrough
    }
}

/// Words that name a protective conductor block (English, German, Dutch).
const PE_WORDS: &[&str] = &[
    "pe",
    "protective",
    "schutzleiter",
    "schutzleiterklemme",
    "aarde",
];

/// Phrases for green-yellow, the protective conductor colour.
const PE_PHRASES: &[&str] = &[
    "green-yellow",
    "green/yellow",
    "green yellow",
    "gn/ye",
    "gn-ye",
    "gnye",
    "grün-gelb",
    "grün/gelb",
    "groen-geel",
    "groen/geel",
    "earth conductor",
];

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
}

/// Assigns a cable part to a cable as one command. The cable takes the
/// part's cores (`BN,BK,GY,GNYE`) and cross-section: existing cores are
/// renamed in order, keeping their wires, and missing cores are added as
/// spares. Cores the part does not have are kept, so no wire loses its
/// core; the design checks (WS-14) flag a cable with too many cores.
pub fn assign_cable_part(project: &Project, cable: CableId, part: &CatalogPart) -> Option<Command> {
    let current = project.cable(cable)?;
    let mut commands = Vec::new();
    let mut parts = PartAllocator::new(project);
    let part_id = parts.part_id(part, &mut commands);
    let mut next: Cable = current.clone();
    next.part = Some(part_id);
    let section = match part.data.get(crate::catalog::keys::CORE_CROSS_SECTION_MM2) {
        Some(novo_core::Value::Float(v)) => Some(*v),
        Some(novo_core::Value::Int(v)) => Some(*v as f64),
        _ => None,
    };
    let mut names = part.cores();
    let mut unmatched: Vec<usize> = Vec::new();
    // Cores whose name the part already has keep it (and their wire).
    for (i, core) in next.cores.iter().enumerate() {
        match names
            .iter()
            .position(|n| n.eq_ignore_ascii_case(&core.name))
        {
            Some(at) => {
                names.remove(at);
            }
            None => unmatched.push(i),
        }
    }
    // The protective conductor stays the protective conductor.
    unmatched.retain(|&i| {
        if !is_protective(&next.cores[i].name) {
            return true;
        }
        match names.iter().position(|n| is_protective(n)) {
            Some(at) => {
                next.cores[i].name = names.remove(at);
                false
            }
            None => true,
        }
    });
    // The rest take the remaining names in order; extra names are spares.
    let mut names = names.into_iter();
    for i in unmatched {
        if let Some(name) = names.next() {
            next.cores[i].name = name;
        }
    }
    next.cores.extend(names.map(CableCore::new));
    if let Some(section) = section {
        for core in &mut next.cores {
            core.cross_section_mm2 = Some(section);
        }
    }
    if next == *current {
        return None;
    }
    commands.push(Command::Replace {
        record: Record::Cable(next),
    });
    Some(Command::Batch {
        label: format!("Assign {part} to {}", current.tag),
        commands,
    })
}

/// Assigns a catalog part to terminals as their own article
/// (`Terminal.part`), as one command. The part is copied into the project
/// once, or reused. Returns `None` if there is nothing to change.
pub fn assign_terminal_part(
    project: &Project,
    terminals: &[TerminalId],
    part: &CatalogPart,
) -> Option<Command> {
    let mut commands = Vec::new();
    let mut parts = PartAllocator::new(project);
    let part_id = parts.part_id(part, &mut commands);
    let changed: Vec<Command> = terminals
        .iter()
        .filter_map(|&id| project.terminal(id))
        .filter(|t| t.part != Some(part_id))
        .map(|t| Command::Replace {
            record: Record::Terminal(Terminal {
                part: Some(part_id),
                ..t.clone()
            }),
        })
        .collect();
    if changed.is_empty() {
        return None;
    }
    let label = format!("Assign {part} to {}", count(changed.len(), "terminal"));
    commands.extend(changed);
    Some(Command::Batch { label, commands })
}

/// The article a terminal is built with: its own `Terminal.part`, else
/// its strip's style for its kind. This is [`novo_terminals::terminal_part`],
/// the one answer the strip editor, the bill of materials and
/// [`missing_parts`] share. The strip device's own parts (end plates,
/// accessories) are never a terminal's article.
pub fn terminal_part(project: &Project, terminal: TerminalId) -> Option<PartId> {
    novo_terminals::terminal_part(project, terminal)
}

/// Every terminal kind, for the strip styles.
const TERMINAL_KINDS: [TerminalKind; 5] = [
    TerminalKind::Feedthrough,
    TerminalKind::ProtectiveEarth,
    TerminalKind::Neutral,
    TerminalKind::Fuse,
    TerminalKind::Disconnect,
];

/// Fails to compile when a terminal kind is added, so it is added to
/// [`TERMINAL_KINDS`] too.
const fn _every_kind_listed(kind: TerminalKind) {
    match kind {
        TerminalKind::Feedthrough
        | TerminalKind::ProtectiveEarth
        | TerminalKind::Neutral
        | TerminalKind::Fuse
        | TerminalKind::Disconnect => {}
    }
}

/// Each strip style that names a part: the strip, the terminal kind and the part.
pub(crate) fn strip_styles(project: &Project) -> Vec<(DeviceId, TerminalKind, PartId)> {
    project
        .devices()
        .filter(|d| d.kind == DeviceKind::TerminalStrip)
        .flat_map(|d| {
            TERMINAL_KINDS.iter().filter_map(move |&k| {
                Some((d.id, k, novo_terminals::strip_style(project, d.id, k).part?))
            })
        })
        .collect()
}

/// Parts the terminal strip styles use (novo-terminals keeps them as
/// properties, which the project's references do not see).
fn style_parts(project: &Project) -> Vec<PartId> {
    let strips = strip_styles(project).into_iter().map(|s| s.2);
    let terminals = project
        .terminals()
        .filter_map(|t| novo_terminals::style_of(project, t.id).and_then(|s| s.part));
    strips.chain(terminals).collect()
}

/// Removes parts from devices (all of them) as one command.
pub fn clear_parts(project: &Project, devices: &[DeviceId]) -> Option<Command> {
    let commands: Vec<Command> = devices
        .iter()
        .filter_map(|&id| project.device(id))
        .filter(|d| !d.parts.is_empty())
        .map(|d| Command::Replace {
            record: Record::Device(Device {
                parts: Vec::new(),
                ..d.clone()
            }),
        })
        .collect();
    if commands.is_empty() {
        return None;
    }
    Some(Command::Batch {
        label: format!("Remove part from {}", count(commands.len(), "device")),
        commands,
    })
}

/// Project parts nothing uses any more (no device, cable or terminal, and
/// no terminal strip style), oldest first.
pub fn unused_parts(project: &Project) -> Vec<PartId> {
    let styles = style_parts(project);
    project
        .parts()
        .filter(|p| project.referrers(p.id).next().is_none() && !styles.contains(&p.id))
        .map(|p| p.id)
        .collect()
}

/// A command that deletes the unused project parts, or `None`.
pub fn remove_unused_parts(project: &Project) -> Option<Command> {
    let commands: Vec<Command> = unused_parts(project)
        .into_iter()
        .map(|id| Command::Remove { id: id.into() })
        .collect();
    if commands.is_empty() {
        return None;
    }
    Some(Command::Batch {
        label: format!("Remove {}", count(commands.len(), "unused part")),
        commands,
    })
}

/// Devices, terminals and cables that have no part yet, in that order and
/// each in tag order. This is the WS-07 done criterion for the Gate 1
/// project ("every device carries a real part") and the input for the
/// design check "missing parts" (WS-14).
///
/// A terminal has a part when [`terminal_part`] finds one: its own or its
/// strip's style. A terminal strip device is not listed itself: its
/// terminals carry the articles.
pub fn missing_parts(project: &Project) -> Vec<AnyId> {
    // A terminal strip is covered through its terminals, listed below.
    let mut devices: Vec<&Device> = project
        .devices()
        .filter(|d| d.parts.is_empty() && d.kind != DeviceKind::TerminalStrip)
        .collect();
    devices.sort_by(|a, b| novo_core::natural_cmp(&a.tag.to_string(), &b.tag.to_string()));
    let mut terminals: Vec<(String, TerminalId)> = project
        .terminals()
        .filter(|t| terminal_part(project, t.id).is_none())
        // A strip whose cable lands on a device directly (no block holds it) needs no block.
        .filter(|t| {
            !project
                .device(t.strip)
                .is_some_and(|d| d.properties.contains_key(novo_terminals::DIRECT_CONNECTION))
        })
        .map(|t| {
            let name = project
                .terminal_designation(t.id)
                .unwrap_or_else(|| t.name.clone());
            (name, t.id)
        })
        .collect();
    terminals.sort_by(|a, b| novo_core::natural_cmp(&a.0, &b.0).then(a.1.cmp(&b.1)));
    let mut cables: Vec<&Cable> = project.cables().filter(|c| c.part.is_none()).collect();
    cables.sort_by(|a, b| novo_core::natural_cmp(&a.tag.to_string(), &b.tag.to_string()));
    devices
        .into_iter()
        .map(|d| AnyId::from(d.id))
        .chain(terminals.into_iter().map(|(_, t)| AnyId::from(t)))
        .chain(cables.into_iter().map(|c| AnyId::from(c.id)))
        .collect()
}

/// A suggested part with how well it matches the device.
#[derive(Debug, Clone)]
pub struct Suggestion<'c> {
    pub part: &'c CatalogPart,
    pub fit: Fit,
}

/// Catalog parts that suit a device, best first: parts for its letter code
/// (`K` for `-K1`), narrowed by `query` when given. A terminal strip gets
/// terminal blocks.
pub fn suggest_for_device<'c>(
    catalog: &'c Catalog,
    project: &Project,
    device: DeviceId,
    query: &str,
    limit: usize,
) -> Vec<&'c CatalogPart> {
    suggestions_for_device(catalog, project, device, query, limit)
        .into_iter()
        .map(|s| s.part)
        .collect()
}

/// [`suggest_for_device`] knowing the loads, see [`suggestions_for_device_loaded`].
pub fn suggest_for_device_loaded<'c>(
    catalog: &'c Catalog,
    project: &Project,
    device: DeviceId,
    query: &str,
    limit: usize,
    loads: &BTreeMap<DeviceId, f64>,
) -> Vec<&'c CatalogPart> {
    suggestions_for_device_loaded(catalog, project, device, query, limit, loads)
        .into_iter()
        .map(|s| s.part)
        .collect()
}

/// [`suggest_for_device`] with the match of each part. Without a query the
/// parts rank by [`Fit`] (kind of device, coil voltage, rating); a part of a
/// different kind (a fuse holder for a breaker) stays in the list, last,
/// with a low match, because the kind is read from catalog text and may be
/// wrong. With a query the catalog's text ranking stands, since
/// the user asked for it; each part still carries its match.
pub fn suggestions_for_device<'c>(
    catalog: &'c Catalog,
    project: &Project,
    device: DeviceId,
    query: &str,
    limit: usize,
) -> Vec<Suggestion<'c>> {
    suggestions_for_device_loaded(catalog, project, device, query, limit, &BTreeMap::new())
}

/// [`suggestions_for_device`] knowing the current each device has to carry
/// (`novo_checks::motor_loads`): a device that states no rating itself is
/// sized for the motor behind it, so a protector whose setting range misses
/// that current ranks below the ones that cover it.
pub fn suggestions_for_device_loaded<'c>(
    catalog: &'c Catalog,
    project: &Project,
    device: DeviceId,
    query: &str,
    limit: usize,
    loads: &BTreeMap<DeviceId, f64>,
) -> Vec<Suggestion<'c>> {
    let Some(device) = project.device(device) else {
        return Vec::new();
    };
    let need = DeviceNeed::of(project, device);
    // A device that states no current of its own is sized for the motor behind it.
    let sized = loads
        .get(&device.id)
        .filter(|_| {
            crate::rating::is_rated(need.role) && crate::rating::demand(device, need.role).is_none()
        })
        .map(|&amps| {
            let mut copy = device.clone();
            copy.properties
                .insert("current_a".into(), novo_core::Value::Float(amps));
            copy
        });
    let code = match device.kind {
        DeviceKind::TerminalStrip => "X",
        _ => device.tag.letter_code(),
    };
    let rate = |part: &'c CatalogPart| Suggestion {
        // Against the motor current too, so that a search still marks a part that is too small.
        fit: fit(part, &need, sized.as_ref().unwrap_or(device)),
        part,
    };
    let searching = !query.trim().is_empty();
    let mut hits: Vec<Suggestion<'c>> = catalog
        .suggest(code, query, usize::MAX)
        .into_iter()
        .map(rate)
        .collect();
    if hits.is_empty() && searching {
        hits = catalog
            .search(query, usize::MAX)
            .into_iter()
            .map(rate)
            .collect();
    }
    if !searching {
        // An autotransformer is not an isolation or control transformer.
        if is_autotransformer(project, device.id) {
            hits.retain(|h| names_autotransformer(&h.part.description));
        }
        // A part too small for the motor is not a suggestion (a search still finds it), and
        // neither is a part of another kind standing in for it: an overload relay that is too
        // small does not turn into a fuse.
        if let Some(sized) = &sized {
            let right_kind = |h: &Suggestion<'_>| h.fit.reasons.iter().any(|r| r == "kind: right");
            let kinds_differ = hits.iter().any(right_kind);
            // A part with nothing to tell its kind by (an own import with no function and no
            // search words) is not known to be of another kind: it stays, ranked by its lower
            // match.
            let unsaid = |h: &Suggestion<'_>| {
                h.part.function.is_empty()
                    && h.part.keywords.is_empty()
                    && h.fit
                        .reasons
                        .iter()
                        .any(|r| r == "kind: the part does not say what it is")
            };
            hits.retain(|h| {
                (!kinds_differ || right_kind(h) || unsaid(h))
                    && !matches!(
                        crate::rating::sizing(h.part, sized, need.role),
                        Sizing::TooSmall(_)
                    )
            });
        }
        // Stable: equal matches keep the catalog's order.
        hits.sort_by_key(|h| (std::cmp::Reverse(h.fit.percent), is_high_current(h.part)));
    }
    hits.truncate(limit);
    hits
}

/// Terminal blocks for a terminal, best first: blocks for its kind (a PE
/// block for a PE terminal) before the others, each group in the catalog's
/// order, narrowed by `query` when given.
pub fn suggest_for_terminal<'c>(
    catalog: &'c Catalog,
    project: &Project,
    terminal: TerminalId,
    query: &str,
    limit: usize,
) -> Vec<&'c CatalogPart> {
    let Some(terminal) = project.terminal(terminal) else {
        return Vec::new();
    };
    let mut blocks: Vec<&CatalogPart> = catalog
        .suggest("X", query, usize::MAX)
        .into_iter()
        .filter(|p| is_terminal_block(p))
        .collect();
    // A stable sort keeps the catalog's ranking within each group.
    blocks.sort_by_key(|p| (terminal_kind_of(p) != terminal.kind, is_high_current(p)));
    blocks.truncate(limit);
    blocks
}

/// A high-current terminal block: the rare one, so it is offered after the
/// usual blocks however its type sorts.
fn is_high_current(part: &CatalogPart) -> bool {
    part.keywords.iter().any(|k| k == "high current")
}

/// The project part's catalog entry (by manufacturer and order number).
pub fn catalog_entry<'c>(catalog: &'c Catalog, part: &Part) -> Option<&'c CatalogPart> {
    catalog.get(&PartKey::of_model(part))
}

pub(crate) fn count(n: usize, noun: &str) -> String {
    if n == 1 {
        format!("1 {noun}")
    } else {
        format!("{n} {noun}s")
    }
}

/// `PE`, `GNYE`, `GN/YE`, `GN-YE`: names of a protective conductor core.
fn is_protective(name: &str) -> bool {
    matches!(
        crate::search::normalize_code(name).as_str(),
        "pe" | "gnye" | "yegn" | "pen"
    )
}

/// How sure a proposal is that a part is the right one for a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Confidence {
    /// The kind of device and the kind of part are both stated and the
    /// same, and nothing that can be compared disagrees.
    Certain,
    /// Nothing disagrees, but the kind could not be confirmed on both
    /// sides (a catalog that only has letter codes).
    Likely,
    /// A guess: a related kind, or the part or the device does not say what
    /// it is. Never taken without a person looking at it.
    Unsure,
}

impl Confidence {
    pub fn label(self) -> &'static str {
        match self {
            Confidence::Certain => "Certain",
            Confidence::Likely => "Likely",
            Confidence::Unsure => "Unsure",
        }
    }
}

/// One catalog part that could be a device's part, with how sure that is
/// and why.
#[derive(Debug, Clone, PartialEq)]
pub struct PartCandidate<'c> {
    pub part: &'c CatalogPart,
    pub confidence: Confidence,
    /// One short sentence: what agrees, or what is unconfirmed.
    pub reason: String,
    /// The part is one that is chosen by size, and its size could not be
    /// compared with the device (the device states no current or power, or
    /// the part states no rating). Such a part is never taken without
    /// asking, however well the kind fits.
    pub size_unchecked: bool,
}

/// Catalog parts that could be a device's part, for a proposal.
#[derive(Debug, Clone, PartialEq)]
pub struct PartProposal<'c> {
    pub device: DeviceId,
    /// Every part that is not ruled out, most sure first, then in catalog
    /// order. A part of the wrong kind, with a coil for another voltage or
    /// another number of poles is not in the list.
    pub candidates: Vec<PartCandidate<'c>>,
}

impl<'c> PartProposal<'c> {
    /// The part to take without asking, when the answer is clear: the only
    /// [`Confidence::Certain`] candidate, or with none of those the only
    /// [`Confidence::Likely`] one. Unsure parts are never taken.
    pub fn default_choice(&self) -> Option<&PartCandidate<'c>> {
        for level in [Confidence::Certain, Confidence::Likely] {
            let mut at_level = self
                .candidates
                .iter()
                .filter(|c| c.confidence == level && !c.size_unchecked);
            match (at_level.next(), at_level.next()) {
                (Some(only), None) => return Some(only),
                (None, _) => continue,
                _ => return None,
            }
        }
        None
    }
}

/// How `part` stands for a device, or `None` when something rules it out.
fn judge(part: &PartFacts, need: &DeviceNeed) -> Option<(Confidence, String)> {
    use crate::fit::{KindCheck, check_kind_with, conflict_with};
    if conflict_with(part, need).is_some() {
        return None;
    }
    Some(match check_kind_with(part, need) {
        KindCheck::Right => {
            let what = need
                .role
                .map_or_else(|| "a part".to_owned(), Role::with_article);
            (Confidence::Certain, format!("{what}, as the device is"))
        }
        KindCheck::Similar { part, device } => (
            Confidence::Unsure,
            format!(
                "the part is {}, the device {}: related, not the same",
                part.with_article(),
                device.with_article()
            ),
        ),
        KindCheck::PartSilent { device } => (
            Confidence::Unsure,
            format!(
                "the device is {}, the part does not say what it is",
                device.with_article()
            ),
        ),
        KindCheck::DeviceSilent { part } => (
            Confidence::Unsure,
            format!(
                "the part is {}, the symbol does not say what the device is",
                part.with_article()
            ),
        ),
        KindCheck::BothSilent => (
            Confidence::Likely,
            "only the letter code fits, neither says its kind".to_owned(),
        ),
        // `conflict_with` has already removed it.
        KindCheck::Wrong { .. } => return None,
    })
}

/// `rated_power_kw` and `power_kw` name the same quantity.
fn quantity(key: &str) -> &str {
    key.strip_prefix("rated_").unwrap_or(key)
}

fn number(value: &novo_core::Value) -> Option<f64> {
    match value {
        novo_core::Value::Int(i) => Some(*i as f64),
        novo_core::Value::Float(f) => Some(*f),
        _ => None,
    }
}

/// Whether a catalog part agrees with the device's own sizing values: an
/// equal value for the same quantity (`power_kw` 2.2), or a current inside
/// the part's setting range (`current_a` 8 within 7 to 10 A). A quantity
/// the part does not state does not rule it out.
pub(crate) fn sized_for(part: &CatalogPart, device: &Device) -> bool {
    device.properties.iter().all(|(key, value)| {
        let Some(wanted) = number(value) else {
            return true;
        };
        let q = quantity(key);
        let stated = part
            .data
            .iter()
            .find(|(k, _)| quantity(k) == q)
            .and_then(|(_, v)| number(v));
        if let Some(have) = stated {
            return (have - wanted).abs() <= 1e-9 * wanted.abs().max(1.0);
        }
        if q == "current_a" {
            let min = part.data.get("setting_min_a").and_then(number);
            let max = part.data.get("setting_max_a").and_then(number);
            if let (Some(min), Some(max)) = (min, max) {
                return (min..=max).contains(&wanted);
            }
        }
        true
    })
}

/// Whether a device is drawn as an autotransformer.
fn is_autotransformer(project: &Project, device: DeviceId) -> bool {
    project
        .symbols_of_device(device)
        .iter()
        .any(|s| s.symbol.0.contains("/transformers/autotransformer"))
}

/// Whether a part's description says it is an autotransformer, in the languages the
/// interchange table knows.
fn names_autotransformer(description: &str) -> bool {
    let text = description.to_lowercase();
    ["autotransformer", "spaartransformator", "spartransformator"]
        .iter()
        .any(|word| text.contains(word))
}

/// Part proposals for devices that have no part yet (all of them when
/// `devices` is `None`), in tag order. A device for which no catalog part
/// fits gets no proposal. Terminal strips get none: a terminal block is the
/// strip's style for a terminal kind, not a part of the strip device.
pub fn propose_parts<'c>(
    catalog: &'c Catalog,
    project: &Project,
    devices: Option<&[DeviceId]>,
) -> Vec<PartProposal<'c>> {
    propose_parts_for(catalog, project, devices, &BTreeMap::new())
}

/// [`propose_parts`] with the current each device has to carry as the drawing
/// shows it (`novo_checks::motor_loads`): a contactor or overload relay that
/// states nothing itself is still sized for the motor behind it.
pub fn propose_parts_for<'c>(
    catalog: &'c Catalog,
    project: &Project,
    devices: Option<&[DeviceId]>,
    loads: &BTreeMap<DeviceId, f64>,
) -> Vec<PartProposal<'c>> {
    let mut list: Vec<&Device> = match devices {
        Some(ids) => ids.iter().filter_map(|&id| project.device(id)).collect(),
        None => project.devices().collect(),
    };
    list.retain(|d| d.parts.is_empty() && d.kind != DeviceKind::TerminalStrip);
    let mut facts: HashMap<usize, PartFacts> = HashMap::new();
    list.sort_by(|a, b| novo_core::natural_cmp(&a.tag.to_string(), &b.tag.to_string()));
    list.into_iter()
        .filter_map(|device| {
            let code = device.tag.letter_code();
            if code.is_empty() {
                return None;
            }
            let need = DeviceNeed::of(project, device);
            let loaded = loads.get(&device.id).filter(|_| {
                crate::rating::is_rated(need.role)
                    && crate::rating::demand(device, need.role).is_none()
            });
            let with_load = loaded.map(|&amps| {
                let mut copy = device.clone();
                copy.properties
                    .insert("current_a".into(), novo_core::Value::Float(amps));
                copy
            });
            let to_size = with_load.as_ref().unwrap_or(device);
            // An autotransformer is not an isolation or control transformer.
            let tapped = is_autotransformer(project, device.id);
            let mut candidates: Vec<PartCandidate> = catalog
                .suggest(code, "", usize::MAX)
                .into_iter()
                .filter(|p| sized_for(p, device))
                .filter(|p| !tapped || names_autotransformer(&p.description))
                .filter_map(|part| {
                    // Read once per part for the whole batch: a catalog of
                    // tens of thousands of parts meets hundreds of devices.
                    let facts = facts
                        .entry(std::ptr::from_ref(part) as usize)
                        .or_insert_with(|| PartFacts::of(part));
                    let (mut confidence, mut reason) = judge(facts, &need)?;
                    let mut size_unchecked = false;
                    match crate::rating::sizing(part, to_size, need.role) {
                        // Too small, or a range that misses: not a worse
                        // choice, a wrong one.
                        Sizing::TooSmall(_) => return None,
                        Sizing::Fits(how) => reason = format!("{reason}; {how}"),
                        Sizing::Unchecked(why) if !why.is_empty() => {
                            // Certain means the kind and the size agree.
                            size_unchecked = true;
                            if confidence == Confidence::Certain {
                                confidence = Confidence::Likely;
                            }
                            reason = format!("{reason}; {why}");
                        }
                        Sizing::Unchecked(_) => {}
                    }
                    // Behind a motor, a part of a related kind that states no
                    // rating (an auxiliary relay for a power contactor) is
                    // not an answer.
                    if loaded.is_some() && size_unchecked && confidence == Confidence::Unsure {
                        return None;
                    }
                    Some(PartCandidate {
                        part,
                        confidence,
                        reason,
                        size_unchecked,
                    })
                })
                .collect();
            // Stable: parts that are equally sure keep the catalog's order.
            candidates.sort_by_key(|c| c.confidence);
            (!candidates.is_empty()).then_some(PartProposal {
                device: device.id,
                candidates,
            })
        })
        .collect()
}

/// Assigns the part to every device without one where the answer is clear
/// ([`PartProposal::default_choice`], DESIGN.md §2: one correct answer
/// happens on its own), as one command. The rest stay proposals.
pub fn auto_assign_parts(catalog: &Catalog, project: &Project) -> Option<Command> {
    let choices: Vec<(DeviceId, &CatalogPart)> = propose_parts(catalog, project, None)
        .iter()
        .filter_map(|p| Some((p.device, p.default_choice()?.part)))
        .collect();
    assign_choices(project, &choices)
}

/// Assigns the chosen part to each listed device (each device's own
/// choice, a person's or [`PartProposal::default_choice`]), as one command
/// and one undo step. Devices that already have exactly that part are left
/// alone; `None` when nothing changes.
pub fn assign_choices(project: &Project, choices: &[(DeviceId, &CatalogPart)]) -> Option<Command> {
    let mut commands = Vec::new();
    let mut parts = PartAllocator::new(project);
    let mut assigned = 0;
    for &(device, part) in choices {
        let Some(device) = project.device(device) else {
            continue;
        };
        let id = parts.part_id(part, &mut commands);
        if device.parts == [id] {
            continue;
        }
        commands.push(Command::Replace {
            record: Record::Device(Device {
                parts: vec![id],
                ..device.clone()
            }),
        });
        assigned += 1;
    }
    (assigned > 0).then(|| Command::Batch {
        label: format!("Assign parts to {}", count(assigned, "device")),
        commands,
    })
}

/// The Issues line for missing parts: `2 devices without a part`,
/// `1 device, 4 terminals and 1 cable without a part`, or `None` when all
/// have one.
pub fn missing_parts_summary(project: &Project) -> Option<String> {
    let missing = missing_parts(project);
    let of = |pick: fn(&AnyId) -> bool| missing.iter().filter(|id| pick(id)).count();
    let counts = [
        (of(|id| matches!(id, AnyId::Device(_))), "device"),
        (of(|id| matches!(id, AnyId::Terminal(_))), "terminal"),
        (of(|id| matches!(id, AnyId::Cable(_))), "cable"),
    ];
    let parts: Vec<String> = counts
        .iter()
        .filter(|(n, _)| *n > 0)
        .map(|&(n, noun)| count(n, noun))
        .collect();
    let what = match parts.as_slice() {
        [] => return None,
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    };
    Some(format!("{what} without a part"))
}

#[cfg(test)]
mod autotransformer_tests {
    use super::names_autotransformer;

    #[test]
    fn an_autotransformer_is_recognised_in_english_dutch_and_german() {
        for yes in [
            "Starting autotransformer 37 kW",
            "Driefasen spaartransformator",
            "Drehstrom-Spartransformator",
        ] {
            assert!(names_autotransformer(yes), "{yes}");
        }
        assert!(!names_autotransformer("Isolation transformer 230/230 V"));
    }
}
