//! 3D scene model: the scene data (items, groups, wires, shapes), meshes and
//! device shapes, the colour palette and the project-to-scene builder. It is
//! plain Rust with no GPU and no windowing, so the exporters and headless tools
//! can use it without linking the renderer. `novo-view3d` re-exports every
//! module here, so `novo_view3d::scene::Scene` and friends keep working.
//! Design and the scene contract: `docs/design/3d-view.md`.

pub mod appearance;
#[cfg(feature = "model")]
pub mod build;
pub mod device_shape;
pub mod dimension;
pub mod drag_plane;
pub mod gltf;
pub mod math;
pub mod mesh;
pub mod palette;
pub mod scene;
