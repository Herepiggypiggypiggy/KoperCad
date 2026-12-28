//! The project: storage, integrity rules and read queries.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::entity::{
    BlockDefinition, BlockInstance, CabinetPlacement, Cable, Device, DeviceKind, Dismissal,
    Endpoint, Junction, Page, PageKind, Part, PinRef, Potential, PotentialSystem, ProjectInfo,
    Rail, Revision, SameName, Structure, SymbolInstance, SymbolRole, Terminal, Text, Value, Wire,
};
use crate::error::{ModelError, Result};
use crate::geom::Point;
use crate::graph::Netlist;
use crate::id::{
    AnyId, BlockDefinitionId, BlockInstanceId, CabinetPlacementId, CableId, DeviceId, DismissalId,
    EntityKind, JunctionId, PageId, PartId, PotentialId, PotentialSystemId, RailId, RevisionId,
    StructureId, SymbolId, TerminalId, TextId, WireId,
};
use crate::record::{Entity, Op, Record, Transaction, sealed::Token};
use crate::tag::DeviceTag;
use crate::tx::Tx;

/// An electrical project: the single source of truth every view reads from.
///
/// Reading is direct (`project.device(id)`, `project.wires_at(end)`, ...).
/// Changing goes through [`Project::transact`] (or a [`Document`](crate::Document)
/// when undo is wanted), which validates every primitive op, so a project can
/// never hold a dangling reference.
///
/// `Project::default()` has every rule off, which is what a file without
/// rules loads as. The app and scripts create projects with
/// [`Project::new`], which starts from the recommended rules.
#[derive(Debug, Clone, Default)]
pub struct Project {
    pub(crate) info: ProjectInfo,
    pub(crate) next_id: u64,
    pub(crate) revision: EditCount,
    pub(crate) pages: BTreeMap<PageId, Page>,
    pub(crate) devices: BTreeMap<DeviceId, Device>,
    pub(crate) symbols: BTreeMap<SymbolId, SymbolInstance>,
    pub(crate) junctions: BTreeMap<JunctionId, Junction>,
    pub(crate) texts: BTreeMap<TextId, Text>,
    pub(crate) potential_systems: BTreeMap<PotentialSystemId, PotentialSystem>,
    pub(crate) structures: BTreeMap<StructureId, Structure>,
    pub(crate) dismissals: BTreeMap<DismissalId, Dismissal>,
    pub(crate) block_definitions: BTreeMap<BlockDefinitionId, BlockDefinition>,
    pub(crate) block_instances: BTreeMap<BlockInstanceId, BlockInstance>,
    pub(crate) revisions: BTreeMap<RevisionId, Revision>,
    pub(crate) rails: BTreeMap<RailId, Rail>,
    pub(crate) cabinet_placements: BTreeMap<CabinetPlacementId, CabinetPlacement>,
    pub(crate) wires: BTreeMap<WireId, Wire>,
    pub(crate) potentials: BTreeMap<PotentialId, Potential>,
    pub(crate) terminals: BTreeMap<TerminalId, Terminal>,
    pub(crate) cables: BTreeMap<CableId, Cable>,
    pub(crate) parts: BTreeMap<PartId, Part>,
    index: Index,
    netlist_cache: NetlistCache,
    derived_cache: DerivedCache,
}

/// The low bits of [`Project::revision`] count edits; the bits above say which project it is.
const EDIT_BITS: u32 = 24;

/// What [`Project::revision`] returns. Every new project (created or loaded) starts on a number
/// of its own, so a view that kept something for one project's revision can never take another
/// project for it. A clone keeps the number: it has the same content until it is edited.
#[derive(Debug, Clone, Copy)]
pub(crate) struct EditCount(u64);

impl Default for EditCount {
    fn default() -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        Self(NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed) << EDIT_BITS)
    }
}

/// The page ids in reading order, kept by [`Project::pages_in_order`].
struct PageOrder(Vec<PageId>);

/// The last netlist built, keyed by the revision it was built from. Cloning a
/// project clones the handle, so the clone shares the same (still valid) netlist.
#[derive(Debug, Default)]
struct NetlistCache(std::sync::Mutex<Option<std::sync::Arc<Netlist>>>);

/// Results other crates derive from the project (see [`Project::derived`]),
/// one per result type, each with the revision it was worked out for.
#[derive(Default)]
struct DerivedCache(std::sync::Mutex<DerivedEntries>);

type DerivedEntries = std::collections::HashMap<
    std::any::TypeId,
    (u64, std::sync::Arc<dyn std::any::Any + Send + Sync>),
>;

impl NetlistCache {
    fn clear(&mut self) {
        if let Ok(slot) = self.0.get_mut() {
            *slot = None;
        }
    }
}

impl DerivedCache {
    fn clear(&mut self) {
        if let Ok(entries) = self.0.get_mut() {
            entries.clear();
        }
    }
}

impl std::fmt::Debug for DerivedCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DerivedCache")
    }
}

impl Clone for DerivedCache {
    fn clone(&self) -> Self {
        Self(std::sync::Mutex::new(
            self.0.lock().map(|m| m.clone()).unwrap_or_default(),
        ))
    }
}

impl Clone for NetlistCache {
    fn clone(&self) -> Self {
        Self(std::sync::Mutex::new(
            self.0.lock().ok().and_then(|slot| slot.clone()),
        ))
    }
}

/// Reverse lookups kept in step with every op.
#[derive(Debug, Clone, Default)]
struct Index {
    /// For each object, the objects that refer to it.
    referrers: HashMap<AnyId, BTreeSet<AnyId>>,
    /// The object holding each raw id, to keep ids unique across kinds.
    ids: HashMap<u64, AnyId>,
    /// Wires ending on each endpoint.
    wires_at: HashMap<Endpoint, BTreeSet<WireId>>,
}

impl Index {
    fn add(&mut self, record: &Record) {
        let id = record.id();
        self.ids.insert(id.raw(), id);
        for target in record.refs() {
            self.referrers.entry(target).or_default().insert(id);
        }
        if let Record::Wire(w) = record {
            for end in w.ends() {
                self.wires_at.entry(end).or_default().insert(w.id);
            }
        }
    }

    fn remove(&mut self, record: &Record) {
        let id = record.id();
        self.ids.remove(&id.raw());
        for target in record.refs() {
            if let Some(set) = self.referrers.get_mut(&target) {
                set.remove(&id);
                if set.is_empty() {
                    self.referrers.remove(&target);
                }
            }
        }
        if let Record::Wire(w) = record {
            for end in w.ends() {
                if let Some(set) = self.wires_at.get_mut(&end) {
                    set.remove(&w.id);
                    if set.is_empty() {
                        self.wires_at.remove(&end);
                    }
                }
            }
        }
    }
}

/// What is drawn on one page.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PageContents {
    pub symbols: Vec<SymbolId>,
    pub junctions: Vec<JunctionId>,
    pub texts: Vec<TextId>,
    pub wires: Vec<WireId>,
}

/// A panel: every page with the same location (`+CAB1`), whatever page
/// group (`=PUMP1`) it is filed under. Those pages are one cabinet layout.
#[derive(Debug, Clone, PartialEq)]
pub struct Panel {
    /// The location levels only, e.g. `+CAB1`.
    pub location: DeviceTag,
    /// The page groups holding pages of the panel, in order; the empty
    /// tag stands for pages in no group.
    pub groups: Vec<DeviceTag>,
    /// The panel's pages in reading order.
    pub pages: Vec<PageId>,
}

/// The generator id of the contents list, the one generated page that
/// opens the set rather than following the drawing.
pub const CONTENTS_GENERATOR: &str = "toc";

/// The generator id of the front matter (title, revisions, structure
/// overview, general and project information): the cover pages that open the
/// set, ahead of the drawn pages.
pub const FRONT_GENERATOR: &str = "front";

/// The generator id of the contents list of one panel: `toc@+CAB1`. The
/// part after the `@` is the panel's location levels, so the list follows
/// the panel when it is renamed ([`Tx::rename_level`](crate::Tx::rename_level)).
pub fn panel_contents_generator(location: &[String]) -> String {
    let panel = DeviceTag {
        location: location.to_vec(),
        ..Default::default()
    };
    format!("{CONTENTS_GENERATOR}@{panel}")
}

/// The panel (location levels only) a generator id lists, for
/// `toc@+CAB1`; `None` for the project's contents list and for any other
/// generator.
pub fn contents_scope(generator: &str) -> Option<DeviceTag> {
    let scope = generator
        .strip_prefix(CONTENTS_GENERATOR)?
        .strip_prefix('@')?;
    let tag = DeviceTag::parse(scope).ok()?;
    (!tag.location.is_empty() && tag.function.is_empty() && tag.product.is_empty()).then_some(tag)
}

