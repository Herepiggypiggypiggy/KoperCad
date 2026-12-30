//! KoperCAD application shell (owned by WS-01).
//!
//! Owns the native window, menus, panels, keyboard shortcuts and the command
//! palette, and wires the other crates together through two hooks:
//!
//! - [`ProjectBackend`]: owns the open [`novo_core::Document`] and opens and
//!   saves it. The project file (`novo-storage`) plugs in here.
//! - [`CanvasView`]: draws and edits the open page through the same document,
//!   so canvas edits share the undo history. The schematic editor
//!   (`novo-editor` on `novo-canvas`) plugs in here as [`EditorCanvas`].
//!
//! [`StorageBackend`] keeps projects in `.kopercad` files (older `.novo` files still open) with autosave and crash
//! recovery. [`MemoryBackend`] and [`PlaceholderCanvas`] stand in for tests
//! and until the canvas is wired.

mod actions;
mod app;
mod backend;
mod canvas;
mod card_press;
mod command_field;
mod control;
pub mod diag;
mod dialogs;
mod display;
mod editor_canvas;
mod font_pack;
mod gpu;
mod keys;
mod migrate;
mod model_canvas;
mod net_trust;
#[cfg(test)]
mod packaging_tests;
mod place_palette;
mod settings;
pub mod splash;
pub mod startup;
pub mod supplier_browser;
mod theme;
mod update_check;

pub use actions::{Action, RESERVED_SHORTCUTS};
pub use app::NovoApp;
pub use backend::{
    BackendError, MemoryBackend, OpenReport, PageRow, ProjectBackend, RecoveryOffer,
    StorageBackend, new_document, page_labels, page_rows,
};
pub use canvas::{CanvasView, OpenPage, PlaceholderCanvas};
pub use editor_canvas::EditorCanvas;
pub use model_canvas::ModelCanvas;

use eframe::egui;

/// Name shown in the window title, menus and dialogs.
pub const APP_NAME: &str = "KoperCAD";

/// The maker, shown as "by KoperVonk" in the About box.
pub const APP_MAKER: &str = "KoperVonk";

/// Name of the per-user folders the app keeps data in: settings and the parts
/// catalog under `%APPDATA%`, new projects under `Documents`.
pub const DATA_DIR_NAME: &str = "KoperCAD";

/// The folder name from before the rename. Old data is moved from it (see the
/// `migrate` module); `%LOCALAPPDATA%\NovoElectric` also keeps this name, see
/// [`data_dir`].
pub const LEGACY_DATA_DIR_NAME: &str = "NovoElectric";

/// File extension of a KoperCAD project file, without the dot.
pub const PROJECT_EXTENSION: &str = novo_storage::PROJECT_EXTENSION;

/// Every extension the Open dialog lists: `.kopercad` and the older `.novo`.
pub const PROJECT_EXTENSIONS: [&str; 2] = novo_storage::PROJECT_EXTENSIONS;

/// Smallest window, in points; narrower and the top bar no longer fits. A
/// 1366 x 768 laptop at 200% scaling offers
/// 683 x 384 points, so the floor has to sit below that or the bottom of the
/// window (status bar) is pushed off the screen.
/// The floor assumes a screen of at least 683 points; on a smaller one
/// (1280 x 720 at 200%) the window is wider than the screen, a trade for
/// keeping the top bar whole.
pub(crate) const MIN_WINDOW: [f32; 2] = [680.0, 320.0];

fn window_icon() -> egui::IconData {
    eframe::icon_data::from_png_bytes(novo_theme::brand::ICON_PNG_256).unwrap_or_default()
}

/// Reads the command line (without the program name): the `--profile-dir
/// <folder>` (or `--profile-dir=<folder>`) flag and the project file to open.
/// The control-mode flags are skipped here; `control` reads them.
fn command_line(
    args: impl Iterator<Item = std::ffi::OsString>,
) -> (Option<std::path::PathBuf>, Option<std::path::PathBuf>) {
    let mut profile = None;
    let mut file = None;
    let mut args = args;
    while let Some(arg) = args.next() {
        if arg == "--profile-dir" {
            profile = args.next().map(std::path::PathBuf::from);
        } else if let Some(dir) = arg.to_str().and_then(|a| a.strip_prefix("--profile-dir=")) {
            profile = Some(std::path::PathBuf::from(dir));
        } else if arg == SAFE_GRAPHICS_FLAG {
            // Read by `apply_profile_flag`; not a project file.
        } else if arg == LESSON_FLAG || arg == DUMP_LESSON_REGISTRY_FLAG {
            // Their value is read by `lesson_flag` and `dump_lesson_registry_if_requested`.
            args.next();
        } else if arg.to_str().is_some_and(|a| {
            a.starts_with(&format!("{LESSON_FLAG}="))
                || a.starts_with(&format!("{DUMP_LESSON_REGISTRY_FLAG}="))
        }) {
            // The same flags written `--lesson=<id>`.
        } else if !control::is_control_arg(&arg) && file.is_none() {
            file = Some(std::path::PathBuf::from(arg));
        }
    }
    (profile.filter(|p| !p.as_os_str().is_empty()), file)
}

