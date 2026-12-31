//! `kopercad-cli test-user`: an MCP server (stdio) that lets an AI assistant
//! use the real KoperCAD window like a person: see it (screenshots), read
//! its labelled widgets, click, drag, scroll and type. It starts the app in
//! control mode (`kopercad --control`) with an empty profile, and on Linux
//! without a display it brings its own virtual screen (Xvfb, openbox,
//! software Vulkan). Per user, loopback only, no admin rights.
//!
//! See `docs/testing/visual-test-user.md`.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
#[cfg(target_os = "linux")]
use std::process::Stdio;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use clap::Args;
use serde_json::{Value, json};

use crate::{Failure, exit};

#[derive(Debug, Args)]
pub(crate) struct TestUser {
    /// The KoperCAD program to start (default: `kopercad` beside this tool).
    #[arg(long)]
    app: Option<PathBuf>,
    /// Use an app that is already running in control mode on this port
    /// instead of starting one (for example on a Windows PC).
    #[arg(long)]
    connect: Option<u16>,
    /// The control token of that app (the second line of its port file).
    /// Without it, `--connect` reads `KOPERCAD_CONTROL_TOKEN`.
    #[arg(long)]
    token: Option<String>,
    /// Window size in points at start, `WIDTHxHEIGHT`.
    #[arg(long, default_value = "1366x768")]
    size: String,
    /// A project file to open on start.
    #[arg(long)]
    project: Option<PathBuf>,
    /// Where screenshots are written (default: a folder in the temp folder).
    #[arg(long)]
    shots: Option<PathBuf>,
    /// Keep the user's real settings instead of an empty first-run profile.
    #[arg(long)]
    real_profile: bool,
    /// Extra environment for the app (set by a QA scenario's `@env`).
    #[arg(skip)]
    env: Vec<(String, String)>,
    /// A parts library (`records.json` and the files it names) copied into
    /// the empty profile at every launch (a QA scenario's `library` step).
    #[arg(skip)]
    library_seed: Option<PathBuf>,
    /// A parts catalog file (`parts.json`) every launch starts with (a QA
    /// scenario's `user_catalog` step).
    #[arg(skip)]
    catalog_seed: Option<PathBuf>,
    /// A supplier list file (`suppliers.json`) every launch starts with (a QA
    /// scenario's `supplier_list` step).
    #[arg(skip)]
    supplier_seed: Option<PathBuf>,
    /// A folder of macros (`.kcmacro` files, folders allowed) every launch
    /// starts with in the user's macro library (a QA scenario's `macro_library` step).
    #[arg(skip)]
    macro_seed: Option<PathBuf>,
    /// A learning progress file (`learn.json`) every launch starts with.
    #[arg(skip)]
    learn_seed: Option<PathBuf>,
}

impl TestUser {
    /// Settings for the QA runner: a fresh profile at `size`, pictures in `shots`.
    pub(crate) fn for_qa(
        app: Option<PathBuf>,
        size: &str,
        shots: PathBuf,
        env: Vec<(String, String)>,
    ) -> TestUser {
        TestUser {
            app,
            connect: None,
            token: None,
            size: size.to_owned(),
            project: None,
            shots: Some(shots),
            real_profile: false,
            env,
            library_seed: None,
            catalog_seed: None,
            supplier_seed: None,
            macro_seed: None,
            learn_seed: None,
        }
    }
}

pub(crate) fn run(opts: TestUser, _out: &mut dyn Write) -> Result<i32, Failure> {
    let mut srv = Server::new(opts);
    srv.serve().map_err(|e| Failure::new(exit::WRITE, e))?;
    srv.stop();
    Ok(exit::OK)
}

struct Session {
    stream: TcpStream,
    reader: BufReader<TcpStream>,
    next_id: u64,
}

pub(crate) struct Server {
    opts: TestUser,
    session: Option<Session>,
    children: Vec<Child>,
    shot_no: u32,
    shots: PathBuf,
    /// Keep the profile folder of the last start (a "crash" test relaunch).
    keep_profile: bool,
    /// Findings the assistant filed with the `finding` tool, for `report`.
    findings: Vec<Value>,
    /// The newest screenshot, attached to the next finding.
    last_shot: Option<PathBuf>,
}

impl Server {
    pub(crate) fn new(opts: TestUser) -> Server {
        let shots = opts
            .shots
            .clone()
            .unwrap_or_else(|| std::env::temp_dir().join("kopercad-test-user"));
        Server {
            opts,
            session: None,
            children: Vec::new(),
            shot_no: 0,
            shots,
            keep_profile: false,
            findings: Vec::new(),
            last_shot: None,
        }
    }

    pub(crate) fn stop(&mut self) {
        self.session = None;
        kill_newest_first(&mut self.children, |_| {});
    }

    // ---- MCP over stdio -------------------------------------------------

