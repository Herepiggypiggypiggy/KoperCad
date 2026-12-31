#[test]
fn relative_times_use_the_singular_for_one() {
    use super::ago_text;
    assert_eq!(ago_text(90), "1 minute ago");
    assert_eq!(ago_text(3700), "1 hour ago");
    assert_eq!(ago_text(90_000), "1 day ago");
    assert_eq!(ago_text(7_300), "2 hours ago");
    assert_eq!(ago_text(200_000), "2 days ago");
}

use super::*;
use crate::backend::{MemoryBackend, OpenReport, StorageBackend, new_document};
use crate::canvas::PlaceholderCanvas;
use novo_core::Document;

/// Opens and saves "files" in memory; `new_project` leaves an unsaved
/// edit so the unsaved-changes flow can be tested.
#[derive(Default)]
struct DirtyBackend {
    document: Option<Document>,
}

impl ProjectBackend for DirtyBackend {
    fn new_project(&mut self, name: &str) -> Result<(), BackendError> {
        let mut doc = new_document(name)?;
        doc.transact("Add page", |tx| tx.add_page("2"))?;
        self.document = Some(doc);
        Ok(())
    }
    fn open(&mut self, _path: &Path) -> Result<OpenReport, BackendError> {
        self.document = Some(new_document("Opened")?);
        Ok(OpenReport::default())
    }
    fn save(&mut self, _path: &Path) -> Result<(), BackendError> {
        if let Some(doc) = &mut self.document {
            doc.mark_saved();
        }
        Ok(())
    }
    fn close(&mut self) -> Result<(), BackendError> {
        self.document = None;
        Ok(())
    }
    fn document(&self) -> Option<&Document> {
        self.document.as_ref()
    }
    fn document_mut(&mut self) -> Option<&mut Document> {
        self.document.as_mut()
    }
}

/// A context with the app's theme and fonts, as `NovoApp::new` sets up.
fn themed_ctx() -> egui::Context {
    let ctx = egui::Context::default();
    novo_theme::apply(&ctx);
    ctx
}

fn app_with(backend: impl ProjectBackend + 'static) -> NovoApp {
    NovoApp::with_settings(
        Box::new(backend),
        Box::new(PlaceholderCanvas::default()),
        Settings::default(),
    )
}

fn key(key: egui::Key, modifiers: egui::Modifiers) -> egui::RawInput {
    egui::RawInput {
        events: vec![egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }],
        ..Default::default()
    }
}

fn frame(ctx: &egui::Context, app: &mut NovoApp, input: egui::RawInput) {
    let mut output = ctx.run_ui(input, |ui| app.show(ui));
    output.textures_delta.clear();
}

#[test]
fn the_default_choice_is_dark_and_standard() {
    let s = Settings::default();
    assert_eq!(s.theme_choice(), novo_theme::ThemeChoice::Dark);
    assert_eq!(s.density_choice(), novo_theme::Density::Standard);
}

#[test]
fn a_saved_choice_is_read_back() {
    let s = Settings {
        appearance_theme: "light".into(),
        appearance_density: "compact".into(),
        ..Default::default()
    };
    assert_eq!(s.theme_choice(), novo_theme::ThemeChoice::Light);
    assert_eq!(s.density_choice(), novo_theme::Density::Compact);
}

#[test]
fn the_chosen_density_reaches_the_controls() {
    let ctx = themed_ctx();
    let mut app = app_with(MemoryBackend::default());
    app.settings.appearance_density = "compact".into();
    frame(&ctx, &mut app, Default::default());
    assert_eq!(
        ctx.global_style().spacing.interact_size.y,
        novo_theme::Density::Compact.metrics().control_height
    );
}

#[test]
fn the_chosen_contrast_reaches_the_egui_styles_and_back() {
    let ctx = themed_ctx();
    let mut app = app_with(MemoryBackend::default());
    app.settings.appearance_contrast = "high".into();
    frame(&ctx, &mut app, Default::default());
    let style = ctx.global_style();
    assert_eq!(
        style.visuals.panel_fill,
        novo_theme::Palette::HIGH_CONTRAST_DARK.panel
    );
    assert_eq!(style.visuals.widgets.inactive.bg_stroke.width, 1.5);
    app.settings.appearance_contrast = String::new();
    frame(&ctx, &mut app, Default::default());
    let style = ctx.global_style();
    assert_eq!(style.visuals.panel_fill, novo_theme::tokens::BG_1);
    assert_eq!(style.visuals.widgets.inactive.bg_stroke.width, 1.0);
}

#[test]
fn the_interface_size_setting_scales_the_ui_once() {
    let ctx = themed_ctx();
    let mut app = app_with(MemoryBackend::default());
    frame(&ctx, &mut app, Default::default());
    assert_eq!(ctx.zoom_factor(), 1.0);
    app.settings.ui_scale = 150;
    // egui takes the new zoom at the end of the pass.
    frame(&ctx, &mut app, Default::default());
    frame(&ctx, &mut app, Default::default());
    assert_eq!(ctx.zoom_factor(), 1.5);
    // Anything else is 100%.
    app.settings.ui_scale = 137;
    frame(&ctx, &mut app, Default::default());
    frame(&ctx, &mut app, Default::default());
    assert_eq!(ctx.zoom_factor(), 1.0);
}

#[test]
fn renders_with_and_without_a_project() {
    let ctx = themed_ctx();
    let mut app = app_with(MemoryBackend::default());
    frame(&ctx, &mut app, Default::default());
    app.run(&ctx, Action::NewProject);
    frame(&ctx, &mut app, Default::default());
    assert!(app.current_page.is_some());
}

#[test]
fn ctrl_n_creates_a_project() {
    let ctx = themed_ctx();
    let mut app = app_with(MemoryBackend::default());
    frame(&ctx, &mut app, key(egui::Key::N, egui::Modifiers::COMMAND));
    assert!(app.is_open());
}

#[test]
fn ctrl_k_opens_the_command_field() {
    let ctx = themed_ctx();
    let mut app = app_with(MemoryBackend::default());
    frame(&ctx, &mut app, key(egui::Key::K, egui::Modifiers::COMMAND));
    assert!(app.wb.field.is_open());
    frame(
        &ctx,
        &mut app,
        key(egui::Key::Escape, egui::Modifiers::NONE),
    );
    assert!(!app.wb.field.is_open());
}

