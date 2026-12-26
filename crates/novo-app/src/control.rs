//! Control mode (`kopercad --control`): lets a test user that cannot hold a
//! mouse, such as an AI assistant, use the real window the way a person does.
//!
//! The app opens its normal window and also listens on a loopback TCP port
//! (127.0.0.1 only, never a network address; no admin rights). Each line in is
//! one JSON request, each line out one JSON reply. Input goes through egui's
//! own input path (pointer, wheel, keys, text), so it behaves like a real
//! mouse and keyboard, on every platform, with no OS-level automation.
//!
//! Requests (`{"id":1,"cmd":"click","x":100,"y":80}`; coordinates are window
//! points, the same units `ui_tree` and `info` report):
//!
//! - `info`: window size, scale, frame count.
//! - `screenshot` `{name?}`: the window as a PNG in the screenshots folder
//!   (`KOPERCAD_CONTROL_SHOTS`); `name` is a bare file name. Replies with the path and size.
//! - `ui_tree`: every labelled widget with role, label, value, state and rect
//!   (egui's AccessKit tree).
//! - `move` `{x,y}`, `click` `{x,y,button?,count?,modifiers?}`,
//!   `down`/`up` `{x?,y?,button?}` (hold a button while looking),
//!   `drag` `{from:[x,y],to:[x,y],button?,steps?}`, `scroll` `{x,y,dx?,dy?,unit?}`
//!   (`unit` "point", the default, pans like a trackpad; "line" and "page" zoom the
//!   canvas like a mouse wheel).
//! - `key` `{keys}`, for example `"Enter"` or `"ctrl+shift+k"`; `text` `{text}`.
//! - `scene`: the open project as data: page symbols, selection, devices,
//!   wires, nets, cabinet layouts.
//! - `dialog_answer` `{path|paths}`: the next native file dialog (open, save
//!   as, folder) gets this answer; `dialogs`: the requests so far. Without an
//!   answer a dialog is cancelled.
//! - `frame_stats` `{frames?, motion?, x?, y?}`: runs `frames` (default 120)
//!   frames while panning (`motion` "pan", the default) or zooming ("zoom")
//!   the page under the pointer, or standing still ("none"), and replies with
//!   how long each took: `pass_ms` (egui layout, drawing and tessellation on
//!   the UI thread) and `period_ms` (start of one frame to the start of the
//!   next, so with the GPU submit and present). Mean, median, 95th percentile
//!   and worst, after 5 warm-up frames.
//! - `watch_popups` `{frames?}`: runs `frames` (default 60) frames with the input
//!   left alone and reports how the popup layers (menus, combo lists, anything
//!   in the foreground order) behaved: `open_first`, `open_last`, `closed`
//!   (frames where a layer vanished), `opened` (layers that appeared after the
//!   first frame) and `moved` (frames where a layer kept its id but changed
//!   position or size) and `reordered` (frames where layers swapped places in the stack). A steady menu reports zeros: the QA step
//!   `expect_popups_stable` fails on anything else.
//! - `open_file` `{path, recover?}`: opens the project at `path` the way a person
//!   does: answers the next file dialog with `path` and starts File > Open
//!   (Ctrl+O). With `recover: true` it runs the command "Recover a damaged
//!   project" from the palette (Ctrl+K) instead, so QA can open damaged fixtures.
//! - `pad` `{axis,value}` / `{button,down}` / `{connect}` / `{centre:true}`: moves the fake
//!   gamepad that the Controller card reads under `--control` instead of hardware (stick or
//!   trigger value, button, plug in or pull out, everything back to rest).
//! - `wait` `{frames?}`, `resize` `{w,h}`, `quit`.
//!
//! Every input command ends with a few settle frames before it replies, so a
//! screenshot right after reflects the result.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};

use eframe::egui::{
    self, Context, Event, FullOutput, Modifiers, PointerButton, Pos2, RawInput, ViewportCommand,
    accesskit,
};
use serde_json::{Value, json};

/// Frames run after an input before the reply, for animations and layout to settle.
const SETTLE_FRAMES: u32 = 4;

static SCENE_WANTED: AtomicBool = AtomicBool::new(false);
static SCENE: Mutex<Option<Value>> = Mutex::new(None);

/// True while a `scene` request waits; the app answers with [`publish_scene`].
pub fn scene_wanted() -> bool {
    SCENE_WANTED.load(Ordering::Relaxed)
}

pub fn publish_scene(scene: Value) {
    if let Ok(mut s) = SCENE.lock() {
        *s = Some(scene);
    }
    SCENE_WANTED.store(false, Ordering::Relaxed);
}

/// Whether `--control` was given, and on which port (0 picks a free one).
pub fn requested_port() -> Option<u16> {
    std::env::args().find_map(|a| {
        if a == "--control" {
            Some(0)
        } else {
            a.strip_prefix("--control=")?.parse().ok()
        }
    })
}

/// True when the app runs under the test harness and should show still
/// pictures: ambient animation (spinning fans, flowing air, the drill) would
/// make screenshots differ run to run. `KOPERCAD_MOTION=1` keeps it on to
/// test the motion itself.
pub fn still_pictures() -> bool {
    static STILL: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *STILL
        .get_or_init(|| requested_port().is_some() && std::env::var_os("KOPERCAD_MOTION").is_none())
}

/// `KOPERCAD_FIXED_CLOCK=<frames per second>` (control mode only): the app's
/// clock advances exactly one frame's worth of time per frame, whatever the
/// frame really took, so a capture of the flowing air has even steps between
/// pictures even on a slow software renderer. Used with `KOPERCAD_MOTION=1`.
pub fn fixed_clock_fps() -> Option<f64> {
    static FPS: std::sync::OnceLock<Option<f64>> = std::sync::OnceLock::new();
    *FPS.get_or_init(|| {
        requested_port()?;
        std::env::var("KOPERCAD_FIXED_CLOCK")
            .ok()?
            .parse::<f64>()
            .ok()
            .filter(|f| f.is_finite() && *f >= 1.0 && *f <= 1000.0)
    })
}

