//! Adds everything a generator drew in a project of its own to the open
//! project, under one structure (`=C1+A2`). The Factory builder uses it: each
//! machine's generator builds into an empty project, exactly as when it makes
//! a new one, and [`append_project`] moves the result into the site project.
//!
//! - Every page, device, cable and structure goes below the given structure:
//!   its function and location levels are put in front of the source's own, so
//!   `+CAB` appended under `=C1+A1` becomes `=C1+A1+CAB`. Product tags (`-K1`)
//!   are kept. A tag already taken gets the next free
//!   number, and a page name already taken in that structure the next free
//!   name.
//! - Potentials, potential systems and parts are shared with the target,
//!   matched by name and by manufacturer and order number. A shared part gets
//!   the properties (sizes, losses) the source knows and the target lacks.
//! - Terminal strips are never merged with strips of the target.
//! - Wire numbers are left empty, to be numbered for the whole project.
//! - The cogs the source carries (project properties `cog:<file>` and
//!   `cog:<file>:st`) come along. A file name the target already uses for a
//!   different cog is renamed, and the appended devices' `sim.cog` with it.
//! - The supply's data (`supply.*` project properties) comes along where the target has none.
//! - The sizes of a plant the live view can run (project properties `process.<kind>`) come along with
//!   the place they moved to: `process.pit` under `=C1+A1` becomes `process.pit@=C1+A1`.
//! - Not carried over: other project information, blocks (their objects arrive as
//!   plain objects), terminal block definitions, revisions and dismissals.

use std::collections::BTreeMap;

use novo_core::{
    AnyId, CabinetPlacement, Cable, Device, DeviceTag, Endpoint, FRONT_GENERATOR, Junction,
    ModelError, Page, PageKind, Part, Potential, PotentialSystem, Project, Rail, Result, Structure,
    SymbolInstance, SymbolRole, Terminal, Text, Tx, Value, Wire,
};

/// What an append did.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Appended {
    /// Every object created, so the caller can mark or select them.
    pub ids: Vec<AnyId>,
    /// Pages, devices, symbols and so on: source id to new id.
    pub map: BTreeMap<AnyId, AnyId>,
    /// Device and cable tags that had to change: wanted and given.
    pub renamed: Vec<(DeviceTag, DeviceTag)>,
}

impl Appended {
    fn note(&mut self, from: impl Into<AnyId>, to: impl Into<AnyId>) {
        let to = to.into();
        self.ids.push(to);
        self.map.insert(from.into(), to);
    }

    /// The new id of a source object. Ids are unique across kinds, so the
    /// mapped id is of the same kind as `id`.
    fn get<T: Copy + Into<AnyId> + From<u64>>(&self, id: T) -> Result<T> {
        self.map
            .get(&id.into())
            .map(|new| T::from(new.raw()))
            .ok_or_else(|| ModelError::NotFound(id.into()))
    }
}

/// `tag` below `structure`: the structure's levels come first, so the
/// source's own functions and locations stay apart.
fn moved(tag: &DeviceTag, structure: &DeviceTag) -> DeviceTag {
    let below = |outer: &[String], inner: &[String]| [outer, inner].concat();
    DeviceTag {
        function: below(&structure.function, &tag.function),
        location: below(&structure.location, &tag.location),
        product: tag.product.clone(),
    }
}

fn taken(project: &Project, tag: &DeviceTag) -> bool {
    project.devices().any(|d| &d.tag == tag) || project.cables().any(|c| &c.tag == tag)
}

fn free_tag(
    project: &Project,
    wanted: DeviceTag,
    renamed: &mut Vec<(DeviceTag, DeviceTag)>,
) -> DeviceTag {
    if wanted.product.is_empty() || !taken(project, &wanted) {
        return wanted;
    }
    let number = project.next_tag_number(&wanted, wanted.letter_code());
    let given = wanted.with_number(number);
    renamed.push((wanted, given.clone()));
    given
}

