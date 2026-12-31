//! Wire production: the cut list a wire-processing machine or a wireman
//! works from, with end processing, labels, wire stock, ferrules and the
//! duct fill the lengths were routed with.

use std::collections::BTreeMap;

use novo_core::{
    AnyId, CableId, Device, DeviceId, PinRef, Project, Rail, StructureId, SymbolRole, WireId,
};
use novo_core::{Value, natural_cmp};

use crate::CsvOptions;
use crate::bench::FerruleStandard;
use crate::lengths::{self, Connection as Measured};
use crate::order::join_distinct;
use crate::report::{Dependencies, Report};
use crate::table::{Cell, Column, ReportOutput, Section};
use crate::termination::{Termination, TerminationKind, stated_sleeve, stated_termination};
use crate::wires::items;

/// Part property that gives the length a clamp or connector needs stripped.
pub const STRIP_LENGTH_KEY: &str = "strip_mm";
/// Wire property that states the end processing in words (`Ring lug M5`) and
/// replaces the proposed one at both ends.
pub const END_PROCESSING_KEY: &str = "end_processing";
/// Wire property that turns the ferrule off (`none`) or names the one to use.
pub const FERRULE_KEY: &str = "ferrule";

/// Where a strip length came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StripBasis {
    /// The wire states it (the `end_processing` or `ferrule` property).
    Stated,
    /// The part of the device the wire ends on gives it.
    Part,
    /// A typical value for the cross-section (see [`typical_strip_mm`]).
    Typical,
    /// The cross-section of the wire is unknown, so no strip length is
    /// proposed.
    Unknown,
}

impl StripBasis {
    pub fn text(self) -> &'static str {
        match self {
            StripBasis::Stated => "stated",
            StripBasis::Part => "part",
            StripBasis::Typical => "typical",
            StripBasis::Unknown => "unknown",
        }
    }
}

/// Typical strip length for a conductor of the given cross-section, which is
/// also the ferrule's contact length. A planning value in line with the usual
/// sleeve ranges (8 mm up to 1 mm2, 10 mm to 4 mm2, 12 mm to 16 mm2, 16 mm
/// to 35 mm2, 20 mm to 50 mm2, 24 mm above): the clamp's own data wins, and
/// a part can give it in [`STRIP_LENGTH_KEY`].
pub fn typical_strip_mm(cross_section_mm2: f64) -> f64 {
    match cross_section_mm2 {
        s if s <= 1.0 => 8.0,
        s if s <= 4.0 => 10.0,
        s if s <= 16.0 => 12.0,
        s if s <= 35.0 => 16.0,
        s if s <= 50.0 => 20.0,
        _ => 24.0,
    }
}

/// The ferrule of a conductor, `A1.5-10`: the standard's size for it and the
/// contact length. `None` when the standard has no size that fits (a 50 mm²
/// conductor), so the end shows the strip length and no ferrule that does
/// not exist.
fn ferrule_name(
    standard: &FerruleStandard,
    section: Option<f64>,
    strip_mm: Option<f64>,
) -> Option<String> {
    let size = standard.lookup(section?)?;
    Some(format!(
        "A{}-{}",
        number_text(size.mm2),
        number_text(strip_mm?)
    ))
}

/// One end of a wire to be produced.
#[derive(Debug, Clone, PartialEq)]
pub struct WireEnd {
    pub pin: PinRef,
    /// `=A1+CAB-K1:13`.
    pub designation: String,
    /// Length to strip; `None` when the cross-section is unknown.
    pub strip_mm: Option<f64>,
    pub strip_basis: StripBasis,
    /// Ferrule designation (`A1.5-10`: cross-section and contact length), or
    /// `None` when the wire is marked without one or its size is unknown.
    pub ferrule: Option<String>,
    /// What is done to this end, in words: `Ferrule A1.5-10`, `Strip 10`,
    /// or the wire's stated processing (`Ring lug M5`).
    pub processing: String,
    /// Where the processing came from: `stated`, `part`, `typical` or
    /// `unknown` (no cross-section, so nothing is proposed).
    pub processing_basis: StripBasis,
    /// How the end is finished: the termination the designer stated for this
    /// end, else what the bench proposes (a ferrule, a stated free-text
    /// processing, or a bare end).
    pub termination: Termination,
    /// Label text for the flag at this end: the wire number and where the
    /// other end goes.
    pub label: String,
}

impl WireEnd {
    /// What the bench sheet shows for the end's sleeve or terminal: the
    /// ferrule, else the wire's stated processing, else nothing.
    pub fn sleeve_text(&self) -> Option<String> {
        self.ferrule.clone().or_else(|| {
            (self.processing_basis == StripBasis::Stated).then(|| self.processing.clone())
        })
    }
}

impl WireCutJob {
    /// `B2 #3`: the bundle and the place in it, or `None` when not routed.
    pub fn bundle_text(&self) -> Option<String> {
        Some(format!("B{} #{}", self.bundle?, self.sequence?))
    }
}

