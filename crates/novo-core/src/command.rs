//! Serializable commands: the one door for UI actions, macros, Python scripts
//! and AI edits.
//!
//! A [`Command`] is plain data (it round-trips through JSON), so anything that
//! can produce JSON can drive the model. Each command maps onto [`Tx`] methods;
//! [`Document::execute`](crate::Document::execute) runs one as an undo step and
//! [`Tx::execute`] runs several inside one.

use serde::{Deserialize, Serialize};

use crate::entity::{
    BlockDefinition, BlockOverride, BlockParameter, CableCore, DeviceKind, Endpoint, MountingPlate,
    PageFormat, PageKind, PeOverride, Pin, PotentialKind, PotentialSet, PotentialSpec, ProjectInfo,
    RailKind, SymbolKey, SymbolRole, TextContent, TextPlacement, Value,
};
use crate::error::{ModelError, Result};
use crate::geom::{Placement, Point};
use crate::heat::HeatSetup;
use crate::id::{
    AnyId, BlockDefinitionId, BlockInstanceId, CabinetPlacementId, CableId, DeviceId, PageId,
    PartId, PotentialId, PotentialSystemId, RailId, StructureId, SymbolId, TerminalId, TextId,
    WireId,
};
use crate::record::Record;
use crate::tag::DeviceTag;
use crate::tx::Tx;