/// Whether a generator id is a contents list, of the project or of a panel.
pub fn is_contents_generator(generator: &str) -> bool {
    generator == CONTENTS_GENERATOR || contents_scope(generator).is_some()
}

/// Reading order of pages: the front matter and the contents list, drawn
/// pages, then the other generated pages; within each, structure, then name. See
/// [`Project::pages_in_order`].
fn page_cmp(groups: &GroupOrder<'_>, a: &Page, b: &Page) -> Ordering {
    page_section(a)
        .cmp(&page_section(b))
        .then_with(|| groups.cmp(&a.structure.function, &b.structure.function))
        .then_with(|| levels_cmp(&a.structure.location, &b.structure.location))
        .then_with(|| page_order(a).cmp(&page_order(b)))
        .then_with(|| natural_cmp(&a.name, &b.name))
        .then(a.id.cmp(&b.id))
}

/// Project property key of an explicit order of page groups: the top function levels as one text,
/// comma separated (`WSUP,QPND`). Listed groups come first, in that order; groups not listed
/// follow in natural order, as all do in a project without the property. Pages in no group
/// still come before every group.
pub const PAGE_GROUP_ORDER: &str = "page.group_order";

/// The [`PAGE_GROUP_ORDER`] of one project.
struct GroupOrder<'a>(Vec<&'a str>);

impl GroupOrder<'_> {
    /// Compares the function levels of two pages or groups.
    fn cmp(&self, a: &[String], b: &[String]) -> Ordering {
        let rank = |levels: &[String]| {
            levels.first().map(|first| {
                self.0
                    .iter()
                    .position(|g| *g == first.as_str())
                    .unwrap_or(self.0.len())
            })
        };
        // `None` (no group) sorts before any rank.
        rank(a).cmp(&rank(b)).then_with(|| levels_cmp(a, b))
    }
}

/// Property key of a page's place among its siblings (an integer); see
/// [`Project::sibling_pages`].
pub const PAGE_ORDER: &str = "order";

/// The explicit place of a page in its group and panel. A page with none
/// (every page of an untouched project, and a page added later) sorts after
/// the ones that have one, by name as before.
fn page_order(page: &Page) -> i64 {
    match page.properties.get(PAGE_ORDER) {
        Some(Value::Int(n)) => *n,
        _ => i64::MAX,
    }
}

/// Where a page sits in the reading order before its structure counts: the
/// contents list, drawn pages, then the other generated pages.
fn page_section(page: &Page) -> u8 {
    match &page.kind {
        PageKind::Generated { generator }
            if is_contents_generator(generator) || generator == FRONT_GENERATOR =>
        {
            0
        }
        PageKind::Generated { .. } => 2,
        _ => 1,
    }
}

/// Property key for a rated current in amperes, on a part or a device.
pub const RATED_CURRENT_A: &str = "rated_current_a";

/// Compares tag levels one by one in natural order, shorter first.
fn levels_cmp(a: &[String], b: &[String]) -> Ordering {
    a.iter()
        .zip(b)
        .map(|(a, b)| natural_cmp(a, b))
        .find(|o| o.is_ne())
        .unwrap_or_else(|| a.len().cmp(&b.len()))
}

/// Compares strings so that embedded numbers sort by value: `2` before `10`.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a, b);
    loop {
        match (a.chars().next(), b.chars().next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let na = a.find(|c: char| !c.is_ascii_digit()).unwrap_or(a.len());
                let nb = b.find(|c: char| !c.is_ascii_digit()).unwrap_or(b.len());
                let (da, db) = (
                    a[..na].trim_start_matches('0'),
                    b[..nb].trim_start_matches('0'),
                );
                let ord = da.len().cmp(&db.len()).then_with(|| da.cmp(db));
                if ord != Ordering::Equal {
                    return ord;
                }
                a = &a[na..];
                b = &b[nb..];
            }
            (Some(x), Some(y)) => {
                if x != y {
                    return x.cmp(&y);
                }
                a = &a[x.len_utf8()..];
                b = &b[y.len_utf8()..];
            }
        }
    }
}

impl Project {
    /// A new, empty project with the recommended rules
    /// ([`ProjectRules::recommended`](crate::ProjectRules::recommended)).
    pub fn new(name: impl Into<String>) -> Self {
        Project {
            info: ProjectInfo {
                name: name.into(),
                rules: crate::entity::ProjectRules::recommended(),
                ..ProjectInfo::default()
            },
            next_id: 1,
            ..Project::default()
        }
    }

    // ----- editing ---------------------------------------------------------

