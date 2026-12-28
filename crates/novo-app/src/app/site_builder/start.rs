//! The Start step: the gallery of presets. Each card and the preview pane show the
//! plan the preset makes, drawn from the preset itself.

use eframe::egui::{self, Painter, Pos2, Rect, Stroke, Vec2};
use novo_site::model::{Rect as Mm, Site};
use novo_theme::kit::{self, PresetCard};
use novo_theme::{Palette, space};

use super::logic::Entry;
use super::{Acts, SiteBuilder, example, template};
use crate::app::suite::{Pane, Pictures, pane_width};

/// What a card starts the site with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Preset {
    Empty,
    Template(usize),
    Warehouse,
    PumpingLine,
    WaterBottling,
}

impl Preset {
    fn all() -> Vec<Preset> {
        let mut all = vec![
            Preset::Warehouse,
            Preset::PumpingLine,
            Preset::WaterBottling,
        ];
        all.extend((0..template::TEMPLATES.len()).map(Preset::Template));
        all.push(Preset::Empty);
        all
    }

    fn title(self) -> &'static str {
        match self {
            Preset::Empty => "Empty site",
            Preset::Template(i) => template::TEMPLATES[i].name,
            Preset::Warehouse => "Warehouse and crane",
            Preset::PumpingLine => "Pumping and filling line",
            Preset::WaterBottling => "Water treatment and bottling",
        }
    }

    fn purpose(self) -> &'static str {
        match self {
            Preset::Empty => "Draw the rooms and machines yourself.",
            Preset::Template(i) if template::TEMPLATES[i].machines.is_empty() => {
                "Rooms only, ready for machines."
            }
            Preset::Template(_) => "Rooms and stand-in machines, linked.",
            Preset::Warehouse => "Board, PLC and a crane bay.",
            Preset::PumpingLine => "Tanks, pumps and packaging.",
            Preset::WaterBottling => "Treat, fill and pack water.",
        }
    }

    /// Puts the preset into an empty site.
    fn apply(self, site: &mut Site, palette: &[Entry]) -> Result<(), String> {
        match self {
            Preset::Empty => Ok(()),
            Preset::Template(i) => template::apply(site, &template::TEMPLATES[i], palette),
            Preset::Warehouse => example::warehouse(site, palette),
            Preset::PumpingLine => example::pumping_line(site, palette),
            Preset::WaterBottling => example::water_bottling(site, palette),
        }
    }

    /// Asks the window to start with this preset.
    fn request(self, acts: &mut Acts) {
        match self {
            Preset::Empty => {}
            Preset::Template(i) => acts.load_template = Some(i),
            Preset::Warehouse => acts.load_example = true,
            Preset::PumpingLine => acts.load_line = true,
            Preset::WaterBottling => acts.load_water = true,
        }
    }
}

/// The plan of one preset in millimetres, and its facts.
struct Sketch {
    rooms: Vec<Mm>,
    machines: Vec<Mm>,
    links: Vec<((f64, f64), (f64, f64))>,
    facts: [usize; 3],
    /// Why the preset cannot be used here (a kit that is not installed).
    why: Option<String>,
}

impl Sketch {
    fn of(preset: Preset, mut site: Site, palette: &[Entry]) -> Self {
        // A preset that cannot load here draws what it got and says why.
        let why = preset.apply(&mut site, palette).err();
        let centre = |r: Mm| (r.x + r.w / 2.0, r.y + r.h / 2.0);
        let at = |id| site.instances.get(&id).map(|i| centre(i.footprint()));
        Sketch {
            rooms: site.areas.values().filter_map(|a| a.outline).collect(),
            machines: site.instances.values().map(|i| i.footprint()).collect(),
            links: site
                .links
                .values()
                .filter_map(|l| Some((at(l.from.instance)?, at(l.to.instance)?)))
                .collect(),
            facts: [site.instances.len(), site.areas.len(), site.links.len()],
            why,
        }
    }

    fn lines(&self) -> Vec<String> {
        if self.why.is_some() {
            return vec!["Needs a kit: see Add-ons".to_owned()];
        }
        ["machine", "room", "link"]
            .iter()
            .zip(self.facts)
            .map(|(word, n)| format!("{n} {word}{}", if n == 1 { "" } else { "s" }))
            .collect()
    }

    fn paint(&self, painter: &Painter, into: Rect, p: &Palette) {
        let all = self.rooms.iter().chain(&self.machines);
        let Some(bounds) = all.copied().reduce(|a, b| {
            let (x, y) = (a.x.min(b.x), a.y.min(b.y));
            Mm::new(
                x,
                y,
                (a.x + a.w).max(b.x + b.w) - x,
                (a.y + a.h).max(b.y + b.h) - y,
            )
        }) else {
            painter.text(
                into.center(),
                egui::Align2::CENTER_CENTER,
                if self.why.is_some() {
                    "Install its kit to see it"
                } else {
                    "Nothing drawn yet"
                },
                egui::FontId::proportional(12.0),
                p.text_tertiary,
            );
            return;
        };
        let zoom = (f64::from(into.width()) / bounds.w.max(1.0))
            .min(f64::from(into.height()) / bounds.h.max(1.0));
        let pad = Vec2::new(
            into.width() - (bounds.w * zoom) as f32,
            into.height() - (bounds.h * zoom) as f32,
        ) / 2.0;
        let pos = |x: f64, y: f64| -> Pos2 {
            into.min
                + pad
                + Vec2::new(
                    ((x - bounds.x) * zoom) as f32,
                    ((y - bounds.y) * zoom) as f32,
                )
        };
        let rect = |r: &Mm| Rect::from_min_max(pos(r.x, r.y), pos(r.x + r.w, r.y + r.h));
        for r in &self.rooms {
            painter.rect(
                rect(r),
                2.0,
                p.panel,
                Stroke::new(1.0, p.border_strong),
                egui::StrokeKind::Inside,
            );
        }
        for &(a, b) in &self.links {
            painter.line_segment([pos(a.0, a.1), pos(b.0, b.1)], Stroke::new(1.0, p.info));
        }
        for m in &self.machines {
            painter.rect(
                rect(m),
                1.0,
                p.accent_wash,
                Stroke::new(1.0, p.accent),
                egui::StrokeKind::Inside,
            );
        }
    }
}

