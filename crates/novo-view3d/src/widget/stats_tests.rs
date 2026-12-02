use super::*;

/// The recorder is process-wide: tests that set it run one at a time.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn recorder(tier: Tier) -> Recorder {
    Recorder {
        adapter: "Test".into(),
        backend: "Vulkan".into(),
        tier,
        adapter_tier: tier,
        renders: 0,
        cpu_ms: VecDeque::new(),
        last: Default::default(),
        msaa: 1,
    }
}

#[test]
fn percentiles_pick_the_sample_at_the_rank() {
    assert_eq!(percentile(&[], 0.5), 0.0);
    assert_eq!(percentile(&[5.0], 0.95), 5.0);
    let v: Vec<f32> = (1..=100).map(|i| i as f32).collect();
    assert_eq!(percentile(&v, 0.0), 1.0);
    assert_eq!(percentile(&v, 1.0), 100.0);
    assert_eq!(percentile(&v, 0.5), 51.0);
}

#[test]
fn recording_fills_the_statistics_and_keeps_a_window() {
    let _guard = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    *STATS.lock().unwrap() = Some(recorder(Tier::Software));
    for i in 0..(STATS_WINDOW + 30) {
        record(
            crate::render::FrameStats {
                cpu_ms: i as f32,
                draw_calls: 11,
                ..Default::default()
            },
            4,
            Tier::Integrated,
        );
    }
    let s = render_stats().unwrap();
    assert_eq!((s.tier, s.adapter_tier), (Tier::Integrated, Tier::Software));
    assert_eq!(s.renders as usize, STATS_WINDOW + 30);
    assert_eq!((s.draw_calls, s.msaa), (11, 4));
    // Only the last window counts: samples 30 to 149.
    assert!(s.cpu_p50_ms > 80.0 && s.cpu_p95_ms > 140.0, "{s:?}");
    *STATS.lock().unwrap() = None;
}

/// Runs `frames` egui frames `dt` seconds apart, calling the governor
/// with `moving` each time; returns the tiers it reported.
fn drive(
    view: &mut View3d,
    ctx: &egui::Context,
    frames: usize,
    dt: f64,
    moving: bool,
) -> Vec<Option<Tier>> {
    let mut out = Vec::new();
    for i in 0..frames {
        let input = egui::RawInput {
            time: Some(100.0 + i as f64 * dt),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |_| out.push(view.govern(ctx, moving)));
        output.textures_delta.clear();
    }
    out
}

#[test]
fn slow_moving_frames_step_the_quality_down_and_a_still_view_does_not() {
    let _guard = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    *STATS.lock().unwrap() = Some(recorder(Tier::Discrete));
    let ctx = egui::Context::default();
    let mut view = View3d::new(7);
    // A view that is not moving repaints rarely: not slowness.
    let still = drive(&mut view, &ctx, 200, 0.2, false);
    assert!(still.iter().all(Option::is_none), "{still:?}");
    // 40 ms frames while moving: down to Integrated after two seconds,
    // and that is the floor: the interval is the whole app's, so a
    // hardware adapter never steps itself down to Software.
    let slow = drive(&mut view, &ctx, 400, 0.04, true);
    assert_eq!(slow.first(), Some(&None), "starts on the adapter's tier");
    let seen: Vec<Tier> = slow.iter().flatten().copied().fold(Vec::new(), |mut v, t| {
        if v.last() != Some(&t) {
            v.push(t);
        }
        v
    });
    assert_eq!(seen, vec![Tier::Integrated]);
    assert_eq!(slow.last(), Some(&Some(Tier::Integrated)));
    // It never steps up by itself, however fast the frames get.
    let fast = drive(&mut view, &ctx, 400, 0.008, true);
    assert_eq!(fast.last(), Some(&Some(Tier::Integrated)));
    // Resetting starts again from the adapter's tier.
    view.reset_quality();
    let again = drive(&mut view, &ctx, 3, 0.008, true);
    assert!(again.iter().all(Option::is_none), "{again:?}");
    *STATS.lock().unwrap() = None;
}

#[test]
fn only_a_discrete_adapter_offers_occlusion_and_slowness_pauses_it_first() {
    let _guard = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let ctx = egui::Context::default();
    *STATS.lock().unwrap() = Some(recorder(Tier::Integrated));
    let mut view = View3d::new(11);
    view.govern(&ctx, false);
    assert!(!view.occlusion_available());
    assert!(!view.occlusion_paused(), "never had it, so not paused");
    *STATS.lock().unwrap() = Some(recorder(Tier::Discrete));
    let mut view = View3d::new(12);
    view.govern(&ctx, false);
    assert!(view.occlusion_available() && view.occlusion_now());
    // Slow frames take occlusion away before the tier changes.
    let slow = drive(&mut view, &ctx, 90, 0.04, true);
    assert!(slow.iter().all(Option::is_none), "tier unchanged: {slow:?}");
    assert!(view.occlusion_paused() && !view.occlusion_now());
    view.reset_quality();
    view.govern(&ctx, false);
    assert!(view.occlusion_now(), "reset brings it back");
    *STATS.lock().unwrap() = None;
}