/// One edit, as data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum Command {
    SetProjectInfo {
        info: ProjectInfo,
    },
    /// The user deletes a page; see [`Tx::delete_page`].
    DeletePage {
        page: PageId,
    },
    /// Renames a page (its name is what references print).
    RenamePage {
        page: PageId,
        name: String,
    },
    /// Renames a group (`=20D41`) or panel (`+BAY1G1`) everywhere its name
    /// is copied; see [`Tx::rename_level`].
    RenameLevel {
        aspect: crate::tag::Aspect,
        from: Vec<String>,
        to: Vec<String>,
    },
    /// Puts the pages of one group and panel in the given reading order;
    /// see [`Tx::reorder_pages`]. Names are not touched.
    ReorderPages {
        pages: Vec<PageId>,
    },
    AddPage {
        name: String,
        #[serde(default)]
        title: String,
        #[serde(default)]
        kind: PageKind,
        #[serde(default)]
        format: PageFormat,
        /// Page group (`=20D41`) and panel (`+BAY1G1`); see [`Page::structure`].
        #[serde(default)]
        structure: DeviceTag,
    },
    /// Moves a page into another page group and/or panel.
    SetPageStructure {
        page: PageId,
        structure: DeviceTag,
    },
    AddDevice {
        tag: DeviceTag,
        #[serde(default)]
        description: String,
        #[serde(default)]
        kind: DeviceKind,
    },
    SetTag {
        device: DeviceId,
        tag: DeviceTag,
    },
    PlaceSymbol {
        page: PageId,
        symbol: SymbolKey,
        placement: Placement,
        #[serde(default)]
        role: SymbolRole,
        #[serde(default)]
        pins: Vec<Pin>,
        #[serde(default)]
        bridges: Vec<Vec<u16>>,
        #[serde(default)]
        pass_through: Vec<Vec<u16>>,
    },
    MoveSymbol {
        symbol: SymbolId,
        placement: Placement,
    },
    /// Links a symbol to a device or terminals, or unlinks it; see
    /// [`Tx::set_role`].
    SetRole {
        symbol: SymbolId,
        role: SymbolRole,
    },
    /// Moves symbols, junctions and free texts to a page with their wires
    /// and labels; see [`Tx::move_to_page`].
    MoveToPage {
        items: Vec<AnyId>,
        page: PageId,
        #[serde(default)]
        offset: Point,
    },
    /// Issues a revision and freezes the drawn pages; see
    /// [`Tx::issue_revision`].
    IssueRevision {
        index: String,
        date: String,
        #[serde(default)]
        author: String,
        #[serde(default)]
        description: String,
        /// A longer note on why; kept as the revision's `note` property
        /// when it is not blank (see [`crate::Revision::note`]).
        #[serde(default)]
        note: String,
    },
    /// Freezes a page as issued; see [`Tx::freeze_page`].
    FreezePage {
        page: PageId,
        revision: String,
    },
    /// Releases a frozen page: references to it follow the drawing again.
    UnfreezePage {
        page: PageId,
    },
    /// Locks a page as released with a revision index; see [`Tx::lock_page`].
    LockPage {
        page: PageId,
        revision: String,
    },
    /// Releases the lock on a page.
    UnlockPage {
        page: PageId,
    },
    AddJunction {
        page: PageId,
        position: Point,
    },
    /// Adds a text or label; see [`Tx::add_text`].
    AddText {
        page: PageId,
        content: TextContent,
        #[serde(default)]
        placement: TextPlacement,
        #[serde(default)]
        attached_to: Option<AnyId>,
    },
    /// Moves, rotates or re-anchors a text on its own.
    MoveText {
        text: TextId,
        placement: TextPlacement,
    },
    /// Changes what a text shows and/or its height; see [`Tx::set_text`].
    SetText {
        text: TextId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        content: Option<TextContent>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        height_mm: Option<f64>,
    },
    Connect {
        from: Endpoint,
        to: Endpoint,
        #[serde(default)]
        route: Vec<Point>,
        /// The page, only needed when both ends are open
        /// ([`Endpoint::Free`]); otherwise it is that of the pin or
        /// junction.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        page: Option<PageId>,
    },
    SplitWire {
        wire: WireId,
        at: Point,
    },
    SetWireNumber {
        wire: WireId,
        number: Option<String>,
    },
    /// Sets or clears the potential one wire defines.
    SetWirePotential {
        wire: WireId,
        potential: Option<PotentialId>,
    },
    /// Assigns potentials to wires in order, by name, creating missing
    /// ones; see [`Tx::assign_potentials`]. Use
    /// [`PotentialSet::specs`](crate::PotentialSet::specs) for L1/L2/L3/N/PE.
    AssignPotentials {
        wires: Vec<WireId>,
        potentials: Vec<PotentialSpec>,
    },
    /// Adds a supply system and its potentials; see
    /// [`Tx::add_potential_system`].
    AddPotentialSystem {
        name: String,
        set: PotentialSet,
        #[serde(default)]
        frequency_hz: Option<f64>,
        /// Prefix for an isolated system's own potentials; see
        /// [`Tx::add_potential_system`].
        #[serde(default)]
        prefix: String,
    },
    /// Feeds a system's potentials from a source symbol's pins, in order.
    FeedSystem {
        symbol: SymbolId,
        pins: Vec<u16>,
        system: PotentialSystemId,
    },
    /// Sets or clears the potential one pin defines.
    SetPinFeed {
        symbol: SymbolId,
        pin: u16,
        potential: Option<PotentialId>,
    },
    /// Sets or clears the potential a terminal feeds.
    SetTerminalFeed {
        terminal: TerminalId,
        potential: Option<PotentialId>,
    },
    /// Sets whether the terminals are PE terminals by rule or by hand
    /// ("Toggle PE terminal"); see [`PeOverride`].
    SetTerminalPe {
        terminals: Vec<TerminalId>,
        mode: PeOverride,
    },
    AddPotential {
        name: String,
        #[serde(default)]
        kind: PotentialKind,
        #[serde(default)]
        voltage: Option<f64>,
    },
    /// Captures a block definition from the drawing; see [`Tx::define_block`].
    DefineBlock {
        name: String,
        items: Vec<AnyId>,
        #[serde(default)]
        origin: Point,
        #[serde(default)]
        parameters: Vec<BlockParameter>,
    },
    /// Copies a block definition from outside the project (a macro file)
    /// into it; see [`Tx::adopt_block_definition`].
    AdoptBlockDefinition {
        definition: BlockDefinition,
    },
    /// Places a block; see [`Tx::place_block`].
    PlaceBlock {
        definition: BlockDefinitionId,
        page: PageId,
        origin: Point,
        #[serde(default)]
        values: Vec<(String, Value)>,
    },
    /// Sets a placed block's parameter values; see [`Tx::set_block_values`].
    SetBlockValues {
        instance: BlockInstanceId,
        values: Vec<(String, Value)>,
    },
    /// Marks or clears a hand edit on a block member; see
    /// [`Tx::set_block_override`].
    SetBlockOverride {
        instance: BlockInstanceId,
        member: AnyId,
        which: BlockOverride,
        on: bool,
    },
    /// Stops a placed block from following its definition.
    DetachBlock {
        instance: BlockInstanceId,
        reason: String,
    },
    /// Describes a plant section or location; see [`Tx::add_structure`].
    AddStructure {
        tag: DeviceTag,
        #[serde(default)]
        description: String,
        #[serde(default)]
        enclosure: bool,
    },
    /// Sets the heat set-up of an enclosure: openings, door seal, fans
    /// inside and shell.
    SetHeatSetup {
        structure: StructureId,
        heat: HeatSetup,
    },
    /// Sets the mounting plate of an enclosure; `None` removes it.
    SetPlateSize {
        structure: StructureId,
        plate: Option<MountingPlate>,
    },
    /// Adds a rail or duct to the plate of an enclosure.
    AddRail {
        structure: StructureId,
        x: f64,
        y: f64,
        length: f64,
        #[serde(default)]
        kind: RailKind,
        /// Runs down from `(x, y)` instead of to the right.
        #[serde(default)]
        vertical: bool,
        /// Cross-section of a duct in mm; 0 while unknown.
        #[serde(default)]
        width: f64,
        #[serde(default)]
        height: f64,
    },
    /// Moves a rail or duct; the devices on it move with it.
    MoveRail {
        rail: RailId,
        x: f64,
        y: f64,
    },
    /// Sets the length and cross-section of a rail or duct.
    SetRailSize {
        rail: RailId,
        length: f64,
        #[serde(default)]
        width: f64,
        #[serde(default)]
        height: f64,
    },
    /// Deletes a rail or duct; devices on it stay on the plate, off the rail.
    DeleteRail {
        rail: RailId,
    },
    /// Places a device on the plate, or moves it if it is already placed.
    /// Several together go in a [`Command::Batch`].
    PlaceDevice {
        device: DeviceId,
        structure: StructureId,
        x: f64,
        y: f64,
        #[serde(default)]
        rotated: bool,
        /// The rail and the offset along it.
        #[serde(default)]
        rail: Option<(RailId, f64)>,
    },
    RotatePlacement {
        placement: CabinetPlacementId,
        rotated: bool,
    },
    RemovePlacement {
        placement: CabinetPlacementId,
    },
    /// Switches the drawing standard and re-keys the listed symbols to its
    /// pack, in one undo step; see [`Tx::switch_standard`].
    SwitchStandard {
        standard: String,
        symbols: Vec<(SymbolId, SymbolKey)>,
    },
    /// Records a declined proposal; see [`Tx::dismiss`]. Remove the
    /// dismissal to bring the proposal back.
    Dismiss {
        proposal: String,
        subjects: Vec<AnyId>,
    },
    AddTerminal {
        strip: DeviceId,
        name: String,
    },
    AddCable {
        tag: DeviceTag,
        #[serde(default)]
        cores: Vec<CableCore>,
    },
    AssignCore {
        cable: CableId,
        core: usize,
        wire: Option<WireId>,
    },
    AddPart {
        manufacturer: String,
        order_number: String,
        #[serde(default)]
        type_number: String,
        #[serde(default)]
        description: String,
    },
    AssignPart {
        device: DeviceId,
        part: PartId,
    },
    SetProperty {
        target: AnyId,
        key: String,
        /// `None` removes the property.
        value: Option<Value>,
    },
    /// Replaces a whole object with a new version (same id). The general
    /// edit for anything the specific commands do not cover.
    Replace {
        record: Record,
    },
    /// Inserts an object with a given, unused id (paste, import).
    Insert {
        record: Record,
    },
    /// Deletes an object and what depends on it; see [`Tx::remove`].
    Remove {
        id: AnyId,
    },
    /// Several commands as one undo step.
    Batch {
        label: String,
        commands: Vec<Command>,
    },
}

