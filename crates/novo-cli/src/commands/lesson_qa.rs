//! `kopercad-cli lesson qa <id>`: writes a QA scenario that walks a lesson by real input
//! (docs/learning/PIPELINE.md, lane P3).
//!
//! Each step's `solve` is turned into the keys and clicks a person would make: a command is its
//! key (or the command field), a placement is the place tool, the symbol's short name and a click on
//! the sheet, a wire is a drag or clicks between named pins. "Do it for me" is Skip: it runs
//! the solve inside the editor, which a learner's click does not, so a step real input cannot do
//! yet is the only place it appears, marked by a `note` and listed in the summary. A shot follows
//! every step and `check_layout` runs on it.
use std::fmt::Write as _;

use novo_learn::lesson::{Lesson, SolveOp, Step};
use novo_symbols::Library;
use novo_workflow::keymap::Keymap;

/// The steps "Do it for me" cannot do, one `lesson/step` a line. The app's test keeps it exact.
const STUCK: &str = include_str!("../../../../assets/lessons/do-it-for-me-stops.txt");

/// A generated scenario and what it could not do by real input.
pub(crate) struct Walk {
    pub text: String,
    /// Steps walked by real input (including reading steps and predictions).
    pub real: usize,
    /// One line per step or op the walk cannot do by real input.
    pub gaps: Vec<String>,
    /// How lines that ask for more than the walk does: the walk clicks what the solve ops say,
    /// so a hold or "a few more times" in the words is not walked.
    pub unwalked: Vec<String>,
}

/// What the walk knows between steps: a tool armed by an earlier step stays armed.
#[derive(Default)]
struct State {
    /// A symbol hangs on the pointer (the place tool was armed and nothing was placed yet).
    armed: bool,
    /// The wire tool is active.
    wiring: bool,
    /// The Cabinet is on screen (a device cannot be clicked there by its tag).
    cabinet: bool,
    /// The live view is on: a device's middle holds its switching badge there.
    live: bool,
    /// "Why?" is waiting for its click: that click asks, it does not operate.
    why: bool,
    /// The command field was opened and still waits: a device is picked by typing its tag.
    palette: bool,
    /// The Measure card is open in the live view.
    measuring: bool,
    /// The Defects card is open.
    defects_open: bool,
    /// This step framed the whole page (`view.fit`): a wire is then two clicks.
    fitted: bool,
    /// `ctrl+a` selected the text of the focused field, so typing replaces it.
    selected: bool,
}

/// A step's text, safe inside the scenario's double quotes.
fn quote(text: &str) -> String {
    let clean: String = text.chars().filter(|c| *c != '"').collect();
    format!("\"{}\"", clean.trim())
}

/// The key step for a command id, when the default keymap binds one.
fn key_of(command: &str) -> Option<String> {
    Keymap::workflow()
        .shortcut_text(command)
        .map(|t| t.to_ascii_lowercase().replace(' ', ""))
        // The QA key names that are not the lower-cased shortcut text.
        .map(|t| match t.as_str() {
            "pagedown" | "pgdn" => "PageDown".to_owned(),
            "pageup" | "pgup" => "PageUp".to_owned(),
            _ => t,
        })
        // A punctuation key (`?`) cannot be typed as a key name here: the command field does it.
        .filter(|t| t.chars().any(|c| c.is_ascii_alphanumeric()))
}

/// The short name the place tool matches exactly (`mcb`), or the symbol's name.
fn search_name(library: &Library, symbol: &str) -> String {
    library
        .get(symbol)
        .map(|s| s.aliases.first().cloned().unwrap_or_else(|| s.name.clone()))
        .unwrap_or_else(|| symbol.rsplit('/').next().unwrap_or(symbol).to_owned())
}

