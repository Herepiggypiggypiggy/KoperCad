//! The cross-reference index: every coil, contact, terminal and interruption
//! point, where it is drawn and what it refers to.

use std::collections::HashMap;

use novo_core::{
    AnyId, DeviceId, DeviceTag, Location, Match, PageId, Project, SymbolId, SymbolRole, Value,
    natural_cmp,
};

use crate::function::{ContactKind, Functions};

/// What a group of cross-referenced symbols has in common.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Owner {
    /// The symbols drawing one device: a coil and its contacts, or the
    /// terminals of a terminal strip.
    Device(DeviceId),
    /// Interruption points sharing a name.
    Interruption(String),
}

/// One cross-referenced symbol.
#[derive(Debug, Clone, PartialEq)]
pub struct Reference {
    pub symbol: SymbolId,
    pub owner: Owner,
    /// The device's main function (a contactor's coil).
    pub main: bool,
    pub kind: ContactKind,
    /// Connection designations, `13-14`, or `1-2 3-4 5-6` for main contacts.
    /// Empty for symbols that are neither a main function nor a contact.
    pub pins: String,
    /// Page, page structure and column, from [`Project::location_of`].
    pub location: Location,
    /// Position in the project's reading order (pages in natural order,
    /// then left to right, then top to bottom), as in
    /// [`Project::cross_references`].
    pub order: usize,
}

impl Reference {
    /// The device this symbol draws, if any.
    pub fn device(&self) -> Option<DeviceId> {
        match self.owner {
            Owner::Device(d) => Some(d),
            Owner::Interruption(_) => None,
        }
    }

    /// The location as reference text: `3.4`.
    pub fn target(&self) -> String {
        self.location.to_string()
    }

    /// The location as read from a page with structure `reader`: `3.4`,
    /// or `=A2/3.4` when this symbol's page has a different structure
    /// ([`Location::qualified`]).
    pub fn target_from(&self, reader: &DeviceTag) -> String {
        self.location.qualified(reader)
    }

    /// One row of a contact image or reference list: `NO 13-14 3.4`.
    pub fn row(&self) -> String {
        self.row_from(&DeviceTag::default())
    }

    /// One row of a contact image drawn on the page: [`Reference::row_from`]
    /// without the kind when the contact numbers already say it, so
    /// `13-14 3.4` but `NO A-B 3.4`.
    pub fn image_row_from(&self, reader: &DeviceTag) -> String {
        if self.kind.numbered_as(&self.pins) {
            format!("{} {}", self.pins, self.target_from(reader))
        } else {
            self.row_from(reader)
        }
    }