    /// Runs `edit` as one atomic edit. If `edit` returns an error, every op it
    /// applied is rolled back and the project is unchanged. On success the
    /// returned [`Transaction`] can be inverted for undo.
    ///
    /// This records no history. Interactive edits, scripts and AI edits go
    /// through [`Document`](crate::Document) so they can be undone; use this
    /// directly only where no undo applies (loaders, storage, tests).
    pub fn transact<R>(
        &mut self,
        label: impl Into<String>,
        edit: impl FnOnce(&mut Tx<'_>) -> Result<R>,
    ) -> Result<(R, Transaction)> {
        let locked: BTreeSet<PageId> = self
            .pages
            .values()
            .filter(|p| p.locked.is_some())
            .map(|p| p.id)
            .collect();
        // A refused transaction is rolled back completely, ids included: a
        // replay of the accepted steps (Ask Claude applies its draft to the
        // real project that way) must hand out the same ids the first run did.
        let first_free_id = self.next_id;
        let mut tx = Tx::new(self);
        let result = edit(&mut tx).and_then(|value| {
            tx.detach_enclosed_devices()?;
            if !locked.is_empty() && !tx.allow_locked {
                tx.refuse_locked(&locked)?;
            }
            Ok(value)
        });
        let ops = tx.finish(result.is_ok());
        if result.is_err() {
            self.next_id = first_free_id;
        }
        let value = result?;
        if !ops.is_empty() {
            self.revision.0 += 1;
        }
        Ok((
            value,
            Transaction {
                label: label.into(),
                ops,
            },
        ))
    }

    /// Applies a recorded transaction (undo, redo, replay). All or nothing.
    pub fn apply(&mut self, transaction: &Transaction) -> Result<()> {
        for (done, op) in transaction.ops.iter().enumerate() {
            if let Err(err) = self.apply_op(op) {
                self.rollback(&transaction.ops[..done]);
                return Err(err);
            }
        }
        if !transaction.is_empty() {
            self.revision.0 += 1;
        }
        Ok(())
    }

    /// Undoes ops that were just applied, newest first.
    pub(crate) fn rollback(&mut self, applied: &[Op]) {
        for op in applied.iter().rev() {
            self.apply_op(&op.inverse())
                .expect("inverting an op that was just applied cannot fail");
        }
    }

    /// Hands out the next id. Once the counter reaches the reserved
    /// `u64::MAX` it stays there, and inserting with it is refused.
    pub(crate) fn alloc_id(&mut self) -> u64 {
        let id = self.next_id.max(1);
        self.next_id = id.saturating_add(1);
        id
    }

    /// Applies one primitive op after checking every integrity rule.
    pub(crate) fn apply_op(&mut self, op: &Op) -> Result<()> {
        // The revision moves only when a whole transaction ends, so a netlist
        // or derived result kept for it would go stale (or survive a rollback)
        // after the first op inside one. Every op forgets them.
        self.netlist_cache.clear();
        self.derived_cache.clear();
        match op {
            Op::Insert { record } => {
                let id = record.id();
                // 0 is never allocated and u64::MAX would overflow the counter.
                if id.raw() == 0 || id.raw() == u64::MAX {
                    return Err(ModelError::InvalidId(id.raw()));
                }
                if let Some(&existing) = self.index.ids.get(&id.raw()) {
                    return Err(ModelError::AlreadyExists(existing));
                }
                self.check(record, None)?;
                self.index.add(record);
                self.next_id = self.next_id.max(id.raw() + 1);
                self.store(record.clone());
            }
            Op::Remove { record } => {
                let id = record.id();
                let current = self.record(id).ok_or(ModelError::NotFound(id))?;
                if current != *record {
                    return Err(ModelError::Conflict(id));
                }
                if let Some(by) = self.index.referrers.get(&id) {
                    return Err(ModelError::StillReferenced {
                        id,
                        by: by.iter().copied().collect(),
                    });
                }
                self.index.remove(&current);
                self.unstore(id);
            }
            Op::Update { before, after } => {
                let id = before.id();
                if after.id() != id {
                    return Err(ModelError::IdChanged(id));
                }
                let current = self.record(id).ok_or(ModelError::NotFound(id))?;
                if current != *before {
                    return Err(ModelError::Conflict(id));
                }
                self.check(after, Some(&current))?;
                self.index.remove(&current);
                self.index.add(after);
                self.store(after.clone());
            }
            Op::SetInfo { before, after } => {
                if self.info != *before {
                    return Err(ModelError::InfoConflict);
                }
                if !crate::record::properties_finite(&after.properties) {
                    return Err(ModelError::NonFiniteInfo);
                }
                if !crate::ProjectRules::is_standard_id(&after.rules.standard) {
                    return Err(ModelError::Refused {
                        what: "Drawing standard".into(),
                        reason: format!("`{}` is not a standard id", after.rules.standard),
                    });
                }
                if after.rules.terminals.same_name == SameName::Refuse
                    && let Some(group) = self.terminal_designation_groups().first()
                {
                    return Err(ModelError::DuplicateTerminal(group[1]));
                }
                self.info = after.clone();
            }
        }
        Ok(())
    }

    fn store(&mut self, record: Record) {
        fn put<E: Entity>(p: &mut Project, e: E) {
            E::table_mut(p, Token).insert(e.id(), e);
        }
        match record {
            Record::Page(r) => put(self, r),
            Record::Device(r) => put(self, r),
            Record::Symbol(r) => put(self, r),
            Record::Junction(r) => put(self, r),
            Record::Text(r) => put(self, r),
            Record::PotentialSystem(r) => put(self, r),
            Record::Structure(r) => put(self, r),
            Record::Dismissal(r) => put(self, r),
            Record::BlockDefinition(r) => put(self, r),
            Record::BlockInstance(r) => put(self, r),
            Record::Revision(r) => put(self, r),
            Record::Rail(r) => put(self, r),
            Record::CabinetPlacement(r) => put(self, r),
            Record::Wire(r) => put(self, r),
            Record::Potential(r) => put(self, r),
            Record::Terminal(r) => put(self, r),
            Record::Cable(r) => put(self, r),
            Record::Part(r) => put(self, r),
        }
    }

    fn unstore(&mut self, id: AnyId) {
        fn take<E: Entity>(p: &mut Project, id: E::Id) {
            E::table_mut(p, Token).remove(&id);
        }
        match id {
            AnyId::Page(id) => take::<Page>(self, id),
            AnyId::Device(id) => take::<Device>(self, id),
            AnyId::Symbol(id) => take::<SymbolInstance>(self, id),
            AnyId::Junction(id) => take::<Junction>(self, id),
            AnyId::Text(id) => take::<Text>(self, id),
            AnyId::PotentialSystem(id) => take::<PotentialSystem>(self, id),
            AnyId::Structure(id) => take::<Structure>(self, id),
            AnyId::Dismissal(id) => take::<Dismissal>(self, id),
            AnyId::BlockDefinition(id) => take::<BlockDefinition>(self, id),
            AnyId::BlockInstance(id) => take::<BlockInstance>(self, id),
            AnyId::Revision(id) => take::<Revision>(self, id),
            AnyId::Rail(id) => take::<Rail>(self, id),
            AnyId::CabinetPlacement(id) => take::<CabinetPlacement>(self, id),
            AnyId::Wire(id) => take::<Wire>(self, id),
            AnyId::Potential(id) => take::<Potential>(self, id),
            AnyId::Terminal(id) => take::<Terminal>(self, id),
            AnyId::Cable(id) => take::<Cable>(self, id),
            AnyId::Part(id) => take::<Part>(self, id),
        }
    }

    /// A symbol: its levels, pins and feeds, and the wires already on it.
    fn check_symbol(&self, symbol: &SymbolInstance, changed: bool) -> Result<()> {
        if let SymbolRole::Terminal { terminals } = &symbol.role
            && (terminals.is_empty()
                || ((terminals.len() > 1 || symbol.bridges.len() > 1)
                    && terminals.len() != symbol.bridges.len())
                || terminals
                    .iter()
                    .enumerate()
                    .any(|(i, t)| terminals[..i].contains(t)))
        {
            return Err(ModelError::TerminalLevels {
                symbol: symbol.id,
                terminals: terminals.len(),
                bridges: symbol.bridges.len(),
            });
        }
        let feed_pins = symbol.feeds.iter().map(|f| f.pin);
        for pin in symbol
            .bridges
            .iter()
            .chain(&symbol.pass_through)
            .flatten()
            .copied()
            .chain(feed_pins)
        {
            if usize::from(pin) >= symbol.pins.len() {
                return Err(ModelError::InvalidPin {
                    symbol: symbol.id,
                    pin,
                });
            }
        }
        if symbol.feeds.windows(2).any(|w| w[0].pin >= w[1].pin) {
            // One potential per pin, kept sorted for stable files.
            return Err(ModelError::InvalidValue {
                id: symbol.id.into(),
                field: "feeds",
            });
        }
        if changed {
            // Wires already on this symbol must stay valid.
            for wire in self
                .indexed_referrers(AnyId::Symbol(symbol.id))
                .filter_map(|r| match r {
                    AnyId::Wire(w) => self.wires.get(&w),
                    _ => None,
                })
            {
                if wire.page != symbol.page {
                    return Err(ModelError::WrongPage {
                        id: symbol.id.into(),
                        expected: wire.page,
                        found: symbol.page,
                    });
                }
                for end in wire.ends() {
                    if let Endpoint::Pin { symbol: s, pin } = end
                        && s == symbol.id
                        && usize::from(pin) >= symbol.pins.len()
                    {
                        return Err(ModelError::InvalidPin { symbol: s, pin });
                    }
                }
            }
        }
        Ok(())
    }

    /// A junction stays on the page of its wires.
    fn check_junction(&self, junction: &Junction) -> Result<()> {
        if let Some(wire) = self
            .indexed_referrers(AnyId::Junction(junction.id))
            .find_map(|r| match r {
                AnyId::Wire(w) => self.wires.get(&w).filter(|w| w.page != junction.page),
                _ => None,
            })
        {
            return Err(ModelError::WrongPage {
                id: junction.id.into(),
                expected: wire.page,
                found: junction.page,
            });
        }
        Ok(())
    }

    /// A wire joins two different ends on its own page.
    fn check_wire(&self, wire: &Wire) -> Result<()> {
        if wire.from == wire.to {
            return Err(ModelError::SelfConnection(wire.id));
        }
        for end in wire.ends() {
            let (id, page): (AnyId, PageId) = match end {
                Endpoint::Pin { symbol, pin } => {
                    let s = &self.symbols[&symbol];
                    if usize::from(pin) >= s.pins.len() {
                        return Err(ModelError::InvalidPin { symbol, pin });
                    }
                    (symbol.into(), s.page)
                }
                Endpoint::Junction { junction } => {
                    (junction.into(), self.junctions[&junction].page)
                }
                Endpoint::Free { .. } => continue,
            };
            if page != wire.page {
                return Err(ModelError::WrongPage {
                    id,
                    expected: wire.page,
                    found: page,
                });
            }
        }
        Ok(())
    }

    /// A terminal sits on a terminal strip and may need a unique name.
    fn check_terminal(&self, terminal: &Terminal) -> Result<()> {
        if self.devices[&terminal.strip].kind != DeviceKind::TerminalStrip {
            return Err(ModelError::NotATerminalStrip(terminal.strip));
        }
        if self.info.rules.terminals.same_name == SameName::Refuse
            && self.referrers(terminal.strip).any(|id| match id {
                AnyId::Terminal(t) => self.terminals.get(&t).is_some_and(|other| {
                    other.id != terminal.id
                        && other.name == terminal.name
                        && other.level == terminal.level
                }),
                _ => false,
            })
        {
            return Err(ModelError::DuplicateTerminal(terminal.id));
        }
        Ok(())
    }

    /// A device with terminals is a terminal strip.
    fn check_device(&self, device: &Device) -> Result<()> {
        if device.kind != DeviceKind::TerminalStrip
            && self
                .indexed_referrers(AnyId::Device(device.id))
                .any(|r| r.kind() == EntityKind::Terminal)
        {
            return Err(ModelError::NotATerminalStrip(device.id));
        }
        Ok(())
    }

    /// A cable carries each wire on one core only.
    fn check_cable(&self, cable: &Cable) -> Result<()> {
        let mut seen = BTreeSet::new();
        for wire in cable.cores.iter().filter_map(|c| c.wire) {
            if !seen.insert(wire) {
                return Err(ModelError::WireAlreadyOnCore {
                    wire,
                    cable: cable.id,
                });
            }
            if let Some(other) = self.cable_of_wire(wire)
                && other != cable.id
            {
                return Err(ModelError::WireAlreadyOnCore { wire, cable: other });
            }
        }
        Ok(())
    }

    /// A text has a height and may be attached to an object on its page.
    fn check_text(&self, text: &Text) -> Result<()> {
        if text.height_mm <= 0.0 {
            return Err(ModelError::InvalidValue {
                id: text.id.into(),
                field: "height_mm",
            });
        }
        if let Some(target) = text.attached_to {
            if !matches!(
                target,
                AnyId::Symbol(_) | AnyId::Junction(_) | AnyId::Wire(_)
            ) {
                return Err(ModelError::InvalidAttachment {
                    text: text.id,
                    target,
                });
            }
            let page = self.record(target).and_then(|r| r.page());
            if let Some(page) = page
                && page != text.page
            {
                return Err(ModelError::WrongPage {
                    id: text.id.into(),
                    expected: page,
                    found: text.page,
                });
            }
        }
        Ok(())
    }

    /// A page: its structure and frozen state.
    fn check_page(&self, page: &Page) -> Result<()> {
        page.structure.validate()?;
        if !page.structure.product.is_empty() {
            return Err(ModelError::InvalidValue {
                id: page.id.into(),
                field: "structure",
            });
        }
        if let Some(freeze) = &page.frozen
            && (freeze.revision.trim().is_empty()
                || freeze.columns.windows(2).any(|w| w[0].0 >= w[1].0))
        {
            return Err(ModelError::InvalidValue {
                id: page.id.into(),
                field: "frozen",
            });
        }
        Ok(())
    }

    /// A supply system lists each member once.
    fn check_system(&self, system: &PotentialSystem) -> Result<()> {
        let members = &system.members;
        if members
            .iter()
            .enumerate()
            .any(|(i, m)| members[..i].contains(m))
        {
            return Err(ModelError::InvalidValue {
                id: system.id.into(),
                field: "members",
            });
        }
        Ok(())
    }

    /// A structure: its tag and mounting plate.
    fn check_structure(&self, structure: &Structure) -> Result<()> {
        structure.tag.validate()?;
        if !structure.tag.product.is_empty() || structure.tag.is_empty() {
            return Err(ModelError::InvalidValue {
                id: structure.id.into(),
                field: "tag",
            });
        }
        if self
            .structures
            .values()
            .any(|s| s.id != structure.id && s.tag == structure.tag)
        {
            return Err(ModelError::DuplicateStructure(structure.tag.to_string()));
        }
        if let Some(plate) = structure.plate
            && (plate.width <= 0.0
                || plate.height <= 0.0
                || plate.margin < 0.0
                || plate.margin * 2.0 >= plate.width.min(plate.height)
                || !structure.enclosure)
        {
            return Err(ModelError::InvalidValue {
                id: structure.id.into(),
                field: "plate",
            });
        }
        Ok(())
    }

    /// A rail on the plate of its structure.
    fn check_rail(&self, rail: &Rail) -> Result<()> {
        let bad = |field| ModelError::InvalidValue {
            id: rail.id.into(),
            field,
        };
        if rail.length <= 0.0 {
            return Err(bad("length"));
        }
        if rail.width < 0.0 || rail.height < 0.0 {
            return Err(bad("cross_section"));
        }
        let on_plate = self
            .structures
            .get(&rail.structure)
            .ok_or(ModelError::NotFound(rail.structure.into()))?;
        if on_plate.plate.is_none() {
            return Err(bad("structure"));
        }
        Ok(())
    }

    /// A device placed on a plate, once, and maybe on a rail.
    fn check_placement(&self, placement: &CabinetPlacement) -> Result<()> {
        let bad = |field| ModelError::InvalidValue {
            id: placement.id.into(),
            field,
        };
        if !self.devices.contains_key(&placement.device) {
            return Err(ModelError::NotFound(placement.device.into()));
        }
        let on_plate = self
            .structures
            .get(&placement.structure)
            .ok_or(ModelError::NotFound(placement.structure.into()))?;
        if on_plate.plate.is_none() {
            return Err(bad("structure"));
        }
        if self
            .cabinet_placements
            .values()
            .any(|p| p.id != placement.id && p.device == placement.device)
        {
            return Err(bad("device"));
        }
        if let Some(rail) = placement.rail {
            let rail = self
                .rails
                .get(&rail)
                .ok_or(ModelError::NotFound(rail.into()))?;
            if rail.structure != placement.structure {
                return Err(bad("rail"));
            }
        } else if placement.rail_offset.is_some() {
            return Err(bad("rail_offset"));
        }
        Ok(())
    }

    /// A dismissed proposal names sorted subjects.
    fn check_dismissal(&self, dismissal: &Dismissal) -> Result<()> {
        if dismissal.proposal.is_empty()
            || dismissal.subjects.is_empty()
            || dismissal.subjects.windows(2).any(|w| w[0] >= w[1])
        {
            return Err(ModelError::InvalidValue {
                id: dismissal.id.into(),
                field: "subjects",
            });
        }
        Ok(())
    }

    /// A block instance: its values and member overrides.
    fn check_instance(&self, instance: &BlockInstance) -> Result<()> {
        let bad = |field| ModelError::InvalidValue {
            id: instance.id.into(),
            field,
        };
        let definition = self
            .block_definitions
            .get(&instance.definition)
            .ok_or(ModelError::NotFound(instance.definition.into()))?;
        if instance.values.windows(2).any(|w| w[0].0 >= w[1].0)
            || instance
                .values
                .iter()
                .any(|(name, _)| !definition.parameters.iter().any(|p| &p.name == name))
        {
            return Err(bad("values"));
        }
        if instance.members.iter().any(|m| {
            m.overrides.windows(2).any(|w| w[0] >= w[1])
                || !definition.members.iter().any(|t| t.id() == m.template)
        }) {
            return Err(bad("members"));
        }
        Ok(())
    }

    /// A revision: its index, date and uniqueness.
    fn check_revision(&self, revision: &Revision) -> Result<()> {
        let bad = |field| ModelError::InvalidValue {
            id: revision.id.into(),
            field,
        };
        if revision.index.trim().is_empty() || revision.index.trim() != revision.index {
            return Err(bad("index"));
        }
        if !is_iso_date(&revision.date) {
            return Err(bad("date"));
        }
        if self
            .revisions
            .values()
            .any(|r| r.id != revision.id && r.index == revision.index)
        {
            return Err(ModelError::DuplicateRevision(revision.index.clone()));
        }
        Ok(())
    }

    /// Objects that refer to `id`, from the index.
    fn indexed_referrers(&self, id: AnyId) -> impl Iterator<Item = AnyId> + '_ {
        self.index.referrers.get(&id).into_iter().flatten().copied()
    }