/// Appends the input lines of one op. `false` when real input cannot do it yet.
fn op_lines(
    lesson: &Lesson,
    op: &SolveOp,
    st: &mut State,
    library: &Library,
    out: &mut String,
) -> Result<(), String> {
    match op {
        SolveOp::Command(c) => {
            if c.command == "tool.place" {
                st.armed = true;
            }
            if c.command == "tool.connect" {
                st.wiring = true;
            }
            st.palette = c.command == "view.command_palette";
            if c.command == "sim.why" {
                st.live = true;
                st.why = true;
            }
            if c.command == "sim.live" {
                st.live = !st.live;
            }
            if c.command == "view.fit" {
                st.fitted = true;
            }
            match c.command.as_str() {
                // The command opens the Defects card, and a second run closes it again.
                "sim.defects" => st.defects_open = !st.defects_open,
                "view.cabinet" => st.cabinet = true,
                "view.schematic" | "view.3d" => st.cabinet = false,
                _ => {}
            }
            let verb = novo_workflow::commands::get(&c.command)
                .and_then(|i| i.verbs.first().copied())
                .filter(|_| c.arg.is_some());
            if let (Some(verb), Some(arg)) = (verb, &c.arg) {
                // A command line verb takes its argument in the same line: `add card DI8 @RIO1`.
                let _ = writeln!(
                    out,
                    "key ctrl+k\nwait 4\ntext {}\nwait 6\nkey Enter\nwait 6",
                    quote(&format!("{verb} {arg}"))
                );
                // An empty value leaves the prompt open: the learner presses its Set button.
                if c.command == "wires.set_number" && arg.is_empty() {
                    let _ = writeln!(out, "click_text \"Set\" Button\nwait 8");
                }
                return Ok(());
            } else if let Some(key) = key_of(&c.command) {
                let _ = writeln!(out, "key {key}");
            } else {
                // No key: through the command field, by the command's label.
                let label = novo_workflow::commands::get(&c.command)
                    .map(|i| i.label)
                    .ok_or_else(|| format!("unknown command {}", c.command))?;
                let _ = writeln!(
                    out,
                    "key ctrl+k\nwait 4\ntext {}\nwait 6\nkey Enter",
                    quote(label)
                );
            }
            if let Some(arg) = &c.arg {
                let _ = writeln!(out, "wait 4\ntext {}", quote(arg));
            }
            let _ = writeln!(out, "wait 6");
        }
        SolveOp::Key(k) => match k.hold {
            // A hold is measured on the wall clock, so wait in seconds, not frames. The wheel a hold
            // of the place key opens stays up until Esc, as the lesson says.
            Some(secs) => {
                let key = k.key.to_ascii_lowercase();
                let _ = writeln!(
                    out,
                    "key_down {key}\nwait_s {}\nkey_up {key}\nwait 6",
                    (secs + 0.5).ceil() as u32
                );
                if k.key.eq_ignore_ascii_case("q") {
                    st.armed = false;
                    let _ = writeln!(out, "key Escape\nwait 6");
                }
            }
            None => {
                if k.key.eq_ignore_ascii_case("enter") && st.armed {
                    // Enter takes the first match; the symbol is on the pointer afterwards.
                }
                if k.key.eq_ignore_ascii_case("escape") {
                    st.armed = false;
                    st.wiring = false;
                }
                st.selected = k.key.eq_ignore_ascii_case("ctrl+a");
                let _ = writeln!(out, "key {}\nwait 6", k.key);
            }
        },
        SolveOp::Place(p) => {
            let a = &p.place;
            if a.parent.is_some() {
                return Err("a contact image placed from a coil".into());
            }
            if !st.armed {
                let name = search_name(library, &a.symbol);
                let q = key_of("tool.place").ok_or("the place tool has no key")?;
                let _ = writeln!(
                    out,
                    "key {q}\nwait 4\ntext {}\nwait 6\nkey Enter\nwait 6",
                    quote(&name)
                );
            }
            for _ in 0..a.turns {
                let _ = writeln!(out, "key r\nwait 4");
            }
            let _ = writeln!(out, "click_sheet {} {}\nwait 8", a.x, a.y);
            let _ = writeln!(out, "key Escape\nwait 6");
            st.armed = false;
        }
        SolveOp::Wire(w) => {
            let [a, b] = &w.wire;
            if st.fitted && !st.wiring && w.via.is_empty() {
                // After `view.fit` a drag between two close pins does not draw; two clicks do.
                let _ = writeln!(out, "click_pin {a}\nwait 6\nclick_pin {b}\nwait 8");
            } else if st.wiring || !w.via.is_empty() {
                if !st.wiring {
                    let key = key_of("tool.connect").ok_or("the connect tool has no key")?;
                    let _ = writeln!(out, "key {key}\nwait 6");
                }
                let _ = writeln!(out, "click_pin {a}\nwait 6");
                for v in &w.via {
                    let _ = writeln!(out, "click_sheet {} {}\nwait 6", v[0], v[1]);
                }
                let _ = writeln!(out, "click_pin {b}\nwait 8");
                if !st.wiring {
                    let _ = writeln!(out, "key Escape\nwait 6");
                }
            } else {
                let _ = writeln!(out, "drag_pin {a} {b} 12\nwait 8");
            }
        }
        SolveOp::Select(s) => {
            if let Some((a, b)) = s.select.split_once('~') {
                let shift = if s.add { " shift" } else { "" };
                let _ = writeln!(out, "click_wire {} {}{shift}\nwait 8", a.trim(), b.trim());
                return Ok(());
            }
            let target = if s.select.contains(':') {
                "click_pin"
            } else {
                "click_device"
            };
            if s.select.is_empty() {
                return Err("clicking on empty sheet".into());
            }
            if st.cabinet && !s.select.contains(':') {
                return Err("a click on a device in the Cabinet".into());
            }
            // In the live view a person selects a device by its tag, a click on its middle
            // would switch it.
            if st.palette && !s.add && !s.select.contains(':') {
                st.palette = false;
                let _ = writeln!(out, "text {}\nwait 6\nkey Enter\nwait 8", quote(&s.select));
                return Ok(());
            }
            // While "Why?" waits for its click, the click on the device itself is what asks.
            if st.why && !s.add && !s.select.contains(':') {
                st.why = false;
            } else if st.live && !st.cabinet && !s.select.contains(':') && !s.add {
                let _ = writeln!(out, "click_tag {} 8\nwait 6", s.select);
                return Ok(());
            }
            let _ = writeln!(
                out,
                "{target} {}{}\nwait 6",
                s.select,
                if s.add { " shift" } else { "" }
            );
        }
        SolveOp::Choose(_) => {} // handled with the step's prediction
        // A jump to a page by name: the command palette finds the page by its name.
        SolveOp::Page(p) => {
            let _ = writeln!(
                out,
                "key ctrl+k\nwait 4\ntext {}\nwait 6\nkey Enter\nwait 10",
                quote(&p.page)
            );
        }
        SolveOp::ListRow(l) if !l.list_row.right && l.list_row.choose.is_none() => {
            let _ = writeln!(
                out,
                "click_row {} {}\nwait 10",
                l.list_row.list,
                quote(&l.list_row.row)
            );
        }
        SolveOp::UiClick(u) => {
            // A pinned Navigator (a wide window) has no toggle: nothing to press then.
            let skip = if u.ui_click == "outline.toggle" {
                "try "
            } else {
                ""
            };
            let _ = writeln!(out, "{skip}click_anchor {}\nwait 10", u.ui_click);
        }
        // Typing into a field is real input once `ctrl+a` has selected what is in it; typing into
        // whatever has focus stays a step the walk cannot prove.
        SolveOp::TypeText(t) if st.selected => {
            st.selected = false;
            let _ = writeln!(out, "text {}\nwait 6", quote(&t.type_text));
        }
        // A typed box of the window: click it by its anchor, replace what it holds, press Enter.
        SolveOp::SetProjectField(f) if typed_project_field(&f.set_project_field.name) => {
            let a = &f.set_project_field;
            let anchor = a.name.replacen("plant.", "electrical.", 1);
            let _ = writeln!(
                out,
                "click_anchor {anchor}\nwait 8\nkey ctrl+a\ntext {}\nwait 4\nkey Enter\nwait 8",
                quote(a.value.trim())
            );
        }
        // The window's own drop-down: open it by its anchor, then click the entry by its text.
        SolveOp::SetProjectField(f)
            if !f.set_project_field.value.trim().is_empty()
                && f.set_project_field.name != "plant.ip_min" =>
        {
            let a = &f.set_project_field;
            let anchor = a.name.replacen("plant.", "electrical.", 1);
            // "IT" is also part of other labels on the screen: name the list entry's role.
            let role = if a.value.trim() == "IT" {
                " Button"
            } else {
                ""
            };
            let _ = writeln!(
                out,
                "click_anchor {anchor}\nwait 8\nclick_text {}{role}\nwait 10",
                quote(a.value.trim())
            );
        }
        SolveOp::FeedRow(f) => {
            let a = &f.feed_row;
            if !st.armed {
                let name = search_name(library, "iec/connectivity/potential_feed");
                let q = key_of("tool.place").ok_or("the place tool has no key")?;
                let _ = writeln!(
                    out,
                    "key {q}\nwait 4\ntext {}\nwait 6\nkey Enter\nwait 6",
                    quote(&name)
                );
            }
            // One feed per pitch of 8 mm, the row follows the pointer a little past the last one.
            let to = a.x + 8.0 * (a.names.len().saturating_sub(1)) as f64 + 1.0;
            let _ = writeln!(
                out,
                "drag_sheet {} {} {} {} 12\nwait 8\nkey Escape\nwait 6",
                a.x, a.y, to, a.y
            );
            st.armed = false;
        }
        SolveOp::LivePole(p) => {
            let dev = &p.live_pole.device;
            // A pushbutton is held (momentary), a contactor or breaker is clicked.
            // Shift+click latches it, as the lesson tells the learner to.
            let momentary = dev.trim_start_matches('-').starts_with('S') && !p.live_pole.shift;
            if momentary {
                let _ = writeln!(out, "hold_device {dev}\nwait 12");
            } else {
                let _ = writeln!(
                    out,
                    "click_badge {dev}{}\nwait 8",
                    if p.live_pole.shift { " shift" } else { "" }
                );
            }
        }
        SolveOp::LiveCoil(c) => {
            let _ = writeln!(
                out,
                "click_badge {} {}\nwait 8",
                c.live_coil.device,
                if c.live_coil.output { "output" } else { "coil" }
            );
        }
        SolveOp::Measure(m) => {
            let a = &m.measure;
            if !st.measuring {
                let _ = writeln!(out, "click_anchor live.measure\nwait 10");
                st.measuring = true;
            }
            let kind = novo_learn::lesson::measure_kind(&a.kind).unwrap_or("voltage");
            let _ = writeln!(out, "click_anchor live.measure.{kind}\nwait 8");
            for pin in a.between.iter().chain(a.at.iter()) {
                let _ = writeln!(out, "click_pin {pin}\nwait 8");
            }
        }
        SolveOp::Supply(o) => {
            // One button toggles the supply, which every lesson starts with on.
            let _ = writeln!(
                out,
                "# supply {}\nclick_anchor live.supply\nwait 8",
                if o.supply_off { "off" } else { "on" }
            );
        }
        SolveOp::Proving(_) => {
            if !st.measuring {
                let _ = writeln!(out, "click_anchor live.measure\nwait 10");
                st.measuring = true;
            }
            let _ = writeln!(out, "click_anchor live.measure.proving\nwait 8");
        }
        SolveOp::MarkLogRow(m) => {
            let a = &m.mark_log_row;
            let log = lesson.logs.iter().find(|l| l.id == a.log);
            let row = log.and_then(|l| {
                l.rows
                    .iter()
                    .enumerate()
                    .find(|(i, r)| r.key(*i) == a.row)
                    .map(|(_, r)| r)
            });
            let row = row.ok_or_else(|| format!("no log row {}/{}", a.log, a.row))?;
            let _ = writeln!(
                out,
                "click_text {}\nwait 8",
                quote(row.text(novo_learn::Lang::En))
            );
        }
        SolveOp::Fault(f) => {
            use novo_sim::inject::DefectKind as K;
            let spec = &f.fault;
            let kind = match spec.defect.as_str() {
                "contact_welded" => K::ContactWelded,
                "contact_stuck_open" => K::ContactStuckOpen,
                "tripped" => K::Tripped,
                "coil_open" => K::CoilOpen,
                "coil_stuck_on" => K::CoilStuckOn,
                "conductor_open" => K::ConductorOpen,
                "earth_fault" => K::EarthFault,
                "wire_broken" => K::WireBroken,
                "phase_lost" => K::PhaseLost,
                "phases_swapped" => K::PhasesSwapped,
                "short_to" => K::ShortTo,
                other => return Err(format!("injecting `{other}` through the Defects card")),
            };
            if spec.pin.is_some() || spec.mirror {
                return Err(
                    "a fault on one pin or with mirror contacts through the Defects card".into(),
                );
            }
            if !st.defects_open {
                let _ = writeln!(
                    out,
                    "key ctrl+k\nwait 4\ntext \"defects\"\nwait 6\nkey Enter\nwait 10"
                );
                st.defects_open = true;
            }
            // A dropdown of the card: open it by its anchor, then click the entry by its text.
            let choose = |out: &mut String, anchor: &str, entry: &str| {
                let _ = writeln!(out, "pick_entry {anchor} {}", quote(entry));
            };
            choose(out, "defects.kind", kind.label());
            let need = |v: &Option<String>, what: &str| {
                v.clone()
                    .ok_or_else(|| format!("fault `{}` needs `{what}`", spec.defect))
            };
            match kind {
                K::ContactWelded
                | K::ContactStuckOpen
                | K::Tripped
                | K::CoilOpen
                | K::CoilStuckOn => choose(out, "defects.device", &need(&spec.device, "device")?),
                K::ConductorOpen | K::EarthFault | K::ShortTo => {
                    let at = need(&spec.at, "at")?;
                    let (dev, pin) = at.rsplit_once(':').unwrap_or((at.as_str(), ""));
                    choose(out, "defects.pin_device", dev);
                    if !pin.is_empty() {
                        choose(out, "defects.pin", pin);
                    }
                    if kind == K::ShortTo {
                        choose(out, "defects.touches", &need(&spec.potential, "potential")?);
                    }
                }
                K::WireBroken => choose(out, "defects.wire", &need(&spec.number, "number")?),
                _ => choose(out, "defects.supply", &need(&spec.potential, "potential")?),
            }
            let _ = writeln!(out, "click_anchor defects.inject\nwait 12");
        }
        SolveOp::Repair(r) => {
            if !st.defects_open {
                let _ = writeln!(
                    out,
                    "key ctrl+k\nwait 4\ntext \"defects\"\nwait 6\nkey Enter\nwait 10"
                );
                st.defects_open = true;
            }
            let masked = lesson.steps.iter().any(|s| !s.plant.is_empty());
            // One repair replaces the device with all its hidden faults, so a learner presses once
            // for each faulty device ("*" means every one).
            let mut devices: Vec<String> = lesson
                .steps
                .iter()
                .flat_map(|s| &s.plant)
                .filter_map(|f| f.device.as_deref().or(f.at.as_deref()))
                .map(|d| d.split(':').next().unwrap_or(d).to_owned())
                .filter(|d| r.repair == "*" || *d == r.repair)
                .collect();
            let mut named = std::collections::BTreeSet::new();
            devices.retain(|d| named.insert(d.clone()));
            if devices.is_empty() && r.repair != "*" {
                devices.push(r.repair.clone());
            }
            if devices.is_empty() {
                return Err("repairing every fault at once".into());
            }
            if masked {
                for device in &devices {
                    let _ = writeln!(
                        out,
                        "try scroll_text \"Defects and walk-throughs\" 800\nwait 4\ntry scroll_text \"Defects and walk-throughs\" -120\nwait 6\nclick_anchor defects.guess\nwait 8\nkey ctrl+a\ntext {}\nwait 8\nclick_anchor defects.repair_device\nwait 10",
                        quote(device)
                    );
                }
            } else {
                let _ = writeln!(out, "click_anchor defects.repair\nwait 10");
            }
        }
        SolveOp::ListRow(l) => {
            let a = &l.list_row;
            // A Navigator row: where the flyout is closed the toggle opens it (a pinned one has no
            // toggle), and a row clicked once closes the flyout again, so the second try finds nothing.
            let navigator = a.list == "outline.rows" || a.list == "outline.pages";
            if a.right {
                if navigator {
                    let _ = writeln!(out, "try click_anchor outline.toggle\nwait 8");
                }
                // By its list, not by its words: the card quotes the same words (B5-76).
                if navigator {
                    let _ = writeln!(out, "click_text {} right\nwait 8", quote(&a.row));
                } else {
                    let _ = writeln!(out, "click_row {} {} right\nwait 8", a.list, quote(&a.row));
                }
                if let Some(entry) = &a.choose {
                    let _ = writeln!(out, "click_text {}\nwait 8", quote(entry));
                }
            } else {
                let _ = writeln!(out, "try click_text {}\nwait 8", quote(&a.row));
                if navigator {
                    let _ = writeln!(
                        out,
                        "try click_anchor outline.toggle\nwait 8\ntry click_text {}\nwait 8",
                        quote(&a.row)
                    );
                }
            }
        }
        SolveOp::LiveProcess(p) => {
            // A walk's frame is a twentieth of a second, and the lesson has set the window to 10×.
            let frames = (p.live_process * 2.0).ceil() as usize;
            for part in (0..frames).step_by(600) {
                let _ = writeln!(out, "wait {}", (frames - part).min(600));
            }
        }
        SolveOp::TypeText(t) => {
            let _ = writeln!(out, "text {}\nwait 6", quote(&t.type_text));
        }
        other => return Err(op_name(other).to_owned()),
    }
    Ok(())
}

