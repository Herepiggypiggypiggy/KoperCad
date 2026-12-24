//! Creating the window state and its plain accessors.

use super::*;

impl NovoApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        backend: Box<dyn ProjectBackend>,
        canvas: Box<dyn CanvasView>,
    ) -> Self {
        let settings: Settings = cc
            .storage
            .and_then(|s| eframe::get_value(s, Settings::STORAGE_KEY))
            .unwrap_or_default();
        let pack = crate::font_pack::load();
        // PDFs set a line Inter lacks (CJK) in the same pack fonts.
        novo_pdf::set_fallback_fonts(pack.iter().map(|f| f.bytes.clone()).collect());
        novo_theme::apply_with_fonts(
            &cc.egui_ctx,
            settings.theme_choice(),
            settings.density_choice(),
            &pack,
        );
        let mut app = Self::with_settings(backend, canvas, settings);
        app.load_user_keymap();
        app.init_addons();
        app.learn_init_paths();
        app.crash_report = crate::diag::take_pending_crash();
        if std::env::var_os("KOPERCAD_FORCE_PANIC").is_some() {
            // Diagnostics check: the report must appear in the log folder.
            panic!("forced panic (KOPERCAD_FORCE_PANIC is set)");
        }
        app
    }

    pub fn with_settings(
        backend: Box<dyn ProjectBackend>,
        canvas: Box<dyn CanvasView>,
        settings: Settings,
    ) -> Self {
        // Every report output, whether it is listed, exported, paged for the
        // PDF or drawn as a generated page, names the option its rows need.
        novo_reports::set_output_hook(
            machine::with_option_column,
            machine::OPTION_REPORTS,
            machine::option_column_reads(),
        );
        let wb = Workbench::with_recent(&settings.recent_actions);
        let mut backend = backend;
        backend.set_autosave_interval(settings.autosave_interval());
        let mut app = Self {
            backend,
            canvas,
            settings,
            project_path: None,
            opening_file: false,
            example_job: None,
            current_page: None,
            wb,
            messages: Vec::new(),
            show_about: false,
            update_check: UpdateCheck::Idle,
            crash_report: None,
            keymap_notes: Vec::new(),
            show_whats_new: false,
            show_numbers: false,
            standards_open: false,
            emc: emc::EmcState::default(),
            window_title: String::new(),
            open_on_start: None,
            lesson_on_start: None,
            started: false,
            appearance_applied: None,
            next_tick: Instant::now(),
            autosave_failing: false,
            leaving: None,
            quitting: false,
            fixed_clock_frames: 0,
            focus_mode: false,
            workspace: workspace::Workspace::Schematic,
            slot: layout_presets::Slot::Draw,
            schematic_slot: layout_presets::Slot::Draw,
            size_class: None,
            panel_places: Default::default(),
            panel_pending: None,
            cabinet: cabinet::CabinetState::new(),
            split: Default::default(),
            reports_view: Default::default(),
            single_line_view: Default::default(),
            view3d: Default::default(),
            sizing: sizing::SizingState::new(),
            protection: protection::ProtectionState::new(),
            outline_open: false,
            outline_mode: OutlineMode::Pages,
            breadcrumb_link: None,
            outline_toggle: None,
            page_filter: String::new(),
            page_view: PageView::Location,
            tree_filter: super::project_tree::Filter::All,
            ol: outline::OutlineState::new(),
            window_width: 0.0,
            window_height: 0.0,
            window_short: false,
            top_bar_gap: 0.0,
            top_bar_right: 0.0,
            menu_bar_width: 380.0,
            learn: learn::LearnState::new(),
        };
        app.restore_layout_at_start();
        app
    }

    /// Opens `path` when the window first appears.
    pub fn open_on_start(&mut self, path: PathBuf) {
        self.open_on_start = Some(path);
    }

    /// Starts lesson `id` when the window first appears.
    pub fn start_lesson_on_start(&mut self, id: String) {
        self.lesson_on_start = Some(id);
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn messages(&self) -> &[Message] {
        &self.messages
    }
}