    fn serve(&mut self) -> Result<(), String> {
        let stdin = std::io::stdin();
        let mut stdout = std::io::stdout().lock();
        for line in stdin.lock().lines() {
            let line = line.map_err(|e| e.to_string())?;
            if line.trim().is_empty() {
                continue;
            }
            let Ok(msg) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            let Some(id) = msg.get("id").cloned() else {
                continue; // a notification
            };
            let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
            let reply = match method {
                "initialize" => Ok(json!({
                    "protocolVersion": msg["params"]["protocolVersion"]
                        .as_str().unwrap_or("2024-11-05"),
                    "capabilities": {"tools": {}},
                    "serverInfo": {"name": "kopercad-test-user", "version": "0.1.0"},
                    "instructions": INSTRUCTIONS,
                })),
                "ping" => Ok(json!({})),
                "tools/list" => Ok(json!({"tools": tools()})),
                "tools/call" => Ok(self.call(&msg["params"])),
                other => Err(format!("method not found: {other}")),
            };
            let out = match reply {
                Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
                Err(message) => {
                    json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": message}})
                }
            };
            writeln!(stdout, "{out}").map_err(|e| e.to_string())?;
            stdout.flush().map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// Runs one tool; errors become a tool result flagged `isError`.
    fn call(&mut self, params: &Value) -> Value {
        let name = params["name"].as_str().unwrap_or("");
        let args = &params["arguments"];
        match self.tool(name, args) {
            Ok(content) => json!({"content": content, "isError": false}),
            Err(e) => json!({"content": [{"type": "text", "text": e}], "isError": true}),
        }
    }

    pub(crate) fn tool(&mut self, name: &str, a: &Value) -> Result<Vec<Value>, String> {
        if let Some(missing) = missing_arguments(name, a) {
            return Err(format!("{name} needs {missing}"));
        }
        let text = |s: String| Ok(vec![json!({"type": "text", "text": s})]);
        match name {
            "screenshot" => self.screenshot(),
            "ui_tree" => {
                let r = self.send(json!({"cmd": "ui_tree"}))?;
                let filter = a["filter"].as_str().map(str::to_lowercase);
                let nodes = r["nodes"].as_array().cloned().unwrap_or_default();
                let mut lines = Vec::new();
                for n in nodes {
                    let line = describe(&n);
                    if filter
                        .as_ref()
                        .is_none_or(|f| line.to_lowercase().contains(f))
                    {
                        lines.push(line);
                    }
                }
                text(format!(
                    "{} widgets (rects are [x0,y0,x1,y1] in window points):\n{}",
                    lines.len(),
                    lines.join("\n")
                ))
            }
            "click_text" => {
                let wanted = a["text"].as_str().ok_or("click_text needs text")?;
                let (x, y, line) = self.find(wanted, a["role"].as_str())?;
                let mut req = json!({"cmd": "click", "x": x, "y": y});
                copy(&mut req, a, &["button", "count", "modifiers"]);
                self.send(req)?;
                text(format!("clicked {line} at ({x:.0},{y:.0})"))
            }
            "click" | "mouse_down" | "mouse_up" | "move" | "scroll" | "drag" | "key" | "text"
            | "wait" | "resize" => {
                let cmd = match name {
                    "mouse_down" => "down",
                    "mouse_up" => "up",
                    other => other,
                };
                let mut req = json!({"cmd": cmd});
                copy(
                    &mut req,
                    a,
                    &[
                        "x",
                        "y",
                        "button",
                        "count",
                        "modifiers",
                        "dx",
                        "dy",
                        "from",
                        "to",
                        "steps",
                        "keys",
                        "phase",
                        "text",
                        "frames",
                        "w",
                        "h",
                    ],
                );
                let r = self.send(req)?;
                text(format!(
                    "ok (window {}x{} points, frame {})",
                    r["size"][0], r["size"][1], r["frame"]
                ))
            }
            "scene" => {
                let r = self.send(json!({"cmd": "scene"}))?;
                let mut scene = r["scene"].clone();
                if let (Some(keys), Some(obj)) = (a["parts"].as_array(), scene.as_object_mut()) {
                    let keys: Vec<&str> = keys.iter().filter_map(Value::as_str).collect();
                    obj.retain(|k, _| {
                        keys.contains(&k.as_str())
                            || matches!(k.as_str(), "workspace" | "project" | "page")
                    });
                }
                text(serde_json::to_string_pretty(&scene).map_err(|e| e.to_string())?)
            }
            "answer_dialog" => {
                let mut req = json!({"cmd": "dialog_answer"});
                copy(&mut req, a, &["path", "paths"]);
                self.send(req)?;
                text("queued: the next native file dialog gets this answer (none = cancel)".into())
            }
            "dialogs" => {
                let r = self.send(json!({"cmd": "dialogs"}))?;
                text(r.to_string())
            }
            "check_layout" => {
                let r = self.send(json!({"cmd": "ui_tree"}))?;
                let nodes = r["nodes"].as_array().cloned().unwrap_or_default();
                let info = self.send(json!({"cmd": "info"}))?;
                let win = (
                    info["size"][0].as_f64().unwrap_or(0.0),
                    info["size"][1].as_f64().unwrap_or(0.0),
                );
                let hits = crate::qa::layout_hits(&nodes, win);
                if hits.is_empty() {
                    return text(format!(
                        "no layout problems found at {}x{} (cheap check: clipping, overlap, tiny and unlabelled controls; look at a screenshot too)",
                        win.0, win.1
                    ));
                }
                let lines: Vec<String> = hits
                    .iter()
                    .map(|(sev, kind, title, detail)| format!("{sev} [{kind}] {title}: {detail}"))
                    .collect();
                text(lines.join("\n"))
            }
            "check_text" => {
                let max = a
                    .get("max_words")
                    .and_then(Value::as_u64)
                    .map_or(crate::qa::TEXT_WORDS, |v| v as usize);
                let r = self.send(json!({"cmd": "ui_tree"}))?;
                let nodes = r["nodes"].as_array().cloned().unwrap_or_default();
                let skip_cells = a.get("cells").and_then(Value::as_bool).unwrap_or(false);
                let hits = crate::qa::text_hits(&nodes, max, skip_cells);
                if hits.is_empty() {
                    return text(format!("no label longer than {max} words on screen"));
                }
                let lines: Vec<String> = hits
                    .iter()
                    .map(|(sev, kind, title, detail)| format!("{sev} [{kind}] {title}: {detail}"))
                    .collect();
                text(lines.join("\n"))
            }
            "finding" => {
                let sev = a["severity"].as_str().unwrap_or("S3");
                if !matches!(sev, "S1" | "S2" | "S3" | "S4") {
                    return Err("severity must be S1, S2, S3 or S4".into());
                }
                let title = a["title"].as_str().ok_or("finding needs a title")?;
                let id = format!("F-{:03}", self.findings.len() + 1);
                let steps: Vec<Value> = a["steps"].as_array().cloned().unwrap_or_default();
                // The newest screenshot goes with the finding unless one is named.
                let shot = a["screenshot"]
                    .as_str()
                    .map(PathBuf::from)
                    // Only a picture from the shots folder can be attached.
                    .filter(|p| p.starts_with(&self.shots) && !has_parent_dir(p))
                    .or_else(|| self.last_shot.clone())
                    .map(|p| p.to_string_lossy().into_owned());
                self.findings.push(json!({
                    "id": id, "severity": sev, "kind": "manual",
                    "area": a["area"].as_str().unwrap_or("General"),
                    "title": title, "scenario": "interactive",
                    "size": a["size"].as_str().unwrap_or(&self.opts.size),
                    "steps": steps,
                    "expected": a["expected"].as_str().unwrap_or(""),
                    "saw": a["saw"].as_str().unwrap_or(""),
                    "screenshot": shot,
                }));
                text(format!(
                    "filed {id} ({sev}): {title}. Call report to write the audit report."
                ))
            }
            "report" => {
                let dir = a["out"]
                    .as_str()
                    .map_or_else(|| self.shots.join("audit"), PathBuf::from);
                // Reports go to the shots folder, the temp folder, the shared
                // project folder or below the current folder, never elsewhere.
                let allowed = [
                    self.shots.clone(),
                    std::env::temp_dir(),
                    PathBuf::from("/mnt/project-files"),
                    std::env::current_dir().unwrap_or_default(),
                ];
                if has_parent_dir(&dir)
                    || !allowed
                        .iter()
                        .any(|root| dir.starts_with(root) || dir.is_relative())
                {
                    return Err(format!(
                        "report out must be below the shots folder, the temp folder, /mnt/project-files or the current folder: {}",
                        dir.display()
                    ));
                }
                let md = self.write_report(&dir)?;
                text(format!(
                    "wrote {} ({} findings)",
                    md.display(),
                    self.findings.len()
                ))
            }
            "info" => {
                let r = self.send(json!({"cmd": "info"}))?;
                text(r.to_string())
            }
            "restart" => {
                self.stop();
                self.keep_profile = a["fresh"] == json!(false);
                if let Some(p) = a["project"].as_str() {
                    self.opts.project = Some(PathBuf::from(p));
                }
                self.ensure()?;
                self.screenshot()
            }
            "quit" => {
                let _ = self.send(json!({"cmd": "quit"}));
                self.stop();
                text("closed".into())
            }
            other => Err(format!("unknown tool `{other}`")),
        }
    }

    /// Writes `results.json` and `report.md` (the same format `qa run` writes)
    /// for the findings filed so far, with their screenshots copied beside it.
    fn write_report(&mut self, dir: &Path) -> Result<PathBuf, String> {
        let shots = dir.join("shots");
        std::fs::create_dir_all(&shots).map_err(|e| e.to_string())?;
        let mut findings = self.findings.clone();
        for f in &mut findings {
            if let Some(src) = f["screenshot"].as_str().map(PathBuf::from)
                && let Some(name) = src.file_name()
                && std::fs::copy(&src, shots.join(name)).is_ok()
            {
                f["screenshot"] = json!(format!("shots/{}", name.to_string_lossy()));
            }
        }
        let info = self.send(json!({"cmd": "info"})).unwrap_or(Value::Null);
        let blocking = findings.iter().filter(|f| f["severity"] != "S4").count();
        let v = json!({
            "tool": "kopercad-cli test-user report",
            "platform": std::env::consts::OS,
            "app_info": info,
            "sizes": [self.opts.size],
            "summary": {"runs": 0, "passed": 0, "failed": 0,
                        "findings": findings.len(), "blocking": blocking},
            "scenarios": [],
            "findings": findings,
        });
        std::fs::write(
            dir.join("results.json"),
            serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        let md = dir.join("report.md");
        std::fs::write(&md, crate::qa::render_report(&v)).map_err(|e| e.to_string())?;
        Ok(md)
    }

    fn find(&mut self, wanted: &str, role: Option<&str>) -> Result<(f64, f64, String), String> {
        let r = self.send(json!({"cmd": "ui_tree"}))?;
        let w = wanted.to_lowercase();
        let nodes = r["nodes"].as_array().cloned().unwrap_or_default();
        let pick = |exact: bool| {
            nodes.iter().find(|n| {
                let label = n["label"].as_str().unwrap_or("").to_lowercase();
                let hit = if exact {
                    label == w
                } else {
                    label.contains(&w)
                };
                hit && role.is_none_or(|r| {
                    n["role"]
                        .as_str()
                        .is_some_and(|nr| nr.eq_ignore_ascii_case(r))
                }) && n["disabled"] != json!(true)
            })
        };
        let n = pick(true)
            .or_else(|| pick(false))
            .ok_or_else(|| format!("no enabled widget labelled `{wanted}`; try ui_tree"))?;
        let rc = &n["rect"];
        let (x0, y0, x1, y1) = (
            rc[0].as_f64(),
            rc[1].as_f64(),
            rc[2].as_f64(),
            rc[3].as_f64(),
        );
        match (x0, y0, x1, y1) {
            (Some(x0), Some(y0), Some(x1), Some(y1)) => {
                Ok(((x0 + x1) / 2.0, (y0 + y1) / 2.0, describe(n)))
            }
            _ => Err("widget has no rect".into()),
        }
    }

    /// Takes a screenshot as the file `name` in the shots folder; returns its
    /// path (used by the QA runner, which names its pictures itself).
    pub(crate) fn shot_file(&mut self, name: &str) -> Result<PathBuf, String> {
        let r = self.send(json!({"cmd": "screenshot", "name": name}))?;
        let path = r["path"]
            .as_str()
            .map_or_else(|| self.shots.join(name), PathBuf::from);
        self.last_shot = Some(path.clone());
        Ok(path)
    }

    /// Where the app's log of the current run is.
    pub(crate) fn app_log(&self) -> PathBuf {
        self.shots.join("app.log")
    }

    /// Start the next launch with this project file (or none).
    pub(crate) fn set_project(&mut self, project: Option<PathBuf>) {
        self.opts.project = project;
    }

    /// Start every launch from here with this parts library in the profile.
    pub(crate) fn set_library_seed(&mut self, dir: Option<PathBuf>) {
        self.opts.library_seed = dir;
    }

    /// Start every launch from here with this user parts catalog in the profile.
    pub(crate) fn set_catalog_seed(&mut self, file: Option<PathBuf>) {
        self.opts.catalog_seed = file;
    }

    /// Start every launch from here with this `suppliers.json` in the profile.
    pub(crate) fn set_supplier_seed(&mut self, file: Option<PathBuf>) {
        self.opts.supplier_seed = file;
    }

    /// Start every launch from here with these macros in the user's library.
    pub(crate) fn set_macro_seed(&mut self, dir: Option<PathBuf>) {
        self.opts.macro_seed = dir;
    }

    pub(crate) fn set_learn_seed(&mut self, file: Option<PathBuf>) {
        self.opts.learn_seed = file;
    }

    /// Whether the next launch keeps the profile of the last one.
    pub(crate) fn keep_profile(&mut self, keep: bool) {
        self.keep_profile = keep;
    }

    fn screenshot(&mut self) -> Result<Vec<Value>, String> {
        self.shot_no += 1;
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() % 100_000);
        let name = format!("shot-{stamp:05}-{:03}.png", self.shot_no);
        let r = self.send(json!({"cmd": "screenshot", "name": name}))?;
        // With --connect the app may keep its shots elsewhere: it says where.
        let path = r["path"]
            .as_str()
            .map_or_else(|| self.shots.join(&name), PathBuf::from);
        self.last_shot = Some(path.clone());
        let bytes = std::fs::read(&path).map_err(|e| format!("cannot read screenshot: {e}"))?;
        Ok(vec![
            json!({"type": "image", "data": base64(&bytes), "mimeType": "image/png"}),
            json!({"type": "text", "text": format!(
                "{} pixels {}x{}, window {}x{} points (scale {}); saved {}",
                path.file_name().and_then(|n| n.to_str()).unwrap_or("shot"),
                r["pixels"][0], r["pixels"][1], r["size"][0], r["size"][1],
                r["pixels_per_point"], path.display())}),
        ])
    }

    // ---- talking to the app ---------------------------------------------

    pub(crate) fn send(&mut self, req: Value) -> Result<Value, String> {
        // A long `wait` is sent in pieces: one reply has to arrive within the socket's read
        // timeout, and 600 frames of a heavy scene on a slow software renderer take longer than
        // that (a closed-loop winch run with Hoist in 3D open at 1920x1080 took 67 s), which
        // looked like a hung app although every frame was still being drawn.
        if req["cmd"] == "wait" {
            let frames = req["frames"].as_f64().unwrap_or(4.0).clamp(1.0, 600.0) as u32;
            let mut last = Value::Null;
            for part in wait_chunks(frames) {
                let mut piece = req.clone();
                piece["frames"] = json!(part);
                last = self.send_one(piece)?;
            }
            return Ok(last);
        }
        self.send_one(req)
    }

    fn send_one(&mut self, mut req: Value) -> Result<Value, String> {
        self.ensure()?;
        let s = self.session.as_mut().ok_or("not connected")?;
        s.next_id += 1;
        req["id"] = json!(s.next_id);
        writeln!(s.stream, "{req}").map_err(|e| format!("app gone: {e}"))?;
        let mut line = String::new();
        let n = s.reader.read_line(&mut line).map_err(|e| {
            if matches!(
                e.kind(),
                std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
            ) {
                format!(
                    "app gone: no answer within {} s (one frame, or a command, took that long): {e}",
                    read_timeout().as_secs()
                )
            } else {
                format!("app gone: {e}")
            }
        })?;
        if n == 0 {
            self.session = None;
            return Err("the app closed; use restart".into());
        }
        let v: Value = serde_json::from_str(&line).map_err(|e| e.to_string())?;
        if v["ok"] == json!(false) {
            return Err(v["error"].as_str().unwrap_or("failed").to_owned());
        }
        Ok(v)
    }

    pub(crate) fn ensure(&mut self) -> Result<(), String> {
        if self.session.is_some() {
            return Ok(());
        }
        let (port, token) = match self.opts.connect {
            Some(p) => {
                let token = self
                    .opts
                    .token
                    .clone()
                    .or_else(|| std::env::var("KOPERCAD_CONTROL_TOKEN").ok())
                    .ok_or("--connect needs --token (or KOPERCAD_CONTROL_TOKEN)")?;
                (p, token)
            }
            None => self.launch()?,
        };
        let stream = TcpStream::connect(("127.0.0.1", port))
            .map_err(|e| format!("cannot connect to the app on port {port}: {e}"))?;
        stream
            .set_read_timeout(Some(self.opts.set_read_timeout_from_env()))
            .map_err(|e| e.to_string())?;
        let mut reader = BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);
        let mut hello = stream.try_clone().map_err(|e| e.to_string())?;
        writeln!(hello, "{}", json!({"cmd": "hello", "token": token}))
            .map_err(|e| format!("app gone: {e}"))?;
        let mut ack = String::new();
        reader
            .read_line(&mut ack)
            .map_err(|e| format!("no answer to hello: {e}"))?;
        if !ack.contains("true") {
            return Err("the app refused the control token".into());
        }
        self.session = Some(Session {
            stream,
            reader,
            next_id: 0,
        });
        // Window size, then let the first frames draw.
        if let Some((w, h)) = self.opts.size.split_once('x')
            && let (Ok(w), Ok(h)) = (w.parse::<f64>(), h.parse::<f64>())
        {
            // The window manager may ignore the first resize while the window
            // is still being mapped: ask again until the size is what was asked.
            for _ in 0..4 {
                self.send(json!({"cmd": "resize", "w": w, "h": h}))?;
                let r = self.send(json!({"cmd": "wait", "frames": 20}))?;
                let got = (r["size"][0].as_f64(), r["size"][1].as_f64());
                if got == (Some(w), Some(h)) {
                    break;
                }
            }
        }
        self.send(json!({"cmd": "wait", "frames": 10}))?;
        Ok(())
    }

    fn launch(&mut self) -> Result<(u16, String), String> {
        let app = self.opts.app.clone().unwrap_or_else(default_app);
        let work = std::env::temp_dir().join(format!("kopercad-test-user-{}", std::process::id()));
        if !self.keep_profile {
            // Windows refuses to delete files of an app that is still closing: try again, so
            // one scenario's state never carries into the next.
            for _ in 0..10 {
                if std::fs::remove_dir_all(&work).is_ok() || !work.exists() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(300));
            }
        }
        let _ = std::fs::remove_file(work.join("port"));
        std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&self.shots).map_err(|e| e.to_string())?;
        let port_file = work.join("port");
        let mut cmd = Command::new(&app);
        cmd.arg("--control");
        if let Some(p) = &self.opts.project {
            cmd.arg(p);
        }
        // The app's own output is kept next to the screenshots: a crash shows there.
        let log = std::fs::File::create(self.shots.join("app.log")).map_err(|e| e.to_string())?;
        let log_err = log.try_clone().map_err(|e| e.to_string())?;
        cmd.env("KOPERCAD_CONTROL_PORT_FILE", &port_file)
            .env("KOPERCAD_CONTROL_SHOTS", &self.shots)
            .env("RUST_BACKTRACE", "1")
            .envs(self.opts.env.iter().map(|(k, v)| (k, v)))
            .stdout(log)
            .stderr(log_err);
        if !self.opts.real_profile {
            // An empty profile: the first-run look a new user gets.
            let home = work.join("home");
            let _ = std::fs::create_dir_all(home.join("Documents"));
            // Linux finds Documents through this file (a Windows known folder elsewhere).
            let _ = std::fs::create_dir_all(home.join("config"));
            let _ = std::fs::write(
                home.join("config/user-dirs.dirs"),
                format!(
                    "XDG_DOCUMENTS_DIR=\"{}\"\n",
                    home.join("Documents").display()
                ),
            );
            cmd.env("HOME", &home)
                .env("XDG_DOCUMENTS_DIR", home.join("Documents"))
                .env("XDG_DATA_HOME", home.join("data"))
                .env("XDG_CONFIG_HOME", home.join("config"))
                .env("APPDATA", home.join("AppData"))
                .env("LOCALAPPDATA", home.join("Local"));
            // Windows finds Roaming, Local and Documents through known folders, which the
            // variables above do not change: without this the scenarios ran on the real profile
            // and one scenario's open project came back in the next (first Windows run).
            if cfg!(windows) {
                cmd.env(novo_storage::profile::ENV, home.join("profile"));
            }
            if let Some(seed) = &self.opts.library_seed {
                // Where the app looks (`novo_parts::default_library_root`).
                let to = if cfg!(windows) {
                    home.join("profile/roaming/KoperCAD/library")
                } else {
                    home.join("data/novoelectric/library")
                };
                copy_dir(seed, &to).map_err(|e| {
                    format!(
                        "cannot copy the library {} to the profile: {e}",
                        seed.display()
                    )
                })?;
            }
        }
        if let (Some(seed), false) = (&self.opts.catalog_seed, self.opts.real_profile) {
            // Where the app looks (`novo_parts::user_catalog_path`).
            let home = work.join("home");
            let to = if cfg!(windows) {
                home.join("profile/roaming/KoperCAD/parts.json")
            } else {
                home.join("data/novoelectric/parts.json")
            };
            if let Some(dir) = to.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            std::fs::copy(seed, &to).map_err(|e| {
                format!(
                    "cannot copy the catalog {} to the profile: {e}",
                    seed.display()
                )
            })?;
        }
        if let (Some(seed), false) = (&self.opts.learn_seed, self.opts.real_profile) {
            // Where the app looks (`%APPDATA%\KoperCAD\learn.json`).
            let home = work.join("home");
            let to = if cfg!(windows) {
                home.join("profile/roaming/KoperCAD/learn.json")
            } else {
                home.join("config/KoperCAD/learn.json")
            };
            if let Some(dir) = to.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            std::fs::copy(seed, &to).map_err(|e| {
                format!(
                    "cannot copy the progress file {} to the profile: {e}",
                    seed.display()
                )
            })?;
        }
        if let (Some(seed), false) = (&self.opts.macro_seed, self.opts.real_profile) {
            // Where the app looks (`novo_parts::user_macros_dir`).
            let home = work.join("home");
            let to = if cfg!(windows) {
                home.join("profile/roaming/KoperCAD/Macros")
            } else {
                home.join("data/novoelectric/macros")
            };
            copy_dir(seed, &to).map_err(|e| {
                format!(
                    "cannot copy the macros {} to the profile: {e}",
                    seed.display()
                )
            })?;
        }
        if let (Some(seed), false) = (&self.opts.supplier_seed, self.opts.real_profile) {
            // Where the app looks (`novo_parts::supplier_site::browser_root`).
            let home = work.join("home");
            let to = if cfg!(windows) {
                home.join("profile/local/KoperCAD/browser/suppliers.json")
            } else {
                home.join("data/KoperCAD/browser/suppliers.json")
            };
            if let Some(dir) = to.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            std::fs::copy(seed, &to).map_err(|e| {
                format!(
                    "cannot copy the supplier list {} to the profile: {e}",
                    seed.display()
                )
            })?;
        }
        #[cfg(target_os = "linux")]
        if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
            self.virtual_screen(&mut cmd, &work)?;
        }
        let child = cmd
            .spawn()
            .map_err(|e| format!("cannot start {}: {e}", app.display()))?;
        self.children.push(child);
        let start = Instant::now();
        loop {
            if let Ok(s) = std::fs::read_to_string(&port_file) {
                let mut lines = s.lines();
                if let (Some(Ok(p)), Some(t)) = (lines.next().map(str::parse), lines.next())
                    && !t.is_empty()
                {
                    return Ok((p, t.to_owned()));
                }
            }
            if start.elapsed() > Duration::from_secs(90) {
                return Err("the app did not open its control port in 90 s".into());
            }
            if let Some(c) = self.children.last_mut()
                && let Ok(Some(status)) = c.try_wait()
            {
                return Err(format!("the app exited at start ({status})"));
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }

    /// Linux with no screen: Xvfb, a window manager if there is one, and
    /// software Vulkan when no GPU driver is present.
    #[cfg(target_os = "linux")]
    fn virtual_screen(&mut self, cmd: &mut Command, work: &Path) -> Result<(), String> {
        let (w, h) = self
            .opts
            .size
            .split_once('x')
            .and_then(|(w, h)| Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?)))
            .unwrap_or((1366, 768));
        // Room for a title bar and the window manager's border.
        let (w, h) = (w + 40, h + 80);
        let (xvfb, display) = start_xvfb(&format!("{w}x{h}x24"))?;
        self.children.push(xvfb);
        if let Ok(wm) = Command::new("openbox")
            .env("DISPLAY", &display)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            self.children.push(wm);
        }
        cmd.env("DISPLAY", &display);
        let lvp = Path::new("/usr/share/vulkan/icd.d/lvp_icd.json");
        if lvp.exists() && std::env::var_os("VK_ICD_FILENAMES").is_none() {
            cmd.env("VK_ICD_FILENAMES", lvp);
        }
        let _ = work;
        Ok(())
    }
}

