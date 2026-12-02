//! The insert popup: part search and favourites.

use super::*;

impl SchematicView {
    pub(super) fn insert_popup(&mut self, ctx: &egui::Context) {
        let Some(search) = &mut self.insert else {
            return;
        };
        let mut pick: Option<Match> = None;
        let mut close = false;
        // Digits pick a favourite while nothing is typed.
        if search.query.is_empty() {
            for (n, key) in [
                Key::Num1,
                Key::Num2,
                Key::Num3,
                Key::Num4,
                Key::Num5,
                Key::Num6,
                Key::Num7,
                Key::Num8,
                Key::Num9,
            ]
            .into_iter()
            .enumerate()
            {
                if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, key))
                    && let Some(id) = self.editor.catalog.favourite(n + 1)
                {
                    pick = Some(Match {
                        symbol: id.into(),
                        name: String::new(),
                        parent: None,
                        hint: String::new(),
                    });
                }
            }
        }
        let hits: Vec<Match> = self
            .editor
            .catalog
            .search(&search.query)
            .into_iter()
            .take(SEARCH_ROWS)
            .collect();
        let (up, down, enter, escape) = ctx.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::ArrowUp),
                i.consume_key(Modifiers::NONE, Key::ArrowDown),
                i.consume_key(Modifiers::NONE, Key::Enter),
                i.consume_key(Modifiers::NONE, Key::Escape),
            )
        });
        if up {
            search.selected = search.selected.saturating_sub(1);
        }
        if down && search.selected + 1 < hits.len() {
            search.selected += 1;
        }
        search.selected = search.selected.min(hits.len().saturating_sub(1));
        if enter && let Some(hit) = hits.get(search.selected) {
            pick = Some(hit.clone());
        }
        if escape {
            close = true;
        }
        let favourites: Vec<String> = self
            .editor
            .catalog
            .favourites()
            .iter()
            .enumerate()
            .map(|(i, id)| {
                let name = self
                    .editor
                    .catalog
                    .get(id)
                    .map_or(id.as_str(), |s| s.name.as_str());
                format!("{} {}", i + 1, short(name))
            })
            .collect();
        egui::Area::new(egui::Id::new("novo-editor-insert"))
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(
                search.anchor.x,
                search
                    .anchor
                    .y
                    .min(ctx.content_rect().bottom() - SEARCH_HEIGHT - 60.0)
                    .max(ctx.content_rect().top() + 8.0),
            ))
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_width(320.0);
                    let edit = ui.add(
                        egui::TextEdit::singleline(&mut search.query)
                            .hint_text("Symbol: no, nc, coil, m3, K1 no …")
                            .desired_width(f32::INFINITY),
                    );
                    if search.focus {
                        edit.request_focus();
                        search.focus = false;
                    }
                    if edit.changed() {
                        search.selected = 0;
                    }
                    if search.query.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            for f in &favourites {
                                ui.weak(f);
                            }
                        });
                    }
                    ui.separator();
                    egui::ScrollArea::vertical()
                        .max_height(SEARCH_HEIGHT)
                        .min_scrolled_height(SEARCH_HEIGHT.min(hits.len() as f32 * 24.0))
                        .show(ui, |ui| {
                            for (i, hit) in hits.iter().enumerate() {
                                let text = match (&hit.parent, hit.hint.is_empty()) {
                                    (Some(p), _) => format!("{}  ·  of {p}", hit.name),
                                    (None, false) => format!("{}  ·  {}", hit.name, hit.hint),
                                    (None, true) => hit.name.clone(),
                                };
                                let r = ui.selectable_label(i == search.selected, text);
                                if i == search.selected && (up || down) {
                                    r.scroll_to_me(None);
                                }
                                if r.clicked() {
                                    pick = Some(hit.clone());
                                }
                            }
                        });
                    if hits.is_empty() {
                        ui.weak("No symbol matches");
                    }
                });
            });
        if let Some(hit) = pick {
            self.editor.begin_place(&hit.symbol, hit.parent.as_deref());
            close = true;
        }
        if close {
            self.insert = None;
        }
    }
}

/// A symbol name cut to a short favourite label.
pub(super) fn short(name: &str) -> String {
    let s: String = name.chars().take(18).collect();
    if s.len() < name.len() {
        format!("{s}…")
    } else {
        s
    }
}
