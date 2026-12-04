//! The held colour scale of the 3D Heat layer, kept in the project: a range the person typed or
//! held stays when the project is reopened, instead of falling back to Auto. It is stored on the
//! enclosure like the openings, the fans and the shell setup, so Undo takes it back too.

use eframe::egui;
use novo_core::{Project, StructureId, Value};

/// The structure property holding the range as `[from, to]` in °C; absent is Auto.
pub(super) const KEY: &str = "heat.scale";

/// The text the range is stored as; empty for Auto. A range that is not finite is not stored.
pub(super) fn text(scale: Option<(f64, f64)>) -> String {
    match scale {
        Some((lo, hi)) if lo.is_finite() && hi.is_finite() => {
            serde_json::to_string(&[lo, hi]).unwrap_or_default()
        }
        _ => String::new(),
    }
}

/// What the project holds for `id` as text; empty for Auto.
pub(super) fn stored_text(project: &Project, id: StructureId) -> String {
    super::heat_settings::stored_structure_text(project, id, KEY)
}

/// The range in `stored`, inside the allowed span; a damaged or empty text is Auto (the file
/// still opens).
pub(super) fn parse(stored: &str) -> Option<(f64, f64)> {
    let [lo, hi] = serde_json::from_str::<[f64; 2]>(stored).ok()?;
    (lo.is_finite() && hi.is_finite() && lo < hi).then(|| super::view3d::held_range(lo, hi))
}

fn is_damaged(stored: &str) -> bool {
    !stored.trim().is_empty() && parse(stored).is_none()
}

impl super::NovoApp {
    /// Keeps the Heat strip's held scale and the project's copy equal, once a frame before the 3D
    /// view reads either: a change made on the strip is written when the pointer is up (a drag
    /// is one step), and a project that changed under the strip (opened, undone, another
    /// cabinet) is read back.
    pub(super) fn sync_heat_scale(&mut self, ctx: &egui::Context) {
        let Some(document) = self.backend.document() else {
            return;
        };
        let Some(id) = super::view3d::enclosure(document.project(), self.cabinet.location.as_ref())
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
        // What the project's text reads as: a range outside the allowed span is clamped on read,
        // and that alone is no change worth an Undo step.
        let held_reads_as = text(parse(&held));
        let keep_damaged = now.is_empty() && is_damaged(&held);
        if now != held_reads_as && !keep_damaged && !ctx.input(|i| i.pointer.any_down()) {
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
    use super::{parse, text};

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
}
