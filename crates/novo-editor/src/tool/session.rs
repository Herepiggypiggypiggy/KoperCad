//! Editor set-up, the active tool and its options, cables, paste, text and notes.

use super::*;

impl Editor {
    pub fn new(catalog: Catalog) -> Self {
        Editor {
            catalog,
            tool: Tool::Select,
            last: None,
            cursor: None,
            target: None,
            grid: novo_symbols::GRID,
            auto_connect: true,
            align_guides: true,
            proposals: Vec::new(),
            proposal: 0,
            held: None,
            implicit_wire: false,
            pointer: None,
            supply_names: true,
            numbering: Numbering::default(),
            strip: None,
            wire_mode: WiringMode::default(),
            connect: ConnectMode::default(),
            hovered: None,
            hover_raw: None,
            cable_request: None,
            route_lines: false,
            route_request: None,
            paste_request: None,
            shape: None,
            text_look: super::TextLook::default(),
            text_request: None,
            wants_words: None,
            notice: None,
            clash: None,
            wiring_note: None,
            dropped: None,
            link_hint: None,
            row: None,
            changes: ChangeSet::default(),
            select: None,
        }
    }

    pub fn tool(&self) -> &Tool {
        &self.tool
    }

    /// Whether a tool other than selection is active (the canvas turns its
    /// own selection off then).
    pub fn tool_active(&self) -> bool {
        !matches!(self.tool, Tool::Select)
    }

    /// A wire or cable has been started and not finished: the step Esc and a
    /// right click take back.
    pub fn line_in_progress(&self) -> bool {
        match &self.tool {
            Tool::Wire(w) => w.start.is_some(),
            Tool::Cable(c) => !c.points.is_empty(),
            _ => false,
        }
    }

    /// What repeat-last-tool (the first context menu row on empty canvas)
    /// would bring back.
    pub fn repeat_label(&self) -> Option<String> {
        match self.last.as_ref()? {
            Tool::Place(p) => Some(format!(
                "Place {}",
                self.catalog
                    .get(&p.symbol)
                    .map_or(p.symbol.as_str(), |s| s.name.as_str())
            )),
            Tool::Wire(_) => Some("Wire".into()),
            Tool::Cable(_) => Some("Draw cable".into()),
            // A shape in hand is not brought back: it needs its window.
            Tool::Text => Some("Text".into()),
            _ => None,
        }
    }

    /// Whether a wire has been started and not finished: Q and Tab then
    /// steer it (end on a part, cycle its pins).
    pub fn is_wiring(&self) -> bool {
        matches!(&self.tool, Tool::Wire(w) if w.start.is_some())
    }

    /// Whether a step is in progress (a wire started, a move in hand).
    pub fn in_progress(&self) -> bool {
        match &self.tool {
            Tool::Wire(w) => w.start.is_some(),
            Tool::Cable(c) => !c.points.is_empty(),
            Tool::Move(_) | Tool::Paste(_) | Tool::Text => true,
            _ => false,
        }
    }

    /// What the last drop wired on its own and what it left alone and why.
    /// Information, not a refusal: the drop itself succeeded.
    pub fn wiring_note(&self) -> Option<&str> {
        self.wiring_note.as_deref()
    }

    /// Says once that proposed connections were dropped unanswered (Escape,
    /// undo, another edit or drop), so they never vanish silently.
    pub fn take_dropped_note(&mut self) -> Option<String> {
        self.dropped.take()
    }

    /// The last message for the user (a refused edit and why).
    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    /// The potential clash behind the last refused wire, if that was the reason.
    pub fn notice_clash(&self) -> Option<&crate::clash::PotentialClash> {
        let notice = self.notice.as_deref()?;
        self.clash
            .as_ref()
            .filter(|c| notice.ends_with(&c.message()))
    }

