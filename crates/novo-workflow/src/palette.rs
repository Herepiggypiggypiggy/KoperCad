//! The command field's search (Ctrl+K at the top, I and a tapped Space at
//! the pointer): one engine for commands, pages, devices and symbols. It
//! returns rows; how they are shown (a field at the pointer, a bar at the
//! top) is up to the app.
//!
//! The query is read as a small grammar (docs/design/interaction-model.md):
//!
//! - **A noun selects or jumps.** An exact tag (`K1`, `-K1`, `=A1+CAB-K1`)
//!   puts that device first, then every place it is drawn as `/page.column`
//!   rows; Enter on the device jumps to its main location. A terminal
//!   (`X1:2`) lists where it is drawn, a page number (`12`) opens the page.
//! - **A verb with a noun acts.** `renumber page`, `export pdf`, and a
//!   symbol mnemonic with a device: `no K1` places a contact of `-K1`.
//! - **A bare verb runs** (`problems`, `rules`).
//! - Anything else is a fuzzy search over all of the above.
//!
//! With an empty query the field is the menu: "Repeat last tool" first,
//! then recent picks, then every command by group, each with its key and,
//! when it can't run now, the reason. In place mode (Q) the field searches
//! symbols only and an empty query shows the favourites (1 to 9 first).

use novo_core::{
    AnyId, CableId, DeviceId, Match, PageId, Project, SymbolId, TerminalBlockId, WireId,
};
use novo_symbols::Library;

use crate::commands::{self, COMMANDS, CommandInfo, Context};
use crate::fuzzy;
use crate::homes::Home;
use crate::insert::{self, InsertSearch};
use crate::keymap::Keymap;
use crate::language;
use crate::locate;
use crate::menus::{self, MENUS, MenuItem};

/// What picking a row does.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Target {
    /// Run a command by id.
    Command(&'static str),
    /// Run a command with what was typed after its verb (`renumber page`
    /// gives `edit.renumber` with `page`). The command reads the argument.
    Run {
        command: &'static str,
        argument: String,
    },
    /// Open a page.
    Page(PageId),
    /// Select a device and jump to its main location.
    Device(DeviceId),
    /// Jump to one place a device is drawn.
    Location { device: DeviceId, symbol: SymbolId },
    /// Show a cable in the Cables drawer.
    Cable(CableId),
    /// Open the page a wire is drawn on and select it.
    Wire(WireId),
    /// Start placing a symbol (by library id).
    Symbol(String),
    /// Start placing a symbol as a function of an existing device.
    Child { symbol: String, device: DeviceId },
    /// Start or resume a lesson, by its id.
    Lesson(String),
    /// Place a macro (a ready-made circuit), by its name.
    Macro(String),
    /// A macro typed with values and a repeat (`dol 4kW x3`): the typed
    /// values (`4kW`, `400V`) go to the parameters with that unit.
    MacroRun {
        name: String,
        count: usize,
        values: Vec<String>,
    },
    /// Run a command an add-on added, by its full id (`addon.<add-on>.<name>`).
    Addon(String),
    /// Place a terminal of a saved terminal block (bar, chain, comb, stack).
    Block(TerminalBlockId),
}

/// What kind of thing a row is, shown as a label in front of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Command,
    Page,
    Device,
    Location,
    Cable,
    Wire,
    Symbol,
    Lesson,
    Macro,
    Block,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Command => "Command",
            Kind::Page => "Page",
            Kind::Device => "Device",
            Kind::Location => "Location",
            Kind::Cable => "Cable",
            Kind::Wire => "Wire",
            Kind::Symbol => "Symbol",
            Kind::Lesson => "Lesson",
            Kind::Macro => "Circuit",
            Kind::Block => "Terminal block",
        }
    }
}

/// One row.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub target: Target,
    pub kind: Kind,
    pub label: String,
    /// Grey text after the label: a group, a page title, a location.
    pub detail: String,
    /// Heading the row sits under when the field lists by group (empty
    /// query); empty otherwise.
    pub group: &'static str,
    /// Picking this row as a step puts this text in the field instead of
    /// running it (`renumber `), so every typed form can also be built by
    /// picking rows: verb, then object, then parameter. `None` for rows
    /// that run or jump.
    pub completion: Option<String>,
    /// The key, for commands and favourites that have one.
    pub shortcut: Option<String>,
    /// Why the row can't be picked now; `None` when it can.
    pub disabled: Option<&'static str>,
    pub score: i32,
}

/// What the field is open for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    /// Everything (Ctrl+K, Space).
    #[default]
    All,
    /// Symbols to place (Q).
    Place,
}

/// Everything the field searches.
pub struct Sources<'a> {
    pub project: Option<&'a Project>,
    pub library: Option<&'a Library>,
    pub keymap: &'a Keymap,
    pub context: Context,
    /// The lessons on offer, for `lesson wheel` and a bare topic word.
    pub lessons: &'a [LessonEntry],
    /// The macros (ready-made circuits) on offer.
    pub macros: &'a [MacroEntry],
    /// The commands of running add-ons. They are runtime rows, not part of [`COMMANDS`].
    pub addons: &'a [AddonEntry],
}

/// A command from an add-on as the field searches it. The app builds these from its add-on
/// registry, so this crate needs no add-on engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddonEntry {
    /// `addon.<add-on id>.<name>`.
    pub id: String,
    /// The add-on's name, shown after the label.
    pub addon: String,
    pub label: String,
    /// The long sentence, shown in the row when the add-on gave one.
    pub description: String,
    /// Keywords, lower case.
    pub words: String,
}

/// A macro as the field searches it. The app builds these from its macro
/// library, so this crate needs no macro engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacroEntry {
    pub name: String,
    /// The library folder the macro is in (`Circuits/3 Hoists`); empty at
    /// the top level.
    pub folder: String,
    /// What the row says after the name (the description).
    pub detail: String,
    /// Tags and description, lower case.
    pub words: String,
}

/// A lesson as the field searches it. The app builds these from its
/// catalog, so this crate needs no lesson engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LessonEntry {
    pub id: String,
    pub title: String,
    /// What the row says after the title (the summary).
    pub detail: String,
    /// Everything else a person may type: summary and topics in both
    /// languages, lower case.
    pub words: String,
}

/// The field's memory: recent picks, newest first, and the symbol
/// search's recents and favourites.
#[derive(Debug, Clone, Default)]
pub struct Palette {
    recent: Vec<Target>,
    symbols: InsertSearch,
}

/// The prompts of the bare `link` verb (`xref.link`), in order.
pub const LINK_PICK_CONTACT: &str = "Pick the contact";
pub const LINK_PICK_COIL: &str = "Pick the coil";

/// The two device tags of `link -K3 -K1`: the contact's device, then the
/// coil's. `None` for a bare `link` (the app asks by picking) or anything
/// that is not exactly two tags.
pub fn link_tags(argument: &str) -> Option<(&str, &str)> {
    let mut words = argument.split_whitespace();
    let (first, second) = (words.next()?, words.next()?);
    words.next().is_none().then_some((first, second))
}

/// How many rows a search returns at most.
pub const MAX_ROWS: usize = 50;
/// How many recent picks are remembered.
pub const RECENT_LIMIT: usize = 30;
/// How many recent picks the empty field lists above the groups.
pub const RECENT_SHOWN: usize = 5;

const EXACT: i32 = 100_000;
/// Added to a command's match on its own label.
/// Added when the label begins with the typed word.
const LABEL_START_BONUS: i32 = 60;
const LABEL_BONUS: i32 = 50;
/// A command whose label has the typed word as a whole word (`heat` in
/// "Simulate heat of the cabinet") outranks a part that only starts with it
/// ("Heating element"); a part named exactly by the word still leads.
const WHOLE_WORD_BONUS: i32 = 120;
/// What a label that merely begins with a longer word loses against labels
/// that have the typed word whole.
const PREFIX_ONLY_PENALTY: i32 = 200;
/// What a macro row gets for being found by name or by all its words.
const MACRO_BONUS: i32 = 450;
/// How far a row that cannot run now drops below one that can.
const DISABLED_PENALTY: i32 = 400;
/// What a command of the workspace on screen gets over the others.
const WORKSPACE_BONUS: i32 = 150;
/// The least a keyword match of the workspace's own command ranks at there.
const WORKSPACE_FLOOR: i32 = 520;