/// Copies the cogs `source` carries into the target. Returns the file names that
/// had to change: source name to name in the target.
fn carry_cogs(tx: &mut Tx<'_>, source: &Project) -> Result<BTreeMap<String, String>> {
    let mut renamed = BTreeMap::new();
    let props = &source.info().properties;
    for (key, toml) in props {
        let Some(file) = key.strip_prefix("cog:").filter(|f| !f.ends_with(":st")) else {
            continue;
        };
        let Some(st) = props.get(&format!("cog:{file}:st")) else {
            continue;
        };
        let (stem, ext) = match file.strip_suffix(".cog.toml") {
            Some(stem) => (stem, ".cog.toml"),
            None => (file, ""),
        };
        let mut name = file.to_owned();
        let mut number = 1;
        loop {
            let (k, k_st) = (format!("cog:{name}"), format!("cog:{name}:st"));
            let now = &tx.project().info().properties;
            match (now.get(&k), now.get(&k_st)) {
                (None, None) => {
                    let (toml, st) = (toml.clone(), st.clone());
                    tx.set_info(|info| {
                        info.properties.insert(k, toml);
                        info.properties.insert(k_st, st);
                    })?;
                    break;
                }
                (Some(t), Some(s)) if t == toml && s == st => break,
                _ => {
                    number += 1;
                    name = format!("{stem}-{number}{ext}");
                }
            }
        }
        if name != file {
            renamed.insert(file.to_owned(), name);
        }
    }
    Ok(renamed)
}

/// The cable entry text with the cables after `cables` under their new tags.
fn renamed_entry(text: &str, cables: &BTreeMap<String, String>) -> String {
    let Some((head, tail)) = text.split_once(" cables ") else {
        return text.to_owned();
    };
    let (list, rest) = match tail.split_once(' ') {
        Some((l, r)) => (l, format!(" {r}")),
        None => (tail, String::new()),
    };
    let list: Vec<&str> = list
        .split(',')
        .map(|t| cables.get(t).map_or(t, String::as_str))
        .collect();
    format!("{head} cables {}{rest}", list.join(","))
}

/// Copies the incoming supply's data (`supply.*` project properties: voltage, short-circuit
/// current) where the target states none. Without a supply voltage nothing in the project
/// powers up in the live view.
fn carry_supply(tx: &mut Tx<'_>, source: &Project) -> Result<()> {
    let have = &tx.project().info().properties;
    let missing: Vec<(String, Value)> = source
        .info()
        .properties
        .iter()
        .filter(|(key, _)| key.starts_with("supply.") && !have.contains_key(*key))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    tx.set_info(|info| info.properties.extend(missing))
}

/// Copies the sizes of the plants `source` carries, each with the structure it now stands under. A
/// place that already has such a plant gets the new one: it was made again.
fn carry_plants(tx: &mut Tx<'_>, source: &Project, structure: &DeviceTag) -> Result<()> {
    let plants: Vec<(String, Value)> = source
        .info()
        .properties
        .iter()
        .filter(|(key, _)| key.starts_with("process."))
        .map(|(key, sizes)| {
            let (kind, place) = key.split_once('@').unwrap_or((key, ""));
            let place = moved(&DeviceTag::parse(place).unwrap_or_default(), structure);
            let key = match place.to_string().as_str() {
                "" => kind.to_owned(),
                place => format!("{kind}@{place}"),
            };
            (key, sizes.clone())
        })
        .collect();
    if plants.is_empty() {
        return Ok(());
    }
    tx.set_info(|info| info.properties.extend(plants))
}