#[derive(Default)]
pub(in crate::app) struct StartStep {
    picked: usize,
    pictures: Pictures<usize, Sketch>,
}

pub(super) fn show(ui: &mut egui::Ui, win: &mut SiteBuilder, acts: &mut Acts) {
    let p = Palette::of(ui);
    let presets = Preset::all();
    let empty = win.site.instances.is_empty() && win.site.areas.is_empty();
    if !empty {
        ui.colored_label(
            p.text_secondary,
            "A preset starts an empty site. This one already has content; open Design to go on.",
        );
    }
    let StartStep { picked, pictures } = &mut win.start;
    *picked = (*picked).min(presets.len() - 1);
    let mut used = None;
    let height = ui.available_height().max(360.0);
    let pane = pane_width(ui.ctx().content_rect().width());
    ui.horizontal_top(|ui| {
        let side = pane.map_or(0.0, |w| w + space::L);
        let width = (ui.available_width() - side).max(kit::CARD_SIZE.x + space::L);
        ui.allocate_ui_with_layout(
            Vec2::new(width, height),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_max_width(width);
                egui::ScrollArea::vertical()
                    .id_salt("site_presets")
                    .show(ui, |ui| {
                        used = kit::card_grid(ui, presets.len(), picked, |ui, i, selected| {
                            let preset = presets[i];
                            let (site, palette) = (win.site.clone(), win.palette.clone());
                            let sketch = pictures
                                .of(ui.ctx(), &i, move || Sketch::of(preset, site, &palette));
                            let facts = sketch.as_ref().map(|s| s.lines()).unwrap_or_default();
                            PresetCard::new(preset.title(), preset.purpose())
                                .facts(&facts)
                                .selected(selected)
                                .show(ui, |painter, rect| {
                                    if let Some(s) = &sketch {
                                        s.paint(painter, rect, p);
                                    }
                                })
                        });
                    });
            },
        );
        if let Some(width) = pane {
            ui.allocate_ui_with_layout(
                Vec2::new(width, height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_max_width(width);
                    let preset = presets[*picked];
                    let (site, palette) = (win.site.clone(), win.palette.clone());
                    let (sketch, busy) =
                        pictures.get(ui.ctx(), picked, move || Sketch::of(preset, site, &palette));
                    let facts: Vec<(String, String)> = sketch
                        .as_ref()
                        .map(|s| {
                            ["Machines", "Rooms", "Links"]
                                .iter()
                                .zip(s.facts)
                                .map(|(l, n)| ((*l).to_owned(), n.to_string()))
                                .collect()
                        })
                        .unwrap_or_default();
                    let mut view = 0;
                    Pane {
                        title: preset.title(),
                        views: &["Plan"],
                        view: &mut view,
                        busy,
                        facts: &facts,
                    }
                    .show(
                        ui,
                        |painter, rect| {
                            if let Some(s) = &sketch {
                                s.paint(painter, rect, p);
                            }
                        },
                        |ui| {
                            let why = sketch.as_ref().and_then(|s| s.why.as_deref());
                            if let Some(why) = why {
                                ui.colored_label(p.warning, why);
                            }
                            if ui
                                .add_enabled(
                                    empty && !busy && why.is_none(),
                                    egui::Button::new("Use this"),
                                )
                                .clicked()
                            {
                                used = Some(*picked);
                            }
                        },
                    );
                },
            );
        }
    });
    // A card that needs a kit says so in the pane instead of opening half a site.
    if let Some(i) = used.filter(|_| empty) {
        let usable = win
            .start
            .pictures
            .of(ui.ctx(), &i, {
                let (preset, site, palette) = (presets[i], win.site.clone(), win.palette.clone());
                move || Sketch::of(preset, site, &palette)
            })
            .is_some_and(|s| s.why.is_none());
        if usable {
            presets[i].request(acts);
            win.step = 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_preset_draws_the_plan_it_would_make_or_says_why_not() {
        let (palette, _) = super::super::logic::palette(None);
        for preset in Preset::all() {
            let sketch = Sketch::of(preset, Site::new("t"), &palette);
            let empty = sketch.rooms.is_empty() && sketch.machines.is_empty();
            if sketch.why.is_none() {
                assert_eq!(empty, preset == Preset::Empty, "{}", preset.title());
            }
        }
        // Without any kit the rooms-only templates and the empty site still work.
        for i in 0..template::TEMPLATES.len() {
            let sketch = Sketch::of(Preset::Template(i), Site::new("t"), &palette);
            assert!(sketch.why.is_none() && !sketch.rooms.is_empty());
        }
    }
}