#[test]
fn save_without_a_project_is_ignored() {
    let ctx = themed_ctx();
    let mut app = app_with(MemoryBackend::default());
    app.run(&ctx, Action::SaveProject);
    assert!(app.messages().is_empty());
}

#[test]
fn project_file_names_are_safe_on_windows() {
    assert_eq!(project_file_name("Pump station"), "Pump station.kopercad");
    assert_eq!(project_file_name("A/B: C?"), "A_B_ C_.kopercad");
    assert_eq!(project_file_name(" . "), "Untitled.kopercad");
}

#[test]
fn new_projects_are_saved_under_documents() {
    if let Some(dir) = projects_dir() {
        assert!(dir.ends_with(crate::DATA_DIR_NAME) || dir.ends_with(crate::LEGACY_DATA_DIR_NAME));
        assert!(dir.parent().is_some_and(|p| p.is_absolute()));
    }
}

#[test]
fn closing_a_changed_project_asks_and_cancel_keeps_it() {
    let ctx = themed_ctx();
    let mut app = app_with(DirtyBackend::default());
    app.run(&ctx, Action::NewProject);
    assert!(app.is_dirty());
    app.run(&ctx, Action::CloseProject);
    assert!(app.is_open(), "the question comes first");
    assert!(app.modal_open());
    app.answer_save_changes(&ctx, None);
    assert!(app.is_open());
    assert!(app.is_dirty());
    assert!(!app.modal_open());

    app.run(&ctx, Action::CloseProject);
    app.answer_save_changes(&ctx, Some(false));
    assert!(!app.is_open());
    assert!(!app.modal_open());
}

#[test]
fn quitting_asks_first_and_the_window_stays_open() {
    let ctx = themed_ctx();
    let mut app = app_with(DirtyBackend::default());
    app.run(&ctx, Action::NewProject);
    app.run(&ctx, Action::Quit);
    assert!(app.modal_open());
    assert!(!app.quitting, "nothing closes before the answer");
    app.answer_save_changes(&ctx, Some(false));
    assert!(app.quitting);
    assert!(!app.is_dirty());

    // Nothing unsaved: no question.
    let mut clean = app_with(DirtyBackend::default());
    clean.run(&ctx, Action::Quit);
    assert!(!clean.modal_open());
    assert!(clean.quitting);
}

#[test]
fn dont_save_and_save_both_replace_the_project() {
    let ctx = themed_ctx();
    let mut app = app_with(DirtyBackend::default());
    app.run(&ctx, Action::NewProject);
    app.project_path = Some(PathBuf::from("plant.novo"));
    app.leave_then(&ctx, Leaving::OpenPath(PathBuf::from("other.novo")));
    assert!(app.modal_open());
    assert_eq!(app.project_path, Some(PathBuf::from("plant.novo")));
    app.answer_save_changes(&ctx, Some(true));
    assert_eq!(app.project_path, Some(PathBuf::from("other.novo")));
    assert!(!app.modal_open());
}

/// "Open a copy" of a backup with unsaved edits asks first, and Cancel leaves no file.
#[test]
fn opening_a_backup_copy_asks_about_unsaved_edits_first() {
    let ctx = themed_ctx();
    let dir = tempfile::tempdir().unwrap();
    let kept = dir.path().join("100.kopercad");
    std::fs::write(&kept, b"kept").unwrap();
    let backup = novo_storage::Backup {
        path: kept,
        made: 100,
        bytes: 4,
    };
    let mut app = app_with(DirtyBackend::default());
    app.run(&ctx, Action::NewProject);
    app.project_path = Some(dir.path().join("plant.kopercad"));
    let files = || std::fs::read_dir(dir.path()).unwrap().count();
    app.open_backup_copy(&backup);
    assert!(app.modal_open());
    assert_eq!(files(), 1, "no copy before the answer");
    app.answer_save_changes(&ctx, None);
    assert!(!app.modal_open());
    assert_eq!(files(), 1, "Cancel leaves no file");
    app.open_backup_copy(&backup);
    // Saving cleans up old backups: the chosen one may be gone by the time of the copy.
    std::fs::remove_file(&backup.path).unwrap();
    app.answer_save_changes(&ctx, Some(true));
    assert_eq!(
        files(),
        1,
        "the copy, made from what was read when it was chosen"
    );
}

#[test]
fn a_refused_save_names_the_chosen_file_once() {
    use novo_storage::StorageError as S;
    let path = Path::new("D:/plans/nofolder/x.kopercad");
    for (error, needle) in [
        (
            S::CannotSave {
                path: path.to_owned(),
                why: "the folder does not exist",
            },
            "the folder does not exist",
        ),
        (S::ReservedName(path.to_owned()), "reserves for devices"),
    ] {
        let text = describe_error("save", path, &BackendError::Storage(error));
        assert!(text.contains(needle), "{text}");
        assert_eq!(text.matches("x.kopercad").count(), 1, "{text}");
        assert!(!text.contains(".saving"), "{text}");
    }
}

#[test]
fn a_failed_read_only_retry_is_not_followed_by_a_claim_that_it_opened() {
    // An empty file is no project: the retry fails too, and the only
    // message is the refusal itself.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("empty.kopercad");
    std::fs::write(&path, b"").unwrap();
    let mut app = storage_app();
    app.open_path(&path);
    assert_eq!(app.project_path, None);
    assert!(
        app.messages
            .iter()
            .all(|m| !m.text.contains("opened read-only")),
        "{:?}",
        app.messages.iter().map(|m| &m.text).collect::<Vec<_>>()
    );
    assert_eq!(std::fs::metadata(&path).unwrap().len(), 0);
}

