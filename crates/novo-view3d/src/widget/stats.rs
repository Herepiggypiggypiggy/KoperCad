//! Part of the former single-file `widget.rs`; no behaviour change.

use super::*;

pub(super) static INSTALLED: AtomicBool = AtomicBool::new(false);
pub(super) static STATS: Mutex<Option<Recorder>> = Mutex::new(None);
/// Renders kept for the percentiles.
pub(super) const STATS_WINDOW: usize = 120;

/// What the renderer reports about itself, for the app's frame statistics.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderStats {
    /// The graphics adapter, for example `NVIDIA GeForce RTX 3060`.
    pub adapter: String,
    /// The graphics API the adapter is used through, for example `Dx12`.
    pub backend: String,
    /// The quality tier in use: the adapter's, or lower once the frame
    /// governor has stepped down after sustained slow frames.
    pub tier: Tier,
    /// The tier the adapter type gives.
    pub adapter_tier: Tier,
    /// Frames rendered since start (an unchanged view is not rendered again).
    pub renders: u64,
    /// Items drawn, draw calls and triangles of the last render.
    pub visible_items: usize,
    pub draw_calls: u32,
    pub triangles: u64,
    /// Size of the last image, and its MSAA samples.
    pub rendered_px: (u32, u32),
    pub msaa: u32,
    /// CPU time the renderer took (cull, instances, encoding), milliseconds,
    /// median and 95th percentile of the last renders. GPU time is not in it.
    pub cpu_p50_ms: f32,
    pub cpu_p95_ms: f32,
    /// Whether the last render ran the screen-space occlusion passes.
    pub ssao: bool,
}

pub(super) struct Recorder {
    pub(super) adapter: String,
    pub(super) backend: String,
    pub(super) tier: Tier,
    pub(super) adapter_tier: Tier,
    pub(super) renders: u64,
    pub(super) cpu_ms: VecDeque<f32>,
    pub(super) last: crate::render::FrameStats,
    pub(super) msaa: u32,
}

/// The percentile `p` (0 to 1) of unsorted samples; 0 for none.
pub fn percentile(samples: &[f32], p: f32) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut v = samples.to_vec();
    v.sort_by(f32::total_cmp);
    v[((v.len() - 1) as f32 * p).round() as usize]
}

/// The renderer's statistics; `None` before [`install`].
pub fn render_stats() -> Option<RenderStats> {
    let guard = STATS.lock().ok()?;
    let r = guard.as_ref()?;
    let cpu: Vec<f32> = r.cpu_ms.iter().copied().collect();
    Some(RenderStats {
        adapter: r.adapter.clone(),
        backend: r.backend.clone(),
        tier: r.tier,
        adapter_tier: r.adapter_tier,
        renders: r.renders,
        visible_items: r.last.visible_items,
        draw_calls: r.last.draw_calls,
        triangles: r.last.triangles,
        rendered_px: r.last.rendered_px,
        msaa: r.msaa,
        cpu_p50_ms: percentile(&cpu, 0.5),
        cpu_p95_ms: percentile(&cpu, 0.95),
        ssao: r.last.ssao,
    })
}

/// The tier the adapter type gives; `None` before [`install`].
pub(super) fn adapter_tier() -> Option<Tier> {
    STATS.lock().ok()?.as_ref().map(|r| r.adapter_tier)
}

pub(super) fn record(stats: crate::render::FrameStats, msaa: u32, tier: Tier) {
    if let Ok(mut guard) = STATS.lock()
        && let Some(r) = guard.as_mut()
    {
        if r.cpu_ms.len() == STATS_WINDOW {
            r.cpu_ms.pop_front();
        }
        r.cpu_ms.push_back(stats.cpu_ms);
        r.renders += 1;
        r.last = stats;
        r.msaa = msaa;
        r.tier = tier;
    }
}

/// Registers the renderer with egui's wgpu renderer. Call once at start-up.
/// `msaa_samples` is eframe's `NativeOptions::multisampling` (0 or 1 = off).
pub fn install(render_state: &egui_wgpu::RenderState, msaa_samples: u32) {
    let renderer = Renderer::new(&render_state.device);
    let blitter = Blitter::new(
        &render_state.device,
        render_state.target_format,
        msaa_samples.max(1),
    );
    let info = render_state.adapter.get_info();
    let tier = Tier::of(&info);
    register_adapter(&info.name, &format!("{:?}", info.backend), tier);
    crate::render::picture::use_device(&render_state.device, &render_state.queue, tier);
    render_state
        .renderer
        .write()
        .callback_resources
        .insert(Resources {
            renderer,
            blitter,
            tier,
            views: HashMap::new(),
        });
    INSTALLED.store(true, Ordering::Relaxed);
}

/// Tells the statistics and the frame governor which adapter draws. [`install`]
/// does it; a host without a window (tests, headless tools) calls it itself.
/// It replaces the process-wide recorder the Stats panel reads, so a test that
/// calls it, or reads that panel's height, takes `STATS_GUARD` (in the app's
/// `view3d_move_tests`) to keep parallel tests apart.
pub fn register_adapter(name: &str, backend: &str, tier: Tier) {
    if let Ok(mut guard) = STATS.lock() {
        *guard = Some(Recorder {
            adapter: name.to_owned(),
            backend: backend.to_owned(),
            tier,
            adapter_tier: tier,
            renders: 0,
            cpu_ms: VecDeque::with_capacity(STATS_WINDOW),
            last: Default::default(),
            msaa: 1,
        });
    }
}

/// Marks the widget as installed without a window, so [`View3d::show`] runs
/// all its CPU work (input, culling, picking, labels). Nothing is drawn by the
/// GPU: for benchmarks and tests of the widget's own cost.
pub fn install_headless() {
    INSTALLED.store(true, Ordering::Relaxed);
}

/// Whether [`install`] ran. Without it (no wgpu adapter) [`View3d::show`] paints a notice.
pub fn is_installed() -> bool {
    INSTALLED.load(Ordering::Relaxed)
}