fn op_name(op: &SolveOp) -> &'static str {
    match op {
        SolveOp::Tee(_) => "a tee onto a wire",
        SolveOp::Cable(_) => "a cable over wires",
        SolveOp::IssueRevision(_) => "issuing a revision",
        SolveOp::AssignPart(_) => "assigning a part",
        SolveOp::SetPotential(_) => "the feed's right-click chip",
        SolveOp::SetSafety(_) => "a value in the Safety functions window",
        SolveOp::TypeText(_) => "typing into the focused field",
        SolveOp::ShowWhere(_) => "a right-click on the feed, Show where it goes",
        SolveOp::Rename(_) => "a rename",
        SolveOp::Options(_) => "the Project options window",
        SolveOp::SetProperty(_) => "typing a device property in the Inspector",
        SolveOp::SetWire(_) => "typing a wire value in the Wire panel",
        SolveOp::SetProjectField(_) => "typing or clearing a project field",
        SolveOp::ListRow(_) => "a click on a list row",
        SolveOp::CabinetPlace(_) | SolveOp::CabinetRotate(_) | SolveOp::CabinetRemove(_) => {
            "a Cabinet edit"
        }
        SolveOp::Cabinet(_) => "Place all on the plate",
        _ => "an op",
    }
}

/// The project fields that are typed into a box of the Electrical inputs window.
fn typed_project_field(name: &str) -> bool {
    matches!(
        name,
        "plant.earth_electrode_ohm" | "plant.it_first_fault_ma"
    )
}

