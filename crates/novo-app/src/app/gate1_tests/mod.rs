//! Gate 1 end to end through the whole window, headless: create a project,
//! place a direct-on-line motor starter over two pages through the command
//! field and the editor, wire it, see its terminals, potentials and cross
//! references, save, reopen, compare and export to PDF.

use std::path::Path;

use eframe::egui;
use novo_core::{AnyId, Document, PageId, Point, Project, SymbolId};
use novo_workflow::palette::Mode;

use super::NovoApp;
use crate::actions::Action;
use crate::backend::StorageBackend;
use crate::editor_canvas::EditorCanvas;
use crate::settings::Settings;

/// Pick tolerance for clicks, in millimetres.
const TOL: f64 = 1.0;

pub(super) struct Drive {
    pub(super) ctx: egui::Context,
    pub(super) app: NovoApp,
    /// The macro folder of this drive alone; it goes away with it.
    macros: tempfile::TempDir,
}

impl Drive {
    pub(super) fn new(untitled: &Path) -> Drive {
        let ctx = egui::Context::default();
        novo_theme::apply(&ctx);
        let app = NovoApp::with_settings(
            Box::new(StorageBackend::with_untitled_dir(untitled.to_owned())),
            Box::new(EditorCanvas::default()),
            // The tests were written for the left rail; the bottom bar has
            // tests of its own that switch it back.
            Settings {
                tools_left: true,
                ..Settings::default()
            },
        );
        let macros = tempfile::tempdir().unwrap();
        let mut drive = Drive { ctx, app, macros };
        drive.empty_macro_library();
        drive.frame();
        drive
    }

    /// Gives the app an empty macro folder of its own: not the person's, and not one that another
    /// test, or an earlier run with the same process number, saved a macro in.
    pub(super) fn empty_macro_library(&mut self) {
        self.macros = tempfile::tempdir().unwrap();
        let library = novo_parts::MacroLibrary::new(self.macros.path(), "user");
        self.app.wb.macro_windows.place.library = Some(library.clone());
        self.app.wb.macro_windows.browser =
            super::macros::browser::MacroBrowser::with_library(library);
    }

    pub(super) fn frame_with(&mut self, events: Vec<egui::Event>) {
        self.frame_sized(egui::vec2(1600.0, 900.0), events);
    }

