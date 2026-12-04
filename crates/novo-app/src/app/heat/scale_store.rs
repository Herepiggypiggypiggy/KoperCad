//! The held colour scale of the 3D Heat layer, kept in the project: a range the person typed or
//! held stays when the project is reopened, instead of falling back to Auto. It is stored on the
//! enclosure like the openings, the fans and the shell setup, so Undo takes it back too.

use eframe::egui;
use novo_core::{Project, StructureId, Value};

/// The structure property holding the range as `[from, to]` in °C; absent is Auto.
pub(in crate::app) const KEY: &str = "heat.scale";

/// The text the range is stored as; empty for Auto. A range that is not finite is not stored.
pub(in crate::app) fn text(scale: Option<(f64, f64)>) -> String {
    match scale {
        Some((lo, hi)) if lo.is_finite() && hi.is_finite() => {
            serde_json::to_string(&[lo, hi]).unwrap_or_default()
        }
        _ => String::new(),
    }
}

/// What the project holds for `id` as text; empty for Auto.
pub(in crate::app) fn stored_text(project: &Project, id: StructureId) -> String {
    crate::app::heat::settings::stored_structure_text(project, id, KEY)
}

/// The range in `stored`, inside the allowed span; a damaged or empty text is Auto (the file
/// still opens).
pub(in crate::app) fn parse(stored: &str) -> Option<(f64, f64)> {
    let [lo, hi] = serde_json::from_str::<[f64; 2]>(stored).ok()?;
    (lo.is_finite() && hi.is_finite() && lo < hi).then(|| crate::app::view3d::held_range(lo, hi))
}

fn is_damaged(stored: &str) -> bool {
    !stored.trim().is_empty() && parse(stored).is_none()
}

/// Whether the strip's range `now` (as stored text) has to be written over what the project
/// holds. What the project's text reads as counts, not its spelling: a range outside the allowed
/// span is clamped on read, and that alone is no change worth an Undo step; Auto over a damaged
/// text keeps the text.
pub(in crate::app) fn needs_write(now: &str, held: &str) -> bool {
    let keep_damaged = now.is_empty() && is_damaged(held);
    now != text(parse(held)) && !keep_damaged
}

impl crate::app::NovoApp {
    /// Keeps the Heat strip's held scale and the project's copy equal, once a frame before the 3D
    /// view reads either: a change made on the strip is written when the pointer is up (a drag
    /// is one step), and a project that changed under the strip (opened, undone, another
    /// cabinet) is read back.
    pub(in crate::app) fn sync_heat_scale(&mut self, ctx: &egui::Context) {
        let Some(document) = self.backend.document() else {
            return;
        };
        let Some(id) =
            crate::app::view3d::enclosure(document.project(), self.cabinet.location.as_ref())
        else {
            return;
        };
        let held = stored_text(document.project(), id);
        let known = self
            .cabinet
            .heat
            .settings
            .scale_stored
            .as_ref()
            .filter(|(s, _)| *s == id)
            .map(|(_, t)| t.clone());
        let Some(known) = known else {
            self.view3d.heat.scale = parse(&held);
            self.cabinet.heat.settings.scale_stored = Some((id, held));
            return;
        };
        if known != held {
            self.view3d.heat.scale = parse(&held);
            self.cabinet.heat.settings.scale_stored = Some((id, held));
            return;
        }
        let now = text(self.view3d.heat.scale);
        if needs_write(&now, &held) && !ctx.input(|i| i.pointer.any_down()) {
            if let Some(doc) = self.backend.document_mut() {
                let value = (!now.is_empty()).then(|| Value::Text(now.clone()));
                let _ = doc.transact("Colour scale", |tx| tx.set_property(id, KEY, value));
            }
            self.cabinet.heat.settings.scale_stored = Some((id, now));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{needs_write, parse, text};

    #[test]
    fn auto_is_empty_and_a_range_round_trips() {
        assert_eq!(text(None), "");
        assert_eq!(parse(&text(Some((30.0, 90.5)))), Some((30.0, 90.5)));
    }

    #[test]
    fn a_damaged_or_odd_text_is_auto() {
        assert_eq!(parse(""), None);
        assert_eq!(parse("not json"), None);
        assert_eq!(parse("[90.0, 30.0]"), None);
        assert_eq!(parse("[1.0]"), None);
        assert_eq!(text(Some((f64::NAN, 50.0))), "");
    }

    #[test]
    fn a_stored_range_is_held_inside_the_allowed_span() {
        let (lo, hi) = parse("[9999.0, 99999.0]").expect("a range");
        assert!(lo < hi && hi <= 300.0);
    }

    #[test]
    fn opening_a_range_outside_the_span_is_no_change() {
        // Read clamps it; the strip then shows the clamped range, which is not a new edit.
        let held = "[9999.0, 99999.0]";
        let shown = text(parse(held));
        assert!(!shown.is_empty() && shown != held);
        assert!(!needs_write(&shown, held));
    }

    #[test]
    fn a_real_change_is_written_and_auto_over_a_damaged_text_is_not() {
        let held = text(Some((30.0, 90.0)));
        assert!(!needs_write(&held, &held));
        assert!(needs_write(&text(Some((40.0, 90.0))), &held), "a new range");
        assert!(needs_write("", &held), "Auto after a held range");
        assert!(!needs_write("", ""), "Auto stays Auto");
        assert!(needs_write(&held, ""), "a range over Auto");
        assert!(
            !needs_write("", "not json"),
            "a damaged text is not overwritten by Auto"
        );
    }
}