    /// Merges potential `from` into `into` as one undo step: the fix the
    /// refusal offers. The change is buffered for [`Editor::take_changes`].
    pub fn merge_potentials(
        &mut self,
        document: &mut Document,
        from: novo_core::PotentialId,
        into: novo_core::PotentialId,
    ) -> bool {
        let name = |id| {
            document
                .project()
                .potential(id)
                .map_or_else(|| "?".to_owned(), |p| p.name.clone())
        };
        let label = format!("Merge {} into {}", name(from), name(into));
        self.clash = None;
        match document.transact(label.clone(), |tx| {
            crate::clash::merge_potential(tx, from, into)
        }) {
            Ok(((), changes)) => {
                self.changes.merge(&changes);
                self.notice = Some(format!("{label}: draw the wire again"));
                true
            }
            Err(e) => {
                self.notice = Some(e.to_string());
                false
            }
        }
    }

    /// Whether the last message is a refusal. A few messages report a success ("Linked to -K1")
    /// and must not be drawn like an error.
    pub fn notice_is_refusal(&self) -> bool {
        self.notice
            .as_deref()
            .is_some_and(|n| !SUCCESS_NOTICES.iter().any(|ok| n.starts_with(ok)))
    }

    /// Says why a key did nothing; shown like any refused edit. Only the interactive view
    /// (the `egui` feature) sends keys.
    #[cfg(feature = "egui")]
    pub(crate) fn refuse(&mut self, why: impl Into<String>) {
        self.notice = Some(why.into());
    }

    /// What changed since the last call, for the canvas to redraw.
    pub fn take_changes(&mut self) -> ChangeSet {
        std::mem::take(&mut self.changes)
    }

    /// Adds a schematic page after `after`, named and formatted to follow
    /// it (`3` after `2`), as one undo step. Leaves any tool first.
    /// The change is buffered until [`Editor::take_changes`], as for
    /// [`Editor::rename_page`].
    pub fn new_page(&mut self, document: &mut Document, after: PageId) -> Option<PageId> {
        self.leave_tool();
        match document.transact("New page", |tx| crate::pages::add_page(tx, Some(after))) {
            Ok(((page, note), changes)) => {
                self.changes.merge(&changes);
                self.notice = note;
                Some(page)
            }
            Err(e) => {
                self.notice = Some(e.to_string());
                None
            }
        }
    }

    /// Renames a page as one undo step. A dotted, empty or taken name is
    /// refused with the reason in the notice (DESIGN.md §3).
    ///
    /// Like [`Editor::new_page`], the change is buffered in the editor
    /// until [`Editor::take_changes`]: a caller outside the canvas frame
    /// (the page list, the command field) takes it at once so storage
    /// records the rename in the same frame.
    pub fn rename_page(&mut self, document: &mut Document, page: PageId, name: &str) -> bool {
        let mut refused = None;
        let result = document.transact("Rename page", |tx| {
            refused = crate::pages::rename_page(tx, page, name).err();
            Ok(())
        });
        match (refused, result) {
            (Some(problem), _) => {
                self.notice = Some(problem);
                false
            }
            (None, Ok((_, changes))) => {
                self.changes.merge(&changes);
                self.notice = None;
                self.wiring_note = None;
                true
            }
            (None, Err(e)) => {
                self.notice = Some(e.to_string());
                false
            }
        }
    }

    /// A selection the editor wants shown (the device just placed).
    pub fn take_selection(&mut self) -> Option<Vec<AnyId>> {
        self.select.take()
    }

    /// The pointer position after snapping, in page millimetres.
    pub fn cursor(&self) -> Option<Point> {
        self.cursor
    }

    /// The pin, junction or wire under the pointer (or the pin Tab aimed at
    /// while wiring), which the view highlights.
    pub fn target(&self) -> Option<Target> {
        self.target
    }

    pub(super) fn set_tool(&mut self, tool: Tool) {
        if !matches!(tool, Tool::Select) {
            self.last = Some(tool.fresh());
        }
        self.tool = tool;
        self.implicit_wire = false;
        self.notice = None;
    }

    /// A double click on bare grid: the wire tool for one free wire. Esc
    /// on that wire goes back to selecting.
    pub fn begin_implicit_wire(&mut self) {
        self.begin_wire();
        self.implicit_wire = true;
    }