/// The most a command's keyword (not its label or verb) can score, kept
/// below a symbol's name so a part-like word finds the part first.
const KEYWORD_CAP: i32 = 400;
/// The most a keyword-only match can score when another command's label has
/// the typed word as a whole word: below every such label match.
const KEYWORD_BELOW_LABELS: i32 = 100;
/// The lowest score (a whole word prefix) a recent pick is lifted from.
const RECENT_MIN_MATCH: i32 = 250;
/// A command or device that matches this well is what the person meant, even
/// when the whole title of a lesson was typed.
const STRONG_MATCH: i32 = 500;

/// Group heading of the recent rows of an empty field.
pub const RECENT_GROUP: &str = "Recent";
/// Group heading of the add-on commands in the empty field.
pub const ADDONS_GROUP: &str = "Add-ons";
/// Group heading of the favourites in place mode.
pub const FAVOURITES_GROUP: &str = "Favourites";

impl Palette {
    /// Notes a pick, so it ranks first next time.
    pub fn picked(&mut self, target: Target) {
        match &target {
            Target::Symbol(id) | Target::Child { symbol: id, .. } => self.symbols.used(id),
            _ => {}
        }
        self.recent.retain(|t| *t != target);
        self.recent.insert(0, target);
        self.recent.truncate(RECENT_LIMIT);
    }

    pub fn recent(&self) -> &[Target] {
        &self.recent
    }

    /// The symbol search, for its favourites (1 to 9) and recents.
    pub fn symbols(&self) -> &InsertSearch {
        &self.symbols
    }

    pub fn symbols_mut(&mut self) -> &mut InsertSearch {
        &mut self.symbols
    }

