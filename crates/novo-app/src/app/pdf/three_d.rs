//! The 3D picture page of the PDF (File > Export print > Export PDF with
//! options... > "3D picture of the cabinet"): a render of the cabinet seen
//! the way the 3D workspace shows it, drawn offscreen at print size by the
//! 3D view's own renderer (novo-view3d `render::picture`) and set on a page
//! after the drawing by novo-pdf.
//!
//! The scene is the one the 3D workspace holds when it is current; before
//! the workspace has been opened (or when the project changed since) it is
//! built from the project, wires routed, without maker models. The camera is
//! the workspace's when it has been shown, else the isometric view, reframed
//! for the page. Selection, hover and editing marks are left out. A computer
//! without a graphics adapter exports the PDF without the page and says so.
//! The same picture is reused until the project or the camera changes, so
//! the print preview does not render it again for every rebuild.

use std::sync::Arc;

use novo_core::Project;
use novo_layout::model::load;
use novo_view3d::build::{DOOR_HINGE, Options, model};
use novo_view3d::camera::ViewPreset;
use novo_view3d::{Camera, Look, MeshLibrary, Scene};

use crate::app::heat::three_d::Place;
use crate::app::view3d::enclosure;
use crate::app::{Level, NovoApp};

/// Width of the rendered picture in pixels: about 230 dpi across the page.
const PICTURE_WIDTH_PX: u32 = 2400;

/// The flag a picture that could not be made raises (the export itself goes on).
pub(in crate::app) const JOB: &str = "export.pdf.picture";

/// The views a picture can be taken from: the key in the PDF choice and the
/// name in the dialog. `workspace` is the 3D workspace's own camera.
pub(crate) const VIEWS: [(&str, &str); 7] = [
    ("workspace", "As in 3D"),
    ("iso", "Isometric"),
    ("front", "Front"),
    ("back", "Back"),
    ("left", "Left"),
    ("right", "Right"),
    ("top", "Top"),
];

fn preset_of(view: &str) -> Option<ViewPreset> {
    Some(match view {
        "iso" => ViewPreset::Iso,
        "front" => ViewPreset::Front,
        "back" => ViewPreset::Back,
        "left" => ViewPreset::Left,
        "right" => ViewPreset::Right,
        "top" => ViewPreset::Top,
        _ => return None,
    })
}

impl NovoApp {
    /// The rendered pictures for the PDF: the cabinet from `view`, and with
    /// `door` the same view with the door open as far as it goes (when the
    /// cabinet has one). Empty (with a flag) when there is no cabinet to draw
    /// or no graphics adapter.
    pub(in crate::app) fn cabinet_pictures_for_pdf(
        &mut self,
        view: &str,
        door: bool,
        heat: bool,
    ) -> Vec<novo_pdf::CabinetPicture> {
        let Some((revision, tag, door_deg, fresh)) = self.picture_source() else {
            return Vec::new();
        };
        let mode = &self.view3d;
        let (scene, library): (Arc<Scene>, Arc<MeshLibrary>) = match (&fresh, &mode.built) {
            (Some(Some((scene, library))), _) => {
                (Arc::new(scene.clone()), Arc::new(library.clone()))
            }
            // Pulled apart is a way of looking: the pages show the cabinet put together.
            (None, Some((_, _, scene))) => (
                mode.home.clone().unwrap_or_else(|| scene.clone()),
                mode.library.clone(),
            ),
            _ => {
                self.job_fail(
                    JOB,
                    "3D picture left out",
                    Level::Warning,
                    "No 3D picture in the PDF: the cabinet could not be drawn",
                );
                return Vec::new();
            }
        };
        let preset = preset_of(view);
        // The workspace camera only when the workspace has been shown.
        let shown = preset.is_none() && mode.view.is_fitted();
        let camera: Camera = match preset {
            Some(p) => {
                let mut c = Camera::default();
                c.set_preset(p);
                c
            }
            None if shown => mode.view.camera,
            None => Camera::default(),
        };
        let door_deg = door_deg.filter(|_| door);
        // The heat page: the devices tinted by the result the 3D view holds.
        let solution = self.cabinet.heat.solution().filter(|_| heat);
        let scale = self.view3d.heat.scale;
        let heat_scene = solution.as_ref().map(|sol| {
            let place = Place {
                plate_x: sol.plate[0],
                plate_y: sol.plate[1],
                frame: scene.frame,
            };
            let tinted = crate::app::heat::three_d::tint_devices(
                &scene,
                &sol.snapshot,
                sol.ambient,
                place,
                scale,
                sol.id,
            );
            let r = crate::app::heat::three_d::range_for(&sol.snapshot, sol.ambient, scale);
            let key = novo_pdf::ColourKey {
                colours: (0..=16)
                    .map(|i| novo_theme::heat::ramp(i as f32 / 16.0))
                    .collect(),
                label: "Device colour: air temperature at the device (estimate)".to_owned(),
                low: format!("{:.0} \u{b0}C", r.lo),
                high: format!("{:.0} \u{b0}C", r.hi),
            };
            (Arc::new(tinted), key, sol.ambient)
        });
        let heat_id = solution.as_ref().map(|s| s.id);
        let key = format!(
            "{revision}|{tag}|{camera:?}|{shown}|{}|{door_deg:?}|{heat_id:?}|{scale:?}",
            scene.revision
        );
        if let Some((k, pictures)) = &self.view3d.pdf_picture
            && *k == key
        {
            let pictures = pictures.clone();
            if !pictures.is_empty() {
                self.job_ok(JOB);
            }
            return pictures;
        }
        let aspect = novo_pdf::picture_aspect();
        let size = (
            PICTURE_WIDTH_PX,
            (PICTURE_WIDTH_PX as f32 / aspect).round() as u32,
        );
        let view_name = match (preset, shown) {
            (Some(p), _) => format!("{p:?} view"),
            (None, true) => "Camera as in the 3D workspace, reframed for the page".to_owned(),
            (None, false) => "Isometric view".to_owned(),
        };
        let counts = format!(
            "{} device{}, {} wire{} drawn",
            count(&scene, novo_view3d::ItemKind::Device),
            if count(&scene, novo_view3d::ItemKind::Device) == 1 {
                ""
            } else {
                "s"
            },
            scene.wires.len(),
            if scene.wires.len() == 1 { "" } else { "s" },
        );
        let title = if tag.is_empty() {
            "3D view".to_owned()
        } else {
            format!("3D view {tag}")
        };
        // The closed cabinet always; the open door as a second page.
        let mut shots: Vec<(Option<f32>, bool, String, String)> =
            vec![(None, false, "3D".to_owned(), title.clone())];
        if let Some(deg) = door_deg {
            shots.push((
                Some(deg),
                false,
                "3D door open".to_owned(),
                format!("{title}, door open"),
            ));
        }
        if heat_scene.is_some() {
            shots.push((
                None,
                true,
                "3D heat".to_owned(),
                format!("{title}, heat (estimate)"),
            ));
        }
        let mut pictures = Vec::new();
        for (open, hot, name, heading) in shots {
            let shot_scene: &Scene = match (&heat_scene, hot) {
                (Some((s, _, _)), true) => s,
                _ => &scene,
            };
            let angle = open.and_then(|deg| {
                novo_view3d::door::open_angle(&scene, DOOR_HINGE, deg).map(|a| (DOOR_HINGE, a))
            });
            match novo_view3d::render::picture::render_with_door(
                shot_scene,
                &library,
                &camera,
                &Look::light(),
                size,
                angle,
            ) {
                Ok(p) => {
                    let mut caption = vec![view_name.clone(), counts.clone()];
                    if let Some(deg) = open {
                        caption.insert(1, format!("Door open {deg:.0} degrees"));
                    }
                    if let (true, Some((_, _, ambient))) = (hot, &heat_scene) {
                        caption.push(format!(
                            "Air temperature at each device from the heat simulation, \
                             outside air {ambient:.0} \u{b0}C"
                        ));
                    }
                    if let Ok(mut pic) = novo_pdf::CabinetPicture::from_rgba(
                        p.width, p.height, &p.rgba, heading, caption,
                    ) {
                        if let (true, Some((_, key, _))) = (hot, &heat_scene) {
                            pic = pic.with_key(key.clone());
                        }
                        pictures.push(pic.named(name));
                    }
                }
                Err(e) => {
                    self.job_fail(
                        JOB,
                        "3D picture left out",
                        Level::Warning,
                        format!("No 3D picture in the PDF: {e}"),
                    );
                    // Without an adapter nothing renders: stop at the first.
                    break;
                }
            }
        }
        if !pictures.is_empty() {
            self.job_ok(JOB);
        }
        self.view3d.pdf_picture = Some((key, pictures.clone()));
        pictures
    }