/// Starts a virtual screen of its own and says which display it is.
#[cfg(target_os = "linux")]
fn start_xvfb(screen: &str) -> Result<(Child, String), String> {
    // Xvfb picks a free display itself and prints its number. A number worked out from the
    // process id was shared by two runs at once: the second app drew on the first run's screen
    // and died when that run closed it.
    let mut xvfb = Command::new("Xvfb")
        .args(["-displayfd", "1", "-screen", "0", screen])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("no display and cannot start Xvfb: {e}"))?;
    let mut number = String::new();
    if let Some(out) = xvfb.stdout.take() {
        // Ends with an empty line when Xvfb exits without a display.
        let _ = BufReader::new(out).read_line(&mut number);
    }
    let Ok(n) = number.trim().parse::<u32>() else {
        let _ = xvfb.kill();
        let _ = xvfb.wait();
        return Err("no display and Xvfb did not open one".to_owned());
    };
    Ok((xvfb, format!(":{n}")))
}

/// Ends the children newest first: the app was started after the virtual
/// screen and its window manager, so it goes before them. Ended the other way
/// round, the app lost its X server first and wrote "X connection broken" (and
/// sometimes a panic) into its log, which hid the real findings in it.
/// `on_kill` gets each process id as it is ended.
fn kill_newest_first(children: &mut Vec<Child>, mut on_kill: impl FnMut(u32)) {
    for c in children.iter_mut().rev() {
        on_kill(c.id());
        let _ = c.kill();
        let _ = c.wait();
    }
    children.clear();
}