/// One wire to cut, in production order.
#[derive(Debug, Clone, PartialEq)]
pub struct WireCutJob {
    /// The drawn wires that make this connection.
    pub wires: Vec<WireId>,
    pub number: String,
    /// The text printed on the sleeve or flag: the stated sleeve text, else
    /// the wire number. The schedules keep the number.
    pub sleeve: String,
    pub cross_section_mm2: Option<f64>,
    /// How many equal pieces are cut: the wire's `parallel` property (cables in parallel), else 1.
    pub pieces: u32,
    pub colour: String,
    /// The wire's routed length with the service loops, in whole millimetres
    /// (the wire list's cut length).
    pub length_mm: f64,
    /// What the machine cuts: the routed length plus the termination
    /// allowance at both ends, the same rule as the cut list.
    pub cut_mm: f64,
    /// How the length was found: `routed`, `routed, no depth`, `free air`,
    /// `door, no gap` or `estimate`.
    pub basis: String,
    pub end_a: WireEnd,
    pub end_b: WireEnd,
    /// The ducts the wire lies in, in order; empty when it is not routed.
    pub ducts: Vec<u64>,
    /// Where the wire runs on its plate, `None` when it was not routed on one.
    pub path: Option<crate::lengths::RunPath>,
    /// The ducts as short names (`D1 > D3`), in wire order from end A to end
    /// B; `not routed` when the wire lies in no duct.
    pub track: String,
    /// The ducts of the track as `(D1, +CAB duct at 80, 120)`: the short name
    /// and where the duct is, so a printed track can be found on the plate.
    pub track_ducts: Vec<(String, String)>,
    /// Wires that lie in the same ducts in the same order (either way round)
    /// are one bundle, numbered from 1 by track; `None` when not routed.
    pub bundle: Option<u32>,
    /// The order the wire is laid in its bundle: longest first, from 1.
    pub sequence: Option<u32>,
    /// `A>B along track` for a routed wire, `A>B as listed` otherwise. End A
    /// is the end the wire list names first; it does not say which end is
    /// the supply.
    pub direction: String,
    /// The cable this wire is a core of (the longest, when its wires lie in
    /// several). Cores are cut from the cable, not from hookup wire stock,
    /// so they do not add to the metres of wire to pull: see [`cable_runs`].
    pub cable: Option<CableId>,
}

/// A cable to buy once: its cores are jobs in the list, but the cable counts
/// one time.
#[derive(Debug, Clone, PartialEq)]
pub struct CableRun {
    pub cable: CableId,
    pub tag: String,
    /// Cores of this cable that are wires to cut (a core drawn in several
    /// pieces counts once).
    pub cores: usize,
    /// The cable as bought, in millimetres: its stated length, else the
    /// longest core's length.
    pub length_mm: f64,
    /// Whether the cable states its length (Length (m) in its properties);
    /// otherwise `length_mm` is an estimate from the longest core.
    pub stated: bool,
    /// How many equal cables run side by side as one (`parallel` on the cable): `length_mm` is the length
    /// of each.
    pub count: u32,
}

impl CableRun {
    /// Metres to buy in all: the length of one cable rounded up to 0.1 m (as in the bench cut list
    /// and the wire production workbook), times the cables of a run in parallel. Rounded once, so
    /// the total is always the printed length times the number.
    pub fn metres(&self) -> f64 {
        (self.metres_each() * f64::from(self.count.max(1)) * 10.0).round() / 10.0
    }

    /// The length of one cable, rounded up to 0.1 m.
    pub fn metres_each(&self) -> f64 {
        (self.length_mm / 1000.0 * 10.0).ceil() / 10.0
    }

    /// `36 m`, or `3 x 12 m = 36 m` for a run of cables in parallel.
    pub fn metres_text(&self) -> String {
        if self.count > 1 {
            format!(
                "{} x {} m = {} m",
                self.count,
                crate::bench::number_text(self.metres_each()),
                crate::bench::number_text(self.metres())
            )
        } else {
            format!("{} m", crate::bench::number_text(self.metres()))
        }
    }

    /// `stated` or `estimated`, for the Length basis column.
    pub fn basis(&self) -> &'static str {
        if self.stated { "stated" } else { "estimated" }
    }
}

/// The cables the jobs are cores of, one entry each, in tag order.
pub fn cable_runs(project: &Project, jobs: &[WireCutJob]) -> Vec<CableRun> {
    let mut runs: BTreeMap<CableId, CableRun> = BTreeMap::new();
    let mut cores: BTreeMap<CableId, std::collections::BTreeSet<usize>> = BTreeMap::new();
    for j in jobs {
        let Some(id) = j.cable else { continue };
        let Some(cable) = project.cable(id) else {
            continue;
        };
        let stated = cable
            .length_m
            .filter(|m| crate::lengths::usable_cable_m(*m))
            .map(|m| m * 1000.0);
        let run = runs.entry(id).or_insert_with(|| CableRun {
            cable: id,
            tag: cable.tag.to_string(),
            cores: 0,
            length_mm: stated.unwrap_or(0.0),
            stated: stated.is_some(),
            count: novo_core::parallel_count(&cable.properties),
        });
        // Distinct cores; a connection with no core index counts as one.
        let seen = cores.entry(id).or_default();
        let indexes: Vec<usize> = j
            .wires
            .iter()
            .filter_map(|w| project.core_of_wire(*w))
            .filter(|(c, _)| *c == id)
            .map(|(_, i)| i)
            .collect();
        if indexes.is_empty() {
            run.cores += 1;
        }
        for i in indexes {
            if seen.insert(i) {
                run.cores += 1;
            }
        }
        if stated.is_none() {
            run.length_mm = run.length_mm.max(j.length_mm);
        }
    }
    let mut out: Vec<CableRun> = runs.into_values().collect();
    out.sort_by(|a, b| natural_cmp(&a.tag, &b.tag));
    out
}

/// How many wires the jobs cut: a run of cables in parallel is cut as `pieces` equal wires.
pub fn wire_pieces(jobs: &[WireCutJob]) -> usize {
    jobs.iter().map(|j| j.pieces.max(1) as usize).sum()
}

