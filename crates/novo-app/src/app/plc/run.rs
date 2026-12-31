//! The PLC program window (Live potentials, "PLC program"): write a
//! Structured Text or ladder program, run it against the drawing, and watch
//! it. While it runs, the PLC reads the drawn input channels, scans, and puts
//! its outputs on the drawn output channels, so a start button wired to DI 0
//! and a contactor coil wired to DQ 0 behave as the program says.
//!
//! Addresses come from the I/O list (the project's address style, except
//! Rockwell, which has no byte addresses). The program is kept in the
//! window and in a file you save; it is not part of the project file yet.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use eframe::egui;
use novo_core::{AnyId, Netlist, Project, SymbolId};
use novo_plc::{ChannelType, PlcIndex};
use novo_sim::program::{
    Address, Bench, ClosedLoop, Element, ElementKind, IoMap, Program, Size, Space,
};
use novo_sim::{Clock, PoleState, Settled};
use novo_theme::widgets;

use super::cpu::{self, CpuUi};
use crate::app::flags::inline::note_row;
use crate::app::{Level, NovoApp};
use novo_flags::Severity;

pub(super) const EXAMPLE: &str = "\
(* Motor with a seal-in. Addresses are the ones in the I/O list. *)
PROGRAM Motor
VAR
    start   AT %IX0.0 : BOOL;   (* push button, pressed = TRUE *)
    stop_ok AT %IX0.1 : BOOL;   (* NC stop button: TRUE while healthy *)
    run     AT %QX0.0 : BOOL;   (* contactor coil *)
    delay   : TON;
END_VAR

RUNG \"Start with seal-in\"
    { [start] | [run] } -- [stop_ok] -- (run);

