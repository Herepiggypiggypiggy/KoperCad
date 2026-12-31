//! The page scene: build, rebuild and apply model changes.

use super::*;

/// The canvas scene of one model page, kept in sync with the project.
pub struct PageScene {
    pub(super) page: PageId,
    pub(super) scene: Scene,
    pub(super) layers: ModelLayers,
    pub(super) ids: HashMap<ItemId, AnyId>,
    art_cache: HashMap<ArtKey, LocalArt>,
    /// Junction ends of each drawn wire, to redraw them when it goes.
    pub(super) wire_junctions: HashMap<WireId, [Option<JunctionId>; 2]>,
    /// The ends of each wire as last drawn: wires that share an end redraw together, because a
    /// dot marks the point where they part.
    pub(super) wire_ends: HashMap<WireId, [Endpoint; 2]>,
    /// What each drawn text is attached to, to redraw it when the text goes
    /// (a device tag text hides the symbol's own tag).
    pub(super) text_hosts: HashMap<TextId, AnyId>,
    /// The light colour inside the shapes of the page.
    /// Where a wire hops over others (`hops.rs`).
    pub(super) hops: std::collections::BTreeMap<WireId, super::hops::Hops>,
    pub(super) fills: HashMap<TextId, crate::shape::Primitive>,
    /// Notes by symbol, kept across rebuilds; see [`Self::set_notes`].
    pub(super) notes: HashMap<SymbolId, SymbolNote>,
    /// Where each text note sits in its symbol's item, and what it was
    /// drawn from, so it can be placed again when the drawing around it
    /// changes (see [`crate::note_place`]).
    pub(super) note_slots: HashMap<SymbolId, NoteSlot>,
    /// Device tags that may move off their library place.
    pub(super) tag_slots: HashMap<SymbolId, TagSlot>,
    /// The inner drawing frame of an ordinary page, which part texts stay inside.
    pub(super) inner_frame: Option<crate::Aabb>,
    /// Symbols that draw their device's part number (the label after the tag).
    pub(super) part_slots: HashMap<SymbolId, NoteSlot>,
    /// The device each drawn symbol belongs to: a part number must read as its own device's.
    /// Part labels drawn on two lines because one line found no free place.
    pub(super) part_wrapped: std::collections::HashSet<SymbolId>,
    /// The pin names of each symbol, in the scene's coordinates: not in the item until
    /// [`Self::place_pin_names`] has found each a place where it touches nothing.
    pub(super) pin_labels: HashMap<SymbolId, Vec<Label>>,
    /// Where each pin of a symbol with pin labels is and whether its lead runs up and down.
    pub(super) pin_leads: HashMap<SymbolId, Vec<(Vec2, bool)>>,
    /// What a generated page shows; see [`Self::set_sheet`].
    pub(super) sheet: Option<SheetContent>,
    /// The revision fields of the title block; see [`Self::set_revisions`].
    pub(super) revisions: Option<TitleRevisions>,
    /// The first terminal symbol of each run of one strip on this page,
    /// with the strip's tag it shows (see [`strip_heads`]).
    strip_heads: HashMap<SymbolId, String>,
    /// The label index of each drawn strip tag, before any cross-reference notes.
    pub(super) strip_tag_slots: HashMap<SymbolId, usize>,
    /// The strip names that stand above their row: where the name ends when it stands left of its
    /// terminal, and where it starts when it stands right of it; see `settle_strip_names`.
    pub(super) strips_above: HashMap<SymbolId, crate::Aabb>,
    /// Terminals of a crowded row that put their name on a second level
    /// (see [`terminal_levels`]): the shift along the symbol's own y axis.
    pub(super) name_levels: HashMap<SymbolId, super::notes::NameSpot>,
    /// Terminals with another strip's terminals just left of them on the
    /// row: a strip name they head goes above (see `terminal_crowds`).
    crowded: std::collections::HashSet<SymbolId>,
    /// The wire part under the pointer or selected, drawn emphasised.
    pub(super) focus: Option<WirePart>,
    /// Wires drawn in another colour and width than the style's; see
    /// [`Self::set_wire_looks`].
    pub(super) wire_looks: HashMap<WireId, WireLook>,
    /// Each drawn wire number, with the place it has now.
    pub(super) number_slots: HashMap<WireId, (super::wires::NumberSlot, Label)>,
    /// The cable each drawn wire is a core of, so a cable edit or removal
    /// redraws the wires it covered.
    pub(super) wire_cables: HashMap<WireId, novo_core::CableId>,
    /// A background drawing; see [`Self::set_underlay`].
    pub(super) underlay: Option<Underlay>,
    /// The language the texts are shown in, and the project's own title block.
    pub(super) language: Option<DrawingLanguage>,
    /// What stands on the wires besides their number.
    pub(super) wire_texts: WireTexts,
    /// The colours of [`ModelStyle::wire_key`].
    pub(super) coloring: Option<WireColoring>,
    pub(super) title: Option<novo_symbols::title_block::TitleBlock>,
    /// The colours and sizes it was given, and those with the project's own look.
    base_style: ModelStyle,
    pub(super) look: DrawingLook,
    /// Where the revision table stands, if the sheet shows one.
    pub(super) table_spot: Option<super::sheet::TableSpot>,
    pub style: ModelStyle,
}

