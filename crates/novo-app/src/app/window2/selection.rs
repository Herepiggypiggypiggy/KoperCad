//! The current selection on screen, for the rule "a floating panel never covers
//! the selection". The canvas side publishes the rectangle each frame it knows
//! one; panels read it. Not published (or cleared) means there is nothing to
//! keep clear of.

use eframe::egui;

fn key() -> egui::Id {
    egui::Id::new("window2_selection_rect")
}

/// Publish the selection's rectangle in screen points.
pub(in crate::app) fn set(ctx: &egui::Context, rect: egui::Rect) {
    ctx.data_mut(|d| d.insert_temp(key(), Some(rect)));
}

/// Nothing is selected this frame.
pub(in crate::app) fn clear(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(key(), None::<egui::Rect>));
}

pub(in crate::app) fn get(ctx: &egui::Context) -> Option<egui::Rect> {
    ctx.data(|d| d.get_temp::<Option<egui::Rect>>(key()).flatten())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_get_clear() {
        let ctx = egui::Context::default();
        assert!(get(&ctx).is_none());
        let r = egui::Rect::from_min_size(egui::pos2(1.0, 2.0), egui::vec2(3.0, 4.0));
        set(&ctx, r);
        assert_eq!(get(&ctx), Some(r));
        clear(&ctx);
        assert!(get(&ctx).is_none());
    }
}