/// `--lesson <id>`: start on that lesson (`kopercad-cli lesson preview` uses it, with
/// `KOPERCAD_LESSONS` naming the folder being written).
const LESSON_FLAG: &str = "--lesson";

/// `--dump-lesson-registry <file>`: write the commands, anchors and signals lessons may name to
/// a JSON file and exit, without opening a window (`kopercad-cli lesson lint` reads it).
const DUMP_LESSON_REGISTRY_FLAG: &str = "--dump-lesson-registry";

fn flag_value(
    args: impl Iterator<Item = std::ffi::OsString>,
    flag: &str,
) -> Option<std::ffi::OsString> {
    let mut args = args;
    while let Some(arg) = args.next() {
        if arg == flag {
            return args.next().filter(|v| !v.is_empty());
        }
        if let Some(v) = arg
            .to_str()
            .and_then(|a| a.strip_prefix(&format!("{flag}=")))
        {
            return Some(v.into()).filter(|v: &std::ffi::OsString| !v.is_empty());
        }
    }
    None
}

/// The lesson `--lesson` names, if any.
pub fn lesson_flag() -> Option<String> {
    flag_value(std::env::args_os().skip(1), LESSON_FLAG).and_then(|v| v.into_string().ok())
}

/// With `--dump-lesson-registry <file>` writes the lesson registry and returns the exit code the
/// program ends with; `None` when the flag is absent. `main` calls it first.
pub fn dump_lesson_registry_if_requested() -> Option<i32> {
    let path = flag_value(std::env::args_os().skip(1), DUMP_LESSON_REGISTRY_FLAG)?;
    Some(
        match std::fs::write(&path, app::lesson_registry().to_json()) {
            Ok(()) => 0,
            Err(e) => {
                eprintln!(
                    "cannot write {}: {e}",
                    std::path::Path::new(&path).display()
                );
                1
            }
        },
    )
}

/// Start with the software renderer, for a PC whose graphics driver fails.
const SAFE_GRAPHICS_FLAG: &str = "--safe-graphics";

/// The portable marker (see [`novo_storage::profile::PORTABLE_MARKER`]): the
/// portable zip ships it, and the PC is left clean.
pub use novo_storage::profile::PORTABLE_MARKER;
use novo_storage::profile::portable_beside as portable_profile;

/// Applies the `--profile-dir` flag. `main` calls it before [`diag::init`], so the
/// log and crash files go to the profile folder too; [`run`] repeats it (the
/// first call wins).
pub fn apply_profile_flag() {
    gpu::set_safe_graphics(std::env::args_os().skip(1).any(|a| a == SAFE_GRAPHICS_FLAG));
    if let (Some(dir), _) = command_line(std::env::args_os().skip(1)) {
        novo_storage::profile::set_root(dir);
    } else {
        novo_storage::profile::use_portable_folder();
    }
}

/// Whether this run keeps its files beside the program (see [`PORTABLE_MARKER`]).
pub fn is_portable() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|exe| portable_profile(&exe))
        .is_some_and(|dir| novo_storage::profile::root().as_deref() == Some(dir.as_path()))
}