/// Appends `source` to the project of `tx`, under `structure`. Part of the
/// caller's transaction, so one undo step.
pub fn append_project(
    tx: &mut Tx<'_>,
    source: &Project,
    structure: &DeviceTag,
) -> Result<Appended> {
    let mut out = Appended::default();

    for p in source.parts() {
        let same = |a: &str, b: &str| a.trim().eq_ignore_ascii_case(b.trim());
        let found = tx.project().parts().find(|q| {
            same(&q.manufacturer, &p.manufacturer)
                && same(&q.order_number, &p.order_number)
                // Without an order number two parts are the same only when all else is too.
                && (!p.order_number.trim().is_empty()
                    || (q.description == p.description && q.properties == p.properties))
        });
        match found.map(|q| q.id) {
            Some(id) => {
                // The cabinet was laid out with the source's sizes and data: what the target's
                // part does not say is filled in, what it says stays.
                tx.update::<Part>(id, |q| {
                    for (key, value) in &p.properties {
                        q.properties
                            .entry(key.clone())
                            .or_insert_with(|| value.clone());
                    }
                })?;
                out.map.insert(p.id.into(), id.into());
            }
            None => {
                let id = tx.insert(|id| Part { id, ..p.clone() })?;
                out.note(p.id, id);
            }
        }
    }

    carry_supply(tx, source)?;

    for p in source.potentials() {
        let found = tx
            .project()
            .potentials()
            .find(|q| q.name == p.name && q.kind == p.kind);
        match found.map(|q| q.id) {
            Some(id) => {
                out.map.insert(p.id.into(), id.into());
            }
            None => {
                let id = tx.insert(|id| Potential { id, ..p.clone() })?;
                out.note(p.id, id);
            }
        }
    }

    for s in source.potential_systems() {
        let members = s
            .members
            .iter()
            .map(|&m| out.get(m))
            .collect::<Result<Vec<_>>>()?;
        let found = tx.project().potential_systems().find(|q| q.name == s.name);
        match found.map(|q| q.id) {
            Some(id) => {
                tx.update::<PotentialSystem>(id, |q| {
                    for m in members {
                        if !q.members.contains(&m) {
                            q.members.push(m);
                        }
                    }
                })?;
                out.map.insert(s.id.into(), id.into());
            }
            None => {
                let id = tx.insert(|id| PotentialSystem {
                    id,
                    members,
                    ..s.clone()
                })?;
                out.note(s.id, id);
            }
        }
    }

    for s in source.structures() {
        let tag = moved(&s.tag, structure);
        match tx.project().structure_by_tag(&tag).map(|q| q.id) {
            Some(id) => {
                out.map.insert(s.id.into(), id.into());
            }
            None => {
                let id = tx.insert(|id| Structure {
                    id,
                    tag,
                    ..s.clone()
                })?;
                out.note(s.id, id);
            }
        }
    }

    let cogs = carry_cogs(tx, source)?;
    carry_plants(tx, source, structure)?;

    let mut devices: Vec<&Device> = source.devices().collect();
    devices.sort_by(|a, b| novo_core::natural_cmp(&a.tag.to_string(), &b.tag.to_string()));
    for d in devices {
        let tag = free_tag(tx.project(), moved(&d.tag, structure), &mut out.renamed);
        let parts = d
            .parts
            .iter()
            .map(|&p| out.get(p))
            .collect::<Result<Vec<_>>>()?;
        let mut properties = d.properties.clone();
        if let Some(Value::Text(file)) = properties.get_mut("sim.cog")
            && let Some(new) = cogs.get(file.as_str())
        {
            file.clone_from(new);
        }
        let id = tx.insert(|id| Device {
            id,
            tag,
            parts,
            properties,
            ..d.clone()
        })?;
        out.note(d.id, id);
    }

    for page in source.pages_in_order() {
        // The empty first page every new project starts with is not a drawing.
        let drawn = source.page_contents(page.id);
        if page.kind == PageKind::Schematic
            && drawn.symbols.is_empty()
            && drawn.junctions.is_empty()
            && drawn.texts.is_empty()
            && drawn.wires.is_empty()
        {
            continue;
        }
        // The front matter speaks for the whole project, so there is one, under no structure.
        let front = matches!(&page.kind, PageKind::Generated { generator }
            if generator == FRONT_GENERATOR);
        if front && tx.project().pages().any(|p| p.kind == page.kind) {
            continue;
        }
        let tag = if front {
            DeviceTag::default()
        } else {
            moved(&page.structure, structure)
        };
        let used = tx
            .project()
            .pages_in_order()
            .iter()
            .any(|p| p.name == page.name && p.structure.same_structure(&tag));
        let name = if used {
            tx.project().next_page_name(&tag)
        } else {
            page.name.clone()
        };
        let id = tx.insert(|id| Page {
            id,
            name,
            structure: tag,
            frozen: None,
            locked: None,
            ..page.clone()
        })?;
        out.note(page.id, id);
    }

    let mut terminals: Vec<&Terminal> = source.terminals().collect();
    terminals.sort_by_key(|t| (t.strip, t.order, t.id));
    for t in terminals {
        let strip = out.get(t.strip)?;
        let part = t.part.map(|p| out.get(p)).transpose()?;
        let feed = t.feed.map(|p| out.get(p)).transpose()?;
        let id = tx.insert(|id| Terminal {
            id,
            strip,
            part,
            feed,
            block: None,
            ..t.clone()
        })?;
        out.note(t.id, id);
    }

    for s in source.symbols() {
        if !out.map.contains_key(&s.page.into()) {
            continue;
        }
        let page = out.get(s.page)?;
        let role = match &s.role {
            SymbolRole::Device { device, main } => SymbolRole::Device {
                device: out.get(*device)?,
                main: *main,
            },
            SymbolRole::Terminal { terminals } => SymbolRole::Terminal {
                terminals: terminals
                    .iter()
                    .map(|&t| out.get(t))
                    .collect::<Result<Vec<_>>>()?,
            },
            SymbolRole::PotentialFeed { potential } => SymbolRole::PotentialFeed {
                potential: out.get(*potential)?,
            },
            other => other.clone(),
        };
        let mut feeds = s.feeds.clone();
        for f in &mut feeds {
            f.potential = out.get(f.potential)?;
        }
        let id = tx.insert(|id| SymbolInstance {
            id,
            page,
            role,
            feeds,
            ..s.clone()
        })?;
        out.note(s.id, id);
    }

    for j in source.all::<Junction>() {
        let page = out.get(j.page)?;
        let id = tx.insert(|id| Junction {
            id,
            page,
            ..j.clone()
        })?;
        out.note(j.id, id);
    }

    for w in source.wires() {
        let end = |e: Endpoint| -> Result<Endpoint> {
            Ok(match e {
                Endpoint::Pin { symbol, pin } => Endpoint::Pin {
                    symbol: out.get(symbol)?,
                    pin,
                },
                Endpoint::Junction { junction } => Endpoint::Junction {
                    junction: out.get(junction)?,
                },
                free @ Endpoint::Free { .. } => free,
            })
        };
        let (from, to) = (end(w.from)?, end(w.to)?);
        let page = out.get(w.page)?;
        let potential = w.potential.map(|p| out.get(p)).transpose()?;
        let id = tx.insert(|id| Wire {
            id,
            page,
            from,
            to,
            potential,
            number: None,
            ..w.clone()
        })?;
        out.note(w.id, id);
    }

    let mut cables = BTreeMap::new();
    for c in source.cables() {
        let tag = free_tag(tx.project(), moved(&c.tag, structure), &mut out.renamed);
        cables.insert(c.tag.to_string(), tag.to_string());
        let part = c.part.map(|p| out.get(p)).transpose()?;
        let mut cores = c.cores.clone();
        for core in &mut cores {
            core.wire = core.wire.map(|w| out.get(w)).transpose()?;
        }
        let id = tx.insert(|id| Cable {
            id,
            tag,
            part,
            cores,
            ..c.clone()
        })?;
        out.note(c.id, id);
    }

    // A cable entry names its cables by tag, so the names follow the cables.
    for s in source.structures() {
        let id = out.get(s.id)?;
        tx.update::<Structure>(id, |t| {
            for (key, value) in &s.properties {
                if key.starts_with("entry.")
                    && let Value::Text(text) = value
                    && t.properties.get(key) == Some(value)
                {
                    t.properties
                        .insert(key.clone(), Value::Text(renamed_entry(text, &cables)));
                }
            }
        })?;
    }

    for r in source.all::<Rail>() {
        let structure = out.get(r.structure)?;
        let id = tx.insert(|id| Rail {
            id,
            structure,
            ..r.clone()
        })?;
        out.note(r.id, id);
    }

    for p in source.all::<CabinetPlacement>() {
        let device = out.get(p.device)?;
        let structure = out.get(p.structure)?;
        let rail = p.rail.map(|r| out.get(r)).transpose()?;
        let id = tx.insert(|id| CabinetPlacement {
            id,
            device,
            structure,
            rail,
            ..p.clone()
        })?;
        out.note(p.id, id);
    }

    for t in source.texts() {
        if !out.map.contains_key(&t.page.into()) {
            continue;
        }
        let page = out.get(t.page)?;
        let attached_to = match t.attached_to {
            Some(owner) => Some(*out.map.get(&owner).ok_or(ModelError::NotFound(owner))?),
            None => None,
        };
        let id = tx.insert(|id| Text {
            id,
            page,
            attached_to,
            ..t.clone()
        })?;
        out.note(t.id, id);
    }

    Ok(out)
}