    /// Starts placing a library symbol; `parent` is the device code typed
    /// before it (`K1` in `K1 no`).
    pub fn begin_place(&mut self, symbol: &str, parent: Option<&str>) -> bool {
        if self.catalog.get(symbol).is_none() {
            self.notice = Some(format!("No symbol {symbol}"));
            return false;
        }
        let parent = match parent.map(|p| naming::parse_tag_input(p, &DeviceTag::default())) {
            None => None,
            Some(Ok(tag)) => Some(tag),
            Some(Err(e)) => {
                self.notice = Some(format!("Parent tag: {e}"));
                return false;
            }
        };
        self.set_tool(Tool::Place(PlaceTool {
            symbol: symbol.into(),
            parent,
            rotation: Rotation::R0,
            mirrored: false,
        }));
        true
    }

    /// What dropping a symbol does about facing free pins.
    pub fn connect_mode(&self) -> ConnectMode {
        self.connect
    }

    /// Chooses the facing-pin behavior (a per-user setting).
    pub fn set_connect_mode(&mut self, mode: ConnectMode) {
        self.connect = mode;
        if mode != ConnectMode::Ask {
            self.clear_proposals();
        }
    }

    /// Draws the facing wires of `symbols` inside the transaction that
    /// dropped them, when the mode is [`ConnectMode::Draw`]. A line that
    /// cannot be drawn is left out, not an error.
    pub(super) fn draw_facing(&self, tx: &mut novo_core::Tx<'_>, symbols: &[SymbolId]) {
        if !self.auto_connect || self.connect != ConnectMode::Draw {
            return;
        }
        let placed: Vec<SymbolInstance> = symbols
            .iter()
            .filter_map(|&s| tx.project().symbol(s).cloned())
            .collect();
        let found = self.facing(tx.project(), &placed);
        for f in found.wires {
            let _ = edit::accept(tx, &f);
        }
    }

    /// How the wire tool turns clicks into a route.
    pub fn wire_mode(&self) -> WiringMode {
        self.wire_mode
    }

    /// Chooses the wiring mode. The points of a wire in progress stay and
    /// the next click follows the new mode; wires that exist do not change.
    pub fn set_wire_mode(&mut self, mode: WiringMode) {
        if self.wire_mode != mode {
            self.wire_mode = mode;
            if let Tool::Wire(w) = &mut self.tool {
                w.flip = false;
            }
        }
        self.notice = None;
    }

    /// Shift+W.
    pub fn toggle_wire_mode(&mut self) {
        self.set_wire_mode(match self.wire_mode {
            WiringMode::Corners => WiringMode::Lines,
            WiringMode::Lines => WiringMode::Corners,
        });
    }

    /// Starts the wire tool.
    pub fn begin_wire(&mut self) {
        self.set_tool(Tool::Wire(WireTool::default()));
    }

    /// The pin the pointer is on with nothing in hand (what a right click there would use).
    pub fn pin_under_pointer(&self) -> Option<(SymbolId, u16)> {
        match (&self.tool, self.target) {
            (Tool::Select, Some(Target::Endpoint(Endpoint::Pin { symbol, pin }, _))) => {
                Some((symbol, pin))
            }
            _ => None,
        }
    }

    /// Starts a wire at `pin` of `symbol` (the right-click menu's Connect from here).
    pub fn begin_wire_at_pin(&mut self, doc: &Document, symbol: SymbolId, pin: u16) -> bool {
        let Some(at) = doc
            .project()
            .symbol(symbol)
            .and_then(|s| s.pin_position(pin))
        else {
            return false;
        };
        self.set_tool(Tool::Wire(WireTool {
            start: Some(Target::Endpoint(Endpoint::Pin { symbol, pin }, at)),
            ..WireTool::default()
        }));
        true
    }

    /// C: draw a cable. Click points for a line over the wires that belong
    /// to it; click the last point again or press Enter to finish.
    pub fn begin_cable(&mut self) {
        self.set_tool(Tool::Cable(CableTool::default()));
    }