/// `KOPERCAD_MOTION=hold` freezes one-shot cues (the drill cue) at their
/// strongest moment, so a test picture shows them at a fixed age.
pub fn hold_cues() -> bool {
    static HOLD: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *HOLD.get_or_init(|| std::env::var("KOPERCAD_MOTION").is_ok_and(|v| v == "hold"))
}

/// True for the flags this module reads, so the startup-file lookup skips them.
pub fn is_control_arg(arg: &std::ffi::OsStr) -> bool {
    arg.to_str().is_some_and(|a| a.starts_with("--control"))
}

/// Starts the listener and registers the plugin on `ctx`.
pub fn install(ctx: &Context, port: u16) {
    let listener = match TcpListener::bind(("127.0.0.1", port)) {
        Ok(l) => l,
        Err(e) => {
            log::error!("control mode: cannot listen: {e}");
            return;
        }
    };
    let bound = listener.local_addr().map(|a| a.port()).unwrap_or(port);
    let token = new_token();
    println!("KOPERCAD_CONTROL_PORT={bound}");
    println!("KOPERCAD_CONTROL_TOKEN={token}");
    log::info!("control mode: listening on 127.0.0.1:{bound}");
    if let Some(file) = std::env::var_os("KOPERCAD_CONTROL_PORT_FILE") {
        // Port on the first line, token on the second; the file is the client's way in.
        let _ = std::fs::write(file, format!("{bound}\n{token}\n"));
    }
    let (tx, rx) = channel::<Request>();
    let wake = ctx.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            // One thread per connection, so a silent client cannot block the next one.
            // Commands still run one at a time: the UI thread takes them in turn.
            let (tx, wake, token) = (tx.clone(), wake.clone(), token.clone());
            std::thread::spawn(move || serve(stream, &token, &tx, &wake));
        }
    });
    crate::dialogs::enable_harness();
    ctx.enable_accesskit();
    ctx.add_plugin(Control::with_rx(rx));
}

/// 128 random bits from the operating system's entropy (every `RandomState`
/// is keyed by it), as hex.
fn new_token() -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    (0..2)
        .map(|_| format!("{:016x}", RandomState::new().build_hasher().finish()))
        .collect()
}

/// The first line of a connection must be `{"cmd":"hello","token":...}` with the
/// right token. Anything else (an HTTP request line, other JSON, silence) closes
/// the connection, so a web page cannot talk to the port.
fn handshake(reader: &mut impl BufRead, token: &str) -> bool {
    use std::io::Read;
    let mut line = String::new();
    if reader.take(4096).read_line(&mut line).is_err() {
        return false;
    }
    let Ok(v) = serde_json::from_str::<Value>(line.trim()) else {
        return false;
    };
    v.get("cmd").and_then(Value::as_str) == Some("hello")
        && v.get("token")
            .and_then(Value::as_str)
            .is_some_and(|t| t.len() == token.len() && t == token)
}

/// Where screenshots may be written: the folder the test user set up, else a
/// folder of our own in the temp folder.
fn shots_dir() -> PathBuf {
    std::env::var_os("KOPERCAD_CONTROL_SHOTS").map_or_else(
        || std::env::temp_dir().join("kopercad-control-shots"),
        PathBuf::from,
    )
}

/// A screenshot file name from the client: a bare name, no folders.
fn shot_file_name(name: &str) -> Result<String, String> {
    let ok = !name.is_empty()
        && name.len() <= 100
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        && !name.starts_with('.');
    if ok {
        Ok(name.to_owned())
    } else {
        Err("screenshot name must be a bare file name (letters, digits, - _ .)".into())
    }
}

/// Reads lines from one client, hands each to the UI thread, writes the reply.
fn serve(stream: TcpStream, token: &str, tx: &Sender<Request>, wake: &Context) {
    let Ok(mut out) = stream.try_clone() else {
        return;
    };
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(5)));
    let mut reader = BufReader::new(stream);
    if !handshake(&mut reader, token) {
        return;
    }
    // Authenticated: a quiet client is fine from here on.
    let _ = reader.get_ref().set_read_timeout(None);
    if writeln!(out, "{}", json!({"ok": true})).is_err() {
        return;
    }
    for line in reader.lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let (reply_tx, reply_rx) = channel();
        let body: Result<Value, _> = serde_json::from_str(&line);
        let reply = match body {
            Err(e) => json!({"ok": false, "error": format!("not JSON: {e}")}),
            Ok(body) => {
                if tx
                    .send(Request {
                        body: body.clone(),
                        reply: reply_tx,
                    })
                    .is_err()
                {
                    break;
                }
                wake.request_repaint();
                let mut r = reply_rx
                    .recv()
                    .unwrap_or_else(|_| json!({"ok": false, "error": "the app closed"}));
                if let (Some(id), Some(obj)) = (body.get("id"), r.as_object_mut()) {
                    obj.insert("id".into(), id.clone());
                }
                r
            }
        };
        if writeln!(out, "{reply}").is_err() {
            break;
        }
    }
}

/// Where the lesson card's own Next button was drawn while its step showed a fresh tick. Read
/// by the `card_tick` command so a QA walk can click it as a learner does.
#[derive(Clone, Copy)]
pub(crate) struct CardTick {
    since: std::time::Instant,
    pub(crate) next: egui::Pos2,
    pass: u64,
}

impl CardTick {
    fn id() -> egui::Id {
        egui::Id::new("control_card_tick")
    }

    pub(crate) fn report(ctx: &egui::Context, since: std::time::Instant, next: egui::Pos2) {
        let tick = Self {
            since,
            next,
            pass: ctx.cumulative_pass_nr(),
        };
        ctx.data_mut(|d| d.insert_temp(Self::id(), tick));
    }

