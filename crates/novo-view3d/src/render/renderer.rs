//! Part of the former single-file `mod.rs`; no behaviour change.

use super::*;

impl Renderer {
    pub fn new(device: &wgpu::Device) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("novo_view3d_scene"),
            source: wgpu::ShaderSource::Wgsl(SCENE_SHADER.into()),
        });
        let uniform_entry = wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: wgpu::BufferSize::new(size_of::<Globals>() as u64),
            },
            count: None,
        };
        let globals_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("novo_view3d_globals"),
            entries: &[
                uniform_entry,
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 6,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        // The shadow pass renders into the map, so it must not bind it.
        let shadow_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("novo_view3d_shadow_globals"),
            entries: &[uniform_entry],
        });
        let shadow_pipeline = shadow_pipeline(device, &module, &shadow_layout);
        let depth_entry = |binding: u32, sample_type| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let ssao_depth_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("novo_view3d_ssao_depth"),
            entries: &[depth_entry(0, wgpu::TextureSampleType::Depth)],
        });
        let ssao_blur_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("novo_view3d_ssao_blur"),
            entries: &[
                depth_entry(0, wgpu::TextureSampleType::Depth),
                depth_entry(1, wgpu::TextureSampleType::Float { filterable: false }),
            ],
        });
        let depth_pipeline = depth_pipeline(device, &module, &shadow_layout);
        // Built inside an error scope: a driver that cannot compile the shader
        // (an OpenGL-only laptop GPU) must lose the effect, not the program.
        // A shader the backend cannot translate is reported as an internal
        // error, so both kinds are caught (popped in reverse order).
        let internal_scope = device.push_error_scope(wgpu::ErrorFilter::Internal);
        let validation_scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let ssao_pipeline = fullscreen_pipeline(
            device,
            &module,
            "novo_view3d_ssao",
            "fs_ssao",
            &[Some(&shadow_layout), Some(&ssao_depth_layout)],
        );
        let blur_pipeline = fullscreen_pipeline(
            device,
            &module,
            "novo_view3d_ssao_blur",
            "fs_blur",
            &[Some(&shadow_layout), Some(&ssao_blur_layout)],
        );
        let error =
            block_on_ready(validation_scope.pop()).or_else(|| block_on_ready(internal_scope.pop()));
        let ssao_pipelines = match error {
            Some(error) => {
                log::warn!(
                    "3D view: ambient occlusion is off, the graphics driver cannot build it: {error}"
                );
                None
            }
            None => Some((ssao_pipeline, blur_pipeline)),
        };
        let ssao_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("novo_view3d_ssao_sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("novo_view3d_shadow_sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let ao_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("novo_view3d_ao_sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("novo_view3d_layout"),
            bind_group_layouts: &[Some(&globals_layout)],
            immediate_size: 0,
        });
        let pipelines = [1u32, 4]
            .into_iter()
            .map(|n| (n, pipelines(device, &module, &layout, n)))
            .collect();
        Self {
            shadow_layout,
            shadow_pipeline,
            shadow_sampler,
            ssao_sampler,
            ssao_depth_layout,
            ssao_blur_layout,
            depth_pipeline,
            ssao_pipelines,
            ao_sampler,
            module,
            globals_layout,
            pipelines,
            meshes: HashMap::new(),
            library_revision: u64::MAX,
            max_texture: device.limits().max_texture_dimension_2d,
        }
    }

    pub fn shader_module(&self) -> &wgpu::ShaderModule {
        &self.module
    }

    pub(super) fn mesh(
        &mut self,
        device: &wgpu::Device,
        key: MeshKey,
        library: &MeshLibrary,
    ) -> &GpuMesh {
        self.meshes.entry(key).or_insert_with(|| match key {
            MeshKey::Cube => GpuMesh::upload(device, "cube", &unit_box()),
            MeshKey::Profile(p, w, h) => GpuMesh::upload(
                device,
                "profile",
                &profile_mesh(p, w as f32 * 0.5, h as f32 * 0.5),
            ),
            MeshKey::Slotted(w, h, len, outlined) => {
                let mut m = slotted_mesh(len as f32 * 0.5, w as f32 * 0.5, h as f32 * 0.5);
                if !outlined {
                    // Fingers a few pixels wide would shimmer in outline.
                    m.edges.clear();
                }
                GpuMesh::upload(device, "slotted duct", &m)
            }
            MeshKey::SlottedRail(p, len) => GpuMesh::upload(
                device,
                "slotted rail",
                &slotted_rail_mesh(p, len as f32 * 0.5),
            ),
            MeshKey::Part(k, lod) => {
                let m = library
                    .get(k)
                    .and_then(|g| g.lods.get(lod as usize))
                    .cloned()
                    .unwrap_or_else(unit_box);
                GpuMesh::upload(device, "part", &m)
            }
        })
    }

    /// Records one frame into `encoder`. The image is in `target.color()`.
    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &mut ViewTarget,
        frame: &Frame<'_>,
    ) -> FrameStats {
        let started = Instant::now();
        let mut stats = FrameStats::default();
        let v = self.setup(device, target, frame, &mut stats);
        let scene = frame.scene;

        let mut visible = Vec::new();
        cull::visible(scene, frame.state, &v.view_proj, &mut visible);
        stats.visible_items = visible.len();

        // Build instances grouped by mesh; translucent ones are sorted far to
        // near and drawn one by one.
        let mut opaque: BTreeMap<MeshKey, Vec<Instance>> = BTreeMap::new();
        let mut blended: Vec<(f32, MeshKey, Instance)> = Vec::new();
        self.item_instances(frame, &v, &visible, &mut opaque, &mut blended);
        self.wire_instances(frame, &v, &mut opaque);
        blended.sort_by(|a, b| b.0.total_cmp(&a.0));

        let (mut data, draws, opaque_draws) = assemble(&opaque, &blended, visible.len());

        // Shadow casters: every opaque item and wire on a visible layer, at a
        // coarse level of detail, whatever the camera sees.
        let shadow_draws = self.shadow_casters(frame, v.build_shadow, &mut data);

        self.prune_meshes(device, frame, &draws, &shadow_draws);
        upload_overlays(device, target, frame);
        upload_instances(device, queue, target, &data);

        let (ssao_on, ao_on) = self.prepare_occlusion(device, queue, target, frame, &v);
        write_globals(queue, target, frame, &v, ssao_on, ao_on);
        self.shadow_pass(device, encoder, target, &v, &shadow_draws, &mut stats);
        self.ssao_passes(encoder, target, ssao_on, &draws[..opaque_draws], &mut stats);
        stats.ssao = ssao_on;
        self.main_pass(encoder, target, frame, &v, &draws, opaque_draws, &mut stats);

        stats.cpu_ms = started.elapsed().as_secs_f32() * 1000.0;
        stats
    }

    /// Frame size, camera and light for one frame, and what depends on them.
    fn setup(
        &mut self,
        device: &wgpu::Device,
        target: &mut ViewTarget,
        frame: &Frame<'_>,
        stats: &mut FrameStats,
    ) -> View {
        let look = frame.look;

        if self.library_revision != frame.library.revision() {
            // Parts may have changed: drop their GPU copies.
            self.meshes.retain(|k, _| !matches!(k, MeshKey::Part(..)));
            self.library_revision = frame.library.revision();
        }

        let scale = frame.quality.scale.clamp(0.25, 1.0);
        let max = self.max_texture.max(1);
        let size = (
            ((frame.size_px.0 as f32 * scale).round() as u32).clamp(1, max),
            ((frame.size_px.1 as f32 * scale).round() as u32).clamp(1, max),
        );
        let samples = if frame.quality.msaa > 1 { 4 } else { 1 };
        target.ensure(device, size, samples);
        stats.rendered_px = size;

        let scene = frame.scene;
        let aspect = size.0 as f32 / size.1 as f32;
        let bounds = scene.bounds();
        let l = Vec3::from(look.light).normalize_or_zero();
        // Soft shadows: an orthographic depth map from the key light over the
        // whole scene, redrawn only when what casts shadows changes. The
        // casters do not depend on the camera.
        let shadow_on = frame.quality.shadows && frame.state.display.shadows && l != Vec3::ZERO;
        let light_vp = if shadow_on {
            shadow_matrix(&bounds, l)
        } else {
            Mat4::IDENTITY
        };
        let skey = shadow_key(scene, frame.state, &light_vp);
        let build_shadow =
            shadow_on && (target.shadow_size != SHADOW_MAP_SIZE || target.shadow_key != Some(skey));
        let view_proj = frame.camera.view_proj(aspect, &bounds);
        let eye = frame.camera.eye();
        let (_, _, fwd) = frame.camera.basis();
        let ortho = frame.camera.projection == Projection::Orthographic;

        View {
            size,
            samples,
            aspect,
            bounds,
            l,
            shadow_on,
            light_vp,
            skey,
            build_shadow,
            view_proj,
            eye,
            fwd,
            ortho,
        }
    }

    /// The instances of the visible items: opaque ones grouped by mesh,
    /// translucent ones with their distance.
    fn item_instances(
        &self,
        frame: &Frame<'_>,
        v: &View,
        visible: &[usize],
        opaque: &mut BTreeMap<MeshKey, Vec<Instance>>,
        blended: &mut Vec<(f32, MeshKey, Instance)>,
    ) {
        let scene = frame.scene;
        let look = frame.look;
        let (eye, size) = (v.eye, v.size);
        for &i in visible {
            let item = &scene.items[i];
            let world = scene.world_matrix(item);
            let centre = world.transform_point3(item.local_bounds().center());
            let dist = (centre - eye).length();
            let radius = item.size.length() * 0.5;
            let size_px = cull::screen_size_px(frame.camera, radius, dist, size.1 as f32);
            let Some((key, scale)) = self.resolve(item, frame.library, size_px, true) else {
                continue;
            };
            let (color, edge) = colors(
                item.id,
                item.tint,
                item.mark,
                item.translucent,
                look,
                frame.state,
            );
            let shift = match key {
                MeshKey::Part(k, lod)
                    if item.tint == item.class_tint
                        && frame
                            .library
                            .get(k)
                            .and_then(|g| g.lods.get(usize::from(lod)))
                            .is_some_and(MeshData::is_coloured) =>
                {
                    // The model's own colours show; the highlights only move them.
                    let (plain, _) = colors(
                        item.id,
                        item.tint,
                        Mark::None,
                        item.translucent,
                        look,
                        &ViewState::default(),
                    );
                    let by = |i: usize| {
                        let d = (i32::from(color[i]) - i32::from(plain[i])) / 2;
                        (128 + d).clamp(0, 255) as u8
                    };
                    [by(0), by(1), by(2), 255]
                }
                _ => [0; 4],
            };
            let inst = Instance {
                rows: [
                    world.row(0).to_array(),
                    world.row(1).to_array(),
                    world.row(2).to_array(),
                ],
                scale: scale.to_array(),
                color,
                edge,
                spec: spec_byte(
                    look.surface(item.id.kind).specular,
                    item.translucent,
                    finish_of(item.id.kind, frame.state.display.finish),
                ),
                shift,
            };
            if item.translucent {
                blended.push((dist, key, inst));
            } else {
                opaque.entry(key).or_default().push(inst);
            }
        }
    }

    /// The tubes of the wires in view, as opaque instances.
    fn wire_instances(
        &self,
        frame: &Frame<'_>,
        v: &View,
        opaque: &mut BTreeMap<MeshKey, Vec<Instance>>,
    ) {
        let scene = frame.scene;
        let look = frame.look;
        let (view_proj, eye, size) = (v.view_proj, v.eye, v.size);
        if frame.state.is_visible(ItemKind::Wire) {
            let frustum = Frustum::from_view_proj(&view_proj);
            for wire in &scene.wires {
                if !frustum.intersects(&wire::world_bounds(wire)) {
                    continue;
                }
                let (color, edge) = colors(wire.id, wire.tint, wire.mark, false, look, frame.state);
                let striped = wire
                    .stripe
                    .map(|s| colors(wire.id, Some(s), wire.mark, false, look, frame.state));
                let r = wire.radius.max(0.25);
                for seg in wire::segments(wire) {
                    let dist = (seg.centre() - eye).length();
                    let size_px =
                        cull::screen_size_px(frame.camera, seg.length() * 0.5, dist, size.1 as f32);
                    if size_px < 3.0 {
                        continue;
                    }
                    let mut push = |piece: &wire::Segment, (color, edge): ([u8; 4], [u8; 4])| {
                        let m = piece.frame();
                        opaque.entry(MeshKey::Cube).or_default().push(Instance {
                            rows: [
                                m.row(0).to_array(),
                                m.row(1).to_array(),
                                m.row(2).to_array(),
                            ],
                            scale: [2.0 * r, 2.0 * r, piece.length()],
                            color,
                            edge,
                            spec: spec_byte(look.surface(ItemKind::Wire).specular, false, 0),
                            shift: [0; 4],
                        });
                    };
                    match striped {
                        // Bands only where the wire is big enough on screen
                        // to show them; far away it is one body colour.
                        Some(stripe) if size_px >= 12.0 => {
                            for (piece, odd) in seg.bands(r * 6.0) {
                                push(&piece, if odd { stripe } else { (color, edge) });
                            }
                        }
                        _ => push(&seg, (color, edge)),
                    }
                }
            }
        }
    }

    /// Shadow casters: instances of the opaque items and wires on a visible layer.
    fn shadow_casters(
        &self,
        frame: &Frame<'_>,
        build_shadow: bool,
        data: &mut Vec<Instance>,
    ) -> Draws {
        let scene = frame.scene;
        let mut shadow_draws: Vec<(MeshKey, std::ops::Range<u32>)> = Vec::new();
        if build_shadow {
            let mut casters: BTreeMap<MeshKey, Vec<Instance>> = BTreeMap::new();
            let caster = |rows: [[f32; 4]; 3], scale: [f32; 3]| Instance {
                rows,
                scale,
                color: [0; 4],
                edge: [0; 4],
                spec: [0; 4],
                shift: [0; 4],
            };
            for item in &scene.items {
                if item.translucent || !frame.state.is_visible(item.id.kind) {
                    continue;
                }
                let Some((key, scale)) = self.resolve(item, frame.library, SHADOW_LOD_PX, false)
                else {
                    continue;
                };
                let world = scene.world_matrix(item);
                casters.entry(key).or_default().push(caster(
                    [
                        world.row(0).to_array(),
                        world.row(1).to_array(),
                        world.row(2).to_array(),
                    ],
                    scale.to_array(),
                ));
            }
            if frame.state.is_visible(ItemKind::Wire) {
                for wire in &scene.wires {
                    let r = wire.radius.max(0.25);
                    for seg in wire::segments(wire) {
                        let m = seg.frame();
                        casters.entry(MeshKey::Cube).or_default().push(caster(
                            [
                                m.row(0).to_array(),
                                m.row(1).to_array(),
                                m.row(2).to_array(),
                            ],
                            [2.0 * r, 2.0 * r, seg.length()],
                        ));
                    }
                }
            }
            for (key, list) in casters {
                let start = data.len() as u32;
                data.extend_from_slice(&list);
                shadow_draws.push((key, start..data.len() as u32));
            }
        }
        shadow_draws
    }

    /// Makes sure every mesh to draw exists, and drops slotted ducts nobody draws.
    fn prune_meshes(
        &mut self,
        device: &wgpu::Device,
        frame: &Frame<'_>,
        draws: &Draws,
        shadow_draws: &Draws,
    ) {
        // Make sure every mesh exists before recording (borrow rules).
        for (key, _) in draws.iter().chain(shadow_draws) {
            self.mesh(device, *key, frame.library);
        }
        // A slotted duct has a mesh of its own length, so editing or dragging
        // ducts makes new ones: keep only what this frame draws once there
        // are more than a screenful.
        if self
            .meshes
            .keys()
            .filter(|k| matches!(k, MeshKey::Slotted(..) | MeshKey::SlottedRail(..)))
            .count()
            > SLOTTED_MESHES_KEPT
        {
            let used: std::collections::HashSet<MeshKey> =
                draws.iter().chain(shadow_draws).map(|(k, _)| *k).collect();
            self.meshes.retain(|k, _| {
                !matches!(k, MeshKey::Slotted(..) | MeshKey::SlottedRail(..)) || used.contains(k)
            });
        }
    }

    /// Screen-space occlusion textures for this image size, and the plate
    /// occlusion map; returns whether each is on.
    fn prepare_occlusion(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: &mut ViewTarget,
        frame: &Frame<'_>,
        v: &View,
    ) -> (bool, bool) {
        let scene = frame.scene;
        let look = frame.look;
        let size = v.size;
        // Screen-space occlusion needs textures for this image size.
        let ssao_on =
            frame.quality.ssao && frame.state.display.ssao && self.ssao_pipelines.is_some();
        if ssao_on && target.ssao.as_ref().is_none_or(|t| t.size != size) {
            target.ssao = Some(ssao_targets(device, self, size));
            target.rebind(device, self);
        }
        // Plate occlusion: baked when the scene or the layers change.
        let ao_on = look.contact_shade > 0.0;
        if ao_on {
            let akey = ao::key(scene, frame.state, look.contact_shade);
            if target.ao_key != Some(akey) {
                let map = ao::bake(scene, frame.state, look.contact_shade);
                if target.ao_size != (map.width, map.height) {
                    let (texture, view) = ao_texture(device, map.width, map.height);
                    target.ao_texture = texture;
                    target.ao_view = view;
                    target.ao_size = (map.width, map.height);
                    target.rebind(device, self);
                }
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &target.ao_texture,
                        mip_level: 0,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    &map.data,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(map.width),
                        rows_per_image: Some(map.height),
                    },
                    wgpu::Extent3d {
                        width: map.width,
                        height: map.height,
                        depth_or_array_layers: 1,
                    },
                );
                target.ao_key = Some(akey);
            }
        }
        (ssao_on, ao_on)
    }

    /// The shadow map: its texture, and the pass that redraws it when the casters change.
    fn shadow_pass(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        target: &mut ViewTarget,
        v: &View,
        shadow_draws: &Draws,
        stats: &mut FrameStats,
    ) {
        let View {
            shadow_on,
            build_shadow,
            skey,
            ..
        } = *v;
        if shadow_on {
            if target.shadow_size != SHADOW_MAP_SIZE {
                target.shadow_view = shadow_texture(device, SHADOW_MAP_SIZE);
                target.shadow_size = SHADOW_MAP_SIZE;
                target.shadow_key = None;
                target.rebind(device, self);
            }
            if build_shadow {
                target.shadow_key = Some(skey);
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("novo_view3d_shadow"),
                    color_attachments: &[],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &target.shadow_view,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Clear(1.0),
                            store: wgpu::StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    ..Default::default()
                });
                pass.set_pipeline(&self.shadow_pipeline);
                pass.set_bind_group(0, &target.shadow_bind, &[]);
                for (key, range) in shadow_draws {
                    let mesh = &self.meshes[key];
                    pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                    pass.set_vertex_buffer(1, target.instances.slice(..));
                    pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..mesh.index_count, 0, range.clone());
                    stats.draw_calls += 1;
                }
            }
        }
    }

    /// The occlusion passes: the scene depth, the raw occlusion and the blur.
    fn ssao_passes(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        target: &ViewTarget,
        ssao_on: bool,
        opaque: &[(MeshKey, std::ops::Range<u32>)],
        stats: &mut FrameStats,
    ) {
        if ssao_on {
            let ssao = target.ssao.as_ref().expect("made above");
            // The opaque scene's depth from the camera ...
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("novo_view3d_ssao_depth"),
                    color_attachments: &[],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &ssao.depth,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Clear(0.0),
                            store: wgpu::StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    ..Default::default()
                });
                pass.set_pipeline(&self.depth_pipeline);
                pass.set_bind_group(0, &target.shadow_bind, &[]);
                for (key, range) in opaque {
                    let mesh = &self.meshes[key];
                    pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                    pass.set_vertex_buffer(1, target.instances.slice(..));
                    pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..mesh.index_count, 0, range.clone());
                    stats.draw_calls += 1;
                }
            }
            // ... then the raw occlusion at half resolution, then the blur.
            let mut fullscreen = |label, view: &wgpu::TextureView, pipeline, bind| {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some(label),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                });
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, &target.shadow_bind, &[]);
                pass.set_bind_group(1, bind, &[]);
                pass.draw(0..3, 0..1);
                stats.draw_calls += 1;
            };
            fullscreen(
                "novo_view3d_ssao",
                &ssao.raw,
                &self.ssao_pipelines.as_ref().expect("checked by ssao_on").0,
                &ssao.depth_bind,
            );
            fullscreen(
                "novo_view3d_ssao_blur",
                &ssao.blur,
                &self.ssao_pipelines.as_ref().expect("checked by ssao_on").1,
                &ssao.blur_bind,
            );
        }
    }

    /// The picture itself: background, scene, outlines and overlays.
    #[allow(clippy::too_many_arguments)]
    fn main_pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        target: &ViewTarget,
        frame: &Frame<'_>,
        v: &View,
        draws: &Draws,
        opaque_draws: usize,
        stats: &mut FrameStats,
    ) {
        let look = frame.look;
        let samples = v.samples;
        let pipes = &self.pipelines[&samples];
        let color_view = target.color_view.as_ref().expect("ensured");
        let depth_view = target.depth_view.as_ref().expect("ensured");
        let bg = rgb(look.background[1]);
        let clear = wgpu::Color {
            r: bg[0] as f64,
            g: bg[1] as f64,
            b: bg[2] as f64,
            a: 1.0,
        };
        let color_attachment = match &target.msaa_view {
            Some(msaa) => wgpu::RenderPassColorAttachment {
                view: msaa,
                depth_slice: None,
                resolve_target: Some(color_view),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(clear),
                    store: wgpu::StoreOp::Discard,
                },
            },
            None => wgpu::RenderPassColorAttachment {
                view: color_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(clear),
                    store: wgpu::StoreOp::Store,
                },
            },
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("novo_view3d"),
            color_attachments: &[Some(color_attachment)],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_bind_group(0, &target.globals_bind, &[]);
        pass.set_pipeline(&pipes.background);
        pass.draw(0..3, 0..1);
        stats.draw_calls += 1;

        let edges_on = frame.state.display.edges;
        let mut draw_set = |pass: &mut wgpu::RenderPass<'_>,
                            set: &[(MeshKey, std::ops::Range<u32>)],
                            edges: bool| {
            for (key, range) in set {
                let mesh = &self.meshes[key];
                pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                pass.set_vertex_buffer(1, target.instances.slice(..));
                if edges {
                    // A mesh without outlines (a distant slotted duct) has
                    // no edge buffer to bind.
                    if mesh.edge_count == 0 {
                        continue;
                    }
                    pass.set_index_buffer(mesh.edges.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..mesh.edge_count, 0, range.clone());
                } else {
                    pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..mesh.index_count, 0, range.clone());
                    stats.triangles += mesh.triangles as u64 * (range.end - range.start) as u64;
                }
                stats.draw_calls += 1;
            }
        };
        let (opaque_set, blended_set) = draws.split_at(opaque_draws);
        pass.set_pipeline(&pipes.faces);
        draw_set(&mut pass, opaque_set, false);
        if edges_on {
            pass.set_pipeline(&pipes.edges);
            draw_set(&mut pass, opaque_set, true);
        }
        // Opaque overlays write depth like the scene.
        let (mut overlay_calls, mut overlay_tris) = (0u32, 0u64);
        for overlay in &target.overlays {
            if let GpuOverlay::Mesh {
                vertices,
                indices,
                index_count,
                translucent: false,
                ..
            } = overlay
            {
                pass.set_pipeline(&pipes.overlay_faces);
                pass.set_vertex_buffer(0, vertices.slice(..));
                pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..*index_count, 0, 0..1);
                overlay_calls += 1;
                overlay_tris += u64::from(*index_count / 3);
            }
        }
        pass.set_pipeline(&pipes.faces_blend);
        draw_set(&mut pass, blended_set, false);
        if edges_on {
            pass.set_pipeline(&pipes.edges);
            draw_set(&mut pass, blended_set, true);
        }
        // Translucent overlay meshes and ribbons, low order first.
        for overlay in &target.overlays {
            match overlay {
                GpuOverlay::Mesh {
                    vertices,
                    indices,
                    index_count,
                    translucent: true,
                    ..
                } => {
                    pass.set_pipeline(&pipes.overlay_faces_blend);
                    pass.set_vertex_buffer(0, vertices.slice(..));
                    pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..*index_count, 0, 0..1);
                    overlay_calls += 1;
                    overlay_tris += u64::from(*index_count / 3);
                }
                GpuOverlay::Lines {
                    segments, count, ..
                } => {
                    pass.set_pipeline(&pipes.overlay_ribbons);
                    pass.set_vertex_buffer(0, segments.slice(..));
                    pass.draw(0..6, 0..*count);
                    overlay_calls += 1;
                    overlay_tris += u64::from(*count) * 2;
                }
                GpuOverlay::Mesh { .. } => {}
            }
        }
        drop(pass);
        stats.draw_calls += overlay_calls;
        stats.triangles += overlay_tris;
    }

    /// The mesh to draw an item with and the per-axis scale for it, or `None`
    /// when it is too small to be worth a draw.
    pub(super) fn resolve(
        &self,
        item: &Item,
        library: &MeshLibrary,
        size_px: f32,
        slots: bool,
    ) -> Option<(MeshKey, Vec3)> {
        let q = |v: f32| (v * 2.0).round().max(0.0) as u32;
        match item.shape {
            Shape::Box => cull::lod_for(size_px, 1).map(|_| (MeshKey::Cube, item.size)),
            Shape::Profile(Profile::SlottedChannel) => cull::lod_for(size_px, 1).map(|_| {
                // The slots are worth drawing once a finger and its slot are
                // a few pixels wide; further out the solid section stands in.
                let px_per_mm = size_px / (item.size.length() * 0.5).max(1e-3);
                let pitch_px = px_per_mm * (FINGER_WIDTH_MM + SLOT_WIDTH_MM);
                if slots && pitch_px >= SLOT_MIN_PITCH_PX {
                    (
                        MeshKey::Slotted(
                            q(item.size.y),
                            q(item.size.z),
                            q(item.size.x),
                            pitch_px >= SLOT_OUTLINE_PITCH_PX,
                        ),
                        Vec3::ONE,
                    )
                } else {
                    (
                        MeshKey::Profile(Profile::Channel, q(item.size.y), q(item.size.z)),
                        Vec3::new(item.size.x, 1.0, 1.0),
                    )
                }
            }),
            Shape::Profile(p @ (Profile::TopHat35x7_5 | Profile::TopHat35x15))
                if slots && size_px > 60.0 =>
            {
                cull::lod_for(size_px, 1)
                    .map(|_| (MeshKey::SlottedRail(p, q(item.size.x)), Vec3::ONE))
            }
            Shape::Profile(p) => cull::lod_for(size_px, 1).map(|_| {
                (
                    MeshKey::Profile(p, q(item.size.y), q(item.size.z)),
                    Vec3::new(item.size.x, 1.0, 1.0),
                )
            }),
            Shape::Part(k) => match library.get(k) {
                Some(g) => {
                    let lod = cull::lod_for_part(
                        size_px,
                        g.lods.len(),
                        g.lods.first().map_or(0, |l| l.triangles()),
                    )?;
                    let extent = g.lods[lod].bounds.size();
                    let fit = Vec3::new(
                        if extent.x > 1e-6 {
                            item.size.x / extent.x
                        } else {
                            1.0
                        },
                        if extent.y > 1e-6 {
                            item.size.y / extent.y
                        } else {
                            1.0
                        },
                        if extent.z > 1e-6 {
                            item.size.z / extent.z
                        } else {
                            1.0
                        },
                    );
                    Some((MeshKey::Part(k, lod as u8), fit))
                }
                // Not there yet: the box, so the view never waits.
                None => cull::lod_for(size_px, 1).map(|_| (MeshKey::Cube, item.size)),
            },
        }
    }
}