    /// Restores recent picks saved by the app, newest first. Command ids
    /// that no longer exist are dropped.
    pub fn restore_recent_commands<'a>(&mut self, ids: impl IntoIterator<Item = &'a str>) {
        for id in ids {
            if let Some(info) = commands::get(id) {
                let target = Target::Command(info.id);
                if !self.recent.contains(&target) {
                    self.recent.push(target);
                }
            }
        }
        self.recent.truncate(RECENT_LIMIT);
    }

    /// Makes the command recents follow `ids` (newest first), the commands
    /// the app ran from keys, menus and rails as well as from this field.
    /// Other recents (devices, symbols) stay behind them.
    pub fn sync_recent_commands<'a>(&mut self, ids: impl IntoIterator<Item = &'a str>) {
        let mut commands: Vec<Target> = ids
            .into_iter()
            .filter_map(commands::get)
            .map(|info| Target::Command(info.id))
            .collect();
        let mut seen = Vec::new();
        commands.retain(|t| {
            let fresh = !seen.contains(t);
            seen.push(t.clone());
            fresh
        });
        for t in &self.recent {
            if !matches!(t, Target::Command(_)) {
                commands.push(t.clone());
            }
        }
        commands.truncate(RECENT_LIMIT);
        self.recent = commands;
    }

    /// Rows for a query in the everything mode (Ctrl+K), best first.
    pub fn search(&self, query: &str, sources: &Sources<'_>) -> Vec<Row> {
        self.search_in(Mode::All, query, sources)
    }

    /// Rows for a query, best first.
    pub fn search_in(&self, mode: Mode, raw: &str, sources: &Sources<'_>) -> Vec<Row> {
        // A trailing space after a verb asks for its objects or chips.
        let wants_next = raw.ends_with(char::is_whitespace);
        let query = raw.trim();
        if query.is_empty() {
            return match mode {
                Mode::All => self.menu(sources),
                Mode::Place => self.favourites(sources),
            };
        }
        let mut rows: Vec<Row> = Vec::new();
        if let Some(project) = sources.project {
            child_rows(project, sources, query, wants_next, &mut rows);
        }
        // Rows that keep their own place even where another row has the same target.
        let mut own = Vec::new();
        if mode == Mode::All {
            if let Some(project) = sources.project {
                project_rows(project, query, &mut rows);
                part_rows(project, query, &mut own);
                // `page 2`, `pagina 2`: the page named after the word.
                if let Some(name) = page_query(query) {
                    let mut pages = Vec::new();
                    project_rows(project, name, &mut pages);
                    rows.extend(pages.into_iter().filter(|r| r.kind == Kind::Page));
                }
            }
            // A word that names a part ranks the part above commands that only
            // list it as a keyword.
            let names_part = sources.library.is_some_and(|library| {
                self.symbols
                    .search(library, query)
                    .iter()
                    .take(10)
                    .any(|hit| {
                        fuzzy::score(query, &hit.symbol.name).is_some_and(|s| s >= RECENT_MIN_MATCH)
                    })
            });
            command_rows(query, wants_next, names_part, sources, &mut rows);
            let before_lessons = rows.len();
            lesson_rows(query, sources.lessons, &mut rows);
            // Enter on a lesson replaces the view: a lesson leads only when it
            // was asked for (`lesson wire`); otherwise it comes after the best
            // command or device that matches (`wire numbers` is a command).
            // The exception is a lesson whose whole title was typed while no
            // command or device carries that exact name.
            if !asks_for_lesson(query)
                && let Some(best) = rows[..before_lessons]
                    .iter()
                    .filter(|r| r.disabled.is_none())
                    .map(|r| r.score)
                    .max()
            {
                let named = rows[..before_lessons]
                    .iter()
                    .any(|r| r.disabled.is_none() && names(query, &r.label));
                for row in &mut rows[before_lessons..] {
                    if !named
                        && best < STRONG_MATCH
                        && row.kind == Kind::Lesson
                        && names(query, &row.label)
                    {
                        row.score = row.score.max(best + 1);
                    } else {
                        row.score = row.score.min(best - 1);
                    }
                }
            }
            macro_rows(query, sources.macros, MACRO_BONUS, &mut rows);
            addon_rows(query, sources.addons, &mut rows);
            setting_rows(query, &mut own);
        }
        if let Some(library) = sources.library {
            for hit in self
                .symbols
                .search(library, query)
                .into_iter()
                .filter(|h| !is_saved_block_symbol(&h.symbol.id))
                .take(10)
            {
                rows.push(Row {
                    target: Target::Symbol(hit.symbol.id.clone()),
                    kind: Kind::Symbol,
                    label: hit.symbol.name.clone(),
                    detail: hit
                        .mnemonic
                        .map_or_else(|| hit.symbol.category.clone(), |m| format!("`{m}`")),
                    group: "",
                    completion: None,
                    shortcut: None,
                    disabled: (!sources.context.has_page).then_some("No page is open"),
                    // Symbols come after commands and devices of equal match.
                    score: hit.score.min(EXACT / 2) - 50,
                });
                // A contact can belong to a device: offer "of a device..."
                // as a step, which completes to `no ` and lists devices.
                if insert::is_child_function(hit.symbol)
                    && let Some(alias) = hit.symbol.aliases.first()
                    && sources.project.is_some()
                {
                    rows.push(Row {
                        target: Target::Run {
                            command: "tool.place",
                            argument: format!("{alias} "),
                        },
                        kind: Kind::Symbol,
                        label: format!("{} of a device…", hit.symbol.name),
                        detail: format!("`{alias} K1`"),
                        group: "",
                        completion: Some(format!("{alias} ")),
                        shortcut: None,
                        disabled: (!sources.context.has_page).then_some("No page is open"),
                        score: hit.score.min(EXACT / 2) - 60,
                    });
                }
            }
        }

        if let Some(project) = sources.project {
            block_rows(query, project, !sources.context.has_page, &mut rows);
        }

        // Q places things and a whole circuit is one of them, but only when
        // no part matches: `lamp green` places the lamp, `motor starter`
        // the circuit.
        if mode == Mode::Place && !rows.iter().any(|r| r.kind == Kind::Symbol) {
            macro_rows(query, sources.macros, MACRO_BONUS, &mut rows);
        }

        // Recent picks first for a short query, but not while a lesson runs: its
        // "type this and press Enter" must do the same for everyone.
        if query.chars().count() <= 3 && !sources.context.lesson_running {
            for row in &mut rows {
                // Only a real match is lifted: `ro` after Mirror must not
                // bring Mirror up just because it contains an r and an o.
                if row.score >= RECENT_MIN_MATCH
                    && let Some(rank) = self.recent.iter().position(|t| *t == row.target)
                {
                    row.score += 5_000 - i32::try_from(rank).unwrap_or(0) * 100;
                }
            }
        }

        // In a workspace, its own commands lead among equal matches.
        let prefix = sources.context.workspace_prefix;
        if !prefix.is_empty() {
            for row in &mut rows {
                let id = match &row.target {
                    Target::Command(id) | Target::Run { command: id, .. } => *id,
                    _ => continue,
                };
                // A keyword hit of the workspace's own command counts as a
                // label hit there: `layout` in the Cabinet is Place all.
                // The plate drawing is the Cabinet's export (R2B33-3: "plate" there listed
                // it below commands that only have the word as a keyword).
                let its_own = id.starts_with(prefix)
                    || (prefix == "cabinet." && id.starts_with("export.plate"));
                if row.score >= KEYWORD_BELOW_LABELS && its_own {
                    row.score = (row.score + WORKSPACE_BONUS).max(WORKSPACE_FLOOR);
                }
            }
        }
        // A running lesson wins over the workspace: `next step` is the lesson's.
        if sources.context.lesson_running {
            for row in &mut rows {
                let id = match &row.target {
                    Target::Command(id) | Target::Run { command: id, .. } => *id,
                    _ => continue,
                };
                if row.score >= KEYWORD_BELOW_LABELS && id.starts_with("learn.") {
                    row.score = (row.score + 2 * WORKSPACE_BONUS).max(WORKSPACE_FLOOR);
                }
            }
        }
        // A command that cannot run now sorts below one that can, unless it
        // is a much better match; Enter acts on the first row. A greyed row
        // never leads a real match that can run: Enter on it does nothing.
        let best_enabled = rows
            .iter()
            // A lesson that merely shares words with the query (`save as
            // macro` finds the lesson about macros) is not a match that can
            // run instead of the greyed command that was asked for; a query
            // that asks for lessons ranks them above everything anyway.
            .filter(|r| {
                r.disabled.is_none() && r.score >= RECENT_MIN_MATCH && r.kind != Kind::Lesson
            })
            .map(|r| r.score)
            .max();
        // The best greyed command by its own match, before the penalty: a
        // lesson that only shares words must not lead a command that matches
        // the query at least as well.
        let mut best_greyed: Option<(i32, i32)> = None;
        for row in &mut rows {
            if row.disabled.is_some() {
                if row.kind == Kind::Command {
                    let raw = row.score;
                    if best_greyed.is_none_or(|(r, _)| raw > r) {
                        best_greyed = Some((raw, raw - DISABLED_PENALTY));
                    }
                }
                // Its whole name typed: it stays on top with its reason, so
                // Enter never runs a different command ("Delete" must not
                // delete the page because nothing is selected).
                row.score -= DISABLED_PENALTY;
                if let Some(best) = best_enabled {
                    row.score = row.score.min(best - 1);
                }
            }
        }
        if !asks_for_lesson(query)
            && let Some((raw, shown)) = best_greyed
        {
            // A lesson typed by its whole title, which no command carries, is
            // what was asked for: it leads the greyed rows.
            let greyed_named = rows
                .iter()
                .any(|r| r.kind == Kind::Command && names(query, &r.label));
            for row in rows.iter_mut().filter(|r| r.kind == Kind::Lesson) {
                if !greyed_named && names(query, &row.label) {
                    if best_enabled.is_none() {
                        row.score = row.score.max(shown + 1);
                    }
                } else if row.score <= raw {
                    row.score = row.score.min(shown - 1);
                }
            }
        }
        // A lesson typed by its whole title also leads a command that only takes the
        // typed words as its argument ("Parts: from a price list"), greyed or not.
        // The first words of a title lead only a greyed one ("Wire list: and Bill of
        // Materials", "Find and replace" for "Find and fix problems", PC2-327):
        // Enter on that row does nothing.
        if !asks_for_lesson(query) {
            let lesson = |typed: fn(&str, &str) -> bool| {
                rows.iter()
                    .filter(|r| r.kind == Kind::Lesson && typed(query, &r.label))
                    .map(|r| r.score)
                    .max()
            };
            let whole = lesson(names);
            let opening = lesson(opens_title).filter(|_| best_enabled.is_none());
            for row in &mut rows {
                if !matches!(row.target, Target::Run { .. }) {
                    continue;
                }
                if let Some(score) = whole {
                    row.score = row.score.min(score - 1);
                }
                if let Some(score) = opening
                    && row.disabled.is_some()
                {
                    row.score = row.score.min(score - 1);
                }
            }
        }
        // A greyed command typed by its whole name leads even a verb match
        // ("cut" is also the 3D section plane), unless one that can run
        // carries the same name.
        // The command's own name, not a row built from typed words.
        let named = |r: &Row| {
            matches!(&r.target, Target::Command(command) | Target::Run { command, .. }
                if commands::get(command).is_some_and(|c| names(query, c.label)))
        };
        let ready_named = rows.iter().any(|r| r.disabled.is_none() && named(r));
        let leads = |r: &Row| !ready_named && r.disabled.is_some() && named(r);
        // One row per target, keeping the best. A part or a setting is a thing of its
        // own that only shares where Enter goes, so each keeps its row.
        let own_labels: Vec<String> = own.iter().map(|r| r.label.clone()).collect();
        rows.append(&mut own);
        rows.sort_by_key(|r| std::cmp::Reverse((leads(r), r.score)));
        let mut seen = Vec::new();
        rows.retain(|r| {
            let key = (
                r.target.clone(),
                own_labels.contains(&r.label).then(|| r.label.clone()),
            );
            if seen.contains(&key) {
                false
            } else {
                seen.push(key);
                true
            }
        });
        rows.truncate(MAX_ROWS);
        rows
    }

    /// The empty field: repeat, recents, then every command by group.
    fn menu(&self, sources: &Sources<'_>) -> Vec<Row> {
        let mut rows = Vec::new();
        if let Some(info) = commands::get("tool.repeat") {
            rows.push(command_row(info, sources, "", 0));
        }
        let mut shown = 0;
        let mut seen_ids: Vec<&str> = Vec::new();
        for target in &self.recent {
            if shown == RECENT_SHOWN {
                break;
            }
            if let Target::Command(id) | Target::Run { command: id, .. } = target
                && *id != "tool.repeat"
                && !seen_ids.contains(id)
                && let Some(info) = commands::get(id)
            {
                seen_ids.push(*id);
                rows.push(command_row(info, sources, RECENT_GROUP, 0));
                shown += 1;
            }
        }
        // Every command under the menu it lives in, in the menu's own
        // order, so the list reads like the menu bar; the submenu is the
        // grey detail. Commands with no menu row (keys, gestures) follow.
        for menu in MENUS {
            for item in menus::layout(menu) {
                match item {
                    MenuItem::Command(info) => menu_row(&mut rows, info, menu, "", sources),
                    MenuItem::Submenu { name, items } => {
                        for info in items {
                            menu_row(&mut rows, info, menu, name, sources);
                        }
                    }
                    MenuItem::Separator => {}
                }
            }
        }
        for info in COMMANDS {
            if menus::place(info).is_none() && info.id != "tool.repeat" {
                menu_row(&mut rows, info, KEYS_GROUP, "", sources);
            }
        }
        for a in sources.addons {
            rows.push(addon_row(a, ADDONS_GROUP, 0));
        }
        rows
    }

    /// The empty place field: favourites 1 to 9, then recent symbols.
    fn favourites(&self, sources: &Sources<'_>) -> Vec<Row> {
        let Some(library) = sources.library else {
            return Vec::new();
        };
        let disabled = (!sources.context.has_page).then_some("No page is open");
        let mut rows = Vec::new();
        // What was placed last leads; a recent that is also a favourite
        // keeps its number key.
        let slot_of = |id: &str| {
            (1..=9).find(|&n| {
                self.symbols
                    .favourite(library, n)
                    .is_some_and(|s| s.id == id)
            })
        };
        for id in self.symbols.recent().iter().take(RECENT_SHOWN) {
            if let Some(symbol) = library.get(id) {
                rows.push(Row {
                    target: Target::Symbol(symbol.id.clone()),
                    kind: Kind::Symbol,
                    label: symbol.name.clone(),
                    detail: symbol.category.clone(),
                    group: RECENT_GROUP,
                    completion: None,
                    shortcut: slot_of(&symbol.id).map(|n| n.to_string()),
                    disabled,
                    score: 0,
                });
            }
        }
        for slot in 1..=9 {
            if let Some(symbol) = self.symbols.favourite(library, slot)
                && !rows
                    .iter()
                    .any(|r| r.target == Target::Symbol(symbol.id.clone()))
            {
                rows.push(Row {
                    target: Target::Symbol(symbol.id.clone()),
                    kind: Kind::Symbol,
                    label: symbol.name.clone(),
                    detail: symbol.category.clone(),
                    group: FAVOURITES_GROUP,
                    completion: None,
                    shortcut: Some(slot.to_string()),
                    disabled,
                    score: 0,
                });
            }
        }
        for symbol in library.favorites() {
            if !rows
                .iter()
                .any(|r| r.target == Target::Symbol(symbol.id.clone()))
            {
                rows.push(Row {
                    target: Target::Symbol(symbol.id.clone()),
                    kind: Kind::Symbol,
                    label: symbol.name.clone(),
                    detail: symbol.category.clone(),
                    group: FAVOURITES_GROUP,
                    completion: None,
                    shortcut: None,
                    disabled,
                    score: 0,
                });
            }
        }
        for id in self.symbols.recent() {
            if rows.iter().any(|r| r.target == Target::Symbol(id.clone())) {
                continue;
            }
            if let Some(symbol) = library.get(id) {
                rows.push(Row {
                    target: Target::Symbol(symbol.id.clone()),
                    kind: Kind::Symbol,
                    label: symbol.name.clone(),
                    detail: symbol.category.clone(),
                    group: RECENT_GROUP,
                    completion: None,
                    shortcut: None,
                    disabled,
                    score: 0,
                });
            }
        }
        rows
    }
}

