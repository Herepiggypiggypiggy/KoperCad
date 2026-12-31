//! The preview pane: what a choice would give, before it is applied. A header with a
//! view switch, the picture (drawn by the caller) and the facts that change below it.
//! While a new picture is being made the old one stays, with a small spinner.

use std::collections::HashMap;
use std::hash::Hash;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use eframe::egui::{self, Painter, Rect, Sense, Vec2};
use novo_theme::widgets::segmented;
use novo_theme::{Palette, radius, space};

/// The width of the pane in a window `window` points wide, or `None` when it is too
/// narrow for one and the caller folds the pane into a button.
pub(in crate::app) fn pane_width(window: f32) -> Option<f32> {
    if window < 900.0 {
        None
    } else if window < 1600.0 {
        Some(320.0)
    } else {
        Some(420.0)
    }
}

/// Pictures made off the UI thread, one at a time per key and kept once made.
pub(in crate::app) struct Pictures<K, V> {
    done: HashMap<K, Arc<V>>,
    running: Option<(K, Receiver<V>)>,
    last: Option<Arc<V>>,
}

impl<K, V> Default for Pictures<K, V> {
    fn default() -> Self {
        Self {
            done: HashMap::new(),
            running: None,
            last: None,
        }
    }
}

impl<K: Clone + Eq + Hash, V: Send + 'static> Pictures<K, V> {
    /// The picture of `key` alone, or `None` while it is not made yet; starts making it.
    /// `build` runs on its own thread, one picture at a time. For cards.
    pub(in crate::app) fn of(
        &mut self,
        ctx: &egui::Context,
        key: &K,
        build: impl FnOnce() -> V + Send + 'static,
    ) -> Option<Arc<V>> {
        self.collect();
        if let Some(v) = self.done.get(key) {
            return Some(v.clone());
        }
        if self.running.is_none() {
            let (send, receive) = channel();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                // The window may be gone by the time the picture is ready.
                let _ = send.send(build());
                ctx.request_repaint();
            });
            self.running = Some((key.clone(), receive));
        }
        None
    }

    /// The picture of `key`, or the one the pane showed last while it is being made,
    /// and whether work is going on. For the preview pane.
    pub(in crate::app) fn get(
        &mut self,
        ctx: &egui::Context,
        key: &K,
        build: impl FnOnce() -> V + Send + 'static,
    ) -> (Option<Arc<V>>, bool) {
        match self.of(ctx, key, build) {
            Some(v) => {
                self.last = Some(v.clone());
                (Some(v), false)
            }
            None => (self.last.clone(), true),
        }
    }

    fn collect(&mut self) {
        let Some((key, receive)) = &self.running else {
            return;
        };
        match receive.try_recv() {
            Ok(v) => {
                let key = key.clone();
                self.done.insert(key, Arc::new(v));
                self.running = None;
            }
            Err(TryRecvError::Disconnected) => self.running = None,
            Err(TryRecvError::Empty) => {}
        }
    }
}

/// The pane's header, facts and busy state; [`Pane::show`] draws it.
pub(in crate::app) struct Pane<'a> {
    pub title: &'a str,
    /// Names of the views ("Plan", "3D", "Document"); one name draws no switch.
    pub views: &'a [&'a str],
    pub view: &'a mut usize,
    pub busy: bool,
    /// Label and value pairs under the picture.
    pub facts: &'a [(String, String)],
}

impl Pane<'_> {
    /// Draws the pane in the available width. `picture` paints the view; `below` adds
    /// whatever follows the facts (a "Use this" button, say).
    pub(in crate::app) fn show(
        self,
        ui: &mut egui::Ui,
        picture: impl FnOnce(&Painter, Rect),
        below: impl FnOnce(&mut egui::Ui),
    ) {
        let p = Palette::of(ui);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(self.title).strong());
            if self.busy {
                ui.spinner();
            }
        });
        if self.views.len() > 1 {
            segmented(ui, self.view, self.views);
        }
        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, width * 0.7), Sense::hover());
        ui.painter()
            .rect_filled(rect, egui::CornerRadius::same(radius::SURFACE), p.sunken);
        picture(&ui.painter_at(rect.shrink(space::M)), rect.shrink(space::M));
        egui::Grid::new("preview_facts")
            .num_columns(2)
            .show(ui, |ui| {
                for (label, value) in self.facts {
                    ui.colored_label(p.text_secondary, label);
                    ui.label(value);
                    ui.end_row();
                }
            });
        ui.add_space(space::M);
        below(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pane_is_wider_on_a_wide_window_and_folds_on_a_narrow_one() {
        assert_eq!(pane_width(800.0), None);
        assert_eq!(pane_width(1366.0), Some(320.0));
        assert_eq!(pane_width(1920.0), Some(420.0));
    }

    #[test]
    fn a_picture_is_made_once_and_the_old_one_stays_while_the_next_is_made() {
        let ctx = egui::Context::default();
        let mut pictures: Pictures<u8, u8> = Pictures::default();
        let wait = |pictures: &mut Pictures<u8, u8>, key: u8| loop {
            let (v, busy) = pictures.get(&ctx, &key, move || key * 10);
            if !busy {
                break v.map(|v| *v);
            }
            std::thread::yield_now();
        };
        assert_eq!(wait(&mut pictures, 1), Some(10));
        let (old, busy) = pictures.get(&ctx, &2, || 20);
        assert_eq!((old.map(|v| *v), busy), (Some(10), true));
        assert_eq!(wait(&mut pictures, 2), Some(20));
        assert_eq!(wait(&mut pictures, 1), Some(10));
    }
}