/// Metres of hookup wire to pull: the jobs that are not cable cores.
pub fn hookup_cut_mm(jobs: &[WireCutJob]) -> f64 {
    jobs.iter()
        .filter(|j| j.cable.is_none())
        .map(|j| j.cut_mm * f64::from(j.pieces.max(1)))
        .sum()
}

fn device_of(project: &Project, pin: PinRef) -> Option<&Device> {
    let symbol = project.symbol(pin.symbol)?;
    let id: DeviceId = match &symbol.role {
        SymbolRole::Device { device, .. } => *device,
        SymbolRole::Terminal { .. } => project.terminal(symbol.terminal_of_pin(pin.pin)?)?.strip,
        _ => return None,
    };
    project.device(id)
}

fn number_property(project: &Project, device: &Device, key: &str) -> Option<f64> {
    device.parts.iter().find_map(|part| {
        match project.get::<novo_core::Part>(*part)?.properties.get(key)? {
            Value::Float(v) if v.is_finite() && *v > 0.0 => Some(*v),
            Value::Int(v) if *v > 0 => Some(*v as f64),
            _ => None,
        }
    })
}

fn number_text(v: f64) -> String {
    let t = format!("{v:.2}");
    t.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// Where a wire end goes: `=A1+CAB-K1:13`, or the potential's name with
/// `(feed)` for the supply side of a potential feed.
pub(crate) fn end_designation(project: &Project, pin: PinRef) -> String {
    if let Some(SymbolRole::PotentialFeed { potential }) =
        project.symbol(pin.symbol).map(|s| &s.role)
        && let Some(p) = project.potential(*potential)
    {
        return format!("{} (feed)", p.name);
    }
    project.pin_designation(pin).unwrap_or_default()
}

fn end(
    project: &Project,
    pin: PinRef,
    other: PinRef,
    section: Option<f64>,
    (ferrule_override, processing_override, stated): (
        Option<&str>,
        Option<&str>,
        Option<Termination>,
    ),
    number: &str,
    standard: &FerruleStandard,
) -> WireEnd {
    let designation = end_designation(project, pin);
    // The connection point's own strip length first, then the part's.
    let from_part = novo_checks::point_data(project, pin)
        .and_then(|p| p.data.strip_mm)
        .or_else(|| {
            device_of(project, pin).and_then(|d| number_property(project, d, STRIP_LENGTH_KEY))
        });
    let (strip_mm, strip_basis) = match (from_part, section) {
        (Some(v), _) => (Some(v), StripBasis::Part),
        (None, Some(s)) => (
            Some(standard.length_mm(s).unwrap_or_else(|| typical_strip_mm(s))),
            StripBasis::Typical,
        ),
        (None, None) => (None, StripBasis::Unknown),
    };
    let ferrule = match ferrule_override {
        // A stated processing (a ring lug, say) replaces the ferrule.
        _ if processing_override.is_some() => None,
        Some(text) if text.eq_ignore_ascii_case("none") => None,
        Some(text) => Some(text.to_owned()),
        None => ferrule_name(standard, section, strip_mm),
    };
    let (processing, processing_basis) = match (processing_override, &ferrule, strip_mm) {
        (Some(text), _, _) => (text.to_owned(), StripBasis::Stated),
        (None, Some(f), _) => (
            format!("Ferrule {f}"),
            if ferrule_override.is_some() {
                StripBasis::Stated
            } else {
                strip_basis
            },
        ),
        (None, None, Some(l)) => (format!("Strip {}", number_text(l)), strip_basis),
        (None, None, None) => ("Size unknown".to_owned(), StripBasis::Unknown),
    };
    // A termination stated for this end decides what the bench shows.
    let (ferrule, processing, processing_basis, termination) = match stated {
        Some(t) => match t.kind {
            TerminationKind::Ferrule => {
                let ferrule = (!t.size.is_empty())
                    .then(|| t.size.clone())
                    .or_else(|| ferrule_name(standard, section, strip_mm));
                match ferrule {
                    Some(f) => (
                        Some(f.clone()),
                        format!("Ferrule {f}"),
                        StripBasis::Stated,
                        Termination::new(TerminationKind::Ferrule, &f),
                    ),
                    None => (
                        None,
                        "Ferrule, size unknown".to_owned(),
                        StripBasis::Unknown,
                        t,
                    ),
                }
            }
            TerminationKind::Bare => (
                None,
                strip_mm.map_or_else(
                    || "Bare, size unknown".to_owned(),
                    |l| format!("Strip {}", number_text(l)),
                ),
                strip_basis,
                t,
            ),
            _ => (None, t.text(), StripBasis::Stated, t),
        },
        None => {
            let termination = match (&ferrule, processing_basis) {
                (Some(f), _) => Termination::new(TerminationKind::Ferrule, f),
                (None, StripBasis::Stated) => Termination::parse(&processing)
                    .unwrap_or_else(|| Termination::new(TerminationKind::Bare, "")),
                _ => Termination::new(TerminationKind::Bare, ""),
            };
            (ferrule, processing, processing_basis, termination)
        }
    };
    let to = end_designation(project, other);
    let label = match (number.is_empty(), to.is_empty()) {
        (false, false) => format!("{number} > {to}"),
        (false, true) => number.to_owned(),
        _ => to,
    };
    WireEnd {
        pin,
        designation,
        strip_mm,
        strip_basis,
        ferrule,
        processing,
        processing_basis,
        termination,
        label,
    }
}

/// Every connection as a wire to produce, ordered the way a machine batches
/// them: cross-section (smallest first, unknown last), colour, then longest
/// first, then wire number.
pub fn wire_cut_jobs(project: &Project) -> Vec<WireCutJob> {
    wire_cut_jobs_with(project, &FerruleStandard::of(project))
}

/// [`wire_cut_jobs`] with the ferrule standard given instead of the
/// project's: the strip length of a wire end whose part does not give one is
/// the standard's contact length for the cross-section.
///
/// Routing every wire is the cost, so the jobs are worked out once per
/// project revision and standard and shared: the bench packet, the standards
/// report and the reports that quote the cut list all ask for them.
pub fn wire_cut_jobs_with(project: &Project, standard: &FerruleStandard) -> Vec<WireCutJob> {
    // Only the project's own standard is kept: a what-if standard from the
    // bench editor must not take the slot and push the project's own out.
    if *standard != FerruleStandard::of(project) {
        return produce(project, standard).0;
    }
    project.derived(|p| produce_cached(p, standard)).0.clone()
}

/// How much cross-section each duct of the project allows its wires (duct
/// area times the fill limit, mm2), as the routing of the wire list found it.
/// A duct without a size is `0.0`. Shares the routing of [`wire_cut_jobs`],
/// so asking for both routes the project once.
pub fn duct_capacities_mm2(project: &Project) -> BTreeMap<u64, f64> {
    // Primes the shared result, then reads the plans out of it.
    project
        .derived(|p| produce_cached(p, &FerruleStandard::of(p)))
        .1
        .iter()
        .flat_map(|(_, plan)| plan.fill.iter().map(|f| (f.duct, f.capacity_mm2)))
        .collect()
}

fn produce_cached(project: &Project, standard: &FerruleStandard) -> CachedJobs {
    let (jobs, plans) = produce(project, standard);
    CachedJobs(jobs, plans)
}

/// The jobs and plans under the project's own ferrule standard, as
/// [`Project::derived`] keeps them.
struct CachedJobs(Vec<WireCutJob>, Plans);

type Plans = Vec<(StructureId, novo_routing::Plan)>;

fn produce(project: &Project, standard: &FerruleStandard) -> (Vec<WireCutJob>, Plans) {
    let items = items(project, true);
    let measured: Vec<Measured> = items
        .iter()
        .map(|i| Measured {
            from: i.from,
            to: i.to,
            cross_section_mm2: sections(project, &i.wires).last().copied(),
            cable_mm: crate::lengths::cable_mm(project, &i.wires),
            pieces: crate::lengths::pieces_of(&i.wires),
        })
        .collect();
    let lengths::Measurement {
        lengths,
        paths,
        plans,
    } = lengths::measure(project, &measured);
    let cut_list = crate::CutList::of(project);
    let mut jobs: Vec<WireCutJob> = items
        .iter()
        .zip(lengths.into_iter().zip(paths))
        .map(|(item, (length, path))| {
            let section = sections(project, &item.wires).last().copied();
            let mut numbers: Vec<&str> = item
                .wires
                .iter()
                .filter_map(|w| w.number.as_deref())
                .collect();
            numbers.sort_by(|a, b| natural_cmp(a, b));
            let number = join_distinct(numbers);
            let wire_ids: Vec<WireId> = item.wires.iter().map(|w| w.id).collect();
            let sleeve = stated_sleeve(project, &wire_ids).unwrap_or_else(|| number.clone());
            let ferrule = item
                .wires
                .iter()
                .find_map(|w| match w.properties.get(FERRULE_KEY) {
                    Some(Value::Text(t)) => Some(t.as_str()),
                    _ => None,
                });
            let processing =
                item.wires
                    .iter()
                    .find_map(|w| match w.properties.get(END_PROCESSING_KEY) {
                        Some(Value::Text(t)) if !t.trim().is_empty() => Some(t.trim()),
                        _ => None,
                    });
            WireCutJob {
                wires: item.wires.iter().map(|w| w.id).collect(),
                cross_section_mm2: section,
                pieces: item
                    .wires
                    .iter()
                    .map(|w| novo_core::parallel_count(&w.properties))
                    .max()
                    .unwrap_or(1),
                colour: join_distinct(item.wires.iter().filter_map(|w| {
                    w.color
                        .clone()
                        .filter(|c| !c.trim().is_empty())
                        .or_else(|| crate::wire_defaults::core_colour(project, w.id))
                })),
                length_mm: length.mm,
                cut_mm: cut_list.cut_mm(length.mm, section),
                basis: length.basis.text().to_owned(),
                end_a: end(
                    project,
                    item.from,
                    item.to,
                    section,
                    (
                        ferrule,
                        processing,
                        stated_termination(project, &wire_ids, false),
                    ),
                    &sleeve,
                    standard,
                ),
                end_b: end(
                    project,
                    item.to,
                    item.from,
                    section,
                    (
                        ferrule,
                        processing,
                        stated_termination(project, &wire_ids, true),
                    ),
                    &sleeve,
                    standard,
                ),
                ducts: length.ducts,
                path,
                track: String::new(),
                track_ducts: Vec::new(),
                bundle: None,
                sequence: None,
                direction: String::new(),
                cable: cable_of(project, &item.wires),
                sleeve,
                number,
            }
        })
        .collect();
    jobs.sort_by(|a, b| {
        let key = |j: &WireCutJob| j.cross_section_mm2.unwrap_or(f64::INFINITY);
        key(a)
            .total_cmp(&key(b))
            .then_with(|| a.colour.cmp(&b.colour))
            .then_with(|| b.cut_mm.total_cmp(&a.cut_mm))
            .then_with(|| natural_cmp(&a.number, &b.number))
    });
    assign_tracks(project, &mut jobs, &plans);
    (jobs, plans)
}

/// The name of every duct of the project, as the plate and the window name it ("Duct 4",
/// counted per enclosure, B7-44). The wire production report, the bench sheets and the Cabinet
/// view all print this name.
pub fn duct_names(project: &Project) -> BTreeMap<u64, String> {
    let ducts: std::collections::BTreeSet<u64> = project
        .all::<Rail>()
        .filter(|r| r.kind == novo_core::RailKind::Duct)
        .map(|r| r.id.raw())
        .collect();
    let mut names: BTreeMap<u64, String> = project
        .structures()
        .flat_map(|s| novo_layout::marks::structure_names(project, s.id))
        .filter(|(id, _)| ducts.contains(id))
        .collect();
    // Ducts fitted at delivery (the enclosure's spec): "Factory duct 1", ... in
    // enclosure order, then the order of the spec's parts.
    let mut n = 0;
    for (structure, count) in spec_ducts(project) {
        for i in 0..count.len() {
            n += 1;
            names.insert(
                novo_routing::model::spec_duct_id(structure, i),
                format!("Factory duct {n}"),
            );
        }
    }
    names
}

/// The factory ducts of every enclosure with a spec, by enclosure id.
fn spec_ducts(
    project: &Project,
) -> Vec<(novo_core::StructureId, Vec<novo_layout::spec::FactoryPart>)> {
    let mut out: Vec<_> = project
        .structures()
        .filter_map(|s| {
            let ducts: Vec<_> = novo_layout::spec::EnclosureSpec::read(&s.properties)
                .parts
                .into_iter()
                .filter(|p| p.kind == novo_layout::spec::PartKind::Duct)
                .collect();
            (!ducts.is_empty()).then_some((s.id, ducts))
        })
        .collect();
    out.sort_by_key(|(id, _)| id.raw());
    out
}

/// Every duct of the plans with its short name ([`duct_names`]) and where it is
/// (`+CAB duct at 80, 120`).
fn duct_legend(project: &Project, plans: &Plans) -> BTreeMap<u64, (String, String)> {
    let names = duct_names(project);
    let mut legend: BTreeMap<u64, (String, String)> = BTreeMap::new();
    for (structure, plan) in plans {
        let tag = project
            .get::<novo_core::Structure>(*structure)
            .map(|s| s.tag.to_string())
            .unwrap_or_default();
        for fill in &plan.fill {
            let factory = spec_ducts(project)
                .into_iter()
                .find(|(s, _)| s == structure)
                .and_then(|(s, parts)| {
                    parts.iter().enumerate().find_map(|(i, p)| {
                        (novo_routing::model::spec_duct_id(s, i) == fill.duct)
                            .then(|| format!("{tag} factory duct at {:.0}, {:.0}", p.x, p.y))
                    })
                });
            let place = factory.unwrap_or_else(|| {
                project
                    .all::<Rail>()
                    .find(|r| r.id.raw() == fill.duct)
                    .map_or(format!("{tag} duct"), |r| {
                        format!("{tag} duct at {:.0}, {:.0}", r.x, r.y)
                    })
            });
            let name = names
                .get(&fill.duct)
                .cloned()
                .unwrap_or_else(|| "duct ?".to_owned());
            legend.entry(fill.duct).or_insert((name, place));
        }
    }
    legend
}

/// Names the ducts, writes each job's track and direction, and groups wires
/// that lie in the same ducts into bundles. A bundle's wires are laid
/// longest first.
fn assign_tracks(project: &Project, jobs: &mut [WireCutJob], plans: &Plans) {
    let legend = duct_legend(project, plans);
    let names: BTreeMap<u64, String> = legend.iter().map(|(d, (n, _))| (*d, n.clone())).collect();
    let name = |d: &u64| names.get(d).cloned().unwrap_or_else(|| "duct ?".to_owned());
    // The same ducts walked the other way are the same physical track.
    let key = |ducts: &[u64]| {
        let mut rev = ducts.to_vec();
        rev.reverse();
        ducts.to_vec().min(rev)
    };
    let mut keys: Vec<Vec<u64>> = jobs
        .iter()
        .filter(|j| !j.ducts.is_empty())
        .map(|j| key(&j.ducts))
        .collect();
    keys.sort_by_cached_key(|k| natural_key(&k.iter().map(&name).collect::<Vec<_>>()));
    keys.dedup();
    for j in jobs.iter_mut() {
        if j.ducts.is_empty() {
            // A core of a cable is not laid in a duct wire by wire: the cable is.
            j.track = if j.cable.is_some() {
                "in cable"
            } else {
                "not routed"
            }
            .to_owned();
            j.direction = "A>B as listed".to_owned();
        } else {
            j.track = j.ducts.iter().map(&name).collect::<Vec<_>>().join(" > ");
            j.track_ducts = j
                .ducts
                .iter()
                .filter_map(|d| legend.get(d).cloned())
                .collect();
            j.direction = "A>B along track".to_owned();
            let k = key(&j.ducts);
            j.bundle = keys.iter().position(|x| *x == k).map(|i| i as u32 + 1);
        }
    }
    let mut members: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (i, j) in jobs.iter().enumerate() {
        if let Some(b) = j.bundle {
            members.entry(b).or_default().push(i);
        }
    }
    for list in members.values_mut() {
        list.sort_by(|&a, &b| {
            jobs[b]
                .cut_mm
                .total_cmp(&jobs[a].cut_mm)
                .then_with(|| natural_cmp(&jobs[a].number, &jobs[b].number))
        });
        for (rank, &i) in list.iter().enumerate() {
            jobs[i].sequence = Some(rank as u32 + 1);
        }
    }
}

/// A sort key that puts `D2` before `D10`.
fn natural_key(names: &[String]) -> Vec<(usize, String)> {
    names.iter().map(|n| (n.len(), n.clone())).collect()
}

/// The cable a connection's wires are cores of: the one with the longest
/// stated length, else the first one found. A connection is a core of a cable when any
/// of its wires is; this is the one definition of "is a cable core".
fn cable_of(project: &Project, wires: &[&novo_core::Wire]) -> Option<CableId> {
    let len = |c: &CableId| {
        project
            .cable(*c)
            .and_then(|c| c.length_m)
            .filter(|m| crate::lengths::usable_cable_m(*m))
            .unwrap_or(0.0)
    };
    wires
        .iter()
        .filter_map(|w| project.cable_of_wire(w.id))
        .rev()
        .max_by(|a, b| len(a).total_cmp(&len(b)))
}

/// The cross-sections of a connection's wires: the wire's own, else its
/// cable core's, smallest first.
pub(crate) fn sections(project: &Project, wires: &[&novo_core::Wire]) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::new();
    for wire in wires {
        let core = project.core_of_wire(wire.id).and_then(|(cable, core)| {
            let cable = project.cable(cable)?;
            cable.cores.get(core)
        });
        if let Some(value) = wire
            .cross_section_mm2
            .or(core.and_then(|c| c.cross_section_mm2))
            && !out.iter().any(|s| s.to_bits() == value.to_bits())
        {
            out.push(value);
        }
    }
    out.sort_by(f64::total_cmp);
    out
}

