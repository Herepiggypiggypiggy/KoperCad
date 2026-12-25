//! Links clicked in the app. eframe is built without egui's `links` feature, so egui's own
//! "open this address" requests go nowhere (PW-C-026); they are taken from the frame's output
//! here and handed to the system's browser like the other links the app opens.

use eframe::egui;

/// Removes the link requests of this frame from egui's output and returns their addresses.
fn take_links(ctx: &egui::Context) -> Vec<String> {
    let mut urls = Vec::new();
    ctx.output_mut(|o| {
        o.commands.retain(|command| match command {
            egui::OutputCommand::OpenUrl(open) => {
                urls.push(open.url.clone());
                false
            }
            _ => true,
        });
    });
    urls
}

impl super::NovoApp {
    /// Opens every link clicked this frame; one that cannot be opened is reported with its
    /// address, so it can be copied by hand.
    pub(super) fn open_clicked_links(&mut self, ctx: &egui::Context) {
        for url in take_links(ctx) {
            if let Err(e) = super::system_open::open_url(&url) {
                self.message(
                    super::Level::Error,
                    format!("Could not open {url} in a browser: {e}"),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clicked_link_is_taken_from_the_frame_and_other_requests_stay() {
        let ctx = egui::Context::default();
        let mut left = Vec::new();
        let mut taken = Vec::new();
        let mut frame = ctx.run_ui(Default::default(), |ui| {
            ui.ctx().copy_text("kept".into());
            ui.ctx()
                .open_url(egui::OpenUrl::new_tab("https://kopercad.com"));
            taken = take_links(ui.ctx());
            left = ui.ctx().output(|o| o.commands.clone());
        });
        frame.textures_delta.clear();
        assert_eq!(taken, ["https://kopercad.com"]);
        assert_eq!(left, [egui::OutputCommand::CopyText("kept".into())]);
    }
}