(* Structured Text works next to ladder. *)
delay(IN := run, PT := T#3s);
";

/// A tank filler that uses the rest of the language: an enumeration, a structure, a function
/// block with VAR_IN_OUT, a STRING and an Instruction List loop. Shown by the Language button.
pub(super) const EXAMPLE_LANGUAGE: &str = "\
(* A tank filler: enumeration, structure, VAR_IN_OUT, STRING and an IL loop. *)
TYPE Mode : (idle, filling, done); END_TYPE
TYPE Tank : STRUCT
    level : INT;
    limit : INT := 50;
END_STRUCT END_TYPE

FUNCTION_BLOCK Filler
VAR_INPUT step : INT; END_VAR
VAR_IN_OUT level : INT; END_VAR
level := level + step;
END_FUNCTION_BLOCK

PROGRAM Filling
VAR
    start AT %IX0.0 : BOOL;   (* push button *)
    valve AT %QX0.0 : BOOL;   (* fill valve *)
    mode : Mode;
    tank : Tank;
    fill : Filler;
    message : STRING;
    sum : INT;
    i : INT;
END_VAR

CASE mode OF
    idle:
        message := 'Ready';
        IF start THEN
            mode := filling;
        END_IF;
    filling:
        message := 'Filling';
        fill(step := 5, level := tank.level);
        IF tank.level >= tank.limit THEN
            mode := done;
        END_IF;
    done:
        message := CONCAT('Done, ', 'release start');
        IF NOT start THEN
            tank.level := 0;
            mode := idle;
        END_IF;
END_CASE;
valve := (mode = filling);

(* The loop adds 1 + 2 + 3 + 4 + 5: an IL jump back that ends when i reaches 5. *)
IL
        LD  0
        ST  sum
        LD  0
        ST  i
again:  LD  i
        ADD 1
        ST  i
        LD  sum
        ADD i
        ST  sum
        LD  i
        LT  5
        JMPC again
END_IL;
END_PROGRAM
";

/// A sequential function chart: fill, wait, back to idle. Shown in the Sequence section.
pub(super) const EXAMPLE_SEQUENCE: &str = "\
(* A sequence as a chart (GRAFCET): steps, transitions and actions. *)
PROGRAM Sequence
VAR
    start AT %IX0.0 : BOOL;   (* push button *)
    full  AT %IX0.1 : BOOL;   (* level switch: tank full *)
    valve AT %QX0.0 : BOOL;   (* fill valve *)
END_VAR

SFC \"Fill and wait\"
    INITIAL STEP idle;
    STEP fill;
    STEP wait;
    ACTION fill: valve := TRUE; END_ACTION
    TRANSITION idle -> fill WHEN start;
    TRANSITION fill -> wait WHEN full;
    TRANSITION wait -> idle WHEN wait_T.ET >= T#2s;
END_SFC;
";

/// The Structured Text program of the PLC cabinet example (conveyor and mixer line), for the
/// window's Mixing line button; the same file the example gate runs against the drawing.
const MIXING_LINE: &str = include_str!("../../../../../examples/plc-cabinet/plc/program.st");

impl PlcRun {
    /// Puts `new` in the editor and keeps what was there, so it can be brought back.
    fn replace_text(&mut self, new: String) {
        if self.text != new && !self.text.trim().is_empty() {
            let old = std::mem::replace(&mut self.text, new);
            self.previous = Some((old, self.path.clone()));
        } else {
            self.text = new;
        }
    }
}

/// What the program window remembers.
#[derive(Default)]
pub(crate) struct PlcRun {
    pub(in crate::app) window: bool,
    /// The control a lesson step that just opened points at: scrolled into view once.
    pub(in crate::app) reveal: Option<String>,
    text: String,
    /// The text before the last replacement (an example, From drawing, Open, a block): Undo
    /// replace brings it back.
    previous: Option<(String, Option<PathBuf>)>,
    path: Option<PathBuf>,
    /// The parse error of the last Run, with its place.
    error: Option<String>,
    looped: Option<ClosedLoop>,
    running: bool,
    /// What the I/O list could not give the program.
    notes: Vec<String>,
    /// The project revision the channel map was built for.
    map_revision: Option<u64>,
    /// Input bits held from outside the drawing (a controller panel), by address text.
    held: BTreeMap<String, bool>,
    /// What the CPU panels (force table, trend, breakpoints, replay) remember.
    cpu: CpuUi,
    /// The test bench script and its last report.
    bench: super::bench_ui::BenchUi,
    /// The operator panel script and the alarm list.
    hmi: super::hmi_ui::HmiUi,
    /// The bus timing script.
    bus: super::bus_ui::BusUi,
    /// The program check of the text in the editor.
    check: super::check_ui::CheckUi,
    record: super::record_ui::RecordSel,
    /// What the last online change carried over, for the line under the Run buttons.
    change_note: Option<String>,
    /// A line the user asked to see (from a check finding or a Why? answer): the editor scrolls
    /// to it and puts the cursor there on the next frame.
    goto_line: Option<u32>,
    /// The cross-reference of program and drawing.
    xref: super::xref_ui::XrefUi,
    /// The Training plant window (a plant in 3D run by a program).
    pub(in crate::app) plant: super::plant::PlantRun,
}

/// The channels of the I/O list by address, and what could not be mapped.
fn io_map(project: &Project, index: &PlcIndex) -> (IoMap, Vec<String>) {
    let mut map = IoMap::new();
    let mut notes = Vec::new();
    let mut rockwell = false;
    for row in index.io_rows(project) {
        if row.spare {
            continue;
        }
        let Some((_, AnyId::Symbol(symbol))) = row.drawn_at else {
            continue;
        };
        let Some(address) = row.address.as_deref() else {
            rockwell = true;
            continue;
        };
        let ok = match row.kind {
            ChannelType::DigitalInput => map.add_input(address, symbol),
            ChannelType::DigitalOutput | ChannelType::RelayOutput => {
                map.add_output(address, symbol)
            }
            ChannelType::AnalogInput | ChannelType::AnalogOutput => true,
        };
        if !ok {
            notes.push(format!("{address} is not an address a program can use"));
        }
    }
    if rockwell {
        notes.push(
            "Rockwell addresses are slot and channel, not byte and bit. Set the address style to IEC, Siemens or Plain to run a program."
                .into(),
        );
    }
    (map, notes)
}

/// The height of the program box in a window that shows `visible` points: a share of it, and
/// never less than the usual size. A running program leaves more room for what it does.
fn program_height(visible: f32, running: bool) -> f32 {
    let (least, share) = if running { (76.0, 0.25) } else { (260.0, 0.45) };
    (visible * share).max(least)
}

/// Said on hover over the scan counter: the window is short at 1366, so it is not a paragraph.
const LIVE_NOTE: &str = "Opening this window turns the live view on, so the drawing shows what the program drives. A contactor such as -K1 can show as pulled in before you press anything when the program or the drawing holds it in; the Live potentials list names the reason.";

impl PlcRun {
    /// The program variables the signal recorder draws with the circuit this frame: none unless the
    /// CPU is running.
    pub(in crate::app) fn recorded_values(
        &self,
    ) -> Vec<(String, novo_sim::recorder::ProgramValue)> {
        match self.looped.as_ref().filter(|_| self.running) {
            Some(l) => self.record.values(l.bench.runtime()),
            None => Vec::new(),
        }
    }

    pub(in crate::app) fn is_running(&self) -> bool {
        self.running && self.looped.is_some()
    }

    /// The clock timer contacts count on while the program runs.
    pub(in crate::app) fn clock(&self) -> Option<&Clock> {
        self.looped
            .as_ref()
            .filter(|_| self.running)
            .map(|l| &l.clock)
    }

    /// Holds the input bit at `address` to `value` for the running program, or lets go (`None`).
    /// Nothing happens while no program runs; the bit is held again when one starts.
    pub(in crate::app) fn override_input(&mut self, address: &str, value: Option<bool>) {
        match value {
            Some(v) => self.held.insert(address.to_owned(), v),
            None => self.held.remove(address),
        };
    }

    /// The output channels the program has on.
    pub(in crate::app) fn outputs_on(&self) -> BTreeSet<SymbolId> {
        self.looped
            .as_ref()
            .filter(|_| self.running)
            .map(|l| l.bench.outputs_on().clone())
            .unwrap_or_default()
    }

    /// One frame: the program scans, the circuit is solved again.
    pub(in crate::app) fn step(
        &mut self,
        project: &Project,
        netlist: &Netlist,
        manual: &PoleState,
        forced: &BTreeSet<SymbolId>,
        dt: f64,
        faults: &novo_sim::Faults,
    ) -> Option<Settled> {
        let looped = self.looped.as_mut()?;
        self.hmi.hold_buttons(&mut self.held);
        self.hmi.apply_setpoints(looped.bench.controller_mut());
        looped.bench.clear_overrides();
        for (address, value) in &self.held {
            looped.bench.override_input(address, Some(*value));
        }
        // A training plant bound to the drawing: its sensors are inputs of this scan.
        if let Some(inputs) = self.plant.bound_inputs(self.running) {
            for (address, value) in inputs.iter() {
                match novo_sim::program::Address::parse(address) {
                    Some(a) if a.is_bit() => {
                        looped.bench.override_input(address, Some(value.as_bool()));
                    }
                    Some(a) => looped.bench.set_analog(a, value.as_real() as i64),
                    None => {}
                }
            }
        }
        let settled = looped
            .step_faulted(project, netlist, manual, forced, dt, faults)
            .clone();
        // ... and what the scan wrote drives the plant for as long as the step lasted.
        if let Some(report) = looped.bench.last_report() {
            let outputs = novo_examples::plant::io::IoImage::from_sim(&report.outputs);
            self.plant.bound_step(dt, &outputs);
        }
        self.hmi.tick(looped.bench.controller());
        Some(settled)
    }

    /// Wires the running program to the drawing again when the drawing
    /// changed, keeping the program's state.
    pub(in crate::app) fn sync(&mut self, project: &Project, functions: &dyn novo_plc::Functions) {
        if !self.running || self.map_revision == Some(project.revision()) {
            return;
        }
        let Some(looped) = self.looped.as_mut() else {
            return;
        };
        let index = PlcIndex::build(project, functions);
        let (map, notes) = io_map(project, &index);
        looped.bench.set_map(map);
        self.notes = notes;
        self.map_revision = Some(project.revision());
    }

    /// Online change: the edited text replaces the running program and the state carries over
    /// (variables and blocks of the same name and type keep their values). Text that does not read
    /// leaves the running program as it is and says why.
    fn apply_change(&mut self, project: &Project, functions: &dyn novo_plc::Functions) {
        if !self.running {
            return;
        }
        let Some(looped) = self.looped.as_mut() else {
            return;
        };
        let program = match Program::parse(&self.text) {
            Ok(p) => p,
            Err(e) => {
                self.error = Some(format!("{e} (the running program is unchanged)"));
                // An earlier "Changes applied" no longer describes what the text says.
                self.change_note = None;
                return;
            }
        };
        self.error = None;
        let report = looped.bench.controller_mut().online_change(program);
        let index = PlcIndex::build(project, functions);
        let (map, notes) = io_map(project, &index);
        looped.bench.set_map(map);
        self.notes = notes;
        self.map_revision = Some(project.revision());
        self.change_note = Some(format!("Changes applied: {}", report.summary()));
    }

    /// Reads the text and starts it; `Err` is the message to show.
    fn run(&mut self, project: &Project, functions: &dyn novo_plc::Functions) {
        let program = match Program::parse(&self.text) {
            Ok(p) => p,
            Err(e) => {
                // The old program stops: a window that goes on running text
                // it no longer shows would be the wrong program at work.
                self.error = Some(e.to_string());
                self.running = false;
                self.looped = None;
                return;
            }
        };
        self.error = None;
        self.change_note = None;
        let index = PlcIndex::build(project, functions);
        let (map, notes) = io_map(project, &index);
        let bench = Bench::new(program, map);
        self.notes = notes;
        for u in bench.unbound() {
            self.notes.push(format!(
                "{}: no {} channel drawn",
                u.address,
                if u.is_input { "input" } else { "output" }
            ));
        }
        self.hmi.restart();
        self.looped = Some(ClosedLoop::new(bench));
        self.cpu.clear();
        self.running = true;
        self.map_revision = Some(project.revision());
    }
}

impl NovoApp {
    /// The `sim.plc_program` command: live view on, program window open.
    pub(in crate::app) fn open_plc_program(&mut self) {
        if !self.wb.live.on {
            self.toggle_live();
            // The live view came on by itself: say why, and why something may be pulled in.
            self.message(
                Level::Info,
                "Live view switched on for the PLC program. The program drives its outputs, so a relay can pull in before you press anything.",
            );
        }
        self.wb.live.plc.window = true;
    }

    fn plc_open_file(&mut self) {
        let Some(path) = crate::dialogs::FileDialog::new()
            .add_filter("PLC program", &["st", "ld", "txt"])
            .pick_file()
        else {
            return;
        };
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                let plc = &mut self.wb.live.plc;
                plc.replace_text(text);
                plc.path = Some(path);
                plc.error = None;
            }
            Err(e) => self.message(Level::Error, format!("Could not read the program: {e}")),
        }
    }

    /// Reads a PLCopen XML file into the editor, and says what was left out.
    fn plc_import_xml(&mut self) {
        let Some(path) = crate::dialogs::FileDialog::new()
            .add_filter("PLCopen XML", &["xml"])
            .pick_file()
        else {
            return;
        };
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) => {
                self.wb.live.plc.error = Some(format!("Could not read the file: {e}"));
                return;
            }
        };
        match novo_sim::program::plcopen::read(&text) {
            Ok(imported) => {
                let Some(source) = imported.program_source(None) else {
                    self.wb.live.plc.error = Some(format!(
                        "The file holds no program unit I can read. {}",
                        imported.skipped.join("; ")
                    ));
                    return;
                };
                let plc = &mut self.wb.live.plc;
                plc.replace_text(source);
                plc.path = None;
                plc.error = None;
                plc.bench.clear_results();
                let msg = if imported.skipped.is_empty() {
                    format!(
                        "Imported {} unit(s) from {}",
                        imported.pous.len(),
                        path.display()
                    )
                } else {
                    format!(
                        "Imported {} unit(s); not read: {}",
                        imported.pous.len(),
                        imported.skipped.join("; ")
                    )
                };
                self.message(Level::Info, msg);
            }
            Err(e) => self.wb.live.plc.error = Some(format!("Not a PLCopen file: {e}")),
        }
    }

    /// Writes the program in the editor as PLCopen XML.
    fn plc_export_xml(&mut self) {
        let xml = match novo_sim::program::plcopen::write(&self.wb.live.plc.text) {
            Ok(x) => x,
            Err(e) => {
                self.wb.live.plc.error = Some(format!("Cannot export this program: {e}"));
                return;
            }
        };
        let Some(path) = crate::dialogs::FileDialog::new()
            .add_filter("PLCopen XML", &["xml"])
            .set_file_name("program.xml")
            .save_file()
        else {
            return;
        };
        match std::fs::write(&path, xml) {
            Ok(()) => self.message(Level::Info, format!("Saved {}", path.display())),
            Err(e) => self.wb.live.plc.error = Some(format!("Could not save the file: {e}")),
        }
    }

    fn plc_save_file(&mut self) {
        let plc = &self.wb.live.plc;
        let mut dialog = crate::dialogs::FileDialog::new().add_filter("PLC program", &["st"]);
        if let Some(name) = plc.path.as_ref().and_then(|p| p.file_name()) {
            dialog = dialog.set_file_name(name.to_string_lossy());
        } else {
            dialog = dialog.set_file_name("program.st");
        }
        let Some(path) = dialog.save_file() else {
            return;
        };
        match std::fs::write(&path, &self.wb.live.plc.text) {
            Ok(()) => {
                self.message(Level::Info, format!("Saved {}", path.display()));
                self.wb.live.plc.path = Some(path);
            }
            Err(e) => self.message(Level::Error, format!("Could not save the program: {e}")),
        }
    }

    /// The PLC program window, drawn over the live view.
    pub(in crate::app) fn plc_window(&mut self, ctx: &egui::Context) {
        if !self.wb.live.plc.window {
            return;
        }
        if let (Some(doc), Some(view)) = (self.backend.document(), self.canvas.schematic_ref()) {
            let text = self.wb.live.plc.text.clone();
            self.wb
                .live
                .plc
                .xref
                .refresh(doc.project(), view.editor.catalog.library(), &text);
        }
        let mut open = true;
        let mut jump = None::<novo_core::SymbolId>;
        let mut action = None::<PlcAction>;
        // Where the controls a lesson points at were drawn this frame.
        let mut typed = false;
        let mut spots: Vec<(&str, egui::Rect, &str, bool)> = Vec::new();
        let live_on = self.wb.live.on;
        let plc = &mut self.wb.live.plc;
        crate::app::panel::dialog(ctx, "PLC program", [600.0, 700.0])
            .open(crate::app::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Open…").clicked() {
                        action = Some(PlcAction::Open);
                    }
                    if ui.button("Save as…").clicked() {
                        action = Some(PlcAction::Save);
                    }
                    ui.menu_button("PLCopen", |ui| {
                        if ui
                            .button("Import PLCopen XML…")
                            .on_hover_text("Reads Structured Text and ladder units; says what it could not read")
                            .clicked()
                        {
                            action = Some(PlcAction::ImportXml);
                            ui.close();
                        }
                        if ui
                            .button("Export PLCopen XML…")
                            .on_hover_text("Writes the program as a vendor-neutral PLCopen unit (Structured Text bodies)")
                            .clicked()
                        {
                            action = Some(PlcAction::ExportXml);
                            ui.close();
                        }
                    });
                    let example = ui
                        .button("Example")
                        .on_hover_text("A motor with a seal-in and a timer");
                    spots.push(("plc.example", example.rect, "Example", example.clicked()));
                    if example.clicked() {
                        plc.replace_text(EXAMPLE.to_owned());
                    }
                    let sequence = ui
                        .button("Sequence")
                        .on_hover_text("A sequence written as a chart: steps, transitions, actions");
                    spots.push(("plc.sequence", sequence.rect, "Sequence", sequence.clicked()));
                    if sequence.clicked() {
                        plc.replace_text(EXAMPLE_SEQUENCE.to_owned());
                    }
                    if ui
                        .button("Language")
                        .on_hover_text("A tank filler using enumerations, structures, VAR_IN_OUT, STRING and an IL loop")
                        .clicked()
                    {
                        plc.replace_text(EXAMPLE_LANGUAGE.to_owned());
                    }
                    if ui
                        .button("From drawing")
                        .on_hover_text("Writes a program for the open cabinet: every drawn PLC channel as a variable at its address, named after its signal")
                        .clicked()
                    {
                        action = Some(PlcAction::FromDrawing);
                    }
                    if plc.previous.is_some()
                        && ui
                            .button("Undo replace")
                            .on_hover_text("Brings back the text that was in the box before the last example, From drawing, Open or block")
                            .clicked()
                        && let Some((old, old_path)) = plc.previous.take()
                    {
                        // The two texts change places, each with its own file name, so the
                        // button brings back the other one again.
                        let now = (
                            std::mem::replace(&mut plc.text, old),
                            std::mem::replace(&mut plc.path, old_path),
                        );
                        plc.previous = Some(now);
                        plc.error = None;
                    }
                    let mixing = ui
                        .button("Mixing line")
                        .on_hover_text("The program of the PLC cabinet example: conveyor, mixer, valves and faults");
                    spots.push(("plc.mixing", mixing.rect, "Mixing line", mixing.clicked()));
                    if mixing.clicked() {
                        plc.replace_text(MIXING_LINE.to_owned());
                    }
                    if let Some(p) = &plc.path {
                        ui.weak(
                            p.file_name()
                                .map(|n| n.to_string_lossy())
                                .unwrap_or_default(),
                        );
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    // "Training plants…" lives on the Run row. The row wraps: at 1350 px the scans
                    // counter and the last button were cut off (walk row B7-255).
                    let plants_label = if plc.running { "Plants…" } else { "Training plants…" };
                    if plc.running {
                        if widgets::primary_button(ui, "■ Stop").clicked() {
                            action = Some(PlcAction::Stop);
                        }
                        let again = ui.button("↻ Reload and restart");
                        spots.push(("plc.run", again.rect, "Run", again.clicked()));
                        if again.clicked() {
                            action = Some(PlcAction::Run);
                        }
                        let apply = ui
                            .button("Apply changes")
                            .on_hover_text("Replaces the running program with the edited text and keeps the values of the variables and blocks that are still there, like an online change on a CPU");
                        if apply.clicked() {
                            action = Some(PlcAction::Apply);
                        }
                    } else {
                        let run = widgets::primary_button(ui, "▶ Run");
                        spots.push(("plc.run", run.rect, "Run", run.clicked()));
                        if run.clicked() {
                            action = Some(PlcAction::Run);
                        }
                    }
                    if ui
                        .button(plants_label)
                        .on_hover_text("A sorting conveyor, a tank with a pump, a sliding door and more in 3D, run by a program on the virtual PLC")
                        .clicked()
                    {
                        plc.plant.open = true;
                    }
                    if let Some(l) = plc.looped.as_ref().filter(|_| plc.running) {
                        let on = l.bench.outputs_on().len();
                        let count = format!(
                            "{} scans · {on} {} on",
                            l.bench.runtime().scans(),
                            if on == 1 { "output" } else { "outputs" }
                        );
                        // On one line: in a narrow window "on" wrapped under the rest.
                        ui.add(
                            egui::Label::new(egui::RichText::new(count).weak())
                                .wrap_mode(egui::TextWrapMode::Extend),
                        )
                        .on_hover_text(LIVE_NOTE);
                    }
                });
                if let Some(n) = &plc.change_note {
                    ui.weak(n);
                }
                if let Some(e) = &plc.error {
                    note_row(
                        ui,
                        Severity::Red,
                        false,
                        "Program not read",
                        std::slice::from_ref(e),
                    );
                }
                if let Some(why) = standing_still_note(plc.running, live_on) {
                    note_row(ui, Severity::Yellow, false, "The scans stand still", &[why.to_owned()]);
                }
                if let Some(looped) = plc.looped.as_mut().filter(|_| plc.running) {
                    cpu::strip(ui, &mut looped.bench, &mut plc.cpu);
                    cpu::forces_note(ui, &looped.bench);
                }
                for n in &plc.notes {
                    // The address and the reason are the row; the way out is
                    // under the triangle.
                    let fix = if n.ends_with("channel drawn") {
                        "Draw a channel with this address (Draw > Add PLC card), or change the address in the program"
                    } else {
                        "Change the address in the program or on the card"
                    };
                    note_row(ui, Severity::Yellow, false, n, &[fix.to_owned()]);
                }
                // The program box grows with the window: an enlarged window is for reading
                // the program.
                let text_height = program_height(ui.clip_rect().height(), plc.running);
                let goto = plc.goto_line.take();
                let mut area = egui::ScrollArea::vertical()
                    .id_salt("plc_text")
                    .max_height(text_height);
                if let Some(line) = goto {
                    let row = ui.text_style_height(&egui::TextStyle::Monospace);
                    area = area.vertical_scroll_offset((line.saturating_sub(3)) as f32 * row);
                }
                let row_height = ui.text_style_height(&egui::TextStyle::Monospace);
                area.show(ui, |ui| {
                        let edit_id = ui.make_persistent_id("plc_text_edit");
                        let editor = ui.add(
                            egui::TextEdit::multiline(&mut plc.text)
                                .id(edit_id)
                                .code_editor()
                                .desired_rows(((text_height / row_height) as usize).max(12))
                                .desired_width(f32::INFINITY)
                                .hint_text("Structured Text or ladder; press Example to see both"),
                        );
                        if let Some(line) = goto {
                            let at = line_start_char(&plc.text, line);
                            let mut state = egui::TextEdit::load_state(ui.ctx(), edit_id)
                                .unwrap_or_default();
                            state.cursor.set_char_range(Some(egui::text::CCursorRange::one(
                                egui::text::CCursor::new(at),
                            )));
                            state.store(ui.ctx(), edit_id);
                            editor.request_focus();
                        }
                        // The visible part of the box: the middle of a tall box can lie under the
                        // panel below, where a click on it never reaches the text.
                        let seen = editor.rect.intersect(ui.clip_rect());
                        spots.push(("plc.text", seen, "Program text", editor.clicked()));
                        // A lesson's "write the program" step is done when what was
                        // typed reads as a program, not when the box was clicked.
                        typed = editor.changed() && Program::parse(&plc.text).is_ok();
                    });
                if let Some(looped) = plc.looped.as_mut().filter(|_| plc.running) {
                    super::bench_ui::sequence(ui, looped.bench.runtime());
                    cpu::sections(ui, &mut looped.bench, &mut plc.cpu, &plc.text);
                }
                super::bench_ui::test_bench(ui, &plc.text, &mut plc.bench);
                if plc.bench.take_from_io() {
                    action = Some(PlcAction::BenchFromIo);
                }
                let ctrl = plc
                    .looped
                    .as_ref()
                    .filter(|_| plc.running)
                    .map(|l| l.bench.controller());
                super::hmi_ui::section(ui, &mut plc.hmi, ctrl);
                if let Some(at) = plc.hmi.setpoint_at {
                    spots.push(("plc.setpoint", at, "Setpoint field", false));
                }
                super::bus_ui::section(ui, &mut plc.bus, ctrl);
                let panel_writes = plc.hmi.written_variables();
                if let Some(l) =
                    super::check_ui::section(ui, &plc.text, &panel_writes, &mut plc.check)
                {
                    plc.goto_line = Some(l);
                }
                super::record_ui::section(
                    ui,
                    &mut plc.record,
                    plc.looped
                        .as_ref()
                        .filter(|_| plc.running)
                        .map(|l| l.bench.runtime()),
                );
                if let Some(t) = super::blocklib_ui::section(ui, &plc.text) {
                    plc.replace_text(t);
                    plc.error = None;
                }
                if let Some(s) = super::xref_ui::section(ui, &plc.xref) {
                    jump = Some(s);
                }
                if let Some(looped) = plc.looped.as_mut().filter(|_| plc.running)
                    && let Some(l) = monitor(ui, looped, &mut plc.cpu, &plc.text)
                {
                    plc.goto_line = Some(l);
                }
                if let Some(spot) = plc
                    .reveal
                    .as_deref()
                    .and_then(|want| spots.iter().find(|s| s.0 == want))
                {
                    ui.scroll_to_rect(spot.1, Some(egui::Align::Center));
                    plc.reveal = None;
                }
                // A control scrolled out of the window gets no ring: it would lie on
                // whatever is drawn in its place (PC2-291).
                spots.retain(|s| s.3 || ui.is_rect_visible(s.1));
            });
        if !open {
            self.wb.live.plc.window = false;
        }
        if typed {
            self.learn_signal("plc_program_typed");
        }
        for (id, rect, label, clicked) in spots {
            self.anchor_clicked(id, rect, label, clicked);
        }
        if let Some(symbol) = jump
            && let Some(page) = self
                .backend
                .document()
                .and_then(|d| d.project().symbol(symbol))
                .map(|s| s.page)
        {
            self.jump(
                novo_xref::Place {
                    page,
                    symbol: Some(symbol),
                },
                true,
            );
        }
        match action {
            Some(PlcAction::Open) => self.plc_open_file(),
            Some(PlcAction::Save) => self.plc_save_file(),
            Some(PlcAction::ImportXml) => self.plc_import_xml(),
            Some(PlcAction::ExportXml) => self.plc_export_xml(),
            Some(PlcAction::Stop) => {
                self.wb.live.plc.running = false;
                self.wb.live.invalidate();
            }
            Some(PlcAction::Run) => {
                let (Some(doc), Some(view)) =
                    (self.backend.document(), self.canvas.schematic_ref())
                else {
                    return;
                };
                let project = doc.project();
                self.wb.live.plc.run(project, view.editor.catalog.library());
                self.wb.live.invalidate();
                if self.wb.live.plc.running {
                    self.learn_signal("plc_program_run");
                }
            }
            Some(PlcAction::FromDrawing) => {
                let (Some(doc), Some(view)) =
                    (self.backend.document(), self.canvas.schematic_ref())
                else {
                    return;
                };
                let project = doc.project();
                let index = PlcIndex::build(project, view.editor.catalog.library());
                let result = super::skeleton::skeleton(&index.io_rows(project));
                let plc = &mut self.wb.live.plc;
                match result {
                    Ok(text) => {
                        plc.replace_text(text);
                        plc.path = None;
                        plc.error = None;
                    }
                    Err(e) => plc.error = Some(e),
                }
            }
            Some(PlcAction::BenchFromIo) => {
                let (Some(doc), Some(view)) =
                    (self.backend.document(), self.canvas.schematic_ref())
                else {
                    return;
                };
                let project = doc.project();
                let index = PlcIndex::build(project, view.editor.catalog.library());
                let result = super::bench_from_io::script(&index.io_rows(project));
                let bench = &mut self.wb.live.plc.bench;
                match result {
                    Ok(text) => bench.set_script(text),
                    Err(e) => bench.set_note(e),
                }
            }
            Some(PlcAction::Apply) => {
                let (Some(doc), Some(view)) =
                    (self.backend.document(), self.canvas.schematic_ref())
                else {
                    return;
                };
                let project = doc.project();
                self.wb
                    .live
                    .plc
                    .apply_change(project, view.editor.catalog.library());
                self.wb.live.invalidate();
            }
            None => {}
        }
    }
}

