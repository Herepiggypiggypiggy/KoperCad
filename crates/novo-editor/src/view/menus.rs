//! The context menu.

use super::*;

/// A submenu of the right-click menu, which notes in `shown` where it is while it is open.
fn submenu(
    ui: &mut egui::Ui,
    shown: &std::cell::RefCell<Vec<egui::Rect>>,
    label: &str,
    rows: impl FnOnce(&mut egui::Ui),
) {
    ui.menu_button(format!("{label}  ›"), |ui| {
        rows(ui);
        shown.borrow_mut().push(ui.min_rect().expand(10.0));
    });
}

impl SchematicView {
    pub(super) fn context_menu(&mut self, ctx: &egui::Context, document: &mut Document) {
        if self.menu.is_none() {
            return;
        }
        let symbols: Vec<novo_core::SymbolId> = self
            .selection()
            .iter()
            .filter_map(|id| match id {
                novo_core::AnyId::Symbol(s) => Some(*s),
                _ => None,
            })
            .collect();
        let tag_pair = self.editor.swappable_devices(document, &symbols);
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
        // Where the open submenus are: a press on one is a press on the menu.
        let submenus = std::cell::RefCell::new(Vec::<egui::Rect>::new());
        let area = egui::Area::new(egui::Id::new("novo-editor-context"))
            .order(egui::Order::Foreground)
            .constrain(false)
            .fixed_pos(at)
            .show(ctx, |ui| {
                egui::Frame::menu(ui.style()).show(ui, |ui| {
                    // Rows fill the menu's width: fix it, or an area lets them
                    // run to the window's edge.
                    ui.set_width(240.0);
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
                            && kit_row(ui, label.as_str(), None)
                        {
                            chosen = Some(MenuChoice::Repeat);
                        }
                        for (label, id) in [
                            ("Place symbol  ›", "tool.place_wheel"),
                            ("Connect", "tool.connect"),
                            ("Draw cable", "tool.cable"),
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
                        submenu(ui, &submenus, "Paste special", |ui| {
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
                        submenu(ui, &submenus, "Page", |ui| {
                            if kit_row(ui, "New page after this", None) {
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
                                if kit_row(ui, label, None) {
                                    chosen = Some(MenuChoice::Command(id));
                                    ui.close();
                                }
                            }
                        });
                        return;
                    }
                    if let Some(pin) = menu.connect
                        && kit_row(ui, "Connect from here", None)
                    {
                        chosen = Some(MenuChoice::ConnectFrom(pin.0, pin.1));
                    }
                    let p = &menu.potentials;
                    if let Some(carried) = &p.carried {
                        novo_theme::widgets::menu_item(ui, None, carried.as_str(), None, false);
                    }
                    for (i, s) in p.declare.iter().enumerate() {
                        if kit_row(ui, &s.label, None) {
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
                        submenu(ui, &submenus, "New…", |ui| {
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
                            submenu(ui, &submenus, "Other…", |ui| {
                                for (i, spec) in feed.others.iter().enumerate() {
                                    if kit_row(ui, &spec.name, None) {
                                        chosen = Some(MenuChoice::Other(i));
                                        ui.close();
                                    }
                                }
                            });
                        }
                        if kit_row(ui, "Show where it goes", Some("Lights up what carries it on this page"))
                        {
                            chosen = Some(MenuChoice::ShowWhere);
                        }
                        if kit_row(
                            ui,
                            "Select those wires",
                            Some("Selects what carries it on this page, to act on together"),
                        ) {
                            chosen = Some(MenuChoice::SelectWhere);
                        }
                        if menu_row(ui, &self.shortcuts, "Rename", "edit.rename") {
                            chosen = Some(MenuChoice::RenameLabel);
                        }
                        if menu_row(ui, &self.shortcuts, "Number feeds", "feeds.number") {
                            chosen = Some(MenuChoice::Command("feeds.number"));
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
                        if w.overridden && kit_row(ui, "Remove override", None) {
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
                        if pe.overridden && kit_row(ui, "Reset PE override", None) {
                            chosen = Some(MenuChoice::Command("terminal.reset_pe"));
                        }
                        ui.separator();
                    }
                    if menu.device.is_some() {
                        if menu_row(ui, &self.shortcuts, "Rename", "edit.rename") {
                            chosen = Some(MenuChoice::Rename);
                        }
                        if kit_row(ui, "Properties…", Some("Double-click the device does the same"))
                        {
                            chosen = Some(MenuChoice::Command("edit.properties"));
                        }
                        if kit_row(ui, "Choose part…", Some("Opens the parts browser for this device"))
                        {
                            chosen = Some(MenuChoice::Command("parts.browser"));
                        }
                        if menu_row(ui, &self.shortcuts, "Go to partner", "nav.partner") {
                            chosen = Some(MenuChoice::Command("nav.partner"));
                        }
                    }
                    if menu.texts > 0
                        && kit_row(
                            ui,
                            "Text settings…",
                            Some("Size, turn, alignment and colour, and fields such as the page number"),
                        )
                    {
                        chosen = Some(MenuChoice::Command("draw.text_settings"));
                    }
                    if menu.texts > 0
                        && kit_row(
                            ui,
                            "Repeat on other pages…",
                            Some("The same words, frame or picture at the same place"),
                        )
                    {
                        chosen = Some(MenuChoice::Command("draw.repeat"));
                    }
                    // On a device or a pin the few actions that are asked for come
                    // first; the rest sit under More. Anything else (wires, feeds,
                    // terminals alone) lists its rows directly.
                    let object = menu.device.is_some() || menu.connect.is_some();
                    if object {
                        for (label, id, choice) in [
                            ("Rotate", "edit.rotate", MenuChoice::Key(EditorKey::Rotate)),
                            ("Delete", "edit.delete", MenuChoice::Key(EditorKey::Delete)),
                        ] {
                            if menu_row(ui, &self.shortcuts, label, id) {
                                chosen = Some(choice);
                            }
                        }
                        ui.separator();
                    }
                    let mut tail = |ui: &mut egui::Ui| {
                    if menu.device.is_some() {
                        if kit_row(ui, "Show in Cabinet", None) {
                            chosen = Some(MenuChoice::Command("nav.show_cabinet"));
                        }
                        if kit_row(ui, "Show in 3D", None) {
                            chosen = Some(MenuChoice::Command("nav.show_3d"));
                        }
                    }
                    if menu.interruptions > 0 {
                        // The wire's other end on another page.
                        if menu_row(ui, &self.shortcuts, "Go to partner", "nav.partner") {
                            chosen = Some(MenuChoice::Command("nav.partner"));
                        }
                        if menu_row(ui, &self.shortcuts, "Rename", "edit.rename") {
                            chosen = Some(MenuChoice::RenameLabel);
                        }
                        if kit_row(ui, "Number automatically", None) {
                            chosen = Some(MenuChoice::Command("interruption.renumber"));
                        }
                        if kit_row(ui, "Join into one wire", Some("Both points are on this page")) {
                            chosen = Some(MenuChoice::Command("wire.join"));
                        }
                        ui.separator();
                    }
                    if menu.terminals > 0 {
                        if menu.terminals > 1 {
                            if kit_row(ui, "Connect terminals", None) {
                                chosen = Some(MenuChoice::Command("terminal.connect"));
                            }
                            if kit_row(ui, "Disconnect terminals", None) {
                                chosen = Some(MenuChoice::Command("terminal.disconnect"));
                            }
                        }
                        submenu(ui, &submenus, "Strip number", |ui| {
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
                        if kit_row(ui, &text, None) {
                            chosen = Some(MenuChoice::Command(id));
                        }
                    }
                    if !menu.wires.is_empty() {
                        if kit_row(ui, "Re-route", Some("A fresh orthogonal route for the selected wires"))
                        {
                            chosen = Some(MenuChoice::Command("draw.tidy"));
                        }
                        if menu.wires.len() == 2
                            && kit_row(ui, "Swap connections", Some("The two wires change places at the device they both end on"))
                        {
                            chosen = Some(MenuChoice::Command("wire.swap_ends"));
                        }
                        if menu.wires.len() == 1
                            && kit_row(ui, "Contact in series…", Some("A contact of a relay in this wire, such as an interlock"))
                        {
                            chosen = Some(MenuChoice::Command("edit.series"));
                        }
                        if kit_row(ui, "Terminals in wires…", Some("A terminal in each selected wire, in one row"))
                        {
                            chosen = Some(MenuChoice::Command("wire.terminals"));
                        }
                        if kit_row(ui, "Cut into two links", Some("A short piece at each end, with one name"))
                        {
                            chosen = Some(MenuChoice::Command("wire.cut"));
                        }
                        submenu(ui, &submenus, "Wire number", |ui| {
                            for (label, id) in [
                                ("Set wire number…", "wires.set_number"),
                                ("Unlock wire number", "wires.unlock_number"),
                            ] {
                                if kit_row(ui, label, None) {
                                    chosen = Some(MenuChoice::Command(id));
                                    ui.close();
                                }
                            }
                        });
                        if kit_row(ui, "Make cable", Some("The selected wires become the cores of one cable"))
                        {
                            chosen = Some(MenuChoice::MakeCable);
                        }
                    }
                    // A selection of terminals already has a tall menu; its nets are
                    // one right-click away on the wire, and in Edit > Net.
                    if !menu.wires.is_empty() || menu.symbols > menu.terminals {
                        if kit_row(ui, "Select net", Some("Every wire of this net on the page"))
                        {
                            chosen = Some(MenuChoice::Command("net.select"));
                        }
                        if kit_row(ui, "Pages and devices on this net", Some("A list with a jump to each device and page"))
                        {
                            chosen = Some(MenuChoice::Command("net.trace"));
                        }
                    }
                    if kit_row(
                        ui,
                        "Select the same…",
                        Some("The same symbol, part or device, the whole circuit, or equal wires"),
                    ) {
                        chosen = Some(MenuChoice::Command("edit.select_like"));
                    }
                    if menu.symbols > 0 {
                        submenu(ui, &submenus, "Arrange", |ui| {
                            ui.set_width(220.0);
                            for (label, id, least) in [
                                ("Line up…", "edit.arrange", 2),
                                ("Copies in a row…", "edit.copies", 1),
                                ("Make room…", "edit.make_room", 1),
                                ("Swap symbol…", "edit.swap_symbol", 1),
                                ("Take out, join wires", "edit.take_out", 1),
                                ("Make or break contact", "edit.flip_contact", 1),
                                ("Contact in parallel…", "edit.parallel", 1),
("Across the coil…", "edit.across_coil", 1),
("Interlock two coils", "edit.interlock", 2),
                                ("One place up", "edit.step_back", 1),
("One place down", "edit.step_on", 1),
("Circuit to the left", "edit.circuit_left", 1),
                                ("Circuit to the right", "edit.circuit_right", 1),
                            ] {
                                if menu.symbols >= least && menu_row(ui, &self.shortcuts, label, id)
                                {
                                    chosen = Some(MenuChoice::Command(id));
                                }
                            }
                        });
                    }
                    if menu.contact
                        && kit_row(
                            ui,
                            "Another contact…",
                            Some("A free contact of the same device, or change places with a drawn one"),
                        )
                    {
                        chosen = Some(MenuChoice::Command("edit.contact"));
                    }
                    if menu.symbols > 1
                        && kit_row(
                            ui,
                            "Connect in a row…",
                            Some("The same point of every selected device, from each one to the next"),
                        )
                    {
                        chosen = Some(MenuChoice::Command("wire.row"));
                    }
                    if menu.symbols > 0
                        && kit_row(
                            ui,
                            "Supply…",
                            Some("A supply symbol at the same point of every selected device"),
                        )
                    {
                        chosen = Some(MenuChoice::Command("wire.supply"));
                    }
                    if menu.symbols > 0
                        && kit_row(
                            ui,
                            "Location frame…",
                            Some("A dashed frame that says where these devices are, such as +FLD"),
                        )
                    {
                        chosen = Some(MenuChoice::Command("edit.location_frame"));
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
                                    let fault_row = !menu.wires.is_empty() || menu.symbols > 0;
                    let mut rows = |ui: &mut egui::Ui| {
                        if let Some(pair) = tag_pair
                            && kit_row(ui, "Swap tags", None)
                        {
                            chosen = Some(MenuChoice::SwapTags(pair));
                        }
                        if menu.symbols > 0
                            && menu_row(ui, &self.shortcuts, "Zoom to selection", "view.zoom_selection")
                        {
                            chosen = Some(MenuChoice::Command("view.zoom_selection"));
                        }
                        if menu.symbols > 0 && kit_row(ui, "Save as macro", None) {
                            chosen = Some(MenuChoice::Command("macro.save"));
                        }
                        if menu.symbols == 1
                            && menu.terminals == 0
                            && kit_row(
                                ui,
                                "Send to PLC",
                                Some(
                                    "Draws the next free PLC channel of the right type beside the \
                                     contact, sensor or coil and connects it. Needs a PLC card \
                                     first (Draw > Add PLC card)",
                                ),
                            )
                        {
                            chosen = Some(MenuChoice::Command("plc.to_plc"));
                        }
                        if fault_row
                            && kit_row(
                                ui,
                                "Add fault...",
                                Some(
                                    "Open circuit, short between phases, to neutral or to earth, stuck \
                                     contact: added to the fault list, run in Simulate > Fault \
                                     scenarios",
                                ),
                            )
                        {
                            chosen = Some(MenuChoice::Command("sim.add_fault"));
                        }
                    };
                    rows(ui);
                    if menu.symbols > 0
                        && kit_row(
                            ui,
                            "Move to page…",
                            Some("The whole circuit to a free place on another page, with its links kept"),
                        )
                    {
                        chosen = Some(MenuChoice::Command("edit.move_to_page"));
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
                        if object && matches!(id, "edit.rotate" | "edit.delete") {
                            continue;
                        }
                        if menu_row(ui, &self.shortcuts, label, id) {
                            chosen = Some(choice);
                        }
                    }
                    };
                    if object {
                        submenu(ui, &submenus, "More", |ui| {
                            ui.set_width(240.0);
                            tail(ui);
                        });
                    } else {
                        tail(ui);
                    }
                    });
                    full_h = scroll.content_size.y;
                });
            });
        let clicked_outside = !menu.opened
            && ctx.input(|i| i.pointer.any_pressed())
            && !area.response.contains_pointer()
            && !ctx
                .input(|i| i.pointer.latest_pos())
                .is_some_and(|p| submenus.borrow().iter().any(|r| r.contains(p)));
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
            Some(MenuChoice::SwapTags(pair)) => {
                self.editor.swap_tags(document, pair);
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
    let shortcut = match keys.get(id) {
        Some(key) => Some(key.as_str()),
        None if id.is_empty() => Some("M"),
        None => None,
    };
    novo_theme::widgets::menu_item(ui, None, label, shortcut, true).clicked()
}

/// A context-menu row with no key: the kit's menu row, not a bordered button.
fn kit_row(ui: &mut egui::Ui, label: &str, hover: Option<&str>) -> bool {
    let response = novo_theme::widgets::menu_item(ui, None, label, None, true);
    let response = match hover {
        Some(text) => response.on_hover_text(text),
        None => response,
    };
    response.clicked()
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
    /// Give each of the two selected devices the other's tag.
    SwapTags([novo_core::DeviceId; 2]),
    NewPage,
    MakeCable,
    Command(&'static str),
}
