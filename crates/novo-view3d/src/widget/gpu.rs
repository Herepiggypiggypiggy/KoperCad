//! Part of the former single-file `widget.rs`; no behaviour change.

use super::*;

/// What the one frame governor steps through: screen-space occlusion first
/// (the costliest optional pass), then the adapter's tier (resolution while
/// moving, MSAA, shadow map). Never up by itself; `View3d::reset_quality`
/// starts again from the adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Level {
    pub tier: Tier,
    /// Occlusion may be drawn (when the user's switch is on too).
    pub ssao: bool,
}

impl Level {
    /// Where an adapter of this tier starts: discrete GPUs with occlusion
    /// (it steps down by itself if the view is slow), the others without.
    pub fn start(tier: Tier) -> Self {
        Self {
            tier,
            ssao: tier == Tier::Discrete,
        }
    }
}

impl crate::governor::Step for Level {
    fn step_down(self) -> Option<Self> {
        if self.ssao {
            return Some(Self {
                ssao: false,
                ..self
            });
        }
        self.tier.step_down().map(|tier| Self { tier, ssao: false })
    }
}

pub(super) struct Resources {
    pub(super) renderer: Renderer,
    pub(super) blitter: Blitter,
    pub(super) tier: Tier,
    pub(super) views: HashMap<u64, Slot>,
}

pub(super) struct Slot {
    pub(super) target: ViewTarget,
    pub(super) key: Option<u64>,
    pub(super) bind: Option<BlitBind>,
    pub(super) used: Instant,
}

pub(super) struct Callback {
    pub(super) id: u64,
    pub(super) scene: Arc<Scene>,
    pub(super) library: Arc<MeshLibrary>,
    pub(super) camera: Camera,
    pub(super) state: ViewState,
    pub(super) look: Look,
    pub(super) size_px: (u32, u32),
    pub(super) mode: Mode,
    /// The tier the frame governor stepped down to, if it did.
    pub(super) governed: Option<Tier>,
    /// Screen-space occlusion for this picture: the switch, the adapter and
    /// the frame governor all agree.
    pub(super) ssao: bool,
    pub(super) overlays: Arc<Vec<Overlay>>,
    pub(super) overlay_revision: u64,
    pub(super) key: u64,
}

impl egui_wgpu::CallbackTrait for Callback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen: &egui_wgpu::ScreenDescriptor,
        encoder: &mut wgpu::CommandEncoder,
        resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let Some(res) = resources.get_mut::<Resources>() else {
            return Vec::new();
        };
        let Resources {
            renderer,
            blitter,
            tier,
            views,
        } = res;
        let now = Instant::now();
        views.retain(|&id, s| id == self.id || now - s.used < IDLE_VIEW_TTL);
        let slot = views.entry(self.id).or_insert_with(|| Slot {
            target: ViewTarget::new(renderer, device),
            key: None,
            bind: None,
            used: now,
        });
        slot.used = now;
        let ssao = self.ssao;
        if slot.key != Some(self.key) {
            let used = self.governed.unwrap_or(*tier);
            let quality = Quality::new(self.mode, used).with_ssao(ssao);
            let stats = renderer.render(
                device,
                queue,
                encoder,
                &mut slot.target,
                &Frame {
                    scene: &self.scene,
                    state: &self.state,
                    camera: &self.camera,
                    library: &self.library,
                    look: &self.look,
                    size_px: self.size_px,
                    quality,
                    overlays: &self.overlays,
                    overlay_revision: self.overlay_revision,
                },
            );
            record(stats, quality.msaa, used);
            slot.key = Some(self.key);
        }
        if slot
            .bind
            .as_ref()
            .is_none_or(|b| !b.is_current(&slot.target))
        {
            slot.bind = blitter.bind(device, &slot.target);
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &egui_wgpu::CallbackResources,
    ) {
        if let Some(res) = resources.get::<Resources>()
            && let Some(slot) = res.views.get(&self.id)
            && let Some(bind) = &slot.bind
        {
            res.blitter.paint(pass, bind);
        }
    }
}