impl Command {
    /// A short human label for the undo menu.
    pub fn label(&self) -> String {
        match self {
            Command::SetProjectInfo { .. } => "Edit project info".into(),
            Command::DeletePage { .. } => "Delete page".into(),
            Command::RenamePage { .. } => "Rename page".into(),
            Command::RenameLevel { aspect, .. } => match aspect {
                crate::tag::Aspect::Function => "Rename group".into(),
                _ => "Rename panel".into(),
            },
            Command::ReorderPages { .. } => "Reorder pages".into(),
            Command::AddPage { .. } => "Add page".into(),
            Command::SetPageStructure { .. } => "Move page to group or panel".into(),
            Command::AddDevice { .. } => "Add device".into(),
            Command::SetTag { .. } => "Rename device".into(),
            Command::PlaceSymbol { .. } => "Place symbol".into(),
            Command::MoveSymbol { .. } => "Move symbol".into(),
            Command::SetRole { .. } => "Cross reference".into(),
            Command::AddJunction { .. } => "Add junction".into(),
            Command::AddText { .. } => "Add text".into(),
            Command::MoveText { .. } => "Move text".into(),
            Command::SetText { .. } => "Edit text".into(),
            Command::Connect { .. } => "Draw wire".into(),
            Command::SplitWire { .. } => "Branch wire".into(),
            Command::SetWireNumber { .. } => "Number wire".into(),
            Command::AddPotential { .. } => "Add potential".into(),
            Command::SetWirePotential { .. } | Command::AssignPotentials { .. } => {
                "Assign potential".into()
            }
            Command::AddPotentialSystem { .. } => "Add supply system".into(),
            Command::FeedSystem { .. }
            | Command::SetPinFeed { .. }
            | Command::SetTerminalFeed { .. } => "Feed potential".into(),
            Command::SetTerminalPe { .. } => "Toggle PE terminal".into(),
            Command::AddTerminal { .. } => "Add terminal".into(),
            Command::AddCable { .. } => "Add cable".into(),
            Command::AssignCore { .. } => "Assign cable core".into(),
            Command::AddPart { .. } => "Add part".into(),
            Command::MoveToPage { .. } => "Move to page".into(),
            Command::AddStructure { .. } => "Add structure".into(),
            Command::SetHeatSetup { .. } => "Change heat setup".into(),
            Command::DefineBlock { .. } => "Define block".into(),
            Command::AdoptBlockDefinition { definition } => {
                format!("Add block {}", definition.name)
            }
            Command::PlaceBlock { .. } => "Place block".into(),
            Command::SetBlockValues { .. } => "Set block parameters".into(),
            Command::SetBlockOverride { .. } => "Mark block edit".into(),
            Command::DetachBlock { .. } => "Detach block".into(),
            Command::IssueRevision { index, .. } => format!("Issue revision {index}"),
            Command::FreezePage { .. } => "Freeze page".into(),
            Command::UnfreezePage { .. } => "Unfreeze page".into(),
            Command::LockPage { .. } => "Lock page".into(),
            Command::UnlockPage { .. } => "Unlock page".into(),
            Command::SetPlateSize { .. } => "Set plate size".into(),
            Command::AddRail { .. } => "Add rail".into(),
            Command::MoveRail { .. } => "Move rail".into(),
            Command::SetRailSize { .. } => "Resize rail".into(),
            Command::DeleteRail { .. } => "Delete rail".into(),
            Command::PlaceDevice { .. } => "Place device".into(),
            Command::RotatePlacement { .. } => "Rotate device".into(),
            Command::RemovePlacement { .. } => "Remove from plate".into(),
            Command::SwitchStandard { .. } => "Switch drawing standard".into(),
            Command::Dismiss { .. } => "Dismiss proposal".into(),
            Command::AssignPart { .. } => "Assign part".into(),
            Command::SetProperty { .. } => "Set property".into(),
            Command::Replace { .. } => "Edit".into(),
            Command::Insert { .. } => "Insert".into(),
            Command::Remove { .. } => "Delete".into(),
            Command::Batch { label, .. } => label.clone(),
        }
    }
}