/// `no K1`: a symbol alias and an existing device place a child symbol.
/// `no ` (an alias and a space) lists the devices it can belong to, so the
/// object can be picked instead of typed.
fn child_rows(
    project: &Project,
    sources: &Sources<'_>,
    query: &str,
    wants_next: bool,
    rows: &mut Vec<Row>,
) {
    let Some(library) = sources.library else {
        return;
    };
    let disabled = (!sources.context.has_page).then_some("No page is open");
    let mut push = |symbol: &novo_symbols::Symbol, device: DeviceId, score: i32| {
        let Some(d) = project.device(device) else {
            return;
        };
        rows.push(Row {
            target: Target::Child {
                symbol: symbol.id.clone(),
                device,
            },
            kind: Kind::Symbol,
            label: format!("{} of {}", symbol.name, d.tag),
            detail: d.description.clone(),
            group: "",
            completion: None,
            shortcut: None,
            disabled,
            score,
        });
    };
    if wants_next && let Some(symbol) = insert::mnemonic(library, query) {
        // Devices that already have a main function (a coil) first, in
        // natural tag order (-K2 before -K10): those are the ones contacts
        // belong to.
        let mut devices: Vec<_> = project
            .devices()
            .filter(|d| d.kind == novo_core::DeviceKind::General)
            .map(|d| {
                let has_main = project.cross_references(d.id).iter().any(|r| r.main);
                (!has_main, d.tag.to_string(), d.id)
            })
            .collect();
        devices.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| novo_core::natural_cmp(&a.1, &b.1))
                .then(a.2.cmp(&b.2))
        });
        for (n, (_, _, id)) in devices.into_iter().enumerate() {
            push(symbol, id, EXACT + 400 - i32::try_from(n).unwrap_or(0));
        }
        return;
    }
    for child in insert::child_queries(query) {
        let Some(symbol) = insert::mnemonic(library, child.text) else {
            continue;
        };
        let devices: Vec<DeviceId> = project
            .search(child.parent)
            .into_iter()
            .filter(|h| h.quality != Match::Contains)
            .filter_map(|h| match h.id {
                AnyId::Device(d) => Some((h.quality, d)),
                _ => None,
            })
            .map(|(_, d)| d)
            .collect();
        for (n, device) in devices.into_iter().enumerate() {
            push(symbol, device, EXACT + 500 - i32::try_from(n).unwrap_or(0));
        }
    }
}

/// The parts devices, terminals and cables carry, by maker, order number, type or
/// description: Enter goes to the first that carries the part, and the row names them all.
fn part_rows(project: &Project, query: &str, rows: &mut Vec<Row>) {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    // One letter would list every part.
    if words.iter().all(|w| w.chars().count() < 3) {
        return;
    }
    for part in project.parts() {
        let text = [
            part.manufacturer.as_str(),
            &part.order_number,
            &part.type_number,
            &part.description,
        ]
        .join(" ")
        .to_lowercase();
        if !words.iter().all(|w| text.contains(w.as_str())) {
            continue;
        }
        let devices = project
            .devices()
            .filter(|d| d.parts.contains(&part.id))
            .map(|d| (Target::Device(d.id), d.tag.to_string()));
        let terminals = project.devices().flat_map(|strip| {
            project
                .terminals_of_strip(strip.id)
                .into_iter()
                .filter(|t| novo_terminals::terminal_part(project, t.id) == Some(part.id))
                .map(|t| {
                    (
                        Target::Device(strip.id),
                        format!("{}:{}", strip.tag, t.name),
                    )
                })
        });
        let cables = project
            .cables()
            .filter(|c| c.part == Some(part.id))
            .map(|c| (Target::Cable(c.id), c.tag.to_string()));
        let carriers: Vec<(Target, String)> = devices.chain(terminals).chain(cables).collect();
        let Some((target, _)) = carriers.first() else {
            continue;
        };
        // Typed words that are only in the maker's name or the description (`contact` in
        // Phoenix Contact, `relay` in "Safety relay") do not ask for this part: it goes
        // below the symbols and commands they may name. A number asks for it.
        let numbers = format!("{} {}", part.order_number, part.type_number).to_lowercase();
        let by_number = words.iter().any(|w| numbers.contains(w.as_str()));
        let tags: Vec<&str> = carriers.iter().take(8).map(|c| c.1.as_str()).collect();
        let more = carriers.len().saturating_sub(tags.len());
        let more = if more > 0 {
            format!(" and {more} more")
        } else {
            String::new()
        };
        rows.push(Row {
            target: target.clone(),
            kind: Kind::Device,
            label: format!("{} {}", part.manufacturer, part.order_number),
            // The tags come first: the end of a long row is cut off.
            detail: join_detail(&format!("{}{more}", tags.join(" ")), &part.description),
            group: "",
            completion: None,
            shortcut: None,
            disabled: None,
            score: if by_number { 700 } else { 250 },
        });
    }
}

/// One row of the Preferences window: its label there, the section it is under and other
/// words people type for it.
struct Setting {
    name: &'static str,
    section: &'static str,
    words: &'static str,
}

const fn setting(name: &'static str, section: &'static str, words: &'static str) -> Setting {
    Setting {
        name,
        section,
        words,
    }
}

/// Name and section of every setting the palette lists, so the app can test
/// them against Preferences.
pub fn preference_settings() -> impl Iterator<Item = (&'static str, &'static str)> {
    SETTINGS.iter().map(|s| (s.name, s.section))
}

const SETTINGS: &[Setting] = &[
    setting(
        "Auto connections",
        "Connections",
        "autoconnect wire automatically",
    ),
    setting(
        "Moving a symbol",
        "Connections",
        "drag wires follow stretch",
    ),
    setting("Theme", "Appearance", "dark light mode colours colors"),
    setting("Contrast", "Appearance", "high accessibility"),
    setting("Density", "Appearance", "compact touch tablet"),
    setting("Menu names in the top bar", "Appearance", "hide show menu"),
    setting("Words on the tool dock", "Appearance", "labels icons"),
    setting("Schematic tools", "Appearance", "toolbar left bottom"),
    setting("Status bar", "Appearance", "hide show bottom line"),
    setting(
        "Interface size",
        "Appearance",
        "zoom scale text bigger smaller font",
    ),
    setting("Autosave every", "Saving", "interval recovery"),
    setting(
        "Contact table under a coil",
        "Cross references",
        "xref density",
    ),
    setting(
        "Part numbers on the drawing",
        "Cross references",
        "show hide maker type",
    ),
    setting(
        "Pin numbers on symbols",
        "Cross references",
        "terminal numbers show hide",
    ),
    setting("Spare contacts in the table", "Cross references", "unused"),
    setting(
        "Cross references on screen",
        "Cross references",
        "xref fade overlap hidden",
    ),
    setting("Company macro folder", "Macros", "shared team network"),
    setting("My symbol folder", "Symbols", "custom own symbols"),
    setting("Reduce motion", "Simulation", "animation calm"),
];

