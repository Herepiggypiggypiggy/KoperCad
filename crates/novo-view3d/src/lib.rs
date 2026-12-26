//! 3D cabinet view (WS-29): scene, camera, picking, culling and a light wgpu
//! renderer. Design and the scene contract: `docs/design/3d-view.md`.
//!
//! The scene, camera, picking and culling are plain Rust with no GPU and no
//! project model, so they are tested headless. The renderer is behind the
//! `gpu` feature and the egui widget behind `egui`.

// The scene model lives in `novo-scene3d`; these re-exports keep every
// `novo_view3d::<module>` path working.
#[cfg(feature = "model")]
pub use novo_scene3d::build;
pub use novo_scene3d::{
    appearance, device_shape, dimension, drag_plane, gltf, math, mesh, palette, scene,
};

pub mod ao;
pub mod assembly;
pub mod camera;
pub mod crane;
pub mod crane_model;
pub mod crane_motion;
pub mod crane_parts;
pub mod crane_runway;
pub mod crane_user;
pub mod cube;
pub mod cull;
pub mod demo;
pub mod door;
pub mod emc;
pub mod explode;
pub mod feel;
pub mod governor;
pub mod hide;
pub mod labels;
pub mod layers;
pub mod look;
pub mod motion;
pub mod overlay;
pub mod pick;
pub mod view_state;
pub mod wire;

#[cfg(feature = "gpu")]
pub mod render;

#[cfg(feature = "egui")]
pub mod widget;

pub use camera::{Camera, Projection, ViewPreset};
pub use layers::Layers;
pub use look::Look;
pub use math::{Aabb, Ray};
pub use mesh::{GeometryKey, MeshData, MeshLibrary, PartGeometry};
pub use overlay::{Overlay, OverlayLines, OverlayMesh};
pub use scene::{
    CONTRACT_VERSION, Group, GroupId, Item, ItemId, ItemKind, Mark, PlateFrame, Pose, Profile,
    Scene, Shape, Wire,
};
pub use view_state::{Display, Section, SectionAxis, ViewState};