    /// The report of the last frame or two; an older one means the card is gone or folded.
    pub(crate) fn read(ctx: &egui::Context) -> Option<Self> {
        let now = ctx.cumulative_pass_nr();
        ctx.data(|d| d.get_temp::<Self>(Self::id()))
            .filter(|t| now.saturating_sub(t.pass) <= 2)
    }
}

struct Request {
    body: Value,
    reply: Sender<Value>,
}

enum Step {
    Events(Vec<Event>),
    Idle(u32),
    Shot(PathBuf, bool),
    Tree(bool),
    Scene(bool),
    CardTick,
    Resize(f32, f32),
    Measure(Box<Measure>),
    Watch(Box<Watch>),
    Quit,
    Done(Value),
}

/// Frames in a `frame_stats` run that are not counted (first paint, uploads).
const WARM_UP: u32 = 5;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Motion {
    Pan,
    Zoom,
    None,
}

/// A `frame_stats` run in progress.
struct Measure {
    frames: u32,
    motion: Motion,
    at: Pos2,
    tick: u32,
    last_start: Option<std::time::Instant>,
    periods: Vec<f64>,
    passes: Vec<f64>,
}

/// A `watch_popups` run in progress: the foreground layers seen last frame.
struct Watch {
    frames: u32,
    tick: u32,
    last: Option<Vec<(egui::LayerId, egui::Rect)>>,
    open_first: usize,
    open_last: usize,
    closed: u32,
    opened: u32,
    moved: u32,
    reordered: u32,
}

/// The foreground layers (popups, menus) and where they are now.
fn popup_layers(ctx: &Context) -> Vec<(egui::LayerId, egui::Rect)> {
    ctx.memory(|m| {
        let v: Vec<_> = m
            .layer_ids()
            .filter(|l| l.order == egui::Order::Foreground)
            .filter_map(|l| m.area_rect(l.id).map(|r| (l, r)))
            .collect();
        v
    })
}

/// Mean, median, 95th percentile and worst of `v`, in the unit it holds.
fn spread(v: &[f64]) -> Value {
    if v.is_empty() {
        return json!({});
    }
    let mut sorted = v.to_vec();
    sorted.sort_by(f64::total_cmp);
    let at = |q: f64| sorted[((sorted.len() - 1) as f64 * q).round() as usize];
    let mean = v.iter().sum::<f64>() / v.len() as f64;
    json!({"mean": mean, "median": at(0.5), "p95": at(0.95), "max": at(1.0)})
}

struct Active {
    steps: VecDeque<Step>,
    reply: Sender<Value>,
    result: Value,
}

#[derive(Default)]
struct Control {
    rx: Mutex<Option<Receiver<Request>>>,
    active: Option<Active>,
    frame: u64,
    pointer: Pos2,
    tree: Option<accesskit::TreeUpdate>,
    want_tree: bool,
    size: [f32; 2],
    ppp: f32,
    focused_sent: bool,
    /// When the egui pass of this frame began, and how long the last one took.
    pass_start: Option<std::time::Instant>,
    last_pass: Option<f64>,
    /// The display scale the zoom factor was last set for.
    scaled_for: Option<f32>,
}

/// The zoom factor that gives one pixel per point on a display of scale `native`.
fn unit_zoom(native: f32) -> f32 {
    if native.is_finite() && native > 0.0 {
        1.0 / native
    } else {
        1.0
    }
}

impl Control {
    fn with_rx(rx: Receiver<Request>) -> Self {
        Self {
            rx: Mutex::new(Some(rx)),
            ..Self::default()
        }
    }
}

