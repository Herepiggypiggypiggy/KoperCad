//! Part of the former single-file `widget.rs`; no behaviour change.

use super::*;

impl View3d {
    /// Turns the camera round the cabinet at `rad_per_s` for this frame and
    /// asks for the next one: a steady load for measuring frame times without
    /// a hand on the mouse. Call it before [`View3d::show`] every frame.
    pub fn spin(&mut self, ctx: &egui::Context, rad_per_s: f32) {
        let dt = ctx.input(|i| i.unstable_dt).clamp(0.0, 0.1);
        self.camera.yaw += rad_per_s * dt;
        self.last_activity = ctx.input(|i| i.time);
        self.transition = None;
        ctx.request_repaint();
    }

    /// Replaces the overlays drawn over the cabinet (see `overlay`); an empty
    /// list clears them. Overlays are not part of the scene: picking, marquee,
    /// labels and the camera fit ignore them. Invalid overlays (mismatched
    /// arrays, out of range indices, non-finite coordinates) are skipped.
    pub fn set_overlays(&mut self, overlays: Vec<Overlay>) {
        if *self.overlays != overlays {
            self.overlays = Arc::new(overlays);
            self.overlay_revision += 1;
        }
    }

    /// Feeds one frame interval to the frame governor while the view moves and
    /// returns the tier it stepped down to, if it did. Never steps up by
    /// itself; `reset_quality` starts again from the adapter's tier. [`show`]
    /// calls it every frame; a host without a window can drive it itself.
    ///
    /// [`show`]: View3d::show
    pub fn govern(&mut self, ctx: &egui::Context, moving: bool) -> Option<Tier> {
        if self.governor.is_none() {
            self.governor = adapter_tier().map(|t| FrameGovernor::new(Level::start(t), false));
        }
        let gov = self.governor.as_mut()?;
        if moving {
            let ms = (ctx.input(|i| i.unstable_dt) * 1000.0).clamp(0.0, 100.0);
            if gov.frame(ms).is_some() {
                ctx.request_repaint();
            }
        }
        (Some(gov.tier.tier) != adapter_tier()).then_some(gov.tier.tier)
    }

    /// The tier the frame governor stepped down to, if it did.
    pub fn stepped_down(&self) -> Option<Tier> {
        let gov = self.governor.as_ref()?;
        (Some(gov.tier.tier) != adapter_tier()).then_some(gov.tier.tier)
    }

    /// Whether the frame governor has paused screen-space occlusion (the first
    /// thing it gives up) on an adapter that would start with it.
    pub fn occlusion_paused(&self) -> bool {
        let Some(gov) = self.governor.as_ref() else {
            return false;
        };
        !gov.tier.ssao && adapter_tier().is_some_and(|t| Level::start(t).ssao)
    }

    /// Whether this adapter draws screen-space occlusion at all (discrete
    /// GPUs; the others start without it and never get it).
    pub fn occlusion_available(&self) -> bool {
        adapter_tier().is_some_and(|t| Level::start(t).ssao)
    }

    /// Whether occlusion is drawn now: the switch is on and the governor
    /// still allows it.
    pub(super) fn occlusion_now(&self) -> bool {
        self.state.display.ssao && self.governor.as_ref().is_some_and(|g| g.tier.ssao)
    }

    /// Forgets the governor's step-downs: the next moving frames start again
    /// from the adapter's own tier.
    pub fn reset_quality(&mut self) {
        self.governor = None;
    }
}