    /// Texts attached to this object must stay on its page.
    fn check_attached_texts(&self, record: &Record, current: Option<&Record>) -> Result<()> {
        if current.is_some()
            && let Some(page) = record.page()
            && !matches!(record, Record::Page(_))
            && let Some(text) = self.indexed_referrers(record.id()).find_map(|r| match r {
                AnyId::Text(t) => self.texts.get(&t).filter(|t| t.page != page),
                _ => None,
            })
        {
            return Err(ModelError::WrongPage {
                id: record.id(),
                expected: text.page,
                found: page,
            });
        }
        Ok(())
    }

    /// Checks that `record` may be stored, replacing `current` if given.
    fn check(&self, record: &Record, current: Option<&Record>) -> Result<()> {
        for target in record.refs() {
            if !self.contains(target) {
                return Err(ModelError::NotFound(target));
            }
        }
        if let Some(field) = record.non_finite_field() {
            return Err(ModelError::NonFinite {
                id: record.id(),
                field,
            });
        }
        match record {
            Record::Device(device) => device.tag.validate()?,
            Record::Cable(cable) => cable.tag.validate()?,
            _ => {}
        }
        match record {
            Record::Symbol(symbol) => self.check_symbol(symbol, current.is_some())?,
            Record::Junction(junction) => self.check_junction(junction)?,
            Record::Wire(wire) => self.check_wire(wire)?,
            Record::Terminal(terminal) => self.check_terminal(terminal)?,
            Record::Device(device) => self.check_device(device)?,
            Record::Cable(cable) => self.check_cable(cable)?,
            Record::Text(text) => self.check_text(text)?,
            Record::Page(page) => self.check_page(page)?,
            Record::PotentialSystem(system) => self.check_system(system)?,
            Record::Structure(structure) => self.check_structure(structure)?,
            Record::Rail(rail) => self.check_rail(rail)?,
            Record::CabinetPlacement(placement) => self.check_placement(placement)?,
            Record::Dismissal(dismissal) => self.check_dismissal(dismissal)?,
            Record::BlockInstance(instance) => self.check_instance(instance)?,
            Record::Revision(revision) => self.check_revision(revision)?,
            Record::BlockDefinition(definition) => self.check_block_definition(definition)?,
            Record::Potential(_) | Record::Part(_) => {}
        }
        self.check_attached_texts(record, current)
    }

