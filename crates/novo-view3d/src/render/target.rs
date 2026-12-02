//! Part of the former single-file `mod.rs`; no behaviour change.

use super::*;

/// Shared by every view: pipelines and the mesh cache.
pub struct Renderer {
    pub(super) shadow_layout: wgpu::BindGroupLayout,
    pub(super) shadow_pipeline: wgpu::RenderPipeline,
    pub(super) shadow_sampler: wgpu::Sampler,
    pub(super) ssao_sampler: wgpu::Sampler,
    pub(super) ssao_depth_layout: wgpu::BindGroupLayout,
    pub(super) ssao_blur_layout: wgpu::BindGroupLayout,
    pub(super) depth_pipeline: wgpu::RenderPipeline,
    /// The occlusion and blur pipelines; `None` where the graphics driver
    /// cannot build them (OpenGL has no `textureLoad` from a depth texture).
    pub(super) ssao_pipelines: Option<(wgpu::RenderPipeline, wgpu::RenderPipeline)>,
    pub(super) ao_sampler: wgpu::Sampler,
    pub(super) module: wgpu::ShaderModule,
    pub(super) globals_layout: wgpu::BindGroupLayout,
    pub(super) pipelines: HashMap<u32, Pipelines>,
    pub(super) meshes: HashMap<MeshKey, GpuMesh>,
    pub(super) library_revision: u64,
    pub(super) max_texture: u32,
}

/// Per-view GPU state: the textures, uniform and instance buffers.
pub struct ViewTarget {
    pub(super) size: (u32, u32),
    pub(super) samples: u32,
    pub(super) color: Option<wgpu::Texture>,
    pub(super) color_view: Option<wgpu::TextureView>,
    pub(super) msaa_view: Option<wgpu::TextureView>,
    pub(super) depth_view: Option<wgpu::TextureView>,
    pub(super) globals: wgpu::Buffer,
    pub(super) globals_bind: wgpu::BindGroup,
    pub(super) shadow_bind: wgpu::BindGroup,
    pub(super) shadow_view: wgpu::TextureView,
    pub(super) shadow_size: u32,
    /// What the map was last drawn for; `None` while it holds nothing.
    pub(super) shadow_key: Option<u64>,
    /// Occlusion textures at the current size; made on first use.
    pub(super) ssao: Option<SsaoTargets>,
    /// Stands in for the occlusion map in the main pass while there is none.
    pub(super) ssao_dummy: wgpu::TextureView,
    /// Plate occlusion texture and what it was baked for.
    pub(super) ao_view: wgpu::TextureView,
    pub(super) ao_texture: wgpu::Texture,
    pub(super) ao_size: (u32, u32),
    pub(super) ao_key: Option<u64>,
    pub(super) instances: wgpu::Buffer,
    pub(super) instance_capacity: u64,
    pub(super) overlays: Vec<GpuOverlay>,
    pub(super) overlay_revision: Option<u64>,
    /// Bumped each time the colour texture is recreated; the blitter rebinds.
    pub(crate) generation: u64,
}

pub(super) const SSAO_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;
/// Reach of the occlusion, mm.
pub(super) const SSAO_RADIUS_MM: f32 = 40.0;
/// How far over the surface plane a neighbour must sit to count (cosine).
pub(super) const SSAO_BIAS: f32 = 0.12;
pub(super) const SSAO_STRENGTH: f32 = 1.0;

/// The textures and bind groups of the occlusion passes for one image size.
pub(super) struct SsaoTargets {
    /// Size of the image they were made for.
    pub(super) size: (u32, u32),
    pub(super) depth: wgpu::TextureView,
    pub(super) raw: wgpu::TextureView,
    pub(super) blur: wgpu::TextureView,
    pub(super) depth_bind: wgpu::BindGroup,
    pub(super) blur_bind: wgpu::BindGroup,
}

pub(super) fn plain_texture(
    device: &wgpu::Device,
    label: &str,
    size: (u32, u32),
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: size.0.max(1),
                height: size.1.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

pub(super) fn ssao_targets(
    device: &wgpu::Device,
    renderer: &Renderer,
    size: (u32, u32),
) -> SsaoTargets {
    let both = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
    let half = ((size.0 / 2).max(1), (size.1 / 2).max(1));
    let depth = plain_texture(device, "novo_view3d_ssao_depth", size, DEPTH_FORMAT, both);
    let raw = plain_texture(device, "novo_view3d_ssao_raw", half, SSAO_FORMAT, both);
    let blur = plain_texture(device, "novo_view3d_ssao_blur", half, SSAO_FORMAT, both);
    let depth_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("novo_view3d_ssao_depth"),
        layout: &renderer.ssao_depth_layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(&depth),
        }],
    });
    let blur_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("novo_view3d_ssao_blur"),
        layout: &renderer.ssao_blur_layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&depth),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&raw),
            },
        ],
    });
    SsaoTargets {
        size,
        depth,
        raw,
        blur,
        depth_bind,
        blur_bind,
    }
}

