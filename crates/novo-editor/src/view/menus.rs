//! The context menu.

use super::*;

impl SchematicView {
    pub(super) fn context_menu(&mut self, ctx: &egui::Context, document: &mut Document) {
        let Some(menu) = &mut self.menu else {
            return;
        };
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.menu = None;
            return;
        }
        let repeat = self.editor.repeat_label();
        let proposals = self.editor.proposals().len();
        let mut chosen: Option<MenuChoice> = None;
        // egui's own constrain moves the drawing but not the hit areas of a
        // fixed-position area, so a tall menu low on the screen showed
        // shifted and ignored clicks. Place it within the screen here.
        let screen = ctx.content_rect();
        let at = egui::pos2(
            menu.anchor
                .x
                .min(screen.right() - menu.size.x)
                .max(screen.left()),
            menu.anchor
                .y
                .min(screen.bottom() - menu.size.y.min(screen.height() - 16.0))
                .max(screen.top()),
        );
        let mut full_h = 0.0_f32;
        let area = egui::Area::new(egui::Id::new("novo-editor-context"))
            .order(egui::Order::Foreground)
            .constrain(false)
            .fixed_pos(at)
            .show(ctx, |ui| {
                egui::Frame::menu(ui.style()).show(ui, |ui| {
                    ui.set_min_width(220.0);
                    // A menu taller than the window scrolls instead of running off it.
                    let scroll = egui::ScrollArea::vertical()
                        .max_height((screen.height() - 16.0).max(120.0))
                        .min_scrolled_height((screen.height() - 16.0).max(120.0))
                        .auto_shrink([true, true])
                        .show(ui, |ui| {
                    // DESIGN.md §4: on an object its own actions come first;
                    // on empty canvas, repeat-last-tool.
                    if menu.empty {
                        if let Some(label) = &repeat
                            && ui.button(label.as_str()).clicked()
                        {
                            chosen = Some(MenuChoice::Repeat);
                        }
                        for (label, id) in [
                            ("Place symbol  ▸", "tool.place_wheel"),
                            ("Connect", "tool.connect"),
                            ("Cable", "tool.cable"),
                        ] {
                            if menu_row(ui, &self.shortcuts, label, id) {
                                chosen = Some(MenuChoice::Command(id));
                            }
                        }
                        ui.separator();
                        for (label, id) in [
                            ("Paste", "edit.paste"),
                            ("Select all", "edit.select_all"),
                            ("Add text", "draw.text"),
                        ] {
                            if menu_row(ui, &self.shortcuts, label, id) {
                                chosen = Some(MenuChoice::Command(id));
                            }
                        }
                        ui.menu_button("Paste special", |ui| {
                            for (label, id) in [
                                ("Paste, keep the original tags", "edit.paste_keep_tags"),
                                ("Paste in place", "edit.paste_in_place"),
                            ] {
                                if menu_row(ui, &self.shortcuts, label, id) {
                                    chosen = Some(MenuChoice::Command(id));
                                    ui.close();
                                }
                            }
                        });
                        ui.separator();
                        if proposals > 0
                            && menu_row(
                                ui,
                                &self.shortcuts,
                                &format!("Accept all {proposals} proposals"),
                                "proposal.accept_all",
                            )
                        {
                            chosen = Some(MenuChoice::Command("proposal.accept_all"));
                        }
                        if menu_row(ui, &self.shortcuts, "Zoom to fit", "view.fit") {
                            chosen = Some(MenuChoice::Command("view.fit"));
                        }
                        if menu_row(ui, &self.shortcuts, "Add review note…", "notes.add") {
                            chosen = Some(MenuChoice::Command("notes.add"));
                        }
                        ui.menu_button("Page", |ui| {
                            if ui.button("New page after this").clicked() {
                                chosen = Some(MenuChoice::NewPage);
                                ui.close();
                            }
                            for (label, id) in [
                                ("Rename page", "page.rename"),
                                ("Duplicate page", "page.duplicate"),
                                ("Delete page", "page.delete"),
                                ("Move page up", "page.move_up"),
                                ("Move page down", "page.move_down"),
                            ] {
                                if ui.button(label).clicked() {
                                    chosen = Some(MenuChoice::Command(id));
                                    ui.close();
                                }
                            }
                        });
                        return;
                    }
                    if let Some(pin) = menu.connect
                        && ui.button("Connect from here").clicked()
                    {
                        chosen = Some(MenuChoice::ConnectFrom(pin.0, pin.1));
                    }
                    let p = &menu.potentials;
                    if let Some(carried) = &p.carried {
                        ui.add_enabled(false, egui::Button::new(carried.as_str()));
                    }
                    for (i, s) in p.declare.iter().enumerate() {
                        let text = if i == 0 {
                            egui::RichText::new(&s.label).strong()
                        } else {
                            egui::RichText::new(&s.label)
                        };
                        if ui.button(text).clicked() {
                            chosen = Some(MenuChoice::Potential(i));
                        }
                    }
                    if p.carried.is_some() || !p.declare.is_empty() {
                        ui.separator();
                    }
                    if let Some(feed) = &menu.feed {
                        ui.add_enabled(
                            false,
                            egui::Button::new(match &feed.current {
                                Some(name) => format!("Potential: {name}"),
                                None => "Potential: mixed".to_string(),
                            }),
                        );
                        #[cfg(test)]
                        menu.chip_rects.clear();
                        // One row that sets the menu's width: a wrapping row asks
                        // for the width the menu is taking from it, wraps and
                        // unwraps every frame, and the menu jumps with it.
                        ui.horizontal(|ui| {
                            for (i, chip) in feed.chips.iter().enumerate() {
                                let on = feed.current.as_deref() == Some(chip.name.as_str());
                                let button = ui.add(egui::Button::selectable(on, &chip.name));
                                #[cfg(test)]
                                menu.chip_rects.push(button.rect);
                                if button.clicked() {
                                    chosen = Some(MenuChoice::Chip(i));
                                }
                            }
                        });
                        ui.menu_button("New…", |ui| {
                            let field = ui.add(
                                egui::TextEdit::singleline(&mut menu.new_potential)
                                    .hint_text("Potential name")
                                    .desired_width(140.0),
                            );
                            field.request_focus();
                            if ui.input(|i| i.key_pressed(Key::Enter))
                                && potential_menu::new_spec(&menu.new_potential).is_some()
                            {
                                chosen = Some(MenuChoice::New);
                                ui.close();
                            }
                        });
                        if !feed.others.is_empty() {
                            ui.menu_button("Other…  ▸", |ui| {
                                for (i, spec) in feed.others.iter().enumerate() {
                                    if ui.button(&spec.name).clicked() {
                                        chosen = Some(MenuChoice::Other(i));
                                        ui.close();
                                    }
                                }
                            });
                        }
                        if ui
                            .button("Show where it goes")
                            .on_hover_text("Lights up what carries it on this page")
                            .clicked()
                        {
                            chosen = Some(MenuChoice::ShowWhere);
                        }
                        if ui
                            .button("Select where it goes")
                            .on_hover_text(
                                "Selects what carries it on this page, to act on together",
                            )
                            .clicked()
                        {
                            chosen = Some(MenuChoice::SelectWhere);
                        }
                        if menu_row(ui, &self.shortcuts, "Rename", "edit.rename") {
                            chosen = Some(MenuChoice::RenameLabel);
                        }
                        if ui
                            .button("Number automatically")
                            .on_hover_text("L1, L2, L3 ... from left to right")
                            .clicked()
                        {
                            chosen = Some(MenuChoice::Command("interruption.renumber"));
                        }
                        ui.separator();
                    }
                    if let Some(w) = &menu.wire_override {
                        ui.add_enabled(false, egui::Button::new("Override potential"));
                        ui.horizontal(|ui| {
                            for (i, chip) in w.chips.iter().enumerate() {
                                if ui.button(&chip.name).clicked() {
                                    chosen = Some(MenuChoice::WireOverride(i));
                                }
                            }
                        });
                        if w.overridden && ui.button("Remove override").clicked() {
                            chosen = Some(MenuChoice::WireOverride(usize::MAX));
                        }
                        ui.separator();
                    }
                    if let Some(pe) = &menu.pe {
                        let mark = if pe.all_pe { "✓ " } else { "" };
                        if ui
                            .add(
                                egui::Button::new(format!("{mark}Toggle PE terminal"))
                                    .shortcut_text(
                                        self.shortcuts
                                            .get("terminal.toggle_pe")
                                            .map_or("pe", String::as_str),
                                    ),
                            )
                            .clicked()
                        {
                            chosen = Some(MenuChoice::Command("terminal.toggle_pe"));
                        }
                        if pe.overridden && ui.button("Reset PE override").clicked() {
                            chosen = Some(MenuChoice::Command("terminal.reset_pe"));
                        }
                        ui.separator();
                    }
                    if menu.device.is_some() {
                        if menu_row(ui, &self.shortcuts, "Rename", "edit.rename") {
                            chosen = Some(MenuChoice::Rename);
                        }
                        if ui
                            .button("Properties…")
                            .on_hover_text("Double-click the device does the same")
                            .clicked()
                        {
                            chosen = Some(MenuChoice::Command("edit.properties"));
                        }
                        if ui
                            .button("Choose part…")
                            .on_hover_text("Opens the parts browser for this device")
                            .clicked()
                        {
                            chosen = Some(MenuChoice::Command("parts.browser"));
                        }
                        if menu_row(ui, &self.shortcuts, "Go to partner", "nav.partner") {
                            chosen = Some(MenuChoice::Command("nav.partner"));
                        }
                    }
                    if menu.device.is_some() {
                        if ui.button("Show in Cabinet").clicked() {
                            chosen = Some(MenuChoice::Command("nav.show_cabinet"));
                        }
                        if ui.button("Show in 3D").clicked() {
                            chosen = Some(MenuChoice::Command("nav.show_3d"));
                        }
                    }
                    if menu.interruptions > 0 {
                        if menu_row(ui, &self.shortcuts, "Rename", "edit.rename") {
                            chosen = Some(MenuChoice::RenameLabel);
                        }
                        if ui.button("Number automatically").clicked() {
                            chosen = Some(MenuChoice::Command("interruption.renumber"));
                        }
                        ui.separator();
                    }
                    if menu.terminals > 0 {
                        if menu.terminals > 1 {
                            if ui.button("Connect terminals").clicked() {
                                chosen = Some(MenuChoice::Command("terminal.connect"));
                            }
                            if ui.button("Disconnect terminals").clicked() {
                                chosen = Some(MenuChoice::Command("terminal.disconnect"));
                            }
                        }
                        ui.menu_button("Strip number", |ui| {
                            for (label, id) in [
                                ("Up", "terminal.strip_up"),
                                ("Down", "terminal.strip_down"),
                                ("Lowest free", "terminal.strip_lowest"),
                            ] {
                                if menu_row(ui, &self.shortcuts, label, id) {
                                    chosen = Some(MenuChoice::Command(id));
                                    ui.close();
                                }
                            }
                        });
                        ui.separator();
                    }
                    for action in &menu.xref {
                        // Go to partner is the row above.
                        let id = match action {
                            novo_xref::XrefAction::GoToPartner => continue,
                            novo_xref::XrefAction::AllReferences => "nav.all_references",
                            novo_xref::XrefAction::Link => "xref.link",
                        };
                        let text = match action.shortcut() {
                            Some(key) => format!("{}   {key}", action.label()),
                            None => action.label().to_owned(),
                        };
                        if ui.button(text).clicked() {
                            chosen = Some(MenuChoice::Command(id));
                        }
                    }
                    if !menu.wires.is_empty() {
                        if ui
                            .button("Re-route")
                            .on_hover_text("A fresh orthogonal route for the selected wires")
                            .clicked()
                        {
                            chosen = Some(MenuChoice::Command("draw.tidy"));
                        }
                        ui.menu_button("Wire number", |ui| {
                            for (label, id) in [
                                ("Set wire number…", "wires.set_number"),
                                ("Unlock wire number", "wires.unlock_number"),
                            ] {
                                if ui.button(label).clicked() {
                                    chosen = Some(MenuChoice::Command(id));
                                    ui.close();
                                }
                            }
                        });
                        if ui
                            .button("Make cable")
                            .on_hover_text("The selected wires become the cores of one cable")
                            .clicked()
                        {
                            chosen = Some(MenuChoice::MakeCable);
                        }
                    }
                    // A selection of terminals already has a tall menu; its nets are
                    // one right-click away on the wire, and in Edit > Net.
                    if !menu.wires.is_empty() || menu.symbols > menu.terminals {
                        if ui
                            .button("Select net")
                            .on_hover_text("Every wire of this net on the page")
                            .clicked()
                        {
                            chosen = Some(MenuChoice::Command("net.select"));
                        }
                        if ui
                            .button("Pages and devices on this net")
                            .on_hover_text("A list with a jump to each device and page")
                            .clicked()
                        {
                            chosen = Some(MenuChoice::Command("net.trace"));
                        }
                    }
                    ui.separator();
                    for (label, id) in [
                        ("Cut", "edit.cut"),
                        ("Copy", "edit.copy"),
                        ("Duplicate", "edit.duplicate"),
                    ] {
                        if menu_row(ui, &self.shortcuts, label, id) {
                            chosen = Some(MenuChoice::Command(id));
                        }
                    }
                    // A selection of terminals already has a tall menu, so there the
                    // two short rows share a line.
                    let fault_row = !menu.wires.is_empty() || menu.symbols > 0;
                    let mut rows = |ui: &mut egui::Ui| {
                        if menu.symbols > 0 && ui.button("Save as macro").clicked() {
                            chosen = Some(MenuChoice::Command("macro.save"));
                        }
                        if menu.symbols == 1
                            && menu.terminals == 0
                            && ui
                                .button("Send to PLC")
                                .on_hover_text(
                                    "Draws the next free PLC channel of the right type beside the \
                                     contact, sensor or coil and connects it. Needs a PLC card \
                                     first (Draw > Add PLC card)",
                                )
                                .clicked()
                        {
                            chosen = Some(MenuChoice::Command("plc.to_plc"));
                        }
                        if fault_row
                            && ui
                                .button("Add fault...")
                                .on_hover_text(
                                    "Open circuit, short between phases, to neutral or to earth, stuck \
                                     contact: added to the fault list, run in Simulate > Fault \
                                     scenarios",
                                )
                                .clicked()
                        {
                            chosen = Some(MenuChoice::Command("sim.add_fault"));
                        }
                    };
                    if menu.terminals > 0 {
                        ui.horizontal(|ui| rows(ui));
                    } else {
                        rows(ui);
                    }
                    if menu_row(ui, &self.shortcuts, "Add review note…", "notes.add") {
                        chosen = Some(MenuChoice::Command("notes.add"));
                    }
                    ui.separator();
                    for (label, id, choice) in [
                        ("Move", "", MenuChoice::Key(EditorKey::Move)),
                        ("Rotate", "edit.rotate", MenuChoice::Key(EditorKey::Rotate)),
                        ("Mirror", "edit.mirror", MenuChoice::Key(EditorKey::Mirror)),
                        ("Delete", "edit.delete", MenuChoice::Key(EditorKey::Delete)),
                    ] {
                        if menu_row(ui, &self.shortcuts, label, id) {
                            chosen = Some(choice);
                        }
                    }
                    });
                    full_h = scroll.content_size.y;
                });
            });
        let clicked_outside = !menu.opened
            && ctx.input(|i| i.pointer.any_pressed())
            && !area.response.contains_pointer();
        menu.opened = false;
        // The height the whole menu wants, not the part the screen shows, so the next frame
        // places a tall menu where all of it (or the window's height of it) fits.
        menu.size = egui::vec2(
            area.response.rect.width(),
            (full_h + 12.0).max(area.response.rect.height()),
        );
        let anchor = menu.anchor;
        let wires = menu.potentials.wires.clone();
        let device = menu.device;
        let interruption = menu.interruption;
        let menu_wires = menu.wires.clone();
        let page = menu.page;
        let suggestion = |i: usize| menu.potentials.declare.get(i).cloned();
        let feed_pick: Option<(Vec<novo_core::SymbolId>, PotentialSpec)> =
            match (chosen, &menu.feed) {
                (Some(MenuChoice::Chip(i)), Some(f)) => {
                    f.chips.get(i).map(|c| (f.feeds.clone(), c.clone()))
                }
                (Some(MenuChoice::New), Some(f)) => {
                    potential_menu::new_spec(&menu.new_potential).map(|c| (f.feeds.clone(), c))
                }
                (Some(MenuChoice::Other(i)), Some(f)) => {
                    f.others.get(i).map(|c| (f.feeds.clone(), c.clone()))
                }
                _ => None,
            };
        let wire_override = menu.wire_override.clone();
        let menu_feed = menu.feed.clone();
        let choice_suggestion = match chosen {
            Some(MenuChoice::Potential(i)) => suggestion(i),
            _ => None,
        };
        if chosen.is_some() || clicked_outside {
            self.menu = None;
        }
        let selection = self.selection();
        match chosen {
            Some(MenuChoice::Repeat) => {
                self.editor.key(document, EditorKey::Repeat, &selection);
            }
            Some(MenuChoice::Potential(_)) => {
                if let Some(s) = choice_suggestion {
                    self.editor.assign_potentials(document, &wires, &s);
                }
            }
            Some(choice @ (MenuChoice::ShowWhere | MenuChoice::SelectWhere)) => {
                let found = menu_feed
                    .iter()
                    .flat_map(|f| f.feeds.iter())
                    .flat_map(|&feed| potential_menu::where_it_goes(document.project(), page, feed))
                    .collect::<Vec<_>>();
                let lit: Vec<ItemId> = found.iter().map(|&id| item_id(id)).collect();
                self.show_where(lit, matches!(choice, MenuChoice::SelectWhere));
            }
            Some(MenuChoice::WireOverride(i)) => {
                if let Some(w) = &wire_override {
                    let spec = w.chips.get(i);
                    if spec.is_some() || i == usize::MAX {
                        self.editor
                            .override_wire_potential(document, &w.wires, spec);
                    }
                }
            }
            Some(MenuChoice::Chip(_) | MenuChoice::Other(_) | MenuChoice::New) => {
                if let Some((feeds, spec)) = feed_pick {
                    self.editor.set_feed_potential(document, &feeds, &spec);
                }
            }
            Some(MenuChoice::Rename) => {
                if let Some(device) = device
                    && let Some(d) = document.project().device(device)
                {
                    self.rename = Some(RenameBox {
                        target: RenameTarget::Device(device),
                        text: d.tag.to_string(),
                        anchor,
                        error: None,
                        focus: true,
                    });
                }
            }
            Some(MenuChoice::RenameLabel) => {
                if let Some(symbol) = interruption
                    && let Some(text) = document
                        .project()
                        .symbol(symbol)
                        .and_then(|s| model::symbol_text(document.project(), s))
                {
                    self.rename = Some(RenameBox {
                        target: RenameTarget::Label(symbol),
                        text,
                        anchor,
                        error: None,
                        focus: true,
                    });
                }
            }
            Some(MenuChoice::Key(k)) => {
                self.editor.key(document, k, &selection);
            }
            Some(MenuChoice::ConnectFrom(symbol, pin)) => {
                self.editor.begin_wire_at_pin(document, symbol, pin);
            }
            Some(MenuChoice::Command(id)) => self.commands.push(id),
            Some(MenuChoice::MakeCable) => self.editor.request_cable(menu_wires),
            Some(MenuChoice::NewPage) => {
                if let Some(p) = self.editor.new_page(document, page) {
                    self.goto = Some(p);
                }
            }
            None => {}
        }
    }
}