    /// One row of the Shift+G list: the page first (`3.4`, then the page
    /// title when it has one), then the connection (`NO 13-14`), so the
    /// list reads down the project page by page.
    pub fn list_row_from(&self, reader: &DeviceTag, page_title: &str) -> String {
        let connection = [self.kind.label(), &self.pins]
            .iter()
            .filter(|s| !s.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join(" ");
        let mut row = self.target_from(reader);
        if !page_title.is_empty() {
            row.push(' ');
            row.push_str(page_title);
        }
        if !connection.is_empty() {
            row.push_str("  \u{b7}  ");
            row.push_str(&connection);
        }
        row
    }

    /// [`Reference::row`] as read from a page with structure `reader`.
    pub fn row_from(&self, reader: &DeviceTag) -> String {
        [self.kind.label(), &self.pins, &self.target_from(reader)]
            .iter()
            .filter(|s| !s.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// What to highlight when a symbol or device is selected: related symbols
/// on the same page, and the rest for the tool dock hint (DESIGN.md §3).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Highlight {
    pub on_page: Vec<SymbolId>,
    pub off_page: Vec<Reference>,
    /// Device tag or interruption name, for the dock hint.
    pub name: String,
    /// Structure of the page being read, for the reference format.
    pub reader: DeviceTag,
}

impl Highlight {
    pub fn is_empty(&self) -> bool {
        self.on_page.is_empty() && self.off_page.is_empty()
    }

    /// Dock hint text: `-K1 elsewhere: NO 13-14 3.4, NC 21-22 5.2`.
    /// Empty when nothing is off the page.
    pub fn dock_hint(&self) -> String {
        if self.off_page.is_empty() {
            return String::new();
        }
        let rows: Vec<String> = self
            .off_page
            .iter()
            .map(|r| r.row_from(&self.reader))
            .collect();
        format!("{} elsewhere: {}", self.name, rows.join(", "))
    }
}

/// Where Ctrl+K with an exact tag goes; see [`XrefIndex::go_to_tag`].
#[derive(Debug, Clone, PartialEq)]
pub struct TagJump<'i> {
    pub device: DeviceId,
    /// Where to jump: the main function, else the first occurrence.
    pub main: &'i Reference,
    /// Every other place the device occurs, in reading order.
    pub others: Vec<&'i Reference>,
}

/// Where a [`Label`] goes relative to its symbol.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LabelAnchor {
    /// Under the symbol, left-aligned with it: a coil's contact image
    /// (IEC 61082), clear of the incoming wire and of the top-right
    /// warning mark.
    Below,
    /// Right of the symbol, on its centre line: a contact's single
    /// reference, an interruption point's partners.
    Right,
}

/// Most other interruption points of one name that are all listed next to
/// each of them.
pub const MAX_LISTED_PARTNERS: usize = 4;

/// Cross-reference text to draw next to a symbol.
#[derive(Debug, Clone, PartialEq)]
pub struct Label {
    pub symbol: SymbolId,
    pub anchor: LabelAnchor,
    /// One line per row; a coil's contact image has one row per contact.
    pub lines: Vec<String>,
    /// The device has more contacts of some kind drawn than it has
    /// (see [`Issue::TooManyContacts`]); draw the image as a warning.
    pub warning: bool,
    /// A coil's contact image as table rows (`lines` has the same rows as
    /// text, then the warnings): one row per contact group, for drawing a
    /// contact table. Empty for every other label.
    pub rows: Vec<LabelRow>,
    /// The contacts the device has that no symbol draws (from its
    /// `contacts.*` properties), after the rows: see [`SpareRow`].
    pub spare: Vec<SpareRow>,
    /// Spare contacts beyond [`MAX_SPARE_ROWS`] that are not listed in
    /// `spare`, so a mistyped `contacts.no = 3000000` stays a short table.
    pub spare_more: usize,
}

/// Most spare rows one contact table lists; the rest are only counted.
pub const MAX_SPARE_ROWS: usize = 32;

impl Label {
    /// `and 12 more spare`, the line that stands for the spare contacts
    /// [`Label::spare`] does not list.
    pub fn spare_more_line(&self) -> Option<String> {
        (self.spare_more > 0).then(|| format!("and {} more spare", self.spare_more))
    }

    /// The lines that are not table rows (`! 2 NO drawn, 1 available`).
    pub fn extra_lines(&self) -> &[String] {
        &self.lines[self.rows.len().min(self.lines.len())..]
    }
}

/// One row of a coil's contact table: a contact group, where it is drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabelRow {
    /// The contact symbol this row stands for: a click on the row can jump
    /// there.
    pub symbol: SymbolId,
    pub kind: ContactKind,
    /// Connection designations, `13-14` or `1-2 3-4 5-6`.
    pub pins: String,
    /// Where it is drawn as read from the coil's page: `3.4`, `=A2/3.4`.
    pub location: String,
}

/// A contact the device has and the drawing does not use, for the dim
/// rows at the end of a contact table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpareRow {
    pub kind: ContactKind,
    /// Connection designations, or empty when they cannot be told. They are
    /// not read from the part: they continue the EN 50005 sequence of the
    /// contacts that are drawn (`13-14`, `23-24` drawn, so `33-34` next), and
    /// only when every drawn contact follows it. A main contact is numbered
    /// `1-2 3-4 5-6` only when none is drawn.
    pub pins: String,
}

/// Device property giving how many contacts of a kind the device has,
/// until parts (WS-07) supply it: `contacts.main`, `contacts.no`,
/// `contacts.nc`, `contacts.co` (integers).
pub fn contact_limit_property(kind: ContactKind) -> Option<&'static str> {
    match kind {
        ContactKind::Power => Some("contacts.main"),
        ContactKind::NormallyOpen => Some("contacts.no"),
        ContactKind::NormallyClosed => Some("contacts.nc"),
        ContactKind::Changeover => Some("contacts.co"),
        ContactKind::Other => None,
    }
}