/// Preferences by the name of the setting (`autosave`, `dark`): Enter opens the window at its
/// section. Once one typed word has three letters or more, every typed word must begin a word of
/// the name or of its other words.
fn setting_rows(query: &str, rows: &mut Vec<Row>) {
    let typed: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    if typed.iter().all(|w| w.chars().count() < 3) {
        return;
    }
    let begins = |text: &str, word: &str| {
        text.to_lowercase()
            .split_whitespace()
            .any(|w| w.starts_with(word))
    };
    for s in SETTINGS {
        let all = format!("{} {}", s.name, s.words);
        if !typed.iter().all(|w| begins(&all, w)) {
            continue;
        }
        let by_name = typed.iter().all(|w| begins(s.name, w));
        rows.push(Row {
            target: Target::Run {
                command: "app.preferences",
                argument: s.section.to_owned(),
            },
            kind: Kind::Command,
            label: format!("Preferences: {}", s.name),
            detail: s.section.to_owned(),
            group: "",
            completion: None,
            shortcut: None,
            disabled: None,
            score: if by_name { 450 } else { 300 },
        });
    }
}

/// Devices, terminals and pages from novo-core's search. Exact tag hits
/// come first, each followed by every place the device is drawn.
fn project_rows(project: &Project, query: &str, rows: &mut Vec<Row>) {
    for (n, hit) in project.search(query).into_iter().enumerate() {
        let order = i32::try_from(n).unwrap_or(i32::MAX / 2);
        // A page is named by its title as much as by its number: the search reads
        // "1 Motor 1", which alone would rank a typed title below ready-made circuits.
        let by_title = match hit.id {
            AnyId::Page(p) => project.page(p).and_then(|page| {
                let (title, typed) = (page.title.to_lowercase(), query.trim().to_lowercase());
                if title == typed {
                    Some(Match::Exact)
                } else if title.starts_with(&typed) {
                    Some(Match::Prefix)
                } else {
                    None
                }
            }),
            _ => None,
        };
        let base = match by_title.unwrap_or(hit.quality) {
            Match::Exact => EXACT - order * 1_000,
            Match::Prefix => 2_000 - order,
            Match::Contains => 800 - order,
        };
        match hit.id {
            AnyId::Device(device_id) => {
                let Some(device) = project.device(device_id) else {
                    continue;
                };
                let places = locate::locations(project, device_id);
                let summary = places
                    .iter()
                    .map(locate::reference)
                    .collect::<Vec<_>>()
                    .join("  ");
                rows.push(Row {
                    target: Target::Device(device_id),
                    kind: Kind::Device,
                    label: device.tag.to_string(),
                    detail: join_detail(&device.description, &summary),
                    group: "",
                    completion: None,
                    shortcut: None,
                    disabled: None,
                    score: base,
                });
                if hit.quality == Match::Exact {
                    location_rows(project, device_id, &device.tag.to_string(), base, rows);
                }
            }
            AnyId::Terminal(terminal) => {
                let places: Vec<_> = project
                    .symbols_of_terminal(terminal)
                    .into_iter()
                    .filter_map(|s| Some((s.id, project.location_of(s.id)?)))
                    .collect();
                let Some(strip) = project.terminal(terminal).map(|t| t.strip) else {
                    continue;
                };
                for (i, (symbol, location)) in places.into_iter().enumerate() {
                    rows.push(Row {
                        target: Target::Location {
                            device: strip,
                            symbol,
                        },
                        kind: Kind::Location,
                        label: format!("{} /{location}", hit.text),
                        detail: "terminal".to_owned(),
                        group: "",
                        completion: None,
                        shortcut: None,
                        disabled: None,
                        score: base - i32::try_from(i).unwrap_or(0),
                    });
                }
            }
            AnyId::Page(page_id) => {
                let Some(page) = project.page(page_id) else {
                    continue;
                };
                rows.push(Row {
                    target: Target::Page(page_id),
                    kind: Kind::Page,
                    label: format!("Page {}", page.name),
                    detail: page.title.clone(),
                    group: "",
                    completion: None,
                    shortcut: None,
                    disabled: None,
                    score: base,
                });
            }
            AnyId::Cable(cable_id) => {
                let Some(cable) = project.cable(cable_id) else {
                    continue;
                };
                let used = cable.cores.iter().filter(|c| c.wire.is_some()).count();
                rows.push(Row {
                    target: Target::Cable(cable_id),
                    kind: Kind::Cable,
                    label: cable.tag.to_string(),
                    detail: join_detail(
                        &cable.description,
                        &format!("{used} of {} cores", cable.cores.len()),
                    ),
                    group: "",
                    completion: None,
                    shortcut: None,
                    disabled: None,
                    score: base,
                });
            }
            _ => {}
        }
    }
    wire_rows(project, query, rows);
}

/// The words that say a query is about lessons (`lesson wheel`).
const LESSON_WORDS: [&str; 4] = ["lesson", "learn", "les", "leren"];

/// Lessons by title, or by a topic word: `wheel`, `lesson wheel`, `les
/// klemmen`. With the word `lesson` the lessons come first; without it
/// they come after the commands and symbols that match as well.
/// The query starts with a lesson word (`lesson`, `learn`...).
fn asks_for_lesson(query: &str) -> bool {
    query
        .to_lowercase()
        .split_whitespace()
        .next()
        .is_some_and(|w| LESSON_WORDS.contains(&w))
}

