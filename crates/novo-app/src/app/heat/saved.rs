//! The summary of the last heat result, kept in the project file.
//!
//! The field of a result is large and tied to the solver's mesh, so it is not
//! saved: reopening a project shows what the result said (the verdict, each
//! device's temperature and margin, the hot spots) and a new Simulate brings
//! back the field and the 3D picture. A model estimate, like the result it
//! came from, and marked out of date when the cabinet changed since.

use eframe::egui;
use novo_core::{Device, DeviceId};
use novo_thermal::Status;
use serde::{Deserialize, Serialize};

use crate::app::heat::run::Solution;
use crate::app::heat::spots::Row;

/// Bumped when the saved shape changes; an unknown version is ignored.
const VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(in crate::app) struct SavedDevice {
    pub tag: String,
    pub surface_c: f64,
    pub loss_w: f64,
    pub margin_k: Option<f64>,
    pub margin_pessimistic_k: Option<f64>,
    /// `Status` as a word: over, marginal, ok, nolimit.
    pub status: String,
    pub air_limit: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(in crate::app) struct SavedHeat {
    version: u32,
    /// `heat_live::scenario_key` of the cabinet the result solved.
    pub scenario_key: u64,
    /// The level it ended on, as Coarse, Medium or Fine.
    pub level: String,
    pub converged: bool,
    pub ambient_c: f64,
    pub verdict: String,
    pub devices: Vec<SavedDevice>,
    pub hot_spots: Vec<String>,
    /// Made from the last frame of a heat-up (a 2D estimate over time), because
    /// the project has no solver run of this cabinet. Older files have none.
    #[serde(default)]
    pub heat_up: bool,
}

fn status_word(s: Status) -> &'static str {
    match s {
        Status::Over => "over",
        Status::Marginal => "marginal",
        Status::Ok => "ok",
        Status::NoLimit => "nolimit",
    }
}

fn status_of(word: &str) -> Status {
    match word {
        "over" => Status::Over,
        "marginal" => Status::Marginal,
        "ok" => Status::Ok,
        _ => Status::NoLimit,
    }
}

impl SavedHeat {
    /// The summary of a finished result; `None` when it has no devices to judge.
    pub(in crate::app) fn of(sol: &Solution, tag_of: &dyn Fn(u64) -> String) -> Option<SavedHeat> {
        let snap = &sol.snapshot;
        let verdict = crate::app::heat::verdict::verdict(snap, tag_of)?;
        let devices = crate::app::heat::spots::rows(snap, tag_of, usize::MAX)
            .into_iter()
            .map(|r| SavedDevice {
                tag: r.tag,
                surface_c: r.surface_c,
                loss_w: r.loss_w,
                margin_k: r.margin_k,
                margin_pessimistic_k: r.margin_pessimistic_k,
                status: status_word(r.status).to_owned(),
                air_limit: r.air_limit,
            })
            .collect();
        Some(SavedHeat {
            version: VERSION,
            scenario_key: sol.scenario_key,
            level: format!("{:?}", snap.progress.fidelity),
            converged: snap.progress.converged,
            ambient_c: sol.ambient,
            verdict: verdict.text(),
            devices,
            hot_spots: crate::app::heat::spots::air_pockets(snap),
            heat_up: sol.heat_up_frame,
        })
    }

    pub(in crate::app) fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    pub(in crate::app) fn from_json(json: &str) -> Option<SavedHeat> {
        let s: SavedHeat = serde_json::from_str(json).ok()?;
        (s.version == VERSION).then_some(s)
    }

    /// The device lines, worst first, in the words of the Hot spots list.
    pub(in crate::app) fn lines(&self) -> Vec<String> {
        self.devices
            .iter()
            .map(|d| {
                Row {
                    id: 0,
                    tag: d.tag.clone(),
                    surface_c: d.surface_c,
                    loss_w: d.loss_w,
                    status: status_of(&d.status),
                    margin_k: d.margin_k,
                    margin_pessimistic_k: d.margin_pessimistic_k,
                    air_limit: d.air_limit,
                }
                .text()
            })
            .collect()
    }
}

/// The saved summary in the Heat window, where a result would be. `stale` is
/// true when the cabinet is not the one the result was made for.
pub(in crate::app) fn show(ui: &mut egui::Ui, saved: &SavedHeat, stale: bool) {
    let pal = crate::theme::ui_palette();
    ui.label(
        egui::RichText::new(match (saved.heat_up, stale) {
            (true, true) => "Saved result · 2D heat-up estimate · out of date",
            (true, false) => "Saved result · 2D heat-up estimate",
            (false, true) => "Saved result · out of date",
            (false, false) => "Saved result",
        })
        .small()
        .strong()
        .color(pal.text_secondary),
    );
    ui.label(
        // Projects saved before "hottest so far" hold both verdicts in one line.
        egui::RichText::new(saved.verdict.replace(
            &format!("{}Fine. Hottest ", crate::app::heat::verdict::NOT_FINAL),
            &format!("{}hottest so far ", crate::app::heat::verdict::NOT_FINAL),
        ))
        .strong()
        .color(if stale {
            pal.text_secondary
        } else {
            pal.text_primary
        }),
    );
    ui.label(
        egui::RichText::new("Model estimate")
            .small()
            .color(pal.text_secondary),
    );
    for line in saved.lines() {
        ui.label(egui::RichText::new(line).small());
    }
    for spot in &saved.hot_spots {
        ui.label(egui::RichText::new(spot).small().color(pal.text_secondary));
    }
    crate::app::window_help::add(
        ui.ctx(),
        "The summary of the last run, kept with the project. The field and the 3D picture are not saved: Simulate again to see them. Model estimate, not a measurement.",
    );
}