#[test]
fn a_saved_files_bytes_are_unchanged_until_save() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("plant.novo");
    let ctx = themed_ctx();
    let mut app = storage_app();
    app.run(&ctx, Action::NewProject);
    assert!(app.save_to(&path));
    let saved = std::fs::read(&path).unwrap();

    let page = app.current_page.unwrap();
    let mut open = OpenPage::new(&mut *app.backend, page).unwrap();
    open.transact("Add page", |tx| tx.add_page("2")).unwrap();
    assert!(app.is_dirty());
    assert_eq!(app.saved_state(), "Unsaved changes");
    app.backend.set_autosave_interval(Duration::ZERO);
    for _ in 0..3 {
        app.backend.tick().unwrap();
    }
    assert_eq!(std::fs::read(&path).unwrap(), saved, "no write before Save");

    // Quit, answer "don't save": the file is still as saved.
    app.run(&ctx, Action::Quit);
    app.answer_save_changes(&ctx, Some(false));
    eframe::App::on_exit(&mut app);
    assert_eq!(std::fs::read(&path).unwrap(), saved);
    let mut reopened = storage_app();
    reopened.open_path(&path);
    assert_eq!(page_count(&reopened), 1);
    assert!(
        !reopened.modal_open(),
        "nothing to restore after Don't save"
    );
}

#[test]
fn placeholder_open_reports_an_error() {
    let ctx = themed_ctx();
    let mut app = app_with(MemoryBackend::default());
    app.leave_then(&ctx, Leaving::OpenPath(PathBuf::from("x.novo")));
    assert_eq!(app.messages().last().map(|m| m.level), Some(Level::Error));
    assert!(!app.is_open());
}

#[test]
fn startup_file_is_opened_on_first_frame() {
    let ctx = themed_ctx();
    let mut app = app_with(DirtyBackend::default());
    app.open_on_start(PathBuf::from("plant.novo"));
    frame(&ctx, &mut app, Default::default());
    assert!(app.is_open());
    assert_eq!(app.project_path, Some(PathBuf::from("plant.novo")));
    assert_eq!(
        app.settings().recent_projects,
        vec![PathBuf::from("plant.novo")]
    );
}

#[test]
fn undo_keeps_the_shown_page_valid() {
    let ctx = themed_ctx();
    let mut app = app_with(DirtyBackend::default());
    app.run(&ctx, Action::NewProject);
    let second = app.pages()[1].0;
    app.current_page = Some(second);
    assert!(app.is_enabled(Action::Undo));
    app.run(&ctx, Action::Undo);
    assert_eq!(app.pages().len(), 1);
    assert_ne!(app.current_page, Some(second));
    assert!(app.current_page.is_some());
    assert!(!app.is_dirty());
    assert!(app.is_enabled(Action::Redo));
}

#[test]
fn saving_clears_the_dirty_flag() {
    let ctx = themed_ctx();
    let mut app = app_with(DirtyBackend::default());
    app.run(&ctx, Action::NewProject);
    assert!(app.is_dirty());
    assert!(app.save_to(Path::new("plant.novo")));
    assert!(!app.is_dirty());
    frame(&ctx, &mut app, Default::default());
    assert_eq!(app.window_title, "plant - KoperCAD", "named after its file");
}

/// Which commands a single key press would run.
fn fired_by(app: &NovoApp, key_: egui::Key, modifiers: egui::Modifiers) -> Vec<&'static str> {
    let ctx = themed_ctx();
    let mut fired = Vec::new();
    let mut output = ctx.run_ui(key(key_, modifiers), |ui| {
        fired = app.key_commands(ui.ctx());
    });
    output.textures_delta.clear();
    fired
}

#[test]
fn bare_shortcuts_ignore_extra_modifiers() {
    let ctx = themed_ctx();
    let mut app = app_with(MemoryBackend::default());
    app.run(&ctx, Action::NewProject);
    assert_eq!(
        fired_by(&app, egui::Key::Home, egui::Modifiers::NONE),
        vec!["view.fit"]
    );
    assert!(fired_by(&app, egui::Key::Home, egui::Modifiers::SHIFT).is_empty());
}

#[test]
fn disabled_actions_leave_their_keys_alone() {
    let app = app_with(MemoryBackend::default());
    assert!(fired_by(&app, egui::Key::S, egui::Modifiers::COMMAND).is_empty());
}

#[test]
fn ctrl_y_redoes() {
    let ctx = themed_ctx();
    let mut app = app_with(DirtyBackend::default());
    app.run(&ctx, Action::NewProject);
    app.run(&ctx, Action::Undo);
    assert_eq!(
        fired_by(&app, egui::Key::Y, egui::Modifiers::COMMAND),
        vec!["edit.redo"]
    );
    assert_eq!(
        fired_by(
            &app,
            egui::Key::Z,
            egui::Modifiers::COMMAND | egui::Modifiers::SHIFT
        ),
        vec!["edit.redo"]
    );
}

fn storage_app() -> NovoApp {
    app_with(StorageBackend::default())
}

fn page_count(app: &NovoApp) -> usize {
    app.pages().len()
}

#[test]
fn edits_and_undo_reach_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("plant.novo");
    let ctx = themed_ctx();

    let mut app = storage_app();
    app.run(&ctx, Action::NewProject);
    let page = app.current_page.unwrap();
    let mut open = OpenPage::new(&mut *app.backend, page).unwrap();
    open.transact("Add page", |tx| tx.add_page("2")).unwrap();
    open.transact("Add page", |tx| tx.add_page("3")).unwrap();
    assert!(app.is_dirty());
    assert!(app.save_to(&path));
    assert!(!app.is_dirty());

    app.run(&ctx, Action::Undo);
    assert!(app.is_dirty());
    assert!(app.save_to(&path));
    app.run(&ctx, Action::CloseProject);
    assert!(!app.is_open());

    let mut reopened = storage_app();
    reopened.open_path(&path);
    assert_eq!(page_count(&reopened), 2, "{:?}", reopened.messages());
}

#[test]
fn an_old_novo_file_opens_and_save_as_offers_kopercad() {
    let dir = tempfile::tempdir().unwrap();
    let old = dir.path().join("plant.novo");
    let mut app = storage_app();
    app.run(&themed_ctx(), Action::NewProject);
    assert!(app.save_to(&old));
    app.run(&themed_ctx(), Action::CloseProject);

    let mut reopened = storage_app();
    reopened.open_path(&old);
    assert!(reopened.is_open(), "{:?}", reopened.messages());
    // Plain Save keeps the file it was opened from.
    assert!(reopened.save());
    assert_eq!(reopened.project_path.as_deref(), Some(old.as_path()));
    // The name Save As suggests, and the Open dialog's filter, use the new extension.
    assert_eq!(project_file_name("plant"), "plant.kopercad");
    assert_eq!(PROJECT_EXTENSIONS, ["kopercad", "novo"]);
    let copy = dir.path().join("plant.kopercad");
    assert!(reopened.name_and_save(&copy));
    assert_eq!(reopened.project_path.as_deref(), Some(copy.as_path()));
    assert!(old.exists() && copy.exists());
}