impl egui::Plugin for Control {
    fn debug_name(&self) -> &'static str {
        "kopercad-control"
    }

    fn input_hook(&mut self, ctx: &Context, input: &mut RawInput) {
        self.frame += 1;
        self.pass_start = Some(std::time::Instant::now());
        // Test pictures have the size the scenario asks for on any screen: draw at
        // one pixel per point, whatever scaling the display is set to. Applied once
        // per display scale, so a scenario can still zoom the interface itself.
        if let Some(native) = ctx.native_pixels_per_point()
            && self.scaled_for != Some(native)
        {
            self.scaled_for = Some(native);
            ctx.set_zoom_factor(unit_zoom(native));
        }
        self.ppp = ctx.pixels_per_point();
        let r = input.screen_rect.unwrap_or(ctx.content_rect());
        self.size = [r.width(), r.height()];
        // A window under a bare X server may never be "focused"; the test user is.
        input.focused = true;
        if !self.focused_sent {
            self.focused_sent = true;
            input.events.push(Event::WindowFocused(true));
        }
        loop {
            if self.active.is_none() {
                let next = self
                    .rx
                    .lock()
                    .ok()
                    .and_then(|g| g.as_ref()?.try_recv().ok());
                let Some(req) = next else { return };
                let (steps, result) = self.plan(&req.body);
                self.active = Some(Active {
                    steps,
                    reply: req.reply,
                    result,
                });
            }
            let Some(active) = self.active.as_mut() else {
                return;
            };
            let Some(step) = active.steps.pop_front() else {
                self.active = None;
                continue;
            };
            match step {
                Step::Events(ev) => {
                    input.events.extend(ev);
                    ctx.request_repaint();
                    return;
                }
                Step::Idle(n) => {
                    if n > 1 {
                        active.steps.push_front(Step::Idle(n - 1));
                    }
                    ctx.request_repaint();
                    return;
                }
                Step::Shot(path, sent) => {
                    let shot = input.events.iter().find_map(|e| match e {
                        Event::Screenshot { image, .. } => Some(image.clone()),
                        _ => None,
                    });
                    match shot {
                        Some(img) => {
                            let res = save_png(&path, &img);
                            match res {
                                Ok(()) => {
                                    active.result["path"] = json!(path.display().to_string());
                                    active.result["pixels"] = json!([img.size[0], img.size[1]]);
                                }
                                Err(e) => {
                                    active.result = json!({"ok": false, "error": e});
                                }
                            }
                            continue;
                        }
                        None => {
                            if !sent {
                                ctx.send_viewport_cmd(ViewportCommand::Screenshot(
                                    egui::UserData::default(),
                                ));
                            }
                            active.steps.push_front(Step::Shot(path, true));
                            ctx.request_repaint();
                            return;
                        }
                    }
                }
                Step::Tree(asked) => {
                    if !asked {
                        self.want_tree = true;
                        self.tree = None;
                        active.steps.push_front(Step::Tree(true));
                        ctx.request_repaint();
                        return;
                    }
                    if let Some(update) = self.tree.take() {
                        active.result["nodes"] = tree_json(&update);
                        continue;
                    }
                    active.steps.push_front(Step::Tree(true));
                    ctx.request_repaint();
                    return;
                }
                Step::Scene(asked) => {
                    if !asked {
                        if let Ok(mut s) = SCENE.lock() {
                            *s = None;
                        }
                        SCENE_WANTED.store(true, Ordering::Relaxed);
                    } else if let Some(scene) = SCENE.lock().ok().and_then(|mut s| s.take()) {
                        active.result["scene"] = scene;
                        continue;
                    }
                    active.steps.push_front(Step::Scene(true));
                    ctx.request_repaint();
                    return;
                }
                Step::CardTick => {
                    if let Some(at) = ctx.pointer_latest_pos() {
                        active.result["from_x"] = json!(at.x);
                        active.result["from_y"] = json!(at.y);
                    }
                    if let Some(tick) = CardTick::read(ctx) {
                        active.result["tick_ms"] = json!(tick.since.elapsed().as_millis() as u64);
                        active.result["x"] = json!(tick.next.x);
                        active.result["y"] = json!(tick.next.y);
                    }
                }
                Step::Measure(mut m) => {
                    let now = std::time::Instant::now();
                    if let (Some(last), true) = (m.last_start, m.tick > WARM_UP) {
                        m.periods.push((now - last).as_secs_f64() * 1000.0);
                        if let Some(pass) = self.last_pass.take() {
                            m.passes.push(pass);
                        }
                    }
                    self.last_pass = None;
                    m.last_start = Some(now);
                    if m.tick >= m.frames + WARM_UP {
                        active.result["frame_stats"] = json!({
                            "frames": m.periods.len(),
                            "motion": match m.motion {
                                Motion::Pan => "pan",
                                Motion::Zoom => "zoom",
                                Motion::None => "none",
                            },
                            "pass_ms": spread(&m.passes),
                            "period_ms": spread(&m.periods),
                        });
                        continue;
                    }
                    // Alternate direction so the page stays in view.
                    let sign = if (m.tick / 20) % 2 == 0 { 1.0 } else { -1.0 };
                    let wheel = match m.motion {
                        Motion::Pan => Some((
                            egui::MouseWheelUnit::Point,
                            egui::vec2(6.0 * sign, 4.0 * sign),
                        )),
                        Motion::Zoom => {
                            Some((egui::MouseWheelUnit::Line, egui::vec2(0.0, 0.25 * sign)))
                        }
                        Motion::None => None,
                    };
                    input.events.push(Event::PointerMoved(m.at));
                    if let Some((unit, delta)) = wheel {
                        input.events.push(Event::MouseWheel {
                            unit,
                            delta,
                            phase: egui::TouchPhase::Move,
                            modifiers: Modifiers::NONE,
                        });
                    }
                    m.tick += 1;
                    active.steps.push_front(Step::Measure(m));
                    ctx.request_repaint();
                    return;
                }
                Step::Watch(mut w) => {
                    let now = popup_layers(ctx);
                    if w.tick == 0 {
                        w.open_first = if egui::Popup::is_any_open(ctx) {
                            now.len().max(1)
                        } else {
                            0
                        };
                    }
                    if let Some(last) = &w.last {
                        if last.iter().any(|(l, _)| !now.iter().any(|(n, _)| n == l)) {
                            w.closed += 1;
                        }
                        if now.iter().any(|(n, _)| !last.iter().any(|(l, _)| l == n)) {
                            w.opened += 1;
                        }
                        let shifted = now.iter().any(|(n, r)| {
                            last.iter().any(|(l, lr)| {
                                l == n
                                    && ((lr.min - r.min).abs().max_elem() > 0.5
                                        || (lr.size() - r.size()).abs().max_elem() > 0.5)
                            })
                        });
                        if shifted {
                            w.moved += 1;
                        }
                        // The layers both frames have, bottom to top: a window that
                        // jumps over an open menu changes this order.
                        let a: Vec<_> = last
                            .iter()
                            .map(|(l, _)| l)
                            .filter(|l| now.iter().any(|(n, _)| n == *l))
                            .collect();
                        let b: Vec<_> = now
                            .iter()
                            .map(|(l, _)| l)
                            .filter(|l| last.iter().any(|(n, _)| n == *l))
                            .collect();
                        if a != b {
                            w.reordered += 1;
                        }
                    }
                    w.open_last = now.len();
                    w.last = Some(now);
                    if w.tick >= w.frames {
                        active.result["watch_popups"] = json!({
                            "frames": w.frames,
                            "open_first": w.open_first,
                            "open_last": w.open_last,
                            "closed": w.closed,
                            "opened": w.opened,
                            "moved": w.moved,
                            "reordered": w.reordered,
                        });
                        continue;
                    }
                    w.tick += 1;
                    active.steps.push_front(Step::Watch(w));
                    ctx.request_repaint();
                    return;
                }
                Step::Resize(w, h) => {
                    ctx.send_viewport_cmd(ViewportCommand::InnerSize(egui::vec2(w, h)));
                    ctx.request_repaint();
                    return;
                }
                Step::Quit => {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                    continue;
                }
                Step::Done(extra) => {
                    let mut result = std::mem::take(&mut active.result);
                    if let (Some(o), Some(e)) = (result.as_object_mut(), extra.as_object()) {
                        for (k, v) in e {
                            o.insert(k.clone(), v.clone());
                        }
                    }
                    if result.get("ok").is_none() {
                        result["ok"] = json!(true);
                    }
                    result["frame"] = json!(self.frame);
                    result["size"] = json!(self.size);
                    result["pixels_per_point"] = json!(self.ppp);
                    let _ = active.reply.send(result);
                    self.active = None;
                    continue;
                }
            }
        }
    }

    fn output_hook(&mut self, _ctx: &Context, output: &mut FullOutput) {
        if let Some(start) = self.pass_start.take() {
            self.last_pass = Some(start.elapsed().as_secs_f64() * 1000.0);
        }
        if self.want_tree
            && let Some(update) = output.platform_output.accesskit_update.clone()
        {
            self.tree = Some(update);
            self.want_tree = false;
        }
    }
}

