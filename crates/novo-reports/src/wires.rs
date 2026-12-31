//! Wire list: every connection from device pin to device pin.

use std::collections::{BTreeMap, HashMap, HashSet};

use novo_core::{AnyId, Endpoint, PageId, PinRef, Project, SymbolRole, Wire, natural_cmp};

use crate::lengths::{self, Connection as Measured};
use crate::order::{join_distinct, location_text};
use crate::report::{Dependencies, Report};
use crate::table::{Cell, Column, ReportOutput, Section};

/// The wire list's section title with its count. A connection is one row,
/// whatever number of drawn wires and junctions it passes. The supply and PE
/// leads that have a feed at one end are not here; the workshop reports
/// ([`crate::WireCut`]) list them.
pub(crate) const WIRE_LIST_COUNT_TITLE: &str =
    "{n} connections between device pins (supply and PE leads: see Wire production)";

/// How [`DOOR_NOTE`] starts, in every report language: the data exports leave the sentence out.
pub(crate) const DOOR_NOTE_START: &str = ". \"door, no gap\":";

/// Added to the title when a wire's basis is `door, no gap`.
const DOOR_NOTE: &str = ". \"door, no gap\": add the plate-to-door distance and the hinge loop";

/// The wire list: one row per connection between two device or terminal
/// pins, the way a wireman reads it.
///
/// Drawn wires are joined into connections at everything that is not a
/// physical connection point: junctions, interruption points (by name,
/// across pages) and potential feeds. A connection reaching more than two
/// pins (a T-junction) is listed as a daisy chain in drawing order (page,
/// then top to bottom, then left to right), because a clamp takes the wires
/// one by one. Wires that reach fewer than two pins (a supply feed into a
/// fuse) are not wiring work and are left out.
///
/// Columns: wire number, from, to (`=A1+CAB-K1:13` designations), the
/// net's potential(s), colour, cross-section (the wire's own, else its
/// cable core's), cable and core, and the `page.column` of the from pin.
/// Connections sort by the reading order of their first pin: page, then
/// left to right, then top to bottom.
///
/// The last two columns are the route length in millimetres (the bench cut list adds the ferrule allowance to it) and how it was
/// found. A wire between two devices placed on one mounting plate is routed
/// through that plate's ducts by `novo-routing` (`routed`; `free air` when
/// no duct reaches both, which the cabinet checks flag); anything else is an
/// `estimate` from the schematic distance of the two pins. Lengths include a
/// service loop at each end and are rounded up to a whole millimetre; see
/// the `lengths` module for the estimate rules.
#[derive(Debug, Clone, Copy, Default)]
pub struct WireList;

/// Index of the Potential column in the wire list table.
const POTENTIAL_COLUMN: usize = 3;
/// Index of the From and To columns.
const FROM_COLUMN: usize = 1;
const TO_COLUMN: usize = 2;

/// The widest a printed From, To or Potential column grows for a long name, in column weights.
const PRINT_NAME_MAX: f64 = 50.0;

impl WireList {
    pub const ID: &'static str = "wires";
}

