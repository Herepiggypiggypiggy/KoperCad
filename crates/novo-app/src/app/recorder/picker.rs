//! A signal picker: a menu button that lists the recorder's rows.

use eframe::egui;
use novo_sim::recorder::SignalKey;
use novo_sim::timing::TimingDiagram;

/// The name of `key` among the rows, with its group, or `None` when the row
/// is filtered away.
pub(super) fn name_of(
    diagram: &TimingDiagram,
    keys: &[SignalKey],
    key: SignalKey,
) -> Option<String> {
    let i = keys.iter().position(|&k| k == key)?;
    let c = &diagram.channels[i];
    Some(format!("{} ({})", c.name, c.group))
}

/// A button showing the chosen signal (or `empty`) that opens the list.
pub(super) fn signal_picker(
    ui: &mut egui::Ui,
    id: &str,
    empty: &str,
    chosen: &mut Option<SignalKey>,
    diagram: &TimingDiagram,
    keys: &[SignalKey],
) {
    let title = chosen
        .and_then(|k| name_of(diagram, keys, k))
        .unwrap_or_else(|| empty.to_owned());
    ui.menu_button(title, |ui| {
        egui::ScrollArea::vertical()
            .id_salt(id)
            .max_height(200.0)
            .show(ui, |ui| {
                for &key in keys {
                    if let Some(name) = name_of(diagram, keys, key)
                        && ui.selectable_label(*chosen == Some(key), name).clicked()
                    {
                        *chosen = Some(key);
                        ui.close();
                    }
                }
            });
    });
}
