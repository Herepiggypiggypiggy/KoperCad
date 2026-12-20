//! The EMC view on the Cabinet's 2D mounting plate: the same picture as the
//! 3D view (`emc::view`), drawn flat over the plate. Wires in their class
//! colour, keep-clear bands, an exposure map, numbered hot spots.

use eframe::egui;
use novo_canvas::Viewport;
use novo_view3d::emc::{self, Class, EmcLayers, Picture, field};

use crate::app::emc::view::style;

/// Length of one dash of a bonding outline, screen points.
const DASH_PX: f32 = 9.0;

fn shield_word(end: emc::ShieldEnd) -> String {
    match end {
        emc::ShieldEnd::Full => "screen connected all round".to_owned(),
        emc::ShieldEnd::Pigtail(mm) => format!("screen on a pigtail of {mm:.0} mm"),
        emc::ShieldEnd::Open => "screen not connected".to_owned(),
    }
}

fn bond_word(q: emc::Quality) -> &'static str {
    match q {
        emc::Quality::Good => "bonded",
        emc::Quality::Weak => "weak bond: see the Plate bonding hot spot",
        emc::Quality::Bad => "no good bond",
    }
}

fn color(c: [u8; 3], a: u8) -> egui::Color32 {
    novo_theme::data::rgba([c[0], c[1], c[2]], a)
}

/// What the plate view draws.
pub(in crate::app) struct Shown<'a> {
    pub(in crate::app) pic: &'a Picture,
    /// The exposure map of `pic`.
    pub(in crate::app) field: Option<&'a emc::Field>,
    pub(in crate::app) layers: &'a EmcLayers,
    pub(in crate::app) selected: Option<u32>,
}