#[test]
fn a_damaged_file_opens_as_a_recovered_copy_and_the_original_is_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("plant.novo");
    let mut app = storage_app();
    app.run(&themed_ctx(), Action::NewProject);
    {
        let page = app.current_page.unwrap();
        let mut open = OpenPage::new(&mut *app.backend, page).unwrap();
        for n in 2..=150 {
            open.transact("Add page", |tx| tx.add_page(n.to_string()))
                .unwrap();
        }
    }
    assert!(app.save_to(&path));
    app.run(&themed_ctx(), Action::CloseProject);
    let bytes = std::fs::read(&path).unwrap();
    let cut = &bytes[..bytes.len() * 6 / 10];
    std::fs::write(&path, cut).unwrap();

    let mut reopened = storage_app();
    reopened.open_path(&path);
    let copy = dir.path().join("plant.recovered.novo");
    assert!(reopened.is_open(), "{:?}", reopened.messages());
    assert_eq!(reopened.project_path.as_deref(), Some(copy.as_path()));
    assert!(page_count(&reopened) > 1 && page_count(&reopened) < 150);
    let warning = reopened
        .messages()
        .iter()
        .find(|m| m.level == Level::Warning)
        .expect("a warning says what happened");
    assert!(warning.text.contains("damaged"), "{}", warning.text);
    assert!(warning.text.contains("was not changed"), "{}", warning.text);
    assert_eq!(
        std::fs::read(&path).unwrap(),
        cut,
        "the original is untouched"
    );
}

#[test]
fn a_file_cut_at_any_point_is_recovered_or_refused_in_words() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("plant.novo");
    let mut app = storage_app();
    app.run(&themed_ctx(), Action::NewProject);
    {
        let page = app.current_page.unwrap();
        let mut open = OpenPage::new(&mut *app.backend, page).unwrap();
        for n in 2..=60 {
            open.transact("Add page", |tx| tx.add_page(n.to_string()))
                .unwrap();
        }
    }
    assert!(app.save_to(&path));
    app.run(&themed_ctx(), Action::CloseProject);
    let bytes = std::fs::read(&path).unwrap();
    for percent in [10, 25, 50, 75, 90] {
        let cut = &bytes[..bytes.len() * percent / 100];
        std::fs::write(&path, cut).unwrap();
        let mut reopened = storage_app();
        reopened.open_path(&path);
        let said = reopened
            .messages()
            .iter()
            .map(|m| m.text.clone())
            .collect::<Vec<_>>()
            .join(" | ");
        assert!(
            reopened.is_open() || !said.is_empty(),
            "{percent}%: neither opened nor explained"
        );
        if reopened.is_open() {
            assert!(said.contains("damaged"), "{percent}%: {said}");
        }
        assert_eq!(std::fs::read(&path).unwrap(), cut, "{percent}%: untouched");
    }
}

#[test]
fn saving_into_a_missing_folder_or_over_a_directory_says_why() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = storage_app();
    app.run(&themed_ctx(), Action::NewProject);
    for target in [
        dir.path().join("no-such-folder").join("plant.kopercad"),
        dir.path().to_owned(),
    ] {
        let before = app.messages().len();
        assert!(!app.save_to(&target), "{}", target.display());
        let last = app.messages().last().expect("an error is shown");
        assert!(app.messages().len() > before);
        assert_eq!(last.level, Level::Error);
        assert!(!last.text.is_empty());
    }
    assert!(app.is_dirty() || app.is_open());
}

#[cfg(unix)]
#[test]
fn saving_into_a_read_only_folder_says_why() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let locked = dir.path().join("locked");
    std::fs::create_dir(&locked).unwrap();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o555)).unwrap();
    // A superuser ignores the mode: only meaningful when writing fails.
    if std::fs::write(locked.join("probe"), b"x").is_ok() {
        return;
    }
    let mut app = storage_app();
    app.run(&themed_ctx(), Action::NewProject);
    assert!(!app.save_to(&locked.join("plant.kopercad")));
    let last = app.messages().last().expect("an error is shown");
    assert_eq!(last.level, Level::Error);
    assert!(!locked.join("plant.kopercad").exists());
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn a_recovery_write_that_fails_at_shutdown_is_shown_and_saves_elsewhere() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("plant.kopercad");
    let copy = dir.path().join("rescued.kopercad");
    let ctx = themed_ctx();
    let mut backend = StorageBackend::default();
    backend.fail_writes = true;
    let mut app = app_with(backend);
    app.run(&ctx, Action::NewProject);
    assert!(app.save_to(&path));
    let page = app.current_page.unwrap();
    let mut open = OpenPage::new(&mut *app.backend, page).unwrap();
    open.transact("Add page", |tx| tx.add_page("2")).unwrap();
    assert!(app.is_dirty());

    let mut asked = Vec::new();
    let rescue = copy.clone();
    app.close_for_exit(&mut |why, name| {
        asked.push((why.to_owned(), name.to_owned()));
        Some(rescue.clone())
    });
    assert_eq!(asked.len(), 1, "the person is told once");
    assert!(asked[0].0.contains("plant"), "{}", asked[0].0);
    assert!(
        asked[0]
            .0
            .contains("could not keep them for the next start ("),
        "{}",
        asked[0].0
    );
    assert!(
        asked[0].0.contains("recovery file cannot be written"),
        "{}",
        asked[0].0
    );
    assert!(!asked[0].0.contains("stays open"), "{}", asked[0].0);
    assert!(copy.exists(), "the work was saved to the chosen file");
    assert!(!app.is_open() || !app.is_dirty());
}