enum PlcAction {
    FromDrawing,
    BenchFromIo,
    Apply,
    Open,
    Save,
    ImportXml,
    ExportXml,
    Stop,
    Run,
}

/// The character index where 1-based `line` of `text` starts (the end of the text past the last).
fn line_start_char(text: &str, line: u32) -> usize {
    let mut chars = 0;
    for (i, l) in text.split_inclusive('\n').enumerate() {
        if i + 1 == line as usize {
            return chars;
        }
        chars += l.chars().count();
    }
    chars
}

/// The answer of a "Why?" click: the statements that write the variable, with what they read.
fn why_block(
    ui: &mut egui::Ui,
    rt: &novo_sim::program::Runtime,
    cpu: &mut CpuUi,
    text: &str,
) -> Option<u32> {
    let mut goto = None;
    let name = cpu.why_name.clone()?;
    let now = rt.value_of(&name).map_or(String::new(), |v| v.to_string());
    ui.horizontal(|ui| {
        ui.strong(format!("Why is {name} {now}?"));
        if ui.small_button("Close").clicked() {
            cpu.why_name = None;
        }
    });
    let found = novo_sim::program::why::why(text, rt, &name);
    if found.is_empty() {
        ui.weak("No statement of the program writes it: it is an input, a block output or only set from outside.");
        return None;
    }
    for w in &found {
        ui.horizontal(|ui| {
            ui.weak(format!("line {}", w.line));
            if ui.small_button("Go to line").clicked() {
                goto = Some(w.line);
            }
        });
        ui.monospace(&w.text);
        if w.operands.is_empty() {
            ui.weak("reads nothing");
        } else {
            let list: Vec<String> = w
                .operands
                .iter()
                .map(|(n, v)| format!("{n} = {v}"))
                .collect();
            ui.label(format!("reads {}", list.join(", ")));
        }
    }
    ui.weak("A statement inside IF or CASE only runs when its condition holds; the conditions are further up in the text.");
    goto
}