fn has_parent_dir(p: &Path) -> bool {
    p.components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
}

pub(crate) fn default_app() -> PathBuf {
    let name = if cfg!(windows) {
        "kopercad.exe"
    } else {
        "kopercad"
    };
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join(name)))
        .unwrap_or_else(|| PathBuf::from(name))
}

fn copy(req: &mut Value, from: &Value, keys: &[&str]) {
    for k in keys {
        if !from[*k].is_null() {
            req[*k] = from[*k].clone();
        }
    }
}

fn describe(n: &Value) -> String {
    let mut s = format!(
        "{} '{}'",
        n["role"].as_str().unwrap_or("?"),
        n["label"].as_str().unwrap_or("")
    );
    if let Some(v) = n["value"].as_str() {
        s.push_str(&format!(" value='{v}'"));
    }
    if n["checked"] == json!(true) {
        s.push_str(" [checked]");
    }
    if n["disabled"] == json!(true) {
        s.push_str(" [disabled]");
    }
    s.push_str(&format!(" {}", n["rect"]));
    s
}

fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 {
            T[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if c.len() > 2 {
            T[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

const INSTRUCTIONS: &str = "You are a first-time KoperCAD user with a screen, a mouse and a keyboard. \
Call screenshot to see the window. Coordinates are window points (the same units ui_tree reports; a \
screenshot's pixels are points times its scale). Prefer click_text for labelled buttons and menus, and \
click with coordinates for the drawing canvas, which has no labels. Work from the goal, not from code. \
Report where you got stuck, what you expected and what you saw.";

/// The required arguments of tool `name` that `a` lacks, as `x, y`; `None`
/// when all are there (or the tool is unknown, which the dispatch reports).
fn missing_arguments(name: &str, a: &Value) -> Option<String> {
    let all = tools();
    let tool = all.as_array()?.iter().find(|t| t["name"] == name)?;
    let missing: Vec<&str> = tool["inputSchema"]["required"]
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .filter(|k| a.get(*k).is_none_or(Value::is_null))
        .collect();
    (!missing.is_empty()).then(|| missing.join(", "))
}

fn tools() -> Value {
    let num = json!({"type": "number"});
    let pt = json!({"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2});
    let mods =
        json!({"type": "array", "items": {"type": "string", "enum": ["ctrl", "shift", "alt"]}});
    let btn = json!({"type": "string", "enum": ["left", "right", "middle"]});
    let tool = |name: &str, desc: &str, props: Value, req: Value| {
        json!({"name": name, "description": desc,
               "inputSchema": {"type": "object", "properties": props, "required": req}})
    };
    json!([
        tool(
            "screenshot",
            "Take a picture of the KoperCAD window as it looks now. Starts the app on first use.",
            json!({}),
            json!([])
        ),
        tool(
            "ui_tree",
            "List the labelled widgets on screen (buttons, menus, fields, checkboxes) with state and rect. The drawing canvas is not in the list; use a screenshot for it. filter: only lines containing this text.",
            json!({"filter": {"type": "string"}}),
            json!([])
        ),
        tool(
            "click_text",
            "Click the centre of the enabled widget whose label matches text (exact match first, then contains). Optional role (Button, MenuItem, CheckBox, TextInput, ...), button, count (2 = double click), modifiers.",
            json!({"text": {"type": "string"}, "role": {"type": "string"}, "button": btn, "count": num, "modifiers": mods}),
            json!(["text"])
        ),
        tool(
            "click",
            "Click at window point x,y. count 2 = double click.",
            json!({"x": num, "y": num, "button": btn, "count": num, "modifiers": mods}),
            json!(["x", "y"])
        ),
        tool(
            "mouse_down",
            "Press a mouse button at x,y and keep it held (use mouse_up to release); for drags that need steps in between.",
            json!({"x": num, "y": num, "button": btn, "modifiers": mods}),
            json!(["x", "y"])
        ),
        tool(
            "mouse_up",
            "Release the mouse button at x,y.",
            json!({"x": num, "y": num, "button": btn, "modifiers": mods}),
            json!(["x", "y"])
        ),
        tool(
            "move",
            "Move the pointer to x,y (hover; tooltips and previews appear).",
            json!({"x": num, "y": num}),
            json!(["x", "y"])
        ),
        tool(
            "drag",
            "Press at from, move to to in steps, release.",
            json!({"from": pt, "to": pt, "button": btn, "steps": num, "modifiers": mods}),
            json!(["from", "to"])
        ),
        tool(
            "scroll",
            "Mouse wheel at x,y: dy positive scrolls content down (zoom in the drawing with ctrl).",
            json!({"x": num, "y": num, "dx": num, "dy": num, "modifiers": mods}),
            json!(["dy"])
        ),
        tool(
            "key",
            "Press keys: \"Enter\", \"Escape\", \"ctrl+s\", \"ctrl+shift+k\", \"F2\"; several chords separated by spaces. With phase down or up the key is held or released instead of tapped.",
            json!({"keys": {"type": "string"}, "phase": {"type": "string", "enum": ["down", "up"]}}),
            json!(["keys"])
        ),
        tool(
            "text",
            "Type text into the focused field.",
            json!({"text": {"type": "string"}}),
            json!(["text"])
        ),
        tool(
            "wait",
            "Let the app run this many frames (default 4).",
            json!({"frames": num}),
            json!([])
        ),
        tool(
            "resize",
            "Resize the window (points), for example 1366x768 or 1920x1080.",
            json!({"w": num, "h": num}),
            json!(["w", "h"])
        ),
        tool(
            "scene",
            "Text dump of the model behind the screen: page, devices, wires, nets and cabinets. parts: only these keys (the workspace, project and page always stay).",
            json!({"parts": {"type": "array", "items": {"type": "string"}}}),
            json!([])
        ),
        tool(
            "answer_dialog",
            "Queue the answer for the next native file dialog: path (one file or folder) or paths (several). Leave both out to cancel it.",
            json!({"path": {"type": "string"}, "paths": {"type": "array", "items": {"type": "string"}}}),
            json!([])
        ),
        tool(
            "dialogs",
            "The native file dialogs the app has opened and how they were answered.",
            json!({}),
            json!([])
        ),
        tool(
            "info",
            "Window size, scale and frame count.",
            json!({}),
            json!([])
        ),
        tool(
            "restart",
            "Close the app and start a fresh first-run one, optionally opening a project file.",
            json!({"project": {"type": "string"}}),
            json!([])
        ),
        tool(
            "check_layout",
            "Cheap layout check of the current screen from the widget tree: controls cut off by the window edge, overlapping controls, tiny targets, icon-only buttons. Heuristic: look at a screenshot too.",
            json!({}),
            json!([])
        ),
        tool(
            "check_text",
            "Explanation text on the current screen: labels longer than max_words (default 8) from the widget tree. Explanations belong behind the window's ? icon.",
            json!({"max_words": num, "cells": json!({"type": "boolean"})}),
            json!([])
        ),
        tool(
            "finding",
            "File a finding for the audit report: severity S1 (data loss, crash, cannot start), S2 (core workflow blocked or a wrong number shown as fact), S3 (wrong or confusing), S4 (polish). Attaches the newest screenshot. steps: the user actions that led here.",
            json!({"severity": {"type": "string", "enum": ["S1", "S2", "S3", "S4"]},
                   "title": {"type": "string"}, "area": {"type": "string"},
                   "steps": {"type": "array", "items": {"type": "string"}},
                   "expected": {"type": "string"}, "saw": {"type": "string"},
                   "screenshot": {"type": "string"}}),
            json!(["severity", "title"])
        ),
        tool(
            "report",
            "Write results.json and report.md for the findings filed so far (screenshots copied beside them). out: the folder, for example /mnt/project-files/qa/<name>.",
            json!({"out": {"type": "string"}}),
            json!([])
        ),
        tool("quit", "Close the app.", json!({}), json!([])),
    ])
}

/// Copies a folder and everything below it.
fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// How long one reply from the app may take before the control socket gives up.
const READ_TIMEOUT: Duration = Duration::from_secs(60);

/// The longest the app may stay silent for one command, in whole seconds. A scenario that opens a
/// very large example on the UI thread raises it with `@env KOPERCAD_QA_READ_TIMEOUT_S=240`.
static READ_TIMEOUT_S: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(60);

fn read_timeout() -> Duration {
    Duration::from_secs(READ_TIMEOUT_S.load(std::sync::atomic::Ordering::Relaxed))
}

impl TestUser {
    /// Reads the scenario's `KOPERCAD_QA_READ_TIMEOUT_S` (never below the default) and returns the timeout.
    fn set_read_timeout_from_env(&self) -> Duration {
        let secs = self
            .env
            .iter()
            .find(|(k, _)| k == "KOPERCAD_QA_READ_TIMEOUT_S")
            .and_then(|(_, v)| v.parse::<u64>().ok())
            .map_or(READ_TIMEOUT.as_secs(), |s| {
                s.clamp(READ_TIMEOUT.as_secs(), 600)
            });
        READ_TIMEOUT_S.store(secs, std::sync::atomic::Ordering::Relaxed);
        read_timeout()
    }
}

/// Most frames asked of the app in one `wait` request.
const WAIT_CHUNK: u32 = 50;

/// A wait of `frames` frames as requests of at most [`WAIT_CHUNK`] frames each.
fn wait_chunks(frames: u32) -> Vec<u32> {
    let frames = frames.max(1);
    let mut parts = vec![WAIT_CHUNK; (frames / WAIT_CHUNK) as usize];
    if !frames.is_multiple_of(WAIT_CHUNK) {
        parts.push(frames % WAIT_CHUNK);
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::{base64, wait_chunks};

    #[cfg(unix)]
    #[test]
    fn the_app_is_ended_before_its_screen_and_window_manager() {
        use std::process::{Command, Stdio};
        // Started in the order the harness starts them: screen, window
        // manager, app.
        let mut children: Vec<_> = (0..3)
            .map(|_| {
                Command::new("sleep")
                    .arg("30")
                    .stdin(Stdio::null())
                    .spawn()
                    .unwrap()
            })
            .collect();
        let started: Vec<u32> = children.iter().map(|c| c.id()).collect();
        let mut ended = Vec::new();
        super::kill_newest_first(&mut children, |pid| ended.push(pid));
        let mut expected = started;
        expected.reverse();
        assert_eq!(ended, expected, "the last started is the first ended");
        assert!(children.is_empty());
    }

    #[test]
    fn tools_list_names_every_tool_the_dispatch_handles() {
        let listed: Vec<String> = super::tools()
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap().to_owned())
            .collect();
        for name in [
            "scene",
            "answer_dialog",
            "dialogs",
            "mouse_down",
            "mouse_up",
            "click",
            "click_text",
            "screenshot",
        ] {
            assert!(listed.iter().any(|l| l == name), "{name} not listed");
        }
        let mut sorted = listed.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), listed.len(), "a tool is listed twice");
    }

    #[test]
    fn a_call_with_missing_arguments_is_an_error_not_ok() {
        use serde_json::json;
        assert_eq!(
            super::missing_arguments("click", &json!({})),
            Some("x, y".into())
        );
        assert_eq!(
            super::missing_arguments("click", &json!({"x": 1})),
            Some("y".into())
        );
        assert_eq!(
            super::missing_arguments("click", &json!({"x": 1, "y": 2})),
            None
        );
        assert!(super::missing_arguments("mouse_down", &json!(null)).is_some());
        assert!(super::missing_arguments("key", &json!({})).is_some());
        assert!(super::missing_arguments("screenshot", &json!({})).is_none());
        assert!(super::missing_arguments("answer_dialog", &json!({})).is_none());
    }

    #[test]
    fn a_long_wait_is_sent_in_pieces_that_add_up() {
        assert_eq!(wait_chunks(0), [1]);
        assert_eq!(wait_chunks(4), [4]);
        assert_eq!(wait_chunks(50), [50]);
        assert_eq!(wait_chunks(120), [50, 50, 20]);
        let total: u32 = wait_chunks(600).iter().sum();
        assert_eq!(total, 600);
        assert!(wait_chunks(600).iter().all(|&p| p <= 50));
    }

    #[test]
    fn base64_matches_the_standard_examples() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    /// Two runs on one machine must never share a screen: closing one would take the other's
    /// app down with it.
    #[cfg(target_os = "linux")]
    #[test]
    fn two_virtual_screens_are_never_the_same_display() {
        // A machine without Xvfb cannot make a virtual screen at all.
        let Ok((mut first, one)) = super::start_xvfb("640x480x24") else {
            return;
        };
        let second = super::start_xvfb("640x480x24");
        std::thread::sleep(std::time::Duration::from_millis(500));
        let first_alive = first.try_wait().expect("state").is_none();
        let outcome = second.map(|(mut c, two)| {
            let alive = c.try_wait().expect("state").is_none();
            let _ = c.kill();
            let _ = c.wait();
            (two, alive)
        });
        let _ = first.kill();
        let _ = first.wait();
        let (two, second_alive) = outcome.expect("a second screen");
        assert_ne!(one, two);
        assert!(first_alive && second_alive);
    }
}