/// Item id of a model object.
pub fn item_id(id: impl Into<AnyId>) -> ItemId {
    ItemId(id.into().raw())
}

impl PageScene {
    /// Builds the scene of `page` from scratch.
    pub fn new(project: &Project, page: PageId, art: &dyn SymbolArt) -> Self {
        let mut scene = Scene::new();
        let layers = ModelLayers {
            underlay: scene.add_layer(Layer::new("Underlay", -20)),
            frame: scene.add_layer(Layer::new("Frame", -10)),
            wires: scene.add_layer(Layer::new("Wires", 0)),
            symbols: scene.add_layer(Layer::new("Symbols", 10)),
            texts: scene.add_layer(Layer::new("Texts", 20)),
        };
        let mut s = Self {
            page,
            scene,
            layers,
            ids: HashMap::new(),
            art_cache: HashMap::new(),
            wire_junctions: HashMap::new(),
            wire_ends: HashMap::new(),
            text_hosts: HashMap::new(),
            hops: Default::default(),
            fills: HashMap::new(),
            notes: HashMap::new(),
            note_slots: HashMap::new(),
            tag_slots: HashMap::new(),
            inner_frame: None,
            part_slots: HashMap::new(),
            part_wrapped: std::collections::HashSet::new(),
            pin_labels: HashMap::new(),
            pin_leads: HashMap::new(),
            sheet: None,
            revisions: None,
            table_spot: None,
            strip_heads: HashMap::new(),
            strip_tag_slots: HashMap::new(),
            strips_above: HashMap::new(),
            name_levels: HashMap::new(),
            crowded: Default::default(),
            focus: None,
            wire_looks: HashMap::new(),
            wire_cables: HashMap::new(),
            number_slots: HashMap::new(),
            underlay: None,
            language: None,
            wire_texts: WireTexts::default(),
            coloring: None,
            title: None,
            base_style: ModelStyle::default(),
            look: DrawingLook::default(),
            style: ModelStyle::default(),
        };
        s.rebuild(project, art);
        s
    }

    /// How many part numbers the placement left off because even three
    /// lines found no free place (their text is empty). A drawing that
    /// silently loses part numbers shows up here and in the scene dump.
    pub fn parts_left_off(&self) -> usize {
        self.part_slots
            .iter()
            .filter(|(id, slot)| {
                self.scene
                    .get(item_id(AnyId::Symbol(**id)))
                    .and_then(|item| item.labels.get(slot.labels))
                    .is_some_and(|label| label.text.is_empty())
            })
            .count()
    }

    /// The part numbers that stand nearer to another device than to their own, with the symbol of
    /// the other one. A reader takes such a number for the neighbour's and orders the wrong part.
    pub fn parts_astray(&self) -> Vec<(SymbolId, String, SymbolId)> {
        let mut out: Vec<(SymbolId, String, SymbolId)> = self
            .part_slots
            .iter()
            .filter_map(|(id, slot)| {
                let item = self.scene.get(item_id(AnyId::Symbol(*id)))?;
                let label = item.labels.get(slot.labels)?;
                if label.text.is_empty() {
                    return None;
                }
                let (own, other) = self.nearest_devices(*id, item, &label.bounds());
                let (gap, symbol) = other?;
                (gap <= own).then(|| (*id, label.text.clone(), symbol))
            })
            .collect();
        out.sort();
        out
    }

    /// Of the texts of a view, planned by [`crate::label_plan::layout`], the part numbers that
    /// stand nearer to another device than to their own: enlarged to stay readable, a text can
    /// stand elsewhere than on paper.
    pub fn parts_astray_in(
        &self,
        view: &crate::Viewport,
        drawn: &[crate::label_plan::DrawnLabel],
    ) -> Vec<(SymbolId, String, SymbolId)> {
        let mut out = Vec::new();
        for d in drawn {
            let Some(AnyId::Symbol(id)) = self.model_id(d.item) else {
                continue;
            };
            let part = self.part_slots.get(&id).map(|slot| slot.labels);
            let Some(item) = self.scene.get(d.item).filter(|_| part == Some(d.label)) else {
                continue;
            };
            let at = crate::Aabb::from_corners(
                view.screen_to_world(d.bounds.min),
                view.screen_to_world(d.bounds.max),
            );
            let (own, other) = self.nearest_devices(id, item, &at);
            if let Some((_, symbol)) = other.filter(|(gap, _)| *gap <= own) {
                out.push((id, item.labels[d.label].text.clone(), symbol));
            }
        }
        out
    }

    /// Changes the colours and sizes and redraws every item.
    pub fn set_style(&mut self, style: ModelStyle, project: &Project, art: &dyn SymbolArt) {
        self.base_style = style;
        self.rebuild(project, art);
    }

    pub fn page(&self) -> PageId {
        self.page
    }

    /// The drawing alone, for a picture that is not edited.
    pub fn into_scene(self) -> Scene {
        self.scene
    }

