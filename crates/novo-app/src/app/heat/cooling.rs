//! "Cooling selection" in the Heat panels: from the heat of the shown result,
//! a fan, filter fan or cooling unit that holds a target temperature inside.
//! The sizing itself is `novo_thermal::cooling` (a wall balance in the manner
//! of IEC 60890 plus typical derating); this file chooses the inputs from the
//! result and draws the answer. Products come from the parts of the project,
//! the person's own list (`cooling.csv` under `%APPDATA%`, never bundled from
//! makers) and, last, generic planning sizes that are labelled as such.

use std::path::{Path, PathBuf};

use eframe::egui;
use novo_thermal::cooling::{self, Basis, Product, Selection, Source};

use crate::app::heat::ESTIMATE_TAG;
use crate::app::heat::run::Solution;

/// File name inside the KoperCAD folder under `%APPDATA%`.
pub const LIST_FILE: &str = "cooling.csv";

/// Target used when no device states a limit, and the most the automatic
/// target starts at, degrees C: a margin under what the devices allow.
pub const DEFAULT_TARGET_C: f64 = 40.0;

pub fn list_path() -> Option<PathBuf> {
    Some(
        novo_storage::profile::data_dir()?
            .join(crate::DATA_DIR_NAME)
            .join(LIST_FILE),
    )
}

/// What the person chooses about the selection, and the product lists.
#[derive(Debug, Clone, Default)]
pub(in crate::app) struct CoolingSettings {
    /// `None` follows the lowest ambient limit among the devices.
    pub target_c: Option<f64>,
    /// The enclosure has to stay closed: no fans.
    pub closed: bool,
    /// Fans and units among the parts of the project, refreshed with it.
    pub parts: Vec<Product>,
    mine: Option<Vec<Product>>,
    /// What the last import or load said.
    pub notice: Option<String>,
    /// The option choice leaves devices out of the cabinet: the result says
    /// so (set by the Cabinet and the 3D view each frame).
    pub left_out: bool,
    /// The chosen enclosure of the cabinet, when it has one: its outside
    /// size sets the cooling surface (set by the Cabinet each frame).
    pub spec: Option<novo_layout::spec::EnclosureSpec>,
}

/// The line under a heat result when the option choice leaves devices out.
pub(in crate::app) fn left_out_line(ui: &mut egui::Ui, left_out: bool) {
    if left_out {
        crate::app::window_help::add(
            ui.ctx(),
            "Counts only what the option choice includes; the veiled spots are kept free but not checked.",
        );
        ui.label(
            egui::RichText::new("Partial count")
                .small()
                .color(crate::theme::ui_palette().text_secondary),
        );
    }
}

impl CoolingSettings {
    /// The person's own list, read once.
    fn mine(&mut self) -> &[Product] {
        if self.mine.is_none() {
            let (list, errors) = list_path()
                .map(|p| load_list(&p))
                .unwrap_or((Vec::new(), Vec::new()));
            if let Some(first) = errors.first() {
                self.notice = Some(format!("{LIST_FILE}: {first}"));
            }
            self.mine = Some(list);
        }
        self.mine.as_deref().unwrap_or(&[])
    }

    /// Imports `text` as the list and keeps it for the next session.
    pub(in crate::app) fn import(&mut self, text: &str) -> String {
        self.import_to(text, list_path())
    }

    fn import_to(&mut self, text: &str, path: Option<PathBuf>) -> String {
        let (list, errors) = cooling::products_from_csv(text);
        let mut note = format!("Read {} product(s)", list.len());
        if let Some(first) = errors.first() {
            note.push_str(&format!(
                ", {} row(s) skipped (first: {first})",
                errors.len()
            ));
        }
        if !list.is_empty() {
            if let Some(path) = path {
                if let Some(dir) = path.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                if let Err(e) = std::fs::write(&path, cooling::products_to_csv(&list)) {
                    note.push_str(&format!("; could not save the list: {e}"));
                }
            }
            self.mine = Some(list);
        }
        note.push('.');
        note
    }

    /// Every product, real data first in the sense that `select` prefers it.
    pub(in crate::app) fn products(&mut self) -> Vec<Product> {
        let mut all = self.parts.clone();
        all.extend(self.mine().iter().cloned());
        all.extend(cooling::planning_products());
        all
    }

