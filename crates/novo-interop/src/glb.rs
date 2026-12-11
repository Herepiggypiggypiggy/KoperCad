//! The cabinet as a binary glTF (`.glb`) for web viewers and other 3D tools:
//! the same scene the 3D view shows (shell, plate, rails, ducts, devices,
//! door and the routed wires), in metres.

use novo_core::{Project, StructureId};
use novo_view3d::build::{Options, model};
use novo_view3d::gltf::{GlbOptions, to_glb};
use novo_view3d::mesh::MeshLibrary;

/// One enclosure's file.
#[derive(Debug, Clone, PartialEq)]
pub struct EnclosureGlb {
    pub structure: StructureId,
    /// The enclosure's tag, for example `+CAB1`.
    pub tag: String,
    pub bytes: Vec<u8>,
}

/// The file of one enclosure; `None` while it has no mounting plate.
pub fn export_enclosure(project: &Project, id: StructureId, name: &str) -> Option<Vec<u8>> {
    let routed = novo_routing::model::route_project(project);
    let options = Options {
        shell: model::shell(project, id),
        wires: model::wires_with(project, id, &routed),
    };
    let scene = model::scene(project, id, &options)?;
    let mut library = MeshLibrary::new();
    novo_view3d::device_shape::ensure(&mut library, &scene);
    Some(to_glb(
        &scene,
        &library,
        &GlbOptions {
            name: name.to_owned(),
            ..GlbOptions::default()
        },
    ))
}

/// A file for every enclosure that has a mounting plate, in tag order.
pub fn export_all(project: &Project) -> Vec<EnclosureGlb> {
    let mut out: Vec<EnclosureGlb> = project
        .structures()
        .filter(|s| s.enclosure && s.plate.is_some())
        .filter_map(|s| {
            let tag = s.tag.to_string();
            export_enclosure(project, s.id, &tag).map(|bytes| EnclosureGlb {
                structure: s.id,
                tag,
                bytes,
            })
        })
        .collect();
    out.sort_by(|a, b| a.tag.cmp(&b.tag));
    out
}
