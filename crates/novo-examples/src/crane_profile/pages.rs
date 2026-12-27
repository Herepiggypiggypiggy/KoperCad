//! Expands module instances into numbered pages with tagged devices and paired interruption points.

use super::condition::{Context, Val, eval_all};
use super::module_set::{
    CableRow, DeviceRow, ModuleSet, PageKind, PageTemplate, Repeat, TerminalRow, Wire,
};
use super::naming::{TagSlot, device_tags, location};
use super::pairing::{BUS_PREFIX, Point, pair_scoped, same_page};
use super::profile::StandardProfile;
use super::resolve::Instance;

#[derive(Debug, Clone, PartialEq)]
pub struct Device {
    pub tag: String,
    pub letters: String,
    pub symbol: String,
    pub slot: String,
    pub guide: String,
    pub note: String,
    /// Page-local handle of the template device.
    pub id: String,
    /// Column of the template device on the page.
    pub col: u32,
    /// `<page id>.<device id>` of the parent device, if the template names one.
    pub parent: Option<String>,
    /// Pins that may stay unconnected.
    pub optional_pins: Vec<String>,
    /// Groups of pins that hand a potential on to each other.
    pub pass: Vec<Vec<String>>,
    /// The repeat of the per-motor terminal rows a strip device takes.
    pub block: Option<u32>,
    /// Function and location of the parent's page: a part takes the full tag of its parent.
    pub home: Option<(String, String)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    /// Continuous number in filing order, from 1.
    pub number: u32,
    /// Function code, for example `=WTRV`.
    pub function: String,
    pub location: String,
    pub title: String,
    pub kind: PageKind,
    pub module: String,
    pub template: String,
    pub crane: u32,
    /// Hoist unit and repeat index of this pass (used to match parent devices).
    pub unit: u32,
    pub n: u32,
    pub explain: String,
    pub guide_text: String,
    pub devices: Vec<Device>,
    pub wires: Vec<Wire>,
    pub terminals: Vec<TerminalRow>,
    pub cables: Vec<CableRow>,
    /// Full names of the interruption points on the page.
    pub points: Vec<String>,
    /// Those of `points` that leave the project: their partner is `outside:<what>` (an existing
    /// control, a machine that is not drawn here). They stay open by design and are listed as
    /// interface points, not as missing partners.
    pub interface_points: Vec<String>,
}

impl Page {
    /// A report or layout page the module set lists but the generator draws nothing on: the
    /// program's generated pages show that content.
    #[must_use]
    pub fn is_slot(&self) -> bool {
        self.kind != PageKind::Circuit
            && self.devices.is_empty()
            && self.wires.is_empty()
            && self.terminals.is_empty()
            && self.cables.is_empty()
            && self.points.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Report {
    /// Points without a partner (full name, page).
    pub unpaired: Vec<(String, u32)>,
    /// Points that leave the project on purpose (full name, page), see `Page::interface_points`.
    pub interface: Vec<(String, u32)>,
    /// Pairs whose two points sit on one page (full name, page).
    pub same_page: Vec<(String, u32)>,
    /// Devices whose `parent` did not resolve to a device of the module.
    pub unresolved_parents: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum BuildError {
    Condition(String),
    NoFunction {
        module: String,
        page: String,
    },
    NoLocation {
        crane: u32,
        unit: u32,
    },
    /// A device uses letters or a column that the profile does not allow.
    BadTag {
        template: String,
        letters: String,
        col: u32,
    },
    BadRepeat {
        template: String,
        key: String,
    },
}

impl std::fmt::Display for BuildError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Condition(c) => write!(f, "condition `{c}` cannot be read"),
            Self::NoFunction { module, page } => {
                write!(f, "page `{page}` of module `{module}` has no function code")
            }
            Self::NoLocation { crane, unit } => {
                write!(
                    f,
                    "the profile has no location for crane {crane} unit {unit}"
                )
            }
            Self::BadTag {
                template,
                letters,
                col,
            } => write!(
                f,
                "template `{template}`: letters `{letters}` or column {col} not allowed by the profile"
            ),
            Self::BadRepeat { template, key } => {
                write!(
                    f,
                    "template `{template}`: repeat count `{key}` is missing or not a number"
                )
            }
        }
    }
}

impl std::error::Error for BuildError {}