    pub(in crate::app) fn real_counts(&mut self) -> (usize, usize) {
        let parts = self.parts.len();
        (parts, self.mine().len())
    }
}

fn load_list(path: &Path) -> (Vec<Product>, Vec<cooling::ListError>) {
    match std::fs::read_to_string(path) {
        Ok(text) => cooling::products_from_csv(&text),
        Err(_) => (Vec::new(), Vec::new()),
    }
}

impl CoolingSettings {
    /// Takes the chosen enclosure of the shown cabinet; a cabinet without
    /// one keeps the typed size.
    pub(in crate::app) fn set_spec(&mut self, spec: Option<novo_layout::spec::EnclosureSpec>) {
        self.spec = spec.filter(|s| !s.is_empty());
    }

    /// One line when the chosen enclosure lacks a number the cooling needs.
    pub(in crate::app) fn spec_problem(&self) -> Option<String> {
        let spec = self.spec.as_ref()?;
        novo_layout::spec_cooling::outside(spec)
            .err()
            .map(|m| m.to_string())
    }

    /// `Protection IP66` when the chosen enclosure states a code.
    pub(in crate::app) fn protection_line(&self) -> Option<String> {
        self.spec
            .as_ref()
            .and_then(novo_layout::spec_cooling::protection_line)
    }

    /// Where the size comes from and the estimate notice, when the size
    /// comes from the enclosure record.
    pub(in crate::app) fn size_lines(&self) -> Vec<String> {
        self.spec
            .as_ref()
            .map(novo_layout::spec_cooling::size_lines)
            .unwrap_or_default()
    }
}

/// Heat of the wires in the ducts of a scenario, W.
pub(in crate::app) fn duct_loss_w(s: &novo_thermal::Scenario) -> f64 {
    s.obstacles.iter().map(|o| o.loss_w).sum()
}

/// The lowest ambient limit among the devices of the result, if any states one.
pub(in crate::app) fn lowest_limit_c(sol: &Solution) -> Option<f64> {
    sol.snapshot
        .devices
        .iter()
        .filter_map(|d| d.rated_max_ambient_c)
        .filter(|v| v.is_finite())
        .reduce(f64::min)
}

/// The outside size of the chosen enclosure replaces the typed one.
fn apply_spec(
    e: &mut novo_thermal::Enclosure,
    spec: &novo_layout::spec::EnclosureSpec,
) -> Option<()> {
    let o = novo_layout::spec_cooling::outside(spec).ok()?;
    e.width_mm = o.width;
    e.height_mm = o.height;
    e.depth_mm = o.depth;
    Some(())
}

/// What the selection is made from; `None` for a result that did not come
/// with its enclosure (a stub) or that has no heat. The heat to carry is the
/// devices' loss plus the heat of the wires in the ducts.
pub(in crate::app) fn basis_for(sol: &Solution, settings: &CoolingSettings) -> Option<Basis> {
    let mut e = sol.enclosure.clone()?;
    if let Some(spec) = &settings.spec {
        // A chosen enclosure with a missing number gives no answer rather
        // than one for a typed size (the panel says what is missing).
        apply_spec(&mut e, spec)?;
    }
    let e = &e;
    let devices_w: f64 = sol.snapshot.devices.iter().map(|d| d.loss_w).sum();
    let target = settings
        .target_c
        .or_else(|| lowest_limit_c(sol).map(|l| l.min(DEFAULT_TARGET_C)))
        .unwrap_or(DEFAULT_TARGET_C);
    basis_of(
        e,
        devices_w,
        sol.duct_loss_w,
        sol.ambient,
        target,
        settings.closed,
    )
}

fn basis_of(
    e: &novo_thermal::Enclosure,
    devices_w: f64,
    wires_w: f64,
    ambient_c: f64,
    target_c: f64,
    closed: bool,
) -> Option<Basis> {
    let loss_w = devices_w + wires_w.max(0.0);
    if loss_w.is_nan() || loss_w <= 0.0 {
        return None;
    }
    Some(Basis {
        loss_w,
        ambient_c,
        target_c,
        width_mm: e.width_mm,
        height_mm: e.height_mm,
        depth_mm: e.depth_mm,
        material: e.material,
        installation: e.installation,
        closed_required: closed,
    })
}