/// The words of a text with punctuation read as a space, lower case:
/// `Hazardous areas: the zone` and `hazardous areas the zone` are the same.
fn plain_words(text: &str) -> String {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The query is the whole of `label`, punctuation and case aside.
fn names(query: &str, label: &str) -> bool {
    let q = plain_words(query);
    !q.is_empty() && q == plain_words(label)
}

/// The query is the whole of `label`, or at least its first three words.
fn opens_title(query: &str, label: &str) -> bool {
    let q = plain_words(query);
    names(query, label)
        || (q.split_whitespace().count() >= 3 && plain_words(label).starts_with(&format!("{q} ")))
}

fn lesson_rows(query: &str, lessons: &[LessonEntry], rows: &mut Vec<Row>) {
    let lower = plain_words(query);
    let mut words: Vec<&str> = lower.split_whitespace().collect();
    let explicit = words.first().is_some_and(|w| LESSON_WORDS.contains(w));
    if explicit {
        words.remove(0);
    }
    if words.is_empty() {
        return;
    }
    let text = words.join(" ");
    for lesson in lessons {
        let title = fuzzy::score(&text, &plain_words(&lesson.title))
            .filter(|s| *s >= RECENT_MIN_MATCH)
            .map(|s| s - 100);
        let by_words = words
            .iter()
            .all(|w| lesson.words.contains(w) || plain_words(&lesson.title).contains(w))
            .then_some(150);
        let Some(score) = title.or(by_words) else {
            continue;
        };
        rows.push(Row {
            target: Target::Lesson(lesson.id.clone()),
            kind: Kind::Lesson,
            label: lesson.title.clone(),
            detail: lesson.detail.clone(),
            group: "",
            completion: None,
            shortcut: None,
            disabled: None,
            score: if explicit { 50_000 + score } else { score },
        });
    }
}

/// Words that ask for a multi-position or custom terminal.
const BLOCK_WORDS: &[&str] = &[
    "terminal",
    "terminals",
    "klem",
    "klemmen",
    "comb",
    "bar",
    "chain",
    "stack",
    "stacked",
    "distribution",
    "block",
    "bridge",
    "bridged",
    "custom",
    "multi",
    "level",
    "potential",
    "verdeler",
    "klemmenblok",
];

/// The saved terminal blocks of the project by name and shape, and the row
/// that opens the configurator, for Q and Ctrl+K: `comb`, `distribution`,
/// `custom terminal`. The configurator row shows for a word that names a
/// terminal block; a saved block shows when the query is part of its name or
/// shape.
fn block_rows(query: &str, project: &Project, no_page: bool, rows: &mut Vec<Row>) {
    if !query.trim().is_empty() {
        rows.extend(terminal_block_rows(query, project, no_page));
    }
}

/// True for the symbol a saved terminal block is drawn as (`..._d<id>`):
/// the block's own row places it, so the symbol is not listed twice.
pub fn is_saved_block_symbol(id: &str) -> bool {
    id.starts_with("iec/terminals/block_")
        && id
            .rsplit_once("_d")
            .is_some_and(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The same rows, and with an empty query all of them: what the place
/// palette's Terminals folder lists first (the configurator row, then every
/// saved block).
pub fn terminal_block_rows(query: &str, project: &Project, no_page: bool) -> Vec<Row> {
    let mut rows = Vec::new();
    let lower = query.to_lowercase();
    let words: Vec<&str> = lower.split_whitespace().collect();
    let disabled = no_page.then_some("No page is open");
    if words.is_empty()
        || words.iter().all(|w| {
            BLOCK_WORDS
                .iter()
                .any(|b| b.starts_with(w) && w.chars().count() >= 3 || b == w)
        })
    {
        rows.push(Row {
            target: Target::Command("terminal.custom"),
            kind: Kind::Command,
            label: "Custom…".to_owned(),
            detail: "Bar, chain, comb or stack".to_owned(),
            group: "",
            completion: None,
            shortcut: None,
            disabled: None,
            score: 900,
        });
    }
    for def in project.block_defs() {
        let shape = match def.shape {
            novo_core::BlockShape::Bar => "bar",
            novo_core::BlockShape::Chain => "chain",
            novo_core::BlockShape::Comb => "comb distribution",
            novo_core::BlockShape::Stack => "stack levels",
        };
        let name = def.name.to_lowercase();
        let hay = format!("{name} {shape} terminal block");
        if !words.iter().all(|w| hay.contains(w)) {
            continue;
        }
        rows.push(Row {
            target: Target::Block(def.id),
            kind: Kind::Block,
            label: def.name.clone(),
            detail: block_detail(&def),
            group: "",
            completion: None,
            shortcut: None,
            disabled,
            score: if name.contains(&lower) { 1_200 } else { 850 },
        });
    }
    rows
}

/// `Comb, 7 outputs` or `Stack, 5 levels`: what a block row says.
pub fn block_detail(def: &novo_core::TerminalBlockDef) -> String {
    match def.shape {
        novo_core::BlockShape::Bar => {
            format!(
                "Bar, {} positions",
                def.levels.first().map_or(0, |l| l.outputs)
            )
        }
        novo_core::BlockShape::Chain => {
            format!(
                "Chain, {} clamps",
                def.levels.first().map_or(0, |l| l.outputs)
            )
        }
        novo_core::BlockShape::Comb => {
            format!(
                "Comb, {} outputs",
                def.levels.first().map_or(0, |l| l.outputs)
            )
        }
        novo_core::BlockShape::Stack => format!("Stack, {} levels", def.levels.len()),
    }
}

/// Macros by name, tag or a word of the description: `motor starter`,
/// `soft starter`, `reversing`. Every word of the query has to be found; a
/// whole name leads the commands and parts that merely contain the words.
fn macro_rows(query: &str, macros: &[MacroEntry], bonus: i32, rows: &mut Vec<Row>) {
    macro_run_rows(query, macros, bonus, rows);
    let lower = query.to_lowercase();
    let words: Vec<&str> = lower.split_whitespace().collect();
    if words.is_empty() || lower.chars().count() < 3 {
        return;
    }
    for m in macros {
        let name = m.name.to_lowercase();
        let by_name = fuzzy::score(&lower, &m.name)
            .filter(|s| *s >= RECENT_MIN_MATCH)
            .map(|s| s + bonus);
        let by_words = words
            .iter()
            .all(|w| m.words.contains(w) || name.contains(w))
            .then_some(bonus.max(100));
        let Some(score) = by_name.or(by_words) else {
            continue;
        };
        rows.push(Row {
            target: Target::Macro(m.name.clone()),
            kind: Kind::Macro,
            label: m.name.clone(),
            detail: m.detail.clone(),
            group: "",
            completion: None,
            shortcut: None,
            disabled: None,
            score,
        });
    }
}

/// The pieces of a typed macro line: the words that name the macro, how many
/// copies (`x3`, `3x`) and the values (`4kW`, `400V`, `32A`). Dutch words for
/// a circuit become the English word the macros carry (`voeding` is `supply`).
fn macro_spec(query: &str) -> Option<(String, usize, Vec<String>)> {
    let mut words = Vec::new();
    let mut values = Vec::new();
    let mut count = 1usize;
    for token in query.split_whitespace() {
        let lower = token.to_lowercase();
        let repeat = lower
            .strip_prefix(['x', '×'])
            .or_else(|| lower.strip_suffix(['x', '×']))
            .and_then(|n| n.parse::<usize>().ok());
        if let Some(n) = repeat {
            count = n.clamp(1, 50);
            continue;
        }
        let digits = lower
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == ',')
            .count();
        let unit = &lower[digits..];
        if digits > 0 && unit.len() <= 3 && unit.chars().all(char::is_alphabetic) {
            values.push(lower.replace(',', "."));
            continue;
        }
        words.push(
            match lower.as_str() {
                "voeding" => "supply",
                "motorstarter" => "motor starter",
                other => other,
            }
            .to_owned(),
        );
    }
    (!words.is_empty() && (count > 1 || !values.is_empty()))
        .then(|| (words.join(" "), count, values))
}

/// `dol 4kW x3`: a macro found by the words, with the typed values and copies.
fn macro_run_rows(query: &str, macros: &[MacroEntry], bonus: i32, rows: &mut Vec<Row>) {
    let Some((words, count, values)) = macro_spec(query) else {
        return;
    };
    let words: Vec<&str> = words.split_whitespace().collect();
    for m in macros {
        let name = m.name.to_lowercase();
        if !words
            .iter()
            .all(|w| m.words.contains(w) || name.contains(w))
        {
            continue;
        }
        let mut label = m.name.clone();
        if count > 1 {
            label.push_str(&format!(" ×{count}"));
        }
        for v in &values {
            label.push_str(&format!(", {v}"));
        }
        rows.push(Row {
            target: Target::MacroRun {
                name: m.name.clone(),
                count,
                values: values.clone(),
            },
            kind: Kind::Macro,
            label,
            detail: m.detail.clone(),
            group: "",
            completion: None,
            shortcut: None,
            disabled: None,
            // Above the plain macro and the command matches of the same words.
            // On a tie the plain starters go before the circuit library's
            // chapters, whose motor feeders leave the control to the user.
            score: bonus + 400 + i32::from(!m.folder.starts_with("Circuits")),
        });
    }
}

/// Commands of add-ons by label, keyword or add-on name. Only running add-ons are passed in, so
/// a disabled or removed add-on is never found.
fn addon_rows(query: &str, addons: &[AddonEntry], rows: &mut Vec<Row>) {
    let lower = query.to_lowercase();
    if lower.chars().count() < 2 {
        return;
    }
    for a in addons {
        let by_label = fuzzy::score(&lower, &a.label).filter(|s| *s >= RECENT_MIN_MATCH);
        let by_addon = fuzzy::score(&lower, &a.addon)
            .filter(|s| *s >= RECENT_MIN_MATCH)
            .map(|s| s - 100);
        let words: Vec<&str> = lower.split_whitespace().collect();
        let by_words = (!words.is_empty()
            && words.iter().all(|w| {
                a.words.contains(w)
                    || a.label.to_lowercase().contains(w)
                    || a.addon.to_lowercase().contains(w)
            }))
        .then_some(RECENT_MIN_MATCH);
        let Some(score) = by_label.or(by_addon).or(by_words) else {
            continue;
        };
        rows.push(addon_row(a, "", score));
    }
}

fn addon_row(a: &AddonEntry, group: &'static str, score: i32) -> Row {
    Row {
        target: Target::Addon(a.id.clone()),
        kind: Kind::Command,
        label: a.label.clone(),
        detail: if a.description.is_empty() {
            format!("Add-on: {}", a.addon)
        } else {
            format!("Add-on: {} · {}", a.addon, a.description)
        },
        group,
        completion: None,
        shortcut: None,
        disabled: None,
        score,
    }
}

/// Wires by number: `105` or `wire 105`. An exact number comes after an
/// exact page or device (a bare `12` opens page 12 first), unless the
/// query says `wire`.
fn wire_rows(project: &Project, query: &str, rows: &mut Vec<Row>) {
    let (named, text) = match wire_query(query) {
        Some(rest) => (true, rest),
        None => (false, query),
    };
    let wanted = text.to_lowercase();
    if wanted.is_empty() {
        return;
    }
    let mut hits: Vec<(Match, &novo_core::Wire)> = project
        .wires()
        .filter_map(|w| {
            let number = w.number.as_deref()?.to_lowercase();
            let quality = if number == wanted {
                Match::Exact
            } else if number.starts_with(&wanted) && (named || wanted.len() >= 2) {
                Match::Prefix
            } else {
                return None;
            };
            Some((quality, w))
        })
        .collect();
    hits.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| {
                novo_core::natural_cmp(
                    a.1.number.as_deref().unwrap_or_default(),
                    b.1.number.as_deref().unwrap_or_default(),
                )
            })
            .then(a.1.id.cmp(&b.1.id))
    });
    for (n, (quality, wire)) in hits.into_iter().take(12).enumerate() {
        let order = i32::try_from(n).unwrap_or(0);
        let base = match (quality, named) {
            (Match::Exact, true) => EXACT,
            (Match::Exact, false) => EXACT / 2,
            _ => 1_500,
        };
        let page = project
            .page(wire.page)
            .map_or(String::new(), |p| format!("page {}", p.name));
        let cable = project.core_of_wire(wire.id).and_then(|(c, core)| {
            let cable = project.cable(c)?;
            Some(format!(
                "{} core {}",
                cable.tag,
                cable.cores.get(core)?.name
            ))
        });
        rows.push(Row {
            target: Target::Wire(wire.id),
            kind: Kind::Wire,
            label: format!("Wire {}", wire.number.as_deref().unwrap_or_default()),
            detail: join_detail(&page, &cable.unwrap_or_default()),
            group: "",
            completion: None,
            shortcut: None,
            disabled: None,
            score: base - order,
        });
    }
}