    pub fn scene(&self) -> &Scene {
        &self.scene
    }

    /// Mutable access for layer visibility and locks.
    pub fn scene_mut(&mut self) -> &mut Scene {
        &mut self.scene
    }

    pub fn layers(&self) -> ModelLayers {
        self.layers
    }

    /// The model object behind a canvas item.
    pub fn model_id(&self, item: ItemId) -> Option<AnyId> {
        self.ids.get(&item).copied()
    }

    /// Rebuilds every item, for example after loading a file or changing
    /// the symbol library (this also drops the cached symbol drawings).
    pub fn rebuild(&mut self, project: &Project, art: &dyn SymbolArt) {
        self.scene.clear();
        self.ids.clear();
        self.art_cache.clear();
        self.wire_junctions.clear();
        self.wire_ends.clear();
        self.number_slots.clear();
        self.text_hosts.clear();
        self.fills.clear();
        self.hops.clear();
        self.note_slots.clear();
        self.tag_slots.clear();
        self.part_slots.clear();
        self.part_wrapped.clear();
        self.pin_labels.clear();
        self.pin_leads.clear();
        self.strip_tag_slots.clear();
        self.strips_above.clear();
        self.look = DrawingLook::of_project(project);
        self.style = self.look.on(&self.base_style);
        self.language = DrawingLanguage::of_project(project);
        self.wire_texts = WireTexts::of_project(project);
        self.coloring = (self.style.wire_key).map(|key| WireColoring::of_project(project, key));
        self.title = title_template(project);
        self.frame(project);
        self.draw_underlay();
        self.strip_heads = strip_heads(project, self.page);
        self.name_levels = terminal_levels(project, self.page);
        self.crowded = terminal_crowds(project, self.page);
        let contents = project.page_contents(self.page);
        for id in contents.symbols {
            self.sync_symbol(project, id, art);
        }
        self.sync_bars(project);
        for id in contents.junctions {
            self.sync_junction(project, id);
        }
        for id in contents.wires {
            self.sync_wire(project, id);
        }
        self.sync_hops(project);
        for id in contents.texts {
            self.sync_text(project, id);
        }
        self.settle_strip_names(None);
        self.place_wire_numbers(None);
        self.place_tags(None);
        self.place_part_labels(None);
        self.refresh_notes(None);
        self.place_pin_names(None);
        self.settle_revision_table(project);
    }