/// Columns of the machine job file, in order. One row per wire; the
/// machine-specific formats (named when the workshop's machine is known) are
/// column maps over this same data.
pub const JOB_COLUMNS: [&str; 26] = [
    "No",
    "Wire no.",
    "Qty",
    "mm2",
    "Colour",
    "Cut mm",
    "Wire mm",
    "Strip A mm",
    "Ferrule A",
    "Label A",
    "Strip B mm",
    "Ferrule B",
    "Label B",
    "From",
    "To",
    "Length basis",
    "Direction",
    "Processing A",
    "Processing B",
    "Bundle",
    "Seq",
    "Track",
    "End basis",
    "Termination A",
    "Termination B",
    "Sleeve text",
];

/// Title of the table of wires to cut, with its count: every connection of
/// the wire list plus the supply and PE leads that end on a feed.
pub(crate) const WIRE_CUT_COUNT_TITLE: &str =
    "Wires to cut · {n} (device pin to device pin, plus supply and PE leads)";

fn job_cells(n: usize, j: &WireCutJob) -> Vec<Cell> {
    vec![
        Cell::Int(n as i64),
        Cell::text(j.number.clone()),
        Cell::Int(i64::from(j.pieces)),
        j.cross_section_mm2.into(),
        Cell::text(j.colour.clone()),
        Cell::Number(j.cut_mm),
        Cell::Number(j.length_mm),
        j.end_a.strip_mm.into(),
        j.end_a.ferrule.clone().into(),
        Cell::text(j.end_a.label.clone()),
        j.end_b.strip_mm.into(),
        j.end_b.ferrule.clone().into(),
        Cell::text(j.end_b.label.clone()),
        Cell::text(j.end_a.designation.clone()),
        Cell::text(j.end_b.designation.clone()),
        Cell::text(j.basis.clone()),
        Cell::text(j.direction.clone()),
        Cell::text(j.end_a.processing.clone()),
        Cell::text(j.end_b.processing.clone()),
        j.bundle.map(i64::from).into(),
        j.sequence.map(i64::from).into(),
        Cell::text(j.track.clone()),
        Cell::text(end_basis_text(j)),
        Cell::text(j.end_a.termination.text()),
        Cell::text(j.end_b.termination.text()),
        Cell::text(j.sleeve.clone()),
    ]
}