    // ----- generic reads ---------------------------------------------------

    pub fn info(&self) -> &ProjectInfo {
        &self.info
    }

    /// Which project this is and how far it has been edited: increases by one with every
    /// committed change (including undo and redo), and differs between two projects. Views cache
    /// derived data, such as a [`Netlist`], against it. Not for showing or saving: see
    /// [`Project::edit_count`].
    pub fn revision(&self) -> u64 {
        self.revision.0
    }

    /// How many committed changes this project has had since it was created or loaded. The
    /// number to print or write to a file.
    pub fn edit_count(&self) -> u64 {
        self.revision.0 & ((1 << EDIT_BITS) - 1)
    }

    /// The id the next new object will get.
    pub fn next_id(&self) -> u64 {
        self.next_id
    }

    /// Any object by typed id.
    pub fn get<E: Entity>(&self, id: E::Id) -> Option<&E> {
        E::table(self).get(&id)
    }

    /// All objects of one kind, in id order.
    pub fn all<E: Entity>(&self) -> impl Iterator<Item = &E> {
        E::table(self).values()
    }

    pub fn contains(&self, id: AnyId) -> bool {
        match id {
            AnyId::Page(id) => self.pages.contains_key(&id),
            AnyId::Device(id) => self.devices.contains_key(&id),
            AnyId::Symbol(id) => self.symbols.contains_key(&id),
            AnyId::Junction(id) => self.junctions.contains_key(&id),
            AnyId::Text(id) => self.texts.contains_key(&id),
            AnyId::PotentialSystem(id) => self.potential_systems.contains_key(&id),
            AnyId::Structure(id) => self.structures.contains_key(&id),
            AnyId::Dismissal(id) => self.dismissals.contains_key(&id),
            AnyId::BlockDefinition(id) => self.block_definitions.contains_key(&id),
            AnyId::BlockInstance(id) => self.block_instances.contains_key(&id),
            AnyId::Revision(id) => self.revisions.contains_key(&id),
            AnyId::Rail(id) => self.rails.contains_key(&id),
            AnyId::CabinetPlacement(id) => self.cabinet_placements.contains_key(&id),
            AnyId::Wire(id) => self.wires.contains_key(&id),
            AnyId::Potential(id) => self.potentials.contains_key(&id),
            AnyId::Terminal(id) => self.terminals.contains_key(&id),
            AnyId::Cable(id) => self.cables.contains_key(&id),
            AnyId::Part(id) => self.parts.contains_key(&id),
        }
    }

    /// A copy of any object as a [`Record`].
    pub fn record(&self, id: AnyId) -> Option<Record> {
        match id {
            AnyId::Page(id) => self.pages.get(&id).cloned().map(Record::Page),
            AnyId::Device(id) => self.devices.get(&id).cloned().map(Record::Device),
            AnyId::Symbol(id) => self.symbols.get(&id).cloned().map(Record::Symbol),
            AnyId::Junction(id) => self.junctions.get(&id).cloned().map(Record::Junction),
            AnyId::Text(id) => self.texts.get(&id).cloned().map(Record::Text),
            AnyId::PotentialSystem(id) => self
                .potential_systems
                .get(&id)
                .cloned()
                .map(Record::PotentialSystem),
            AnyId::Structure(id) => self.structures.get(&id).cloned().map(Record::Structure),
            AnyId::Dismissal(id) => self.dismissals.get(&id).cloned().map(Record::Dismissal),
            AnyId::BlockDefinition(id) => self
                .block_definitions
                .get(&id)
                .cloned()
                .map(Record::BlockDefinition),
            AnyId::BlockInstance(id) => self
                .block_instances
                .get(&id)
                .cloned()
                .map(Record::BlockInstance),
            AnyId::Revision(id) => self.revisions.get(&id).cloned().map(Record::Revision),
            AnyId::Rail(id) => self.rails.get(&id).cloned().map(Record::Rail),
            AnyId::CabinetPlacement(id) => self
                .cabinet_placements
                .get(&id)
                .cloned()
                .map(Record::CabinetPlacement),
            AnyId::Wire(id) => self.wires.get(&id).cloned().map(Record::Wire),
            AnyId::Potential(id) => self.potentials.get(&id).cloned().map(Record::Potential),
            AnyId::Terminal(id) => self.terminals.get(&id).cloned().map(Record::Terminal),
            AnyId::Cable(id) => self.cables.get(&id).cloned().map(Record::Cable),
            AnyId::Part(id) => self.parts.get(&id).cloned().map(Record::Part),
        }
    }