/// Where a command went: it ran in this group, or belongs to another.
/// Only passed on the stack between the groups, never stored.
#[allow(clippy::large_enum_variant)]
enum Routed {
    Done(Vec<AnyId>),
    Elsewhere(Command),
}

impl Tx<'_> {
    /// Runs a command inside this edit. Returns the ids of objects it created,
    /// in creation order.
    pub fn execute(&mut self, command: Command) -> Result<Vec<AnyId>> {
        let command = match self.exec_pages(command)? {
            Routed::Done(created) => return Ok(created),
            Routed::Elsewhere(command) => command,
        };
        let command = match self.exec_drawing(command)? {
            Routed::Done(created) => return Ok(created),
            Routed::Elsewhere(command) => command,
        };
        let command = match self.exec_potentials(command)? {
            Routed::Done(created) => return Ok(created),
            Routed::Elsewhere(command) => command,
        };
        let command = match self.exec_blocks(command)? {
            Routed::Done(created) => return Ok(created),
            Routed::Elsewhere(command) => command,
        };
        let command = match self.exec_cabinet(command)? {
            Routed::Done(created) => return Ok(created),
            Routed::Elsewhere(command) => command,
        };
        match self.exec_rest(command)? {
            Routed::Done(created) => Ok(created),
            Routed::Elsewhere(_) => unreachable!("every command belongs to a group"),
        }
    }

    /// Pages, levels, revisions and page states.
    fn exec_pages(&mut self, command: Command) -> Result<Routed> {
        let created: AnyId = match command {
            Command::SetProjectInfo { info } => {
                self.set_info(|i| *i = info)?;
                return Ok(Routed::Done(Vec::new()));
            }
            Command::RenamePage { page, name } => {
                let name = name.trim().to_owned();
                if name.is_empty() {
                    return Err(ModelError::InvalidValue {
                        id: page.into(),
                        field: "name",
                    });
                }
                self.update::<crate::Page>(page, |p| p.name = name)?;
                return Ok(Routed::Done(Vec::new()));
            }
            Command::RenameLevel { aspect, from, to } => {
                self.rename_level(aspect, &from, &to)?;
                return Ok(Routed::Done(Vec::new()));
            }
            Command::ReorderPages { pages } => {
                self.reorder_pages(&pages)?;
                return Ok(Routed::Done(Vec::new()));
            }
            Command::DeletePage { page } => {
                self.delete_page(page)?;
                return Ok(Routed::Done(Vec::new()));
            }
            Command::AddPage {
                name,
                title,
                kind,
                format,
                structure,
            } => {
                let page = self.add_page(name)?;
                self.update::<crate::Page>(page, |p| {
                    p.title = title;
                    p.kind = kind;
                    p.format = format;
                    p.structure = structure;
                })?;
                page.into()
            }
            Command::SetPageStructure { page, structure } => {
                self.update::<crate::Page>(page, |p| p.structure = structure)?;
                return Ok(Routed::Done(Vec::new()));
            }
            Command::IssueRevision {
                index,
                date,
                author,
                description,
                note,
            } => {
                let revision = self.issue_revision(index, date, author, description)?;
                if !note.trim().is_empty() {
                    self.set_property(revision, "note", Some(Value::Text(note)))?;
                }
                revision.into()
            }
            Command::FreezePage { page, revision } => {
                self.freeze_page(page, revision)?;
                return Ok(Routed::Done(Vec::new()));
            }
            Command::UnfreezePage { page } => {
                self.unfreeze_page(page)?;
                return Ok(Routed::Done(Vec::new()));
            }
            Command::LockPage { page, revision } => {
                self.lock_page(page, revision)?;
                return Ok(Routed::Done(Vec::new()));
            }
            Command::UnlockPage { page } => {
                self.unlock_page(page)?;
                return Ok(Routed::Done(Vec::new()));
            }
            other => return Ok(Routed::Elsewhere(other)),
        };
        Ok(Routed::Done(vec![created]))
    }

    /// Devices, symbols, text and wires on the pages.
    fn exec_drawing(&mut self, command: Command) -> Result<Routed> {
        let created: AnyId = match command {
            Command::AddDevice {
                tag,
                description,
                kind,
            } => self.add_device_of_kind(tag, description, kind)?.into(),
            Command::SetTag { device, tag } => {
                self.set_tag(device, tag)?;
                return Ok(Routed::Done(Vec::new()));
            }
            Command::PlaceSymbol {
                page,
                symbol,
                placement,
                role,
                pins,
                bridges,
                pass_through,
            } => {
                // Inserted in one step: a multi-level terminal is only valid
                // together with its bridges.
                self.insert(|id| crate::SymbolInstance {
                    id,
                    page,
                    symbol,
                    placement,
                    role,
                    pins,
                    bridges,
                    pass_through,
                    feeds: Vec::new(),
                    properties: Default::default(),
                })?
                .into()
            }
            Command::MoveSymbol { symbol, placement } => {
                self.move_symbol(symbol, placement)?;
                return Ok(Routed::Done(Vec::new()));
            }
            Command::SetRole { symbol, role } => {
                self.set_role(symbol, role)?;
                return Ok(Routed::Done(Vec::new()));
            }
            Command::AddJunction { page, position } => self.add_junction(page, position)?.into(),
            Command::AddText {
                page,
                content,
                placement,
                attached_to,
            } => self.add_text(page, content, placement, attached_to)?.into(),
            Command::MoveText { text, placement } => {
                self.move_text(text, placement)?;
                return Ok(Routed::Done(Vec::new()));
            }
            Command::SetText {
                text,
                content,
                height_mm,
            } => {
                self.set_text(text, content, height_mm)?;
                return Ok(Routed::Done(Vec::new()));
            }
            Command::Connect {
                from,
                to,
                route,
                page,
            } => {
                let wire = match page {
                    Some(page) => self.connect_on(page, from, to)?,
                    None => self.connect(from, to)?,
                };
                if !route.is_empty() {
                    self.update::<crate::Wire>(wire, |w| w.route = route)?;
                }
                wire.into()
            }
            Command::SplitWire { wire, at } => {
                let (junction, second) = self.split_wire(wire, at)?;
                return Ok(Routed::Done(vec![junction.into(), second.into()]));
            }
            Command::SetWireNumber { wire, number } => {
                self.update::<crate::Wire>(wire, |w| w.number = number)?;
                return Ok(Routed::Done(Vec::new()));
            }
            Command::MoveToPage {
                items,
                page,
                offset,
            } => {
                self.move_to_page(&items, page, offset)?;
                return Ok(Routed::Done(Vec::new()));
            }
            other => return Ok(Routed::Elsewhere(other)),
        };
        Ok(Routed::Done(vec![created]))
    }

    /// Potentials, terminals and cables.
    fn exec_potentials(&mut self, command: Command) -> Result<Routed> {
        let created: AnyId = match command {
            Command::SetWirePotential { wire, potential } => {
                self.set_wire_potential(wire, potential)?;
                return Ok(Routed::Done(Vec::new()));
            }
            Command::AssignPotentials { wires, potentials } => {
                let created = self.assign_potentials(&wires, potentials)?;
                return Ok(Routed::Done(created.into_iter().map(AnyId::from).collect()));
            }
            Command::AddPotentialSystem {
                name,
                set,
                frequency_hz,
                prefix,
            } => {
                let (system, created) =
                    self.add_potential_system(name, set, frequency_hz, &prefix)?;
                return Ok(Routed::Done(
                    std::iter::once(system.into())
                        .chain(created.into_iter().map(AnyId::from))
                        .collect(),
                ));
            }
            Command::FeedSystem {
                symbol,
                pins,
                system,
            } => {
                self.feed_system(symbol, &pins, system)?;
                return Ok(Routed::Done(Vec::new()));
            }
            Command::SetPinFeed {
                symbol,
                pin,
                potential,
            } => {
                self.set_pin_feed(symbol, pin, potential)?;
                return Ok(Routed::Done(Vec::new()));
            }
            Command::SetTerminalFeed {
                terminal,
                potential,
            } => {
                self.set_terminal_feed(terminal, potential)?;
                return Ok(Routed::Done(Vec::new()));
            }
            Command::AddPotential {
                name,
                kind,
                voltage,
            } => {
                let id = self.add_potential(name, kind)?;
                if voltage.is_some() {
                    self.update::<crate::Potential>(id, |p| p.voltage = voltage)?;
                }
                id.into()
            }
            Command::SetTerminalPe { terminals, mode } => {
                self.set_terminal_pe(&terminals, mode)?;
                return Ok(Routed::Done(Vec::new()));
            }
            Command::AddTerminal { strip, name } => self.add_terminal(strip, name)?.into(),
            Command::AddCable { tag, cores } => self.add_cable(tag, cores)?.into(),
            Command::AssignCore { cable, core, wire } => {
                self.assign_core(cable, core, wire)?;
                return Ok(Routed::Done(Vec::new()));
            }
            other => return Ok(Routed::Elsewhere(other)),
        };
        Ok(Routed::Done(vec![created]))
    }

    /// Block definitions and their instances.
    fn exec_blocks(&mut self, command: Command) -> Result<Routed> {
        let created: AnyId = match command {
            Command::DefineBlock {
                name,
                items,
                origin,
                parameters,
            } => self.define_block(name, &items, origin, parameters)?.into(),
            Command::AdoptBlockDefinition { definition } => {
                self.adopt_block_definition(definition)?.into()
            }
            Command::PlaceBlock {
                definition,
                page,
                origin,
                values,
            } => self.place_block(definition, page, origin, values)?.into(),
            Command::SetBlockValues { instance, values } => {
                self.set_block_values(instance, values)?;
                return Ok(Routed::Done(Vec::new()));
            }
            Command::SetBlockOverride {
                instance,
                member,
                which,
                on,
            } => {
                self.set_block_override(instance, member, which, on)?;
                return Ok(Routed::Done(Vec::new()));
            }
            Command::DetachBlock { instance, reason } => {
                self.detach_block(instance, reason)?;
                return Ok(Routed::Done(Vec::new()));
            }
            other => return Ok(Routed::Elsewhere(other)),
        };
        Ok(Routed::Done(vec![created]))
    }

    /// Structures, rails and the devices placed on them.
    fn exec_cabinet(&mut self, command: Command) -> Result<Routed> {
        let created: AnyId = match command {
            Command::AddStructure {
                tag,
                description,
                enclosure,
            } => self.add_structure(tag, description, enclosure)?.into(),
            Command::SetHeatSetup { structure, heat } => {
                self.set_heat_setup(structure, heat)?;
                return Ok(Routed::Done(Vec::new()));
            }
            Command::SetPlateSize { structure, plate } => {
                self.set_plate(structure, plate)?;
                return Ok(Routed::Done(Vec::new()));
            }
            Command::AddRail {
                structure,
                x,
                y,
                length,
                kind,
                vertical,
                width,
                height,
            } => {
                let rail = self.add_rail(structure, x, y, length, kind)?;
                if vertical || width != 0.0 || height != 0.0 {
                    self.update::<crate::Rail>(rail, |r| {
                        r.vertical = vertical;
                        r.width = width;
                        r.height = height;
                    })?;
                }
                rail.into()
            }
            Command::MoveRail { rail, x, y } => {
                self.move_rail(rail, x, y)?;
                return Ok(Routed::Done(Vec::new()));
            }
            Command::SetRailSize {
                rail,
                length,
                width,
                height,
            } => {
                self.set_rail_size(rail, length, width, height)?;
                return Ok(Routed::Done(Vec::new()));
            }
            Command::DeleteRail { rail } => {
                self.remove(rail)?;
                return Ok(Routed::Done(Vec::new()));
            }
            Command::PlaceDevice {
                device,
                structure,
                x,
                y,
                rotated,
                rail,
            } => {
                let (placement, new) =
                    self.place_device(device, structure, Point::new(x, y), rotated, rail)?;
                if !new {
                    return Ok(Routed::Done(Vec::new()));
                }
                placement.into()
            }
            Command::RotatePlacement { placement, rotated } => {
                self.update::<crate::CabinetPlacement>(placement, |p| p.rotated = rotated)?;
                return Ok(Routed::Done(Vec::new()));
            }
            Command::RemovePlacement { placement } => {
                self.remove(placement)?;
                return Ok(Routed::Done(Vec::new()));
            }
            other => return Ok(Routed::Elsewhere(other)),
        };
        Ok(Routed::Done(vec![created]))
    }

    /// The commands of the other groups: standards, proposals, parts,
    /// properties, raw records and batches.
    fn exec_rest(&mut self, command: Command) -> Result<Routed> {
        let created: AnyId = match command {
            Command::SwitchStandard { standard, symbols } => {
                self.switch_standard(&standard, &symbols)?;
                return Ok(Routed::Done(Vec::new()));
            }
            Command::Dismiss { proposal, subjects } => self.dismiss(proposal, subjects)?.into(),
            Command::AddPart {
                manufacturer,
                order_number,
                type_number,
                description,
            } => {
                let id = self.add_part(manufacturer, order_number)?;
                self.update::<crate::Part>(id, |p| {
                    p.type_number = type_number;
                    p.description = description;
                })?;
                id.into()
            }
            Command::AssignPart { device, part } => {
                self.assign_part(device, part)?;
                return Ok(Routed::Done(Vec::new()));
            }
            Command::SetProperty { target, key, value } => {
                self.set_property(target, key, value)?;
                return Ok(Routed::Done(Vec::new()));
            }
            Command::Replace { record } => {
                self.replace(record)?;
                return Ok(Routed::Done(Vec::new()));
            }
            Command::Insert { record } => self.insert_record(record)?,
            Command::Remove { id } => {
                // An issued set went out with this index, and pages are
                // frozen with it; undoing the issue is the way back.
                if let AnyId::Revision(revision) = id {
                    return Err(ModelError::IssuedRevision(revision));
                }
                self.remove(id)?;
                return Ok(Routed::Done(Vec::new()));
            }
            Command::Batch { commands, .. } => {
                let mut created = Vec::new();
                for command in commands {
                    created.extend(self.execute(command)?);
                }
                return Ok(Routed::Done(created));
            }
            other => return Ok(Routed::Elsewhere(other)),
        };
        Ok(Routed::Done(vec![created]))
    }
}

