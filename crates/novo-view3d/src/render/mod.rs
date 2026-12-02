//! The wgpu renderer: draws a [`Scene`] into its own colour and depth textures
//! (offscreen), so it does not depend on the host's render pass, can render at
//! a reduced scale, and can produce an image without a window.
//!
//! Requirements are kept to the downlevel baseline: one uniform buffer, vertex
//! buffers (instance data is not read from storage buffers), no compute and no
//! optional features.

use crate::ao;
use crate::camera::{Camera, Projection};
use crate::cull;
use crate::look::{Highlight, Look, Rgb, mix};
use crate::math::Frustum;
use crate::mesh::{
    FINGER_WIDTH_MM, GeometryKey, MeshData, MeshLibrary, SLOT_WIDTH_MM, profile_mesh, slotted_mesh,
    slotted_rail_mesh, unit_box,
};
use crate::overlay::Overlay;
use crate::scene::{Item, ItemId, ItemKind, Mark, Profile, Scene, Shape};
use crate::view_state::ViewState;
use crate::wire;
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use std::collections::{BTreeMap, HashMap};
use std::time::Instant;
use wgpu::util::DeviceExt;

pub const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
pub const SCENE_SHADER: &str = include_str!("scene.wgsl");
/// Side of the key light's shadow map, pixels.
pub const SHADOW_MAP_SIZE: u32 = 1024;
pub const BLIT_SHADER: &str = include_str!("blit.wgsl");

mod blit;
pub mod picture;
pub use blit::{BlitBind, Blitter};

mod gpu_types;
mod pipelines;
mod renderer;
mod shading;
mod target;
mod types;

pub use shading::*;
pub use target::*;
pub use types::*;

use gpu_types::*;
use pipelines::*;