#[test]
fn a_failed_save_elsewhere_names_the_file_and_asks_again() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("plant.kopercad");
    let bad = dir.path().join("no-such-folder").join("copy.kopercad");
    let good = dir.path().join("rescued.kopercad");
    let ctx = themed_ctx();
    let mut backend = StorageBackend::default();
    backend.fail_writes = true;
    let mut app = app_with(backend);
    app.run(&ctx, Action::NewProject);
    assert!(app.save_to(&path));
    let page = app.current_page.unwrap();
    let mut open = OpenPage::new(&mut *app.backend, page).unwrap();
    open.transact("Add page", |tx| tx.add_page("2")).unwrap();

    let mut questions = Vec::new();
    let mut answers = vec![good.clone(), bad.clone()];
    app.close_for_exit(&mut |why, _| {
        questions.push(why.to_owned());
        answers.pop()
    });
    assert_eq!(questions.len(), 2, "{questions:?}");
    assert!(
        questions[1].contains("Saving to") && questions[1].contains("copy.kopercad failed"),
        "{}",
        questions[1]
    );
    assert!(good.exists());
}

#[test]
fn declining_the_save_elsewhere_still_lets_the_program_exit() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("plant.kopercad");
    let ctx = themed_ctx();
    let mut backend = StorageBackend::default();
    backend.fail_writes = true;
    let mut app = app_with(backend);
    app.run(&ctx, Action::NewProject);
    assert!(app.save_to(&path));
    let page = app.current_page.unwrap();
    let mut open = OpenPage::new(&mut *app.backend, page).unwrap();
    open.transact("Add page", |tx| tx.add_page("2")).unwrap();
    let mut asked = 0;
    app.close_for_exit(&mut |_, _| {
        asked += 1;
        None
    });
    assert_eq!(asked, 1);
}

#[test]
fn a_crash_offers_the_unsaved_work_back() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("plant.novo");
    crate::backend::tests::crash_after_autosave(&path);
    let ctx = themed_ctx();

    let mut app = storage_app();
    app.open_path(&path);
    assert_eq!(page_count(&app), 2);
    assert!(app.modal_open(), "the recovery question blocks the window");
    frame(&ctx, &mut app, key(egui::Key::N, egui::Modifiers::COMMAND));
    assert_eq!(page_count(&app), 2, "shortcuts wait for the answer");

    app.resolve_recovery(true);
    assert!(!app.modal_open());
    assert_eq!(page_count(&app), 3);
    assert!(app.is_dirty(), "restored work still needs a save");
    frame(&ctx, &mut app, Default::default());
    assert_eq!(app.window_title, "Plant - KoperCAD");
}

#[test]
fn an_unsaved_new_project_is_offered_back_after_a_crash() {
    let dir = tempfile::tempdir().unwrap();
    crate::backend::tests::crash_untitled(dir.path());
    let ctx = themed_ctx();
    let mut app = app_with(StorageBackend::with_untitled_dir(dir.path()));
    frame(&ctx, &mut app, Default::default());
    assert!(app.is_open());
    assert!(app.modal_open());
    app.resolve_recovery(true);
    assert_eq!(page_count(&app), 2);
    assert_eq!(app.project_path, None);
    assert!(app.is_dirty());

    // Discarding instead leaves no project open.
    let dir = tempfile::tempdir().unwrap();
    crate::backend::tests::crash_untitled(dir.path());
    let mut app = app_with(StorageBackend::with_untitled_dir(dir.path()));
    frame(&ctx, &mut app, Default::default());
    app.resolve_recovery(false);
    assert!(!app.is_open());
}

#[test]
fn opening_a_missing_recent_file_forgets_it() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("gone.novo");
    let mut app = storage_app();
    app.settings.remember_recent(&path);
    app.open_path(&path);
    assert!(app.settings().recent_projects.is_empty());
    let last = app.messages().last().unwrap();
    assert_eq!(last.level, Level::Error);
    assert!(last.text.contains("does not exist"), "{}", last.text);
}

#[test]
fn a_file_open_elsewhere_is_reported_plainly() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("plant.novo");
    let ctx = themed_ctx();
    let mut first = storage_app();
    first.run(&ctx, Action::NewProject);
    assert!(first.save_to(&path));

    let mut second = storage_app();
    second.open_path(&path);
    assert!(!second.is_open());
    let text = &second.messages().last().unwrap().text;
    assert!(text.contains("already open"), "{text}");
}

fn sized(width: f32) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(width, 800.0),
        )),
        ..Default::default()
    }
}

#[test]
fn naming_a_project_sets_its_name_and_its_file_together() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = themed_ctx();
    let mut app = app_with(crate::backend::StorageBackend::with_untitled_dir(
        dir.path().join("untitled"),
    ));
    app.run(&ctx, Action::NewProject);
    assert_eq!(app.project_name().as_deref(), Some("Untitled"));

    let plant = dir.path().join("Plant.novo");
    assert!(app.name_and_save(&plant));
    let name = |app: &NovoApp| {
        app.backend
            .document()
            .unwrap()
            .project()
            .info()
            .name
            .clone()
    };
    assert_eq!(name(&app), "Plant");
    assert_eq!(app.project_name().as_deref(), Some("Plant"));

    // Saved under another name, a project named after its file follows.
    let mill = dir.path().join("Mill.novo");
    assert!(app.name_and_save(&mill));
    assert_eq!(name(&app), "Mill");

    // A name the user chose is kept whatever the file is called.
    app.backend
        .document_mut()
        .unwrap()
        .transact("Rename", |tx| {
            tx.set_info(|i| i.name = "Water works".into())
        })
        .unwrap();
    assert!(app.name_and_save(&dir.path().join("copy.novo")));
    assert_eq!(name(&app), "Water works");

    // A file saved before naming set the name shows its file name.
    app.backend
        .document_mut()
        .unwrap()
        .transact("Reset", |tx| tx.set_info(|i| i.name = "Untitled".into()))
        .unwrap();
    assert_eq!(app.project_name().as_deref(), Some("copy"));
}

#[test]
fn the_outline_pins_on_wide_windows_unless_chosen() {
    let ctx = themed_ctx();
    let mut app = app_with(MemoryBackend::default());
    app.run(&ctx, Action::NewProject);
    frame(&ctx, &mut app, sized(1366.0));
    assert!(!app.outline_pinned());
    frame(&ctx, &mut app, sized(1920.0));
    assert!(app.outline_pinned());

    app.run(&ctx, Action::PinOutline);
    assert_eq!(app.settings().outline_pinned, Some(false));
    frame(&ctx, &mut app, sized(1920.0));
    assert!(!app.outline_pinned());
}