    /// Updates the scene after an edit. Returns whether anything changed.
    pub fn apply(&mut self, project: &Project, changes: &ChangeSet, art: &dyn SymbolArt) -> bool {
        if project.page(self.page).is_none() {
            let changed = !self.scene.is_empty();
            self.scene.clear();
            self.ids.clear();
            self.wire_junctions.clear();
            self.wire_ends.clear();
            self.text_hosts.clear();
            self.fills.clear();
            return changed;
        }
        if changes.info {
            // Another language or size touches every text of the page.
            if DrawingLanguage::of_project(project) != self.language
                || WireTexts::of_project(project) != self.wire_texts
                || DrawingLook::of_project(project) != self.look
            {
                self.rebuild(project, art);
                return true;
            }
            self.title = title_template(project);
        }
        if self.style.wire_key.is_some() {
            // An edit in one place can give wires all over the page another value.
            self.rebuild(project, art);
            return true;
        }
        let mut dirty: BTreeSet<AnyId> = BTreeSet::new();
        let mut frame_dirty = changes.info;
        let devices: BTreeSet<novo_core::DeviceId> = changes
            .added
            .iter()
            .chain(&changes.modified)
            .chain(&changes.removed)
            .filter_map(|&id| match id {
                AnyId::Device(d) => Some(d),
                _ => None,
            })
            .collect();
        if !devices.is_empty() {
            dirty.extend(
                project
                    .symbols()
                    .filter(|s| plan_circuit(s).is_some_and(|d| devices.contains(&d)))
                    .map(|s| AnyId::Symbol(s.id)),
            );
        }
        for &id in changes
            .added
            .iter()
            .chain(&changes.modified)
            .chain(&changes.removed)
        {
            dirty.insert(id);
            match id {
                // Wires follow the symbols and junctions they end on.
                AnyId::Symbol(s) => {
                    let pins = project.symbol(s).map_or(0, |s| s.pins.len());
                    for pin in 0..pins as u16 {
                        dirty.extend(project.wires_at(Endpoint::pin(s, pin)).map(AnyId::Wire));
                    }
                }
                AnyId::Junction(j) => {
                    dirty.extend(project.wires_at(Endpoint::junction(j)).map(AnyId::Wire));
                }
                // Tags are drawn on the device's symbols, and a strip's tag
                // is part of its terminals' designations.
                AnyId::Device(d) => {
                    dirty.extend(
                        project
                            .symbols_of_device(d)
                            .into_iter()
                            .map(|s| AnyId::Symbol(s.id)),
                    );
                    for t in project.terminals_of_strip(d) {
                        dirty.extend(
                            project
                                .symbols_of_terminal(t.id)
                                .into_iter()
                                .map(|s| AnyId::Symbol(s.id)),
                        );
                    }
                }
                // Feed symbols show the potential's name, and so do the
                // potential labels of the wires that define it.
                AnyId::Potential(_) => {
                    for r in project.referrers(id) {
                        match r {
                            AnyId::Symbol(_) => {
                                dirty.insert(r);
                            }
                            AnyId::Wire(w) => {
                                dirty.extend(project.texts_of(w).into_iter().map(AnyId::Text));
                            }
                            _ => {}
                        }
                    }
                }
                // A text's host draws its own tag only while no device tag
                // text is attached to it, before and after the edit.
                AnyId::Text(t) => {
                    let old = self.text_hosts.get(&t).copied();
                    let new = project.text(t).and_then(|t| t.attached_to);
                    dirty.extend(
                        old.into_iter()
                            .chain(new)
                            .filter(|h| matches!(h, AnyId::Symbol(_))),
                    );
                }
                AnyId::Terminal(t) => dirty.extend(
                    project
                        .symbols_of_terminal(t)
                        .into_iter()
                        .map(|s| AnyId::Symbol(s.id)),
                ),
                // A cable is drawn as a sheath over its core wires: those
                // wires, as they were and as they are now, redraw.
                AnyId::Cable(c) => {
                    dirty.extend(
                        self.wire_cables
                            .iter()
                            .filter(|&(_, &cable)| cable == c)
                            .map(|(&w, _)| AnyId::Wire(w)),
                    );
                    if let Some(cable) = project.cable(c) {
                        dirty.extend(cable.cores.iter().filter_map(|k| k.wire).map(AnyId::Wire));
                    }
                }
                // Any page coming, going or changing can change "n of m".
                AnyId::Page(_) => frame_dirty = true,
                _ => {}
            }
        }
        // A strip's name sits at the first terminal of each run: any
        // terminal edit can move it to another symbol.
        let terminals_touched = dirty.iter().any(|id| match id {
            AnyId::Device(_) | AnyId::Terminal(_) => true,
            AnyId::Symbol(s) => {
                self.strip_heads.contains_key(s)
                    // A removed symbol may have split a run.
                    || project
                        .symbol(*s)
                        .is_none_or(|s| {
                            // A device beside a terminal row takes room its names used.
                            matches!(
                                s.role,
                                SymbolRole::Terminal { .. } | SymbolRole::Device { .. }
                            )
                        })
            }
            _ => false,
        });
        if terminals_touched {
            self.sync_bars(project);
            let heads = strip_heads(project, self.page);
            for (s, tag) in self.strip_heads.iter().chain(&heads) {
                if self.strip_heads.get(s) != Some(tag) || heads.get(s) != Some(tag) {
                    dirty.insert(AnyId::Symbol(*s));
                }
            }
            self.strip_heads = heads;
            // A terminal that moved or was added changes the pitch of its
            // row: every terminal whose level changed is drawn again.
            let levels = terminal_levels(project, self.page);
            for (s, level) in self.name_levels.iter().chain(&levels) {
                if self.name_levels.get(s) != Some(level) || levels.get(s) != Some(level) {
                    dirty.insert(AnyId::Symbol(*s));
                }
            }
            self.name_levels = levels;
            let crowded = terminal_crowds(project, self.page);
            dirty.extend(
                self.crowded
                    .symmetric_difference(&crowded)
                    .map(|s| AnyId::Symbol(*s)),
            );
            self.crowded = crowded;
        }
        // A junction's glyph follows the wires leaving it, before and after
        // the edit (a removed wire is gone from the project).
        let wires: Vec<WireId> = dirty
            .iter()
            .filter_map(|id| match id {
                AnyId::Wire(w) => Some(*w),
                _ => None,
            })
            .collect();
        // Wires that share an end with a changed wire: the dot where they part moves with it.
        let mut neighbours: Vec<AnyId> = Vec::new();
        for &w in &wires {
            let old = self.wire_ends.get(&w).copied();
            let new = project.wire(w).map(|w| w.ends());
            for end in old.into_iter().chain(new).flatten() {
                neighbours.extend(project.wires_at(end).map(AnyId::Wire));
            }
        }
        dirty.extend(neighbours);
        let wires: Vec<WireId> = dirty
            .iter()
            .filter_map(|id| match id {
                AnyId::Wire(w) => Some(*w),
                _ => None,
            })
            .collect();
        for w in wires {
            let old = self.wire_junctions.get(&w).copied().unwrap_or_default();
            let new = project.wire(w).map(junctions_of).unwrap_or_default();
            dirty.extend(old.into_iter().chain(new).flatten().map(AnyId::Junction));
        }
        // Labels move with their host and show its values (a wire's number
        // or potential, a symbol's tag).
        let hosts: Vec<AnyId> = dirty
            .iter()
            .copied()
            .filter(|id| matches!(id, AnyId::Symbol(_) | AnyId::Junction(_) | AnyId::Wire(_)))
            .collect();
        for host in hosts {
            dirty.extend(project.texts_of(host).into_iter().map(AnyId::Text));
        }
        if frame_dirty {
            // A text can print the page's title or number, like the title block.
            dirty.extend(self.field_texts(project).into_iter().map(AnyId::Text));
        }
        let rev = self.scene.revision();
        if frame_dirty {
            self.frame(project);
        } else if !dirty.is_empty() {
            self.draw_legend(project);
            self.draw_function_row(project);
        }
        // Where the drawing changed, so only the notes near it are placed
        // again.
        let mut touched = Vec::new();
        for id in dirty {
            let key = item_id(id);
            touched.extend(self.scene.item_bounds(key));
            match id {
                AnyId::Symbol(s) => self.sync_symbol(project, s, art),
                AnyId::Junction(j) => self.sync_junction(project, j),
                AnyId::Wire(w) => self.sync_wire(project, w),
                AnyId::Text(t) => self.sync_text(project, t),
                _ => {}
            }
            touched.extend(self.scene.item_bounds(key));
        }
        touched.extend(self.sync_hops(project));
        let strips = self.settle_strip_names(Some(&touched));
        touched.extend(strips);
        let numbers = self.place_wire_numbers(Some(&touched));
        touched.extend(numbers);
        let moved = self.place_tags(Some(&touched));
        touched.extend(moved);
        let parts = self.place_part_labels(Some(&touched));
        touched.extend(parts);
        self.refresh_notes(Some(&touched));
        self.place_pin_names(Some(&touched));
        self.settle_revision_table(project);
        self.scene.revision() != rev
    }