/// The ladder with power flow, and the variables.
fn monitor(ui: &mut egui::Ui, looped: &mut ClosedLoop, cpu: &mut CpuUi, text: &str) -> Option<u32> {
    let runtime = looped.bench.runtime();
    let rungs = runtime.program().rungs.clone();
    if !rungs.is_empty() {
        ui.separator();
        widgets::section_label(ui, "Ladder");
        for rung in &rungs {
            ui.weak(&rung.title);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                elements(ui, runtime, &rung.elements);
            });
        }
    }
    ui.separator();
    widgets::section_label(ui, "Variables");
    let watch = runtime.watch();
    let words: Vec<Address> = runtime
        .program()
        .addresses
        .iter()
        .copied()
        .filter(|a| a.space == Space::Input && a.size != Size::Bit)
        .collect();
    let mut trend = None;
    ui.horizontal_wrapped(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut cpu.watch_filter)
                .hint_text("Filter variables")
                .desired_width(110.0),
        );
        ui.weak("Click a name to write it:");
        ui.label(if cpu.watch_pick.is_empty() {
            "none picked".to_owned()
        } else {
            cpu.watch_pick.clone()
        });
        let field = ui.add(
            egui::TextEdit::singleline(&mut cpu.watch_value)
                .hint_text("New value")
                .desired_width(90.0),
        );
        if std::mem::take(&mut cpu.watch_focus) {
            field.request_focus();
        }
        let can = !cpu.watch_pick.is_empty() && !cpu.watch_value.trim().is_empty();
        if ui.add_enabled(can, egui::Button::new("Write")).clicked() {
            let ctrl = looped.bench.controller_mut();
            cpu.watch_note = ctrl
                .runtime_mut()
                .write_text(&cpu.watch_pick, &cpu.watch_value)
                .err();
            if cpu.watch_note.is_none() {
                // Written: the table now shows the value, the field is free for the next one.
                cpu.watch_value.clear();
            }
        }
    });
    if let Some(note) = &cpu.watch_note {
        note_row(
            ui,
            Severity::Red,
            false,
            "Could not write the value",
            std::slice::from_ref(note),
        );
    } else {
        ui.weak("Write TRUE, 12, 2.5 or T#2s by type. A written value stays until the program writes it again; an input at a drawn address is read from the field again on the next scan. It is not part of a recording, so a replay of this run can differ.");
    }
    let goto = why_block(ui, looped.bench.runtime(), cpu, text);
    let needle = cpu.watch_filter.trim().to_lowercase();
    egui::Grid::new("plc_watch").striped(true).show(ui, |ui| {
        for w in watch
            .iter()
            .filter(|w| needle.is_empty() || w.name.to_lowercase().contains(&needle))
        {
            if ui
                .selectable_label(cpu.watch_pick == w.name, &w.name)
                .clicked()
            {
                cpu.watch_pick = w.name.clone();
                cpu.watch_note = None;
                cpu.watch_focus = true;
            }
            ui.weak(&w.ty);
            ui.monospace(&w.value);
            ui.weak(w.address.map(|a| a.to_string()).unwrap_or_default());
            // A block shows all its parameters in one cell; only a plain variable has a trace.
            if !w.value.contains('=') {
                ui.horizontal(|ui| {
                    if ui.small_button("Trend").clicked() {
                        trend = Some(w.name.clone());
                    }
                    if ui
                        .small_button("Why?")
                        .on_hover_text(
                            "The statements that write this variable and what they read now",
                        )
                        .clicked()
                    {
                        cpu.why_name = Some(w.name.clone());
                    }
                });
            }
            ui.end_row();
        }
    });
    if let Some(name) = trend {
        looped.bench.controller_mut().trend_add(&name);
    }
    if !words.is_empty() {
        ui.add_space(4.0);
        widgets::section_label(ui, "Analog inputs (set by hand)");
        for a in words {
            let mut v = looped.bench.runtime().input(a).as_int();
            ui.horizontal(|ui| {
                ui.monospace(a.to_string());
                if novo_theme::kit::integer_field(ui, &mut v, "", i64::MIN..=i64::MAX).changed() {
                    looped.bench.set_analog(a, v);
                }
            });
        }
    }
    goto
}

