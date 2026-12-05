//! The one header component: icon, left-aligned title, `?` help, then window
//! actions. No egui collapse triangle and no centred title.

use eframe::egui;

/// Height of the header row.
pub(in crate::app) const HEIGHT: f32 = 28.0;

/// What the person did in the header this frame.
#[derive(Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct HeaderOut {
    pub close: bool,
    /// An action button was pressed: its index in the `actions` given.
    pub action: Option<usize>,
}

/// One action button in the header: a glyph and its tooltip.
#[derive(Clone, Copy, Debug)]
pub(in crate::app) struct Action {
    pub glyph: &'static str,
    pub tip: &'static str,
}

/// Draw the header at the top of `ui`. Actions sit at the right, after the `?`;
/// the close button (when `closable`) is last.
pub(in crate::app) fn show(
    ui: &mut egui::Ui,
    title: &str,
    icon: Option<&str>,
    help: &str,
    actions: &[Action],
    closable: bool,
) -> HeaderOut {
    let mut out = HeaderOut::default();
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), HEIGHT),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            if let Some(icon) = icon {
                ui.label(icon);
            }
            ui.label(egui::RichText::new(title).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if closable && ui.small_button("×").on_hover_text("Close").clicked() {
                    out.close = true;
                }
                for (i, a) in actions.iter().enumerate().rev() {
                    if ui.small_button(a.glyph).on_hover_text(a.tip).clicked() {
                        out.action = Some(i);
                    }
                }
                if !help.is_empty() {
                    ui.small_button("?").on_hover_text(help);
                }
            });
        },
    );
    ui.separator();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(f: impl FnMut(&mut egui::Ui)) {
        let ctx = egui::Context::default();
        let mut f = f;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            f(ui);
        });
        out.textures_delta.clear();
    }

    #[test]
    fn header_draws_without_input_and_reports_nothing() {
        let mut got = None;
        run(|ui| {
            got = Some(show(
                ui,
                "Inspector",
                Some("i"),
                "help",
                &[Action {
                    glyph: "a",
                    tip: "t",
                }],
                true,
            ));
        });
        assert_eq!(got.unwrap(), HeaderOut::default());
    }
}