impl crate::app::NovoApp {
    /// Keeps the summary of a finished result in the project file, once per
    /// result. A run still going, or a result of a machine copy, is not kept.
    pub(in crate::app) fn keep_heat_summary(&mut self) {
        let heat = &self.cabinet.heat;
        if heat.running() || heat.machine != 0 {
            return;
        }
        let Some(shown) = heat.solution() else {
            return;
        };
        // A heat-up frame is a 2D estimate over time. The project keeps the
        // solver run's summary; only when it has none of this cabinet is the
        // heat-up's last frame kept, labelled as such.
        let sol = if shown.heat_up_frame {
            let Some(last) = heat.time.frames.last().map(|f| f.solution.clone()) else {
                return;
            };
            let solver_kept = self
                .backend
                .heat_summary_json()
                .and_then(|j| SavedHeat::from_json(&j))
                .is_some_and(|k| !k.heat_up && k.scenario_key == last.scenario_key);
            if solver_kept {
                return;
            }
            last
        } else {
            shown
        };
        if sol.id == heat.saved_id {
            return;
        }
        let Some(doc) = self.backend.document() else {
            return;
        };
        let project = doc.project();
        // The short tag, as the live Heat view names devices ("T1", not "=A1+CAB1-T1").
        let tag_of = |id: u64| {
            project
                .get::<Device>(DeviceId::from(id))
                .map(|d| {
                    d.tag
                        .device_code()
                        .map_or_else(|| d.tag.to_string(), str::to_owned)
                })
                .unwrap_or_default()
        };
        // A finished result with nothing to judge replaces the old summary
        // with an empty one, so the project never reopens with a verdict that
        // belongs to an earlier run.
        let saved = SavedHeat::of(&sol, &tag_of);
        let kept = self
            .backend
            .set_heat_summary_json(&saved.as_ref().map(|s| s.to_json()).unwrap_or_default());
        if kept {
            self.cabinet.heat.saved_id = sol.id;
            if saved.is_none() {
                self.cabinet.heat.saved = None;
            }
        }
    }

    /// A project was opened: read what its file kept of the last heat result.
    pub(in crate::app) fn load_heat_summary(&mut self) {
        self.cabinet.heat.saved_id = 0;
        self.cabinet.heat.saved = self
            .backend
            .heat_summary_json()
            .and_then(|j| SavedHeat::from_json(&j));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use novo_layout::Rect;
    use novo_thermal::DeviceResult;

    use super::*;
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;

    fn device(id: u64, surface: f64, margin: f64, status: Status) -> DeviceResult {
        DeviceResult {
            id,
            footprint: Rect {
                x: 0.0,
                y: 0.0,
                w: 10.0,
                h: 10.0,
            },
            loss_w: 5.0,
            surface_c: surface,
            air_c: surface - 5.0,
            h_w_m2k: 8.0,
            plate_share: 0.2,
            surface_band_c: (surface, surface),
            air_band_c: (surface, surface),
            rated_max_ambient_c: Some(60.0),
            rated_max_surface_c: None,
            margin_k: Some(margin),
            margin_pessimistic_k: Some(margin),
            status,
        }
    }

    fn solution() -> Solution {
        let mut snap = crate::app::heat::three_d_tests::snapshot();
        snap.devices = vec![
            device(1, 52.0, 8.0, Status::Ok),
            device(2, 96.0, -3.0, Status::Over),
        ];
        Solution {
            snapshot: Arc::new(snap),
            id: 7,
            scenario_key: 99,
            layout_key: 0,
            ambient: 35.0,
            plate: [0.0, 0.0, 100.0, 80.0],
            messages: Vec::new(),
            enclosure: None,
            duct_loss_w: 0.0,
            wire_notes: Vec::new(),
            heat_up_frame: false,
        }
    }

    fn tag(id: u64) -> String {
        format!("-F{id}")
    }

    #[test]
    fn a_summary_round_trips_and_keeps_the_wording_of_the_list() {
        let saved = SavedHeat::of(&solution(), &tag).expect("devices to judge");
        assert_eq!(saved.scenario_key, 99);
        assert!(
            saved.verdict.starts_with("Too hot: -F2"),
            "{}",
            saved.verdict
        );
        let back = SavedHeat::from_json(&saved.to_json()).expect("reads back");
        assert_eq!(back, saved);
        let lines = back.lines();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains("3 K over its air limit"), "{}", lines[0]);
        assert!(lines[1].contains("8 K below its air limit"), "{}", lines[1]);
    }

