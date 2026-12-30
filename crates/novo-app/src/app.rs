//! The main window, laid out as the Workbench of docs/DESIGN.md §3: a thin
//! top bar, the page outline (pinned or a flyout), the canvas with its HUD,
//! toasts for messages, the dialogs and action dispatch. There is no menu
//! bar and no status bar.

// The declaration of every file under app/ is in app/modules.rs: one place to add a file, so
// feature pull requests no longer conflict on this one.
include!("app/modules.rs");

#[cfg(test)]
mod fit_tests;
#[cfg(test)]
mod shell_tests;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use eframe::egui;

use crate::actions::Action;

/// Hover text of the bulk-edit exports (the data to edit, not the reports).
const HANDOVER_HINT: &str = "One folder for the customer: the drawing set, revisions, parts, wire, terminal and cable lists, the commissioning record, safety functions, an Excel workbook, and a contents page that says what is exact and what is an estimate.";
const WORKSHOP_HINT: &str = "One folder for the hand workshop: a bench packet (cover, build order, cut list, ferrules, a tick sheet per schematic page, terminal strip plans), a 1:1 drilling template of each mounting plate (tiled on A4 or A3, with cross hairs, hole sizes and a 100 mm check ruler), one card per door cut-out shape with the distances from the edges, a print-scale check page and the labels.";
const KITTING_HINT: &str = "What to take from the shelf for each build phase and what to buy: bars of DIN rail and duct packed into stock lengths with the saw cut (offcuts on hand used first, the leftovers named), wire reels per size and colour, ferrules, lugs, screws and label sheets with spares, and one shopping list that merges these with the bill of materials. Stock lengths, reels and packs are planning values you set.";
const WORKPACK_HINT: &str = "The build order as half-page work cards for the hand workshop: a tool list, a tick-off sheet, then one card per rail, duct and device (tools, hole positions from the nearest edges, a template at true size where it fits, the wires that end there) and the wires to cut in groups with tick boxes. Positions come from the cabinet layout. Needs a cabinet with a mounting plate.";
const SCALE_CHECK_HINT: &str = "One A4 page with a 100 mm square, a 250 mm ruler and a table from what you measure to the print scale that repairs it. Print it first on the printer you will use for the 1:1 templates. Printed accuracy depends on the printer.";
const BENCH_PACKET_HINT: &str = "One PDF to work from at the bench: a cover with page numbers and what is exact or estimated, the cabinet build order, cut list, ferrules, one tick sheet per schematic page (devices, wires, tests) and the terminal strip plans.";
const ASSEMBLY_HINT: &str = "The shop-floor print pack of every cabinet: build order (rails, ducts, devices, wires, labels), then prepare with the cut list, drill table, mount, wire, label and check, then the wire cutting list. Needs a cabinet with a mounting plate.";
const SHEETS_HINT: &str = "Devices, terminals, wires and cables to edit in Excel. Edit the file in Excel and bring it back with File > Import... > Import spreadsheet. The generated reports are under Export all reports to Excel.";
use novo_core::{Aspect, Command, DeviceTag, ModelError, Outcome, PageId, PageKind};
use pages::PageView;

use crate::backend::{BackendError, PageRow, ProjectBackend, page_rows_reusing};
use crate::canvas::{CanvasView, OpenPage};
use crate::settings::Settings;
use crate::{APP_NAME, PROJECT_EXTENSION, PROJECT_EXTENSIONS};
pub(crate) use input_devices::control_fake as control_pad;
pub(crate) use learn::build_registry as lesson_registry;
use novo_theme::widgets::primary_button;
pub(crate) use revisions::index_rule;
use state::{
    AUTOSAVE_RETRY, FILE_BURST, LESSON_INFO, Leaving, MAX_TOASTS, MESSAGE_HISTORY,
    OUTLINE_MAX_WIDTH, OUTLINE_MIN_WIDTH, OUTLINE_WIDTH, OutlineMode, PIN_OUTLINE_FROM,
    REFUSAL_BURST, TOAST_INFO, TOP_BAR, UpdateCheck,
};
pub use state::{Level, Message, MessageAction, NovoApp};
#[cfg(test)]
use state::{TOAST_ERROR, TOAST_FILE};
use workbench::Workbench;
pub(crate) use workbench::app_runs;

const ABOUT_RELEASES_URL: &str = "https://github.com/Herepiggypiggypiggy/kopercad/releases";
const ABOUT_LICENCE_URL: &str =
    "https://github.com/Herepiggypiggypiggy/kopercad/blob/main/LICENSE-MIT";
const ABOUT_LICENCE_APACHE_URL: &str =
    "https://github.com/Herepiggypiggypiggy/kopercad/blob/main/LICENSE-APACHE";
const ABOUT_NOTICES_URL: &str =
    "https://github.com/Herepiggypiggypiggy/kopercad/blob/main/THIRD_PARTY_NOTICES.txt";