    /// A frame in a window of this size.
    pub(super) fn frame_sized(&mut self, size: egui::Vec2, events: Vec<egui::Event>) {
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            events,
            ..Default::default()
        };
        let app = &mut self.app;
        app.shape_input(&self.ctx, &mut input);
        let mut output = self.ctx.run_ui(input, |ui| app.show(ui));
        output.textures_delta.clear();
    }

    /// A frame with these keys held down.
    pub(super) fn frame_held(&mut self, modifiers: egui::Modifiers, events: Vec<egui::Event>) {
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1600.0, 900.0),
            )),
            events: std::iter::once(egui::Event::ModifiersChanged(modifiers))
                .chain(events)
                .collect(),
            ..Default::default()
        };
        let app = &mut self.app;
        app.shape_input(&self.ctx, &mut input);
        let mut output = self.ctx.run_ui(input, |ui| app.show(ui));
        output.textures_delta.clear();
    }

    pub(super) fn frame(&mut self) {
        self.frame_with(Vec::new());
    }

    pub(super) fn key(&mut self, key: egui::Key, modifiers: egui::Modifiers) {
        self.frame_with(vec![egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }]);
    }

    pub(super) fn doc(&self) -> &Document {
        self.app.document().expect("a project is open")
    }

    fn page(&self) -> PageId {
        self.app.current_page().expect("a page is shown")
    }

    /// I, the query, Enter, then a click on the page: one placement as the
    /// user does it. Returns the new symbol.
    pub(super) fn place(&mut self, query: &str, x: f64, y: f64) -> SymbolId {
        let before: Vec<SymbolId> = self.doc().project().symbols().map(|s| s.id).collect();
        assert!(
            self.app.type_command(&self.ctx.clone(), Mode::Place, query),
            "`{query}` picks a symbol"
        );
        self.click(Point::new(x, y));
        let placed = self
            .doc()
            .project()
            .symbols()
            .map(|s| s.id)
            .find(|id| !before.contains(id))
            .unwrap_or_else(|| panic!("`{query}` placed nothing"));
        // Stacked devices propose their wires; Enter takes each (the
        // editor reads Enter only while the pointer is on the drawing, so
        // the test presses it through the editor).
        while self.has_wire_proposals() {
            let app = &mut self.app;
            let view = app.canvas.schematic().expect("the editor canvas");
            let doc = app.backend.document_mut().expect("a project");
            assert!(view.editor.accept_proposal(doc));
            self.frame();
        }
        self.editor_leave();
        self.frame();
        placed
    }

    pub(super) fn click(&mut self, at: Point) {
        let page = self.page();
        let app = &mut self.app;
        let view = app.canvas.schematic().expect("the editor canvas");
        let doc = app.backend.document_mut().expect("a project");
        view.editor.click(doc, page, at, TOL);
        self.frame();
    }

    pub(super) fn editor_leave(&mut self) {
        if let Some(view) = self.app.canvas.schematic() {
            view.editor.leave_tool();
        }
    }

    fn has_wire_proposals(&self) -> bool {
        self.app
            .canvas
            .schematic_ref()
            .is_some_and(|v| !v.editor.proposals().is_empty())
    }

    /// A wire from one pin to another with the connect tool (W).
    fn wire(&mut self, from: Point, to: Point) {
        self.app
            .run_command(&self.ctx.clone(), "tool.connect", None);
        self.click(from);
        self.click(to);
        self.editor_leave();
        self.frame();
    }

    fn pin(&self, symbol: SymbolId, top: bool) -> Point {
        let sym = self.doc().project().symbol(symbol).expect("symbol");
        let pins: Vec<Point> = (0..sym.pins.len())
            .filter_map(|i| sym.pin_position(u16::try_from(i).ok()?))
            .collect();
        let pick = |a: &&Point, b: &&Point| a.y.total_cmp(&b.y);
        let p = if top {
            pins.iter().min_by(pick)
        } else {
            pins.iter().max_by(pick)
        };
        *p.expect("the symbol has pins")
    }

    pub(super) fn select(&mut self, symbol: SymbolId) {
        let view = self.app.canvas.schematic().expect("editor");
        view.canvas.selection.clear();
        view.canvas.selection.apply(
            [novo_canvas::model::item_id(AnyId::Symbol(symbol))],
            novo_canvas::SelectOp::Replace,
        );
        self.frame();
    }

    fn tag_of(&self, symbol: SymbolId) -> String {
        let project = self.doc().project();
        novo_editor::edit::device_of(project, AnyId::Symbol(symbol))
            .and_then(|d| project.device(d))
            .map(|d| d.tag.to_string())
            .unwrap_or_default()
    }
}

/// What a saved and reopened project must keep: drawing pages, devices,
/// symbols, wires, terminals and potentials, in a comparable form. Opening
/// adds the generated pages a project lacks, so they are left out.
fn summary(project: &Project) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for page in project
        .pages_in_order()
        .into_iter()
        .filter(|p| !matches!(p.kind, novo_core::PageKind::Generated { .. }))
    {
        out.push(format!("page {} {}", page.name, page.title));
    }
    let mut devices: Vec<String> = project.devices().map(|d| d.tag.to_string()).collect();
    devices.sort();
    out.extend(devices.into_iter().map(|t| format!("device {t}")));
    let mut symbols: Vec<String> = project
        .symbols()
        .map(|s| {
            format!(
                "symbol {} {:.1},{:.1} {:?}",
                s.symbol.0, s.placement.origin.x, s.placement.origin.y, s.role
            )
        })
        .collect();
    symbols.sort();
    out.extend(symbols);
    let netlist = project.netlist();
    let mut wires: Vec<String> = project
        .wires()
        .map(|w| {
            format!(
                "wire {:?} {:?} {:?}",
                w.from,
                w.to,
                novo_editor::potential::wire_potential(project, &netlist, w.id)
            )
        })
        .collect();
    wires.sort();
    out.extend(wires);
    let mut terminals: Vec<String> = project
        .terminals()
        .filter_map(|t| project.terminal_designation(t.id))
        .collect();
    terminals.sort();
    out.extend(terminals.into_iter().map(|t| format!("terminal {t}")));
    out
}

