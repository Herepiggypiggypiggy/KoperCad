//! The top bar, breadcrumb, outline, toasts, recovery and About dialogs.

use super::*;

impl NovoApp {
    /// Mark (project menu), Schematic | Cabinet, breadcrumb, then "Search
    /// or run" and the saved state on the right.
    pub(super) fn top_bar(&mut self, ui: &mut egui::Ui, picked: &mut Vec<Action>) {
        let mut fit = menu_bar::TopBarFit::at(self.bar_width());
        // With the menu words in the bar, a laptop has no room for every workspace name
        // too: Search lay over the Pages button (walk PW-B-202).
        if self.menu_names_shown()
            && self.bar_width() < 1500.0
            && fit.segment_names == super::workspace::SegmentNames::All
        {
            fit.segment_names = super::workspace::SegmentNames::Current;
        }
        let focus = self.menu_key_pressed(ui.ctx());
        // The Help button asks for the menu at the Help area.
        let help_asked = match self.wb.shell.app_menu.open_at.take() {
            Some(area) => {
                self.wb.shell.app_menu.area = area;
                true
            }
            None => false,
        };
        ui.horizontal_centered(|ui| {
            // F10 opens the app menu; with the menu words in the bar it moves the
            // focus to them instead.
            if self.menu_names_shown() {
                self.mark(ui, false);
                self.menu_bar(ui, focus);
            } else {
                self.mark(ui, focus || help_asked);
            }
            ui.separator();
            // Undo and redo leave the dock for the bar; where the menu words need the
            // room (a window narrower than 1250) the dock keeps them.
            if self.bar_width() >= 1250.0 {
                self.undo_redo_buttons(ui, picked);
                ui.separator();
            }
            if let Some(workspace) = self.workspace_switcher(ui, fit.segment_names) {
                self.wb.queued.push(workspace.command());
            }
            ui.separator();
            self.outline_toggle_button(ui);
            // The breadcrumb gets what the right side left free last frame
            // and cuts its text to it, so a long page name or a row of
            // badges never pushes it under the Search button.
            let room =
                (ui.available_width() - self.top_bar_right - ui.spacing().item_spacing.x - 10.0)
                    .max(0.0);
            let breadcrumb =
                egui::Rect::from_min_size(ui.cursor().min, egui::vec2(room, ui.available_height()));
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(breadcrumb)
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
                |ui| {
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                    self.breadcrumb(ui, fit.name_chars);
                },
            );
            let left_end = ui.min_rect().right();

            let right = ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !self.status_bar_shown() {
                    ui.weak(self.saved_state());
                }
                self.issue_pill(ui);
                self.job_pill(ui);
                self.help_button(ui);
                if fit.whats_new_pill {
                    self.whats_new_pill(ui);
                }
                let shortcut = Action::CommandPalette
                    .shortcut()
                    .map(|s| ui.ctx().format_shortcut(&s))
                    .unwrap_or_default();
                let label = if fit.search.is_empty() && fit.whats_new_pill {
                    shortcut.clone()
                } else if fit.search.is_empty() {
                    // Too narrow for the key name: the magnifier, the key in
                    // the tooltip.
                    novo_theme::icons::action::FIND.to_owned()
                } else {
                    fit.search.to_owned()
                };
                let mut search =
                    egui::Button::new(label).min_size(egui::vec2(fit.search_width, 36.0));
                if !fit.search.is_empty() && fit.search_width > 0.0 {
                    search = search.shortcut_text(shortcut.clone());
                }
                let search = ui.add(search);
                let search = self.tip(
                    search,
                    "palette.button",
                    "Search or run",
                    "view.command_palette",
                );
                if search.clicked() {
                    picked.push(Action::CommandPalette);
                }
            });
            self.top_bar_gap = right.response.rect.left() - left_end;
            self.top_bar_right = right.response.rect.width();
        });
    }

    /// Whether the outline is a flyout this frame (the window is too narrow
    /// to pin it) that the top bar button opens.
    pub(super) fn outline_flyout_available(&self) -> bool {
        self.is_open()
            && !self.focus_mode
            && !self.outline_pinned()
            && self.workspace() != workspace::Workspace::Reports
    }

    /// The button that opens the outline flyout: a named toggle in the top
    /// bar, left of the breadcrumb.
    pub(super) fn outline_toggle_button(&mut self, ui: &mut egui::Ui) {
        if !self.outline_flyout_available() {
            return;
        }
        // Commissioning is the longest name and the panel names itself in
        // its header: the button is its icon, the name in the tooltip. So it
        // is on a window under 760 points (a 1366 screen at 200 %), where the
        // bar has no room for the word.
        let text = match self.outline_mode {
            OutlineMode::Commissioning => self.outline_mode.icon(),
            _ if self.bar_width() < menu_bar::ICON_ONLY_BELOW => self.outline_mode.icon(),
            mode => mode.label(),
        };
        let toggle = ui
            .add(egui::Button::selectable(self.outline_open, text))
            .on_hover_text(self.outline_mode.label());
        if toggle.clicked() {
            self.outline_open ^= true;
            // The keys stay with the drawing after the click.
            toggle.surrender_focus();
        }
        self.anchor_response("outline.toggle", &toggle, "Pages button");
        self.outline_toggle = Some(toggle);
    }

    /// project / page. A click on the page opens the outline.
    pub(super) fn breadcrumb(&mut self, ui: &mut egui::Ui, name_chars: usize) {
        let Some(name) = self.project_name() else {
            ui.weak("No project open");
            return;
        };
        // Cabinet and 3D add the workspace word: the project name gives it room.
        // Under 900 points the switcher beside it already names the workspace.
        let word = self.bar_width() >= 900.0
            && matches!(
                self.workspace(),
                super::workspace::Workspace::Cabinet | super::workspace::Workspace::View3d
            );
        let name_chars = if word {
            name_chars.saturating_sub(9).max(5)
        } else {
            name_chars
        };
        let shown = if name.chars().count() > name_chars {
            let cut: String = name.chars().take(name_chars.saturating_sub(1)).collect();
            format!("{cut}…")
        } else {
            name.clone()
        };
        ui.label(shown).on_hover_text(name);
        let page = self.current_page.and_then(|id| {
            let sheet = self.wb.sheet_windows.sheet;
            let rows = self.page_rows();
            let mine = rows.iter().filter(|r| r.page == id);
            // The shown sheet, or the page's last when it has fewer now.
            mine.clone()
                .find(|r| r.sheet == sheet)
                .or_else(|| mine.clone().next_back())
                .cloned()
        });
        // In Cabinet the way is location / surface, not the schematic page
        // that happens to be open behind it (the project tree's breadcrumb).
        if self.workspace() == super::workspace::Workspace::Cabinet
            && let Some(location) = self.cabinet.location.clone()
        {
            // The way is project / workspace / location / surface.
            if word {
                ui.weak("/");
                ui.label(egui::RichText::new("Cabinet").strong());
            }
            ui.weak("/");
            let text = location.to_string();
            let link = ui.add(egui::Button::new(egui::RichText::new(text).strong()).frame(false));
            if link.clicked() && !self.outline_pinned() {
                self.outline_open ^= true;
            }
            self.breadcrumb_link = Some(link);
            ui.weak("/");
            ui.label(
                self.cabinet
                    .surface
                    .clone()
                    .unwrap_or_else(|| novo_layout::surfaces::MAIN_PLATE.to_owned()),
            );
            return;
        }
        // The 3D view shows one enclosure: the way is location / 3D view.
        if self.workspace() == super::workspace::Workspace::View3d
            && let Some(location) = self.backend.document().and_then(|d| {
                let project = d.project();
                super::view3d::enclosure(project, self.cabinet.location.as_ref()).and_then(|id| {
                    project
                        .structures()
                        .find(|s| s.id == id)
                        .map(|s| s.tag.to_string())
                })
            })
        {
            if word {
                ui.weak("/");
                ui.label(egui::RichText::new("3D").strong());
            }
            ui.weak("/");
            let link =
                ui.add(egui::Button::new(egui::RichText::new(location).strong()).frame(false));
            if link.clicked() && !self.outline_pinned() {
                self.outline_open ^= true;
            }
            self.breadcrumb_link = Some(link);
            return;
        }
        // Reports and Commissioning are not about the page open behind them:
        // the way is project / workspace / what it shows (the report, the
        // part being checked).
        match self.workspace() {
            super::workspace::Workspace::Reports => {
                ui.weak("/");
                ui.label(egui::RichText::new("Reports").strong());
                if let Some(title) = self.report_title() {
                    ui.weak("/");
                    ui.label(title);
                }
                return;
            }
            super::workspace::Workspace::Commissioning => {
                ui.weak("/");
                ui.label(egui::RichText::new("Commissioning").strong());
                if let Some(label) = self.commissioning_target_label() {
                    ui.weak("/");
                    ui.label(label);
                }
                return;
            }
            _ => {}
        }
        if let Some(PageRow { label, .. }) = page {
            ui.weak("/");
            let link = ui.add(egui::Button::new(egui::RichText::new(label).strong()).frame(false));
            if link.clicked() && !self.outline_pinned() {
                self.outline_open ^= true;
            }
            self.breadcrumb_link = Some(link);
            // Narrower than 1250 the menu words need the room; the page name still
            // opens the outline.
            if self.bar_width() >= 1250.0 {
                self.page_switcher_button(ui);
            }
        }
        // A background that hides the wiring must show it exists.
        let background = self
            .page_properties()
            .and_then(novo_interop::underlay::stored_name)
            .map(str::to_owned);
        if let Some(file) = background {
            let shown = self.background_shown();
            let text = if shown {
                format!("DXF background: {file}")
            } else {
                format!("DXF background hidden: {file}")
            };
            let tip = if shown {
                "Click to hide"
            } else {
                "Click to show"
            };
            if ui
                .add(egui::Button::new(egui::RichText::new(text).weak()).frame(false))
                .on_hover_text(tip)
                .clicked()
            {
                self.toggle_background();
            }
        }
    }

    /// The outline's content: mode tabs, then the pages or the issues.
    /// Picking a page or an issue closes the flyout.
    pub(super) fn outline(&mut self, ui: &mut egui::Ui, picked: &mut Vec<Action>) {
        // Controls get their own reserved strip on the right; the tabs share
        // what is left: the current tab shows icon and name, the others only
        // the icon, and tabs that still do not fit go behind a "..." menu.
        // Nothing overlaps at any width (guard: panel_header_guard).
        let pinned = self.outline_pinned();
        let show_dock = pinned && panel_dock::pages_docked(ui.ctx()).is_none();
        // An icon button draws about 34 pt wide (icon plus button padding).
        let side = 34.0;
        let gap = ui.spacing().item_spacing.x;
        // Wide enough: pin, dock and move buttons each have a place. Too narrow
        // for that beside the tabs: only the pin stays, and the other two are
        // rows of the "..." menu.
        let full_reserve = 3.0 * side + 2.0 * gap + 4.0;
        let compact = show_dock && ui.available_width() < full_reserve + 100.0;
        let n_controls = if show_dock && !compact { 3.0 } else { 1.0 };
        let reserve = n_controls * side + (n_controls - 1.0) * gap + 4.0;
        let row_h = 26.0;
        let (row, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), row_h),
            egui::Sense::hover(),
        );
        let controls_rect = egui::Rect::from_min_max(
            egui::pos2((row.right() - reserve).max(row.left()), row.top()),
            row.right_bottom(),
        );
        let tabs_rect = egui::Rect::from_min_max(
            row.left_top(),
            egui::pos2(controls_rect.left(), row.bottom()),
        );
        let modes = [
            OutlineMode::Pages,
            OutlineMode::Issues,
            OutlineMode::Changes,
            OutlineMode::Commissioning,
        ];
        let font = egui::FontId::proportional(13.0);
        let icon_w = |ui: &egui::Ui, text: String| {
            (ui.painter()
                .layout_no_wrap(text, font.clone(), crate::theme::ui_palette().text_primary)
                .size()
                .x
                + 10.0)
                .max(26.0)
        };
        let icons: Vec<f32> = modes
            .iter()
            .map(|m| icon_w(ui, m.icon().to_owned()))
            .collect();
        let current = modes
            .iter()
            .position(|m| *m == self.outline_mode)
            .unwrap_or(0);
        let with_label = icon_w(
            ui,
            format!("{} {}", modes[current].icon(), modes[current].label()),
        );
        // In the compact header the "..." button is always there.
        let fit = novo_theme::kit::tab_fit(
            tabs_rect.width() - if compact { 34.0 } else { 0.0 },
            &icons,
            current,
            (with_label - icons[current]).max(0.0),
            // The "..." button, drawn a little wider than 26.
            34.0,
        );
        let mut tabs = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(tabs_rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        tabs.set_clip_rect(tabs_rect.intersect(ui.clip_rect()));
        tabs.spacing_mut().item_spacing.x = 0.0;
        for &i in &fit.visible {
            let mode = modes[i];
            let is_current = i == current;
            let text = if is_current && fit.label_on_current {
                format!("{} {}", mode.icon(), mode.label())
            } else {
                mode.icon().to_owned()
            };
            let color = if is_current {
                crate::theme::ui_palette().text_primary
            } else {
                crate::theme::ui_palette().text_secondary
            };
            let galley = tabs.painter().layout_no_wrap(text, font.clone(), color);
            let size = egui::vec2((galley.size().x + 10.0).max(26.0), row_h);
            let (rect, response) = tabs.allocate_exact_size(size, egui::Sense::click());
            let response = response.on_hover_text(mode.label());
            let color = if response.hovered() {
                crate::theme::ui_palette().text_primary
            } else {
                color
            };
            tabs.painter().galley(
                rect.center() - galley.size() / 2.0 - egui::vec2(0.0, 1.0),
                galley,
                color,
            );
            if is_current {
                // Copper underline: the one mark of the open tab.
                tabs.painter().rect_filled(
                    egui::Rect::from_min_max(
                        egui::pos2(rect.left() + 4.0, rect.bottom() - 2.0),
                        egui::pos2(rect.right() - 4.0, rect.bottom()),
                    ),
                    1,
                    crate::theme::ui_palette().accent,
                );
            }
            if response.clicked() {
                self.outline_mode = mode;
            }
        }
        if !fit.overflow.is_empty() || compact {
            tabs.menu_button("\u{2026}", |ui| {
                for &i in &fit.overflow {
                    let mode = modes[i];
                    if ui
                        .button(format!("{} {}", mode.icon(), mode.label()))
                        .clicked()
                    {
                        self.outline_mode = mode;
                        ui.close();
                    }
                }
                if compact {
                    let ctx = ui.ctx().clone();
                    let slot = if panel_dock::navigator_right(&ctx) {
                        panel_dock::Slot::Right
                    } else {
                        panel_dock::Slot::Left
                    };
                    if ui.button("Dock as a pane").clicked() {
                        panel_dock::set(&ctx, panel_dock::PAGES, Some(slot));
                        ui.close();
                    }
                    let right = panel_dock::navigator_right(&ctx);
                    let label = if right {
                        "Move to the left side"
                    } else {
                        "Move to the right side"
                    };
                    if ui.button(label).clicked() {
                        panel_dock::set_navigator_right(&ctx, !right);
                        ui.close();
                    }
                }
            })
            .response
            .on_hover_text("More tabs");
        }
        let mut controls = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(controls_rect)
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        let tip = if pinned {
            "Unpin outline"
        } else {
            "Pin outline"
        };
        if novo_theme::widgets::icon_toggle(
            &mut controls,
            novo_theme::icons::action::PIN,
            pinned,
            tip,
        )
        .clicked()
        {
            picked.push(Action::PinOutline);
        }
        if show_dock && !compact {
            panel_dock::navigator_dock_button(&mut controls, panel_dock::PAGES, "Pages");
            panel_dock::navigator_side_button(&mut controls);
        }
        ui.add_space(novo_theme::space::S);
        if self.outline_mode == OutlineMode::Issues {
            if self.issues_list(ui) {
                self.outline_open = false;
            }
            return;
        }
        if self.outline_mode == OutlineMode::Commissioning {
            if self.commissioning_outline(ui) {
                self.outline_open = false;
            }
            return;
        }
        if self.outline_mode != OutlineMode::Changes {
            self.wb.changes_ui.closed = false;
        }
        if self.outline_mode == OutlineMode::Changes {
            if self.changes_outline(ui) {
                self.outline_open = false;
            }
            return;
        }
        if self.outline_pages(ui) {
            self.outline_open = false;
        }
    }

    /// Adds the contents page of a panel, which lists the panel's pages and
    /// follows it when it is renamed.
    pub(super) fn add_panel_contents(&mut self, panel: &DeviceTag) {
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        match pages::panel_contents_command(project, panel) {
            Ok(command) => {
                if let Some(Err(e)) = self.execute(command) {
                    self.message(
                        Level::Error,
                        format!("Could not add the contents page: {e}"),
                    );
                }
            }
            Err(e) => self.message(Level::Warning, e),
        }
    }

    /// Renames a page group or panel everywhere its name is used, as one
    /// undo step, and says what it touched.
    pub(super) fn rename_level(&mut self, aspect: Aspect, from: &DeviceTag, text: &str) {
        let command = match pages::rename_level_command(aspect, from, text) {
            Ok(Some(command)) => command,
            Ok(None) => return,
            Err(e) => return self.message(Level::Warning, e),
        };
        let (used, merges) = self
            .backend
            .document()
            .map(|d| {
                let project = d.project();
                (
                    pages::level_users(project, aspect, from),
                    pages::merges_with_existing(project, aspect, from, text),
                )
            })
            .unwrap_or_default();
        let merged = match (merges, aspect) {
            (false, _) => "",
            (true, Aspect::Function) => " (merges with the existing page group)",
            (true, _) => " (merges with the existing panel)",
        };
        match self.execute(command) {
            Some(Ok(_)) => self.message(Level::Info, format!("Renamed {from}{merged}: {used}")),
            Some(Err(e)) => self.message(Level::Error, format!("Could not rename {from}: {e}")),
            None => {}
        }
    }

    /// Puts the pages of a group and panel in the given order, as one undo
    /// step.
    pub(super) fn reorder_pages(&mut self, pages: Vec<PageId>) {
        if let Some(Err(e)) = self.execute(Command::ReorderPages { pages }) {
            self.message(Level::Error, format!("Could not reorder the pages: {e}"));
        }
    }

    /// Below the pinning width the outline floats over the canvas, opened
    /// from the "Pages" button in the top bar, so the drawing never moves and
    /// nothing sits on top of a workspace's toolbar.
    pub(super) fn outline_flyout(
        &mut self,
        ctx: &egui::Context,
        canvas: egui::Rect,
        picked: &mut Vec<Action>,
    ) {
        let Some(toggle) = self.outline_toggle.clone() else {
            panel::reserve_left(ctx, 0.0);
            return;
        };
        if !self.outline_open {
            panel::reserve_left(ctx, 0.0);
            return;
        }
        // A window of its own: the title bar drags it, the edges resize it,
        // and it stays where it was left (View > Reset panel layout). Until
        // it is moved it hangs from the canvas's left edge and the panels
        // that start there keep beside it.
        let height = (canvas.height() - 16.0).max(120.0);
        let area = panel::Panel::new(
            "outline_flyout",
            "Navigator",
            canvas,
            panel::Side::Left,
            OUTLINE_WIDTH,
        )
        .flyout()
        .own_scroll()
        .reach_bottom()
        .top(8.0)
        .height(height)
        .fixed_open()
        .show(ctx, |ui| {
            super::window_help::add(
                ui.ctx(),
                "The whole project in one tree: locations, function groups, pages and \
cabinet items. Click to go there, drag to move a page, right-click for what you can do with it.",
            );
            self.outline(ui, picked)
        });
        let Some(area) = area else {
            panel::reserve_left(ctx, 0.0);
            return;
        };
        let at_edge = !panel::is_moved(ctx, panel::id("outline_flyout"));
        panel::reserve_left(
            ctx,
            if at_edge {
                area.response.rect.right() - canvas.left() + 8.0
            } else {
                0.0
            },
        );
        let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        // The "Pages" toggle and the breadcrumb's page link open and close
        // the flyout themselves; a click on either is not a click elsewhere.
        let opener = |r: &egui::Response| r.clicked() || r.hovered();
        // The issue pill opens it in Issues mode.
        let on_pill = ctx
            .pointer_interact_pos()
            .is_some_and(|p| self.wb.issue_ui.pill_rect.contains(p));
        // A menu opened from a row of the list (right-click) sits in a layer
        // of its own; choosing from it is not a click elsewhere.
        let on_popup = ctx.pointer_interact_pos().is_some_and(|p| {
            ctx.layer_id_at(p)
                .is_some_and(|l| l != area.response.layer_id && l.order >= egui::Order::Foreground)
        });
        // The lesson card is used together with the list: Next on it does not put the list away.
        let on_lesson = self.learn.run.is_some()
            && ctx
                .pointer_interact_pos()
                .is_some_and(|p| self.learn.card_rect.contains(p));
        let elsewhere = area.response.clicked_elsewhere()
            && !on_lesson
            && !opener(&toggle)
            && !on_pill
            && !on_popup
            && !self.wb.issue_ui.outline_asked
            && !self.breadcrumb_link.as_ref().is_some_and(opener);
        if escape || elsewhere {
            self.outline_open = false;
        }
    }

    /// Cursor position and friends, faint, at the canvas's top right. On
    /// the drawing, the step hint is in the tool dock instead.
    pub(super) fn hud(&self, ctx: &egui::Context, canvas: egui::Rect) {
        // The status bar carries these values when it is on.
        if self.status_bar_shown() {
            return;
        }
        let text = match self.canvas.schematic_ref() {
            Some(view) => view
                .editor
                .cursor()
                .map(|p| format!("X {:.1} mm  Y {:.1} mm", p.x, p.y)),
            None => self.canvas.status_text(),
        };
        let Some(text) = text else {
            return;
        };
        egui::Area::new(egui::Id::new("hud"))
            .pivot(egui::Align2::RIGHT_TOP)
            .fixed_pos(canvas.right_top() + egui::vec2(-12.0, 10.0))
            .interactable(false)
            .show(ctx, |ui| {
                ui.add(egui::Label::new(egui::RichText::new(text).monospace().weak()).extend());
            });
    }

    /// The latest messages, bottom left over the canvas, above the tool dock
    /// where the two would meet. Info fades on its own; warnings and errors stay until clicked.
    pub(super) fn toasts(&mut self, ctx: &egui::Context, canvas: egui::Rect) {
        let now = Instant::now();
        let mut fade_in: Option<Duration> = None;
        let reduced = self.settings.reduce_motion;
        let mut easing = false;
        let shown: Vec<usize> = self
            .messages
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, m)| {
                if m.dismissed {
                    return false;
                }
                // The status bar shows plain info messages when it is on; a
                // written file always gets its toast, with the folder action.
                if m.level == Level::Info
                    && m.file.is_none()
                    && m.action.is_none()
                    && self.status_bar_shown()
                {
                    return false;
                }
                let life = m.expiry().unwrap_or(TOAST_INFO);
                let left = life.saturating_sub(now - m.at);
                if !left.is_zero() {
                    fade_in = Some(fade_in.map_or(left, |f| f.min(left)));
                }
                if !left.is_zero()
                    && !motion::toast_settled(now - m.at, m.expiry().map(|_| left), reduced)
                {
                    easing = true;
                }
                !left.is_zero()
            })
            .map(|(i, _)| i)
            .take(MAX_TOASTS)
            .collect();
        if let Some(wait) = fade_in {
            ctx.request_repaint_after(wait);
        }
        if easing {
            ctx.request_repaint();
        }
        if shown.is_empty() {
            return;
        }
        let mut dismiss = Vec::new();
        let mut open = None;
        let mut open_file: Option<PathBuf> = None;
        let mut act = None;
        // Never wider than the canvas: a 683 point window has less room than
        // the usual 420.
        let width = 420.0_f32.min((canvas.width() - 24.0).max(160.0));
        let bottom = canvas.bottom() - 12.0;
        // Bottom left, or bottom right when the drawing is under the left corner and less of
        // it is under the right one: a placed macro's toast hid its coil (R2B73-6).
        let size = ctx
            .memory(|m| m.area_rect(egui::Id::new("toasts")))
            .map_or(egui::Vec2::ZERO, |r| r.size());
        let right_edge = canvas.right() - 12.0 - size.x;
        let on_right = toasts_go_right(
            &self.symbol_rects(canvas),
            egui::Rect::from_min_size(egui::pos2(canvas.left() + 12.0, bottom - size.y), size),
            egui::Rect::from_min_size(egui::pos2(right_edge, bottom - size.y), size),
        );
        let (pivot, x) = if on_right {
            (egui::Align2::RIGHT_BOTTOM, canvas.right() - 12.0)
        } else {
            (egui::Align2::LEFT_BOTTOM, canvas.left() + 12.0)
        };
        egui::Area::new(egui::Id::new("toasts"))
            .pivot(pivot)
            .fixed_pos(egui::pos2(x, bottom))
            .show(ctx, |ui| {
                ui.set_max_width(width);
                for &i in shown.iter().rev() {
                    let m = &self.messages[i];
                    let mut button_rects: Vec<egui::Rect> = Vec::new();
                    let mut open_rect: Option<(egui::Rect, Option<PathBuf>)> = None;
                    let mut open_hit = false;
                    let color = match m.level {
                        Level::Info => ui.visuals().text_color(),
                        Level::Warning => ui.visuals().warn_fg_color,
                        Level::Error => ui.visuals().error_fg_color,
                    };
                    let alpha = motion::toast_alpha(
                        now - m.at,
                        m.expiry().map(|e| e.saturating_sub(now - m.at)),
                        reduced,
                    );
                    let frame = motion::toast_frame(ui.style(), alpha).show(ui, |ui| {
                        ui.set_opacity(alpha);
                        let shown_text = match &m.file {
                            Some(file) => elide_path(&m.text, file, 36),
                            None => m.text.clone(),
                        };
                        let text = if m.count > 1 {
                            format!("{shown_text} (x{})", m.count)
                        } else if m.more_files > 0 {
                            format!("{shown_text} and {} more in the same folder", m.more_files)
                        } else {
                            shown_text
                        };
                        ui.add(egui::Label::new(egui::RichText::new(text).color(color)).wrap());
                        if let Some(file) = &m.file {
                            // The file itself, when it is one a viewer shows (the plate sheet
                            // and the drill plan are read in the PDF: R2B33-5, R2B37-3).
                            if m.more_files == 0 && file.is_file() {
                                let b = ui.button("Open");
                                button_rects.push(b.rect);
                                if b.clicked() {
                                    open_file = Some(file.clone());
                                }
                            }
                            let b = ui.button("Open folder");
                            button_rects.push(b.rect);
                            // A package is a folder itself: that is the one to open.
                            let dir = if file.is_dir() {
                                Some(file.clone())
                            } else {
                                file.parent().map(Path::to_owned)
                            };
                            open_rect = Some((b.rect, dir.clone()));
                            if b.clicked() {
                                open_hit = true;
                                open = dir;
                            }
                        }
                        if let Some(action) = m.action {
                            let b = ui.button("Choose parts");
                            if b.clicked() {
                                act = Some((i, action));
                            }
                        }
                    });
                    let response = frame.response.interact(egui::Sense::click());
                    // The frame sits over its button and takes the click: a toast
                    // with an action runs it, any other is dismissed.
                    // The frame is added after its buttons and so lies over them: a click
                    // on a button must not also count as a click on the toast, or "Open
                    // folder" only dismissed the toast.
                    let hit = response.interact_pointer_pos();
                    let on_button = hit.is_some_and(|p| button_rects.iter().any(|r| r.contains(p)));
                    let clicked = response.on_hover_text("Click to dismiss").clicked();
                    if clicked
                        && let (Some(p), Some((r, dir))) = (hit, open_rect.take())
                        && r.contains(p)
                    {
                        open = dir;
                    } else if clicked && !on_button && !open_hit {
                        match m.action {
                            Some(action) => act = Some((i, action)),
                            None => dismiss.push(i),
                        }
                    }
                }
            });
        for i in dismiss {
            self.messages[i].dismissed = true;
        }
        if let Some((i, action)) = act {
            self.messages[i].dismissed = true;
            match action {
                MessageAction::ChooseParts => self.start_parts_pass(),
            }
        }
        if let Some(file) = open_file
            && let Err(e) = system_open::open_path(&file)
        {
            self.message(Level::Error, format!("Could not open the file: {e}"));
        }
        if let Some(dir) = open
            && let Err(e) = parts::bulk::open_folder(&dir)
        {
            self.message(Level::Error, format!("Could not open the folder: {e}"));
        }
    }

    // ------------------------------------------------------------------
    // Dialogs

    /// Asks whether to restore the unsaved work a crash left behind. The
    /// project as last saved stays shown until the user answers.
    pub(super) fn recovery_dialog(&mut self, ctx: &egui::Context) {
        let Some(offer) = self.backend.recovery_offer() else {
            return;
        };
        let name = self.project_name().unwrap_or_default();
        let when = offer
            .autosaved_at
            .map(|t| format!(" from {}", ago(t)))
            .unwrap_or_default();
        let mut answer = None;
        panel::modal(
            ctx,
            "recovery",
            "Restore unsaved work?",
            [380.0, 0.0],
            |ui| {
                ui.label(format!(
                    "KoperCAD did not close cleanly last time. \"{name}\" has unsaved work{when}."
                ));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if primary_button(ui, "Restore").clicked() {
                        answer = Some(true);
                    }
                    if ui.button("Discard").clicked() {
                        answer = Some(false);
                    }
                });
            },
        );
        // No implicit answer on Escape or a backdrop click: either choice
        // changes what is on disk, so it takes a deliberate click.
        if let Some(restore) = answer {
            self.resolve_recovery(restore);
        }
    }

    pub(super) fn resolve_recovery(&mut self, restore: bool) {
        match self.backend.resolve_recovery(restore) {
            Ok(()) if restore => {
                self.document_replaced();
                self.fix_current_page();
                self.message(Level::Info, "Restored the unsaved work. Save to keep it.");
            }
            Ok(()) => {
                if !self.is_open() {
                    self.project_path = None;
                    self.current_page = None;
                    self.document_replaced();
                }
                self.message(Level::Info, "Discarded the unsaved work");
            }
            Err(e) => self.message(
                Level::Error,
                format!("Could not discard the unsaved work: {e}"),
            ),
        }
    }

    /// Moves a finished check from its thread into the dialog.
    pub(super) fn poll_update_check(&mut self, ctx: &egui::Context) {
        if let UpdateCheck::Checking(rx) = &self.update_check {
            match rx.try_recv() {
                Ok(outcome) => self.update_check = UpdateCheck::Done(outcome),
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(100));
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.update_check = UpdateCheck::Done(crate::update_check::Outcome::Failed(
                        "The check stopped unexpectedly".into(),
                    ));
                }
            }
        }
    }

    pub(super) fn about_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_about {
            return;
        }
        let mut open_log = false;
        let mut copy_info = false;
        let mut start_check = false;
        self.poll_update_check(ctx);
        let update_state = &self.update_check;
        let modal = panel::modal(ctx, "about", "About KoperCAD", [380.0, 0.0], |ui| {
            ui.vertical_centered(|ui| {
                novo_theme::brand::lockup(ui, 56.0);
                ui.add_space(novo_theme::space::L);
                ui.label(format!("Version {}", env!("CARGO_PKG_VERSION")));
                ui.weak(format!("Model API v{}", novo_core::MODEL_VERSION));
                ui.weak(format!(
                    "Build {}, built {}",
                    crate::diag::BUILD_COMMIT,
                    crate::diag::BUILD_TIME
                ));
                if crate::is_portable() {
                    ui.weak(
                        "Portable: settings, logs and default-saved projects are in the data folder beside the program",
                    );
                }
                if crate::gpu::safe_graphics() {
                    ui.weak("Started with --safe-graphics (software renderer asked for)");
                }
                if let Some(gpu) = crate::diag::gpu() {
                    ui.weak(format!("Graphics: {gpu}"));
                }
                if let Some(avoided) = crate::startup::avoided_for_report() {
                    ui.weak(format!(
                        "Graphics adapters tried last (a start stopped while using them): {avoided}"
                    ));
                }
                ui.add_space(novo_theme::space::M);
                ui.label("Made by KoperVonk");
                ui.weak("Free software, MIT or Apache-2.0, at your choice");
                ui.weak("Works offline. Four things use the network, each only when you use it: Ask Claude, Send datasheet, Check for updates and the TraceParts lookup.");
                window_help::add(
                    ctx,
                    "Ask Claude: your question and the project data it needs go to Anthropic, with your own key.\n\nSend datasheet (in Ask Claude): the datasheet you pick goes to Anthropic.\n\nCheck for updates: asks GitHub for the release list, sends no project data.\n\nTraceParts lookup: needs your own TraceParts key; sends part numbers to api-gateway.traceparts.com.",
                );
                ui.add_space(novo_theme::space::M);
                ui.columns(2, |cols| {
                    cols[0].vertical_centered(|ui| {
                        ui.hyperlink_to("Release notes", ABOUT_RELEASES_URL);
                        ui.hyperlink_to("Third-party notices", ABOUT_NOTICES_URL);
                    });
                    cols[1].vertical_centered(|ui| {
                        ui.hyperlink_to("MIT licence", ABOUT_LICENCE_URL);
                        ui.hyperlink_to("Apache-2.0 licence", ABOUT_LICENCE_APACHE_URL);
                    });
                });
                ui.add_space(novo_theme::space::M);
                match update_state {
                    UpdateCheck::Checking(_) => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label("Asking GitHub for the newest release");
                        });
                    }
                    other => {
                        start_check = ui
                            .button("Check for updates")
                            .on_hover_text(
                                "Asks GitHub for the release list, only when you press this. Looks for a newer stable version; release candidates are not checked. Nothing is downloaded or installed.",
                            )
                            .clicked();
                        match other {
                            UpdateCheck::Done(crate::update_check::Outcome::UpToDate) => {
                                ui.label("No newer stable version found");
                                ui.weak("Release candidates are not checked");
                            }
                            UpdateCheck::Done(crate::update_check::Outcome::Newer {
                                tag,
                                url,
                            }) => {
                                ui.label(format!("{tag} is available"));
                                ui.hyperlink_to("Open the download page", url);
                                ui.weak("Run the new installer over this copy; your projects stay as they are");
                            }
                            UpdateCheck::Done(crate::update_check::Outcome::Failed(why)) => {
                                ui.label(format!("Could not check: {why}"));
                            }
                            _ => {}
                        }
                    }
                }
                ui.add_space(novo_theme::space::M);
                ui.columns(2, |cols| {
                    cols[0].vertical_centered(|ui| {
                        copy_info = ui
                            .button("Copy version info")
                            .on_hover_text(
                                "Version, build, system and graphics, to paste into a message",
                            )
                            .clicked();
                    });
                    cols[1].vertical_centered(|ui| {
                        open_log = ui.button("Open log folder").clicked();
                    });
                });
                ui.add_space(novo_theme::space::M);
                ui.button("Close").clicked()
            })
            .inner
        });
        if start_check {
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let _ = tx.send(crate::update_check::check());
            });
            self.update_check = UpdateCheck::Checking(rx);
        }
        if copy_info {
            self.copy_problem_report(ctx);
        }
        if open_log {
            self.open_log_folder();
        }
        if modal.inner || modal.should_close() {
            self.show_about = false;
        }
    }
}

/// Whether the toasts move to the bottom right: only when parts of the drawing lie under the
/// left corner and fewer lie under the right one.
fn toasts_go_right(parts: &[egui::Rect], left: egui::Rect, right: egui::Rect) -> bool {
    let under = |corner: egui::Rect| parts.iter().filter(|p| p.intersects(corner)).count();
    under(right) < under(left)
}

#[cfg(test)]
mod toast_corner_tests {
    use super::toasts_go_right;
    use eframe::egui;

    #[test]
    fn a_toast_leaves_the_corner_the_drawing_is_in() {
        let at = |x| egui::Rect::from_min_size(egui::pos2(x, 500.0), egui::vec2(400.0, 80.0));
        let (left, right) = (at(12.0), at(900.0));
        let part = |x| egui::Rect::from_min_size(egui::pos2(x, 520.0), egui::vec2(20.0, 20.0));
        assert!(!toasts_go_right(&[], left, right));
        assert!(toasts_go_right(&[part(300.0)], left, right));
        assert!(!toasts_go_right(&[part(1000.0)], left, right));
        assert!(!toasts_go_right(&[part(300.0), part(1000.0)], left, right));
    }
}