/// Evaluates conditions; `{n}` and `{unit}` inside a key name stand for the pass number and unit.
fn ev(w: &[String], ctx: &Context) -> Result<bool, BuildError> {
    let num = |k: &str| match ctx.get(k) {
        Some(Val::Int(n)) => n.to_string(),
        _ => String::new(),
    };
    let w: Vec<String> = w
        .iter()
        .map(|c| {
            if c.contains('{') {
                c.replace("{n}", &num("n")).replace("{unit}", &num("unit"))
            } else {
                c.clone()
            }
        })
        .collect();
    eval_all(&w, ctx).map_err(|e| BuildError::Condition(e.to_string()))
}

/// One pass of a (possibly nested) repeated page.
#[derive(Clone)]
struct Pass {
    n: u32,
    unit: u32,
    dir: &'static str,
    group: String,
    /// True when a `per_unit` level set the hoist unit.
    unit_set: bool,
    /// Set by a `per_motor` level: `n` is the motor number.
    motor_level: bool,
    /// Set by a `per_drive` level: `n` is the drive number.
    drive_level: bool,
}

fn count(ctx: &Context, key: &str, template: &str) -> Result<u32, BuildError> {
    match ctx.get(key) {
        Some(Val::Int(n)) if *n >= 0 => Ok(*n as u32),
        _ => Err(BuildError::BadRepeat {
            template: template.to_owned(),
            key: key.to_owned(),
        }),
    }
}

fn drives(ctx: &Context, motion: &str) -> u32 {
    let key = if motion == "bridge" {
        "drives.count".to_owned()
    } else {
        format!("drives.{motion}.count")
    };
    match ctx.get(&key) {
        Some(Val::Int(n)) if *n >= 1 => *n as u32,
        _ => 1,
    }
}

fn per_drive(ctx: &Context, motion: &str, template: &str) -> Result<u32, BuildError> {
    Ok(count(ctx, &format!("motors.{motion}.count"), template)? / drives(ctx, motion))
}

/// Count of a device, terminal or cable `repeat`: an integer, a context key, or a comma product of
/// `per_unit`, `hoist_units`, `per_drive`, `per_motor:<m>` and `motors.<m>.per_drive`.
fn count_expr(text: &str, ctx: &Context, template: &str) -> Result<u32, BuildError> {
    let mut total = 1u32;
    for part in text.split(',') {
        let part = part.trim();
        let n = if let Ok(n) = part.parse::<u32>() {
            n
        } else if part == "per_unit" || part == "hoist_units" {
            count(ctx, "hoist_units", template)?
        } else if part == "per_direction" {
            2
        } else if part == "per_drive" {
            drives(ctx, "bridge")
        } else if let Some(m) = part.strip_prefix("per_drive:") {
            drives(ctx, m)
        } else if let Some(m) = part.strip_prefix("per_motor:") {
            count(ctx, &format!("motors.{m}.count"), template)?
        } else if let Some(m) = part
            .strip_prefix("motors.")
            .and_then(|r| r.strip_suffix(".per_drive"))
        {
            per_drive(ctx, m, template)?
        } else {
            count(ctx, part, template)?
        };
        total *= n;
    }
    Ok(total)
}