fn click_at(pos: egui::Pos2) -> egui::RawInput {
    let mut input = sized(1366.0);
    input.events = vec![
        egui::Event::PointerMoved(pos),
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        },
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        },
    ];
    input
}

#[test]
fn the_breadcrumb_page_opens_the_flyout_and_a_canvas_click_closes_it() {
    let ctx = themed_ctx();
    let mut app = app_with(MemoryBackend::default());
    app.run(&ctx, Action::NewProject);
    frame(&ctx, &mut app, sized(1366.0));
    assert!(!app.outline_pinned());
    let link = app.breadcrumb_link.as_ref().expect("page link").rect;

    frame(&ctx, &mut app, click_at(link.center()));
    assert!(app.outline_open, "the breadcrumb click opens the flyout");
    frame(&ctx, &mut app, sized(1366.0));
    assert!(app.outline_open, "and it stays open the next frame");

    // A click on the canvas, away from the flyout, closes it.
    frame(&ctx, &mut app, click_at(egui::pos2(1000.0, 500.0)));
    frame(&ctx, &mut app, sized(1366.0));
    assert!(!app.outline_open);
}

#[test]
fn the_pages_button_is_in_the_top_bar_and_only_while_the_outline_is_a_flyout() {
    let ctx = themed_ctx();
    let mut app = app_with(MemoryBackend::default());
    app.run(&ctx, Action::NewProject);
    frame(&ctx, &mut app, sized(1366.0));
    let button = app
        .outline_toggle
        .as_ref()
        .expect("the button is drawn")
        .rect;
    assert!(
        button.bottom() <= TOP_BAR,
        "it sits in the top bar, not over the canvas: {button:?}"
    );
    frame(&ctx, &mut app, click_at(button.center()));
    assert!(app.outline_open, "a click opens the flyout");

    // Wide enough to pin the outline: no button, no flyout.
    frame(&ctx, &mut app, sized(1920.0));
    assert!(app.outline_pinned());
    assert!(app.outline_toggle.is_none());
    assert!(!app.outline_open);
}

#[test]
fn the_issue_pill_opens_the_outline_in_issues_mode() {
    let ctx = themed_ctx();
    let mut app = app_with(MemoryBackend::default());
    app.run(&ctx, Action::NewProject);
    frame(&ctx, &mut app, sized(1366.0));
    assert!(!app.outline_pinned());
    let pill = app.wb.issue_ui.pill_rect;
    assert!(pill.is_positive(), "the pill is drawn");

    frame(&ctx, &mut app, click_at(pill.center()));
    frame(&ctx, &mut app, sized(1366.0));
    assert!(app.outline_open, "the pill opens the flyout");
    assert_eq!(app.outline_mode, OutlineMode::Issues);

    // A second click on the pill closes it again.
    frame(&ctx, &mut app, click_at(pill.center()));
    frame(&ctx, &mut app, sized(1366.0));
    assert!(!app.outline_open);

    // F8-style requests (check.problems) open it, never close it.
    app.show_issues(false);
    assert!(app.outline_open);
    app.show_issues(false);
    assert!(app.outline_open, "without toggle it stays open");
}

#[test]
fn focus_mode_toggles_and_closes_the_flyout() {
    let ctx = themed_ctx();
    let mut app = app_with(MemoryBackend::default());
    app.run(&ctx, Action::NewProject);
    app.outline_open = true;
    frame(
        &ctx,
        &mut app,
        key(
            egui::Key::F,
            egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
        ),
    );
    assert!(app.focus_mode);
    assert!(!app.outline_open);
    app.run(&ctx, Action::FocusMode);
    assert!(!app.focus_mode);
}

#[test]
fn live_potentials_toggle_from_the_command_and_survive_frames() {
    let ctx = themed_ctx();
    let mut app = app_with(MemoryBackend::default());
    app.run(&ctx, Action::NewProject);
    assert!(!app.wb.live.on);
    app.run_command(&ctx, "sim.live", None);
    assert!(app.wb.live.on);
    frame(&ctx, &mut app, sized(1366.0));
    app.run_command(&ctx, "sim.live", None);
    assert!(!app.wb.live.on);
}

#[test]
fn escape_steps_back_out_of_the_live_view_and_other_simulate_commands_leave_it() {
    let ctx = themed_ctx();
    let mut app = app_with(MemoryBackend::default());
    app.run(&ctx, Action::NewProject);
    app.run_command(&ctx, "sim.live", None);
    frame(&ctx, &mut app, sized(1366.0));
    // Escape first drops the Why? click mode, then leaves Live.
    app.wb.live.why_mode = true;
    frame(
        &ctx,
        &mut app,
        key(egui::Key::Escape, egui::Modifiers::NONE),
    );
    assert!(app.wb.live.on && !app.wb.live.why_mode);
    frame(
        &ctx,
        &mut app,
        key(egui::Key::Escape, egui::Modifiers::NONE),
    );
    assert!(!app.wb.live.on);
    // Another Simulate command does not leave Live switched on.
    app.run_command(&ctx, "sim.live", None);
    assert!(app.wb.live.on);
    app.run_command(&ctx, "simulate.motor-start", None);
    assert!(!app.wb.live.on);
    // Nor does a change to a workspace Live does not show on.
    app.run_command(&ctx, "sim.live", None);
    app.switch_workspace(crate::app::workspace::Workspace::Cabinet);
    assert!(app.wb.live.on, "the plate shows it too");
    app.switch_workspace(crate::app::workspace::Workspace::Reports);
    assert!(!app.wb.live.on);
}

#[test]
fn escape_closing_the_plc_window_leaves_live_on() {
    let ctx = themed_ctx();
    let mut app = app_with(MemoryBackend::default());
    app.run(&ctx, Action::NewProject);
    app.run_command(&ctx, "sim.plc_program", None);
    for _ in 0..3 {
        frame(&ctx, &mut app, sized(1366.0));
    }
    assert!(app.wb.live.on && app.wb.live.plc.window);
    // The live view came on with the program, and the message says why (B7-153).
    assert!(
        app.messages()
            .iter()
            .any(|m| m.text.contains("Live view switched on for the PLC program")),
        "{:?}",
        app.messages()
    );
    frame(
        &ctx,
        &mut app,
        key(egui::Key::Escape, egui::Modifiers::NONE),
    );
    assert!(!app.wb.live.plc.window, "Escape closes the window");
    assert!(app.wb.live.on, "and the live view stays");
    for _ in 0..3 {
        frame(&ctx, &mut app, sized(1366.0));
    }
    frame(
        &ctx,
        &mut app,
        key(egui::Key::Escape, egui::Modifiers::NONE),
    );
    assert!(!app.wb.live.on, "the next Escape leaves Live");
}