    #[test]
    fn another_version_or_garbage_is_ignored() {
        assert!(SavedHeat::from_json("{}").is_none());
        assert!(SavedHeat::from_json("not json").is_none());
        let mut saved = SavedHeat::of(&solution(), &tag).unwrap();
        saved.version = 99;
        assert!(SavedHeat::from_json(&saved.to_json()).is_none());
    }

    #[test]
    fn the_summary_is_kept_with_the_project_and_back_after_reopening_it() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        d.app.cabinet.heat.solution = Some(Arc::new(solution()));
        d.app.keep_heat_summary();
        assert_eq!(d.app.cabinet.heat.saved_id, 7, "handed to the project file");
        let kept = d.app.backend.heat_summary_json().expect("kept");

        // Saved under a name and opened again: the field is gone, the summary is back.
        let path = dir.path().join("heat.kopercad");
        d.app.backend.save(&path).unwrap();
        // Another project in between: the file is no longer open.
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        assert!(d.app.cabinet.heat.saved.is_none(), "a new project has none");
        d.app.open_path(&path);
        d.frame();
        let heat = &d.app.cabinet.heat;
        assert!(heat.solution().is_none(), "the field is not saved");
        let saved = heat.saved.as_ref().expect("the summary came back");
        assert_eq!(saved.to_json(), kept);
        assert_eq!(saved.scenario_key, 99);
    }

    #[test]
    fn a_heat_up_frame_never_replaces_the_summary_of_the_solver_run() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        d.app.cabinet.heat.solution = Some(Arc::new(solution()));
        d.app.keep_heat_summary();
        let kept = d.app.backend.heat_summary_json().expect("kept");
        // The heat-up shows its last frame as the result, with another id and
        // another verdict (the 2D estimate runs hotter than the solver).
        let mut frame = solution();
        frame.id = 8;
        frame.heat_up_frame = true;
        let frame = Arc::new(frame);
        d.app.cabinet.heat.time.push(3600.0, 1.0, frame.clone());
        d.app.cabinet.heat.solution = Some(frame);
        d.app.keep_heat_summary();
        assert_eq!(
            d.app.backend.heat_summary_json().as_deref(),
            Some(kept.as_str()),
            "the solver run stays the saved result"
        );
        assert_eq!(d.app.cabinet.heat.saved_id, 7);
    }

    #[test]
    fn a_project_with_only_a_heat_up_keeps_its_last_frame_labelled_as_a_heat_up() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        // Two frames; the slider is on the first, the saved one is the last.
        let mut first = solution();
        first.id = 10;
        first.heat_up_frame = true;
        let mut last = solution();
        last.id = 11;
        last.heat_up_frame = true;
        let (first, last) = (Arc::new(first), Arc::new(last));
        d.app.cabinet.heat.time.push(60.0, 1.0, first.clone());
        d.app.cabinet.heat.time.push(3600.0, 1.0, last);
        d.app.cabinet.heat.solution = Some(first);
        d.app.keep_heat_summary();
        assert_eq!(d.app.cabinet.heat.saved_id, 11, "the last frame is kept");
        let kept = d
            .app
            .backend
            .heat_summary_json()
            .and_then(|j| SavedHeat::from_json(&j))
            .expect("kept");
        assert!(kept.heat_up, "labelled as a heat-up estimate");
        // A later solver run of the same cabinet replaces it.
        let mut run = solution();
        run.id = 12;
        d.app.cabinet.heat.solution = Some(Arc::new(run));
        d.app.keep_heat_summary();
        let kept = d
            .app
            .backend
            .heat_summary_json()
            .and_then(|j| SavedHeat::from_json(&j))
            .expect("kept");
        assert!(!kept.heat_up);
    }

    #[test]
    fn a_result_with_no_devices_clears_the_old_summary() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        d.app.cabinet.heat.solution = Some(Arc::new(solution()));
        d.app.keep_heat_summary();
        assert!(
            d.app
                .backend
                .heat_summary_json()
                .and_then(|j| SavedHeat::from_json(&j))
                .is_some()
        );

        let mut empty = solution();
        let mut snap = (*empty.snapshot).clone();
        snap.devices.clear();
        empty.snapshot = Arc::new(snap);
        empty.id = 8;
        d.app.cabinet.heat.solution = Some(Arc::new(empty));
        d.app.keep_heat_summary();
        assert_eq!(d.app.cabinet.heat.saved_id, 8);
        assert!(d.app.cabinet.heat.saved.is_none());
        let back = d.app.backend.heat_summary_json();
        assert!(
            back.and_then(|j| SavedHeat::from_json(&j)).is_none(),
            "the old verdict must not come back after reopening"
        );
    }
}