    /// Makes a cable out of these wires without drawing a line (the
    /// right-click menu's Make cable): the app takes the request as it takes
    /// a drawn cable's.
    pub fn request_cable(&mut self, wires: Vec<WireId>) {
        if !wires.is_empty() {
            self.cable_request = Some(wires);
        }
    }

    /// Draws a line of the floor plan that is not a cable: a wall, or the
    /// two clicks that move a corner.
    pub fn begin_plan_line(&mut self, kind: LineKind) {
        self.set_tool(Tool::Cable(CableTool {
            kind,
            ..CableTool::default()
        }));
    }

    /// The corners of a finished floor plan line, once ([`Editor::route_lines`]).
    pub fn take_route_request(&mut self) -> Option<(LineKind, Vec<Point>)> {
        self.route_request.take()
    }

    /// The wires a finished cable line touched, once: the app makes the
    /// cable out of them.
    pub fn take_cable_request(&mut self) -> Option<Vec<WireId>> {
        self.cable_request.take()
    }

    /// Puts a copied drawing on the pointer (Ctrl+V): it follows the grid
    /// until a click, which the app answers with the paste.
    pub fn begin_paste(
        &mut self,
        symbols: Vec<SymbolInstance>,
        paths: Vec<Vec<Point>>,
        origin: Point,
    ) {
        self.set_tool(Tool::Paste(PasteTool {
            symbols,
            paths,
            origin,
            hold: None,
        }));
    }

    /// Draws the paste in hand at `at` instead of at the pointer (`None`:
    /// at the pointer). Nothing happens when no paste is in hand.
    pub fn hold_paste_at(&mut self, at: Option<Point>) {
        if let Tool::Paste(p) = &mut self.tool {
            p.hold = at;
        }
    }

    /// Arms the text tool (`draw.text`): the next click on the page says
    /// where the text goes; Esc cancels.
    pub fn begin_text(&mut self) {
        self.shape = None;
        self.set_tool(Tool::Text);
    }

    /// Arms the text tool to draw shapes like `look`: two clicks for each, until Esc. A shape is a
    /// free text with an outline, so the words can follow.
    pub fn begin_shape(&mut self, look: novo_symbols::page_shape::PageShape) {
        self.set_tool(Tool::Text);
        self.shape = Some(ShapeInHand {
            look,
            from: None,
            table: None,
            picture: None,
        });
    }

    /// Arms the text tool to put in one picture: two clicks say where and how large.
    pub fn begin_picture(&mut self, picture: super::PictureInHand) {
        use novo_symbols::page_shape::{PageShape, ShapeKind};
        self.begin_shape(PageShape::new(ShapeKind::Picture, [0.0, 0.0]));
        if let Some(shape) = &mut self.shape {
            shape.picture = Some(picture);
        }
    }

    /// Arms the text tool to put in one table with these cells (see `novo_symbols::page_table`) and
    /// text height: the next click says where its top left corner goes.
    pub fn begin_table(
        &mut self,
        look: novo_symbols::page_shape::PageShape,
        cells: String,
        height_mm: f64,
    ) {
        self.begin_shape(look);
        if let Some(shape) = &mut self.shape {
            shape.table = Some((cells, height_mm));
        }
    }

    /// The shape being drawn, if that is what the text tool does.
    pub fn drawing_shape(&self) -> Option<&ShapeInHand> {
        self.shape
            .as_ref()
            .filter(|_| matches!(self.tool, Tool::Text))
    }

    /// Changes how the next shapes look without ending the one in progress.
    pub fn set_shape_look(&mut self, look: novo_symbols::page_shape::PageShape) {
        if let Some(shape) = &mut self.shape {
            shape.look = look;
        }
    }