    /// Every object, in an order where each record only refers to records
    /// before it (parts, potentials, pages, devices, terminals, symbols,
    /// junctions, wires, cables). Storage can save these and load them back
    /// with [`Project::from_records`].
    pub fn records(&self) -> impl Iterator<Item = Record> + '_ {
        let parts = self.parts.values().cloned().map(Record::Part);
        let potentials = self.potentials.values().cloned().map(Record::Potential);
        let pages = self.pages.values().cloned().map(Record::Page);
        let devices = self.devices.values().cloned().map(Record::Device);
        let terminals = self.terminals.values().cloned().map(Record::Terminal);
        let symbols = self.symbols.values().cloned().map(Record::Symbol);
        let junctions = self.junctions.values().cloned().map(Record::Junction);
        let wires = self.wires.values().cloned().map(Record::Wire);
        let cables = self.cables.values().cloned().map(Record::Cable);
        let texts = self.texts.values().cloned().map(Record::Text);
        let systems = self
            .potential_systems
            .values()
            .cloned()
            .map(Record::PotentialSystem);
        let structures = self.structures.values().cloned().map(Record::Structure);
        let dismissals = self.dismissals.values().cloned().map(Record::Dismissal);
        let definitions = self
            .block_definitions
            .values()
            .cloned()
            .map(Record::BlockDefinition);
        let instances = self
            .block_instances
            .values()
            .cloned()
            .map(Record::BlockInstance);
        let revisions = self.revisions.values().cloned().map(Record::Revision);
        let rails = self.rails.values().cloned().map(Record::Rail);
        let cabinet_placements = self
            .cabinet_placements
            .values()
            .cloned()
            .map(Record::CabinetPlacement);
        parts
            .chain(structures)
            .chain(potentials)
            .chain(pages)
            .chain(devices)
            .chain(terminals)
            .chain(symbols)
            .chain(junctions)
            .chain(wires)
            .chain(cables)
            .chain(texts)
            .chain(systems)
            .chain(dismissals)
            .chain(definitions)
            .chain(instances)
            .chain(revisions)
            .chain(rails)
            .chain(cabinet_placements)
    }

    /// Rebuilds a project from stored records, in any order, checking every
    /// integrity rule. `next_id` is raised past the largest id if needed.
    pub fn from_records(
        info: ProjectInfo,
        next_id: u64,
        records: impl IntoIterator<Item = Record>,
    ) -> Result<Project> {
        if !crate::record::properties_finite(&info.properties) {
            return Err(ModelError::NonFiniteInfo);
        }
        let mut records: Vec<Record> = records.into_iter().collect();
        records.sort_by_key(|r| (Record::rank(r.kind()), r.id()));
        // A file is opened as it was saved: terminals that share a name under
        // a rule that refuses them (the rule was tightened after they were
        // drawn, or the file came from elsewhere) still load, and the design
        // check lists them. Only new edits are refused.
        let rule = info.rules.terminals.same_name;
        let mut project = Project {
            info,
            next_id: next_id.max(1),
            ..Project::default()
        };
        project.info.rules.terminals.same_name = SameName::Off;
        for record in records {
            project.apply_op(&Op::Insert { record })?;
        }
        project.info.rules.terminals.same_name = rule;
        Ok(project)
    }

    /// Objects that refer to `id` (a page's symbols, a device's symbols, a
    /// symbol's wires, ...), in id order.
    pub fn referrers(&self, id: impl Into<AnyId>) -> impl Iterator<Item = AnyId> + '_ {
        self.index
            .referrers
            .get(&id.into())
            .into_iter()
            .flatten()
            .copied()
    }

    // ----- typed reads -----------------------------------------------------

    pub fn page(&self, id: PageId) -> Option<&Page> {
        self.pages.get(&id)
    }
    pub fn pages(&self) -> impl Iterator<Item = &Page> {
        self.pages.values()
    }
    pub fn device(&self, id: DeviceId) -> Option<&Device> {
        self.devices.get(&id)
    }
    pub fn devices(&self) -> impl Iterator<Item = &Device> {
        self.devices.values()
    }

    /// A device's rated current in amperes: its own
    /// [`RATED_CURRENT_A`] property (an override), else the first of its
    /// parts that states one (catalog data). Checks compare it with the
    /// cross-section of the wires it protects.
    pub fn rated_current_a(&self, device: DeviceId) -> Option<f64> {
        fn amps(properties: &crate::entity::Properties) -> Option<f64> {
            match properties.get(RATED_CURRENT_A)? {
                crate::entity::Value::Int(i) => Some(*i as f64),
                crate::entity::Value::Float(f) => Some(*f),
                _ => None,
            }
        }
        let device = self.devices.get(&device)?;
        amps(&device.properties).or_else(|| {
            device
                .parts
                .iter()
                .filter_map(|p| self.parts.get(p))
                .find_map(|p| amps(&p.properties))
        })
    }
    pub fn symbol(&self, id: SymbolId) -> Option<&SymbolInstance> {
        self.symbols.get(&id)
    }
    /// Every placed symbol in ascending id order (creation order). The
    /// order is guaranteed and stable across saves; use
    /// [`Project::cross_references`] or page contents for reading order.
    pub fn symbols(&self) -> impl Iterator<Item = &SymbolInstance> {
        self.symbols.values()
    }
    pub fn junction(&self, id: JunctionId) -> Option<&Junction> {
        self.junctions.get(&id)
    }
    pub fn text(&self, id: TextId) -> Option<&Text> {
        self.texts.get(&id)
    }
    pub fn texts(&self) -> impl Iterator<Item = &Text> {
        self.texts.values()
    }
    pub fn potential_system(&self, id: PotentialSystemId) -> Option<&PotentialSystem> {
        self.potential_systems.get(&id)
    }
    pub fn potential_systems(&self) -> impl Iterator<Item = &PotentialSystem> {
        self.potential_systems.values()
    }
    fn check_block_definition(&self, definition: &BlockDefinition) -> Result<()> {
        let bad = |field| ModelError::InvalidValue {
            id: definition.id.into(),
            field,
        };
        if definition.name.trim().is_empty() {
            return Err(bad("name"));
        }
        if self
            .block_definitions
            .values()
            .any(|d| d.id != definition.id && d.name == definition.name)
        {
            return Err(ModelError::DuplicateBlock(definition.name.clone()));
        }
        let names: Vec<&str> = definition
            .parameters
            .iter()
            .map(|p| p.name.as_str())
            .collect();
        if names
            .iter()
            .enumerate()
            .any(|(i, n)| n.trim().is_empty() || names[..i].contains(n))
        {
            return Err(bad("parameters"));
        }
        let ids: BTreeSet<AnyId> = definition.members.iter().map(Record::id).collect();
        if ids.len() != definition.members.len() {
            return Err(bad("members"));
        }
        for member in &definition.members {
            let allowed = matches!(
                member,
                Record::Device(_)
                    | Record::Symbol(SymbolInstance {
                        role: SymbolRole::Device { .. } | SymbolRole::Unassigned,
                        ..
                    })
                    | Record::Junction(_)
                    | Record::Wire(_)
                    | Record::Text(_)
            );
            // A template is self-contained: it refers only to its own
            // members (its page id is a placeholder).
            let closed = member
                .refs()
                .into_iter()
                .all(|r| matches!(r, AnyId::Page(_)) || ids.contains(&r));
            // Parts, feeds and potentials belong to the project, not to a
            // template: a captured definition has none.
            let project_wide = match member {
                Record::Device(d) => !d.parts.is_empty(),
                Record::Symbol(s) => !s.feeds.is_empty(),
                Record::Wire(w) => w.potential.is_some(),
                _ => false,
            };
            if !allowed || !closed || project_wide {
                return Err(bad("members"));
            }
        }
        Ok(())
    }

    /// The issued revisions, oldest first.
    pub fn revisions(&self) -> impl Iterator<Item = &Revision> {
        self.revisions.values()
    }

    /// An issued revision by id. Not [`Project::revision`], the edit
    /// counter.
    pub fn issued_revision(&self, id: RevisionId) -> Option<&Revision> {
        self.revisions.get(&id)
    }

    /// The latest issued revision: the project's current index.
    pub fn latest_revision(&self) -> Option<&Revision> {
        self.revisions.values().next_back()
    }

    pub fn revision_by_index(&self, index: &str) -> Option<&Revision> {
        self.revisions.values().find(|r| r.index == index)
    }

    pub fn structures(&self) -> impl Iterator<Item = &Structure> {
        self.structures.values()
    }

    /// The structure node with exactly this tag.
    pub fn structure_by_tag(&self, tag: &DeviceTag) -> Option<&Structure> {
        self.structures.values().find(|s| s.tag == *tag)
    }

    /// The enclosure a tag's location is in: the structure node marked
    /// [`Structure::enclosure`] for the tag's location or the nearest of its
    /// parents (`+CAB1` for `+CAB1+DOOR`), preferring one under the same
    /// function. `None` when the location is not a known enclosure (field).
    pub fn enclosure_of(&self, tag: &DeviceTag) -> Option<&Structure> {
        (1..=tag.location.len()).rev().find_map(|n| {
            let location = &tag.location[..n];
            let candidates = || {
                self.structures
                    .values()
                    .filter(move |s| s.enclosure && s.tag.location == location)
            };
            candidates()
                .find(|s| s.tag.function == tag.function)
                .or_else(|| candidates().find(|s| s.tag.function.is_empty()))
        })
    }

    pub fn dismissals(&self) -> impl Iterator<Item = &Dismissal> {
        self.dismissals.values()
    }

    /// The record of a declined proposal about exactly these subjects
    /// (in any order).
    pub fn dismissal(&self, proposal: &str, subjects: &[AnyId]) -> Option<&Dismissal> {
        let mut wanted = subjects.to_vec();
        wanted.sort();
        wanted.dedup();
        let first = *wanted.first()?;
        self.referrers(first).find_map(|id| match id {
            AnyId::Dismissal(d) => self
                .dismissals
                .get(&d)
                .filter(|d| d.proposal == proposal && d.subjects == wanted),
            _ => None,
        })
    }

    pub fn block_definition(&self, id: BlockDefinitionId) -> Option<&BlockDefinition> {
        self.block_definitions.get(&id)
    }
    pub fn block_definitions(&self) -> impl Iterator<Item = &BlockDefinition> {
        self.block_definitions.values()
    }
    pub fn block_definition_by_name(&self, name: &str) -> Option<&BlockDefinition> {
        self.block_definitions.values().find(|d| d.name == name)
    }
    pub fn block_instance(&self, id: BlockInstanceId) -> Option<&BlockInstance> {
        self.block_instances.get(&id)
    }
    pub fn block_instances(&self) -> impl Iterator<Item = &BlockInstance> {
        self.block_instances.values()
    }

    /// The placed block a drawn object belongs to, if any.
    pub fn block_of(&self, id: impl Into<AnyId>) -> Option<&BlockInstance> {
        let id = id.into();
        self.block_instances
            .values()
            .find(|b| b.members.iter().any(|m| m.actual == id))
    }

    /// Every parameter of a placed block with its value: the one set on
    /// the instance, else the definition's default. In definition order.
    pub fn block_values(&self, instance: BlockInstanceId) -> Vec<(String, crate::Value)> {
        let Some(instance) = self.block_instances.get(&instance) else {
            return Vec::new();
        };
        let Some(definition) = self.block_definitions.get(&instance.definition) else {
            return Vec::new();
        };
        definition
            .parameters
            .iter()
            .map(|p| {
                let value = instance.value(&p.name).unwrap_or(&p.default);
                (p.name.clone(), value.clone())
            })
            .collect()
    }

    /// Whether the user declined this proposal about these subjects.
    pub fn is_dismissed(&self, proposal: &str, subjects: &[AnyId]) -> bool {
        self.dismissal(proposal, subjects).is_some()
    }

    /// The supply system a potential belongs to, if any. Systems can share
    /// members (N and PE in a TN network); then this is the one with the
    /// lowest id, and [`Project::potential_systems`] lists them all.
    pub fn system_of(&self, potential: PotentialId) -> Option<&PotentialSystem> {
        self.referrers(potential).find_map(|id| match id {
            AnyId::PotentialSystem(s) => self.potential_systems.get(&s),
            _ => None,
        })
    }
    pub fn junctions(&self) -> impl Iterator<Item = &Junction> {
        self.junctions.values()
    }
    pub fn wire(&self, id: WireId) -> Option<&Wire> {
        self.wires.get(&id)
    }
    pub fn wires(&self) -> impl Iterator<Item = &Wire> {
        self.wires.values()
    }
    pub fn potential(&self, id: PotentialId) -> Option<&Potential> {
        self.potentials.get(&id)
    }
    pub fn potentials(&self) -> impl Iterator<Item = &Potential> {
        self.potentials.values()
    }
    pub fn terminal(&self, id: TerminalId) -> Option<&Terminal> {
        self.terminals.get(&id)
    }
    pub fn terminals(&self) -> impl Iterator<Item = &Terminal> {
        self.terminals.values()
    }
    pub fn cable(&self, id: CableId) -> Option<&Cable> {
        self.cables.get(&id)
    }
    pub fn cables(&self) -> impl Iterator<Item = &Cable> {
        self.cables.values()
    }
    pub fn part(&self, id: PartId) -> Option<&Part> {
        self.parts.get(&id)
    }
    pub fn parts(&self) -> impl Iterator<Item = &Part> {
        self.parts.values()
    }

    // ----- queries ---------------------------------------------------------

    /// Pages in reading order: the contents list
    /// ([`CONTENTS_GENERATOR`]) opens the set, then drawn pages (schematic
    /// and overview), then the other generated pages (DESIGN §8: their
    /// sections follow the schematic pages). Within each, by structure (function levels, then
    /// location levels, each in natural order; pages without a structure
    /// first), then by name in natural order (`2` before `10`).
    pub fn pages_in_order(&self) -> Vec<&Page> {
        // Sorting compares structure levels and names with a natural order,
        // which showed up in samples at 600 pages; the order is worked out
        // once per revision and only looked up here.
        let order = self.derived(|p| {
            let mut pages: Vec<&Page> = p.pages.values().collect();
            let groups = p.group_order();
            pages.sort_by(|a, b| page_cmp(&groups, a, b));
            PageOrder(pages.into_iter().map(|page| page.id).collect())
        });
        order.0.iter().filter_map(|id| self.pages.get(id)).collect()
    }

    fn group_order(&self) -> GroupOrder<'_> {
        GroupOrder(match self.info.properties.get(PAGE_GROUP_ORDER) {
            Some(Value::Text(text)) => text
                .split(',')
                .map(str::trim)
                .filter(|g| !g.is_empty())
                .collect(),
            _ => Vec::new(),
        })
    }

    /// Compares two pages in reading order (see [`Project::pages_in_order`]).
    pub(crate) fn cmp_pages(&self, a: &Page, b: &Page) -> Ordering {
        page_cmp(&self.group_order(), a, b)
    }

    /// The pages that share `page`'s group, panel and section (contents,
    /// drawn or other generated), `page` included, in reading order. This
    /// is the list a drag in the outline reorders; see
    /// [`Command::ReorderPages`](crate::Command::ReorderPages).
    pub fn sibling_pages(&self, page: PageId) -> Vec<PageId> {
        let Some(this) = self.pages.get(&page) else {
            return Vec::new();
        };
        self.pages_in_order()
            .into_iter()
            .filter(|p| p.structure == this.structure && page_section(p) == page_section(this))
            .map(|p| p.id)
            .collect()
    }

    /// The page groups (`=PUMP1`): the function levels of drawn pages and
    /// of structure nodes, in natural order unless [`PAGE_GROUP_ORDER`]
    /// says otherwise. Pages in no group are not listed.
    pub fn page_groups(&self) -> Vec<DeviceTag> {
        let mut groups: Vec<DeviceTag> = self
            .pages
            .values()
            .map(|p| &p.structure)
            .chain(self.structures.values().map(|s| &s.tag))
            .filter(|t| !t.function.is_empty())
            .map(|t| DeviceTag {
                function: t.function.clone(),
                ..Default::default()
            })
            .collect();
        let order = self.group_order();
        groups.sort_by(|a, b| order.cmp(&a.function, &b.function));
        groups.dedup();
        groups
    }

    /// The panels (locations) of the project, in natural order. A panel
    /// exists once a page or a structure node has its location, so pages
    /// in different page groups under the same location share one panel:
    /// `=PUMP1+CAB1` and `=PUMP2+CAB1` are the same cabinet layout.
    pub fn panels(&self) -> Vec<Panel> {
        let mut locations: Vec<DeviceTag> = self
            .pages
            .values()
            .map(|p| &p.structure)
            .chain(self.structures.values().map(|s| &s.tag))
            .filter(|t| !t.location.is_empty())
            .map(|t| DeviceTag {
                location: t.location.clone(),
                ..Default::default()
            })
            .collect();
        locations.sort_by(|a, b| levels_cmp(&a.location, &b.location));
        locations.dedup();
        let ordered = self.pages_in_order();
        locations
            .into_iter()
            .map(|location| {
                let pages: Vec<&Page> = ordered
                    .iter()
                    .copied()
                    .filter(|p| p.structure.location == location.location)
                    .collect();
                let mut groups: Vec<DeviceTag> = pages
                    .iter()
                    .map(|p| DeviceTag {
                        function: p.structure.function.clone(),
                        ..Default::default()
                    })
                    .collect();
                groups.dedup();
                Panel {
                    location,
                    groups,
                    pages: pages.iter().map(|p| p.id).collect(),
                }
            })
            .collect()
    }

    /// The name for a new page in `structure`: one more than the highest
    /// whole number among that group's and panel's page names (`1` for the
    /// first).
    pub fn next_page_name(&self, structure: &DeviceTag) -> String {
        let highest = self
            .pages
            .values()
            .filter(|p| p.structure.same_structure(structure))
            .filter_map(|p| p.name.parse::<u32>().ok())
            .max()
            .unwrap_or(0);
        (highest + 1).to_string()
    }

    /// Everything drawn on a page.
    pub fn page_contents(&self, page: PageId) -> PageContents {
        let mut contents = PageContents::default();
        for id in self.referrers(page) {
            match id {
                AnyId::Symbol(s) => contents.symbols.push(s),
                AnyId::Junction(j) => contents.junctions.push(j),
                AnyId::Text(t) => contents.texts.push(t),
                AnyId::Wire(w) => contents.wires.push(w),
                _ => {}
            }
        }
        contents
    }

    /// The symbols that draw a device, main function first.
    pub fn symbols_of_device(&self, device: DeviceId) -> Vec<&SymbolInstance> {
        let mut symbols: Vec<&SymbolInstance> = self
            .referrers(device)
            .filter_map(|id| match id {
                AnyId::Symbol(s) => self.symbols.get(&s),
                _ => None,
            })
            .collect();
        symbols.sort_by_key(|s| {
            (
                !matches!(s.role, SymbolRole::Device { main: true, .. }),
                s.id,
            )
        });
        symbols
    }

    /// The symbols that draw a terminal.
    pub fn symbols_of_terminal(&self, terminal: TerminalId) -> Vec<&SymbolInstance> {
        self.referrers(terminal)
            .filter_map(|id| match id {
                AnyId::Symbol(s) => self.symbols.get(&s),
                _ => None,
            })
            .collect()
    }

    /// Groups of two or more terminals on one strip with the same name and
    /// level (two `-X2:1` on level 1), each in strip order, groups by strip,
    /// name and level. Levels of a multi-level terminal may share a name and
    /// are never grouped. With [`SameName::Off`](crate::SameName) these are
    /// design check findings; under `Join` each group is one point, and
    /// `Refuse` keeps the list empty.
    pub fn terminal_designation_groups(&self) -> Vec<Vec<TerminalId>> {
        let mut by_name: BTreeMap<(DeviceId, &str, u8), Vec<&Terminal>> = BTreeMap::new();
        for terminal in self.terminals.values() {
            by_name
                .entry((terminal.strip, terminal.name.as_str(), terminal.level))
                .or_default()
                .push(terminal);
        }
        type Key<'a> = (DeviceId, &'a str, u8);
        let mut groups: Vec<(Key<'_>, Vec<TerminalId>)> = by_name
            .into_iter()
            .filter(|(_, ts)| ts.len() > 1)
            .map(|(key, mut ts)| {
                ts.sort_by_key(|t| (t.order, t.id));
                (key, ts.into_iter().map(|t| t.id).collect())
            })
            .collect();
        groups.sort_by(|(a, _), (b, _)| {
            a.0.cmp(&b.0)
                .then_with(|| natural_cmp(a.1, b.1))
                .then(a.2.cmp(&b.2))
        });
        groups.into_iter().map(|(_, g)| g).collect()
    }

    /// Terminals of a strip in strip order (by `order`, then name).
    pub fn terminals_of_strip(&self, strip: DeviceId) -> Vec<&Terminal> {
        let mut terminals: Vec<&Terminal> = self
            .referrers(strip)
            .filter_map(|id| match id {
                AnyId::Terminal(t) => self.terminals.get(&t),
                _ => None,
            })
            .collect();
        terminals.sort_by(|a, b| {
            a.order
                .cmp(&b.order)
                .then_with(|| natural_cmp(&a.name, &b.name))
                .then(a.level.cmp(&b.level))
                .then(a.id.cmp(&b.id))
        });
        terminals
    }

    /// Wires ending on an endpoint.
    pub fn wires_at(&self, end: impl Into<Endpoint>) -> impl Iterator<Item = WireId> + '_ {
        self.index
            .wires_at
            .get(&end.into())
            .into_iter()
            .flatten()
            .copied()
    }

    /// Page position of an endpoint.
    pub fn endpoint_position(&self, end: Endpoint) -> Option<Point> {
        match end {
            Endpoint::Pin { symbol, pin } => self.symbols.get(&symbol)?.pin_position(pin),
            Endpoint::Junction { junction } => self.junctions.get(&junction).map(|j| j.position),
            Endpoint::Free { at } => Some(at),
        }
    }

    /// Pins that no wire ends on.
    pub fn unconnected_pins(&self) -> Vec<PinRef> {
        let mut out = Vec::new();
        for symbol in self.symbols.values() {
            for pin in 0..symbol.pins.len() {
                let pin = u16::try_from(pin).expect("pin count fits u16");
                let end = Endpoint::pin(symbol.id, pin);
                if !self.index.wires_at.contains_key(&end) {
                    out.push(PinRef::new(symbol.id, pin));
                }
            }
        }
        out
    }

    /// Devices with exactly this tag.
    pub fn devices_by_tag(&self, tag: &DeviceTag) -> Vec<DeviceId> {
        self.devices
            .values()
            .filter(|d| &d.tag == tag)
            .map(|d| d.id)
            .collect()
    }

    /// Tags used by more than one device or cable. Empty tags are ignored.
    pub fn duplicate_tags(&self) -> Vec<(DeviceTag, Vec<AnyId>)> {
        let mut by_tag: BTreeMap<&DeviceTag, Vec<AnyId>> = BTreeMap::new();
        for d in self.devices.values() {
            by_tag.entry(&d.tag).or_default().push(d.id.into());
        }
        for c in self.cables.values() {
            by_tag.entry(&c.tag).or_default().push(c.id.into());
        }
        by_tag
            .into_iter()
            .filter(|(tag, ids)| !tag.is_empty() && ids.len() > 1)
            .map(|(tag, ids)| (tag.clone(), ids))
            .collect()
    }

    /// The next free device number for a letter code within the structure
    /// (function and location) of `structure`: one more than the highest used.
    /// `next_tag_number(&"=A1".parse()?, "K")` is 3 when `=A1-K1` and `=A1-K2` exist.
    pub fn next_tag_number(&self, structure: &DeviceTag, letter_code: &str) -> u32 {
        self.devices
            .values()
            .map(|d| &d.tag)
            .chain(self.cables.values().map(|c| &c.tag))
            .filter(|t| t.same_structure(structure) && t.letter_code() == letter_code)
            .filter_map(DeviceTag::number)
            .max()
            .map_or(1, |n| n + 1)
    }

    /// The wires with one end on the given symbols and junctions and the
    /// other end elsewhere: what a move or a block capture of `items`
    /// would cut. Sorted by id.
    pub fn wires_leaving(&self, items: &[AnyId]) -> Vec<WireId> {
        let inside: BTreeSet<AnyId> = items.iter().copied().collect();
        let mut out: Vec<WireId> = inside
            .iter()
            .flat_map(|&id| self.referrers(id))
            .filter_map(|r| match r {
                AnyId::Wire(w) => self.wires.get(&w),
                _ => None,
            })
            .filter(|w| {
                let [a, b] = w.ends().map(crate::record::endpoint_owner);
                // An open end goes along with the end it is drawn from.
                matches!((a, b), (Some(a), Some(b)) if inside.contains(&a) != inside.contains(&b))
            })
            .map(|w| w.id)
            .collect();
        out.sort();
        out.dedup();
        out
    }

    /// The cable whose core carries a wire, if any.
    pub fn cable_of_wire(&self, wire: WireId) -> Option<CableId> {
        self.referrers(wire).find_map(|id| match id {
            AnyId::Cable(c) => Some(c),
            _ => None,
        })
    }

    /// The cable core carrying a wire: cable and core index.
    pub fn core_of_wire(&self, wire: WireId) -> Option<(CableId, usize)> {
        let cable = self.cable_of_wire(wire)?;
        let core = self.cables[&cable]
            .cores
            .iter()
            .position(|c| c.wire == Some(wire))?;
        Some((cable, core))
    }

    /// Full designation of a terminal, e.g. `=A1-X1:3`.
    pub fn terminal_designation(&self, terminal: TerminalId) -> Option<String> {
        let t = self.terminals.get(&terminal)?;
        let strip = self.devices.get(&t.strip)?;
        Some(format!("{}:{}", strip.tag, t.name))
    }

    /// Full designation of a connection point, e.g. `-K1:13` or `-X1:3`.
    /// Pins of symbols without a device or terminal give just the pin name.
    pub fn pin_designation(&self, pin: PinRef) -> Option<String> {
        let symbol = self.symbols.get(&pin.symbol)?;
        let name = &symbol.pins.get(usize::from(pin.pin))?.name;
        Some(match &symbol.role {
            SymbolRole::Device { device, .. } => format!("{}:{}", self.devices[device].tag, name),
            SymbolRole::Terminal { .. } => {
                self.terminal_designation(symbol.terminal_of_pin(pin.pin)?)?
            }
            _ => name.clone(),
        })
    }

    /// A result derived from the project, worked out once per
    /// [`revision`](Self::revision) and shared. `T` names the result (give each
    /// derived result its own type, a newtype if need be); `build` runs only
    /// when no result of that type exists for this revision. Meant for what the
    /// window asks for every frame and an edit changes: proposals, summaries.
    pub fn derived<T: Send + Sync + 'static>(
        &self,
        build: impl FnOnce(&Project) -> T,
    ) -> std::sync::Arc<T> {
        let key = std::any::TypeId::of::<T>();
        let hit = self.derived_cache.0.lock().ok().and_then(|m| {
            m.get(&key)
                .filter(|(revision, _)| *revision == self.revision.0)
                .map(|(_, value)| value.clone())
        });
        if let Some(value) = hit.and_then(|v| v.downcast::<T>().ok()) {
            return value;
        }
        // Built outside the lock: `build` may ask for another derived result.
        let value = std::sync::Arc::new(build(self));
        if let Ok(mut m) = self.derived_cache.0.lock() {
            m.insert(key, (self.revision.0, value.clone()));
        }
        value
    }

    /// The connectivity graph of the current state. Built once per
    /// [`revision`](Self::revision) and shared, so calling it in a loop or from
    /// every report costs one build, not one per call.
    pub fn netlist(&self) -> std::sync::Arc<Netlist> {
        let Ok(mut slot) = self.netlist_cache.0.lock() else {
            return std::sync::Arc::new(Netlist::build(self));
        };
        if let Some(cached) = slot.as_ref().filter(|n| n.revision() == self.revision.0) {
            return cached.clone();
        }
        let built = std::sync::Arc::new(Netlist::build(self));
        *slot = Some(built.clone());
        built
    }
}

/// `YYYY-MM-DD` with a plausible month and day.
fn is_iso_date(date: &str) -> bool {
    let b = date.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let num = |r: std::ops::Range<usize>| {
        b[r].iter().try_fold(0u32, |n, &c| {
            c.is_ascii_digit().then(|| n * 10 + u32::from(c - b'0'))
        })
    };
    matches!(
        (num(0..4), num(5..7), num(8..10)),
        (Some(_), Some(1..=12), Some(1..=31))
    )
}

#[cfg(test)]
mod tests {
    use super::natural_cmp;
    use std::cmp::Ordering;

    #[test]
    fn natural_order() {
        assert_eq!(natural_cmp("2", "10"), Ordering::Less);
        assert_eq!(natural_cmp("1.2", "1.10"), Ordering::Less);
        assert_eq!(natural_cmp("a10", "a9"), Ordering::Greater);
        assert_eq!(natural_cmp("007", "7"), Ordering::Equal);
        assert_eq!(natural_cmp("X", "X1"), Ordering::Less);
    }
}