/// One frame at egui time `time` seconds, with `events`.
fn frame_at(d: &mut Drive, time: f64, events: Vec<egui::Event>) {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1600.0, 900.0),
        )),
        time: Some(time),
        events,
        ..Default::default()
    };
    let app = &mut d.app;
    let mut output = d.ctx.run_ui(input, |ui| app.show(ui));
    output.textures_delta.clear();
}

fn key_event(key: egui::Key, pressed: bool) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

/// A page with two terminals, one of them next to an earth symbol (not yet
/// wired), and three interruption points out of order.
fn potentials_page(d: &mut Drive) -> (SymbolId, SymbolId, SymbolId, Vec<SymbolId>) {
    use novo_core::{Endpoint, Pin, PotentialKind, SymbolRole};
    let page = d.page();
    let ((t1, t2, earth, jumps), _) = d
        .app
        .backend
        .document_mut()
        .unwrap()
        .transact("setup", |tx| {
            let x1 = tx.add_terminal_strip(novo_core::DeviceTag::parse("-X1")?)?;
            tx.add_potential("PE", PotentialKind::ProtectiveEarth)?;
            let mut terminal = |name: &str, x: f64| {
                let t = tx.add_terminal(x1, name)?;
                tx.place_symbol(
                    page,
                    "iec/terminals/terminal",
                    novo_core::Placement::at(Point::new(x, 100.0)),
                    vec![Pin::new("1", 0.0, -2.5), Pin::new("2", 0.0, 2.5)],
                    SymbolRole::Terminal { terminals: vec![t] },
                )
            };
            let t1 = terminal("1", 100.0)?;
            let t2 = terminal("2", 120.0)?;
            let earth = tx.place_symbol(
                page,
                "iec/earth/protective_earth",
                novo_core::Placement::at(Point::new(100.0, 160.0)),
                vec![Pin::new("PE", 0.0, 0.0)],
                SymbolRole::Unassigned,
            )?;
            let mut jumps = Vec::new();
            for (x, name) in [(300.0, "7"), (260.0, "7"), (220.0, "3")] {
                jumps.push(tx.place_symbol(
                    page,
                    "iec/connectivity/interruption",
                    novo_core::Placement::at(Point::new(x, 40.0)),
                    vec![Pin::new("1", 0.0, 0.0)],
                    SymbolRole::Interruption { name: name.into() },
                )?);
            }
            let _ = Endpoint::pin(t1, 0);
            Ok((t1, t2, earth, jumps))
        })
        .unwrap();
    (t1, t2, earth, jumps)
}

fn interruption_names(d: &Drive, ids: &[SymbolId]) -> Vec<String> {
    ids.iter()
        .map(|&i| match &d.doc().project().symbol(i).unwrap().role {
            novo_core::SymbolRole::Interruption { name } => name.clone(),
            _ => unreachable!(),
        })
        .collect()
}

mod keys;
mod lesson_walk;
mod pages;
mod plc;
mod revisions;
mod selection;
mod settings_parts;
mod window_flow;
mod wiring;

impl Drive {
    /// A plant with a safety relay starts as a person starts it: the emergency stop's reset,
    /// then Start, each button pressed and let go.
    pub(super) fn reset_and_start(&mut self) {
        for code in ["-S60", "-S61"] {
            let buttons: Vec<_> = {
                let project = self.app.backend.document().expect("a project").project();
                project
                    .symbols()
                    .filter(|s| {
                        s.device()
                            .and_then(|id| project.device(id))
                            .is_some_and(|x| x.tag.to_string().ends_with(code))
                    })
                    .map(|s| s.id)
                    .collect()
            };
            assert!(!buttons.is_empty(), "no {code}");
            for _ in 0..2 {
                for &button in &buttons {
                    let closed = self.app.wb.live.poles.is_closed(button, 0);
                    self.app.wb.live.poles.set(button, 0, !closed);
                }
                let project = self.app.backend.document().expect("a project").project();
                self.app.wb.live.solved(project, 0.1);
                self.app.wb.live.solved(project, 0.1);
            }
        }
    }
}