/// Every command reaches exactly one of the groups `execute` offers it to, so
/// a new variant that no group handles fails here and not at run time.
#[cfg(test)]
mod routing {
    use serde_json::json;

    use super::*;
    use crate::Document;

    /// Offers a command to one group; `true` when the group took it.
    fn taken_by(group: &str, command: Command) -> bool {
        let mut doc = Document::default();
        let (taken, _) = doc
            .transact("route", |tx| {
                let routed = match group {
                    "pages" => tx.exec_pages(command),
                    "drawing" => tx.exec_drawing(command),
                    "potentials" => tx.exec_potentials(command),
                    "blocks" => tx.exec_blocks(command),
                    "cabinet" => tx.exec_cabinet(command),
                    "rest" => tx.exec_rest(command),
                    other => panic!("no group {other}"),
                };
                Ok(!matches!(routed, Ok(Routed::Elsewhere(_))))
            })
            .unwrap();
        taken
    }

    const GROUPS: [&str; 6] = [
        "pages",
        "drawing",
        "potentials",
        "blocks",
        "cabinet",
        "rest",
    ];

    /// One small command of every kind, as JSON. The ids point at nothing, so
    /// running one is refused; the test only asks who takes it.
    fn samples() -> Vec<serde_json::Value> {
        let at = json!({"x": 0.0, "y": 0.0});
        let placement = json!({"origin": at});
        let page = json!({"kind": "page", "id": 1});
        vec![
            json!({"command": "set_project_info", "info": {"name": "x"}}),
            json!({"command": "delete_page", "page": 1}),
            json!({"command": "rename_page", "page": 1, "name": "a"}),
            json!({"command": "rename_level", "aspect": "function", "from": ["A"], "to": ["B"]}),
            json!({"command": "reorder_pages", "pages": [1]}),
            json!({"command": "add_page", "name": "1"}),
            json!({"command": "set_page_structure", "page": 1, "structure": ""}),
            json!({"command": "add_device", "tag": "-K1"}),
            json!({"command": "set_tag", "device": 1, "tag": "-K1"}),
            json!({"command": "place_symbol", "page": 1, "symbol": "s", "placement": placement}),
            json!({"command": "move_symbol", "symbol": 1, "placement": placement}),
            json!({"command": "set_role", "symbol": 1, "role": {"type": "unassigned"}}),
            json!({"command": "move_to_page", "items": [], "page": 1}),
            json!({"command": "issue_revision", "index": "A", "date": "2026-12-03"}),
            json!({"command": "freeze_page", "page": 1, "revision": "A"}),
            json!({"command": "unfreeze_page", "page": 1}),
            json!({"command": "lock_page", "page": 1, "revision": "A"}),
            json!({"command": "unlock_page", "page": 1}),
            json!({"command": "add_junction", "page": 1, "position": at}),
            json!({"command": "add_text", "page": 1, "content": {"type": "literal", "text": "t"}}),
            json!({"command": "move_text", "text": 1, "placement": {"offset": at}}),
            json!({"command": "set_text", "text": 1}),
            json!({"command": "connect", "from": {"type": "junction", "junction": 1},
                   "to": {"type": "junction", "junction": 2}}),
            json!({"command": "split_wire", "wire": 1, "at": at}),
            json!({"command": "set_wire_number", "wire": 1, "number": null}),
            json!({"command": "set_wire_potential", "wire": 1, "potential": null}),
            json!({"command": "assign_potentials", "wires": [], "potentials": []}),
            json!({"command": "add_potential_system", "name": "L",
                   "set": {"type": "three_phase", "voltage": 400.0}}),
            json!({"command": "feed_system", "symbol": 1, "pins": [], "system": 1}),
            json!({"command": "set_pin_feed", "symbol": 1, "pin": 1, "potential": null}),
            json!({"command": "set_terminal_feed", "terminal": 1, "potential": null}),
            json!({"command": "set_terminal_pe", "terminals": [], "mode": "auto"}),
            json!({"command": "add_potential", "name": "24V"}),
            json!({"command": "define_block", "name": "b", "items": []}),
            json!({"command": "adopt_block_definition", "definition": {"id": 1, "name": "b", "members": []}}),
            json!({"command": "place_block", "definition": 1, "page": 1, "origin": at}),
            json!({"command": "set_block_values", "instance": 1, "values": []}),
            json!({"command": "set_block_override", "instance": 1, "member": page,
                   "which": "position", "on": true}),
            json!({"command": "detach_block", "instance": 1, "reason": "r"}),
            json!({"command": "add_structure", "tag": "+A"}),
            json!({"command": "set_plate_size", "structure": 1, "plate": null}),
            json!({"command": "set_heat_setup", "structure": 1, "heat": {}}),
            json!({"command": "add_rail", "structure": 1, "x": 0.0, "y": 0.0, "length": 100.0}),
            json!({"command": "move_rail", "rail": 1, "x": 0.0, "y": 0.0}),
            json!({"command": "set_rail_size", "rail": 1, "length": 100.0}),
            json!({"command": "delete_rail", "rail": 1}),
            json!({"command": "place_device", "device": 1, "structure": 1, "x": 0.0, "y": 0.0}),
            json!({"command": "rotate_placement", "placement": 1, "rotated": true}),
            json!({"command": "remove_placement", "placement": 1}),
            json!({"command": "switch_standard", "standard": "iec", "symbols": []}),
            json!({"command": "dismiss", "proposal": "p", "subjects": []}),
            json!({"command": "add_terminal", "strip": 1, "name": "1"}),
            json!({"command": "add_cable", "tag": "-W1"}),
            json!({"command": "assign_core", "cable": 1, "core": 0, "wire": null}),
            json!({"command": "add_part", "manufacturer": "m", "order_number": "o"}),
            json!({"command": "assign_part", "device": 1, "part": 1}),
            json!({"command": "set_property", "target": page, "key": "k", "value": null}),
            json!({"command": "replace", "record": {"record": "potential", "id": 9000,
                   "name": "24V", "kind": "dc_positive", "voltage": 24.0, "properties": {}}}),
            json!({"command": "insert", "record": {"record": "potential", "id": 9000,
                   "name": "24V", "kind": "dc_positive", "voltage": 24.0, "properties": {}}}),
            json!({"command": "remove", "id": page}),
            json!({"command": "batch", "label": "b", "commands": []}),
        ]
    }