/// Opens the main window and runs until it is closed.
///
/// A project file passed as the first argument (as Windows does when a
/// `.novo` file is double-clicked) is opened on start.
pub fn run() -> eframe::Result {
    let (profile, startup_file) = command_line(std::env::args_os().skip(1));
    if let Some(dir) = profile {
        novo_storage::profile::set_root(dir);
    }
    let startup_file = startup_file.map(|path| {
        // absolute() rather than canonicalize(): no \\?\ prefix on Windows.
        std::path::absolute(&path).unwrap_or(path)
    });
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(APP_NAME)
            .with_app_id("kopercad")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size(MIN_WINDOW)
            .with_icon(window_icon()),
        renderer: eframe::Renderer::Wgpu,
        wgpu_options: gpu::configuration(),
        // eframe keeps the window settings (`app.ron`) under the user's data
        // folder; with a profile folder they go there too.
        persistence_path: novo_storage::profile::root()
            .map(|r| r.join("roaming").join(DATA_DIR_NAME).join("app.ron")),
        ..Default::default()
    };
    // The first argument names eframe's settings folder; move the old one first.
    migrate::migrate_roaming_data();
    splash::progress(splash::GRAPHICS);
    let mut options = options;
    // A window that is to open maximized is made without it and maximized
    // once it is on screen: see `display::maximize_later`.
    options.window_builder = Some(Box::new(|mut viewport: egui::ViewportBuilder| {
        if viewport.maximized == Some(true) {
            viewport.maximized = None;
            display::maximize_later();
        }
        viewport
    }));
    startup::stage("opening the window and the graphics device");
    eframe::run_native(
        DATA_DIR_NAME,
        options,
        Box::new(move |cc| {
            startup::stage("setting up the first screen");
            // For testing what a failed graphics start looks like: `error` or `panic`.
            match std::env::var("KOPERCAD_FAIL_GRAPHICS").as_deref() {
                Ok("error") => return Err("forced graphics failure: E_OUTOFMEMORY".into()),
                Ok("panic") => panic!("forced graphics failure: E_OUTOFMEMORY"),
                // The window library logs its error and never comes back.
                Ok("hang") => {
                    log::error!(
                        target: "eframe::native::run",
                        "Exiting because of error: forced graphics failure (os error 8)"
                    );
                    loop {
                        std::thread::park();
                    }
                }
                _ => {}
            }
            // The start counts as done once a few frames have been drawn; the
            // marker that tracks it is described in `startup`.
            let frames = std::sync::atomic::AtomicU32::new(0);
            cc.egui_ctx.on_end_pass(
                "kopercad-start-tracking",
                std::sync::Arc::new(move |ui: &mut egui::Ui| {
                    let n = frames.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                    if n == 1 {
                        // Acted on right after the first frame puts the window
                        // on screen, so it is not seen unmaximized.
                        display::maximize_now(ui.ctx());
                    }
                    if n < startup::FRAMES_FOR_DONE {
                        // An idle window would otherwise stop after one frame.
                        ui.ctx().request_repaint();
                    } else if n == startup::FRAMES_FOR_DONE {
                        startup::first_frames_done();
                        splash::finish();
                    }
                }),
            );
            if let Some(port) = control::requested_port() {
                control::install(&cc.egui_ctx, port);
            }
            startup::stage(startup::STAGE_PIPELINES);
            splash::progress(splash::PIPELINES);
            let canvas: Box<dyn CanvasView> = match cc.wgpu_render_state.as_ref() {
                Some(rs) => {
                    let info = rs.adapter.get_info();
                    diag::set_gpu(format!(
                        "{} ({:?}, driver {} {})",
                        info.name, info.backend, info.driver, info.driver_info
                    ));
                    display::install_error_guard(&rs.device);
                    EditorCanvas::install(rs);
                    novo_view3d::widget::install(rs, 1);
                    Box::new(EditorCanvas::default())
                }
                None => {
                    diag::set_gpu("none (no graphics adapter)".to_owned());
                    Box::new(PlaceholderCanvas::default())
                }
            };
            startup::stage("setting up the first screen");
            splash::progress(splash::LOADING);
            let mut backend = match data_dir() {
                Some(dir) => StorageBackend::with_untitled_dir(dir.join("untitled")),
                None => StorageBackend::default(),
            };
            if let Some(dir) = recovery_dir() {
                if let Some(home) = dir.parent() {
                    backend = backend.with_backup_root(home.join("backups"));
                }
                backend = backend.with_recovery_dir(dir);
            }
            let mut app = NovoApp::new(cc, Box::new(backend), canvas);
            if let Some(path) = startup_file {
                app.open_on_start(path);
            }
            if let Some(id) = lesson_flag() {
                app.start_lesson_on_start(id);
            }
            diag::startup_done();
            // From here the driver draws the first frames.
            startup::stage(startup::STAGE_FRAMES);
            splash::progress(splash::FIRST_SCREEN);
            Ok(Box::new(app))
        }),
    )
}