/// Paints the picture over the plate. `rect` is the canvas widget's screen
/// rectangle. Returns the hot spot whose badge was clicked.
pub(in crate::app) fn draw(
    ui: &egui::Ui,
    rect: egui::Rect,
    view: &Viewport,
    shown: &Shown,
    dark: bool,
) -> Option<u32> {
    let Shown {
        pic,
        field,
        layers,
        selected,
    } = *shown;
    let st = style(dark);
    let pal = crate::theme::ui_palette();
    let painter = ui.painter_at(rect);
    let to_screen = |x: f32, y: f32| {
        let s = view.world_to_screen(novo_canvas::vec2(x, y));
        egui::pos2(rect.min.x + s.x, rect.min.y + s.y)
    };
    let px_per_mm = (to_screen(1.0, 0.0).x - to_screen(0.0, 0.0).x).abs();
    // Maps, glows and bands end at the plate edge: they never run over the
    // tool column or the canvas around the plate.
    let plate_rect =
        egui::Rect::from_two_pos(to_screen(0.0, 0.0), to_screen(pic.plate[0], pic.plate[1]))
            .intersect(rect);
    let bands = ui.painter_at(plate_rect);

    if layers.risk
        && let Some(f) = field
    {
        for j in 0..f.ny {
            for i in 0..f.nx {
                let v = f.values[j * f.nx + i];
                let a = (((v - 0.04) / 0.5).clamp(0.0, 1.0) * 150.0).round() as u8;
                if a == 0 {
                    continue;
                }
                let (x, y) = (
                    f.origin[0] + i as f32 * f.cell,
                    f.origin[1] + j as f32 * f.cell,
                );
                let cell =
                    egui::Rect::from_two_pos(to_screen(x, y), to_screen(x + f.cell, y + f.cell));
                bands.rect_filled(cell, 0.0, color(st.risk(v), a));
            }
        }
    }
    if layers.sources {
        for n in pic.nodes.iter().filter(|n| n.role == emc::Role::Source) {
            let c = n.centre();
            let reach = field::reach_mm(n.level) * 1.6;
            let colour = st.colour(Class::Motor);
            for k in 1..=3u8 {
                let r = reach * f32::from(k) / 3.0 * px_per_mm;
                bands.circle_filled(to_screen(c[0], c[1]), r, color(colour, 5 + 4 * (4 - k)));
            }
        }
    }
    if layers.halos {
        for r in pic.runs.iter().filter(|r| r.halo_mm > 0.0) {
            let pts: Vec<egui::Pos2> = r.path.iter().map(|p| to_screen(p[0], p[1])).collect();
            let c = st.colour(r.class);
            for (k, a) in [(1.0, 9u8), (0.66, 13), (0.33, 18)] {
                bands.add(egui::Shape::line(
                    pts.clone(),
                    egui::Stroke::new(2.0 * r.halo_mm * k * px_per_mm, color(c, a)),
                ));
            }
        }
    }
    if layers.classes {
        for r in &pic.runs {
            let pts: Vec<egui::Pos2> = r.path.iter().map(|p| to_screen(p[0], p[1])).collect();
            let c = st.colour(r.class);
            painter.add(egui::Shape::line(
                pts.clone(),
                egui::Stroke::new(2.5, color(c, 255)),
            ));
            if r.shielded {
                painter.add(egui::Shape::line(pts, egui::Stroke::new(1.0, pal.panel)));
            }
        }
    }
    if layers.loops {
        for l in &pic.loops {
            let pts: Vec<egui::Pos2> = l.outline.iter().map(|p| to_screen(p[0], p[1])).collect();
            painter.add(egui::Shape::convex_polygon(
                pts,
                color(st.risk(l.risk), 50),
                egui::Stroke::new(1.0, color(st.risk(l.risk), 200)),
            ));
        }
    }
    if layers.bonding {
        for b in &pic.bonds {
            let pts: Vec<egui::Pos2> = b.path.iter().map(|p| to_screen(p[0], p[1])).collect();
            let mut k = 0usize;
            for seg in pts.windows(2) {
                let (a, z) = (seg[0], seg[1]);
                let len = a.distance(z);
                let mut at = 0.0;
                while at < len {
                    let end = (at + DASH_PX).min(len);
                    let colour = if k.is_multiple_of(2) {
                        st.earth.0
                    } else {
                        st.earth.1
                    };
                    painter.line_segment(
                        [a + (z - a) * (at / len), a + (z - a) * (end / len)],
                        egui::Stroke::new(3.0, color(colour, 255)),
                    );
                    at = end;
                    k += 1;
                }
            }
            if b.quality != emc::Quality::Good
                && let Some(mid) = pts.get(pts.len() / 2)
            {
                let risk = if b.quality == emc::Quality::Bad {
                    0.95
                } else {
                    0.7
                };
                painter.circle_filled(*mid, 9.0, color(st.risk(risk), 170));
                let spot = egui::Rect::from_center_size(*mid, egui::vec2(18.0, 18.0));
                ui.interact(
                    spot,
                    egui::Id::new(("emc_plate_bond", &b.label)),
                    egui::Sense::hover(),
                )
                .on_hover_text(format!("{}: {}", b.label, bond_word(b.quality)));
            }
        }
    }
    if layers.shields {
        for sh in &pic.shields {
            let at = to_screen(sh.at[0], sh.at[1]);
            let r = (12.0 * px_per_mm).clamp(5.0, 14.0);
            ui.interact(
                egui::Rect::from_center_size(at, egui::Vec2::splat(2.0 * r)),
                egui::Id::new(("emc_plate_shield", &sh.label)),
                egui::Sense::hover(),
            )
            .on_hover_text(format!("{}: {}", sh.label, shield_word(sh.end)));
            // A dark backing stroke keeps the pale end of the risk ramp readable on both looks.
            let halo = egui::Color32::from_black_alpha(170);
            let ring = |c: [u8; 3]| {
                painter.circle_stroke(at, r, egui::Stroke::new(4.5, halo));
                painter.circle_stroke(at, r, egui::Stroke::new(2.0, color(c, 255)));
            };
            match sh.end {
                emc::ShieldEnd::Full => ring(st.good),
                emc::ShieldEnd::Pigtail(mm) => {
                    let c = st.risk((0.55 + mm / 150.0).min(1.0));
                    ring(c);
                    let tail = [
                        at + egui::vec2(0.0, r),
                        at + egui::vec2(0.0, r + (mm * px_per_mm).clamp(4.0, 30.0)),
                    ];
                    painter.line_segment(tail, egui::Stroke::new(4.0, halo));
                    painter.line_segment(tail, egui::Stroke::new(1.5, color(c, 255)));
                }
                emc::ShieldEnd::Open => {
                    let c = st.risk(0.95);
                    ring(c);
                    let bar = [at - egui::vec2(r, r) * 0.7, at + egui::vec2(r, r) * 0.7];
                    painter.line_segment(bar, egui::Stroke::new(4.5, halo));
                    painter.line_segment(bar, egui::Stroke::new(2.0, color(c, 255)));
                }
            }
        }
    }
    let mut picked = None;
    if layers.spots {
        let font = egui::FontId::proportional(12.0);
        // Only what is on screen, and only the worst of it (see `MAX_BADGES`).
        let mut spots: Vec<_> = pic
            .hotspots
            .iter()
            .filter(|h| rect.contains(to_screen(h.at[0], h.at[1])))
            .collect();
        let total = crate::app::emc::view::worst_in_view(
            &mut spots,
            |h| h.risk,
            |h| selected == Some(h.id),
        );
        crate::app::emc::view::badge_note(ui, rect, spots.len(), total);
        spots.sort_by(|a, b| a.risk.total_cmp(&b.risk));
        let mut placed: Vec<egui::Rect> = Vec::new();
        // Where every marker points: a badge keeps off the other markers'
        // points as well as off their badges.
        let anchors: Vec<egui::Pos2> = spots.iter().map(|h| to_screen(h.at[0], h.at[1])).collect();
        for h in spots {
            let p = to_screen(h.at[0], h.at[1]);
            if !rect.contains(p) {
                continue;
            }
            let fill = st.risk(0.55 + 0.45 * h.risk);
            let on = selected == Some(h.id);
            let text = emc::label(h);
            let galley =
                painter.layout_no_wrap(text, font.clone(), crate::app::emc::view::text_on(fill));
            let size = galley.size() + egui::vec2(12.0, 6.0);
            // A badge that would sit on another one steps down, with a stalk
            // back to its point.
            let mut chip = egui::Rect::from_center_size(p, size);
            for _ in 0..12 {
                let on_badge = placed.iter().any(|o| o.expand(2.0).intersects(chip));
                let on_point = anchors
                    .iter()
                    .any(|a| *a != p && chip.expand(2.0).contains(*a));
                if !on_badge && !on_point {
                    break;
                }
                chip = chip.translate(egui::vec2(0.0, size.y + 3.0));
            }
            placed.push(chip);
            if chip.center() != p {
                painter.line_segment(
                    [p, chip.center_top()],
                    egui::Stroke::new(1.5, color(fill, 230)),
                );
            }
            painter.circle_stroke(
                p,
                // A ring marks the point; the badge carries the number. A
                // ring sized by risk would overlap its neighbours' rings.
                6.0 + 5.0 * h.risk,
                egui::Stroke::new(1.5, color(fill, 220)),
            );
            painter.rect(
                chip,
                size.y * 0.5,
                color(fill, 255),
                egui::Stroke::new(
                    if on { 2.5 } else { 1.5 },
                    if on { pal.accent } else { pal.panel },
                ),
                egui::StrokeKind::Outside,
            );
            painter.galley(
                chip.min + egui::vec2(6.0, 3.0),
                galley,
                crate::app::emc::view::text_on(fill),
            );
            let r = ui.interact(
                chip,
                egui::Id::new(("emc_plate_badge", h.id)),
                egui::Sense::click(),
            );
            if r.clicked() {
                picked = Some(h.id);
            }
            r.on_hover_text(format!("{}: {}", emc::label(h), h.title));
        }
    }
    picked
}