    /// The command names the type itself lists, from the error serde gives for
    /// an unknown one.
    fn variants() -> Vec<String> {
        let error = serde_json::from_str::<Command>(r#"{"command": "?"}"#)
            .unwrap_err()
            .to_string();
        error
            .split('`')
            .enumerate()
            .filter(|(i, _)| i % 2 == 1 && *i >= 3)
            .map(|(_, name)| name.to_owned())
            .collect()
    }

    #[test]
    fn every_command_has_a_sample() {
        let mut named: Vec<String> = samples()
            .iter()
            .map(|s| s["command"].as_str().unwrap().to_owned())
            .collect();
        named.sort();
        let mut all = variants();
        all.sort();
        assert!(all.len() > 50, "the variant list was not read: {all:?}");
        assert_eq!(named, all);
    }

    #[test]
    fn every_command_reaches_exactly_one_group() {
        let mut bad = Vec::new();
        for sample in samples() {
            let name = sample["command"].as_str().unwrap().to_owned();
            let command: Command = match serde_json::from_value(sample) {
                Ok(command) => command,
                Err(e) => {
                    bad.push(format!("{name}: {e}"));
                    continue;
                }
            };
            let takers: Vec<&str> = GROUPS
                .iter()
                .copied()
                .filter(|group| taken_by(group, command.clone()))
                .collect();
            assert_eq!(takers.len(), 1, "{name} is taken by {takers:?}");
        }
        assert!(bad.is_empty(), "samples that do not parse: {bad:#?}");
    }
}