    pub(super) fn remove(&mut self, id: AnyId) {
        let item = item_id(id);
        self.scene.remove(item);
        self.ids.remove(&item);
    }

    pub(super) fn put(&mut self, id: AnyId, item: Item) {
        let key = item_id(id);
        self.ids.insert(key, id);
        self.scene.insert(key, item);
    }

    pub(super) fn sync_symbol(&mut self, project: &Project, id: SymbolId, art: &dyn SymbolArt) {
        self.strip_tag_slots.remove(&id);
        self.strips_above.remove(&id);
        self.part_slots.remove(&id);
        self.part_wrapped.remove(&id);
        let Some(sym) = project.symbol(id).filter(|s| s.page == self.page) else {
            self.remove(id.into());
            self.note_slots.remove(&id);
            self.tag_slots.remove(&id);
            self.pin_labels.remove(&id);
            return;
        };
        let place = placement(&sym.placement);
        let style = self.style.symbol;
        let draw = || LocalArt {
            primitives: art
                .artwork(sym)
                .unwrap_or_else(|| PlaceholderArt::draw(sym, style))
                .into(),
            labels: art.labels(sym).into(),
        };
        let local = match art.cache_key(sym) {
            Some(key) => self.art_cache.entry(key).or_insert_with(draw).clone(),
            None => draw(),
        };
        let mut item = Item::new(self.layers.symbols).body_pick();
        item.primitives = local
            .primitives
            .iter()
            .map(|p| {
                let mut p = p.transformed(&place);
                if let Some(stroke) = &mut p.stroke {
                    stroke.width *= self.look.symbol_lines;
                }
                p
            })
            .collect();
        let (pins, plain): (Vec<Label>, Vec<Label>) = local
            .labels
            .iter()
            .map(|l| {
                let mut l = l.transformed(&place).colored(style.color).inside();
                // The other side of the lead has to read the same as the first choice.
                if let Some(alt) = l.alt.take() {
                    l.alt = Some(Box::new(alt.colored(style.color).inside()));
                }
                l
            })
            .partition(|l| l.alt.is_some());
        item.labels = plain;
        let mut pins = pins;
        if self.style.pin_numbers {
            // Pin numbers are placed like pin names: beside the lead, else on its other side,
            // else not at all, so a wire drawn along the pin never runs through one (RW-53).
            let named: Vec<Label> = item.labels.iter().chain(&pins).cloned().collect();
            pins.extend(pin_number_labels(
                sym,
                &named,
                &leads_of(sym, art),
                &self.style,
            ));
        }
        if pins.is_empty() {
            self.pin_labels.remove(&id);
            self.pin_leads.remove(&id);
        } else {
            self.pin_labels.insert(id, pins);
            let directions = leads_of(sym, art);
            let leads = (0..sym.pins.len() as u16)
                .filter_map(|i| {
                    let at = sym.pin_position(i)?;
                    let vertical = matches!(
                        directions[usize::from(i)],
                        novo_core::Direction::Up | novo_core::Direction::Down
                    );
                    Some((Vec2::new(at.x as f32, at.y as f32), vertical))
                })
                .collect();
            self.pin_leads.insert(id, leads);
        }
        item.snap_points = (0..sym.pins.len() as u16)
            .filter_map(|i| sym.pin_position(i))
            .map(|p| SnapPoint::connection(vec(p)))
            .collect();
        // A device tag text record draws the tag itself; never draw it twice.
        let tag_text = project.texts_of(id).into_iter().any(|t| {
            project
                .text(t)
                .is_some_and(|t| t.content == TextContent::DeviceTag)
        });
        let text =
            symbol_text(project, sym).filter(|_| !tag_text && !repeats_pin_tag(project, sym));
        let mut tag = None;
        let mut tag_slot = None;
        if let Some(text) = text {
            // To the right of the placed symbol, vertically centred on its
            // pins, whatever its rotation or mirroring.
            let origin = vec(sym.placement.origin);
            let b = crate::Aabb::from_points(
                (0..sym.pins.len() as u16)
                    .filter_map(|i| sym.pin_position(i))
                    .map(vec),
            );
            let spot = self.name_levels.get(&id).copied();
            let mut turn = 0.0;
            let (pos, anchor) = match art.tag_anchor(sym) {
                // A name in a tight row of terminals: right of the lead.
                Some((p, a)) => match spot {
                    Some(NameSpot::Beside(y)) => (
                        place.affine().transform_point2(Vec2::new(NAME_OFF_LEAD, y)),
                        tag_anchor_after(Anchor::CenterLeft, &place),
                    ),
                    // Upright, read from the right side of the page like a wire number.
                    Some(NameSpot::Upright(from, to)) => {
                        turn = -std::f32::consts::FRAC_PI_2;
                        let x = NAME_OFF_LEAD + self.style.tag_height * 0.5;
                        let ends =
                            [from, to].map(|y| place.affine().transform_point2(Vec2::new(x, y)));
                        let low = if ends[0].y > ends[1].y {
                            ends[0]
                        } else {
                            ends[1]
                        };
                        (low, Anchor::CenterLeft)
                    }
                    Some(NameSpot::Shift(by)) => (
                        place.affine().transform_point2(p + Vec2::new(0.0, by)),
                        tag_anchor_after(a, &place),
                    ),
                    None => (
                        place.affine().transform_point2(p),
                        tag_anchor_after(a, &place),
                    ),
                },
                None if b.is_empty() => (origin + Vec2::new(5.0, 0.0), Anchor::CenterLeft),
                None => (
                    Vec2::new(b.max.x.max(origin.x + 2.5) + 5.0, b.center().y),
                    Anchor::CenterLeft,
                ),
            };
            // The tag is the device's own text: horizontal (but for the name of a
            // terminal with no room beside it), and always the item's first label.
            let label = Label::new(pos, text, self.style.tag_height)
                .anchored(anchor)
                .rotated(turn)
                .colored(self.style.tag_color);
            tag = Some(label.clone());
            item.labels.insert(0, label);
            if matches!(
                sym.role,
                SymbolRole::Device { .. }
                    | SymbolRole::PotentialFeed { .. }
                    | SymbolRole::Interruption { .. }
            ) {
                tag_slot = Some((pos, anchor));
            }
        }
        if let Some(strip) = self.strip_heads.get(&id) {
            let crowded = self.crowded.contains(&id);
            // Left of the run's first terminal and of every label already
            // on its row (the terminal's own name, a pin number), so the
            // two never overlap at any zoom: label boxes are in mm.
            let b = item
                .primitives
                .iter()
                .fold(crate::Aabb::EMPTY, |b, p| b.union(&p.shape.bounds()));
            let (mut x, y) = if b.is_empty() {
                let o = vec(sym.placement.origin);
                (o.x, o.y)
            } else {
                (b.min.x, b.center().y)
            };
            let h = self.style.tag_height;
            for l in &item.labels {
                let lb = l.bounds();
                if lb.min.y < y + h * 0.5 && lb.max.y > y - h * 0.5 {
                    x = x.min(lb.min.x);
                }
            }
            let label = if crowded
                && !b.is_empty()
                && matches!(
                    sym.placement.rotation,
                    novo_core::Rotation::R90 | novo_core::Rotation::R270
                ) {
                // A rotated column: another strip or a device stands above
                // its head and its tag hangs left of the head's row, so the
                // name drops to the gap between the first two terminals.
                Label::new(Vec2::new(x - 2.0, y + h * 1.2), strip.clone(), h)
                    .anchored(Anchor::CenterRight)
            } else if crowded && !b.is_empty() {
                // Another strip's terminals stand just left: its names
                // would run into this one, so the name goes above.
                // It ends left of the terminal or, where a wire runs there, starts right of it.
                let ends = Vec2::new(x - 1.0, b.min.y - 1.0);
                let starts = Vec2::new(b.center().x + 1.0, b.min.y - 1.0);
                self.strips_above.insert(id, crate::Aabb::new(ends, starts));
                Label::new(Vec2::new(x - 1.0, b.min.y - 1.0), strip.clone(), h)
                    .anchored(Anchor::BottomRight)
            } else {
                Label::new(Vec2::new(x - 2.0, y), strip.clone(), h).anchored(Anchor::CenterRight)
            };
            self.strip_tag_slots.insert(id, item.labels.len());
            item.labels.push(label.colored(self.style.tag_color));
        }
        let ink = item
            .primitives
            .iter()
            .fold(crate::Aabb::EMPTY, |b, p| b.union(&p.shape.bounds()));
        if let SymbolRole::Device { device, .. } = &sym.role {
            item.owner = Some(crate::owner::Owner {
                device: item_id(AnyId::Device(*device)),
                ink: item.primitives.len(),
                tagged: tag_slot.is_some() && !ink.is_empty(),
            });
        }
        // The description a device writes on the drawing, then its part. A cross reference wins; a
        // transformer otherwise shows its part and rating under the tag.
        if let Some(tag) = tag.as_ref()
            && !art.shows_part_text(sym)
            && let lines = {
                let mut lines = description_lines(project, sym, self.language.as_ref());
                let part = part_number_lines(project, sym, self.style.part_numbers_default);
                lines.extend(part.into_iter().flatten());
                lines
            }
            && !lines.is_empty()
        {
            let note = SymbolNote {
                symbol: id,
                lines,
                warning: false,
                anchor: NoteAnchor::Part,
                rows: Vec::new(),
                density: NoteDensity::default(),
                fade: NoteFade::Clear,
            };
            // Placed like a note (clear of wires, symbols and text) but kept
            // by the symbol, not by the cross reference slot, and not moved
            // by a dragged note.
            if let Some(slot) = self.add_note(id, &mut item, Some(tag), &note, sym, false) {
                self.part_slots.insert(id, slot);
            }
        }
        let part_note = || {
            let SymbolRole::Device { device, .. } = &sym.role else {
                return None;
            };
            let mut lines = description_lines(project, sym, self.language.as_ref());
            lines.extend(part_text_lines(project, *device));
            (!lines.is_empty() && art.shows_part_text(sym)).then(|| SymbolNote {
                symbol: id,
                lines,
                warning: false,
                anchor: NoteAnchor::Part,
                rows: Vec::new(),
                density: NoteDensity::default(),
                fade: NoteFade::Clear,
            })
        };
        // A point on a floor plan names the circuit that feeds it, the letter
        // of its switch group and the height it is mounted at.
        let circuit_note = || {
            let lines = plan_note(project, sym);
            (!lines.is_empty()).then(|| SymbolNote {
                symbol: id,
                lines,
                warning: false,
                anchor: NoteAnchor::Part,
                rows: Vec::new(),
                density: NoteDensity::default(),
                fade: NoteFade::Clear,
            })
        };
        let slot = self
            .notes
            .get(&id)
            .cloned()
            .or_else(part_note)
            .or_else(circuit_note)
            .and_then(|note| {
                // Poles in a row keep their notes at the same place by their
                // own ink, not under the one tag the row shows.
                let tag = tag.as_ref().filter(|_| !in_pole_row(project, sym));
                self.add_note(id, &mut item, tag, &note, sym, true)
            });
        match slot {
            Some(slot) => self.note_slots.insert(id, slot),
            None => self.note_slots.remove(&id),
        };
        match tag_slot {
            Some(at) if !ink.is_empty() => {
                self.tag_slots.insert(
                    id,
                    TagSlot {
                        preferred: at,
                        ink,
                        at,
                    },
                );
            }
            _ => {
                self.tag_slots.remove(&id);
            }
        }
        self.put(id.into(), item);
    }
}