/// Where the end processing came from, one word when both ends agree
/// (`part`), else `A part, B typical`.
pub fn end_basis_text(j: &WireCutJob) -> String {
    let (a, b) = (j.end_a.processing_basis, j.end_b.processing_basis);
    if a == b {
        a.text().to_owned()
    } else {
        format!("A {}, B {}", a.text(), b.text())
    }
}

/// The generic wire-cut job file as CSV: one row per wire under
/// [`JOB_COLUMNS`], in production order. Use `;` as the delimiter for a
/// machine tool that expects decimal commas.
pub fn wire_cut_csv(jobs: &[WireCutJob], options: &CsvOptions) -> String {
    let mut section = Section::new(
        "cuts",
        "",
        JOB_COLUMNS
            .iter()
            .map(|h| Column::new(h, h, 10.0))
            .collect(),
    );
    for (i, j) in jobs.iter().enumerate() {
        section.push(job_cells(i + 1, j), Vec::new());
    }
    crate::to_csv(
        &ReportOutput {
            report: WireCut::ID.into(),
            title: "Wire cut".into(),
            revision: 0,
            sections: vec![section],
        },
        options,
    )
}

/// The wire production report (`wirecut`): the job list, the wire stock to pull, the
/// ferrules to order and how full the ducts are.
#[derive(Debug, Clone, Copy, Default)]
pub struct WireCut;