#[cfg(test)]
mod tests {
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;

    #[test]
    fn the_cabinet_shows_the_emc_picture_of_the_example() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::OpenEmcExample);
        d.frame();
        d.app
            .switch_workspace(crate::app::workspace::Workspace::Cabinet);
        d.frame();
        d.app.cabinet.emc.on = true;
        d.frame();
        d.frame();
        let pic = d.app.cabinet.emc.picture().expect("a picture of the plate");
        assert!(!pic.runs.is_empty(), "wires are classed");
        assert!(!pic.nodes.is_empty(), "devices have roles");
        assert_eq!(
            pic.provenance,
            novo_view3d::emc::Provenance::Engine,
            "the rule engine's classes, not the interim guesses"
        );
    }

    #[test]
    fn wires_with_no_duct_route_are_counted_and_not_drawn() {
        use crate::app::cabinet::routes::RouteLine;
        use crate::app::emc::view::EmcState;

        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        crate::app::route_all_tests::wired_cabinet(&mut d);
        let project = d.app.backend.document().unwrap().project();
        let id = project.structures().find(|s| s.enclosure).unwrap().id;
        let mut emc = EmcState::default();
        emc.sync_plate(project, id, || {
            vec![RouteLine {
                wire: 1,
                points: vec![(60.0, 60.0), (60.0, 250.0)],
                lane_points: vec![(60.0, 60.0), (60.0, 250.0)],
                free_air: true,
                length_mm: 190.0,
                conductor: novo_routing::look::Conductor::Signal,
                basis: novo_routing::look::Basis::None,
                width_mm: None,
                number: String::new(),
                section_mm2: None,
                section_estimated: false,
            }]
        });
        assert_eq!(emc.left_out, 1);
        let pic = emc.picture().expect("a picture of the plate");
        assert!(pic.runs.is_empty(), "no run is drawn for it");
    }

    /// The lesson on previewing a fix points at the window's first repair that
    /// the plate can draw, its card's "On the plate" button, and the banner.
    #[test]
    fn the_emc_check_window_and_the_banner_register_their_lesson_anchors() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let path = dir.path().join("shields.novo");
        std::fs::copy(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../qa/fixtures/emc-cabinet-shields.novo"),
            &path,
        )
        .unwrap();
        d.app.open_path_as(&path, false);
        d.frame();
        d.app.emc.open = true;
        // As a lesson step does: scroll the repair into view.
        d.app.emc.reveal = Some("emc.check.preview");
        d.frame();
        d.frame();
        d.frame();
        // The scroll to the repair takes a few frames.
        for _ in 0..40 {
            d.frame();
        }
        let rect = d
            .app
            .learn_drawn("emc.check.preview")
            .expect("a repair the plate can draw is offered");
        assert!(d.app.learn_drawn("emc.check.show_plate").is_none());
        d.pointer_click(rect.center(), false);
        d.frame();
        d.frame();
        assert!(
            d.app.emc.previewed().is_some(),
            "the click opened no preview"
        );
        for _ in 0..40 {
            d.frame();
        }
        for id in ["emc.check.apply", "emc.check.show_plate"] {
            assert!(d.app.learn_drawn(id).is_some(), "{id} is not drawn");
        }
        let rect = d.app.learn_drawn("emc.check.show_plate").unwrap();
        d.pointer_click(rect.center(), false);
        d.frame();
        d.frame();
        assert_eq!(d.app.workspace(), crate::app::workspace::Workspace::Cabinet);
        for id in ["emc.whatif.before", "emc.whatif.after", "emc.whatif.apply"] {
            assert!(d.app.learn_drawn(id).is_some(), "{id} is not drawn");
        }
    }

    #[test]
    fn the_plate_picture_of_a_painted_plate_has_a_bond_to_draw() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        // A copy: opening upgrades an old file in place, and the fixture stays as committed.
        let path = dir.path().join("bonding.novo");
        std::fs::copy(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../qa/fixtures/emc-cabinet-bonding.novo"),
            &path,
        )
        .unwrap();
        d.app.open_path_as(&path, false);
        d.frame();
        d.app
            .switch_workspace(crate::app::workspace::Workspace::Cabinet);
        d.frame();
        d.app.cabinet.emc.on = true;
        d.app.cabinet.emc.layers.bonding = true;
        d.frame();
        d.frame();
        let pic = d.app.cabinet.emc.picture().expect("a picture of the plate");
        assert!(!pic.bonds.is_empty(), "the fixture has a weak bond");
    }

    #[test]
    fn the_plate_picture_carries_all_three_shield_ends() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        // A copy: opening upgrades an old file in place, and the fixture stays as committed.
        let path = dir.path().join("shields.novo");
        std::fs::copy(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../qa/fixtures/emc-cabinet-shields.novo"),
            &path,
        )
        .unwrap();
        d.app.open_path_as(&path, false);
        d.frame();
        d.app
            .switch_workspace(crate::app::workspace::Workspace::Cabinet);
        d.frame();
        d.app.cabinet.emc.on = true;
        d.app.cabinet.emc.layers.shields = true;
        d.frame();
        d.frame();
        for id in ["emc.plate.bonding", "emc.plate.shields"] {
            assert!(d.app.learn_drawn(id).is_some(), "{id} is not drawn");
        }
        let pic = d.app.cabinet.emc.picture().expect("a picture of the plate");
        let ends: Vec<_> = pic.shields.iter().map(|s| s.end).collect();
        assert!(
            ends.contains(&novo_view3d::emc::ShieldEnd::Full),
            "{ends:?}"
        );
        assert!(
            ends.contains(&novo_view3d::emc::ShieldEnd::Pigtail(60.0)),
            "{ends:?}"
        );
        assert!(
            ends.contains(&novo_view3d::emc::ShieldEnd::Open),
            "{ends:?}"
        );
        d.app.cabinet.emc.layers.bonding = true;
        d.frame();
        let pic = d.app.cabinet.emc.picture().expect("a picture of the plate");
        assert!(
            pic.bonds
                .iter()
                .all(|b| b.quality == novo_view3d::emc::Quality::Good)
        );
        assert!(!pic.bonds.is_empty());
    }

    /// The rules the plate's picture holds a marker for, on a fixture.
    fn marked_rules(fixture: &str) -> Vec<String> {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        // Opened from a copy: the app saves generated pages into what it opens.
        let path = dir.path().join(fixture);
        std::fs::copy(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../qa/fixtures")
                .join(fixture),
            &path,
        )
        .unwrap();
        d.app.open_path_as(&path, false);
        d.frame();
        d.app
            .switch_workspace(crate::app::workspace::Workspace::Cabinet);
        d.frame();
        d.app.cabinet.emc.on = true;
        d.frame();
        d.frame();
        let pic = d.app.cabinet.emc.picture().expect("a picture of the plate");
        pic.hotspots.iter().map(|h| h.rule.clone()).collect()
    }

    #[test]
    fn the_motor_cable_and_pigtail_findings_have_a_marker_on_the_plate() {
        // The engine gives these two no place of its own: the view marks them
        // at the drive and at the pigtail end.
        let rules = marked_rules("emc-cabinet.novo");
        assert!(rules.iter().any(|r| r == "EMC-04"), "{rules:?}");
        let rules = marked_rules("emc-cabinet-shields.novo");
        assert!(rules.iter().any(|r| r == "EMC-05"), "{rules:?}");
        assert!(rules.iter().any(|r| r == "EMC-04"), "{rules:?}");
    }
}