/// Mean air temperature of the result, degrees C.
fn model_mean_air_c(sol: &Solution) -> Option<f64> {
    let s = &sol.snapshot;
    let (mut sum, mut n) = (0.0_f64, 0usize);
    for (t, m) in s.temperature_c.iter().zip(&s.material) {
        if *m == 0 && t.is_finite() {
            sum += f64::from(*t);
            n += 1;
        }
    }
    (n > 0).then_some(sum / n as f64)
}

/// The basis and selection of a result, for the panels and the reports.
pub(in crate::app) fn selection_for(
    sol: &Solution,
    settings: &mut CoolingSettings,
) -> Option<(Basis, Selection)> {
    let basis = basis_for(sol, settings)?;
    let products = settings.products();
    let selection = cooling::select(&basis, &products);
    Some((basis, selection))
}

/// The lines a report prints for the shown result.
pub(in crate::app) fn report_lines(sol: &Solution, settings: &mut CoolingSettings) -> Vec<String> {
    let Some((basis, selection)) = selection_for(sol, settings) else {
        return Vec::new();
    };
    let mut lines = selection.report_lines(&basis);
    lines.extend(settings.size_lines());
    lines.extend(settings.protection_line());
    if sol.duct_loss_w > 0.0 {
        lines.push(format!(
            "The heat includes {} W from wires in ducts (planning upper value).",
            watts(sol.duct_loss_w)
        ));
    }
    lines.push(
        "Sized for the closed enclosure: vents or fans the run had are not credited.".to_owned(),
    );
    lines
}

/// One short line for the closed fold: what the selection comes to.
fn fold_summary(sol: &Solution, settings: &mut CoolingSettings) -> Option<String> {
    let (_, selection) = selection_for(sol, settings)?;
    Some(summary_of(&selection))
}

fn summary_of(selection: &Selection) -> String {
    if selection.need.natural_ok() {
        "No cooling needed.".to_owned()
    } else if let Some(c) = selection.proposal() {
        let kind = selection
            .recommended
            .map_or("Cooling", |i| selection.options[i].kind.label());
        format!("{kind} proposed: {}.", c.product.name)
    } else {
        "Nothing listed is large enough: open for the options.".to_owned()
    }
}