impl eframe::App for NovoApp {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        self.hand_input(ctx, raw_input);
        if let Some(fps) = crate::control::fixed_clock_fps() {
            self.fixed_clock_frames += 1;
            raw_input.time = Some(self.fixed_clock_frames as f64 / fps);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let started = std::time::Instant::now();
        crate::dialogs::remember_owner(&*frame);
        if crate::dialogs::take_native_dialog_ran() {
            let ctx = ui.ctx();
            ctx.request_repaint();
            for ms in [50, 150, 400] {
                ctx.request_repaint_after(std::time::Duration::from_millis(ms));
            }
        }
        crate::display::track(ui.ctx());
        self.wb.live.popup_at_start = egui::Popup::is_any_open(ui.ctx());
        // The window's close button asks like File > Quit does.
        let ctx = ui.ctx().clone();
        if ctx.input(|i| i.viewport().close_requested()) && self.ask_about_recipes_before_closing()
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        if !self.quitting
            && ctx.input(|i| i.viewport().close_requested())
            && self.is_open()
            && self.is_dirty()
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.leave_then(&ctx, Leaving::Quit);
        }
        motion::publish_reduce(ui.ctx(), self.settings.reduce_motion);
        let pass = std::time::Instant::now();
        self.show(ui);
        self.note_frame(pass.elapsed());
        self.open_clicked_links(&ctx);
        if crate::control::scene_wanted() {
            crate::control::publish_scene(self.scene_json(&ctx));
        }
        // The window does not answer while a frame runs, so a long one is a freeze (B7-29).
        // A native file dialog counts too: it blocks the frame that opened it.
        let took = started.elapsed();
        if took >= std::time::Duration::from_secs(1) {
            log::warn!("A frame took {:.1} s", took.as_secs_f64());
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        // The panels of the layout on screen are kept with the rest.
        self.store_layout();
        eframe::set_value(storage, Settings::STORAGE_KEY, &self.settings);
    }

    fn on_exit(&mut self) {
        // Only a process that died leaves a crash marker; a panic the program
        // survived (a failed solver run) is not offered as a crash.
        crate::diag::clear_pending_crash();
        // An answered close ("Don't save") deletes the recovery file; one
        // nobody answered (a shutdown) keeps it, so the next start offers
        // the work back.
        self.close_for_exit(&mut crate::dialogs::save_elsewhere_after_failure);
    }
}

fn is_not_found(e: &BackendError) -> bool {
    matches!(
        e,
        BackendError::Storage(novo_storage::StorageError::Io(io))
            if io.kind() == std::io::ErrorKind::NotFound
    )
}

/// One line for the status bar. Storage errors already name the file and
/// say what is wrong in plain words.
fn describe_error(verb: &str, path: &Path, e: &BackendError) -> String {
    use novo_storage::StorageError as S;
    match e {
        BackendError::Storage(
            S::Locked(_)
            | S::NotAProject(_)
            | S::NewerFormat { .. }
            | S::UnknownRecord { .. }
            | S::ReadOnly(_)
            | S::Corrupt { .. },
        ) => format!("Could not {verb} the project: {e}"),
        // These already name the file the person chose, once.
        BackendError::Storage(S::CannotSave { .. } | S::ReservedName(_)) => {
            format!("Could not {verb}: {e}")
        }
        _ if is_not_found(e) => format!(
            "Could not {verb} {}: the file does not exist",
            path.display()
        ),
        _ => format!("Could not {verb} {}: {e}", path.display()),
    }
}

/// How many unsaved projects the start card lists before folding the rest.
const UNSAVED_SHOWN: usize = 4;

/// "3 minutes ago" style text for a past moment.
fn ago(t: SystemTime) -> String {
    let secs = SystemTime::now()
        .duration_since(t)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    ago_text(secs)
}

fn ago_text(secs: u64) -> String {
    match secs {
        0..60 => "less than a minute ago".to_owned(),
        60..120 => "1 minute ago".to_owned(),
        120..3600 => format!("{} minutes ago", secs / 60),
        3600..7200 => "1 hour ago".to_owned(),
        7200..86400 => format!("{} hours ago", secs / 3600),
        86400..172800 => "1 day ago".to_owned(),
        _ => format!("{} days ago", secs / 86400),
    }
}

/// Where new projects are saved: `<Documents>\KoperCAD` (or the old
/// `NovoElectric` folder if that is where the projects already are). Documents comes
/// from the known-folder lookup, because company PCs often redirect it to
/// OneDrive; it is always inside the user's profile.
fn projects_dir() -> Option<PathBuf> {
    // A profile without a Documents folder (Linux without XDG dirs, a
    // stripped account) still gets a place for exports: the home folder.
    novo_storage::profile::document_dir()
        .or_else(novo_storage::profile::home_dir)
        .map(|docs| crate::migrate::projects_dir_in(&docs))
}

/// `<name>.kopercad`, with the characters Windows forbids in file names replaced.
fn project_file_name(name: &str) -> String {
    let name: String = name
        .trim()
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let name = name.trim_end_matches(['.', ' ']);
    let name = if name.is_empty() { "Untitled" } else { name };
    format!("{name}.{PROJECT_EXTENSION}")
}

/// The name a project has before anyone names it.
fn is_default_name(name: &str) -> bool {
    name.trim().is_empty() || name == "Untitled"
}

/// A file's name without its extension.
fn file_stem(path: &Path) -> Option<String> {
    path.file_stem().map(|s| s.to_string_lossy().into_owned())
}

/// `text` with the full path of `file` cut to its last folder and file name
/// when it is longer than `keep` characters, so a toast about a written file
/// stays on a line or two. The whole path is still on the "Open folder"
/// button's folder.
fn elide_path(text: &str, file: &Path, keep: usize) -> String {
    let full = file.display().to_string();
    if full.chars().count() <= keep || !text.contains(&full) {
        return text.to_owned();
    }
    let name = file.file_name().map(|n| n.to_string_lossy().into_owned());
    let folder = file
        .parent()
        .and_then(Path::file_name)
        .map(|n| n.to_string_lossy().into_owned());
    let short = match (folder, name) {
        (Some(folder), Some(name)) => format!("…/{folder}/{name}"),
        (None, Some(name)) => format!("…/{name}"),
        _ => return text.to_owned(),
    };
    text.replace(&full, &short)
}