/// The lines under a floor plan point: `F1 a`, then `300 mm`. The properties
/// are written by novo-checks `plan`.
fn plan_note(project: &Project, sym: &SymbolInstance) -> Vec<String> {
    let mut first: Vec<String> = Vec::new();
    if let Some(d) = plan_circuit(sym).and_then(|d| project.device(d)) {
        first.push(d.tag.to_string().trim_start_matches('-').to_owned());
    }
    if let Some(novo_core::Value::Text(letter)) = sym.properties.get("plan.group") {
        first.push(letter.clone());
    }
    let mut lines = Vec::new();
    if !first.is_empty() {
        lines.push(first.join(" "));
    }
    match sym.properties.get("plan.height_mm") {
        Some(novo_core::Value::Float(mm)) => lines.push(format!("{mm:.0} mm")),
        Some(novo_core::Value::Int(mm)) => lines.push(format!("{mm} mm")),
        _ => {}
    }
    lines
}

/// The protective device a floor plan point says feeds it (the symbol
/// property `plan.circuit`, see novo-checks `plan::KEY_CIRCUIT`).
pub(super) fn plan_circuit(sym: &SymbolInstance) -> Option<novo_core::DeviceId> {
    match sym.properties.get("plan.circuit")? {
        novo_core::Value::Int(raw) => u64::try_from(*raw).ok().map(novo_core::DeviceId),
        _ => None,
    }
}

