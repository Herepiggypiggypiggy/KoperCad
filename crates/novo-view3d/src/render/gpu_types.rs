//! Part of the former single-file `mod.rs`; no behaviour change.

use super::*;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Vertex {
    pub(super) pos: [f32; 3],
    pub(super) normal: [f32; 3],
    /// Colour the model gives this vertex; alpha 0 when it gives none.
    pub(super) color: [u8; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Instance {
    pub(super) rows: [[f32; 4]; 3],
    pub(super) scale: [f32; 3],
    pub(super) color: [u8; 4],
    pub(super) edge: [u8; 4],
    /// Highlight strength in `x`, surface finish in `y` (0 none, 1 plate
    /// grain, 2 rail streaks), its strength in `z`; `w` is padding.
    pub(super) spec: [u8; 4],
    /// For a model with colours of its own: how far the highlights (hover,
    /// selection, marks) moved the face colour, 128 being no move, and `w`
    /// 255 when the vertex colours are used. All zero otherwise.
    pub(super) shift: [u8; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Globals {
    pub(super) view_proj: [[f32; 4]; 4],
    pub(super) eye: [f32; 4],
    pub(super) light: [f32; 4],
    pub(super) bg_top: [f32; 4],
    pub(super) bg_bottom: [f32; 4],
    pub(super) params: [f32; 4],
    pub(super) nudge: [f32; 4],
    pub(super) view_dir: [f32; 4],
    pub(super) viewport: [f32; 4],
    pub(super) light_vp: [[f32; 4]; 4],
    pub(super) shadow: [f32; 4],
    pub(super) ao: [f32; 4],
    pub(super) inv_view_proj: [[f32; 4]; 4],
    pub(super) ssao: [f32; 4],
    pub(super) clip: [f32; 4],
}

/// A vertex of an overlay mesh.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct OverlayVertex {
    pub(super) pos: [f32; 3],
    pub(super) color: [u8; 4],
}

/// One segment of an overlay polyline.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct RibbonSegment {
    pub(super) a: [f32; 3],
    pub(super) b: [f32; 3],
    pub(super) color_a: [u8; 4],
    pub(super) color_b: [u8; 4],
    pub(super) width: f32,
}

pub(super) const OVERLAY_ATTRS: [wgpu::VertexAttribute; 2] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Unorm8x4];
pub(super) const RIBBON_ATTRS: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![
    0 => Float32x3,
    1 => Float32x3,
    2 => Unorm8x4,
    3 => Unorm8x4,
    4 => Float32,
];

pub(super) const VERTEX_ATTRS: [wgpu::VertexAttribute; 3] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 10 => Unorm8x4];
pub(super) const INSTANCE_ATTRS: [wgpu::VertexAttribute; 8] = wgpu::vertex_attr_array![
    2 => Float32x4,
    3 => Float32x4,
    4 => Float32x4,
    5 => Float32x3,
    6 => Unorm8x4,
    7 => Unorm8x4,
    8 => Unorm8x4,
    9 => Unorm8x4,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) enum MeshKey {
    Cube,
    /// Profile, width and height in half millimetres.
    Profile(Profile, u32, u32),
    /// Slotted duct, width, height and length in half millimetres, and
    /// whether the outline of every finger is drawn.
    Slotted(u32, u32, u32, bool),
    /// Slotted top-hat rail, profile and length in half millimetres.
    SlottedRail(Profile, u32),
    Part(GeometryKey, u8),
}

pub(super) struct GpuMesh {
    pub(super) vertices: wgpu::Buffer,
    pub(super) indices: wgpu::Buffer,
    pub(super) index_count: u32,
    pub(super) edges: wgpu::Buffer,
    pub(super) edge_count: u32,
    pub(super) triangles: u32,
}