fn elements(ui: &mut egui::Ui, runtime: &novo_sim::program::Runtime, list: &[Element]) {
    for (i, e) in list.iter().enumerate() {
        if i > 0 {
            ui.weak("—");
        }
        let on = runtime.power(e.probe);
        let colored = |text: String| {
            let t = egui::RichText::new(text).monospace();
            if on {
                t.color(crate::theme::ui_palette().success)
            } else {
                t.color(crate::theme::ui_palette().text_tertiary)
            }
        };
        match &e.kind {
            ElementKind::Contact { text } => {
                ui.label(colored(format!("[{text}]")));
            }
            ElementKind::Coil { text } => {
                ui.label(colored(format!("({text})")));
            }
            ElementKind::Box { text } => {
                ui.label(colored(format!("<{text}>")));
            }
            ElementKind::Branch(branches) => {
                ui.label(colored("{".into()));
                for (n, b) in branches.iter().enumerate() {
                    if n > 0 {
                        ui.weak("|");
                    }
                    elements(ui, runtime, b);
                }
                ui.label(colored("}".into()));
            }
        }
    }
}

/// The scans run with the live view: with it off the circuit is not solved, so the CPU waits.
/// The window says so instead of showing a counter that no longer moves.
fn standing_still_note(running: bool, live_on: bool) -> Option<&'static str> {
    (running && !live_on).then_some("The live view is off, so the program is not scanned. Press Shift+L to switch it on and the CPU carries on where it stopped.")
}