impl WireCut {
    pub const ID: &'static str = "wirecut";
}

impl Report for WireCut {
    fn id(&self) -> &str {
        Self::ID
    }

    fn title(&self) -> String {
        "Wire production".into()
    }

    fn proposed_by_default(&self) -> bool {
        false
    }

    fn dependencies(&self) -> Dependencies {
        Dependencies::wire_list_inputs()
    }

    fn generate(&self, project: &Project) -> ReportOutput {
        let (jobs, plans) = produce(project, &FerruleStandard::of(project));
        if jobs.is_empty() {
            return ReportOutput {
                report: Self::ID.into(),
                title: self.title(),
                revision: project.revision(),
                sections: Vec::new(),
            };
        }
        let columns = vec![
            Column::new("no", "No", 6.0).right(),
            Column::new("number", "Wire no.", 15.0),
            Column::new("qty", "Qty", 6.0).right(),
            Column::new("mm2", "mm²", 8.0).right(),
            Column::new("colour", "Colour", 10.0),
            Column::new("cut", "Cut mm", 10.0).right(),
            Column::new("length", "Wire mm", 10.0).right(),
            Column::new("strip_a", "Strip A", 8.0).right(),
            Column::new("ferrule_a", "Ferrule A", 12.0),
            Column::new("label_a", "Label A", 30.0),
            Column::new("strip_b", "Strip B", 8.0).right(),
            Column::new("ferrule_b", "Ferrule B", 12.0),
            Column::new("label_b", "Label B", 30.0),
            Column::new("from", "From", 25.0),
            Column::new("to", "To", 25.0),
            Column::new("basis", "Length basis", 14.0),
        ];
        let mut title = WIRE_CUT_COUNT_TITLE.replace(
            "{n}",
            &jobs
                .iter()
                .map(|j| j.pieces.max(1) as usize)
                .sum::<usize>()
                .to_string(),
        );
        if jobs.iter().any(|j| j.basis.starts_with('~')) {
            title = format!("{title}. {}", novo_layout::spec::ESTIMATE_NOTICE);
        }
        let mut cuts = Section::new("cuts", &title, columns);
        // The production data sits in a table of its own: the cut list is already as wide as
        // a page takes, and the job CSV carries every column in one row.
        let mut production = Section::new(
            "production",
            "Production data · bundle, laying order, track and end processing",
            vec![
                Column::new("no", "No", 6.0).right(),
                Column::new("number", "Wire no.", 15.0),
                Column::new("direction", "Direction", 16.0),
                Column::new("processing_a", "Processing A", 18.0),
                Column::new("processing_b", "Processing B", 18.0),
                Column::new("bundle", "Bundle", 8.0).right(),
                Column::new("seq", "Seq", 6.0).right(),
                Column::new("track", "Track", 16.0),
                Column::new("end_basis", "End basis", 14.0),
                Column::new("termination_a", "Termination A", 16.0),
                Column::new("termination_b", "Termination B", 16.0),
                Column::new("sleeve", "Sleeve text", 18.0),
            ],
        );
        for (i, j) in jobs.iter().enumerate() {
            let cells = job_cells(i + 1, j);
            let wires: Vec<AnyId> = j.wires.iter().map(|w| AnyId::from(*w)).collect();
            let pick = |idx: &[usize]| idx.iter().map(|&k| cells[k].clone()).collect::<Vec<_>>();
            cuts.push(
                pick(&[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]),
                wires.clone(),
            );
            production.push(pick(&[0, 1, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25]), wires);
        }

        // Stock per cross-section and colour: pieces and metres, as cut.
        let mut stock: BTreeMap<(u64, String), (usize, f64)> = BTreeMap::new();
        for j in jobs.iter().filter(|j| j.cable.is_none()) {
            let key = (
                j.cross_section_mm2.map_or(u64::MAX, |s| s.to_bits()),
                j.colour.clone(),
            );
            let e = stock.entry(key).or_default();
            e.0 += j.pieces as usize;
            e.1 += j.cut_mm * f64::from(j.pieces);
        }
        let mut stock_rows: Vec<_> = stock.into_iter().collect();
        stock_rows.sort_by(|a, b| {
            let s = |k: u64| {
                if k == u64::MAX {
                    f64::INFINITY
                } else {
                    f64::from_bits(k)
                }
            };
            s(a.0.0).total_cmp(&s(b.0.0)).then(a.0.1.cmp(&b.0.1))
        });
        let mut stock_section = Section::new(
            "stock",
            "Wire stock",
            vec![
                Column::new("mm2", "mm²", 10.0).right(),
                Column::new("colour", "Colour", 12.0),
                Column::new("pieces", "Pieces", 10.0).right(),
                Column::new("metres", "Metres", 12.0).right(),
            ],
        );
        for ((bits, colour), (pieces, mm)) in stock_rows {
            let section = (bits != u64::MAX).then(|| f64::from_bits(bits));
            stock_section.push(
                vec![
                    section.into(),
                    Cell::text(colour),
                    Cell::Int(pieces as i64),
                    Cell::Number((mm / 1000.0 * 100.0).ceil() / 100.0),
                ],
                Vec::new(),
            );
        }

        let mut ferrules: BTreeMap<String, i64> = BTreeMap::new();
        for j in &jobs {
            for f in [&j.end_a.ferrule, &j.end_b.ferrule].into_iter().flatten() {
                *ferrules.entry(f.clone()).or_default() += 1;
            }
        }
        let mut ferrule_section = Section::new(
            "ferrules",
            "Ferrules",
            vec![
                Column::new("ferrule", "Ferrule", 14.0),
                Column::new("qty", "Qty", 10.0).right(),
            ],
        );
        for (f, n) in ferrules {
            ferrule_section.push(vec![Cell::text(f), Cell::Int(n)], Vec::new());
        }

        let standard = FerruleStandard::of(project);
        let mut crimp_section = Section::new(
            "crimps",
            "Crimp list",
            vec![
                Column::new("kind", "Type", 12.0),
                Column::new("size", "Size", 12.0),
                Column::new("mm2", "mm²", 8.0).right(),
                Column::new("ends", "Ends", 8.0).right(),
                Column::new("crimp", "Crimp", 8.0).right(),
                Column::new("prepare", "Prepare", 8.0).right(),
            ],
        );
        for c in crate::termination::crimp_list(&jobs, &standard) {
            crimp_section.push(
                vec![
                    Cell::text(c.kind.label()),
                    Cell::text(c.size),
                    c.mm2.into(),
                    Cell::Int(c.ends as i64),
                    Cell::Int(c.pieces as i64),
                    Cell::Int(c.to_prepare as i64),
                ],
                Vec::new(),
            );
        }

        // Duct fill after routing, with the wires that lie in each duct.
        let mut ducts = Section::new(
            "ducts",
            "Duct fill",
            vec![
                Column::new("duct", "Duct", 24.0),
                Column::new("wires", "Wires (distinct numbers)", 12.0).right(),
                Column::new("used", "Used mm²", 12.0).right(),
                Column::new("capacity", "Allowed mm²", 12.0).right(),
                Column::new("fill", "Fill %", 8.0).right(),
                Column::new("status", "Status", 12.0),
                Column::new("numbers", "Wire nos.", 40.0),
            ],
        );
        let legend = duct_legend(project, &plans);
        for (structure, plan) in &plans {
            let tag = project
                .get::<novo_core::Structure>(*structure)
                .map(|s| s.tag.to_string())
                .unwrap_or_default();
            for fill in &plan.fill {
                let rail = project.all::<Rail>().find(|r| r.id.raw() == fill.duct);
                let name = match (legend.get(&fill.duct), rail) {
                    (Some((short, place)), _) => format!("{short} = {place}"),
                    (None, Some(r)) => format!("{tag} duct at {:.0}, {:.0}", r.x, r.y),
                    (None, None) => format!("{tag} duct"),
                };
                let sized = fill.capacity_mm2 > 0.0;
                let mut numbers: Vec<&str> = jobs
                    .iter()
                    .filter(|j| j.ducts.contains(&fill.duct))
                    .map(|j| j.number.as_str())
                    .collect();
                numbers.sort_by(|a, b| natural_cmp(a, b));
                numbers.dedup();
                let status = if !sized {
                    "unsized"
                } else if fill.ratio > 1.0 {
                    "overfull"
                } else {
                    "ok"
                };
                ducts.push(
                    vec![
                        Cell::text(name),
                        Cell::Int(numbers.len() as i64),
                        Cell::Number((fill.used_mm2 * 10.0).round() / 10.0),
                        sized
                            .then(|| (fill.capacity_mm2 * 10.0).round() / 10.0)
                            .into(),
                        sized.then(|| (fill.ratio * 1000.0).round() / 10.0).into(),
                        Cell::text(status),
                        Cell::text(join_distinct(numbers)),
                    ],
                    rail.map(|r| AnyId::from(r.id)).into_iter().collect(),
                );
            }
        }

        ReportOutput {
            report: Self::ID.into(),
            title: self.title(),
            revision: project.revision(),
            sections: {
                let mut sections = vec![cuts, production, stock_section, ferrule_section];
                if !crimp_section.rows.is_empty() {
                    sections.push(crimp_section);
                }
                sections.push(ducts);
                let runs = cable_runs(project, &jobs);
                if !runs.is_empty() {
                    let mut cables = Section::new(
                        "cables",
                        "Cables",
                        vec![
                            Column::new("cable", "Cable", 14.0),
                            Column::new("cores", "Cores used", 12.0).right(),
                            Column::new("metres", "Metres to buy", 14.0).right(),
                            Column::new("basis", "Length basis", 12.0),
                        ],
                    );
                    for r in runs {
                        cables.push(
                            vec![
                                Cell::text(r.tag.clone()),
                                Cell::Int(r.cores as i64),
                                Cell::Number(r.metres()),
                                Cell::text(r.basis()),
                            ],
                            vec![r.cable.into()],
                        );
                    }
                    sections.push(cables);
                }
                sections
            },
        }
    }
}