impl GpuMesh {
    pub(super) fn upload(device: &wgpu::Device, label: &str, m: &MeshData) -> Self {
        let coloured = m.colors.len() == m.positions.len();
        let vertices: Vec<Vertex> = m
            .positions
            .iter()
            .zip(&m.normals)
            .enumerate()
            .map(|(i, (&pos, &normal))| Vertex {
                pos,
                normal,
                color: if coloured { m.colors[i] } else { [0; 4] },
            })
            .collect();
        let edges: Vec<u32> = m.edges.iter().flatten().copied().collect();
        let buf = |data: &[u8], usage, suffix: &str| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(&format!("{label}_{suffix}")),
                contents: data,
                usage,
            })
        };
        Self {
            vertices: buf(
                bytemuck::cast_slice(&vertices),
                wgpu::BufferUsages::VERTEX,
                "vertices",
            ),
            indices: buf(
                bytemuck::cast_slice(&m.indices),
                wgpu::BufferUsages::INDEX,
                "indices",
            ),
            index_count: m.indices.len() as u32,
            edges: buf(
                bytemuck::cast_slice(&edges),
                wgpu::BufferUsages::INDEX,
                "edges",
            ),
            edge_count: edges.len() as u32,
            triangles: m.triangles() as u32,
        }
    }
}

pub(super) struct Pipelines {
    pub(super) background: wgpu::RenderPipeline,
    pub(super) faces: wgpu::RenderPipeline,
    pub(super) faces_blend: wgpu::RenderPipeline,
    pub(super) edges: wgpu::RenderPipeline,
    pub(super) overlay_faces: wgpu::RenderPipeline,
    pub(super) overlay_faces_blend: wgpu::RenderPipeline,
    pub(super) overlay_ribbons: wgpu::RenderPipeline,
}

/// An overlay on the GPU.
pub(super) enum GpuOverlay {
    Mesh {
        vertices: wgpu::Buffer,
        indices: wgpu::Buffer,
        index_count: u32,
        translucent: bool,
        order: i32,
    },
    Lines {
        segments: wgpu::Buffer,
        count: u32,
        order: i32,
    },
}

impl GpuOverlay {
    pub(super) fn order(&self) -> i32 {
        match self {
            GpuOverlay::Mesh { order, .. } | GpuOverlay::Lines { order, .. } => *order,
        }
    }

    pub(super) fn upload(device: &wgpu::Device, overlay: &Overlay) -> Option<Self> {
        if !overlay.is_valid() {
            return None;
        }
        let buf = |data: &[u8], usage, label: &str| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: data,
                usage,
            })
        };
        match overlay {
            Overlay::Mesh(m) if !m.indices.is_empty() => {
                let vertices: Vec<OverlayVertex> = m
                    .positions
                    .iter()
                    .zip(&m.colors)
                    .map(|(p, &color)| OverlayVertex {
                        pos: p.to_array(),
                        color,
                    })
                    .collect();
                Some(GpuOverlay::Mesh {
                    vertices: buf(
                        bytemuck::cast_slice(&vertices),
                        wgpu::BufferUsages::VERTEX,
                        "novo_view3d_overlay_vertices",
                    ),
                    indices: buf(
                        bytemuck::cast_slice(&m.indices),
                        wgpu::BufferUsages::INDEX,
                        "novo_view3d_overlay_indices",
                    ),
                    index_count: m.indices.len() as u32,
                    translucent: m.translucent,
                    order: m.order,
                })
            }
            Overlay::Lines(l) => {
                let segments: Vec<RibbonSegment> = l
                    .segments()
                    .into_iter()
                    .map(|(a, b)| RibbonSegment {
                        a: l.positions[a as usize].to_array(),
                        b: l.positions[b as usize].to_array(),
                        color_a: l.colors[a as usize],
                        color_b: l.colors[b as usize],
                        width: l.width_px.max(0.5),
                    })
                    .collect();
                (!segments.is_empty()).then(|| GpuOverlay::Lines {
                    count: segments.len() as u32,
                    segments: buf(
                        bytemuck::cast_slice(&segments),
                        wgpu::BufferUsages::VERTEX,
                        "novo_view3d_overlay_segments",
                    ),
                    order: l.order,
                })
            }
            Overlay::Mesh(_) => None,
        }
    }
}
