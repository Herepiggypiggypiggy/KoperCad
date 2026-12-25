//! The "What if" page of the site report: pick a machine or a cable to fail and see what stops.

use eframe::egui;
use novo_site::model::LinkKind;
use novo_site::report::faults::{Fault, effect, ranking};

use super::SiteBuilder;

fn link_name(win: &SiteBuilder, link: novo_site::model::LinkId) -> Option<String> {
    let l = win.site.links.get(&link)?;
    let tag = |id| {
        win.site
            .instances
            .get(&id)
            .map_or("?", |i| i.tag_prefix.as_str())
    };
    let kind = match l.kind {
        LinkKind::Power => "power",
        LinkKind::Signal => "signal",
        LinkKind::Interlock => "interlock",
        LinkKind::Safety => "safety",
        LinkKind::Bus => "bus",
        LinkKind::Process => "process",
    };
    Some(format!(
        "{kind}: {} {} to {} {}",
        tag(l.from.instance),
        l.from.port,
        tag(l.to.instance),
        l.to.port
    ))
}

/// Draws the page.
pub(super) fn show(ui: &mut egui::Ui, win: &mut SiteBuilder) {
    let p = crate::theme::ui_palette();
    if win.site.instances.is_empty() {
        ui.label("Place machines first.");
        return;
    }
    ui.label(
        egui::RichText::new(
            "Follows the links of the site. It knows nothing about redundancy inside a machine or stored energy.",
        )
        .color(p.text_secondary),
    );
    let chosen = match win.fault {
        Some(Fault::Link(l)) => link_name(win, l),
        _ => None,
    };
    egui::ComboBox::from_id_salt("site_fault_link")
        .width(360.0)
        .selected_text(chosen.unwrap_or_else(|| "Break a cable or pipe…".into()))
        .show_ui(ui, |ui| {
            let ids: Vec<_> = win.site.links.keys().copied().collect();
            for id in ids {
                if let Some(name) = link_name(win, id) {
                    ui.selectable_value(&mut win.fault, Some(Fault::Link(id)), name);
                }
            }
        });
    if let Some(fault) = win.fault {
        let title = match fault {
            Fault::Machine(id) => win
                .site
                .instances
                .get(&id)
                .map(|i| format!("{} {} fails", i.tag_prefix, i.name)),
            Fault::Link(l) => link_name(win, l).map(|n| format!("Broken: {n}")),
        };
        if let Some(title) = title {
            ui.add_space(4.0);
            ui.label(egui::RichText::new(title).strong());
            let hits = effect(&win.site, fault);
            if hits.is_empty() {
                ui.label("Nothing else stops.");
            } else {
                ui.label(format!("{} other machines stop:", hits.len()));
                egui::Grid::new("site_fault_hits")
                    .striped(true)
                    .show(ui, |ui| {
                        for h in &hits {
                            ui.label(&h.tag);
                            ui.label(&h.name);
                            ui.label(&h.reason);
                            ui.end_row();
                        }
                    });
            }
        }
    }
    ui.add_space(8.0);
    ui.label(egui::RichText::new("Single points of failure, the worst first").strong());
    let list = ranking(&win.site);
    egui::Grid::new("site_fault_ranking")
        .striped(true)
        .show(ui, |ui| {
            for (id, tag, name, stops) in &list {
                if ui
                    .selectable_label(
                        win.fault == Some(Fault::Machine(*id)),
                        format!("Fail {tag}"),
                    )
                    .clicked()
                {
                    win.fault = Some(Fault::Machine(*id));
                }
                ui.label(name);
                ui.label(format!("stops {stops} more"));
                ui.end_row();
            }
        });
}