type Draws = Vec<(MeshKey, std::ops::Range<u32>)>;

/// What one frame derives from its size, camera and light.
#[derive(Clone, Copy)]
struct View {
    size: (u32, u32),
    samples: u32,
    aspect: f32,
    bounds: crate::math::Aabb,
    l: Vec3,
    shadow_on: bool,
    light_vp: Mat4,
    skey: u64,
    build_shadow: bool,
    view_proj: Mat4,
    eye: Vec3,
    fwd: Vec3,
    ortho: bool,
}

/// The instances of one frame in one list, and the ranges that draw each mesh.
fn assemble(
    opaque: &BTreeMap<MeshKey, Vec<Instance>>,
    blended: &[(f32, MeshKey, Instance)],
    visible: usize,
) -> (Vec<Instance>, Draws, usize) {
    let mut data: Vec<Instance> = Vec::with_capacity(visible);
    let mut draws: Vec<(MeshKey, std::ops::Range<u32>)> = Vec::new();
    for (key, list) in opaque {
        let start = data.len() as u32;
        data.extend_from_slice(list);
        draws.push((*key, start..data.len() as u32));
    }
    let opaque_draws = draws.len();
    for (_, key, inst) in blended {
        let start = data.len() as u32;
        data.push(*inst);
        draws.push((*key, start..start + 1));
    }
    (data, draws, opaque_draws)
}