/// The section, for the 3D Heat panel and the 2D legend. Returns nothing:
/// the settings are edited in place.
pub(in crate::app) fn show(
    ui: &mut egui::Ui,
    sol: &Solution,
    settings: &mut CoolingSettings,
    stale: bool,
    running: bool,
) {
    let pal = crate::theme::ui_palette();
    let small = |text: &str, colour: egui::Color32| egui::RichText::new(text).small().color(colour);
    left_out_line(ui, settings.left_out);
    let summary = fold_summary(sol, settings);
    let header = egui::CollapsingHeader::new("Cooling selection")
        .id_salt("heat_cooling")
        .default_open(false)
        .show(ui, |ui| {
            let auto_target = lowest_limit_c(sol);
            if let Some(problem) = settings.spec_problem() {
                ui.label(small(&problem, pal.error));
                return;
            }
            let Some((basis, selection)) = selection_for(sol, settings) else {
                ui.label(small("Needs a result with device losses", pal.text_secondary));
                crate::app::window_help::add(ui.ctx(), "Needs a result with device losses and the enclosure size.");
                return;
            };
            let n = &selection.need;
            let colour = if stale || running {
                pal.text_secondary
            } else if n.natural_ok() {
                pal.success
            } else if selection.proposal().is_some() {
                pal.text_primary
            } else {
                pal.error
            };
            // A proposed fan gets a small slow fan beside the sentence.
            let fan = !(running || stale || n.natural_ok())
                && selection
                    .proposal()
                    .is_some_and(|c| c.product.kind != novo_thermal::cooling::Kind::CoolingUnit);
            ui.horizontal_wrapped(|ui| {
                if fan {
                    crate::app::motion::fan_icon(ui, 16.0, pal.info)
                        .on_hover_text("Fan proposed. The turning is only a picture; its pace is not the flow.");
                }
                ui.label(egui::RichText::new(selection.sentence()).strong().color(colour));
            });
            // Devices can all be within their limits while a fan is still proposed: say what
            // it is for (walk PC2-06).
            if !n.natural_ok() && selection.proposal().is_some() {
                ui.label(small(
                    &format!(
                        "For holding the inside air at {:.0} °C (set below); the device verdict is judged separately.",
                        basis.target_c
                    ),
                    pal.text_secondary,
                ));
            }
            if running {
                ui.label(small("Preliminary", pal.warning));
                crate::app::window_help::add(ui.ctx(), "Preliminary: the run is still going, so this can change.");
            } else if stale {
                ui.label(small("Out of date", pal.warning));
                crate::app::window_help::add(ui.ctx(), "Out of date: the layout changed since this run.");
            }
            // The source line stays; the long estimate sentence sits behind the
            // "?" and a short tag says it is there.
            let size_lines = settings.size_lines();
            if let Some(first) = size_lines.first() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(small(first, pal.text_secondary));
                    if size_lines.len() > 1 {
                        ui.label(small(ESTIMATE_TAG, pal.warning));
                        crate::app::window_help::add(ui.ctx(), novo_layout::spec::ESTIMATE_NOTICE);
                    }
                });
            }
            if let Some(line) = settings.protection_line() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(small(&line, pal.text_secondary));
                    crate::app::window_help::add(ui.ctx(), novo_layout::spec_cooling::PROTECTION_RULE);
                });
            }
            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(small("Hold inside at", pal.text_secondary));
                let mut target = basis.target_c;
                if ui
                    .add(
                        novo_theme::kit::NumberField::new(&mut target).range(10.0..=80.0).step(0.5).unit("°C"),
                    )
                    .on_hover_text(match auto_target {
                        Some(t) => format!(
                            "Devices allow up to {t:.0} °C ambient at the lowest; the target starts at the lower of that and {DEFAULT_TARGET_C:.0} °C."
                        ),
                        None => format!(
                            "No device states an ambient limit, so it starts at {DEFAULT_TARGET_C:.0} °C."
                        ),
                    })
                    .changed()
                {
                    settings.target_c = Some(target);
                }
                if settings.target_c.is_some() && ui.small_button("Auto").clicked() {
                    settings.target_c = None;
                }
                ui.checkbox(&mut settings.closed, "Must stay closed (no fans)")
                    .on_hover_text(
                        "Dust, spray or the IP rating rule out an opening: only a cooling unit is proposed.",
                    );
            });
            ui.add_space(2.0);
            for (i, o) in selection.options.iter().enumerate() {
                let recommended = selection.recommended == Some(i);
                let text = match (&o.choice, &o.why_not) {
                    (Some(c), _) => format!(
                        "{}: {}{} ({}) → {:.0} °C inside",
                        o.kind.label(),
                        if c.count > 1 {
                            format!("{} × ", c.count)
                        } else {
                            String::new()
                        },
                        c.product.name,
                        source_word(&c.product.source),
                        c.inside_c
                    ),
                    (None, Some(why)) => format!("{}: {why}", o.kind.label()),
                    (None, None) => format!("{}: no listed product is large enough", o.kind.label()),
                };
                let c = if recommended { pal.text_primary } else { pal.text_secondary };
                let mut rt = egui::RichText::new(text).small().color(c);
                if recommended {
                    rt = rt.strong();
                }
                ui.label(rt);
            }
            ui.label(small(
                "Model estimate with planning values: the loss is the run's, the walls follow IEC 60890, \
                 filters take about a third of a fan's flow. The maker's selection tool decides.",
                pal.text_secondary,
            ));
            ui.add_space(2.0);
            egui::CollapsingHeader::new(egui::RichText::new("The balance").small())
                .id_salt("heat_cooling_balance")
                .show(ui, |ui| {
                    let row = |ui: &mut egui::Ui, text: String| {
                        ui.label(small(&text, pal.text_secondary));
                    };
                    let row_text = if sol.duct_loss_w > 0.0 {
                        format!(
                            "Loss to carry out: {} W (devices {} W + wires in ducts {} W)",
                            watts(n.loss_w),
                            watts(n.loss_w - sol.duct_loss_w),
                            watts(sol.duct_loss_w)
                        )
                    } else {
                        format!("Loss to carry out: {} W", watts(n.loss_w))
                    };
                    row(ui, row_text);
                    row(
                        ui,
                        format!(
                            "Walls carry {:.0} W at {:.0} °C inside, {:.0} °C outside (k {:.1}, {:.2} m²)",
                            n.wall_w, basis.target_c, basis.ambient_c, n.k, n.surface_m2
                        ),
                    );
                    row(ui, format!("Left for cooling: {:.0} W", n.cooling_w));
                    if let Some(f) = n.airflow_m3h {
                        row(ui, format!("Fan flow needed once installed: {f:.0} m³/h"));
                    }
                    row(
                        ui,
                        format!(
                            "Without cooling the wall balance gives {:.0} °C inside",
                            n.natural_inside_c
                        ),
                    );
                    if let Some(m) = model_mean_air_c(sol) {
                        row(
                            ui,
                            format!(
                                "This run's mean air: {m:.0} °C. The two differ because the run \
                                 solves the flow and the wall balance is the standard's estimate."
                            ),
                        );
                    }
                    row(
                        ui,
                        "Sized for the closed enclosure: vents or fans the run had are not credited."
                            .to_owned(),
                    );
                });
            let (parts, mine) = settings.real_counts();
            ui.label(small(
                &format!(
                    "Products: {parts} from parts, {mine} from your list, then generic planning sizes."
                ),
                pal.text_secondary,
            ));
            if ui
                .small_button("Import my list…")
                .on_hover_text(
                    "CSV with name;kind;airflow_m3h;cooling_w (kind: fan, filter fan, cooling unit). \
                     Kept for next time. Parts with airflow_m3h or cooling_capacity_w also count.",
                )
                .clicked()
                && let Some(path) = crate::dialogs::FileDialog::new()
                    .set_title("Import fans and cooling units")
                    .add_filter("CSV", &["csv", "txt"])
                    .pick_file()
            {
                settings.notice = Some(match std::fs::read_to_string(&path) {
                    Ok(text) => settings.import(&text),
                    Err(e) => format!("Could not read {}: {e}", path.display()),
                });
            }
            if let Some(notice) = &settings.notice {
                ui.label(small(notice, pal.text_secondary));
            }
        });
    // A closed fold says what is inside it, so a first-time user knows it
    // is worth opening.
    if header.fully_closed()
        && let Some(text) = summary
    {
        ui.label(small(&text, pal.text_secondary));
    }
}

