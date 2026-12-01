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
use novo_view3d::build::{Options, model};
use novo_view3d::{Camera, Look, MeshLibrary, Scene};

use super::view3d::enclosure;
use super::{Level, NovoApp};

/// Width of the rendered picture in pixels: about 230 dpi across the page.
const PICTURE_WIDTH_PX: u32 = 2400;

/// The flag a picture that could not be made raises (the export itself goes on).
pub(super) const JOB: &str = "export.pdf.picture";

impl NovoApp {
    /// The rendered picture for the PDF, or `None` (with a message) when
    /// there is no cabinet to draw or no graphics adapter.
    pub(super) fn cabinet_picture_for_pdf(&mut self) -> Option<novo_pdf::CabinetPicture> {
        let (revision, tag, fresh) = {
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
            let mode = &self.view3d;
            let have =
                matches!(&mode.built, Some((s, r, _)) if *s == id && *r == project.revision());
            let fresh = if have {
                None
            } else {
                Some(fresh_scene(project, id))
            };
            (project.revision(), tag, fresh)
        };
        let mode = &self.view3d;
        let (scene, library): (Arc<Scene>, Arc<MeshLibrary>) = match (&fresh, &mode.built) {
            (Some(Some((scene, library))), _) => {
                (Arc::new(scene.clone()), Arc::new(library.clone()))
            }
            (None, Some((_, _, scene))) => (scene.clone(), mode.library.clone()),
            _ => {
                self.job_fail(
                    JOB,
                    "3D picture left out",
                    Level::Warning,
                    "No 3D picture in the PDF: the cabinet could not be drawn",
                );
                return None;
            }
        };
        let shown = mode.view.is_fitted();
        let camera: Camera = if shown {
            mode.view.camera
        } else {
            Camera::default()
        };
        let key = format!("{revision}|{tag}|{camera:?}|{shown}|{}", scene.revision);
        if let Some((k, picture)) = &self.view3d.pdf_picture
            && *k == key
        {
            let picture = picture.clone();
            if picture.is_some() {
                self.job_ok(JOB);
            }
            return picture;
        }
        let aspect = novo_pdf::picture_aspect();
        let size = (
            PICTURE_WIDTH_PX,
            (PICTURE_WIDTH_PX as f32 / aspect).round() as u32,
        );
        let rendered =
            novo_view3d::render::picture::render(&scene, &library, &camera, &Look::light(), size);
        let picture = match rendered {
            Ok(p) => {
                let caption = vec![
                    if shown {
                        "Camera as in the 3D workspace, reframed for the page".to_owned()
                    } else {
                        "Isometric view".to_owned()
                    },
                    format!(
                        "{} device{}, {} wire{} drawn",
                        count(&scene, novo_view3d::ItemKind::Device),
                        if count(&scene, novo_view3d::ItemKind::Device) == 1 {
                            ""
                        } else {
                            "s"
                        },
                        scene.wires.len(),
                        if scene.wires.len() == 1 { "" } else { "s" },
                    ),
                ];
                novo_pdf::CabinetPicture::from_rgba(
                    p.width,
                    p.height,
                    &p.rgba,
                    if tag.is_empty() {
                        "3D view".to_owned()
                    } else {
                        format!("3D view {tag}")
                    },
                    caption,
                )
                .ok()
            }
            Err(e) => {
                self.job_fail(
                    JOB,
                    "3D picture left out",
                    Level::Warning,
                    format!("No 3D picture in the PDF: {e}"),
                );
                None
            }
        };
        if picture.is_some() {
            self.job_ok(JOB);
        }
        self.view3d.pdf_picture = Some((key, picture.clone()));
        picture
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
        super::cabinet_surfaces::summarize(project, id),
        load(project, id),
    ) {
        super::view3d_surface_devices::push(&mut scene, &sum, &lay, &model::inputs(project, id));
    }
    let mut library = MeshLibrary::new();
    novo_view3d::device_shape::ensure(&mut library, &scene);
    Some((scene, library))
}
