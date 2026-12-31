//! The loading screen's own window (the child process).

use std::io::BufRead;
use std::sync::mpsc;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use eframe::egui;
use eframe::egui_wgpu::{WgpuSetup, wgpu};

use super::place::Saved;
use super::{Message, OVER_FLAG, STARTING, Step, art};

/// The window, in points.
const SIZE: [f32; 2] = [780.0, 440.0];
/// Seconds from "done" until the window closes.
const LEAVE: f64 = 0.25;
/// A start that never reports the end must not leave this on the screen.
const GIVE_UP: f64 = 120.0;

/// Where the bar stands.
struct Bar {
    shown: f32,
    step: Step,
    done_at: Option<f64>,
}

impl Bar {
    /// Eases towards the reached step, then creeps towards the next one.
    fn advance(&mut self, dt: f32) -> f32 {
        let dt = dt.clamp(0.0, 0.1);
        if self.done_at.is_some() {
            self.shown += (1.0 - self.shown) * (dt * 16.0).min(1.0);
        } else if self.shown < self.step.at - 0.005 {
            self.shown += (self.step.at - self.shown) * (dt * 8.0).min(1.0);
        } else {
            self.shown += (self.step.next - self.shown) * (dt * 0.35).min(1.0);
        }
        self.shown
    }
}

struct Splash {
    messages: mpsc::Receiver<Option<Message>>,
    started: Instant,
    bar: Bar,
    /// The main window's place, until the loading screen is over it.
    over: Option<Saved>,
    frames: u32,
}

impl Splash {
    /// First moves onto the main window's screen, then, when that screen's
    /// size and scale are known, to the middle of it.
    fn follow(&mut self, ctx: &egui::Context) {
        let Some(saved) = self.over else { return };
        self.frames += 1;
        let scale = ctx.pixels_per_point();
        let move_to = |pixels: egui::Pos2| {
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(
                (pixels.to_vec2() / scale).to_pos2(),
            ));
        };
        if self.frames == 1 {
            move_to(saved.inside());
        } else if self.frames >= 4 {
            if let Some(monitor) = ctx.input(|i| i.viewport().monitor_size) {
                move_to(saved.centred(SIZE.into(), monitor, scale));
            }
            self.over = None;
        }
    }
}

impl eframe::App for Splash {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let time = self.started.elapsed().as_secs_f64();
        self.follow(&ctx);
        while let Ok(message) = self.messages.try_recv() {
            match message {
                Some(Message::Step(step)) => self.bar.step = step,
                Some(Message::Done) => {
                    self.bar.done_at.get_or_insert(time);
                }
                // The pipe closed without "done": the program is gone.
                None if self.bar.done_at.is_none() => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                None => {}
            }
        }
        if self.bar.done_at.is_some_and(|t| time - t > LEAVE) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        let progress = self.bar.advance(ctx.input(|i| i.stable_dt));
        let text = if self.bar.done_at.is_some() {
            "Ready"
        } else {
            self.bar.step.text
        };
        art::paint(ui.painter(), ui.max_rect(), time as f32, progress, text);
        ctx.request_repaint();
    }

    fn persist_egui_memory(&self) -> bool {
        false
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        art::BACKGROUND.to_normalized_gamma_f32()
    }
}

pub(super) fn run() -> i32 {
    crate::gpu::set_safe_graphics(std::env::args_os().any(|a| a == crate::SAFE_GRAPHICS_FLAG));
    let (send, messages) = mpsc::channel();
    let wake: Arc<OnceLock<egui::Context>> = Arc::default();
    let reader_wake = wake.clone();
    std::thread::spawn(move || {
        let lines = std::io::stdin().lock().lines();
        for line in lines.map_while(Result::ok) {
            if let Some(m) = Message::parse(&line) {
                let _ = send.send(Some(m));
                if m == Message::Done {
                    break;
                }
                if let Some(ctx) = reader_wake.get() {
                    ctx.request_repaint();
                }
            }
        }
        let _ = send.send(None);
        if let Some(ctx) = reader_wake.get() {
            ctx.request_repaint();
        }
        // A window that is covered or minimized may get no more frames, so it
        // cannot be left to close itself.
        std::thread::sleep(Duration::from_secs_f64(LEAVE * 2.0));
        std::process::exit(0);
    });
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs_f64(GIVE_UP));
        std::process::exit(0);
    });

    let mut wgpu_options = crate::gpu::configuration();
    // DirectX 12 only on Windows: the other drivers take seconds to load, and
    // this window has to be there before the main one has found its adapter.
    if cfg!(windows)
        && let WgpuSetup::CreateNew(create) = &mut wgpu_options.wgpu_setup
    {
        create.instance_descriptor.backends = wgpu::Backends::DX12;
    }
    let over =
        std::env::args().find_map(|a| a.strip_prefix(OVER_FLAG).and_then(Saved::from_argument));
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(crate::APP_NAME)
            .with_app_id("kopercad")
            .with_inner_size(SIZE)
            .with_decorations(false)
            .with_resizable(false)
            .with_taskbar(false)
            .with_active(false)
            .with_always_on_top()
            .with_icon(crate::window_icon()),
        renderer: eframe::Renderer::Wgpu,
        wgpu_options,
        centered: true,
        persist_window: false,
        // Nothing is kept; this only stops eframe making a settings folder.
        persistence_path: Some(std::env::temp_dir().join("kopercad-splash.ron")),
        ..Default::default()
    };
    let result = eframe::run_native(
        "KoperCAD loading",
        options,
        Box::new(move |cc| {
            novo_theme::apply_with(
                &cc.egui_ctx,
                novo_theme::ThemeChoice::Dark,
                novo_theme::Density::Standard,
            );
            let _ = wake.set(cc.egui_ctx.clone());
            Ok(Box::new(Splash {
                messages,
                started: Instant::now(),
                bar: Bar {
                    shown: 0.0,
                    step: STARTING,
                    done_at: None,
                },
                over,
                frames: 0,
            }))
        }),
    );
    i32::from(result.is_err())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_creeps_within_a_step_and_fills_when_done() {
        let mut bar = Bar {
            shown: 0.0,
            step: super::super::GRAPHICS,
            done_at: None,
        };
        let mut last = 0.0;
        for _ in 0..6000 {
            let now = bar.advance(1.0 / 60.0);
            assert!(now >= last);
            last = now;
        }
        assert!(last > super::super::GRAPHICS.at && last <= super::super::GRAPHICS.next);
        bar.done_at = Some(100.0);
        for _ in 0..30 {
            last = bar.advance(1.0 / 60.0);
        }
        assert!(last > 0.99);
    }
}
