//! Part of the former single-file `mod.rs`; no behaviour change.

use super::*;

/// How capable the adapter is, from its reported type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tier {
    Discrete,
    Integrated,
    /// A software rasteriser (WARP, llvmpipe).
    Software,
}

impl crate::governor::Step for Tier {
    /// A discrete GPU that cannot keep up renders like an integrated one;
    /// that is the floor. The frame interval the governor sees is the whole
    /// app's, not the GPU's, so a slow solver or a busy panel must never
    /// take a hardware adapter down to no shadows and no MSAA by itself:
    /// Software is only ever the tier of a CPU adapter.
    fn step_down(self) -> Option<Self> {
        match self {
            Tier::Discrete => Some(Tier::Integrated),
            Tier::Integrated | Tier::Software => None,
        }
    }
}

impl Tier {
    pub fn of(info: &wgpu::AdapterInfo) -> Tier {
        match info.device_type {
            wgpu::DeviceType::DiscreteGpu | wgpu::DeviceType::VirtualGpu => Tier::Discrete,
            wgpu::DeviceType::Cpu => Tier::Software,
            _ => Tier::Integrated,
        }
    }
}

/// Interactive while the camera moves, Settled a moment after it stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Interactive,
    Settled,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quality {
    /// 1 or 4.
    pub msaa: u32,
    /// Share of the widget size the image is rendered at.
    pub scale: f32,
    /// Soft shadows from the key light (a cached depth map).
    pub shadows: bool,
    /// Screen-space ambient occlusion: a depth pass, a half resolution
    /// occlusion pass and a blur (the High tier). Off unless asked for.
    pub ssao: bool,
}

impl Quality {
    pub fn new(mode: Mode, tier: Tier) -> Self {
        let (msaa, scale) = match (mode, tier) {
            (Mode::Settled, Tier::Software) => (1, 1.0),
            (Mode::Settled, _) => (4, 1.0),
            (Mode::Interactive, Tier::Discrete) => (1, 1.0),
            (Mode::Interactive, Tier::Integrated) => (1, 0.75),
            (Mode::Interactive, Tier::Software) => (1, 0.5),
        };
        Quality {
            msaa,
            scale,
            // The map is drawn once per scene change, so even integrated
            // GPUs afford the lookup; software renderers do not.
            shadows: tier != Tier::Software,
            ssao: false,
        }
    }

    /// The same quality with screen-space occlusion on or off.
    pub fn with_ssao(mut self, on: bool) -> Self {
        self.ssao = on;
        self
    }
}

/// Everything one frame reads. Nothing is mutated.
pub struct Frame<'a> {
    pub scene: &'a Scene,
    pub state: &'a ViewState,
    pub camera: &'a Camera,
    pub library: &'a MeshLibrary,
    pub look: &'a Look,
    /// Size of the area the image is shown in, physical pixels.
    pub size_px: (u32, u32),
    pub quality: Quality,
    /// Geometry drawn over the cabinet (see `overlay`). Uploaded again only
    /// when `overlay_revision` differs from the one the target last saw.
    pub overlays: &'a [Overlay],
    pub overlay_revision: u64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FrameStats {
    pub visible_items: usize,
    pub draw_calls: u32,
    pub triangles: u64,
    /// CPU time to cull, build instances and record the pass, milliseconds.
    pub cpu_ms: f32,
    /// Size the image was rendered at.
    pub rendered_px: (u32, u32),
    /// Whether the screen-space occlusion passes ran.
    pub ssao: bool,
}