/// Words that name a wire, in English and Dutch.
const WIRE_WORDS: [&str; 4] = ["wire", "draad", "wires", "net"];

/// What follows a wire word (`wire 105` gives `105`).
fn wire_query(query: &str) -> Option<&str> {
    let (word, rest) = query.split_once(char::is_whitespace)?;
    let rest = rest.trim();
    (WIRE_WORDS.iter().any(|w| w.eq_ignore_ascii_case(word)) && !rest.is_empty()).then_some(rest)
}

/// Words that name a page, in English and Dutch.
const PAGE_WORDS: [&str; 4] = ["page", "pagina", "blad", "sheet"];

/// Phrases that ask to be taken somewhere, in English and Dutch, before the
/// page word or name (`go to page 1a`, `open page 2`, `ga naar 3`).
const GO_PHRASES: [&str; 7] = ["go to", "goto", "jump to", "open", "show", "ga naar", "ga"];

/// What follows a page word (`page 2` gives `2`), if the query starts with
/// one, with a leading "go to" and the like allowed (`go to page 1a`, and
/// `go to 1a`, which names the page directly).
fn page_query(query: &str) -> Option<&str> {
    let lower = query.to_ascii_lowercase();
    let mut rest = query.trim();
    let mut asked = false;
    for phrase in GO_PHRASES {
        if let Some(after) = lower.strip_prefix(phrase)
            && after.starts_with(char::is_whitespace)
        {
            rest = query[phrase.len()..].trim();
            asked = true;
            break;
        }
    }
    match rest.split_once(char::is_whitespace) {
        Some((word, name))
            if PAGE_WORDS.iter().any(|w| w.eq_ignore_ascii_case(word))
                && !name.trim().is_empty() =>
        {
            Some(name.trim())
        }
        // "go to 1a": nothing but the page's name follows.
        _ if asked && !rest.is_empty() => Some(rest),
        _ => None,
    }
}

fn location_rows(project: &Project, device: DeviceId, tag: &str, base: i32, rows: &mut Vec<Row>) {
    for (i, place) in locate::locations(project, device).iter().enumerate() {
        let what = project
            .symbol(place.symbol)
            .map(|s| {
                s.symbol
                    .0
                    .rsplit('/')
                    .next()
                    .unwrap_or("")
                    .replace('_', " ")
            })
            .unwrap_or_default();
        rows.push(Row {
            target: Target::Location {
                device,
                symbol: place.symbol,
            },
            kind: Kind::Location,
            label: format!("{tag} {}", locate::reference(place)),
            detail: what,
            group: "",
            completion: None,
            shortcut: None,
            disabled: None,
            score: base - 1 - i32::try_from(i).unwrap_or(0),
        });
    }
}

/// Heading of the commands that have no menu row.
const KEYS_GROUP: &str = "Keys";

/// One row of the empty field, under the heading of its menu.
fn menu_row(
    rows: &mut Vec<Row>,
    info: &'static CommandInfo,
    menu: &'static str,
    submenu: &str,
    sources: &Sources<'_>,
) {
    if info.id == "tool.repeat" {
        return;
    }
    let mut row = command_row(info, sources, menu, 0);
    row.detail = submenu.to_owned();
    rows.push(row);
}

/// Where the command lives, as the menu path (`File › Library`; a command of
/// the Import or Export centre says `File › Import` or `File › Export`), or
/// the key-only note for a command with no menu row. The command field shows it
/// beside the label and matches it, so typing `library` lists what is in
/// that submenu.
pub fn where_it_lives(info: &CommandInfo) -> String {
    match menus::place(info) {
        Some(place) => match place.submenu {
            Some(sub) => format!("{} › {sub}", place.menu),
            None => place.menu.to_owned(),
        },
        None => match crate::centres::Centre::of(info.id) {
            Some(centre) => format!("File › {}", centre.title()),
            None => match crate::homes::drawer_of(info.id) {
                Some("view.terminals_drawer") => "Terminals drawer".to_owned(),
                Some(_) => "Cables drawer".to_owned(),
                None => match crate::homes::panel_of(info.id) {
                    Some(panel) => panel.to_owned(),
                    None if crate::homes::RELOCATED
                        .iter()
                        .any(|(id, home)| *id == info.id && matches!(home, Home::Rail)) =>
                    {
                        if info.id.starts_with("cabinet.") {
                            "Cabinet tools".to_owned()
                        } else if info.id.starts_with("view.3d") {
                            "3D tools".to_owned()
                        } else {
                            "Tool rail".to_owned()
                        }
                    }
                    None => "Keys".to_owned(),
                },
            },
        },
    }
}

fn command_row(
    info: &'static CommandInfo,
    sources: &Sources<'_>,
    group: &'static str,
    score: i32,
) -> Row {
    Row {
        target: Target::Command(info.id),
        kind: Kind::Command,
        label: info.label.to_owned(),
        detail: where_it_lives(info),
        group,
        completion: None,
        shortcut: sources.keymap.shortcut_text(info.id),
        disabled: commands::availability(info, &sources.context).err(),
        score,
    }
}

/// Every verb phrase of a command, English then Dutch.
fn verbs_of(info: &CommandInfo) -> impl Iterator<Item = &'static str> {
    let dutch = language::dutch(info.id).map_or(&[][..], |a| a.verbs);
    info.verbs.iter().chain(dutch).copied()
}

/// The verb phrase of `command` that starts `query` as whole words, and
/// what follows it. Verbs are ASCII, so folding ASCII case keeps the byte
/// offset valid in the typed text.
fn split_verb<'q>(info: &CommandInfo, query: &'q str) -> Option<(&'static str, &'q str)> {
    // The command's own name typed in full is the bare command, not its first
    // verb with the rest as the argument (`issue revision` is not a revision
    // whose description is "revision").
    if verbs_of(info).next().is_some() && query.trim().eq_ignore_ascii_case(info.label) {
        return verbs_of(info).next().map(|v| (v, ""));
    }
    verbs_of(info)
        .filter_map(|v| {
            let head = query.get(..v.len())?;
            let rest = &query[v.len()..];
            (head.eq_ignore_ascii_case(v) && rest.chars().next().is_none_or(char::is_whitespace))
                .then_some((v, rest.trim()))
        })
        .max_by_key(|(v, _)| v.len())
}