/// The per-user folder for data the app keeps for itself, such as unsaved
/// new projects: `%LOCALAPPDATA%\NovoElectric` on Windows. It keeps the old name because
/// `scripts\run-latest.ps1` and `scripts\build-local.ps1` keep the experimental builds
/// there. Never a system-wide location, so no admin rights are needed.
fn data_dir() -> Option<std::path::PathBuf> {
    use std::path::PathBuf;
    let env = |name| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    let base = if let Some(root) = novo_storage::profile::root() {
        root.join("local")
    } else if cfg!(windows) {
        env("LOCALAPPDATA")?
    } else if cfg!(target_os = "macos") {
        env("HOME")?.join("Library/Application Support")
    } else {
        env("XDG_DATA_HOME").or_else(|| env("HOME").map(|h| h.join(".local/share")))?
    };
    Some(base.join(LEGACY_DATA_DIR_NAME))
}

/// The per-user folder for the recovery files of saved projects:
/// `%LOCALAPPDATA%\KoperCAD\recovery` on Windows. Per user, never a system
/// location. (Before this folder existed recovery files sat beside the
/// project; those are still found.)
fn recovery_dir() -> Option<std::path::PathBuf> {
    use std::path::PathBuf;
    let env = |name| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    let base = if let Some(root) = novo_storage::profile::root() {
        root.join("local")
    } else if cfg!(windows) {
        env("LOCALAPPDATA")?
    } else if cfg!(target_os = "macos") {
        env("HOME")?.join("Library/Application Support")
    } else {
        env("XDG_DATA_HOME").or_else(|| env("HOME").map(|h| h.join(".local/share")))?
    };
    Some(base.join(DATA_DIR_NAME).join("recovery"))
}

/// The per-user folder for things the app can draw again, such as the previews of
/// the Templates and examples screen: `%LOCALAPPDATA%\KoperCAD\cache` on Windows.
/// Per user, never a system location. Everything in it may be deleted.
fn cache_dir() -> Option<std::path::PathBuf> {
    recovery_dir().and_then(|dir| dir.parent().map(|p| p.join("cache")))
}

#[cfg(test)]
mod tests {
    #[test]
    fn window_icon_decodes() {
        let icon = super::window_icon();
        assert_eq!((icon.width, icon.height), (256, 256));
    }
}

#[cfg(test)]
mod command_line_tests {
    use super::command_line;
    use std::ffi::OsString;
    use std::path::PathBuf;

    fn parse(args: &[&str]) -> (Option<PathBuf>, Option<PathBuf>) {
        command_line(args.iter().map(OsString::from))
    }

    #[test]
    fn the_profile_flag_takes_its_value_and_is_not_a_project_file() {
        assert_eq!(
            parse(&["--profile-dir", "C:\\clean", "plant.novo"]),
            (Some("C:\\clean".into()), Some("plant.novo".into()))
        );
        assert_eq!(
            parse(&["--profile-dir=clean", "--control"]),
            (Some("clean".into()), None)
        );
        assert_eq!(parse(&["plant.novo"]), (None, Some("plant.novo".into())));
        assert_eq!(parse(&["--profile-dir="]), (None, None));
    }

    #[test]
    fn the_lesson_flags_take_their_value_and_are_not_a_project_file() {
        assert_eq!(parse(&["--lesson", "wiring-basics"]), (None, None));
        assert_eq!(parse(&["--lesson=wiring-basics"]), (None, None));
        assert_eq!(
            parse(&["--dump-lesson-registry", "r.json", "plant.novo"]),
            (None, Some("plant.novo".into()))
        );
        let value = |args: &[&str], flag| {
            super::flag_value(args.iter().map(OsString::from), flag)
                .map(|v| v.to_string_lossy().into_owned())
        };
        assert_eq!(value(&["--lesson", "a"], "--lesson").as_deref(), Some("a"));
        assert_eq!(value(&["--lesson=b"], "--lesson").as_deref(), Some("b"));
        assert_eq!(value(&["--lesson"], "--lesson"), None);
        assert_eq!(value(&["plant.novo"], "--lesson"), None);
    }

    #[test]
    fn safe_graphics_is_a_flag_not_a_project_file() {
        assert_eq!(parse(&["--safe-graphics"]), (None, None));
        assert_eq!(
            parse(&["--safe-graphics", "plant.kopercad"]),
            (None, Some("plant.kopercad".into()))
        );
    }

    #[test]
    fn a_marker_beside_the_program_makes_the_folder_portable() {
        let dir = std::env::temp_dir().join(format!("kc-portable-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("kopercad.exe");
        assert_eq!(super::portable_profile(&exe), None);
        std::fs::write(dir.join(super::PORTABLE_MARKER), "").unwrap();
        assert_eq!(super::portable_profile(&exe), Some(dir.join("data")));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
