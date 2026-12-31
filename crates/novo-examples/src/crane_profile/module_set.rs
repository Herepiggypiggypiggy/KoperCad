//! Reader and validator of the `module-set` content kind (`*.module-set.toml`). The layout is
//! `addons/crane-kit/docs/FORMAT.md`, which is the single source of truth: `[module_set]`, `[[param]]`,
//! `[[part_slot]]`, `[[module]]` with `[[module.variant]]` and `[[module.page]]`; a page carries
//! inline rows `devices`, `wires`, `ips`, `terminals` and `cables`.
//!
//! Several files form one set ([`ModuleSet::parse_many`]): params, part slots and modules are
//! merged, and ids must stay unique across the files.
//!
//! This reader checks structure only. Strips and cable classes against the standard profile are
//! checked by [`ModuleSet::check_against_profile`].

use super::condition::{self, Val};
use super::pairing::BUS;
use super::profile::StandardProfile;
use toml::{Table, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamType {
    Bool,
    Int,
    Number,
    Enum,
    Text,
    /// A table of rows entered in the wizard; flattened keys carry the values.
    Rows,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Param {
    pub name: String,
    pub ty: ParamType,
    pub default: Option<Val>,
    /// Allowed values (enum and int); empty means any.
    pub values: Vec<Val>,
    pub doc: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PartSlot {
    pub id: String,
    pub kind: String,
    pub spec: String,
    pub basis: String,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Variant {
    pub id: String,
    pub title: String,
    pub when: Vec<String>,
}

/// One thing to test on the real crane before it is put into service (`[[module.test]]`).
/// An empty `variants` list applies to every variant of the module.
#[derive(Debug, Clone, PartialEq)]
pub struct MachineTest {
    pub text: String,
    pub variants: Vec<String>,
}

/// How a page repeats. Counts come from the context (see `addons/crane-kit/docs/FORMAT.md`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Repeat {
    /// `per_motor:<motion>`, count `motors.<motion>.count`.
    PerMotor(String),
    PerUnit,
    PerDirection,
    PerDevice,
    PerZone,
    /// `per_drive` (bridge) or `per_drive:<motion>`; the count is `drives.count` for the bridge,
    /// `drives.<motion>.count` otherwise.
    PerDrive(String),
    /// `per_group:a,b,c`: one pass per named group, `{group}` is the name.
    PerGroup(Vec<String>),
    /// `per_input:<key>`: count from the integer context key `<key>`.
    PerInput(String),
    /// `motors.<motion>.per_drive`: motor count divided by `drives.count`.
    PerMotorPerDrive(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageKind {
    Circuit,
    Report,
    Layout,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeviceRow {
    /// Optional page-local handle that wires refer to (`id.pin`).
    pub id: String,
    /// Repeat count: an integer or the name of an integer context key.
    pub repeat: Option<String>,
    /// `<page id>.<device id>`: a contact or coil part of a device on another page of the module.
    pub parent: Option<String>,
    /// Letters only; the number comes from the page-and-column rule.
    pub tag: String,
    pub symbol: String,
    pub col: u32,
    /// Role of a guide line of the profile frame.
    pub guide: String,
    pub slot: String,
    pub note: String,
    pub when: Vec<String>,
    /// Pins of the device that may stay unconnected (spare contacts).
    pub optional_pins: Vec<String>,
    /// A strip device that takes the k-th repeat of the per-motor terminal rows.
    pub block: Option<u32>,
    /// Groups of pins of this device that hand a potential on to each other (a distribution
    /// block: the feed of a phase and the outlets of that phase).
    pub pass: Vec<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Wire {
    pub from: String,
    pub to: String,
    pub note: String,
    pub when: Vec<String>,
    /// `<class>:<start device>`: this wire is a core of the cable of that class that starts at
    /// the device.
    pub cable: Option<String>,
    /// Repeat index of the start device when it is repeated (the cable of that motor), else 0.
    pub cable_n: u32,
    /// The potential this wire defines on its net, by name: the output of a device that makes a
    /// voltage of its own (a brake rectifier), which no feed symbol on the page supplies.
    pub potential: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IpRow {
    pub name: String,
    /// A page id of the set, or `ext:<id>` for a page of the core.
    pub partner: String,
    pub when: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TerminalRow {
    pub strip: String,
    pub func: String,
    pub proposed: bool,
    pub repeat: Option<String>,
    pub when: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CableRow {
    pub class: String,
    pub cores: String,
    pub from: String,
    pub to: String,
    pub note: String,
    pub screened: bool,
    pub repeat: Option<String>,
    pub when: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PageTemplate {
    pub id: String,
    pub title: String,
    pub function: Option<String>,
    pub location: Option<String>,
    pub kind: PageKind,
    pub when: Vec<String>,
    /// Nested repeats, outermost first (`per_unit,per_motor:crab`).
    pub repeat: Vec<Repeat>,
    pub guide_text: String,
    pub explain: String,
    pub devices: Vec<DeviceRow>,
    pub wires: Vec<Wire>,
    /// Rails the page makes that are one conductor with an earlier name: `(rail, "rail:NAME")`
    /// or `(rail, "<device id>:<output>")` for a converter output of the page.
    pub continues: Vec<(String, String)>,
    pub ips: Vec<IpRow>,
    pub terminals: Vec<TerminalRow>,
    pub cables: Vec<CableRow>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Module {
    pub id: String,
    pub card: String,
    pub title: String,
    pub function: String,
    pub location: String,
    /// `bridge`, `crab` or `hoist` when the module belongs to one motion (key `motion`, else
    /// inferred from the module id).
    pub motion: Option<String>,
    pub when: Vec<String>,
    pub excludes: Vec<String>,
    pub variants: Vec<Variant>,
    pub pages: Vec<PageTemplate>,
    pub tests: Vec<MachineTest>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ModuleSet {
    pub ids: Vec<String>,
    pub requires_profile: Option<String>,
    pub requires_rules: Option<String>,
    pub params: Vec<Param>,
    pub part_slots: Vec<PartSlot>,
    pub modules: Vec<Module>,
    /// The desk checks of the whole project (`[[checklist]]`), in file order.
    pub checklist: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ModuleSetError {
    Syntax(String),
    Missing(String),
    Bad(String),
    Duplicate(String),
    Condition(String),
}

impl std::fmt::Display for ModuleSetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Syntax(e) => write!(f, "module set is not valid TOML: {e}"),
            Self::Missing(k) => write!(f, "module set lacks `{k}`"),
            Self::Bad(k) => write!(f, "module set value `{k}` is not usable"),
            Self::Duplicate(k) => write!(f, "module set names `{k}` twice"),
            Self::Condition(k) => write!(f, "condition `{k}` cannot be read"),
        }
    }
}

impl std::error::Error for ModuleSetError {}

fn s(v: &Value, k: &str) -> String {
    v.get(k)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn need(v: &Value, k: &str, ctx: &str) -> Result<String, ModuleSetError> {
    let x = s(v, k);
    if x.is_empty() {
        Err(ModuleSetError::Missing(format!("{ctx}.{k}")))
    } else {
        Ok(x)
    }
}

fn rows<'a>(v: &'a Value, k: &str) -> Vec<&'a Value> {
    v.get(k)
        .and_then(Value::as_array)
        .map(|a| a.iter().collect())
        .unwrap_or_default()
}

/// A `when` or other list that may be written as one string or an array of strings.
fn list(v: &Value, k: &str) -> Vec<String> {
    match v.get(k) {
        Some(Value::String(x)) => vec![x.clone()],
        Some(Value::Array(a)) => a
            .iter()
            .filter_map(|x| x.as_str().map(str::to_owned))
            .collect(),
        _ => Vec::new(),
    }
}

fn when(v: &Value) -> Result<Vec<String>, ModuleSetError> {
    let w = list(v, "when");
    condition::validate(&w).map_err(|e| ModuleSetError::Condition(e.to_string()))?;
    Ok(w)
}

fn val(v: &Value) -> Option<Val> {
    match v {
        Value::Boolean(b) => Some(Val::Bool(*b)),
        Value::Integer(i) => Some(Val::Int(*i)),
        Value::String(t) => Some(Val::Text(t.clone())),
        _ => None,
    }
}

fn unique<'a>(kind: &str, ids: impl Iterator<Item = &'a str>) -> Result<(), ModuleSetError> {
    let mut seen = std::collections::HashSet::new();
    for i in ids {
        if !seen.insert(i) {
            return Err(ModuleSetError::Duplicate(format!("{kind} {i}")));
        }
    }
    Ok(())
}

fn parse_one_repeat(t: &str, ctx: &str) -> Result<Repeat, ModuleSetError> {
    let bad = || ModuleSetError::Bad(format!("{ctx}.repeat"));
    Ok(match t {
        "per_unit" | "hoist_units" => Repeat::PerUnit,
        "per_direction" => Repeat::PerDirection,
        "per_device" => Repeat::PerDevice,
        "per_zone" => Repeat::PerZone,
        "per_drive" => Repeat::PerDrive("bridge".to_owned()),
        _ => {
            if let Some(m) = t
                .strip_prefix("motors.")
                .and_then(|r| r.strip_suffix(".per_drive"))
                .filter(|m| !m.is_empty())
            {
                Repeat::PerMotorPerDrive(m.to_owned())
            } else if let Some(m) = t.strip_prefix("per_drive:").filter(|m| !m.is_empty()) {
                Repeat::PerDrive(m.to_owned())
            } else if let Some(m) = t.strip_prefix("per_motor:").filter(|m| !m.is_empty()) {
                Repeat::PerMotor(m.to_owned())
            } else if let Some(k) = t.strip_prefix("per_input:").filter(|k| !k.is_empty()) {
                Repeat::PerInput(k.to_owned())
            } else if let Some(g) = t.strip_prefix("per_group:") {
                let names: Vec<String> = g.split(',').map(|x| x.trim().to_owned()).collect();
                if names.iter().any(String::is_empty) {
                    return Err(bad());
                }
                Repeat::PerGroup(names)
            } else if !t.is_empty()
                && !t.contains(char::is_whitespace)
                && !t.contains(',')
                && !t.contains(':')
            {
                // An integer, or the name of an integer context key.
                Repeat::PerInput(t.to_owned())
            } else {
                return Err(bad());
            }
        }
    })
}

/// Reads `per_unit,per_motor:crab` (nesting) and `per_group:a,b,c` (names): a comma starts a new
/// level only when the next piece begins with `per_`.
fn parse_repeats(t: &str, ctx: &str) -> Result<Vec<Repeat>, ModuleSetError> {
    let mut levels: Vec<String> = Vec::new();
    for piece in t.split(',') {
        let piece = piece.trim();
        if piece.starts_with("per_") || levels.is_empty() {
            levels.push(piece.to_owned());
        } else if let Some(last) = levels.last_mut() {
            last.push(',');
            last.push_str(piece);
        }
    }
    levels.iter().map(|l| parse_one_repeat(l, ctx)).collect()
}

/// `repeat` of a terminal or cable row: text or integer, as text.
fn row_repeat(r: &Value) -> String {
    match r.get("repeat") {
        Some(Value::Integer(n)) => n.to_string(),
        Some(Value::String(t)) => t.clone(),
        _ => String::new(),
    }
}

fn parse_page(p: &Value, module: &str) -> Result<PageTemplate, ModuleSetError> {
    let id = need(p, "id", module)?;
    let ctx = format!("{module}/{id}");
    let kind = match s(p, "kind").as_str() {
        "" | "circuit" => PageKind::Circuit,
        "report" => PageKind::Report,
        "layout" => PageKind::Layout,
        _ => return Err(ModuleSetError::Bad(format!("{ctx}.kind"))),
    };
    let repeat = match s(p, "repeat").as_str() {
        "" => Vec::new(),
        t => parse_repeats(t, &ctx)?,
    };
    let opt = |k: &str| Some(s(p, k)).filter(|x| !x.is_empty());
    let mut devices = Vec::new();
    for d in rows(p, "devices") {
        let col = d.get("col").and_then(Value::as_integer).unwrap_or(0);
        if col < 1 {
            return Err(ModuleSetError::Bad(format!("{ctx}.devices.col")));
        }
        let repeat = match d.get("repeat") {
            Some(Value::Integer(n)) => Some(n.to_string()),
            Some(Value::String(t)) => Some(t.clone()),
            _ => None,
        };
        // A device without an id is named by its tag letter in the wires.
        let id = Some(s(d, "id"))
            .filter(|x| !x.is_empty())
            .unwrap_or_else(|| s(d, "tag"));
        devices.push(DeviceRow {
            id,
            repeat,
            parent: Some(s(d, "parent")).filter(|x| !x.is_empty()),
            tag: need(d, "tag", &ctx)?,
            symbol: s(d, "symbol"),
            col: col as u32,
            guide: s(d, "guide"),
            slot: s(d, "slot"),
            note: s(d, "note"),
            when: when(d)?,
            block: d
                .get("block")
                .and_then(Value::as_integer)
                .and_then(|k| u32::try_from(k).ok())
                .filter(|k| *k >= 1),
            optional_pins: d
                .get("optional_pins")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default(),
            pass: d
                .get("pass")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_array)
                        .map(|g| {
                            g.iter()
                                .filter_map(|x| x.as_str().map(str::to_owned))
                                .collect()
                        })
                        .collect()
                })
                .unwrap_or_default(),
        });
    }
    let mut wires = Vec::new();
    for w in p
        .get("wires")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let bad = || ModuleSetError::Bad(format!("{ctx}.wires"));
        if w.is_table() {
            wires.push(Wire {
                from: need(w, "from", &ctx)?,
                to: need(w, "to", &ctx)?,
                note: s(w, "note"),
                when: when(w)?,
                cable: w.get("cable").and_then(Value::as_str).map(str::to_owned),
                cable_n: 0,
                potential: w
                    .get("potential")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
            });
            continue;
        }
        let a: Vec<String> = w
            .as_array()
            .ok_or_else(bad)?
            .iter()
            .map(|x| x.as_str().unwrap_or_default().to_owned())
            .collect();
        match a.as_slice() {
            [f, t] => wires.push(Wire {
                from: f.clone(),
                to: t.clone(),
                note: String::new(),
                when: Vec::new(),
                cable: None,
                cable_n: 0,
                potential: None,
            }),
            [f, t, n] => wires.push(Wire {
                from: f.clone(),
                to: t.clone(),
                note: n.clone(),
                when: Vec::new(),
                cable: None,
                cable_n: 0,
                potential: None,
            }),
            _ => return Err(bad()),
        }
    }
    let mut continues = Vec::new();
    for row in p
        .get("continues")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        match row.as_array().map(Vec::as_slice) {
            Some([Value::String(rail), Value::String(earlier)]) => {
                continues.push((rail.clone(), earlier.clone()));
            }
            _ => return Err(ModuleSetError::Bad(format!("{ctx}.continues"))),
        }
    }
    let ips = rows(p, "ips")
        .into_iter()
        .map(|r| {
            Ok(IpRow {
                name: need(r, "name", &ctx)?,
                partner: need(r, "partner", &ctx)?,
                when: when(r)?,
            })
        })
        .collect::<Result<Vec<_>, ModuleSetError>>()?;
    let terminals = rows(p, "terminals")
        .into_iter()
        .map(|r| {
            Ok(TerminalRow {
                strip: need(r, "strip", &ctx)?,
                func: s(r, "fn"),
                proposed: r.get("proposed").and_then(Value::as_bool).unwrap_or(false),
                repeat: Some(row_repeat(r)).filter(|x| !x.is_empty()),
                when: when(r)?,
            })
        })
        .collect::<Result<Vec<_>, ModuleSetError>>()?;
    let cables = rows(p, "cables")
        .into_iter()
        .map(|r| {
            Ok(CableRow {
                class: need(r, "class", &ctx)?,
                cores: s(r, "cores"),
                from: s(r, "from"),
                to: s(r, "to"),
                note: s(r, "note"),
                screened: r.get("screened").and_then(Value::as_bool).unwrap_or(false),
                repeat: Some(row_repeat(r)).filter(|x| !x.is_empty()),
                when: when(r)?,
            })
        })
        .collect::<Result<Vec<_>, ModuleSetError>>()?;
    Ok(PageTemplate {
        id,
        title: s(p, "title"),
        function: opt("function"),
        location: opt("location"),
        kind,
        when: when(p)?,
        repeat,
        guide_text: s(p, "guide_text"),
        explain: s(p, "explain"),
        devices,
        wires,
        continues,
        ips,
        terminals,
        cables,
    })
}

/// Module id match: exact, `prefix*`, or `x.*` (the module `x` and everything below it).
pub fn matches_id(pattern: &str, id: &str) -> bool {
    if let Some(base) = pattern.strip_suffix(".*") {
        // `x.*` matches `x` itself and everything below it.
        return id == base || id.starts_with(&format!("{base}."));
    }
    match pattern.strip_suffix('*') {
        Some(prefix) => id.starts_with(prefix),
        None => pattern == id,
    }
}

impl ModuleSet {
    /// Reads one file.
    pub fn parse(text: &str) -> Result<Self, ModuleSetError> {
        Self::parse_many(&[text])
    }

    /// Reads several files into one set.
    pub fn parse_many(texts: &[&str]) -> Result<Self, ModuleSetError> {
        let mut set = ModuleSet::default();
        for text in texts {
            let root = Value::Table(
                text.parse::<Table>()
                    .map_err(|e| ModuleSetError::Syntax(e.message().to_owned()))?,
            );
            let head = root
                .get("module_set")
                .ok_or_else(|| ModuleSetError::Missing("[module_set]".into()))?;
            set.ids.push(need(head, "id", "module_set")?);
            for (key, slot) in [
                ("requires_profile", &mut set.requires_profile),
                ("requires_rules", &mut set.requires_rules),
            ] {
                let v = s(head, key);
                if !v.is_empty() {
                    match slot {
                        Some(old) if *old != v => {
                            return Err(ModuleSetError::Bad(format!(
                                "{key} differs between files"
                            )));
                        }
                        _ => *slot = Some(v),
                    }
                }
            }
            for p in rows(&root, "param") {
                let name = need(p, "name", "param")?;
                let ty = match s(p, "type").as_str() {
                    "bool" => ParamType::Bool,
                    "int" => ParamType::Int,
                    "number" => ParamType::Number,
                    "enum" => ParamType::Enum,
                    "text" => ParamType::Text,
                    "rows" => ParamType::Rows,
                    _ => return Err(ModuleSetError::Bad(format!("param {name}.type"))),
                };
                let values = p
                    .get("values")
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(val).collect())
                    .unwrap_or_default();
                set.params.push(Param {
                    default: p.get("default").and_then(val),
                    name,
                    ty,
                    values,
                    doc: s(p, "doc"),
                });
            }
            for p in rows(&root, "part_slot") {
                set.part_slots.push(PartSlot {
                    id: need(p, "id", "part_slot")?,
                    kind: s(p, "kind"),
                    spec: s(p, "spec"),
                    basis: s(p, "basis"),
                    source: s(p, "source"),
                });
            }
            for c in rows(&root, "checklist") {
                set.checklist.push(need(c, "text", "checklist")?);
            }
            for m in rows(&root, "module") {
                let id = need(m, "id", "module")?;
                let mut variants = Vec::new();
                for v in rows(m, "variant") {
                    variants.push(Variant {
                        id: need(v, "id", &id)?,
                        title: s(v, "title"),
                        when: when(v)?,
                    });
                }
                unique(
                    &format!("variant of {id}"),
                    variants.iter().map(|v| v.id.as_str()),
                )?;
                let pages = rows(m, "page")
                    .into_iter()
                    .map(|p| parse_page(p, &id))
                    .collect::<Result<Vec<_>, _>>()?;
                unique(
                    &format!("page of {id}"),
                    pages.iter().map(|p| p.id.as_str()),
                )?;
                let tests = rows(m, "test")
                    .into_iter()
                    .map(|c| {
                        let variants_of_test = list(c, "variants");
                        if let Some(bad) = variants_of_test
                            .iter()
                            .find(|v| !variants.iter().any(|known| &&known.id == v))
                        {
                            return Err(ModuleSetError::Bad(format!(
                                "test of {id}: unknown variant {bad}"
                            )));
                        }
                        Ok(MachineTest {
                            text: need(c, "text", &id)?,
                            variants: variants_of_test,
                        })
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                set.modules.push(Module {
                    card: s(m, "card"),
                    title: s(m, "title"),
                    function: s(m, "function"),
                    location: s(m, "location"),
                    motion: Some(s(m, "motion")).filter(|x| !x.is_empty()).or_else(|| {
                        ["bridge", "crab", "hoist"]
                            .iter()
                            .find(|k| id.contains(*k))
                            .map(|k| (*k).to_owned())
                    }),
                    when: when(m)?,
                    excludes: list(m, "excludes"),
                    variants,
                    pages,
                    tests,
                    id,
                });
            }
        }
        unique("module", set.modules.iter().map(|m| m.id.as_str()))?;
        // A parameter may be declared in several files when the declarations agree.
        let mut kept: Vec<Param> = Vec::new();
        for p in std::mem::take(&mut set.params) {
            match kept.iter().find(|k| k.name == p.name) {
                Some(k) if k.ty == p.ty && k.default == p.default && k.values == p.values => {}
                _ => kept.push(p),
            }
        }
        set.params = kept;
        unique("param", set.params.iter().map(|p| p.name.as_str()))?;
        unique("part slot", set.part_slots.iter().map(|p| p.id.as_str()))?;
        Ok(set)
    }

    /// Unresolved references: `excludes` that match no module and interruption point partners that
    /// are neither a page of the set nor `ext:<id>`. Run it on the complete set of files.
    pub fn check_references(&self) -> Vec<String> {
        let mut out = Vec::new();
        for m in &self.modules {
            for e in &m.excludes {
                if !self.modules.iter().any(|o| matches_id(e, &o.id)) {
                    out.push(format!("{}: excludes `{e}` matches no module", m.id));
                }
            }
            for p in &m.pages {
                // A parent is `<page>.<device of that page>`: a parent that is no device
                // of any page would drop the part without a word.
                for d in &p.devices {
                    let Some(parent) = &d.parent else { continue };
                    let (pg, dev) = parent.split_once('.').unwrap_or(("", ""));
                    if !self.modules.iter().any(|o| {
                        o.pages
                            .iter()
                            .any(|q| q.id == pg && q.devices.iter().any(|x| x.id == dev))
                    }) {
                        out.push(format!(
                            "{}/{}: parent `{parent}` of `{}` is not a device of any page",
                            m.id, p.id, d.id
                        ));
                    }
                }
                for ip in &p.ips {
                    let known = ip.partner.starts_with("ext:")
                        || ip.partner.starts_with("outside:")
                        || ip.partner == BUS
                        || self
                            .modules
                            .iter()
                            .any(|o| o.pages.iter().any(|q| q.id == ip.partner));
                    if !known {
                        out.push(format!(
                            "{}/{}: partner `{}` is not a page",
                            m.id, p.id, ip.partner
                        ));
                    }
                }
            }
        }
        out
    }

    /// Strips and cable classes that the profile does not have and that are not marked
    /// `proposed`. Returns one text per finding.
    pub fn check_against_profile(&self, profile: &StandardProfile) -> Vec<String> {
        let mut out = Vec::new();
        for m in &self.modules {
            for p in &m.pages {
                for t in &p.terminals {
                    if !t.proposed && profile.strip(&t.strip).is_none() {
                        out.push(format!("{}/{}: unknown strip {}", m.id, p.id, t.strip));
                    }
                }
                for c in &p.cables {
                    if !profile.cable_classes.iter().any(|x| x.letter == c.class) {
                        out.push(format!(
                            "{}/{}: unknown cable class {}",
                            m.id, p.id, c.class
                        ));
                    }
                }
                for d in &p.devices {
                    if !profile.letters.iter().any(|(l, _)| *l == d.tag) {
                        out.push(format!(
                            "{}/{}: unknown device letters {}",
                            m.id, p.id, d.tag
                        ));
                    }
                    if !d.guide.is_empty()
                        && !profile.frame.guides.iter().any(|(r, _)| *r == d.guide)
                    {
                        out.push(format!("{}/{}: unknown guide {}", m.id, p.id, d.guide));
                    }
                }
            }
        }
        out
    }
}