fn command_rows(
    query: &str,
    wants_next: bool,
    names_part: bool,
    sources: &Sources<'_>,
    rows: &mut Vec<Row>,
) {
    // The longest verb phrase typed wins: `accept all` is the accept-all
    // command, not `accept` with the argument `all`.
    let longest = COMMANDS
        .iter()
        .filter_map(|info| split_verb(info, query))
        .map(|(verb, _)| verb.len())
        .max();
    // When some command's label contains the typed word as a whole word, a
    // command that only lists it as a keyword ranks below all of those: the
    // word the user typed names the command that says it on its face
    // (`handover` is the handover package, not the commissioning report).
    // One word only: a phrase such as `bulk edit` is also what people call
    // commands that have other labels.
    let label_owns_word = query.chars().count() >= 3
        && !query.contains(char::is_whitespace)
        && COMMANDS.iter().any(|info| has_words(info.label, query));
    let only_label_with_phrase = if query.contains(char::is_whitespace) {
        // Nearly the whole label: at most one word more, the verb of `Add
        // filter fan` but not `Protective devices in the live view`.
        let words = query.split_whitespace().count();
        let mut named = COMMANDS.iter().filter(|info| {
            has_words(info.label, query) && info.label.split_whitespace().count() <= words + 1
        });
        match (named.next(), named.next()) {
            (Some(info), None) => Some(info.id),
            _ => None,
        }
    } else {
        None
    };
    // A query that is the start of a command's whole label names that
    // command: `import parts from a table` is the table importer, not the
    // `import parts` verb run on `from a table`.
    let lower_query = query.to_lowercase();
    let label_starts_query = COMMANDS
        .iter()
        .any(|info| info.label.to_lowercase().starts_with(&lower_query));
    for info in COMMANDS {
        // `cable` is what people call the "Draw cable" tool and `cables` what the "Cable list"
        // was called: both count as the command's name.
        if info.label.strip_prefix("Draw ") == Some(lower_query.as_str())
            || (info.id == "view.cables_drawer" && lower_query == "cables")
        {
            rows.push(command_row(info, sources, "", EXACT + 200));
            continue;
        }
        // A verb: bare it runs, with words after it it runs on them.
        if let Some((verb, argument)) = split_verb(info, query)
            && Some(verb.len()) == longest
            && (argument.is_empty() || !label_starts_query)
        {
            // A Dutch argument runs as its English chip (`pagina` is `page`).
            let argument = language::english_argument(argument);
            if argument.is_empty() {
                rows.push(command_row(info, sources, "", EXACT + 200));
            } else {
                rows.push(run_row(info, sources, argument, EXACT + 300));
            }
            // Chips: the arguments the command offers, matching what is typed.
            if argument.is_empty() && !wants_next {
                continue;
            }
            let typed = argument.to_lowercase();
            for (n, chip) in info.arguments.iter().enumerate() {
                let dutch = language::dutch_argument(chip).unwrap_or(chip);
                if (chip.starts_with(&typed) || dutch.starts_with(&typed)) && *chip != argument {
                    let score = EXACT + 250 - i32::try_from(n).unwrap_or(0);
                    rows.push(run_row(info, sources, chip, score));
                }
            }
            continue;
        }
        // The command id typed in full (`report.toc`) finds that command.
        if info.id.eq_ignore_ascii_case(query) {
            rows.push(command_row(info, sources, "", EXACT + 150));
            continue;
        }
        let full = format!("{} {}", where_it_lives(info), info.label);
        let dutch = language::dutch(info.id).map_or(&[][..], |a| a.words);
        // The label and the verbs rank at full strength; a keyword or a Dutch
        // word is a hint that finds the command but must not outrank a
        // symbol that is named by the same word (`overload` is the overload
        // relay, not the fault scenarios).
        let direct = [info.label].into_iter().chain(verbs_of(info));
        let hints = info.keywords.iter().copied().chain(dutch.iter().copied());
        // The label itself counts for more than a keyword or a Dutch
        // word: `ro` lists Rotate before the commands with a keyword
        // like `route`.
        let whole_word = query.len() >= 3 && has_words(info.label, query);
        // A label that begins with the typed word leads one that has it later
        // (`new` is New project before What's new).
        let starts = query.len() >= 3 && info.label.to_lowercase().starts_with(&lower_query);
        let by_label = fuzzy::score(query, info.label).map(|s| {
            s + LABEL_BONUS
                + if whole_word { WHOLE_WORD_BONUS } else { 0 }
                + if starts { LABEL_START_BONUS } else { 0 }
        });
        let by_hint = fuzzy::best_score(query, hints).map(|s| {
            let s = if names_part { s.min(KEYWORD_CAP) } else { s };
            if (label_owns_word && !whole_word)
                || (query.len() >= 3 && label_starts_query && !starts)
            {
                s.min(KEYWORD_BELOW_LABELS)
            } else {
                s
            }
        });
        let score = fuzzy::score(query, &full)
            .max(fuzzy::best_score(query, direct))
            .max(by_label)
            .max(by_hint);
        // A phrase that one label alone says leads the commands that only list
        // it as a keyword (`filter fan` is Add filter fan).
        let score = if only_label_with_phrase == Some(info.id) && whole_word {
            score.map(|s| s.max(EXACT + 1))
        } else {
            score
        };
        // A label that only begins with a longer word (`Pages and devices on
        // this net` for `page`) ranks below the commands that have the typed
        // word itself in their label (New page, Rename page).
        let score = score.map(|s| {
            if label_owns_word && !whole_word && starts && s > KEYWORD_BELOW_LABELS {
                s - PREFIX_ONLY_PENALTY
            } else {
                s
            }
        });
        if let Some(score) = score {
            let mut row = command_row(info, sources, "", score);
            // A verb that takes chips completes to itself first.
            if !info.arguments.is_empty() {
                row.completion = info.verbs.first().map(|v| format!("{v} "));
            }
            rows.push(row);
        }
    }
}

/// Whether `label` contains the words of `query`, whole and in that order
/// (`filter fan` is in "Add filter fan", not in "Cooling advice").
fn has_words(label: &str, query: &str) -> bool {
    let split = |s: &str| {
        s.split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(str::to_lowercase)
            .collect::<Vec<_>>()
    };
    let (label, query) = (split(label), split(query));
    !query.is_empty() && label.windows(query.len()).any(|w| w == query)
}

fn run_row(info: &'static CommandInfo, sources: &Sources<'_>, argument: &str, score: i32) -> Row {
    Row {
        target: Target::Run {
            command: info.id,
            argument: argument.to_owned(),
        },
        label: run_label(info.label, argument),
        ..command_row(info, sources, "", score)
    }
}

/// `Label: argument`, or the label alone when it already ends in the argument's words
/// ("Import DXF background" is not "Import DXF as background: background").
fn run_label(label: &str, argument: &str) -> String {
    let said = argument.trim().to_lowercase();
    if said.is_empty() || label.to_lowercase().ends_with(&format!(" {said}")) {
        label.to_owned()
    } else {
        format!("{label}: {argument}")
    }
}

fn join_detail(a: &str, b: &str) -> String {
    match (a.is_empty(), b.is_empty()) {
        (true, _) => b.to_owned(),
        (_, true) => a.to_owned(),
        _ => format!("{a}  {b}"),
    }
}

#[cfg(test)]
mod run_label_tests {
    use super::run_label;

    #[test]
    fn an_argument_the_label_already_ends_in_is_not_repeated() {
        assert_eq!(
            run_label("Import DXF as background", "background"),
            "Import DXF as background"
        );
        assert_eq!(run_label("Grid", "2.5"), "Grid: 2.5");
        assert_eq!(
            run_label("Add PLC card", "DI16 DQ8"),
            "Add PLC card: DI16 DQ8"
        );
    }
}

#[cfg(test)]
mod macro_run_order_tests {
    use super::*;

    #[test]
    fn a_typed_run_offers_the_starter_before_the_circuit_librarys_feeder() {
        let entry = |name: &str, folder: &str| MacroEntry {
            name: name.into(),
            folder: folder.into(),
            detail: String::new(),
            words: "motor dol contactor".into(),
        };
        let macros = [
            entry("Motor feeder DOL", "Circuits/2 Protection"),
            entry("Motor starter DOL", ""),
        ];
        let mut rows = Vec::new();
        macro_run_rows("dol 4kW x3", &macros, 0, &mut rows);
        rows.sort_by_key(|r| std::cmp::Reverse(r.score));
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].label, "Motor starter DOL ×3, 4kw");
    }
}