    /// What a picture is made from: the project revision, the enclosure's tag,
    /// how far its door opens (degrees), and a freshly built scene when the
    /// 3D workspace does not hold one for this revision. `None` (with a flag)
    /// when there is no cabinet.
    #[allow(clippy::type_complexity)]
    fn picture_source(
        &mut self,
    ) -> Option<(
        u64,
        String,
        Option<f32>,
        Option<Option<(Scene, MeshLibrary)>>,
    )> {
        let machine = self.machine()?;
        let project: &Project = &machine;
        let Some(id) = enclosure(project, self.cabinet.location.as_ref()) else {
            drop(machine);
            self.job_fail(
                JOB,
                "3D picture left out",
                Level::Warning,
                "No 3D picture in the PDF: the project has no cabinet with a plate",
            );
            return None;
        };
        let tag = project
            .structures()
            .find(|s| s.id == id)
            .map(|s| s.tag.to_string())
            .unwrap_or_default();
        let have = matches!(
            &self.view3d.built,
            Some((s, r, _)) if *s == id && *r == project.revision()
        );
        let door = model::door_limit_deg(project, id).map(|d| d as f32);
        let fresh = (!have).then(|| fresh_scene(project, id));
        Some((project.revision(), tag, door, fresh))
    }
}

fn count(scene: &Scene, kind: novo_view3d::ItemKind) -> usize {
    scene.items.iter().filter(|i| i.id.kind == kind).count()
}

/// The cabinet built from the project alone: shell, devices, rails, ducts,
/// devices on the other surfaces and the routed wires.
fn fresh_scene(project: &Project, id: novo_core::StructureId) -> Option<(Scene, MeshLibrary)> {
    let routed = novo_routing::model::route_project(project);
    let options = Options {
        shell: model::shell(project, id),
        wires: model::wires_with(project, id, &routed),
    };
    let mut scene = model::scene(project, id, &options)?;
    if let (Some(sum), Some(lay)) = (
        crate::app::cabinet::surfaces::summarize(project, id),
        load(project, id),
    ) {
        crate::app::view3d::surface_devices::push(
            &mut scene,
            &sum,
            &lay,
            &model::inputs(project, id),
        );
    }
    let mut library = MeshLibrary::new();
    novo_view3d::device_shape::ensure(&mut library, &scene);
    Some((scene, library))
}