/// The scenario text for a lesson, with what it could not do by real input.
pub(crate) fn walk(lesson: &Lesson, library: &Library) -> Walk {
    let mut text = String::new();
    let mut gaps = Vec::new();
    let mut real = 0;
    // Whether the card went to this step by itself, and not through a Next.
    let _ = writeln!(
        text,
        "@title Lesson walk by real input: {} ({})\n@area Learn\n# Generated by `kopercad-cli lesson qa {}`. \"Do it for me\" is Skip: only steps marked NOT BY REAL INPUT use it.",
        lesson.title, lesson.id, lesson.id
    );
    if lesson.status == novo_learn::Status::Draft {
        // Ctrl+K and the lists hide draft lessons: tick Show draft lessons in All lessons, click the
        // search field, type the title and start the one row the search leaves. The page has a Start
        // of its own above the list (the next lesson), so the row's Start is the second one.
        let _ = writeln!(
            text,
            "click_text \"Learn…\"\nwait 15\nclick_text \"All lessons\"\nwait 10\nclick_text \"Show draft lessons\"\nwait 4\nclick_text \"\" TextInput\ntext {}\nwait 8\nclick_text Start #2\nwait 40",
            quote(&lesson.title)
        );
    } else {
        let _ = writeln!(
            text,
            "key ctrl+k\nwait 4\ntext {}\nwait 6\nkey Enter\nwait 40",
            quote(&lesson.title)
        );
    }
    let mut st = State::default();
    for (n, step) in lesson.steps.iter().enumerate() {
        let n = n + 1;
        let _ = writeln!(text, "note step {n} {}", step.id);
        let _ = writeln!(
            text,
            "expect {}\nshot {n:02}-{}-card",
            quote(&step.title),
            step.id
        );
        let mut body = String::new();
        let mut walked = true;
        if let Some(p) = &step.predict
            && let Some(option) = p.options.get(p.answer)
        {
            // The role: an option's words are often also in a window the lesson opened.
            let _ = writeln!(body, "click_text {} Button\nwait 8", quote(option));
        }
        // A reading step (nothing to tick) with a `manual` note is still read and moved on with Next.
        if let Some(why) = step
            .manual
            .as_ref()
            // A quiz is answered by clicking its option, whatever the replay cannot do.
            .filter(|_| step.expect.is_some() && step.predict.is_none())
        {
            gaps.push(format!("step {n} {}: manual ({why})", step.id));
            walked = false;
            st = State {
                cabinet: st.cabinet,
                ..State::default()
            };
        } else {
            for op in &step.solve {
                if let Err(why) = op_lines(lesson, op, &mut st, library, &mut body) {
                    gaps.push(format!("step {n} {}: {why}", step.id));
                    walked = false;
                    // "Do it for me" leaves no tool in hand.
                    st = State {
                        cabinet: st.cabinet,
                        ..State::default()
                    };
                }
            }
        }
        // A step the replay cannot run but whose first `how` line is "Press Ctrl+K, type X and press
        // Enter" is walked by exactly that: the palette is real input.
        if !walked
            && let Some(first) = step.how.first()
            && first.contains("{key:view.command_palette}, type **")
            && let Some(typed) = first
                .split("type **")
                .nth(1)
                .and_then(|r| r.split("**").next())
            && step.manual.is_some()
            && step.expect.is_some()
        {
            let _ = writeln!(
                body,
                "key ctrl+k\nwait 4\ntext {}\nwait 6\nkey Enter\nwait 8",
                quote(typed)
            );
            if first.contains("then Enter again") {
                let _ = writeln!(body, "key Enter\nwait 8");
            }
            walked = true;
            gaps.pop();
        }
        if !walked {
            let _ = writeln!(
                text,
                "note NOT BY REAL INPUT: see the summary of `lesson qa`"
            );
            // Said in the scenario and the summary: this step is Skip, not real input. It is only here so the steps after it find their parts.
            // A step with no solve ops has no "Do it for me"; its button is "Skip step".
            let button = if step.solve.is_empty() {
                "Skip step"
            } else {
                "Do it for me"
            };
            // The card ignores this button for 0.8 s after it changes step, so that a click aimed at
            // Next does not skip the new one.
            let _ = writeln!(text, "wait_s 1\ntry click_text \"{button}\"\nwait 25");
            if !step.solve.is_empty() {
                // "Do it for me" never skips on its own: at a step it cannot do it stays and
                // says so. A listed one is skipped by hand; any other fails the walk.
                let listed = format!("{}/{}", lesson.id, step.id);
                let _ = if STUCK.lines().any(|l| l == listed) {
                    writeln!(text, "try click_text \"Skip step\"\nwait 25")
                } else {
                    writeln!(text, "expect_not \"I can't do this step for you\"")
                };
            }
        } else {
            real += 1;
            text.push_str(&body);
            let _ = writeln!(text, "wait 12");
        }
        let _ = writeln!(text, "shot {n:02}-{}-after\ncheck_layout", step.id);
        // A window the step opened and its text closes with Esc ("Close (Esc)", a key chip).
        if walked && closes_with_escape(step) {
            // Twice: the first Esc leaves a focused filter field, the second closes the window.
            // A docked pane (Keyboard shortcuts) ignores Esc while its filter has the keyboard: its own
            // Close pane button is the click a person then makes. Nothing matches when it closed.
            let _ = writeln!(
                text,
                "key Escape\nwait 8\nkey Escape\nwait 8\ntry click_text \"Close pane\"\nwait 8"
            );
        }
        // Every step waits for Next, ticked or not.
        if walked {
            let _ = writeln!(text, "try click_text \"Next\"\nwait 12");
        }
        st.armed = st.armed && step_leaves_armed(step);
        st.fitted = false;
    }
    let _ = writeln!(text, "shot 99-finished\ncheck_layout");
    // At 1366 wide the lesson card, which a lesson step keeps tall, leaves the Defects card too
    // little room for its Inject form to be reached by a click, so a walk that fills it in runs at
    // the large size only (a person scrolls the card there).
    if text.contains("click_anchor defects.inject") {
        text = text.replacen("@area Learn\n", "@area Learn\n@sizes 1920x1080\n", 1);
    }
    Walk {
        unwalked: unwalked_how(lesson),
        text,
        real,
        gaps,
    }
}