#[cfg(test)]
mod tests {
    use super::standing_still_note;

    #[test]
    fn a_running_program_with_the_live_view_off_says_why_it_stands_still() {
        assert!(standing_still_note(true, false).is_some());
        assert!(standing_still_note(true, true).is_none());
        assert!(standing_still_note(false, false).is_none());
    }

    use super::*;
    use novo_core::{DeviceKind, DeviceTag, Document, Endpoint, Pin, Placement, Point};
    use novo_core::{PotentialKind, SymbolRole};
    use novo_plc::FromKey;
    use novo_plc::card::{CHANNEL, CHANNELS, START_INPUT, START_OUTPUT};

    struct Plant {
        doc: Document,
        start: SymbolId,
        stop: SymbolId,
        coil: SymbolId,
    }

    /// A real PLC card `-A1` (DI 0, DI 1, DQ 0) with a start button on DI 0,
    /// a normally closed stop on DI 1 and a contactor coil on DQ 0.
    fn plant() -> Plant {
        let mut doc = Document::default();
        let ((start, stop, coil), _) = doc
            .transact("Draw", |tx| {
                let page = tx.add_page("1")?;
                let v24 = tx.add_potential("24V", PotentialKind::DcPositive)?;
                let v0 = tx.add_potential("0V", PotentialKind::DcNegative)?;
                let card = tx.add_device_of_kind(DeviceTag::parse("-A1")?, "", DeviceKind::Plc)?;
                tx.set_property(card, CHANNELS, Some(novo_core::Value::from("DI2 DQ1")))?;
                tx.set_property(card, START_INPUT, Some(novo_core::Value::Int(0)))?;
                tx.set_property(card, START_OUTPUT, Some(novo_core::Value::Int(0)))?;
                let k1 = tx.add_device(DeviceTag::parse("-K1")?, "")?;
                let s1 = tx.add_device(DeviceTag::parse("-S1")?, "")?;
                let s2 = tx.add_device(DeviceTag::parse("-S2")?, "")?;
                let dev = |device| SymbolRole::Device {
                    device,
                    main: false,
                };
                let put = |tx: &mut novo_core::Tx<'_>, key: &str, y: f64, pins: usize, role| {
                    let pins = (0..pins)
                        .map(|i| Pin::new(format!("{}", i + 1), 0.0, i as f64 * 8.0))
                        .collect();
                    let id =
                        tx.place_symbol(page, key, Placement::at(Point::new(0.0, y)), pins, role)?;
                    if key.contains("contact") {
                        tx.update::<novo_core::SymbolInstance>(id, |s| {
                            s.pass_through = vec![vec![0, 1]];
                        })?;
                    }
                    Ok::<_, novo_core::ModelError>(id)
                };
                let f24 = put(
                    tx,
                    "t/feed",
                    0.0,
                    2,
                    SymbolRole::PotentialFeed { potential: v24 },
                )?;
                let f0 = put(
                    tx,
                    "t/feed",
                    10.0,
                    2,
                    SymbolRole::PotentialFeed { potential: v0 },
                )?;
                let start = put(tx, "t/contact/no", 20.0, 2, dev(s1))?;
                let stop = put(tx, "t/contact/nc", 30.0, 2, dev(s2))?;
                let di0 = put(tx, "iec/plc/digital_input", 40.0, 1, dev(card))?;
                let di1 = put(tx, "iec/plc/digital_input", 50.0, 1, dev(card))?;
                let dq0 = put(tx, "iec/plc/digital_output", 60.0, 1, dev(card))?;
                for (s, n) in [(di0, "I0.0"), (di1, "I0.1"), (dq0, "Q0.0")] {
                    tx.update::<novo_core::SymbolInstance>(s, |sym| sym.pins[0].name = n.into())?;
                }
                for (s, n) in [(di0, "DI 0"), (di1, "DI 1"), (dq0, "DQ 0")] {
                    tx.set_property(s, CHANNEL, Some(novo_core::Value::from(n)))?;
                }
                let coil = put(tx, "t/coil", 70.0, 2, dev(k1))?;
                tx.connect(Endpoint::pin(f24, 1), Endpoint::pin(start, 0))?;
                tx.connect(Endpoint::pin(f24, 1), Endpoint::pin(stop, 0))?;
                tx.connect(Endpoint::pin(start, 1), Endpoint::pin(di0, 0))?;
                tx.connect(Endpoint::pin(stop, 1), Endpoint::pin(di1, 0))?;
                tx.connect(Endpoint::pin(dq0, 0), Endpoint::pin(coil, 0))?;
                tx.connect(Endpoint::pin(coil, 1), Endpoint::pin(f0, 1))?;
                Ok((start, stop, coil))
            })
            .unwrap();
        Plant {
            doc,
            start,
            stop,
            coil,
        }
    }

    fn scans(plc: &mut PlcRun, p: &Plant, hand: &PoleState, seconds: f64) -> Settled {
        let project = p.doc.project();
        let netlist = project.netlist();
        let mut last = None;
        for _ in 0..(seconds / 0.02).round() as usize {
            last = plc.step(
                project,
                &netlist,
                hand,
                &BTreeSet::new(),
                0.02,
                &novo_sim::Faults::default(),
            );
        }
        last.expect("the program is running")
    }

    #[test]
    fn the_example_program_runs_on_the_io_list_of_a_drawn_card() {
        let p = plant();
        let project = p.doc.project();
        let mut plc = PlcRun {
            text: EXAMPLE.to_owned(),
            ..PlcRun::default()
        };
        plc.run(project, &FromKey);
        assert_eq!(plc.error, None);
        assert!(plc.is_running());
        assert!(plc.notes.is_empty(), "{:?}", plc.notes);

        let mut hand = PoleState::all_open();
        hand.set_all(project, p.stop, true); // NC stop, at rest
        assert!(!scans(&mut plc, &p, &hand, 0.2).energized.contains(&p.coil));

        hand.set_all(project, p.start, true);
        assert!(scans(&mut plc, &p, &hand, 0.2).energized.contains(&p.coil));
        hand.set_all(project, p.start, false);
        assert!(
            scans(&mut plc, &p, &hand, 1.0).energized.contains(&p.coil),
            "the seal-in holds it"
        );
        hand.set_all(project, p.stop, false);
        assert!(!scans(&mut plc, &p, &hand, 0.2).energized.contains(&p.coil));
    }

    #[test]
    fn a_training_plant_runs_on_the_plc_card_of_the_drawing() {
        use novo_examples::plant::demo::DemoKind;
        // The door program on the drawn card: its drive is %Q0.0, which is DQ 0 of the card and
        // drives the coil -K1. The plant's own sensors (%IX0.0 closed switch and so on) have no
        // drawn channel and still reach the program.
        let p = plant();
        let project = p.doc.project();
        let door = DemoKind::SlidingDoor.build().program();
        let mut plc = PlcRun {
            text: door.to_owned(),
            plant: super::super::plant::PlantRun::bound_for_test(DemoKind::SlidingDoor),
            ..PlcRun::default()
        };
        plc.run(project, &FromKey);
        assert_eq!(plc.error, None);
        let hand = PoleState::all_open();
        // At rest the door is closed and the drive is off.
        assert!(!scans(&mut plc, &p, &hand, 0.5).energized.contains(&p.coil));
        // The request button of the plant window is pressed for 0.2 s.
        plc.plant.sim_for_test().set_operator("%IX0.2", true);
        scans(&mut plc, &p, &hand, 0.2);
        plc.plant.sim_for_test().set_operator("%IX0.2", false);
        // The drive runs while the door opens: the coil of the drawing is energised.
        assert!(scans(&mut plc, &p, &hand, 1.0).energized.contains(&p.coil));
        let opening = plc.plant.sim_for_test().demo.status()[0].1.clone();
        assert_ne!(opening, "0 % open", "the door has moved");
        // Open, held 3 s, closed again: the drive is off and the door is shut.
        assert!(!scans(&mut plc, &p, &hand, 20.0).energized.contains(&p.coil));
        assert_eq!(plc.plant.sim_for_test().demo.status()[0].1, "0 % open");
    }

    #[test]
    fn a_latching_program_keeps_the_bound_door_driven_after_the_button_is_released() {
        use novo_examples::plant::demo::DemoKind;
        let p = plant();
        let project = p.doc.project();
        let mut plc = PlcRun {
            text: "PROGRAM Door VAR req AT %IX0.2 : BOOL; open AT %IX0.1 : BOOL; drive AT %QX0.0 : BOOL; run : BOOL; hold : TON; END_VAR hold(IN := open, PT := T#3s); run := (req OR run) AND NOT hold.Q; drive := run;".to_owned(),
            plant: super::super::plant::PlantRun::bound_for_test(DemoKind::SlidingDoor),
            ..PlcRun::default()
        };
        plc.run(project, &FromKey);
        assert_eq!(plc.error, None);
        let hand = PoleState::all_open();
        scans(&mut plc, &p, &hand, 0.5);
        plc.plant.sim_for_test().set_operator("%IX0.2", true);
        scans(&mut plc, &p, &hand, 0.2);
        plc.plant.sim_for_test().set_operator("%IX0.2", false);
        // Fully open at about 2 s and held there; the program lets go 3 s after the end switch.
        scans(&mut plc, &p, &hand, 3.0);
        assert_eq!(plc.plant.sim_for_test().demo.status()[0].1, "100 % open");
        scans(&mut plc, &p, &hand, 6.0);
        assert_eq!(plc.plant.sim_for_test().demo.status()[0].1, "0 % open");
    }

    #[test]
    fn the_cross_reference_joins_program_lines_to_the_drawn_channels() {
        let p = plant();
        let mut x = super::super::xref_ui::XrefUi::default();
        x.refresh(p.doc.project(), &FromKey, EXAMPLE);
        let row = |n: &str| x.rows().iter().find(|r| r.0 == n).cloned().unwrap();
        let start = row("start");
        assert_eq!(start.1.as_deref(), Some("%IX0.0"));
        assert!(start.3, "start is wired to a channel of -A1");
        assert!(row("run").3);
        assert!(!row("delay").3, "a program-only variable has no channel");
        assert!(
            x.free_count() <= 1,
            "DI 1 is named by stop_ok, nothing else is free"
        );
    }

    #[test]
    fn a_dead_input_channel_hides_the_button_from_the_running_program() {
        use novo_sim::inject::{Defect, DefectSet};
        let p = plant();
        let project = p.doc.project();
        let mut plc = PlcRun {
            text: EXAMPLE.to_owned(),
            ..PlcRun::default()
        };
        plc.run(project, &FromKey);
        let tag = project
            .devices()
            .find(|d| {
                !project.symbols_of_device(d.id).is_empty() && d.tag.to_string().contains("A")
            })
            .map(|d| d.tag.to_string())
            .expect("the card");
        let mut set = DefectSet::new();
        set.inject(Defect::PlcInputDead {
            at: format!("{tag}:I0.0"),
        });
        let prepared = set.prepare(project);
        assert!(prepared.problems.is_empty(), "{:?}", prepared.problems);
        let mut hand = PoleState::all_open();
        hand.set_all(project, p.stop, true);
        hand.set_all(project, p.start, true);
        let mut last = None;
        for _ in 0..10 {
            last = plc.step(
                project,
                prepared.netlist(),
                &hand,
                &BTreeSet::new(),
                0.02,
                prepared.faults(),
            );
        }
        assert!(!last.unwrap().energized.contains(&p.coil));
    }

    #[test]
    fn a_mistake_is_reported_and_nothing_starts() {
        let p = plant();
        let mut plc = PlcRun {
            text: "VAR a : BOOL; END_VAR\nb := a;".into(),
            ..PlcRun::default()
        };
        plc.run(p.doc.project(), &FromKey);
        assert!(!plc.is_running());
        let e = plc.error.as_deref().unwrap();
        assert!(
            e.contains("line 2") && e.contains("`b` is not declared"),
            "{e}"
        );
    }

    #[test]
    fn replacing_the_text_keeps_the_old_text_to_bring_back() {
        let mut plc = PlcRun::default();
        plc.replace_text("first".into());
        assert!(plc.previous.is_none(), "an empty box has nothing to keep");
        plc.replace_text("second".into());
        assert_eq!(plc.previous.as_ref().map(|p| p.0.as_str()), Some("first"));
        assert_eq!(plc.text, "second");
    }

    #[test]
    fn a_mistake_after_a_good_run_stops_the_old_program() {
        let p = plant();
        let mut plc = PlcRun {
            text: EXAMPLE.to_owned(),
            ..PlcRun::default()
        };
        plc.run(p.doc.project(), &FromKey);
        assert!(plc.is_running());
        plc.text = "VAR a : BOOL; END_VAR\nb := a;".into();
        plc.run(p.doc.project(), &FromKey);
        assert!(!plc.is_running(), "the old text must not keep running");
        assert!(plc.error.is_some());
    }

    fn cpu(plc: &mut PlcRun) -> &mut novo_sim::program::Controller {
        plc.looped
            .as_mut()
            .expect("the program runs")
            .bench
            .controller_mut()
    }

    #[test]
    fn stopping_the_cpu_drops_the_coil_and_a_warm_start_runs_the_program_again() {
        let p = plant();
        let project = p.doc.project();
        let mut plc = PlcRun {
            text: EXAMPLE.to_owned(),
            ..PlcRun::default()
        };
        plc.run(project, &FromKey);
        let mut hand = PoleState::all_open();
        hand.set_all(project, p.stop, true);
        hand.set_all(project, p.start, true);
        assert!(scans(&mut plc, &p, &hand, 0.2).energized.contains(&p.coil));
        cpu(&mut plc).stop();
        assert!(
            !scans(&mut plc, &p, &hand, 0.2).energized.contains(&p.coil),
            "STOP puts the outputs off even with the start button held"
        );
        cpu(&mut plc).start(novo_sim::program::Restart::Warm);
        assert!(scans(&mut plc, &p, &hand, 0.2).energized.contains(&p.coil));
    }

    #[test]
    fn a_forced_output_closes_the_coil_with_no_start_and_is_a_handover_finding() {
        let p = plant();
        let project = p.doc.project();
        let mut plc = PlcRun {
            text: EXAMPLE.to_owned(),
            ..PlcRun::default()
        };
        plc.run(project, &FromKey);
        let mut hand = PoleState::all_open();
        hand.set_all(project, p.stop, true);
        assert!(!scans(&mut plc, &p, &hand, 0.2).energized.contains(&p.coil));
        assert!(cpu(&mut plc).handover_findings().is_empty());
        assert!(cpu(&mut plc).force("%QX0.0", novo_sim::program::IoValue::Bool(true)));
        assert!(scans(&mut plc, &p, &hand, 0.2).energized.contains(&p.coil));
        assert_eq!(cpu(&mut plc).handover_findings().len(), 1);
        cpu(&mut plc).unforce_all();
        // The seal-in never saw the output, so releasing the force drops the coil again.
        assert!(!scans(&mut plc, &p, &hand, 0.2).energized.contains(&p.coil));
    }

    #[test]
    fn a_new_program_gets_a_fresh_cpu_panel() {
        let p = plant();
        let mut plc = PlcRun {
            text: EXAMPLE.to_owned(),
            ..PlcRun::default()
        };
        plc.run(p.doc.project(), &FromKey);
        cpu(&mut plc).force("%QX0.0", novo_sim::program::IoValue::Bool(true));
        plc.run(p.doc.project(), &FromKey);
        assert!(
            cpu(&mut plc).forces().is_empty(),
            "forces belong to the CPU they were set on"
        );
    }

    #[test]
    fn addresses_with_no_drawn_channel_are_listed() {
        let p = plant();
        let mut plc = PlcRun {
            text: "VAR x AT %IX5.5 : BOOL; q AT %QX2.0 : BOOL; END_VAR q := x;".into(),
            ..PlcRun::default()
        };
        plc.run(p.doc.project(), &FromKey);
        assert!(plc.is_running());
        assert_eq!(plc.notes.len(), 2, "{:?}", plc.notes);
    }
}

#[cfg(test)]
mod height_tests {
    use super::program_height;

    #[test]
    fn the_program_box_grows_with_the_window_and_keeps_its_usual_size() {
        assert_eq!(program_height(400.0, false), 260.0);
        assert_eq!(program_height(400.0, true), 100.0);
        assert_eq!(
            program_height(200.0, true),
            76.0,
            "a short window keeps the least"
        );
        assert!((program_height(1000.0, false) - 450.0).abs() < 1e-3);
        assert!((program_height(1000.0, true) - 250.0).abs() < 1e-3);
    }
}

#[cfg(test)]
mod goto_tests {
    use super::line_start_char;

    #[test]
    fn a_line_starts_after_the_characters_before_it() {
        let t = "ab\ncde\n\nf";
        assert_eq!(line_start_char(t, 1), 0);
        assert_eq!(line_start_char(t, 2), 3);
        assert_eq!(line_start_char(t, 3), 7);
        assert_eq!(line_start_char(t, 4), 8);
        assert_eq!(line_start_char(t, 99), t.chars().count(), "past the end");
        assert_eq!(line_start_char("äö\nx", 2), 3, "characters, not bytes");
    }
}
