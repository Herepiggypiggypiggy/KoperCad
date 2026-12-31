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

/// The address to hand to the system for a clicked link, or `None` if it is not a web or
/// mail address. Part data can carry any text, and on Windows the system opener would start a
/// program for a file path, so only these three kinds pass. The app's own files (the manual,
/// "show in folder") are opened through `system_open` directly, not through links.
fn web_address(url: &str) -> Option<&str> {
    let url = url.trim();
    let (scheme, rest) = url.split_once(':')?;
    let fits = match scheme.to_ascii_lowercase().as_str() {
        "http" | "https" => rest.starts_with("//") && rest.len() > 2,
        "mailto" => !rest.is_empty(),
        _ => false,
    };
    (fits && !url.chars().any(char::is_control)).then_some(url)
}

impl super::NovoApp {
    /// Opens every link clicked this frame; one that cannot be opened is reported with its
    /// address, so it can be copied by hand.
    pub(super) fn open_clicked_links(&mut self, ctx: &egui::Context) {
        for url in take_links(ctx) {
            let Some(address) = web_address(&url) else {
                self.message(
                    super::Level::Warning,
                    format!("Not opened: {url} is not a web or mail address"),
                );
                continue;
            };
            if let Err(e) = super::system_open::open_url(address) {
                self.message(
                    super::Level::Error,
                    format!("Could not open {address} in a browser: {e}"),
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

    #[test]
    fn only_web_and_mail_addresses_are_opened() {
        for url in [
            "https://kopercad.com",
            "http://example.com/a?b=1",
            "mailto:someone@example.com",
            "  HtTpS://Example.com/x  ",
        ] {
            assert_eq!(web_address(url), Some(url.trim()), "{url}");
        }
        for url in [
            r"C:\Windows\System32\calc.exe",
            "/usr/bin/sh",
            "file:///C:/Windows/System32/calc.exe",
            "FILE:data.bat",
            r"\\server\share\run.exe",
            "//server/share/run.exe",
            "javascript:alert(1)",
            "ms-settings:privacy",
            "www.example.com",
            "https:run.exe",
            "https://a.com\nfile:x",
            "",
        ] {
            assert_eq!(web_address(url), None, "{url}");
        }
    }
}