fn source_word(source: &Source) -> &'static str {
    match source {
        Source::Part(_) => "part data",
        Source::Mine => "your list",
        Source::Planning => "planning size",
    }
}

/// Watts for a sentence: whole watts, but a small fraction is not rounded
/// away ("0.4 W" stays "0.4 W", not "0 W"; 14 W stays "14 W").
pub(in crate::app) fn watts(w: f64) -> String {
    if w.abs() < 10.0 && (w - w.round()).abs() >= 0.05 {
        format!("{w:.1}")
    } else {
        format!("{w:.0}")
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn small_wire_heat_keeps_its_fraction_in_the_balance() {
        assert_eq!(watts(0.4), "0.4");
        assert_eq!(watts(0.04), "0");
        assert_eq!(watts(14.0), "14");
        assert_eq!(watts(14.4), "14");
        assert_eq!(watts(2.5), "2.5");
        assert_eq!(watts(0.0), "0");
    }
    use super::*;

    #[test]
    fn the_heat_of_wires_in_ducts_adds_to_the_devices() {
        use novo_layout::sizing::{Installation, Material};
        let e = novo_thermal::Enclosure {
            width_mm: 800.0,
            height_mm: 1000.0,
            depth_mm: 300.0,
            wall_mm: 2.0,
            material: Material::Steel,
            installation: Installation::Wall,
            plate: novo_layout::Rect {
                x: 0.0,
                y: 0.0,
                w: 700.0,
                h: 900.0,
            },
        };
        let devices_only = basis_of(&e, 180.0, 0.0, 35.0, 40.0, false).unwrap();
        let with_wires = basis_of(&e, 180.0, 120.0, 35.0, 40.0, false).unwrap();
        assert_eq!(devices_only.loss_w, 180.0);
        assert_eq!(with_wires.loss_w, 300.0);
        // Wall carries 58.19 W at 5 K: 121.8 W to cool, 241.8 W with the wires.
        let a = cooling::need(&devices_only).cooling_w;
        let b = cooling::need(&with_wires).cooling_w;
        assert!((a - 121.81).abs() < 0.01 && (b - 241.81).abs() < 0.01);
        // Wires alone still make a cabinet with no device loss need a size.
        assert!(basis_of(&e, 0.0, 50.0, 35.0, 40.0, false).is_some());
        assert!(basis_of(&e, 0.0, 0.0, 35.0, 40.0, false).is_none());
    }

    #[test]
    fn the_chosen_enclosure_sets_the_cooling_surface() {
        use novo_layout::sizing::{Installation, Material};
        use novo_layout::spec::{EnclosureSpec, Field, Source as Src};
        let typed = novo_thermal::Enclosure {
            width_mm: 800.0,
            height_mm: 1000.0,
            depth_mm: 300.0,
            wall_mm: 2.0,
            material: Material::Steel,
            installation: Installation::Wall,
            plate: novo_layout::Rect {
                x: 0.0,
                y: 0.0,
                w: 700.0,
                h: 900.0,
            },
        };
        let mk = |w: f64, h: f64, d: f64| EnclosureSpec {
            article: "T".into(),
            width: Some(Field::new(w, Src::Catalogue)),
            height: Some(Field::new(h, Src::Catalogue)),
            depth: Some(Field::new(d, Src::Catalogue)),
            ..EnclosureSpec::default()
        };
        let surface = |spec: &EnclosureSpec| {
            let mut e = typed.clone();
            apply_spec(&mut e, spec).unwrap();
            cooling::need(&basis_of(&e, 200.0, 0.0, 35.0, 40.0, false).unwrap()).surface_m2
        };
        let a = surface(&mk(600.0, 1000.0, 300.0));
        let b = surface(&mk(800.0, 2000.0, 500.0));
        assert!(b > a);
        let mut settings = CoolingSettings::default();
        settings.set_spec(Some(EnclosureSpec {
            depth: None,
            ..mk(600.0, 1000.0, 300.0)
        }));
        assert_eq!(
            settings.spec_problem().as_deref(),
            Some("The enclosure has no outside depth.")
        );
        settings.set_spec(Some(mk(600.0, 1000.0, 300.0)));
        assert_eq!(
            settings.size_lines(),
            vec![
                "Enclosure size: catalogue.".to_owned(),
                novo_layout::spec::ESTIMATE_NOTICE.to_owned()
            ]
        );
        // No code, no protection line; a code adds the line but not a size line.
        assert_eq!(settings.protection_line(), None);
        let mut with_ip = mk(600.0, 1000.0, 300.0);
        with_ip.ip = "ip66".into();
        settings.set_spec(Some(with_ip));
        assert_eq!(
            settings.protection_line().as_deref(),
            Some("Protection IP66")
        );
        assert_eq!(settings.size_lines().len(), 2);
        settings.set_spec(None);
        assert!(settings.size_lines().is_empty() && settings.spec_problem().is_none());
        assert_eq!(settings.protection_line(), None);
    }

    #[test]
    fn the_closed_fold_says_what_the_selection_comes_to() {
        use novo_layout::sizing::{Installation, Material};
        let e = novo_thermal::Enclosure {
            width_mm: 800.0,
            height_mm: 1000.0,
            depth_mm: 300.0,
            wall_mm: 2.0,
            material: Material::Steel,
            installation: Installation::Wall,
            plate: novo_layout::Rect {
                x: 0.0,
                y: 0.0,
                w: 700.0,
                h: 900.0,
            },
        };
        let products = CoolingSettings::default().products();
        let cool = cooling::select(
            &basis_of(&e, 20.0, 0.0, 35.0, 40.0, false).unwrap(),
            &products,
        );
        assert_eq!(summary_of(&cool), "No cooling needed.");
        let hot = cooling::select(
            &basis_of(&e, 300.0, 0.0, 35.0, 40.0, false).unwrap(),
            &products,
        );
        let text = summary_of(&hot);
        assert!(
            text.contains("proposed") || text.starts_with("Nothing listed"),
            "{text}"
        );
    }

    #[test]
    fn importing_a_list_reads_good_rows_and_counts_the_bad() {
        let mut s = CoolingSettings::default();
        let note = s.import_to(
            "name;kind;airflow_m3h;cooling_w\nFF 300;filter fan;300;\nX;pump;1;\n",
            None,
        );
        assert!(note.starts_with("Read 1 product"), "{note}");
        assert!(note.contains("1 row(s) skipped"), "{note}");
        let all = s.products();
        assert!(
            all.iter()
                .any(|p| p.name == "FF 300" && p.source == Source::Mine)
        );
        // The generic sizes come last.
        assert_eq!(all.last().unwrap().source, Source::Planning);
        assert!(all.iter().any(|p| p.kind == cooling::Kind::CoolingUnit));
    }
}