/// Uploads the overlays again when their revision changed.
fn upload_overlays(device: &wgpu::Device, target: &mut ViewTarget, frame: &Frame<'_>) {
    if target.overlay_revision != Some(frame.overlay_revision) {
        target.overlays = frame
            .overlays
            .iter()
            .filter_map(|o| GpuOverlay::upload(device, o))
            .collect();
        target.overlays.sort_by_key(GpuOverlay::order);
        target.overlay_revision = Some(frame.overlay_revision);
    }
}

/// Writes the instances to the GPU, growing the buffer when needed.
fn upload_instances(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    target: &mut ViewTarget,
    data: &[Instance],
) {
    let need = (data.len().max(1) * size_of::<Instance>()) as u64;
    if need > target.instance_capacity {
        target.instance_capacity = need.next_power_of_two();
        target.instances = instance_buffer(device, target.instance_capacity);
    }
    if !data.is_empty() {
        queue.write_buffer(&target.instances, 0, bytemuck::cast_slice(data));
    }
}

/// A colour as the shader reads it.
fn rgb(c: Rgb) -> [f32; 4] {
    [
        c[0] as f32 / 255.0,
        c[1] as f32 / 255.0,
        c[2] as f32 / 255.0,
        1.0,
    ]
}

/// The uniform block of the frame.
fn write_globals(
    queue: &wgpu::Queue,
    target: &ViewTarget,
    frame: &Frame<'_>,
    v: &View,
    ssao_on: bool,
    ao_on: bool,
) {
    let scene = frame.scene;
    let look = frame.look;
    let View {
        size,
        aspect,
        bounds,
        l,
        shadow_on,
        light_vp,
        view_proj,
        eye,
        fwd,
        ortho,
        ..
    } = *v;
    let globals = Globals {
        view_proj: view_proj.to_cols_array_2d(),
        eye: eye.extend(1.0).to_array(),
        light: [l.x, l.y, l.z, look.ambient],
        bg_top: rgb(look.background[0]),
        bg_bottom: rgb(look.background[1]),
        params: [look.contact_shade, 25.0, 0.0, f32::from(ortho)],
        nudge: if ortho {
            // 0.6 mm in depth units: the projection maps the depth range
            // to 0..1, so one unit of depth is 1 / |m22| millimetres.
            let m22 = frame
                .camera
                .projection_matrix(aspect, &bounds)
                .z_axis
                .z
                .abs();
            [0.0, 0.6 * m22, 0.0, 0.0]
        } else {
            [0.0015, 0.0, 0.0, 0.0]
        },
        view_dir: fwd.extend(0.0).to_array(),
        viewport: [size.0 as f32, size.1 as f32, 0.0, 0.0],
        light_vp: light_vp.to_cols_array_2d(),
        shadow: [
            if shadow_on { SHADOW_STRENGTH } else { 0.0 },
            SHADOW_BIAS,
            1.0 / SHADOW_MAP_SIZE as f32,
            0.0,
        ],
        ao: [
            if ao_on { 1.0 } else { 0.0 },
            1.0 / scene.frame.width.max(1.0),
            1.0 / scene.frame.height.max(1.0),
            0.0,
        ],
        inv_view_proj: view_proj.inverse().to_cols_array_2d(),
        ssao: [
            if ssao_on { 1.0 } else { 0.0 },
            SSAO_RADIUS_MM,
            SSAO_BIAS,
            SSAO_STRENGTH,
        ],
        clip: frame.state.section.map_or([0.0, 0.0, 0.0, -1.0], |s| {
            let (n, w) = s.plane(&bounds);
            [n.x, n.y, n.z, w]
        }),
    };
    queue.write_buffer(&target.globals, 0, bytemuck::bytes_of(&globals));
}