/// The way a wire leaves each pin of `sym` on the page: what the pin stores, else what the library
/// draws, else the side of the pins' own extent it stands on, with the top and bottom rows first
/// (the poles of a device share a row, whichever pole the symbol's origin is at).
fn leads_of(sym: &SymbolInstance, art: &dyn SymbolArt) -> Vec<novo_core::Direction> {
    use novo_core::Direction;
    let at: Vec<_> = (0..sym.pins.len() as u16)
        .map(|i| sym.pin_position(i).unwrap_or(sym.placement.origin))
        .collect();
    let low = |f: fn(&novo_core::Point) -> f64| at.iter().map(f).fold(f64::INFINITY, f64::min);
    let high = |f: fn(&novo_core::Point) -> f64| at.iter().map(f).fold(f64::NEG_INFINITY, f64::max);
    let (top, bottom) = (low(|p| p.y), high(|p| p.y));
    let middle = (low(|p| p.x) + high(|p| p.x)) * 0.5;
    (0..sym.pins.len() as u16)
        .zip(&at)
        .map(|(i, p)| {
            sym.pin_direction(i)
                .or_else(|| {
                    art.lead_direction(sym, i)
                        .map(|d| sym.placement.apply_direction(d))
                })
                .unwrap_or(if top < bottom && p.y <= top {
                    Direction::Up
                } else if top < bottom && p.y >= bottom {
                    Direction::Down
                } else if p.x < middle {
                    Direction::Left
                } else if p.x > middle {
                    Direction::Right
                } else if p.y < sym.placement.origin.y {
                    Direction::Up
                } else {
                    Direction::Down
                })
        })
        .collect()
}