pub(super) fn shadow_texture(device: &wgpu::Device, size: u32) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("novo_view3d_shadow_map"),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

pub(super) fn ao_texture(
    device: &wgpu::Device,
    w: u32,
    h: u32,
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("novo_view3d_plate_ao"),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    (texture, view)
}

pub(super) fn globals_bind(
    device: &wgpu::Device,
    renderer: &Renderer,
    globals: &wgpu::Buffer,
    shadow: &wgpu::TextureView,
    ao: &wgpu::TextureView,
    ssao: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("novo_view3d_globals"),
        layout: &renderer.globals_layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: globals.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(shadow),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(&renderer.shadow_sampler),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(ao),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::Sampler(&renderer.ao_sampler),
            },
            wgpu::BindGroupEntry {
                binding: 5,
                resource: wgpu::BindingResource::TextureView(ssao),
            },
            wgpu::BindGroupEntry {
                binding: 6,
                resource: wgpu::BindingResource::Sampler(&renderer.ssao_sampler),
            },
        ],
    })
}

impl ViewTarget {
    pub fn new(renderer: &Renderer, device: &wgpu::Device) -> Self {
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("novo_view3d_globals"),
            size: size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let shadow_view = shadow_texture(device, 1);
        let (ao_texture, ao_view) = ao_texture(device, 1, 1);
        let ssao_dummy = plain_texture(
            device,
            "novo_view3d_ssao_none",
            (1, 1),
            SSAO_FORMAT,
            wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let globals_bind = globals_bind(
            device,
            renderer,
            &globals,
            &shadow_view,
            &ao_view,
            &ssao_dummy,
        );
        let shadow_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("novo_view3d_shadow_globals"),
            layout: &renderer.shadow_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: globals.as_entire_binding(),
            }],
        });
        let instance_capacity = 4096 * size_of::<Instance>() as u64;
        Self {
            size: (0, 0),
            samples: 0,
            color: None,
            color_view: None,
            msaa_view: None,
            depth_view: None,
            globals,
            globals_bind,
            shadow_bind,
            shadow_view,
            shadow_size: 1,
            shadow_key: None,
            ssao: None,
            ssao_dummy,
            ao_view,
            ao_texture,
            ao_size: (1, 1),
            ao_key: None,
            instances: instance_buffer(device, instance_capacity),
            instance_capacity,
            overlays: Vec::new(),
            overlay_revision: None,
            generation: 0,
        }
    }

    /// The finished image (single sampled, gamma-encoded RGBA).
    pub fn color(&self) -> Option<&wgpu::Texture> {
        self.color.as_ref()
    }

    pub fn color_view(&self) -> Option<&wgpu::TextureView> {
        self.color_view.as_ref()
    }

    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    /// Builds the main pass's bind group again from the current textures.
    pub(super) fn rebind(&mut self, device: &wgpu::Device, renderer: &Renderer) {
        let ssao = self.ssao.as_ref().map_or(&self.ssao_dummy, |s| &s.blur);
        self.globals_bind = globals_bind(
            device,
            renderer,
            &self.globals,
            &self.shadow_view,
            &self.ao_view,
            ssao,
        );
    }

    pub(super) fn ensure(&mut self, device: &wgpu::Device, size: (u32, u32), samples: u32) {
        if self.size == size && self.samples == samples && self.color.is_some() {
            return;
        }
        let tex = |format, samples, usage, label| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: size.0,
                    height: size.1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: samples,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };
        let color = tex(
            COLOR_FORMAT,
            1,
            wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            "novo_view3d_color",
        );
        self.color_view = Some(color.create_view(&Default::default()));
        self.color = Some(color);
        self.msaa_view = (samples > 1).then(|| {
            tex(
                COLOR_FORMAT,
                samples,
                wgpu::TextureUsages::RENDER_ATTACHMENT,
                "novo_view3d_color_msaa",
            )
            .create_view(&Default::default())
        });
        self.depth_view = Some(
            tex(
                DEPTH_FORMAT,
                samples,
                wgpu::TextureUsages::RENDER_ATTACHMENT,
                "novo_view3d_depth",
            )
            .create_view(&Default::default()),
        );
        self.size = size;
        self.samples = samples;
        self.generation += 1;
    }
}