#[test]
fn cabinet_needs_an_open_project() {
    let app = app_with(MemoryBackend::default());
    assert!(!app.is_enabled(Action::ShowCabinet));
    assert!(app.is_enabled(Action::ShowSchematic));
}

#[test]
fn info_toasts_fade_and_errors_stay_until_dismissed() {
    let ctx = themed_ctx();
    let mut app = app_with(MemoryBackend::default());
    app.message(Level::Info, "Saved");
    app.message(Level::Error, "Could not save");
    app.messages[0].at -= TOAST_INFO;
    app.messages[1].at -= TOAST_INFO;
    frame(&ctx, &mut app, Default::default());
    let open = ctx.memory(|m| m.areas().visible_layer_ids());
    assert!(open.iter().any(|l| l.id == egui::Id::new("toasts")));
    app.messages[1].dismissed = true;
    frame(&ctx, &mut app, Default::default());
    frame(&ctx, &mut app, Default::default());
    let open = ctx.memory(|m| m.areas().visible_layer_ids());
    assert!(!open.iter().any(|l| l.id == egui::Id::new("toasts")));
}

/// R2B35-1: a workshop pack writes several files into one folder; three toasts stacked over the
/// table behind them. They share one toast that says how many more there are, and a file in a
/// folder of its own keeps its toast.
#[test]
fn files_written_together_into_one_folder_share_one_toast() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app_with(MemoryBackend::default());
    for name in ["Cut list.pdf", "Labels.pdf", "Ferrules.pdf"] {
        let file = dir.path().join(name);
        std::fs::write(&file, b"%PDF").unwrap();
        app.message_file(format!("Wrote {name}"), &file);
    }
    let other = tempfile::tempdir().unwrap();
    let elsewhere = other.path().join("Plate.pdf");
    std::fs::write(&elsewhere, b"%PDF").unwrap();
    app.message_file("Wrote Plate.pdf", &elsewhere);
    let up: Vec<&Message> = app.messages.iter().filter(|m| !m.dismissed).collect();
    assert_eq!(
        up.len(),
        2,
        "one toast for the folder, one for the other file"
    );
    assert_eq!(up[0].more_files, 2);
    assert_eq!(up[0].text, "Wrote Ferrules.pdf");
    assert_eq!(up[1].more_files, 0);
}

/// Ledger row R2B35-1: the workshop pack's summary names the folder itself and stacked a
/// second toast on the packet's.
#[test]
fn a_message_naming_the_folder_joins_the_toast_of_a_file_in_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app_with(MemoryBackend::default());
    app.message_file("Wrote packet", &dir.path().join("0 Bench packet.pdf"));
    app.message_file("Workshop pack", dir.path());
    let up: Vec<_> = app.messages.iter().filter(|m| !m.dismissed).collect();
    assert_eq!(up.len(), 1);
    assert_eq!(up[0].text, "Workshop pack");
    assert_eq!(up[0].more_files, 1);
}

#[test]
fn the_same_error_renews_one_toast_and_errors_expire() {
    let mut app = app_with(MemoryBackend::default());
    for _ in 0..4 {
        app.message(Level::Error, "Could not find the Documents folder");
    }
    assert_eq!(app.messages.len(), 1);
    assert_eq!(app.messages[0].count, 4);
    app.messages[0].at -= TOAST_ERROR;
    app.message(Level::Error, "Could not find the Documents folder");
    assert_eq!(app.messages.len(), 2, "an expired one is not renewed");
}

#[test]
fn an_exported_file_gets_a_toast_with_the_folder_even_with_the_status_bar() {
    let ctx = themed_ctx();
    let mut app = app_with(MemoryBackend::default());
    assert!(app.status_bar_shown());
    app.message(Level::Info, "Plain info");
    frame(&ctx, &mut app, Default::default());
    let open = ctx.memory(|m| m.areas().visible_layer_ids());
    assert!(!open.iter().any(|l| l.id == egui::Id::new("toasts")));
    app.message_file("Exported /tmp/x/plan.pdf", Path::new("/tmp/x/plan.pdf"));
    frame(&ctx, &mut app, Default::default());
    let open = ctx.memory(|m| m.areas().visible_layer_ids());
    assert!(open.iter().any(|l| l.id == egui::Id::new("toasts")));
    app.messages.last_mut().unwrap().at -= TOAST_FILE;
    frame(&ctx, &mut app, Default::default());
    frame(&ctx, &mut app, Default::default());
    let open = ctx.memory(|m| m.areas().visible_layer_ids());
    assert!(!open.iter().any(|l| l.id == egui::Id::new("toasts")));
}

#[test]
fn the_saved_state_follows_the_project() {
    let ctx = themed_ctx();
    let mut app = app_with(DirtyBackend::default());
    assert_eq!(app.saved_state(), "");
    app.run(&ctx, Action::NewProject);
    assert_eq!(app.saved_state(), "Not saved yet");
    assert!(app.save_to(Path::new("plant.novo")));
    assert_eq!(app.saved_state(), "Saved");
    app.run(&ctx, Action::Undo);
    assert_eq!(app.saved_state(), "Unsaved changes");
}

#[test]
fn start_up_reopens_the_last_project() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("plant.novo");
    let ctx = themed_ctx();
    let mut first = storage_app();
    first.run(&ctx, Action::NewProject);
    assert!(first.save_to(&path));
    first.run(&ctx, Action::CloseProject);

    let mut next = app_with(StorageBackend::default());
    next.settings.last_open = Some(path.clone());
    frame(&ctx, &mut next, Default::default());
    assert_eq!(next.project_path, Some(path));

    // A last project that is gone leaves the start panel, quietly.
    let mut gone = storage_app();
    gone.settings.remember_recent(&dir.path().join("gone.novo"));
    frame(&ctx, &mut gone, Default::default());
    assert!(!gone.is_open());
    assert!(gone.messages().is_empty());
}