/// Something the cross references cannot resolve, for the design checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Issue {
    /// Contacts of a device that has no main function (no coil).
    NoMain {
        device: DeviceId,
        symbols: Vec<SymbolId>,
    },
    /// A device drawn with more than one main function.
    SeveralMains {
        device: DeviceId,
        symbols: Vec<SymbolId>,
    },
    /// More contacts of one kind drawn than the device has.
    TooManyContacts {
        device: DeviceId,
        kind: ContactKind,
        drawn: usize,
        available: usize,
    },
    /// An interruption point with no partner of the same name.
    LoneInterruption { symbol: SymbolId, name: String },
}

#[derive(Debug, Clone, Default)]
struct Group {
    name: String,
    /// Main functions first, then reading order.
    symbols: Vec<SymbolId>,
    /// Contact kinds over their limit: (kind, drawn, available).
    over: Vec<(ContactKind, usize, usize)>,
    /// How many contacts of each kind the device has, where it says.
    available: Vec<(ContactKind, usize)>,
}

/// Cross references of a whole project, built from one revision of it.
///
/// Building is a single pass over the symbols, so the app rebuilds it after
/// every change (see [`LiveXref`]) and references are never stale: moving,
/// renaming or deleting anything shows in the next frame. Locations and
/// order are the model's ([`Project::location_of`],
/// [`Project::cross_references`]); this adds what the drawing and the
/// navigation need on top.
#[derive(Debug, Clone, Default)]
pub struct XrefIndex {
    revision: u64,
    refs: HashMap<SymbolId, Reference>,
    groups: HashMap<Owner, Group>,
    by_page: HashMap<PageId, Vec<SymbolId>>,
    structures: HashMap<PageId, DeviceTag>,
}

const LIMITED_KINDS: [ContactKind; 4] = [
    ContactKind::Power,
    ContactKind::NormallyOpen,
    ContactKind::NormallyClosed,
    ContactKind::Changeover,
];