impl Control {
    /// Turns a request into steps. The returned value starts the reply.
    fn plan(&mut self, req: &Value) -> (VecDeque<Step>, Value) {
        let cmd = req.get("cmd").and_then(Value::as_str).unwrap_or("");
        let num = |k: &str| req.get(k).and_then(Value::as_f64).map(|v| v as f32);
        let pos = |v: Option<&Value>| -> Option<Pos2> {
            let a = v?.as_array()?;
            Some(Pos2::new(
                a.first()?.as_f64()? as f32,
                a.get(1)?.as_f64()? as f32,
            ))
        };
        let at = |this: &Self| match (num("x"), num("y")) {
            (Some(x), Some(y)) => Pos2::new(x, y),
            _ => this.pointer,
        };
        let mods = parse_modifiers(req.get("modifiers"));
        let button = match req.get("button").and_then(Value::as_str) {
            Some("right") => PointerButton::Secondary,
            Some("middle") => PointerButton::Middle,
            _ => PointerButton::Primary,
        };
        let mut steps = VecDeque::new();
        let fail = |msg: String| {
            (
                VecDeque::from([Step::Done(json!({}))]),
                json!({"ok": false, "error": msg}),
            )
        };
        match cmd {
            "info" | "wait" => {
                let frames = num("frames").map_or(SETTLE_FRAMES, |f| f.clamp(1.0, 600.0) as u32);
                steps.push_back(Step::Idle(frames));
            }
            "screenshot" => {
                let name = req
                    .get("name")
                    .and_then(Value::as_str)
                    .map_or_else(|| Ok(format!("shot-{}.png", self.frame)), shot_file_name);
                let path = match name {
                    Ok(n) => shots_dir().join(n),
                    Err(e) => return fail(e),
                };
                steps.push_back(Step::Idle(1));
                steps.push_back(Step::Shot(path, false));
            }
            "ui_tree" => {
                steps.push_back(Step::Tree(false));
            }
            "scene" => {
                steps.push_back(Step::Scene(false));
            }
            "card_tick" => {
                // Read only: where the lesson card's Next is while its step shows a fresh tick.
                steps.push_back(Step::Idle(1));
                steps.push_back(Step::CardTick);
            }
            "pad" => {
                // The fake gamepad the app reads under --control (no hardware needed).
                let hand = crate::app::control_pad();
                if let (Some(axis), Some(v)) = (
                    req.get("axis").and_then(Value::as_str),
                    req.get("value").and_then(Value::as_f64),
                ) {
                    hand.set_axis(axis, v);
                } else if let (Some(button), Some(down)) = (
                    req.get("button").and_then(Value::as_str),
                    req.get("down").and_then(Value::as_bool),
                ) {
                    hand.set_button(button, down);
                } else if let Some(on) = req.get("connect").and_then(Value::as_bool) {
                    hand.connect(on);
                } else if req.get("centre").and_then(Value::as_bool) == Some(true) {
                    hand.centre();
                } else {
                    return fail("pad needs axis+value, button+down, connect or centre".into());
                }
                steps.push_back(Step::Idle(SETTLE_FRAMES));
            }
            "dialog_answer" => {
                // The next native file dialog takes this path (or these paths).
                let mut paths: Vec<PathBuf> = Vec::new();
                if let Some(p) = req.get("path").and_then(Value::as_str) {
                    paths.push(p.into());
                }
                for p in req
                    .get("paths")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    if let Some(p) = p.as_str() {
                        paths.push(p.into());
                    }
                }
                crate::dialogs::queue_answer(paths);
            }
            "open_file" => {
                let Some(path) = req.get("path").and_then(Value::as_str) else {
                    return fail("open_file needs path".into());
                };
                crate::dialogs::queue_answer(vec![path.into()]);
                let recover = req.get("recover").and_then(Value::as_bool) == Some(true);
                let key = |key: egui::Key, m: Modifiers| {
                    [true, false].map(|pressed| {
                        Step::Events(vec![Event::Key {
                            key,
                            physical_key: Some(key),
                            pressed,
                            repeat: false,
                            modifiers: m,
                        }])
                    })
                };
                if recover {
                    steps.extend(key(egui::Key::K, Modifiers::COMMAND));
                    steps.push_back(Step::Idle(2));
                    steps.push_back(Step::Events(vec![Event::Text(
                        "Recover a damaged project".into(),
                    )]));
                    steps.push_back(Step::Idle(2));
                    steps.extend(key(egui::Key::Enter, Modifiers::NONE));
                } else {
                    steps.extend(key(egui::Key::O, Modifiers::COMMAND));
                }
                steps.push_back(Step::Idle(SETTLE_FRAMES));
            }
            "dialogs" => {
                let (log, waiting) = crate::dialogs::take_log();
                steps.push_back(Step::Done(
                    json!({"requests": log, "answers_waiting": waiting}),
                ));
            }
            "move" => {
                let p = at(self);
                self.pointer = p;
                steps.push_back(Step::Events(vec![Event::PointerMoved(p)]));
                steps.push_back(Step::Idle(SETTLE_FRAMES));
            }
            "click" => {
                let p = at(self);
                self.pointer = p;
                let count = num("count").map_or(1, |c| c.clamp(1.0, 3.0) as u32);
                // Hover first so the widget under the pointer is known, then press and release.
                steps.push_back(Step::Events(vec![Event::PointerMoved(p)]));
                steps.push_back(Step::Idle(1));
                // Held keys reach the app the way a window reports them.
                if mods != Modifiers::NONE {
                    steps.push_back(Step::Events(vec![Event::ModifiersChanged(mods)]));
                }
                for _ in 0..count {
                    steps.push_back(Step::Events(vec![Event::PointerButton {
                        pos: p,
                        button,
                        pressed: true,
                        modifiers: mods,
                    }]));
                    steps.push_back(Step::Events(vec![Event::PointerButton {
                        pos: p,
                        button,
                        pressed: false,
                        modifiers: mods,
                    }]));
                }
                if mods != Modifiers::NONE {
                    steps.push_back(Step::Events(vec![Event::ModifiersChanged(Modifiers::NONE)]));
                }
                steps.push_back(Step::Idle(SETTLE_FRAMES));
            }
            "click_type" => {
                // The click and the first characters in ONE input batch, as a fast typist or a
                // robot sends them: the box the click focuses must still get the first character.
                let Some(t) = req.get("text").and_then(Value::as_str) else {
                    return fail("click_type needs text".into());
                };
                let p = at(self);
                self.pointer = p;
                steps.push_back(Step::Events(vec![Event::PointerMoved(p)]));
                steps.push_back(Step::Idle(1));
                let mut batch = vec![
                    Event::PointerButton {
                        pos: p,
                        button,
                        pressed: true,
                        modifiers: mods,
                    },
                    Event::PointerButton {
                        pos: p,
                        button,
                        pressed: false,
                        modifiers: mods,
                    },
                ];
                batch.extend(t.chars().map(|c| Event::Text(c.to_string())));
                steps.push_back(Step::Events(batch));
                steps.push_back(Step::Idle(SETTLE_FRAMES));
            }
            "down" | "up" => {
                // Press or release and leave it, to hold a pushbutton while looking.
                let p = at(self);
                self.pointer = p;
                steps.push_back(Step::Events(vec![Event::PointerMoved(p)]));
                steps.push_back(Step::Idle(1));
                steps.push_back(Step::Events(vec![Event::PointerButton {
                    pos: p,
                    button,
                    pressed: cmd == "down",
                    modifiers: mods,
                }]));
                steps.push_back(Step::Idle(SETTLE_FRAMES));
            }
            "drag" => {
                let (Some(from), Some(to)) = (pos(req.get("from")), pos(req.get("to"))) else {
                    return fail("drag needs from:[x,y] and to:[x,y]".into());
                };
                let n = num("steps").map_or(12, |s| s.clamp(2.0, 200.0) as u32);
                steps.push_back(Step::Events(vec![Event::PointerMoved(from)]));
                steps.push_back(Step::Idle(1));
                if mods != Modifiers::NONE {
                    steps.push_back(Step::Events(vec![Event::ModifiersChanged(mods)]));
                }
                steps.push_back(Step::Events(vec![Event::PointerButton {
                    pos: from,
                    button,
                    pressed: true,
                    modifiers: mods,
                }]));
                for i in 1..=n {
                    let p = from + (to - from) * (i as f32 / n as f32);
                    steps.push_back(Step::Events(vec![Event::PointerMoved(p)]));
                }
                steps.push_back(Step::Events(vec![Event::PointerButton {
                    pos: to,
                    button,
                    pressed: false,
                    modifiers: mods,
                }]));
                self.pointer = to;
                if mods != Modifiers::NONE {
                    steps.push_back(Step::Events(vec![Event::ModifiersChanged(Modifiers::NONE)]));
                }
                steps.push_back(Step::Idle(SETTLE_FRAMES));
            }
            "frame_stats" => {
                let p = match (num("x"), num("y")) {
                    (Some(x), Some(y)) => Pos2::new(x, y),
                    _ => Pos2::new(self.size[0] * 0.5, self.size[1] * 0.5),
                };
                let motion = match req.get("motion").and_then(Value::as_str) {
                    Some("zoom") => Motion::Zoom,
                    Some("none") => Motion::None,
                    _ => Motion::Pan,
                };
                let frames = req
                    .get("frames")
                    .and_then(Value::as_f64)
                    .map_or(120, |n| n.clamp(10.0, 2000.0) as u32);
                steps.push_back(Step::Measure(Box::new(Measure {
                    frames,
                    motion,
                    at: p,
                    tick: 0,
                    last_start: None,
                    periods: Vec::new(),
                    passes: Vec::new(),
                })));
            }
            "watch_popups" => {
                let frames = req
                    .get("frames")
                    .and_then(Value::as_f64)
                    .map_or(60, |n| n.clamp(5.0, 1000.0) as u32);
                steps.push_back(Step::Watch(Box::new(Watch {
                    frames,
                    tick: 0,
                    last: None,
                    open_first: 0,
                    open_last: 0,
                    closed: 0,
                    opened: 0,
                    moved: 0,
                    reordered: 0,
                })));
            }
            "scroll" => {
                let p = at(self);
                self.pointer = p;
                steps.push_back(Step::Events(vec![Event::PointerMoved(p)]));
                steps.push_back(Step::Idle(1));
                // A real wheel reports lines (zoom on the canvas); a trackpad reports points (pan).
                let unit = match req.get("unit").and_then(Value::as_str) {
                    Some("line") => egui::MouseWheelUnit::Line,
                    Some("page") => egui::MouseWheelUnit::Page,
                    _ => egui::MouseWheelUnit::Point,
                };
                steps.push_back(Step::Events(vec![Event::MouseWheel {
                    unit,
                    delta: egui::vec2(num("dx").unwrap_or(0.0), num("dy").unwrap_or(0.0)),
                    phase: egui::TouchPhase::Move,
                    modifiers: mods,
                }]));
                steps.push_back(Step::Idle(SETTLE_FRAMES));
            }
            "key" => {
                let Some(spec) = req.get("keys").and_then(Value::as_str) else {
                    return fail("key needs keys, for example \"ctrl+s\" or \"Enter\"".into());
                };
                // Several chords may be given, separated by spaces.
                for chord in spec.split_whitespace() {
                    match parse_chord(chord) {
                        Some((key, m)) => {
                            // `phase` down or up holds or releases the key instead of a tap.
                            let phases: &[bool] = match req.get("phase").and_then(Value::as_str) {
                                Some("down") => &[true],
                                Some("up") => &[false],
                                _ => &[true, false],
                            };
                            // A held key keeps its modifiers down (`key_down shift+up` is Shift held
                            // with Up), as a real keyboard reports them: apps that read the held
                            // modifiers (not the key event) see them; `key_up` lets them go.
                            if req.get("phase").and_then(Value::as_str) == Some("down") {
                                steps.push_back(Step::Events(vec![Event::ModifiersChanged(m)]));
                            }
                            for &pressed in phases {
                                steps.push_back(Step::Events(vec![Event::Key {
                                    key,
                                    physical_key: Some(key),
                                    pressed,
                                    repeat: false,
                                    modifiers: m,
                                }]));
                            }
                            if req.get("phase").and_then(Value::as_str) == Some("up") {
                                steps.push_back(Step::Events(vec![Event::ModifiersChanged(
                                    Modifiers::NONE,
                                )]));
                            }
                        }
                        None => return fail(format!("unknown key `{chord}`")),
                    }
                }
                steps.push_back(Step::Idle(SETTLE_FRAMES));
            }
            "text" => {
                let Some(t) = req.get("text").and_then(Value::as_str) else {
                    return fail("text needs text".into());
                };
                steps.push_back(Step::Events(vec![Event::Text(t.to_owned())]));
                steps.push_back(Step::Idle(SETTLE_FRAMES));
            }
            "resize" => {
                let (Some(w), Some(h)) = (num("w"), num("h")) else {
                    return fail("resize needs w and h".into());
                };
                // A window can neither be nothing nor bigger than any screen.
                steps.push_back(Step::Resize(w.clamp(320.0, 8192.0), h.clamp(240.0, 8192.0)));
                steps.push_back(Step::Idle(SETTLE_FRAMES + 2));
            }
            "quit" => steps.push_back(Step::Quit),
            other => return fail(format!("unknown command `{other}`")),
        }
        steps.push_back(Step::Done(json!({})));
        (steps, json!({}))
    }
}