/// Whether the step's instructions end with Esc closing a window or sheet it opened.
fn unwalked_how(lesson: &Lesson) -> Vec<String> {
    let mut found = Vec::new();
    for (n, step) in lesson.steps.iter().enumerate() {
        // A live push on a pushbutton is already walked as a hold, and a latch is Shift+click.
        let holds = step.solve.iter().any(|op| match op {
            SolveOp::Key(k) => k.hold.is_some(),
            SolveOp::LivePole(p) => p.live_pole.device.trim_start_matches('-').starts_with('S'),
            _ => false,
        });
        for line in &step.how {
            // Holding Shift or Ctrl while clicking is in the solve ops as an added selection.
            let low = line.to_lowercase().replace("**", "");
            let low = ["hold shift", "hold ctrl", "not hold", "no need to hold"]
                .iter()
                .fold(low, |l, p| l.replace(p, ""));
            let hold = !holds
                && low
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|w| w == "hold" || w == "holding");
            let repeat = ["more times", "a few times", "again and again"]
                .iter()
                .any(|p| low.contains(p));
            if hold || repeat {
                let what = if hold { "hold" } else { "repeat" };
                found.push(format!("step {} {}: {what}: {line}", n + 1, step.id));
            }
        }
    }
    found
}

fn closes_with_escape(step: &Step) -> bool {
    step.how.iter().any(|l| {
        l.contains("(Esc)") || l.contains("{key:edit.escape}") && l.to_lowercase().contains("close")
    })
}