    /// A click of the shape tool: the first says where it starts, the second draws it.
    pub(super) fn shape_click(
        &mut self,
        doc: &mut Document,
        page: PageId,
        mut hand: ShapeInHand,
        at: Point,
    ) -> Clicked {
        if let Some((cells, height_mm)) = hand.table.take() {
            self.leave_tool();
            self.run(doc, "Table on the page", |tx| {
                let placement = TextPlacement {
                    offset: at,
                    ..Default::default()
                };
                let words = TextContent::Literal { text: cells };
                let text = tx.add_text(page, words, placement, None)?;
                tx.update::<novo_core::Text>(text, |t| {
                    t.height_mm = height_mm;
                    t.properties.insert(
                        novo_symbols::page_shape::SHAPE_KEY.into(),
                        novo_core::Value::Text(hand.look.to_text()),
                    );
                })
            });
            return Clicked::Edited;
        }
        let Some(from) = hand.from.take() else {
            hand.from = Some(at);
            self.shape = Some(hand);
            self.notice = None;
            return Clicked::Step;
        };
        let drawn = hand.drawn_to(from, at);
        if drawn.is_tiny() {
            hand.from = Some(from);
            self.shape = Some(hand);
            self.notice = Some("Too small: click further away".into());
            return Clicked::Refused;
        }
        let picture = hand.picture.take();
        self.shape = Some(hand);
        self.notice = None;
        let code = drawn.kind == novo_symbols::page_shape::ShapeKind::Qr;
        if picture.is_some() || code {
            // One picture for each file that was picked, and a code needs its words first.
            self.leave_tool();
        }
        let mut new = None;
        let label = format!("Draw {}", drawn.kind.label().to_lowercase());
        self.run(doc, &label, |tx| {
            let text = tx.add_text(
                page,
                TextContent::Literal {
                    text: String::new(),
                },
                TextPlacement {
                    offset: from,
                    ..Default::default()
                },
                None,
            )?;
            new = Some(text);
            tx.update::<novo_core::Text>(text, |t| {
                t.properties.insert(
                    novo_symbols::page_shape::SHAPE_KEY.into(),
                    novo_core::Value::Text(drawn.to_text()),
                );
                if let Some(picture) = picture {
                    t.properties.insert(
                        novo_symbols::page_shape::PICTURE_KEY.into(),
                        novo_core::Value::Text(picture.data),
                    );
                }
            })
        });
        self.wants_words = new.filter(|_| code);
        Clicked::Edited
    }

    /// A shape that was drawn just now and says nothing until it has words, once.
    pub fn take_wants_words(&mut self) -> Option<novo_core::TextId> {
        self.wants_words.take()
    }

    /// Whether the text tool is armed.
    pub fn placing_text(&self) -> bool {
        matches!(self.tool, Tool::Text)
    }

    /// Where the click of the text tool was (snapped), once: the view then
    /// asks for the words and adds the text.
    pub fn take_text_request(&mut self) -> Option<Point> {
        self.text_request.take()
    }

    /// Adds a free text with these words at `at` on `page`, one undo step,
    /// and returns it. Empty words add nothing.
    pub fn add_note(
        &mut self,
        doc: &mut Document,
        page: PageId,
        at: Point,
        words: &str,
    ) -> Option<novo_core::TextId> {
        let words = words.trim();
        if words.is_empty() {
            return None;
        }
        let mut made = None;
        let words = words.to_owned();
        let look = self.text_look;
        self.run(doc, "Add text", |tx| {
            let text = tx.add_text(
                page,
                TextContent::Literal { text: words },
                TextPlacement {
                    offset: at,
                    ..Default::default()
                },
                None,
            )?;
            if look != super::TextLook::default() {
                tx.update::<novo_core::Text>(text, |t| look.put_on(t))?;
            }
            made = Some(text);
            Ok(())
        });
        made
    }

    /// Whether a paste is in hand.
    pub fn pasting(&self) -> bool {
        matches!(self.tool, Tool::Paste(_))
    }

    /// Where the click that dropped a paste was (snapped), once: the app
    /// pastes there, offset by the clip's origin.
    pub fn take_paste_request(&mut self) -> Option<Point> {
        self.paste_request.take()
    }
}