fn save_png(path: &std::path::Path, img: &egui::ColorImage) -> Result<(), String> {
    let mut rgba = Vec::with_capacity(img.pixels.len() * 4);
    for p in &img.pixels {
        rgba.extend_from_slice(&[p.r(), p.g(), p.b(), 255]);
    }
    let buf = image::RgbaImage::from_raw(img.size[0] as u32, img.size[1] as u32, rgba)
        .ok_or("bad screenshot size")?;
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    buf.save(path).map_err(|e| e.to_string())
}

fn parse_modifiers(v: Option<&Value>) -> Modifiers {
    let mut m = Modifiers::NONE;
    for name in v.and_then(Value::as_array).into_iter().flatten() {
        apply_modifier(&mut m, name.as_str().unwrap_or(""));
    }
    m
}

fn apply_modifier(m: &mut Modifiers, name: &str) -> bool {
    match name.to_ascii_lowercase().as_str() {
        "ctrl" | "control" => {
            m.ctrl = true;
            m.command = true;
        }
        "shift" => m.shift = true,
        "alt" => m.alt = true,
        _ => return false,
    }
    true
}

/// `"ctrl+shift+k"`, `"Enter"`, `"F2"`, `"+"` (a lone plus is the Plus key).
fn parse_chord(chord: &str) -> Option<(egui::Key, Modifiers)> {
    let mut m = Modifiers::NONE;
    let mut parts: Vec<&str> = chord.split('+').collect();
    if chord.ends_with('+') {
        parts.pop();
        parts.pop();
        parts.push("+");
    }
    let key = parts.pop()?;
    for p in parts {
        if !apply_modifier(&mut m, p) {
            return None;
        }
    }
    let key = egui::Key::from_name(key).or_else(|| {
        let mut chars = key.chars();
        let first = chars.next()?;
        let cap: String = first.to_uppercase().chain(chars).collect();
        egui::Key::from_name(&cap)
    })?;
    Some((key, m))
}