/// Whether a tool armed in this step is still armed for the next one.
fn step_leaves_armed(step: &Step) -> bool {
    step.solve.iter().all(|op| !matches!(op, SolveOp::Place(_)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_learn::lesson::Lesson;

    fn lesson(steps: &str) -> Lesson {
        let head = "format = 1\nid = \"t\"\nversion = 1\ntitle = \"T\"\nsummary = \"s\"\ntrack = \"start\"\nproject = \"project.json\"\n";
        Lesson::parse(&format!("{head}{steps}")).expect("parses")
    }

    #[test]
    fn a_prediction_is_answered_on_its_button_not_on_the_same_words_elsewhere() {
        let l = lesson(
            "[[step]]\nid = \"a\"\ntitle = \"Guess\"\ntext = \"x\"\nexpect = { predicted = true }\nsolve = [ { choose = 1 } ]\n[step.predict]\noptions = [\"%IW3\", \"%IW4\"]\nanswer = 1\nwhy = \"w\"\n",
        );
        let w = walk(&l, Library::shared(novo_symbols::Pack::Iec)).text;
        assert!(w.contains("click_text \"%IW4\" Button"), "{w}");
    }

    /// Every checked-in generated walk is what the generator writes today: change a lesson and the
    /// walk is stale until `scripts/walks.sh` is run.
    #[test]
    fn the_generated_walks_in_the_repository_are_current() {
        use novo_learn::catalog::{self, Catalog};
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (files, _) = catalog::read_dir(&root.join("assets/lessons")).expect("lessons");
        let cat = Catalog::from_files(&files);
        let mut seen = 0;
        let mut stale = Vec::new();
        for e in std::fs::read_dir(root.join("qa/scenarios"))
            .expect("scenarios")
            .flatten()
        {
            let name = e.file_name().to_string_lossy().into_owned();
            let Some(id) = name
                .strip_suffix(".qa")
                .and_then(|n| n.split_once("-lesson-"))
                .map(|(_, id)| id.to_owned())
            else {
                continue;
            };
            let text = std::fs::read_to_string(e.path()).expect("read");
            if !text.contains("Generated by `kopercad-cli lesson qa") {
                continue;
            }
            let lesson = cat
                .get(&id)
                .unwrap_or_else(|| panic!("{name}: no lesson {id}"));
            let want = walk(&lesson.lesson, Library::shared(novo_symbols::Pack::Iec)).text;
            if text != want {
                stale.push(name);
            }
            seen += 1;
        }
        stale.sort();
        assert!(
            stale.is_empty(),
            "stale generated walks, run `scripts/walks.sh`:\n{}",
            stale.join("\n")
        );
        assert!(
            seen >= 5,
            "expected the five start-track walks, found {seen}"
        );
    }

    /// Ctrl+K and the lesson lists hide draft lessons, so a walk that starts a draft lesson from
    /// Ctrl+K never gets past step 1: a draft is started from All lessons with the drafts ticked.
    #[test]
    fn a_draft_lesson_is_started_from_all_lessons_with_drafts_shown() {
        let mut l = lesson("[[step]]\nid = \"a\"\ntitle = \"Wire\"\ntext = \"x\"\n");
        l.status = novo_learn::Status::Draft;
        let w = walk(&l, Library::shared(novo_symbols::Pack::Iec)).text;
        assert!(w.contains("click_text \"Show draft lessons\""), "{w}");
        assert!(!w.contains("key ctrl+k"), "{w}");
        l.status = novo_learn::Status::Ready;
        let w = walk(&l, Library::shared(novo_symbols::Pack::Iec)).text;
        assert!(
            w.contains("key ctrl+k") && !w.contains("Show draft lessons"),
            "{w}"
        );
    }

    #[test]
    fn every_generated_line_is_a_known_qa_step() {
        let l = lesson(
            "[[step]]\nid = \"a\"\ntitle = \"Wire\"\ntext = \"x\"\nexpect = { tool = \"wire\" }\nsolve = [ { wire = [\"-F1:2\", \"-S1:13\"] }, { select = \"-S1\" } ]\n",
        );
        let w = walk(&l, Library::shared(novo_symbols::Pack::Iec));
        for line in w
            .text
            .lines()
            .filter(|l| !l.starts_with('@') && !l.starts_with('#'))
        {
            let verb = line.split_whitespace().next().unwrap_or("");
            let verb = if verb == "try" {
                line.split_whitespace().nth(1).unwrap_or("")
            } else {
                verb
            };
            assert!(
                crate::qa::scenario::KNOWN_VERBS.contains(&verb),
                "unknown verb in `{line}`"
            );
        }
        assert!(w.text.contains("drag_pin -F1:2 -S1:13"), "{}", w.text);
        assert!(w.text.contains("click_device -S1"), "{}", w.text);
    }

    #[test]
    fn a_wire_is_picked_by_a_click_on_it() {
        let l = lesson(
            "[[step]]\nid = \"a\"\ntitle = \"Pick\"\ntext = \"x\"\nexpect = { tool = \"select\" }\nsolve = [ { select = \"-F1:2~-K1:1\" } ]\n",
        );
        let w = walk(&l, Library::shared(novo_symbols::Pack::Iec));
        assert!(w.text.contains("click_wire -F1:2 -K1:1\n"), "{}", w.text);
        assert!(w.gaps.is_empty(), "{:?}", w.gaps);
    }

    #[test]
    fn a_device_in_the_cabinet_is_not_clicked_by_its_tag() {
        // The Cabinet has no click_device: the step is left to Skip and listed, not run and failed.
        let l = lesson(
            "[[step]]\nid = \"a\"\ntitle = \"Open\"\ntext = \"x\"\nexpect = { command = \"view.cabinet\" }\nsolve = [ { command = \"view.cabinet\" } ]\n\n[[step]]\nid = \"b\"\ntitle = \"Pick\"\ntext = \"x\"\nexpect = { selected = \"-K1\" }\nsolve = [ { select = \"-K1\" } ]\n",
        );
        let w = walk(&l, Library::shared(novo_symbols::Pack::Iec));
        assert!(!w.text.contains("click_device"), "{}", w.text);
        assert!(
            w.gaps.iter().any(|g| g.contains("in the Cabinet")),
            "{:?}",
            w.gaps
        );
    }

    #[test]
    fn a_manual_step_without_solve_ops_is_skipped_by_its_own_button() {
        // Only a step with solve ops has "Do it for me"; the others show "Skip step".
        let l = lesson(
            "[[step]]\nid = \"a\"\ntitle = \"Type\"\ntext = \"x\"\nexpect = { field = { device = \"-K1\", name = \"description\", equals = \"y\" } }\nmanual = \"typing into a window\"\n",
        );
        let w = walk(&l, Library::shared(novo_symbols::Pack::Iec));
        assert!(w.text.contains("click_text \"Skip step\""), "{}", w.text);
        assert!(
            !w.text.contains("click_text \"Do it for me\""),
            "{}",
            w.text
        );
    }

    #[test]
    fn a_reading_step_with_a_manual_note_is_walked_with_next() {
        let l = lesson(
            "[[step]]\nid = \"a\"\ntitle = \"Read\"\ntext = \"x\"\nmanual = \"not anchored\"\n",
        );
        let w = walk(&l, Library::shared(novo_symbols::Pack::Iec));
        assert!(w.text.contains("click_text \"Next\""), "{}", w.text);
        assert!(
            !w.text.contains("click_text \"Do it for me\""),
            "{}",
            w.text
        );
        assert!(w.gaps.is_empty(), "{:?}", w.gaps);
    }

    #[test]
    fn a_reading_step_is_read_and_moved_on_with_next() {
        let l = lesson("[[step]]\nid = \"a\"\ntitle = \"Read\"\ntext = \"x\"\npause = true\n");
        let w = walk(&l, Library::shared(novo_symbols::Pack::Iec));
        assert!(w.text.contains("click_text \"Next\""), "{}", w.text);
        assert!(w.text.contains("check_layout"));
        assert!(!w.text.contains("click_text \"Do it for me\""));
        assert!(w.gaps.is_empty());
    }

    #[test]
    fn a_ticked_step_is_followed_by_next() {
        let l = lesson(
            "[[step]]\nid = \"a\"\ntitle = \"Undo\"\ntext = \"x\"\nexpect = { command = \"edit.undo\" }\nsolve = [ { command = \"edit.undo\" } ]\n",
        );
        let w = walk(&l, Library::shared(novo_symbols::Pack::Iec));
        assert!(w.text.contains("key ctrl+z"), "{}", w.text);
        assert!(w.text.contains("click_text \"Next\""), "{}", w.text);
    }

    #[test]
    fn a_placement_is_a_key_a_short_name_and_a_click_on_the_sheet() {
        let l = lesson(
            "[[step]]\nid = \"a\"\ntitle = \"Drop\"\ntext = \"x\"\nexpect = { device = { symbol = \"iec/protection/mcb_1p\" } }\nsolve = [ { place = { symbol = \"iec/protection/mcb_1p\", page = \"P\", x = 80, y = 40 } } ]\n",
        );
        let w = walk(&l, Library::shared(novo_symbols::Pack::Iec));
        let q = key_of("tool.place").unwrap();
        assert!(w.text.contains(&format!("key {q}")), "{}", w.text);
        assert!(w.text.contains("click_sheet 80 40"), "{}", w.text);
    }

    #[test]
    fn a_click_on_an_anchored_control_and_a_held_key_are_real_input() {
        let l = lesson(
            "[[step]]\nid = \"a\"\ntitle = \"Press\"\ntext = \"x\"\nexpect = { clicked = \"x.y\" }\nsolve = [ { ui_click = \"x.y\" } ]\n\n[[step]]\nid = \"b\"\ntitle = \"Hold\"\ntext = \"x\"\nexpect = { signal = \"wheel_opened\" }\nsolve = [ { key = \"Q\", hold = 0.6 } ]\n",
        );
        let w = walk(&l, Library::shared(novo_symbols::Pack::Iec));
        assert!(w.gaps.is_empty(), "{:?}", w.gaps);
        assert!(w.text.contains("click_anchor x.y"), "{}", w.text);
        assert!(
            w.text.contains("key_down q\nwait_s 2\nkey_up q"),
            "{}",
            w.text
        );
    }

    #[test]
    fn what_real_input_cannot_do_is_listed() {
        let l = lesson(
            "[[step]]\nid = \"a\"\ntitle = \"Pick\"\ntext = \"x\"\nexpect = { command = \"edit.undo\" }\nsolve = [ { tee = { from = \"-F1:2\", onto = \"-S1:13\", at = [10, 20] } } ]\n",
        );
        let w = walk(&l, Library::shared(novo_symbols::Pack::Iec));
        assert_eq!(w.real, 0);
        assert_eq!(w.gaps.len(), 1, "{:?}", w.gaps);
        assert!(w.text.contains("NOT BY REAL INPUT"));
    }

    #[test]
    fn live_buttons_the_measure_tool_and_the_defects_card_are_real_input() {
        let l = lesson(
            "[[log]]\nid = \"h\"\ntitle = \"H\"\n[[log.row]]\nid = \"r\"\ntime = \"1\"\nsource = \"s\"\ncode = \"c\"\ntext = \"Overload tripped\"\n\n[[step]]\nid = \"a\"\ntitle = \"Live\"\ntext = \"x\"\nexpect = { command = \"edit.undo\" }\nsolve = [ { live_pole = { device = \"-S1\" } }, { live_pole = { device = \"-Q1\" } }, { live_coil = { device = \"-K1\" } }, { measure = { kind = \"voltage\", between = [\"-K1:A1\", \"-K1:A2\"] } }, { mark_log_row = { log = \"h\", row = \"r\" } }, { repair = \"-K1\" } ]\n",
        );
        let w = walk(&l, Library::shared(novo_symbols::Pack::Iec));
        assert!(w.gaps.is_empty(), "{:?}", w.gaps);
        for want in [
            "hold_device -S1",
            "click_badge -Q1",
            "click_badge -K1 coil",
            "click_anchor live.measure.voltage",
            "click_pin -K1:A1",
            "click_text \"Overload tripped\"",
            "click_anchor defects.repair",
        ] {
            assert!(w.text.contains(want), "{want}\n{}", w.text);
        }
        for line in w.text.lines().filter(|l| !l.starts_with(['@', '#'])) {
            let verb = line.split_whitespace().next().unwrap_or("");
            let verb = if verb == "try" {
                line.split_whitespace().nth(1).unwrap_or("")
            } else {
                verb
            };
            assert!(crate::qa::scenario::KNOWN_VERBS.contains(&verb), "{line}");
        }
    }

    #[test]
    fn a_fault_is_injected_through_the_defects_card_at_the_large_size() {
        let l = lesson(
            "[[step]]\nid = \"a\"\ntitle = \"Break\"\ntext = \"x\"\nexpect = { fault = \"L1\" }\nsolve = [ { fault = { defect = \"phase_lost\", potential = \"L1\" } } ]\n\n[[step]]\nid = \"b\"\ntitle = \"Pin\"\ntext = \"x\"\nexpect = { fault = \"-K1:A1\" }\nsolve = [ { fault = { defect = \"conductor_open\", at = \"-K1:A1\" } } ]\n\n[[step]]\nid = \"c\"\ntitle = \"Plc\"\ntext = \"x\"\nexpect = { fault = \"-A1:O1\" }\nsolve = [ { fault = { defect = \"plc_output_dead\", at = \"-A1:O1\" } } ]\n",
        );
        let w = walk(&l, Library::shared(novo_symbols::Pack::Iec));
        for want in [
            "pick_entry defects.kind \"Supply lost (phase, fuse)\"",
            "pick_entry defects.supply \"L1\"",
            "pick_entry defects.pin_device \"-K1\"",
            "pick_entry defects.pin \"A1\"",
            "click_anchor defects.inject",
            "@sizes 1920x1080",
        ] {
            assert!(w.text.contains(want), "{want}\n{}", w.text);
        }
        // Opened once, not toggled shut by the second fault.
        assert_eq!(w.text.matches("text \"defects\"").count(), 1, "{}", w.text);
        assert!(
            w.gaps.iter().any(|g| g.contains("plc_output_dead")),
            "{:?}",
            w.gaps
        );
    }

    #[test]
    fn a_how_line_that_asks_for_a_hold_or_repeats_is_reported() {
        let l = lesson(
            "[[step]]\nid = \"a\"\ntitle = \"Go\"\ntext = \"x\"\nhow = [\"Hold the button.\", \"Hold **Shift** and click it.\", \"Click Next a few more times.\", \"Click the household tab.\"]\nsolve = [ { command = \"view.fit\" } ]\nexpect = { command = \"view.fit\" }\n",
        );
        let w = walk(&l, Library::shared(novo_symbols::Pack::Iec));
        assert_eq!(w.unwalked.len(), 2, "{:?}", w.unwalked);
    }
}