/// Where wires join without a physical clamp.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Joint<'a> {
    End(Endpoint),
    Interruption(&'a str),
    /// Every feed or named wire of one switched potential name.
    Feed(&'a str),
}

fn find(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

impl Report for WireList {
    fn id(&self) -> &str {
        Self::ID
    }

    fn title(&self) -> String {
        "Wire list".into()
    }

    fn dependencies(&self) -> Dependencies {
        // The netlist (potentials) also reads the project rules.
        Dependencies::wire_list_inputs()
    }

    fn generate(&self, project: &Project) -> ReportOutput {
        WireList::build(project, false)
    }
}

impl WireList {
    /// The wire list's table. With `with_feeds` it also holds the supply and
    /// PE leads that end on a potential feed, as the workshop reports (cut
    /// list, labels, wire production) list them; the wire list itself does
    /// not.
    pub(crate) fn build(project: &Project, with_feeds: bool) -> ReportOutput {
        let netlist = project.netlist();
        let connections = items(project, with_feeds);
        let mut section = Section::new(
            "wires",
            "",
            vec![
                // Print weights first; `on_screen` is the split that fits a
                // 1366 px window with Length basis in view.
                Column::new("number", "Wire no.", 15.0).on_screen(13.0),
                Column::new("from", "From", 28.0).on_screen(20.0),
                Column::new("to", "To", 28.0).on_screen(20.0),
                Column::new("potential", "Potential", 15.0).on_screen(15.0),
                Column::new("color", "Colour", 12.0)
                    .on_screen(8.0)
                    .optional(),
                Column::new("cross_section_mm2", "mm²", 10.0).right(),
                Column::new("cable", "Cable", 20.0).on_screen(11.0),
                Column::new("location", "Location", 15.0).on_screen(8.0),
                Column::new("length_mm", "Route length mm", 14.0)
                    .right()
                    .on_screen(11.0),
                Column::new("length_basis", "Length basis", 22.0).on_screen(11.0),
                Column::new("needs_mm2", "Needs mm²", 8.0)
                    .right()
                    .on_screen(13.0)
                    .optional(),
                Column::new("sizing", "Sizing", 11.0)
                    .on_screen(14.0)
                    .optional(),
                Column::new("torque", "Torque", 14.0)
                    .on_screen(8.0)
                    .optional(),
            ],
        );
        let sizes = novo_checks::wire_size::size_wires(
            project,
            &netlist,
            &novo_checks::calc::tables::TableSet::builtin(),
        );
        // The wire's own cross-section, else its cable core's.
        let cross_sections = |members: &[&Wire]| -> Vec<f64> {
            let mut sections: Vec<f64> = Vec::new();
            for wire in members {
                let core = project.core_of_wire(wire.id).and_then(|(cable, core)| {
                    let cable = project.cable(cable)?;
                    cable.cores.get(core)
                });
                if let Some(value) = wire
                    .cross_section_mm2
                    .or(core.and_then(|c| c.cross_section_mm2))
                    && !sections.iter().any(|s| s.to_bits() == value.to_bits())
                {
                    sections.push(value);
                }
            }
            sections.sort_by(f64::total_cmp);
            sections
        };
        let measured: Vec<Measured> = connections
            .iter()
            .map(|c| Measured {
                from: c.from,
                to: c.to,
                cross_section_mm2: cross_sections(&c.sized_by().collect::<Vec<_>>())
                    .last()
                    .copied(),
                cable_mm: lengths::cable_mm(project, &c.wires),
            })
            .collect();
        let lengths = lengths::cut_lengths(project, &measured);
        let estimate_note = lengths.iter().any(|l| l.basis.is_spec_estimate());
        let door_note = lengths.iter().any(|l| l.basis == lengths::Basis::Door);
        for (connection, length) in connections.into_iter().zip(lengths) {
            let sized: Vec<&Wire> = connection.sized_by().collect();
            let members: Vec<&Wire> = connection.wires.clone();
            let mut numbers: Vec<&str> =
                members.iter().filter_map(|w| w.number.as_deref()).collect();
            numbers.sort_by(|a, b| natural_cmp(a, b));
            let mut cores = Vec::new();
            for wire in &members {
                let core = project.core_of_wire(wire.id).and_then(|(cable, core)| {
                    let cable = project.cable(cable)?;
                    Some((cable, cable.cores.get(core)?))
                });
                if let Some((cable, core)) = core {
                    cores.push(format!("{} {}", cable.tag, core.name));
                }
            }
            let mut sections = cross_sections(&sized);
            if !connection.carries.is_empty() {
                // One wire: the largest of what it carries.
                sections = sections.last().copied().into_iter().collect();
            }
            let cross_section = match sections.as_slice() {
                [] => Cell::Empty,
                [single] => Cell::Number(*single),
                many => Cell::text(join_distinct(many.iter().map(f64::to_string))),
            };
            let potential = netlist
                .net_of(connection.from)
                .map(|net| {
                    join_distinct(
                        netlist
                            .net(net)
                            .potentials
                            .iter()
                            .filter_map(|&p| project.potential(p))
                            .map(|p| p.name.as_str()),
                    )
                })
                .unwrap_or_default();
            let location = project.symbol(connection.from.symbol).and_then(|symbol| {
                let mut location = project.location_of(symbol.id)?;
                let page = project.page(symbol.page)?;
                let x = project.endpoint_position(connection.from.into())?.x;
                location.column = page.format.column_at(x);
                Some(location_text(&location))
            });
            let (needs, sizing) = if connection.supply.is_empty() {
                sizing_cells(&sized, &sizes)
            } else {
                match sizing_cells(&connection.supply, &sizes) {
                    (Cell::Empty, Cell::Empty) => (Cell::Empty, Cell::text(NOT_JUDGED)),
                    judged => judged,
                }
            };
            let (needs, sizing) = match connection.drawn_thinner() {
                Some(mm2) => {
                    let note = format!("drawn {mm2}, carries the whole supply");
                    // A thin link is never "ok"; any other verdict stays in front of the note.
                    let sizing = match sizing.to_string() {
                        v if v.is_empty() || v.starts_with("ok") || v == NOT_JUDGED => note,
                        v => format!("{v}; {note}"),
                    };
                    // It needs no less than the wire that supplies it.
                    let judged = needs.to_string();
                    let judged = judged.split_whitespace().next();
                    let needs = match connection.supplied() {
                        Some(supply)
                            if judged
                                .and_then(|v| v.parse::<f64>().ok())
                                .is_none_or(|v| v < supply) =>
                        {
                            Cell::Number(supply)
                        }
                        _ => needs,
                    };
                    (needs, Cell::text(sizing))
                }
                None => (needs, sizing),
            };
            let designation = |pin| crate::wirecut::end_designation(project, pin);
            section.push(
                vec![
                    Cell::number_or_text(join_distinct(numbers)),
                    Cell::text(designation(connection.from)),
                    Cell::text(designation(connection.to)),
                    Cell::text(potential),
                    Cell::text(join_distinct(
                        members.iter().filter_map(|w| w.color.as_deref()),
                    )),
                    cross_section,
                    Cell::text(join_distinct(cores)),
                    location.into(),
                    Cell::Number(length.mm),
                    Cell::text(match length.basis {
                        // An unrouted length is a guess: the tilde says so, as in the bench list.
                        lengths::Basis::Estimate => "~ estimate",
                        lengths::Basis::FreeAir => "~ free air",
                        other => other.text(),
                    }),
                    needs,
                    sizing,
                    Cell::text(torque_notes(project, connection.from, connection.to)),
                ],
                members.iter().map(|w| AnyId::from(w.id)).collect(),
            );
        }
        // A full device tag makes long names (`=MCC+CTL-T1:L+` for a source pin and the net it
        // names): give those columns room for their longest text instead of cutting it with dots.
        // On screen only the Potential column follows; on paper a name wider than its column grows
        // it, up to `PRINT_NAME_MAX`, and the page sets what still does not fit smaller. Short
        // names leave the page layout as it was.
        for index in [FROM_COLUMN, TO_COLUMN, POTENTIAL_COLUMN] {
            let longest = section
                .rows
                .iter()
                .filter_map(|r| r.cells.get(index))
                .map(|c| c.to_string().chars().count())
                .max()
                .unwrap_or(0) as f64;
            if let Some(column) = section.columns.get_mut(index) {
                if index == POTENTIAL_COLUMN {
                    column.screen_width = column.screen_width.map(|w| w.max(longest * 1.45));
                }
                column.width = column.width.max((longest * 1.3).min(PRINT_NAME_MAX));
            }
        }
        // Says what the rows are, so the count can be compared with the
        // other workshop reports (see [`WIRE_LIST_COUNT_TITLE`]).
        if !with_feeds {
            section.title = WIRE_LIST_COUNT_TITLE.replace("{n}", &section.rows.len().to_string());
        }
        // A wire to the door measured only on the plate is short: say what to add (PW-B-224).
        if door_note {
            section.title = format!("{}{DOOR_NOTE}", section.title);
        }
        if estimate_note {
            section.title = format!("{}. {}", section.title, novo_layout::spec::ESTIMATE_NOTICE);
        }
        ReportOutput {
            report: Self::ID.into(),
            title: Report::title(&WireList),
            revision: project.revision(),
            sections: vec![section],
        }
    }
}

fn largest(wires: &[&Wire]) -> Option<f64> {
    wires
        .iter()
        .filter_map(|w| w.cross_section_mm2)
        .max_by(f64::total_cmp)
}

/// The verdict of a shared link whose supply has no size figure.
const NOT_JUDGED: &str = "not judged: carries the whole supply";

/// The "Needs mm²" and "Sizing" cells of a connection: the largest section
/// any of its wires needs for the load and protection behind it, and the
/// worst verdict. Empty for a wire on no power run (control wiring).
fn sizing_cells(members: &[&Wire], sizes: &novo_checks::wire_size::WireSizes) -> (Cell, Cell) {
    use novo_checks::wire_size::Verdict;
    let found: Vec<&novo_checks::wire_size::WireSize> =
        members.iter().filter_map(|w| sizes.get(w.id)).collect();
    if found.is_empty() {
        // A protective or neutral wire of a run: against its phases.
        let c: Vec<&novo_checks::wire_conductors::ConductorSize> = members
            .iter()
            .filter_map(|w| sizes.conductors.get(&w.id))
            .collect();
        let Some(worst) = c
            .iter()
            .find(|c| c.verdict == Verdict::Undersized)
            .or(c.first())
        else {
            return (Cell::Empty, Cell::Empty);
        };
        let text = match worst.verdict {
            Verdict::Undersized => format!(
                "undersized {} (needs {} mm²)",
                worst.role.short(),
                novo_checks::single_line::fmt(worst.required_mm2)
            ),
            Verdict::NoSection => "no section".to_owned(),
            Verdict::NotRated => "below the rating table".to_owned(),
            Verdict::Adequate => format!("ok, {}", worst.role.short()),
        };
        return (Cell::text(worst.needs_text()), Cell::text(text));
    }
    let Some(heaviest) = found.iter().max_by(|a, b| {
        a.required_mm2
            .unwrap_or(f64::MAX)
            .total_cmp(&b.required_mm2.unwrap_or(f64::MAX))
    }) else {
        return (Cell::Empty, Cell::Empty);
    };
    let worst = found
        .iter()
        .find(|s| s.verdict == Verdict::Undersized)
        .or(found.iter().find(|s| s.verdict == Verdict::NoSection))
        .unwrap_or(heaviest);
    let needs = match heaviest.required_mm2 {
        Some(r) if !heaviest.is_estimate() => Cell::Number(r),
        _ => Cell::text(heaviest.needs_text().replace(" mm²", "")),
    };
    let mut text = worst.verdict_text();
    if worst.verdict == Verdict::Adequate && worst.required_mm2.is_some() && worst.is_estimate() {
        text.push_str(" (estimate)");
    }
    (needs, Cell::text(text))
}

/// The torque of the connection points at both ends, `-K1:1 0.4–0.5 N·m;
/// -X1:2 0.5 N·m`: only ends whose part states one.
fn torque_notes(project: &Project, from: PinRef, to: PinRef) -> String {
    let notes: Vec<String> = [from, to]
        .into_iter()
        .filter_map(|pin| {
            let torque = crate::wirecut::torque_text(project, pin);
            (!torque.is_empty())
                .then(|| format!("{} {torque}", crate::wirecut::end_designation(project, pin)))
        })
        .collect();
    notes.join("; ")
}

/// One physical connection of the wire list: two pins and the drawn wires
/// that make it (more than one when it passes junctions or interruption
/// points). Shared by the wire list and the wire production reports.
pub(crate) struct Item<'a> {
    pub from: PinRef,
    pub to: PinRef,
    pub wires: Vec<&'a Wire>,
    /// What a shared link behind a main switch carries besides its own wires:
    /// the supply ahead of the switch and every feeder joined to it. The link
    /// is never sized below any of these. Empty everywhere else.
    pub carries: Vec<&'a Wire>,
    /// The wires ahead of the switch, for a shared link. It carries what
    /// they carry, so it is judged as they are, not as the one feeder it
    /// happens to run to.
    pub supply: Vec<&'a Wire>,
}

impl<'a> Item<'a> {
    /// The wires that decide the link's cross-section.
    pub fn sized_by(&self) -> impl Iterator<Item = &'a Wire> + '_ {
        // A link drawn thinner keeps its drawn size: it is flagged, never made thicker.
        let carried = self.drawn_thinner().is_none().then_some(&self.carries);
        self.wires
            .iter()
            .chain(carried.into_iter().flatten())
            .copied()
    }

    /// The size drawn, where the supply this link carries is larger.
    pub fn drawn_thinner(&self) -> Option<f64> {
        if self.carries.is_empty() {
            return None;
        }
        let drawn = largest(&self.wires)?;
        (drawn < self.supplied()?).then_some(drawn)
    }

    /// The size of the supply this link carries.
    pub fn supplied(&self) -> Option<f64> {
        largest(&self.carries)
    }
}

/// The names of [`novo_checks::switched_potentials`].
fn switched_names(project: &Project) -> HashSet<&str> {
    novo_checks::switched_potentials(project, &project.netlist())
        .into_iter()
        .filter_map(|p| project.potential(p))
        .map(|p| p.name.as_str())
        .collect()
}

/// The connections in reading order: page, left to right, top to bottom.
///
/// With `with_feeds`, a potential feed counts as the far end of a wire: the
/// supply lead into a fuse and the PE wire to the motor are wires to cut,
/// although only one of their ends is a device pin. The wire list leaves
/// them out; the workshop reports do not.
pub(crate) fn items(project: &Project, with_feeds: bool) -> Vec<Item<'_>> {
    let page_index: HashMap<PageId, usize> = project
        .pages_in_order()
        .iter()
        .enumerate()
        .map(|(i, p)| (p.id, i))
        .collect();
    let mut wires: Vec<&Wire> = project.wires().collect();
    wires.sort_by_key(|w| w.id);

    // Physical pins stay apart; everything else joins its wires.
    let joint = |end: Endpoint| -> Option<Joint<'_>> {
        match end {
            Endpoint::Junction { .. } => Some(Joint::End(end)),
            // An open end joins nothing.
            Endpoint::Free { .. } => None,
            Endpoint::Pin { symbol, .. } => match &project.symbol(symbol)?.role {
                SymbolRole::Device { .. } | SymbolRole::Terminal { .. } => None,
                SymbolRole::Interruption { name } => Some(Joint::Interruption(name)),
                SymbolRole::PotentialFeed { .. } | SymbolRole::Unassigned => Some(Joint::End(end)),
            },
        }
    };
    // What a main switch puts out is one conductor wherever its name is drawn:
    // a load fed from `L1` is wired to the switch behind `L1`. Only for names on
    // a switch's load side and on no switch's line side, so the list never goes
    // round a switch. Not PE, which is joined at its own bars and terminals.
    let switched = switched_names(project);
    let name_of = |id: novo_core::PotentialId| {
        project
            .potential(id)
            .filter(|p| p.kind != novo_core::PotentialKind::ProtectiveEarth)
            .map(|p| p.name.as_str())
            .filter(|n| switched.contains(n))
    };
    let feed_name = |pin: PinRef| match &project.symbol(pin.symbol)?.role {
        SymbolRole::PotentialFeed { potential } => name_of(*potential),
        _ => None,
    };
    let names = |wire: &Wire| -> Vec<&str> {
        wire.ends()
            .into_iter()
            .filter_map(Endpoint::as_pin)
            .filter_map(feed_name)
            .chain(wire.potential.and_then(name_of))
            .collect()
    };
    let mut parent: Vec<usize> = (0..wires.len()).collect();
    let mut first_at: HashMap<Joint<'_>, usize> = HashMap::new();
    for (i, wire) in wires.iter().enumerate() {
        let by_name = names(wire).into_iter().map(Joint::Feed);
        for j in wire.ends().into_iter().filter_map(joint).chain(by_name) {
            let other = *first_at.entry(j).or_insert(i);
            let (a, b) = (find(&mut parent, i), find(&mut parent, other));
            parent[a] = b;
        }
    }
    // The wires as drawn, without the joins by name: a link between two places
    // that only share a switched name keeps its own number, size and cable.
    let mut drawn: Vec<usize> = (0..wires.len()).collect();
    let mut drawn_at: HashMap<Joint<'_>, usize> = HashMap::new();
    for (i, wire) in wires.iter().enumerate() {
        for j in wire.ends().into_iter().filter_map(joint) {
            let other = *drawn_at.entry(j).or_insert(i);
            let (a, b) = (find(&mut drawn, i), find(&mut drawn, other));
            drawn[a] = b;
        }
    }
    let drawn: Vec<usize> = (0..wires.len()).map(|i| find(&mut drawn, i)).collect();
    let is_switch = |pin: PinRef| {
        project
            .symbol(pin.symbol)
            .is_some_and(|s| s.symbol.0.contains("switch_disconnector"))
    };

    // The line pin that feeds a switch's load pin: 1 for 2, 3 for 4.
    let switch_load_pole = |pin: PinRef| -> Option<PinRef> {
        if !is_switch(pin) {
            return None;
        }
        let symbol = project.symbol(pin.symbol)?;
        let number: u32 = symbol.pins.get(usize::from(pin.pin))?.name.parse().ok()?;
        if number % 2 != 0 {
            return None;
        }
        let line = symbol
            .pins
            .iter()
            .position(|p| p.name.parse() == Ok(number - 1))?;
        Some(PinRef {
            symbol: pin.symbol,
            pin: u16::try_from(line).ok()?,
        })
    };

    let mut components: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for i in 0..wires.len() {
        let root = find(&mut parent, i);
        components.entry(root).or_default().push(i);
    }

    // Pin order key: page, then top to bottom, then left to right.
    let pin_key = |pin: PinRef| {
        let symbol = project.symbol(pin.symbol);
        let page = symbol.map_or(usize::MAX, |s| {
            page_index.get(&s.page).copied().unwrap_or(usize::MAX)
        });
        let at = project
            .endpoint_position(pin.into())
            .unwrap_or(novo_core::Point::new(0.0, 0.0));
        (page, at)
    };

    struct Reading<'a> {
        reading: (usize, f64, f64),
        item: Item<'a>,
    }
    let mut connections: Vec<Reading<'_>> = Vec::new();
    for members in components.into_values() {
        let mut pins: Vec<PinRef> = members
            .iter()
            .flat_map(|&i| wires[i].ends())
            .filter(|&end| joint(end).is_none())
            .filter_map(Endpoint::as_pin)
            .collect();
        pins.sort();
        pins.dedup();
        // Each feed attaches to the first device pin it reaches without
        // passing another feed; two feeds in one net never pair.
        let mut feeds: Vec<(PinRef, PinRef)> = Vec::new();
        if with_feeds && !pins.is_empty() {
            let is_feed = |p: PinRef| {
                project
                    .symbol(p.symbol)
                    .is_some_and(|s| matches!(s.role, SymbolRole::PotentialFeed { .. }))
            };
            let mut at_joint: HashMap<Joint<'_>, Vec<usize>> = HashMap::new();
            for &i in &members {
                for end in wires[i].ends() {
                    if let Some(j) = joint(end) {
                        at_joint.entry(j).or_default().push(i);
                    }
                }
            }
            let mut feed_pins: Vec<PinRef> = members
                .iter()
                .flat_map(|&i| wires[i].ends())
                .filter_map(Endpoint::as_pin)
                .filter(|&p| joint(p.into()).is_some() && is_feed(p))
                .collect();
            feed_pins.sort();
            feed_pins.dedup();
            // A name drawn at more than one feed is a reference between those places,
            // wired above; only a name fed at one place is a lead to the supply.
            let mut uses: HashMap<&str, usize> = HashMap::new();
            for name in feed_pins.iter().filter_map(|&p| feed_name(p)) {
                *uses.entry(name).or_default() += 1;
            }
            for feed in feed_pins {
                if feed_name(feed).is_some_and(|n| uses[n] > 1) {
                    continue;
                }
                // A name written on a wire drawn apart from the feed is a second place too.
                let here: Vec<usize> = members
                    .iter()
                    .filter(|&&i| wires[i].ends().iter().any(|e| e.as_pin() == Some(feed)))
                    .map(|&i| drawn[i])
                    .collect();
                if members.iter().any(|&i| {
                    !here.contains(&drawn[i])
                        && wires[i].potential.and_then(name_of) == feed_name(feed)
                }) {
                    continue;
                }
                let start = Joint::End(Endpoint::from(feed));
                let mut seen = vec![start.clone()];
                let mut queue = vec![start];
                let mut reached: Vec<PinRef> = Vec::new();
                while let Some(at) = queue.pop() {
                    for &i in at_joint.get(&at).into_iter().flatten() {
                        for end in wires[i].ends() {
                            match joint(end) {
                                None => reached.extend(end.as_pin()),
                                // Another feed ends the walk.
                                Some(_) if end.as_pin().is_some_and(is_feed) => {}
                                Some(j) if !seen.contains(&j) => {
                                    seen.push(j.clone());
                                    queue.push(j);
                                }
                                Some(_) => {}
                            }
                        }
                    }
                }
                reached.sort();
                reached.dedup();
                if let Some(&pin) = reached.first() {
                    feeds.push((pin, feed));
                }
            }
        }
        if pins.len() + feeds.len() < 2 {
            continue;
        }
        pins.sort_by(|&a, &b| {
            let ((pa, ka), (pb, kb)) = (pin_key(a), pin_key(b));
            pa.cmp(&pb)
                .then(ka.y.total_cmp(&kb.y))
                .then(ka.x.total_cmp(&kb.x))
                .then(a.cmp(&b))
        });
        let (page, first) = pin_key(pins[0]);
        let nets_of = |pin: PinRef| -> Vec<usize> {
            members
                .iter()
                .filter(|&&i| wires[i].ends().iter().any(|e| e.as_pin() == Some(pin)))
                .map(|&i| drawn[i])
                .collect()
        };
        let load_pins: Vec<PinRef> = pins
            .iter()
            .copied()
            .filter(|&p| switch_load_pole(p).is_some())
            .collect();
        // The supply ahead of the switch, at the poles that feed this group.
        // Its wires are not among this group's: look in all of them.
        let supply: Vec<usize> = load_pins
            .iter()
            .filter_map(|&p| switch_load_pole(p))
            .flat_map(|pole| {
                wires
                    .iter()
                    .enumerate()
                    .filter(move |(_, w)| w.ends().iter().any(|e| e.as_pin() == Some(pole)))
                    .map(|(i, _)| drawn[i])
            })
            .collect();
        let behind_switch = !supply.is_empty() || !load_pins.is_empty();
        let mut pairs: Vec<(PinRef, PinRef)> = Vec::new();
        // The links behind a switch that more than one feeder hangs on.
        let mut shared: HashSet<(PinRef, PinRef)> = HashSet::new();
        if behind_switch {
            // The places drawn together, the switch's first. Each is wired
            // within itself, and only their first pins are chained: a drawn
            // wire then never carries what hangs on another place.
            let mut places: Vec<Vec<PinRef>> = Vec::new();
            for &pin in &pins {
                let net = nets_of(pin).first().copied();
                match places
                    .iter_mut()
                    .find(|p| net.is_some() && nets_of(p[0]).first().copied() == net)
                {
                    Some(place) => place.push(pin),
                    None => places.push(vec![pin]),
                }
            }
            for place in &mut places {
                place.sort_by_key(|p| !load_pins.contains(p));
            }
            places.sort_by_key(|p| !load_pins.contains(&p[0]));
            for place in &places {
                pairs.extend(place.windows(2).map(|p| (p[0], p[1])));
            }
            pairs.extend(places.windows(2).map(|p| (p[0][0], p[1][0])));
            // The chain from the switch: its own place, then place to place.
            if let Some(first) = places.first() {
                shared.extend(first.windows(2).map(|p| (p[0], p[1])));
            }
            shared.extend(places.windows(2).map(|p| (p[0][0], p[1][0])));
        } else {
            pairs.extend(pins.windows(2).map(|p| (p[0], p[1])));
        }
        pairs.extend(feeds);
        for (from, to) in pairs {
            let (mut of_from, of_to) = (nets_of(from), nets_of(to));
            of_from.retain(|net| of_to.contains(net));
            // Drawn together: those wires. Joined by name only: the wires at
            // the far end from the switch, and the link carries the supply.
            let by_name = of_from.is_empty();
            let shared = shared.contains(&(from, to));
            let nets = if !of_from.is_empty() {
                of_from
            } else if is_switch(to) {
                nets_of(from)
            } else {
                of_to
            };
            connections.push(Reading {
                reading: (page, first.x, first.y),
                item: Item {
                    from,
                    to,
                    wires: members
                        .iter()
                        .filter(|&&i| nets.contains(&drawn[i]))
                        .map(|&i| wires[i])
                        .collect(),
                    supply: if shared {
                        wires
                            .iter()
                            .enumerate()
                            .filter(|&(i, _)| supply.contains(&drawn[i]))
                            .map(|(_, w)| *w)
                            .collect()
                    } else {
                        Vec::new()
                    },
                    carries: if shared || by_name && behind_switch {
                        wires
                            .iter()
                            .enumerate()
                            .filter(|&(i, _)| members.contains(&i) || supply.contains(&drawn[i]))
                            .map(|(_, w)| *w)
                            .collect()
                    } else {
                        Vec::new()
                    },
                },
            });
        }
    }
    // Stable sort: a chain keeps its order.
    connections.sort_by(|a, b| {
        a.reading
            .0
            .cmp(&b.reading.0)
            .then(a.reading.1.total_cmp(&b.reading.1))
            .then(a.reading.2.total_cmp(&b.reading.2))
    });
    connections.into_iter().map(|r| r.item).collect()
}