/// The pin numbers of a device symbol (13, 14, A1, A2...), a small secondary
/// label beside each pin on the side its wire does not take, so panel builders
/// can wire from the drawing (F15-2). A pin at the top or the bottom has its number just below
/// it, so the numbers of the poles of a device stand in two straight rows. Pins whose number the symbol's own art
/// already prints, unnamed pins and the symbols that are not devices get none.
fn pin_number_labels(
    sym: &SymbolInstance,
    drawn: &[Label],
    directions: &[novo_core::Direction],
    style: &super::ModelStyle,
) -> Vec<Label> {
    use novo_core::Direction;
    if !matches!(sym.role, SymbolRole::Device { .. }) {
        return Vec::new();
    }
    let path = novo_symbols::Pack::path_of(&sym.symbol.0);
    if path.starts_with("connectivity/") || path.starts_with("terminals") || path == "import/box" {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (i, pin) in sym.pins.iter().enumerate() {
        let name = pin.name.trim();
        if name.is_empty()
            || drawn.iter().any(|l| {
                l.text
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|w| w == name)
            })
        {
            continue;
        }
        let Some(at_pt) = sym.pin_position(i as u16) else {
            continue;
        };
        let at = at_pt;
        let at = Vec2::new(at.x as f32, at.y as f32);
        let h = style.pin_number_height;
        let below = [
            (Vec2::new(1.2, 0.6), Anchor::TopLeft),
            (Vec2::new(-1.2, 0.6), Anchor::TopRight),
        ];
        let above = [
            (Vec2::new(1.2, -0.6), Anchor::BottomLeft),
            (Vec2::new(-1.2, -0.6), Anchor::BottomRight),
        ];
        // The places to try, best first. A top pin whose number finds no room below it (a box
        // that starts at the pin) has it above.
        let spots = match directions[i] {
            Direction::Up => [below, above].concat(),
            Direction::Down => below.to_vec(),
            Direction::Left => vec![
                (Vec2::new(-0.8, -0.8), Anchor::BottomRight),
                (Vec2::new(-0.8, 0.8), Anchor::TopRight),
            ],
            Direction::Right => vec![
                (Vec2::new(0.8, -0.8), Anchor::BottomLeft),
                (Vec2::new(0.8, 0.8), Anchor::TopLeft),
            ],
        };
        let chain = spots.into_iter().rev().fold(None, |next, (off, anchor)| {
            let mut label = Label::new(at + off, name, h)
                .anchored(anchor)
                .colored(style.pin_number_color)
                .secondary()
                .inside();
            label.alt = next;
            Some(Box::new(label))
        });
        out.extend(chain.map(|c| *c));
    }
    out
}

#[cfg(test)]
mod plan_note_tests {
    use novo_core::{DeviceTag, Document, Placement, Point, Value};

    use super::*;

    #[test]
    fn a_plan_point_shows_circuit_letter_and_height() {
        let mut doc = Document::default();
        let (page, _) = doc.transact("page", |tx| tx.add_page("1")).expect("page");
        let ((symbol, breaker), _) = doc
            .transact("place", |tx| {
                let breaker = tx.add_device(DeviceTag::parse("-F2")?, "")?;
                let symbol = tx.place_symbol(
                    page,
                    "iec/installation/switch_single",
                    Placement::at(Point::new(40.0, 40.0)),
                    Vec::new(),
                    SymbolRole::Unassigned,
                )?;
                Ok((symbol, breaker))
            })
            .expect("place");
        let note = |doc: &Document| {
            let project = doc.project();
            plan_note(project, project.symbol(symbol).expect("symbol"))
        };
        assert!(note(&doc).is_empty());
        let set = |doc: &mut Document, key: &str, value: Value| {
            doc.execute(novo_core::Command::SetProperty {
                target: symbol.into(),
                key: key.into(),
                value: Some(value),
            })
            .expect("set");
        };
        set(&mut doc, "plan.height_mm", Value::Float(1100.0));
        assert_eq!(note(&doc), ["1100 mm"]);
        set(&mut doc, "plan.group", Value::Text("a".into()));
        let id = i64::try_from(breaker.raw()).expect("id");
        set(&mut doc, "plan.circuit", Value::Int(id));
        assert_eq!(note(&doc), ["F2 a", "1100 mm"]);
    }
}