fn passes(t: &PageTemplate, ctx: &Context) -> Result<Vec<Pass>, BuildError> {
    let unit0 = match ctx.get("unit") {
        Some(Val::Int(u)) if *u > 0 => *u as u32,
        _ => 1,
    };
    let mut out = vec![Pass {
        n: 1,
        unit: unit0,
        dir: "",
        group: String::new(),
        unit_set: false,
        motor_level: false,
        drive_level: false,
    }];
    for level in &t.repeat {
        let mut next = Vec::new();
        for base in &out {
            let counted = |key: &str| count(ctx, key, &t.id);
            let mut push_n = |total: u32, f: &dyn Fn(Pass) -> Pass| {
                for n in 1..=total {
                    next.push(f(Pass { n, ..base.clone() }));
                }
            };
            match level {
                Repeat::PerUnit => {
                    for u in 1..=counted("hoist_units")? {
                        next.push(Pass {
                            n: u,
                            unit: u,
                            unit_set: true,
                            ..base.clone()
                        });
                    }
                }
                Repeat::PerMotor(m) => push_n(counted(&format!("motors.{m}.count"))?, &|p| Pass {
                    motor_level: true,
                    ..p
                }),
                Repeat::PerMotorPerDrive(m) => push_n(per_drive(ctx, m, &t.id)?, &|p| p),
                Repeat::PerDirection => {
                    for (n, dir) in [(1, "forward"), (2, "backward")] {
                        next.push(Pass {
                            n,
                            dir,
                            ..base.clone()
                        });
                    }
                }
                Repeat::PerDrive(m) => push_n(drives(ctx, m), &|p| Pass {
                    drive_level: true,
                    ..p
                }),
                Repeat::PerDevice => push_n(counted("devices.count")?, &|p| p),
                Repeat::PerZone => push_n(counted("zones.count")?, &|p| p),
                Repeat::PerInput(k) => match (k.parse::<u32>(), ctx.get(k)) {
                    (Ok(n), _) => push_n(n, &|p| p),
                    // A text value is a comma list: one pass per entry, `{input}` is the entry.
                    (_, Some(Val::Text(list))) => {
                        for (i, item) in list
                            .split(',')
                            .map(str::trim)
                            .filter(|x| !x.is_empty())
                            .enumerate()
                        {
                            next.push(Pass {
                                n: i as u32 + 1,
                                group: item.to_owned(),
                                ..base.clone()
                            });
                        }
                    }
                    _ => push_n(counted(k)?, &|p| p),
                },
                Repeat::PerGroup(names) => {
                    for (i, g) in names.iter().enumerate() {
                        next.push(Pass {
                            n: i as u32 + 1,
                            group: g.clone(),
                            ..base.clone()
                        });
                    }
                }
            }
        }
        out = next;
    }
    Ok(out)
}

/// What the placeholders of one pass are replaced with.
struct Fmt<'a> {
    crane: u32,
    pass: &'a Pass,
    ctx: &'a Context,
    motion: &'a str,
}

impl Fmt<'_> {
    fn panel(&self) -> i64 {
        match self.ctx.get("panel") {
            Some(Val::Int(p)) => *p,
            _ => 1,
        }
    }

    /// PTC chain segments of a drive: `(sa, sb, s0, s9)`. A drive with `m` motors has `m + 1`
    /// segments; motor `i` of drive `k` sits between segments `a` and `a + 1`.
    fn chain(&self) -> (u32, u32, u32, u32) {
        let total = match self.ctx.get(&format!("motors.{}.count", self.motion)) {
            Some(Val::Int(n)) if *n >= 1 => *n as u32,
            _ => 1,
        };
        let g = if self.motion == "bridge" {
            drives(self.ctx, "bridge")
        } else {
            1
        };
        let m = (total / g).max(1);
        let (k, i) = if self.pass.motor_level {
            ((self.pass.n - 1) / m + 1, (self.pass.n - 1) % m + 1)
        } else if self.pass.drive_level {
            (self.pass.n, 1)
        } else {
            (1, 1)
        };
        let base = (k - 1) * (m + 1);
        (base + i, base + i + 1, base + 1, base + m + 1)
    }

    fn fill(&self, text: &str) -> String {
        let p = self.pass;
        let mut t = text
            .replace("{crane}", &self.crane.to_string())
            .replace("{unit}", &p.unit.to_string())
            .replace("{panel}", &self.panel().to_string())
            .replace("{drive}", &p.n.to_string())
            .replace("{nn}", &format!("{:02}", p.n))
            .replace("{n}", &p.n.to_string())
            .replace("{dir}", p.dir)
            .replace("{group}", &p.group)
            .replace("{input}", &p.group.to_lowercase())
            .replace("{INPUT}", &p.group.to_uppercase());
        if t.contains("{drive_role}") {
            // The structure role of the drive's motion: travel by default.
            let role = match self.motion {
                "crab" => format!("V{}CRB", p.unit.max(1)),
                "hoist" => format!("V{}HST", p.unit.max(1)),
                _ => "WTRV".to_owned(),
            };
            t = t.replace("{drive_role}", &role);
        }
        if t.contains("{feed}") {
            let letter = (b'C' + (p.unit.max(1) - 1).min(22) as u8) as char;
            t = t.replace("{feed}", &format!("M{letter}"));
        }
        if t.contains("{xpanel}") {
            // The panel of external device `n`: the crab cabinet of the hoist unit or the crane cabinet.
            let crab = matches!(
                self.ctx.get(&format!("ext.{}.panel", p.n)),
                Some(Val::Text(t)) if t == "crab"
            );
            let x = if crab {
                format!("H{}P1", p.unit)
            } else {
                "P1".to_owned()
            };
            t = t.replace("{xpanel}", &x);
        }
        if t.contains("{lpanel}") {
            // The status lamp relays share the crane panel, or sit in their own section when the
            // generator found that the panel does not fit them (`panel.lamps_section`).
            let own = matches!(self.ctx.get("panel.lamps_section"), Some(Val::Bool(true)));
            t = t.replace("{lpanel}", if own { "LP1" } else { "P1" });
        }
        if t.contains("{upanel}") {
            let crab = matches!(self.ctx.get("panel.crab_cabinet"), Some(Val::Bool(true)));
            let up = if crab {
                format!("H{}P1", p.unit)
            } else {
                "P1".to_owned()
            };
            t = t.replace("{upanel}", &up);
        }
        if t.contains("{s") {
            let (sa, sb, s0, s9) = self.chain();
            for (k, v) in [("sa", sa), ("sb", sb), ("s0", s0), ("s9", s9)] {
                t = t.replace(&format!("{{{k}}}"), &format!("{v:02}"));
            }
        }
        t
    }
}