fn tree_json(update: &accesskit::TreeUpdate) -> Value {
    use accesskit::{Role, Toggled};
    let nodes: std::collections::HashMap<_, _> = update.nodes.iter().cloned().collect();
    let mut out = Vec::new();
    let root = update.tree.as_ref().map(|t| t.root);
    let mut stack: Vec<(accesskit::NodeId, usize)> = root.into_iter().map(|r| (r, 0)).collect();
    while let Some((id, depth)) = stack.pop() {
        let Some(node) = nodes.get(&id) else { continue };
        let label = node.label().or_else(|| node.value()).unwrap_or("");
        let role = node.role();
        let interesting = (!label.is_empty() && role != Role::TextRun)
            || !matches!(
                role,
                Role::GenericContainer | Role::Window | Role::Unknown | Role::Label | Role::TextRun
            );
        if interesting && let Some(b) = node.bounds() {
            let mut n = json!({
                "role": format!("{role:?}"),
                "label": label,
                "rect": [b.x0.round(), b.y0.round(), b.x1.round(), b.y1.round()],
            });
            if let Some(v) = node.value().filter(|v| *v != label) {
                n["value"] = json!(v);
            }
            if node.is_disabled() {
                n["disabled"] = json!(true);
            }
            match node.toggled() {
                Some(Toggled::True) => n["checked"] = json!(true),
                Some(Toggled::False) => n["checked"] = json!(false),
                _ => {}
            }
            out.push(n);
        }
        for child in node.children().iter().rev() {
            stack.push((*child, depth + 1));
        }
    }
    Value::Array(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pictures_are_drawn_at_one_pixel_per_point() {
        let ctx = Context::default();
        let mut control = Control::default();
        let mut input = RawInput::default();
        input
            .viewports
            .entry(input.viewport_id)
            .or_default()
            .native_pixels_per_point = Some(1.5);
        for _ in 0..3 {
            let mut next = input.clone();
            ctx.run_ui(next.clone(), |_| {}).textures_delta.clear();
            egui::Plugin::input_hook(&mut control, &ctx, &mut next);
        }
        ctx.run_ui(input, |_| {}).textures_delta.clear();
        assert!((ctx.pixels_per_point() - 1.0).abs() < 0.001);
        assert_eq!(unit_zoom(0.0), 1.0);
    }

    #[test]
    fn chords_parse_with_modifiers() {
        let (k, m) = parse_chord("ctrl+shift+k").unwrap();
        assert_eq!(k, egui::Key::K);
        assert!(m.ctrl && m.shift && m.command && !m.alt);
        assert_eq!(parse_chord("Enter").unwrap().0, egui::Key::Enter);
        assert_eq!(parse_chord("escape").unwrap().0, egui::Key::Escape);
        assert_eq!(parse_chord("ctrl+0").unwrap().0, egui::Key::Num0);
        assert!(parse_chord("hyper+k").is_none());
        assert!(parse_chord("nokey").is_none());
    }

    /// The events a `key` request with the given phase queues, flattened.
    fn key_events(keys: &str, phase: Option<&str>) -> Vec<Event> {
        let mut req = json!({"cmd": "key", "keys": keys});
        if let Some(p) = phase {
            req["phase"] = json!(p);
        }
        let (steps, _) = Control::default().plan(&req);
        steps
            .into_iter()
            .filter_map(|s| match s {
                Step::Events(e) => Some(e),
                _ => None,
            })
            .flatten()
            .collect()
    }

    #[test]
    fn a_held_key_keeps_its_modifiers_held_until_it_is_let_go() {
        let down = key_events("shift+up", Some("down"));
        assert!(matches!(down.first(), Some(Event::ModifiersChanged(m)) if m.shift));
        assert!(matches!(
            down.last(),
            Some(Event::Key { pressed: true, .. })
        ));
        let up = key_events("shift+up", Some("up"));
        assert!(matches!(
            up.first(),
            Some(Event::Key { pressed: false, .. })
        ));
        assert!(matches!(up.last(), Some(Event::ModifiersChanged(m)) if !m.shift));
        // A tap is a press and a release with no held modifiers sent.
        let tap = key_events("ctrl+s", None);
        assert!(tap.iter().all(|e| matches!(e, Event::Key { .. })));
        assert_eq!(tap.len(), 2);
    }

    #[test]
    fn control_flags_are_not_project_files() {
        assert!(is_control_arg("--control".as_ref()));
        assert!(is_control_arg("--control=4000".as_ref()));
        assert!(!is_control_arg("plant.novo".as_ref()));
    }

    #[test]
    fn a_non_ascii_key_name_is_not_a_chord_and_does_not_panic() {
        assert!(parse_chord("é").is_none());
        assert!(parse_chord("ctrl+ß").is_none());
        assert!(parse_chord("").is_none());
    }

    #[test]
    fn the_handshake_needs_the_token_and_drops_http() {
        let ok = br#"{"cmd":"hello","token":"abc"}"#.to_vec();
        assert!(handshake(
            &mut std::io::Cursor::new([ok.clone(), b"\n".to_vec()].concat()),
            "abc"
        ));
        let wrong = br#"{"cmd":"hello","token":"abd"}"#.to_vec();
        assert!(!handshake(
            &mut std::io::Cursor::new([wrong, b"\n".to_vec()].concat()),
            "abc"
        ));
        let no_hello = br#"{"cmd":"info","token":"abc"}"#.to_vec();
        assert!(!handshake(
            &mut std::io::Cursor::new([no_hello, b"\n".to_vec()].concat()),
            "abc"
        ));
        let http = b"POST / HTTP/1.1\r\n{\"cmd\":\"hello\",\"token\":\"abc\"}\n".to_vec();
        assert!(!handshake(&mut std::io::Cursor::new(http), "abc"));
        assert!(!handshake(&mut std::io::Cursor::new(Vec::new()), "abc"));
    }

    #[test]
    fn tokens_are_long_and_differ() {
        let (a, b) = (new_token(), new_token());
        assert_eq!(a.len(), 32);
        assert_ne!(a, b);
    }

    #[test]
    fn screenshot_names_are_bare_file_names() {
        assert!(shot_file_name("shot-00001-002.png").is_ok());
        for bad in [
            "../x.png",
            "/tmp/x.png",
            "a/b.png",
            "C:\\x.png",
            "",
            ".hidden",
            "a b.png",
        ] {
            assert!(shot_file_name(bad).is_err(), "{bad}");
        }
    }
}