/// One context-menu row: the label, and the command's key from the keymap
/// on the right. An empty `id` (Move: a key the drawing reads itself) shows
/// "M".
pub(super) fn menu_row(
    ui: &mut egui::Ui,
    keys: &HashMap<&'static str, String>,
    label: &str,
    id: &str,
) -> bool {
    let mut button = egui::Button::new(label);
    match keys.get(id) {
        Some(key) => button = button.shortcut_text(key.as_str()),
        None if id.is_empty() => button = button.shortcut_text("M"),
        None => {}
    }
    ui.add(button).clicked()
}

#[derive(Clone, Copy)]
enum MenuChoice {
    Repeat,
    Potential(usize),
    /// A chip of the Set potential grid.
    Chip(usize),
    /// A project potential under Other…
    Other(usize),
    /// The name typed under New…
    New,
    /// Light up everything on the feed's potential.
    ShowWhere,
    /// Select everything on the feed's potential.
    SelectWhere,
    /// A chip of Override potential (`usize::MAX`: remove the override).
    WireOverride(usize),
    Rename,
    RenameLabel,
    Key(EditorKey),
    /// Start a wire at this pin.
    ConnectFrom(novo_core::SymbolId, u16),
    NewPage,
    MakeCable,
    Command(&'static str),
}