fn with_prefix(text: String, prefix: char) -> String {
    if text.starts_with(prefix) {
        text
    } else {
        format!("{prefix}{text}")
    }
}

/// Device handle of a wire endpoint, if it names a device (not a rail, strip, point or `PE`).
fn handle(endpoint: &str) -> Vec<&str> {
    endpoint
        .split('&')
        .map(str::trim)
        .filter(|e| {
            !(e.starts_with("rail:")
                || e.starts_with("term:")
                || e.starts_with("ext:")
                || e.starts_with("ip:")
                || *e == "PE")
        })
        .filter_map(|e| e.split('.').next())
        .collect()
}

/// A page before numbering and tagging.
struct RawPage {
    page: Page,
    devices: Vec<DeviceRow>,
}

/// The page groups that open a crane's drawing set, the incoming supply first and then the control
/// supply. Every other group follows by its code.
pub(super) const GROUPS_FIRST: [&str; 2] = ["WSUP", "WCTL"];

fn group_rank(function: &str) -> usize {
    let code = function.trim_start_matches('=');
    GROUPS_FIRST
        .iter()
        .position(|g| *g == code)
        .unwrap_or(GROUPS_FIRST.len())
}

/// Builds the pages of all instances, sorted by [`GROUPS_FIRST`], then function code, crane and template order,
/// numbered from 1, devices tagged by page and column, interruption points paired.
pub fn build_pages(
    set: &ModuleSet,
    profile: &StandardProfile,
    instances: &[Instance],
) -> Result<(Vec<Page>, Report), BuildError> {
    let mut raw: Vec<RawPage> = Vec::new();
    let active: Vec<&str> = instances.iter().map(|i| i.module.as_str()).collect();
    for inst in instances {
        let module = set
            .modules
            .iter()
            .find(|m| m.id == inst.module)
            .expect("instance of a known module");
        let motion = module.motion.clone().unwrap_or_default();
        for t in &module.pages {
            for pass in passes(t, &inst.ctx)? {
                let mut ctx = inst.ctx.clone();
                ctx.insert("n".into(), i64::from(pass.n).into());
                ctx.insert("unit".into(), i64::from(pass.unit).into());
                if !ev(&t.when, &ctx)? {
                    continue;
                }
                ctx.insert("dir".into(), Val::Text(pass.dir.to_owned()));
                let fmt = Fmt {
                    crane: inst.crane,
                    pass: &pass,
                    ctx: &ctx,
                    motion: &motion,
                };
                let f = |x: &str| fmt.fill(x);
                let function = t
                    .function
                    .clone()
                    .unwrap_or_else(|| module.function.clone());
                if function.is_empty() {
                    return Err(BuildError::NoFunction {
                        module: module.id.clone(),
                        page: t.id.clone(),
                    });
                }
                let function = with_prefix(f(&function), '=');
                let loc = t
                    .location
                    .clone()
                    .unwrap_or_else(|| module.location.clone());
                let loc = if loc.is_empty() {
                    location(
                        inst.crane,
                        if pass.unit_set { pass.unit } else { 0 },
                        profile,
                    )
                    .ok_or(BuildError::NoLocation {
                        crane: inst.crane,
                        unit: pass.unit,
                    })?
                } else {
                    with_prefix(f(&loc), '+')
                };
                let mut devices = Vec::new();
                let mut dev_count = std::collections::HashMap::new();
                for d in &t.devices {
                    if !ev(&d.when, &ctx)? {
                        continue;
                    }
                    let times = match &d.repeat {
                        None => 1,
                        Some(r) => count_expr(r, &ctx, &t.id)?,
                    };
                    if !d.id.is_empty() && times > 0 {
                        dev_count.insert(d.id.as_str(), (times, d.repeat.is_some()));
                    }
                    for _ in 0..times {
                        devices.push(d.clone());
                    }
                }
                // A wire is dropped when its own condition fails or when an endpoint names a
                // declared device handle that is not placed on this pass. A wire that touches a
                // repeated device is made once per repeat index.
                let declared: std::collections::HashSet<&str> = t
                    .devices
                    .iter()
                    .filter(|d| !d.id.is_empty())
                    .map(|d| d.id.as_str())
                    .collect();
                let mut wires = Vec::new();
                for w in &t.wires {
                    if !ev(&w.when, &ctx)? {
                        continue;
                    }
                    let handles: Vec<&str> =
                        handle(&w.from).into_iter().chain(handle(&w.to)).collect();
                    if handles
                        .iter()
                        .any(|h| declared.contains(h) && !dev_count.contains_key(h))
                    {
                        continue;
                    }
                    let repeated = handles
                        .iter()
                        .find_map(|h| dev_count.get(h).filter(|(_, rep)| *rep).map(|(n, _)| *n));
                    match repeated {
                        None => wires.push(Wire {
                            from: f(&w.from),
                            to: f(&w.to),
                            note: f(&w.note),
                            when: Vec::new(),
                            cable: w.cable.clone(),
                            cable_n: 0,
                            potential: w.potential.clone(),
                        }),
                        Some(times) => {
                            for i in 1..=times {
                                let p = Pass {
                                    n: i,
                                    ..pass.clone()
                                };
                                let g = Fmt {
                                    pass: &p,
                                    ..fmt_of(&fmt)
                                };
                                wires.push(Wire {
                                    from: g.fill(&w.from),
                                    to: g.fill(&w.to),
                                    note: g.fill(&w.note),
                                    when: Vec::new(),
                                    cable: w.cable.clone(),
                                    cable_n: i,
                                    potential: w.potential.clone(),
                                });
                            }
                        }
                    }
                }
                let mut terminals = Vec::new();
                for x in &t.terminals {
                    if !ev(&x.when, &ctx)? {
                        continue;
                    }
                    let times = match &x.repeat {
                        None => 1,
                        Some(r) => count_expr(r, &ctx, &t.id)?,
                    };
                    for i in 1..=times {
                        let p = Pass {
                            n: if x.repeat.is_some() { i } else { pass.n },
                            ..pass.clone()
                        };
                        let g = Fmt {
                            pass: &p,
                            ..fmt_of(&fmt)
                        };
                        terminals.push(TerminalRow {
                            strip: x.strip.clone(),
                            func: g.fill(&x.func),
                            proposed: x.proposed,
                            repeat: None,
                            when: Vec::new(),
                        });
                    }
                }
                let mut cables = Vec::new();
                for c in &t.cables {
                    if !ev(&c.when, &ctx)? {
                        continue;
                    }
                    let times = match &c.repeat {
                        None => 1,
                        Some(r) => count_expr(r, &ctx, &t.id)?,
                    };
                    for i in 1..=times {
                        let p = Pass {
                            n: if c.repeat.is_some() { i } else { pass.n },
                            ..pass.clone()
                        };
                        let g = Fmt {
                            pass: &p,
                            ..fmt_of(&fmt)
                        };
                        cables.push(CableRow {
                            class: c.class.clone(),
                            cores: c.cores.clone(),
                            from: g.fill(&c.from),
                            to: g.fill(&c.to),
                            note: g.fill(&c.note),
                            screened: c.screened,
                            repeat: None,
                            when: Vec::new(),
                        });
                    }
                }
                let mut points = Vec::new();
                let mut interface_points = Vec::new();
                for ip in &t.ips {
                    if ev(&ip.when, &ctx)? {
                        points.push(f(&ip.name));
                        let addition = matches!(
                            inst.ctx.get("crane.kind"),
                            Some(Val::Text(k)) if matches!(k.as_str(), "addon" | "tandem_addon" | "extension")
                        );
                        if leaves_project(&ip.partner)
                            || (addition && partner_module_not_drawn(&ip.partner, set, &active))
                        {
                            interface_points.push(f(&ip.name));
                        }
                    }
                }
                raw.push(RawPage {
                    page: Page {
                        number: 0,
                        function,
                        location: loc,
                        title: f(&t.title),
                        kind: t.kind.clone(),
                        module: module.id.clone(),
                        template: t.id.clone(),
                        crane: inst.crane,
                        unit: pass.unit,
                        n: pass.n,
                        explain: f(&t.explain),
                        guide_text: f(&t.guide_text),
                        devices: Vec::new(),
                        wires,
                        terminals,
                        cables,
                        points,
                        interface_points,
                    },
                    devices,
                });
            }
        }
    }
    // Stable sort keeps template order inside one function code and crane.
    let key = |p: &Page| (group_rank(&p.function), p.function.clone(), p.crane);
    raw.sort_by_key(|r| key(&r.page));
    let mut out = Vec::with_capacity(raw.len());
    let mut all_points: Vec<Point> = Vec::new();
    let mut point_scope: Vec<(u32, u32)> = Vec::new();
    // Pages with nothing on them (report and layout slots, which a generated page covers) are not
    // drawn, so they take their numbers after the drawn pages and leave no gap in them.
    let (mut drawn, mut slot) = (
        0,
        raw.iter()
            .filter(|r| !(r.page.is_slot() && r.devices.is_empty()))
            .count() as u32,
    );
    for RawPage { mut page, devices } in raw {
        let n = if page.is_slot() && devices.is_empty() {
            &mut slot
        } else {
            &mut drawn
        };
        *n += 1;
        page.number = *n;
        // Devices with a parent take the parent's tag later and do not use up a number here.
        let slots: Vec<TagSlot> = devices
            .iter()
            .filter(|d| d.parent.is_none())
            .map(|d| TagSlot {
                letters: d.tag.clone(),
                page: page.number,
                col: d.col,
            })
            .collect();
        let mut tags = device_tags(&slots, profile).into_iter();
        for d in devices {
            let tag = if d.parent.is_some() {
                String::new()
            } else {
                tags.next().flatten().ok_or_else(|| BuildError::BadTag {
                    template: page.template.clone(),
                    letters: d.tag.clone(),
                    col: d.col,
                })?
            };
            page.devices.push(Device {
                tag,
                letters: d.tag,
                symbol: d.symbol,
                slot: d.slot,
                guide: d.guide,
                note: d.note,
                id: d.id,
                col: d.col,
                parent: d.parent,
                optional_pins: d.optional_pins,
                pass: d.pass,
                block: d.block,
                home: None,
            });
        }
        // A collecting line has no pairs: see `BUS_PREFIX`.
        for p in page.points.iter().filter(|p| !p.starts_with(BUS_PREFIX)) {
            all_points.push(Point {
                name: p.clone(),
                page: page.number,
            });
            point_scope.push((page.crane, page.unit));
        }
        out.push(page);
    }
    // Parent devices: take the tag of the parent on the matching page pass of the same module.
    // A device whose parent page is not in the project (an option that is off) is dropped with
    // its wires; a parent page that exists without that device is reported.
    // A parent may itself be a part of another device (a coil on the page of its contacts): the
    // parents of parentless devices are resolved first, then the chained ones.
    let mut unresolved = Vec::new();
    let page_count = out.len();
    for (pi, stage) in (0..2).flat_map(|stage| (0..page_count).map(move |pi| (pi, stage))) {
        let mut dropped: Vec<String> = Vec::new();
        for di in 0..out[pi].devices.len() {
            let Some(parent) = out[pi].devices[di].parent.clone() else {
                continue;
            };
            let (pg, dev) = parent.split_once('.').unwrap_or(("", ""));
            let me = (
                out[pi].module.clone(),
                out[pi].crane,
                out[pi].unit,
                out[pi].n,
            );
            // The parent page of the same module first; a part of an option may also hang on a
            // page of another module (the contacts of a core coil), of the same crane.
            let own = out
                .iter()
                .any(|q| q.module == me.0 && q.crane == me.1 && q.template == pg);
            let page_exists = own || out.iter().any(|q| q.crane == me.1 && q.template == pg);
            // The k-th copy of a repeated device takes the tag of the k-th copy of its parent.
            let copy = out[pi].devices[..di]
                .iter()
                .filter(|d| d.id == out[pi].devices[di].id)
                .count();
            let find = |exact: bool| {
                out.iter().find_map(|q| {
                    let same = (q.module == me.0 || !own) && q.crane == me.1 && q.template == pg;
                    let pass = !exact || (q.unit == me.2 && q.n == me.3);
                    (same && pass)
                        .then(|| {
                            let mut with_id = q.devices.iter().filter(|d| d.id == dev);
                            let kth = with_id.clone().nth(copy);
                            kth.or_else(|| with_id.next())
                        })
                        .flatten()
                        .map(|d| {
                            (
                                d.tag.clone(),
                                d.parent.is_some(),
                                d.home
                                    .clone()
                                    .unwrap_or_else(|| (q.function.clone(), q.location.clone())),
                            )
                        })
                })
            };
            match find(true).or_else(|| find(false)) {
                // The chained ones wait for the second stage.
                Some((_, chained, _)) if chained != (stage == 1) => {}
                Some((tag, _, home)) => {
                    out[pi].devices[di].tag = tag;
                    out[pi].devices[di].home = Some(home);
                }
                None => {
                    if page_exists {
                        unresolved.push(format!(
                            "{}/{}: {}",
                            out[pi].module, out[pi].template, parent
                        ));
                        // Reported; the device and its wires are left out so no tag is invalid.
                        dropped.push(out[pi].devices[di].id.clone());
                    } else {
                        dropped.push(out[pi].devices[di].id.clone());
                    }
                }
            }
        }
        if !dropped.is_empty() {
            let page = &mut out[pi];
            page.devices.retain(|d| !dropped.contains(&d.id));
            let touches = |end: &str| {
                end.split('&').any(|p| {
                    let h = p.trim().split('.').next().unwrap_or("");
                    dropped.iter().any(|d| d == h)
                })
            };
            page.wires.retain(|w| !touches(&w.from) && !touches(&w.to));
        }
    }
    let (pairs, left) = pair_scoped(&all_points, &point_scope);
    let leaves = |i: usize| {
        out.iter().any(|pg| {
            pg.number == all_points[i].page && pg.interface_points.contains(&all_points[i].name)
        })
    };
    let report = Report {
        unpaired: left
            .iter()
            .filter(|&&i| !leaves(i))
            .map(|&i| (all_points[i].name.clone(), all_points[i].page))
            .collect(),
        interface: left
            .iter()
            .filter(|&&i| leaves(i))
            .map(|&i| (all_points[i].name.clone(), all_points[i].page))
            .collect(),
        same_page: same_page(&all_points, &pairs)
            .into_iter()
            .map(|[a, _]| (all_points[a].name.clone(), all_points[a].page))
            .collect(),
        unresolved_parents: unresolved,
    };
    Ok((out, report))
}

/// A partner `outside:<what>` is a point whose other end is outside the project (an existing
/// control, a machine that is not drawn here). It stays open by design.
fn leaves_project(partner: &str) -> bool {
    partner.starts_with("outside:")
}

/// In an addition (add-on, tandem add-on, extension) the core modules of the crane are not drawn:
/// the supply, control and E-stop are the existing ones. A partner `ext:<module>` whose module is
/// one of the kit's but has no instance of its own in this project is therefore outside it, and its point is
/// an interface point named in the report, not a missing partner. A partner that names no module of
/// the kit (a partner project, supplied sheets) and one whose module is drawn are not covered.
fn partner_module_not_drawn(partner: &str, set: &ModuleSet, active: &[&str]) -> bool {
    let Some(module) = partner.strip_prefix("ext:") else {
        return false;
    };
    set.modules.iter().any(|m| m.id == module) && !active.contains(&module)
}

fn fmt_of<'a>(f: &Fmt<'a>) -> Fmt<'a> {
    Fmt {
        crane: f.crane,
        pass: f.pass,
        ctx: f.ctx,
        motion: f.motion,
    }
}