impl XrefIndex {
    pub fn build(project: &Project, functions: &dyn Functions) -> Self {
        let mut index = XrefIndex {
            revision: project.revision(),
            ..XrefIndex::default()
        };
        let pages = project.pages_in_order();
        let page_rank: HashMap<PageId, usize> = pages
            .iter()
            .enumerate()
            .map(|(rank, p)| (p.id, rank))
            .collect();
        index.structures = pages
            .iter()
            .map(|p| (p.id, p.structure.clone()))
            .filter(|(_, s)| !s.is_empty())
            .collect();

        let mut found = Vec::new();
        for sym in project.symbols() {
            let (owner, main) = match &sym.role {
                SymbolRole::Device { device, main } => (Owner::Device(*device), *main),
                SymbolRole::Interruption { name } => (Owner::Interruption(name.clone()), false),
                SymbolRole::Terminal { terminals } => {
                    let Some(strip) = terminals
                        .first()
                        .and_then(|t| project.terminal(*t))
                        .map(|t| t.strip)
                    else {
                        continue;
                    };
                    (Owner::Device(strip), false)
                }
                _ => continue,
            };
            let (Some(location), Some(&rank)) =
                (project.location_of(sym.id), page_rank.get(&sym.page))
            else {
                continue;
            };
            let kind = match sym.role {
                SymbolRole::Device { .. } => {
                    ContactKind::classify(functions.function(&sym.symbol), &sym.symbol)
                }
                _ => ContactKind::Other,
            };
            found.push((rank, sym, owner, main, kind, location));
        }
        // The model's reading order: page, then x, then y, then id.
        found.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then(a.1.placement.origin.x.total_cmp(&b.1.placement.origin.x))
                .then(a.1.placement.origin.y.total_cmp(&b.1.placement.origin.y))
                .then(a.1.id.cmp(&b.1.id))
        });

        index.refs.reserve(found.len());
        for (order, (_, sym, owner, main, kind, location)) in found.into_iter().enumerate() {
            let mut names: Vec<&str> = sym.pins.iter().map(|p| p.name.as_str()).collect();
            names.sort_by(|a, b| natural_cmp(a, b));
            let pins =
                if kind == ContactKind::Power && names.len().is_multiple_of(2) && names.len() > 2 {
                    names
                        .chunks(2)
                        .map(|pair| pair.join("-"))
                        .collect::<Vec<_>>()
                        .join(" ")
                } else if kind.is_contact() || main {
                    names.join("-")
                } else {
                    String::new()
                };
            index.by_page.entry(sym.page).or_default().push(sym.id);
            index
                .groups
                .entry(owner.clone())
                .or_default()
                .symbols
                .push(sym.id);
            index.refs.insert(
                sym.id,
                Reference {
                    symbol: sym.id,
                    owner,
                    main,
                    kind,
                    pins,
                    location,
                    order,
                },
            );
        }

        for (owner, group) in &mut index.groups {
            let refs = &index.refs;
            // Symbols went in in reading order; a stable sort puts mains first.
            group.symbols.sort_by_key(|s| !refs[s].main);
            match owner {
                Owner::Device(d) => {
                    let Some(device) = project.device(*d) else {
                        continue;
                    };
                    group.name = device.tag.to_string();
                    for kind in LIMITED_KINDS {
                        let Some(Value::Int(limit)) =
                            contact_limit_property(kind).and_then(|key| device.properties.get(key))
                        else {
                            continue;
                        };
                        // A negative count is a typing error, not "none".
                        let Ok(available) = usize::try_from(*limit) else {
                            continue;
                        };
                        group.available.push((kind, available));
                        let drawn = group
                            .symbols
                            .iter()
                            .filter(|s| !refs[*s].main && refs[*s].kind == kind)
                            .count();
                        if drawn > available {
                            group.over.push((kind, drawn, available));
                        }
                    }
                }
                Owner::Interruption(name) => group.name = name.clone(),
            }
        }
        index
    }

    /// The project revision this index was built from.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The reference of one symbol, if it draws a device or terminal or is
    /// an interruption point.
    pub fn reference(&self, symbol: SymbolId) -> Option<&Reference> {
        self.refs.get(&symbol)
    }

    fn group_refs(&self, owner: &Owner) -> Vec<&Reference> {
        self.groups
            .get(owner)
            .map(|g| g.symbols.iter().map(|s| &self.refs[s]).collect())
            .unwrap_or_default()
    }

    /// Every symbol drawing a device, main function first, then in reading
    /// order: the Shift+G list for a selected device.
    pub fn device_references(&self, device: DeviceId) -> Vec<&Reference> {
        self.group_refs(&Owner::Device(device))
    }

    /// Every place the selected symbol's device (or interruption name)
    /// occurs, the symbol itself included: the Shift+G list.
    pub fn all_references(&self, symbol: SymbolId) -> Vec<&Reference> {
        self.refs
            .get(&symbol)
            .map(|r| self.group_refs(&r.owner))
            .unwrap_or_default()
    }

    /// Where G jumps from a symbol: from a coil to its contacts in reading
    /// order, from a contact to its coil, from an interruption point to the
    /// others of the same name, from a terminal to the strip's other
    /// terminals.
    pub fn partners(&self, symbol: SymbolId) -> Vec<&Reference> {
        let Some(me) = self.refs.get(&symbol) else {
            return Vec::new();
        };
        let others = self
            .group_refs(&me.owner)
            .into_iter()
            .filter(|r| r.symbol != symbol);
        match me.owner {
            Owner::Device(_) if !me.main && me.kind.is_contact() => {
                others.filter(|r| r.main).collect()
            }
            _ => others.collect(),
        }
    }

    /// The main function (coil) of a device, if drawn.
    pub fn main_of(&self, device: DeviceId) -> Option<&Reference> {
        self.device_references(device).into_iter().find(|r| r.main)
    }

    /// The contacts of a device, main contacts first, then in reading order:
    /// the rows of the contact image under its coil.
    pub fn contact_image(&self, device: DeviceId) -> Vec<&Reference> {
        let mut rows: Vec<&Reference> = self
            .device_references(device)
            .into_iter()
            .filter(|r| !r.main && r.kind.is_contact())
            .collect();
        rows.sort_by_key(|r| (r.kind != ContactKind::Power, r.order));
        rows
    }

    /// The interruption points an interruption point prints next to
    /// itself: all the others of its name, or, when there are more than
    /// [`MAX_LISTED_PARTNERS`], only the one before and the one after it in
    /// reading order (a chain), so the list never runs off the sheet.
    /// Jumping and highlighting still reach all of them.
    fn chained(&self, symbol: SymbolId) -> Vec<&Reference> {
        let partners = self.partners(symbol);
        if partners.len() <= MAX_LISTED_PARTNERS {
            return partners;
        }
        let Some(me) = self.refs.get(&symbol) else {
            return Vec::new();
        };
        let after = partners.partition_point(|r| r.order < me.order);
        partners
            .iter()
            .skip(after.saturating_sub(1))
            .take(if after == 0 { 1 } else { 2 })
            .copied()
            .collect()
    }

    /// The cross-reference text drawn next to a symbol: a coil's contact
    /// image, the coil location next to a contact (`3.4`), the partner
    /// locations next to an interruption point. `None` when there is
    /// nothing to show.
    pub fn label(&self, symbol: SymbolId) -> Option<Label> {
        let me = self.refs.get(&symbol)?;
        let mut warning = false;
        let mut rows: Vec<LabelRow> = Vec::new();
        let mut spare: Vec<SpareRow> = Vec::new();
        let mut spare_more = 0;
        let lines: Vec<String> = match &me.owner {
            Owner::Device(device) if me.main => {
                let image = self.contact_image(*device);
                (spare, spare_more) = self.spare_contacts(&self.groups[&me.owner], &image);
                rows = image
                    .iter()
                    .map(|r| LabelRow {
                        symbol: r.symbol,
                        kind: r.kind,
                        pins: r.pins.clone(),
                        location: r.target_from(&me.location.structure),
                    })
                    .collect();
                let mut lines: Vec<String> = image
                    .into_iter()
                    .map(|r| r.image_row_from(&me.location.structure))
                    .collect();
                for &(kind, drawn, available) in &self.groups[&me.owner].over {
                    warning = true;
                    lines.push(format!(
                        "! {drawn} {} drawn, {available} available",
                        kind.label()
                    ));
                }
                lines
            }
            Owner::Device(_) if !me.kind.is_contact() => Vec::new(),
            _ => {
                let partners = match me.owner {
                    Owner::Interruption(_) => self.chained(symbol),
                    _ => self.partners(symbol),
                };
                let targets: Vec<String> = partners
                    .iter()
                    .map(|r| r.target_from(&me.location.structure))
                    .collect();
                match me.owner {
                    // A branch's list stands under its arrow, where a long line runs off the sheet.
                    Owner::Interruption(_) => wrapped(targets, LIST_WIDTH),
                    _ if targets.is_empty() => Vec::new(),
                    _ => vec![targets.join(" ")],
                }
            }
        };
        let anchor = if me.main {
            LabelAnchor::Below
        } else {
            LabelAnchor::Right
        };
        (!lines.is_empty()).then_some(Label {
            symbol,
            anchor,
            lines,
            warning,
            rows,
            spare,
            spare_more,
        })
    }

    /// The contacts a device has beyond the ones drawn, with their
    /// numbers where they can be told (see [`SpareRow::pins`]).
    fn spare_contacts(&self, group: &Group, drawn: &[&Reference]) -> (Vec<SpareRow>, usize) {
        // Ordinals (the first digit of 13-14, 21-22, ...) already taken by
        // a drawn contact; `None` when one does not follow EN 50005.
        let mut taken = [false; 10];
        let mut numbered = true;
        for r in drawn.iter().filter(|r| r.kind != ContactKind::Power) {
            // `numbered_as` ignores separators, so the first digit is the
            // first byte of the first term, not of the string.
            let first = r
                .pins
                .split([' ', '-'])
                .find(|t| !t.is_empty())
                .and_then(|t| t.bytes().next())
                .filter(|d| (b'1'..=b'9').contains(d));
            match first {
                Some(d) if r.kind.numbered_as(&r.pins) => taken[usize::from(d - b'0')] = true,
                _ => numbered = false,
            }
        }
        let mut out = Vec::new();
        let mut more = 0usize;
        for &(kind, available) in &group.available {
            let used = drawn.iter().filter(|r| r.kind == kind).count();
            for k in used..available {
                if out.len() >= MAX_SPARE_ROWS {
                    more = more.saturating_add(available - k);
                    break;
                }
                let pins = match kind.function_digits() {
                    Some(digits) if numbered => {
                        (1..10).find(|&o| !taken[o]).map_or_else(String::new, |o| {
                            taken[o] = true;
                            digits
                                .iter()
                                .map(|d| format!("{o}{d}"))
                                .collect::<Vec<_>>()
                                .join("-")
                        })
                    }
                    None if kind == ContactKind::Power && used == 0 && k == 0 => {
                        "1-2 3-4 5-6".into()
                    }
                    _ => String::new(),
                };
                out.push(SpareRow { kind, pins });
            }
        }
        (out, more)
    }

    /// Labels of every cross-referenced symbol on a page.
    pub fn labels_on_page(&self, page: PageId) -> Vec<Label> {
        self.symbols_on_page(page)
            .iter()
            .filter_map(|&s| self.label(s))
            .collect()
    }

    /// Cross-referenced symbols drawn on a page, in reading order.
    pub fn symbols_on_page(&self, page: PageId) -> &[SymbolId] {
        self.by_page.get(&page).map_or(&[], Vec::as_slice)
    }

    /// What selecting a symbol highlights: the other symbols of its device
    /// (or interruption name) on its own page, the rest listed off-page.
    /// Selecting a coil lights its contacts, selecting a contact its coil.
    pub fn highlight(&self, symbol: SymbolId) -> Highlight {
        let Some(me) = self.refs.get(&symbol) else {
            return Highlight::default();
        };
        let mut h = self.split(&me.owner, me.location.page);
        h.on_page.retain(|&s| s != symbol);
        h.off_page.retain(|r| r.symbol != symbol);
        h
    }

    /// What selecting a device (in a list or search) highlights while
    /// `page` is shown.
    pub fn highlight_device(&self, device: DeviceId, page: PageId) -> Highlight {
        self.split(&Owner::Device(device), page)
    }

    fn split(&self, owner: &Owner, page: PageId) -> Highlight {
        let mut h = Highlight {
            name: self
                .groups
                .get(owner)
                .map(|g| g.name.clone())
                .unwrap_or_default(),
            reader: self.structures.get(&page).cloned().unwrap_or_default(),
            ..Highlight::default()
        };
        for r in self.group_refs(owner) {
            if r.location.page == page {
                h.on_page.push(r.symbol);
            } else {
                h.off_page.push(r.clone());
            }
        }
        h
    }

    /// Devices matching a typed tag ([`Project::search`], best match
    /// first), each with every place it occurs. `K1` and `-K1` find
    /// `=A1+CAB1-K1`.
    pub fn find<'i>(
        &'i self,
        project: &Project,
        query: &str,
    ) -> Vec<(DeviceId, Vec<&'i Reference>)> {
        project
            .search(query)
            .into_iter()
            .filter_map(|hit| match hit.id {
                AnyId::Device(d) => Some((d, self.device_references(d))),
                _ => None,
            })
            .collect()
    }

    /// Ctrl+K with an exact tag, then Enter: the device's main location to
    /// jump to (its coil, else its first occurrence) and every other
    /// location to list. `None` unless the best search hit is a device
    /// matching exactly and drawn somewhere.
    pub fn go_to_tag<'i>(&'i self, project: &Project, query: &str) -> Option<TagJump<'i>> {
        let hit = project.search(query).into_iter().next()?;
        let AnyId::Device(device) = hit.id else {
            return None;
        };
        if hit.quality != Match::Exact {
            return None;
        }
        let mut all = self.device_references(device);
        if all.is_empty() {
            return None;
        }
        let main = all.remove(0);
        Some(TagJump {
            device,
            main,
            others: all,
        })
    }

    /// Unresolved references, for the design checks (WS-14), in reading
    /// order.
    pub fn issues(&self) -> Vec<Issue> {
        let mut issues = Vec::new();
        for (owner, group) in &self.groups {
            let first = group
                .symbols
                .first()
                .map_or(usize::MAX, |s| self.refs[s].order);
            match owner {
                Owner::Device(device) => {
                    let (mains, contacts): (Vec<SymbolId>, Vec<SymbolId>) = group
                        .symbols
                        .iter()
                        .filter(|s| self.refs[*s].main || self.refs[*s].kind.is_contact())
                        .partition(|s| self.refs[*s].main);
                    if mains.is_empty() && !contacts.is_empty() {
                        issues.push((
                            first,
                            Issue::NoMain {
                                device: *device,
                                symbols: contacts,
                            },
                        ));
                    } else if mains.len() > 1 {
                        issues.push((
                            first,
                            Issue::SeveralMains {
                                device: *device,
                                symbols: mains,
                            },
                        ));
                    }
                    for &(kind, drawn, available) in &group.over {
                        issues.push((
                            first,
                            Issue::TooManyContacts {
                                device: *device,
                                kind,
                                drawn,
                                available,
                            },
                        ));
                    }
                }
                Owner::Interruption(name) => {
                    if let [single] = group.symbols.as_slice() {
                        issues.push((
                            first,
                            Issue::LoneInterruption {
                                symbol: *single,
                                name: name.clone(),
                            },
                        ));
                    }
                }
            }
        }
        issues.sort_by_key(|(order, _)| *order);
        issues.into_iter().map(|(_, issue)| issue).collect()
    }
}