#[test]
fn commands_run_through_the_window_reach_storage() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("plant.novo");
    let ctx = themed_ctx();
    let mut app = storage_app();
    let add = || Command::AddPage {
        name: "2".into(),
        title: String::new(),
        kind: Default::default(),
        format: Default::default(),
        structure: Default::default(),
    };
    assert!(app.execute(add()).is_none());
    app.run(&ctx, Action::NewProject);
    assert!(app.save_to(&path));
    app.execute(add()).unwrap().unwrap();
    assert_eq!(page_count(&app), 2);
    assert!(app.save_to(&path));
    app.run(&ctx, Action::CloseProject);

    let mut reopened = storage_app();
    reopened.open_path(&path);
    assert_eq!(page_count(&reopened), 2);
}

#[test]
fn a_repeated_message_becomes_the_newest_one() {
    let mut app = app_with(MemoryBackend::default());
    app.message(Level::Info, "Centred 5 rails, devices unmoved");
    app.message(Level::Info, "Undone");
    app.message(Level::Info, "Centred 5 rails, devices unmoved");
    let last = app.messages.last().unwrap();
    assert_eq!(last.text, "Centred 5 rails, devices unmoved");
    assert_eq!(last.count, 2);
    assert_eq!(app.messages.len(), 2);
}

fn press(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

#[test]
fn text_typed_in_the_frame_of_ctrl_k_reaches_the_command_field() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = crate::app::gate1_tests::Drive::new(dir.path());
    d.frame_held(
        egui::Modifiers::COMMAND,
        vec![
            press(egui::Key::K, egui::Modifiers::COMMAND),
            egui::Event::Text("w".into()),
        ],
    );
    d.frame_held(egui::Modifiers::NONE, vec![egui::Event::Text("ire".into())]);
    assert_eq!(d.app.wb.field.query(), Some("wire"));
}

#[test]
fn a_question_mark_with_no_key_press_opens_the_shortcut_sheet() {
    for events in [
        vec![egui::Event::Text("?".into())],
        vec![press(egui::Key::Slash, egui::Modifiers::SHIFT)],
    ] {
        let dir = tempfile::tempdir().unwrap();
        let mut d = crate::app::gate1_tests::Drive::new(dir.path());
        d.app.open_example();
        d.frame();
        d.frame_with(events);
        d.frame();
        assert!(d.app.wb.shell.shortcuts.open);
    }
}

#[test]
fn a_result_stays_on_the_status_bar_longer_while_a_lesson_runs() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = crate::app::gate1_tests::Drive::new(dir.path());
    d.app.page_filter = "old search".into();
    let ctx = d.ctx.clone();
    assert!(d.app.type_command(
        &ctx,
        novo_workflow::palette::Mode::All,
        "Learn A motor starter"
    ));
    d.frame();
    assert!(
        d.app.page_filter.is_empty(),
        "a new lesson starts unfiltered"
    );
    d.app.message(Level::Info, "Wire numbers: 1 numbered");
    let last = d.app.messages.len() - 1;
    d.app.messages[last].at -= TOAST_INFO * 2;
    assert!(d.app.status_message(&ctx).is_some());
    d.app.messages[last].at -= LESSON_INFO;
    assert!(d.app.status_message(&ctx).is_none());
}

fn held_probe(events: Vec<egui::Event>) -> Vec<egui::Event> {
    let ctx = egui::Context::default();
    let mut out = Vec::new();
    let input = egui::RawInput {
        events,
        ..Default::default()
    };
    let mut o = ctx.run_ui(input, |ui| {
        super::frame::hold_typing_behind_a_click(ui.ctx());
        out = ui.ctx().input(|i| i.events.clone());
    });
    o.textures_delta.clear();
    out
}

/// Typing in the same batch as a click waits one frame, so the box the click focused gets it
/// (any box, not one window's): characters are held, Enter and shortcuts are not.
#[test]
fn typing_in_the_batch_of_a_click_waits_one_frame_and_commands_do_not() {
    let release = egui::Event::PointerButton {
        pos: egui::pos2(10.0, 10.0),
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    };
    let key = |k, m| egui::Event::Key {
        key: k,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: m,
    };
    let ctx = egui::Context::default();
    let first = vec![
        release.clone(),
        key(egui::Key::Num4, egui::Modifiers::NONE),
        egui::Event::Text("4".into()),
        key(egui::Key::Enter, egui::Modifiers::NONE),
        key(egui::Key::K, egui::Modifiers::COMMAND),
    ];
    let mut now = Vec::new();
    let mut next = Vec::new();
    let mut o = ctx.run_ui(
        egui::RawInput {
            events: first,
            ..Default::default()
        },
        |ui| {
            super::frame::hold_typing_behind_a_click(ui.ctx());
            now = ui.ctx().input(|i| i.events.clone());
        },
    );
    o.textures_delta.clear();
    let mut o = ctx.run_ui(egui::RawInput::default(), |ui| {
        super::frame::hold_typing_behind_a_click(ui.ctx());
        next = ui.ctx().input(|i| i.events.clone());
    });
    o.textures_delta.clear();
    assert!(!now.iter().any(|e| matches!(e, egui::Event::Text(_))));
    assert!(now.iter().any(|e| matches!(
        e,
        egui::Event::Key {
            key: egui::Key::Enter,
            ..
        }
    )));
    assert!(now.iter().any(|e| matches!(
        e,
        egui::Event::Key {
            key: egui::Key::K,
            ..
        }
    )));
    assert!(!now.iter().any(|e| matches!(
        e,
        egui::Event::Key {
            key: egui::Key::Num4,
            ..
        }
    )));
    assert!(matches!(
        next.first(),
        Some(egui::Event::Key {
            key: egui::Key::Num4,
            ..
        })
    ));
    assert!(
        next.iter()
            .any(|e| matches!(e, egui::Event::Text(t) if t == "4"))
    );
    // Without a click nothing waits.
    let plain = held_probe(vec![egui::Event::Text("a".into())]);
    assert!(plain.iter().any(|e| matches!(e, egui::Event::Text(_))));
}