/// Tightening torque of a connection point as the part states it
/// (`0.4–0.5 N·m`), or empty when the part says nothing. Never estimated.
pub(crate) fn torque_text(project: &Project, pin: PinRef) -> String {
    novo_checks::point_data(project, pin)
        .and_then(|p| p.data.torque_nm)
        .map(|(lo, hi)| {
            if (hi - lo).abs() < 1e-9 {
                format!("{} N\u{b7}m", number_text(lo))
            } else {
                format!("{}\u{2013}{} N\u{b7}m", number_text(lo), number_text(hi))
            }
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod cable_run_tests {
    use super::*;

    fn run(length_mm: f64, count: u32) -> CableRun {
        CableRun {
            cable: CableId::from(1),
            tag: "-W0".into(),
            cores: 5,
            length_mm,
            stated: false,
            count,
        }
    }

    #[test]
    fn the_total_is_the_printed_length_times_the_number() {
        // 4.32 m rounds up to 4.4 m; three of them are 13.2 m, not 13 m.
        let r = run(4320.0, 3);
        assert_eq!(r.metres_each(), 4.4);
        assert_eq!(r.metres(), 13.2);
        assert_eq!(r.metres_text(), "3 x 4.4 m = 13.2 m");
        // An exact length stays exact: 12 m times three is 36 m.
        assert_eq!(run(12000.0, 3).metres_text(), "3 x 12 m = 36 m");
        // One cable is its rounded length.
        assert_eq!(run(4320.0, 1).metres(), 4.4);
        assert_eq!(run(4320.0, 1).metres_text(), "4.4 m");
    }
}