/// Keeps an [`XrefIndex`] current: [`LiveXref::get`] rebuilds it when the
/// project's revision changed (any edit, undo or redo).
#[derive(Debug, Clone, Default)]
pub struct LiveXref {
    index: Option<XrefIndex>,
}

impl LiveXref {
    pub fn get(&mut self, project: &Project, functions: &dyn Functions) -> &XrefIndex {
        let stale = self
            .index
            .as_ref()
            .is_none_or(|i| i.revision != project.revision());
        if stale {
            self.index = Some(XrefIndex::build(project, functions));
        }
        self.index.get_or_insert_with(XrefIndex::default)
    }

    /// Forces a rebuild on the next [`LiveXref::get`], for when the symbol
    /// library changed or another project was opened.
    pub fn invalidate(&mut self) {
        self.index = None;
    }

    /// Whether an index is kept (it is dropped by [`LiveXref::invalidate`]).
    pub fn is_built(&self) -> bool {
        self.index.is_some()
    }
}

/// Characters an interruption point's partner list may take on one line.
const LIST_WIDTH: usize = 20;

/// `targets` joined by spaces into lines of at most `width` characters; a longer target keeps a
/// line of its own.
fn wrapped(targets: Vec<String>, width: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for target in targets {
        match lines.last_mut() {
            Some(line) if line.chars().count() + 1 + target.chars().count() <= width => {
                line.push(' ');
                line.push_str(&target);
            }
            _ => lines.push(target),
        }
    }
    lines
}

#[cfg(test)]
mod wrap_tests {
    #[test]
    fn a_partner_list_breaks_between_targets_and_never_inside_one() {
        let targets = ["2.3", "4.2", "=CRN+HU1+CTL/5.2", "=CRN+HU1+CTL/5.3"];
        let lines = super::wrapped(targets.map(str::to_owned).to_vec(), super::LIST_WIDTH);
        assert_eq!(lines, ["2.3 4.2", "=CRN+HU1+CTL/5.2", "=CRN+HU1+CTL/5.3"]);
        assert!(super::wrapped(Vec::new(), super::LIST_WIDTH).is_empty());
    }

    #[test]
    fn a_line_may_be_exactly_as_wide_as_the_limit_and_no_wider() {
        let targets = vec!["3.12".to_owned(), "5.24".to_owned()];
        assert_eq!(super::wrapped(targets.clone(), 9), ["3.12 5.24"]);
        assert_eq!(super::wrapped(targets, 8), ["3.12", "5.24"]);
    }
}
