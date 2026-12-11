//! Real previews for the Start centre (Templates and examples): the picked template
//! or example is drawn once, off the UI thread, with the editor's own build
//! code and the PDF sheet drawing, so the card and the right bar show the
//! first page as it is, not a placeholder. The drawn sheet and the key facts
//! are kept for the session; the right bar shows a spinner until its turn came.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, OnceLock};

use eframe::egui::{self, Pos2, Rect, Stroke, vec2};
use novo_canvas::Vec2;
use novo_core::{ChangeSet, Document, Result as ModelResult};
use novo_pdf::{DrawOp, PageSet, PdfOptions};

/// What the right bar and the cards show about one template or example.
#[derive(Debug)]
pub(crate) struct Preview {
    /// The first page, drawn as the PDF export draws it.
    pub sheet: Option<PreviewSheet>,
    pub pages: usize,
    pub devices: usize,
    pub wires: usize,
    /// Width, height and depth of the first cabinet, mm.
    pub cabinet: Option<(f64, f64, f64)>,
}

impl Preview {
    /// The facts line of the right bar.
    pub(crate) fn facts(&self) -> Vec<(String, String)> {
        let mut facts = vec![
            ("Pages".to_owned(), self.pages.to_string()),
            ("Devices".to_owned(), self.devices.to_string()),
            ("Wires".to_owned(), self.wires.to_string()),
        ];
        if let Some((w, h, d)) = self.cabinet {
            facts.push(("Cabinet".to_owned(), format!("{w:.0} x {h:.0} x {d:.0} mm")));
        }
        facts
    }
}

/// What of a drawn sheet the preview needs: its size and what is on it.
#[derive(Debug, Clone)]
pub(crate) struct PreviewSheet {
    pub size_mm: (f32, f32),
    pub ops: Vec<DrawOp>,
}

type Build = Box<dyn FnOnce(&mut Document) -> ModelResult<ChangeSet>>;

/// How the project behind a Start centre command is built, or `None` for a
/// command that is not a template or an example.
fn builder(id: &str) -> Option<Build> {
    use crate::app::{emc, example, template};
    Some(match id {
        "file.example_starter" => Box::new(example::build_example),
        "file.example_emc" => Box::new(emc::demo::build_emc_example),
        "file.example_mcc" => Box::new(example::mcc::build_mcc_example),
        "file.example_crane" => Box::new(example::crane::build_crane_example),
        "file.example_crane_sim" => Box::new(example::crane_sim::build_crane_sim_example),
        "file.example_plc" => Box::new(example::plc::build_plc_example),
        "file.example_pump" => Box::new(example::pump::build_pump_example),
        "file.example_door" => Box::new(example::door::build_door_example),
        "file.example_hoist_basic" => Box::new(example::hoist_basic::build_hoist_basic_example),
        "file.example_ventilation" => Box::new(example::ventilation::build_ventilation_example),
        "file.example_water" => Box::new(example::water::build_water_example),
        "file.example_hall" => Box::new(example::hall::build_hall_example),
        "file.example_conveyor" => Box::new(example::conveyor::build_conveyor_example),
        "file.example_filling" => Box::new(example::filling::build_filling_example),
        "file.example_site" => Box::new(example::site::build_site_example),
        "file.example_process_site" => Box::new(example::process_site::build_process_site_example),
        "file.new_crane" => Box::new(|doc| {
            template::crane::build_crane_template_on(
                doc,
                "",
                template::crane::CraneOptions::default(),
            )
        }),
        "file.new_mcc" => Box::new(|doc| {
            template::plants::build_plant_template_on(
                doc,
                "",
                template::plants::PlantOptions::new(template::plants::Plant::ControlCentre),
            )
        }),
        "file.new_pump" => Box::new(|doc| {
            template::plants::build_plant_template_on(
                doc,
                "",
                template::plants::PlantOptions::new(template::plants::Plant::PumpStation),
            )
        }),
        _ => return None,
    })
}

/// Builds the project of `id` and draws its first page. Synchronous: the
/// worker calls it, and the tests.
pub(crate) fn compute(id: &str) -> Option<Preview> {
    let build = builder(id)?;
    let mut doc = crate::backend::new_document("Preview").ok()?;
    let changes = build(&mut doc).ok()?;
    drop(changes);
    let project = doc.project();
    let first = project.pages_in_order().first().map(|p| p.id);
    let sheet = first.and_then(|page| {
        let options = PdfOptions {
            pages: PageSet::Pages(vec![page]),
            ..PdfOptions::default()
        };
        let library = novo_symbols::Library::builtin().ok()?;
        let art = novo_editor::art::LibraryArt::new(&library, options.style.symbol);
        let mut reports = novo_reports::LiveReports::standard();
        novo_pdf::draw_sheets(project, &options, &art, &mut reports)
            .ok()?
            .into_iter()
            .next()
            .map(|s| PreviewSheet {
                size_mm: s.size_mm,
                ops: s.ops,
            })
    });
    let cabinet = project
        .all::<novo_core::Structure>()
        .filter(|s| s.enclosure)
        .find_map(|s| novo_layout::model::enclosure_of(project, s.id))
        .map(|e| (e.width, e.height, e.depth));
    Some(Preview {
        sheet,
        pages: project.pages().count(),
        devices: project.devices().count(),
        wires: project.wires().count(),
        cabinet,
    })
}

#[derive(Default)]
struct Store {
    done: HashMap<String, Option<Arc<Preview>>>,
    queue: VecDeque<String>,
    working: bool,
}

fn store() -> &'static Mutex<Store> {
    static STORE: OnceLock<Mutex<Store>> = OnceLock::new();
    STORE.get_or_init(Default::default)
}

/// Asks for the previews of `ids`, the first one first. Starts the worker
/// when it is idle; a preview already drawn or queued is left alone, only
/// moved to the front when it is `urgent`.
pub(crate) fn request(ctx: &egui::Context, ids: &[&str], urgent: Option<&str>) {
    let mut s = store().lock().unwrap_or_else(|e| e.into_inner());
    for id in ids {
        if !s.done.contains_key(*id) && !s.queue.iter().any(|q| q == id) {
            s.queue.push_back((*id).to_owned());
        }
    }
    if let Some(id) = urgent
        && let Some(at) = s.queue.iter().position(|q| q == id)
        && let Some(item) = s.queue.remove(at)
    {
        s.queue.push_front(item);
    }
    if s.working || s.queue.is_empty() {
        return;
    }
    s.working = true;
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        loop {
            let next = {
                let mut s = store().lock().unwrap_or_else(|e| e.into_inner());
                match s.queue.pop_front() {
                    Some(id) => id,
                    None => {
                        s.working = false;
                        return;
                    }
                }
            };
            let result = super::preview_cache::load_or_compute(&next).map(Arc::new);
            store()
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .done
                .insert(next, result);
            ctx.request_repaint();
        }
    });
}

/// What is known of `id`: `Some(Some(_))` drawn, `Some(None)` could not be
/// drawn, `None` not yet.
pub(crate) fn get(id: &str) -> Option<Option<Arc<Preview>>> {
    store()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .done
        .get(id)
        .cloned()
}

/// Paints `sheet` as a paper that fits `area` (centred, aspect kept), with
/// every line and, when they are big enough to read, every label.
pub(crate) fn paint_sheet(painter: &egui::Painter, area: Rect, sheet: &PreviewSheet) {
    let (w, h) = sheet.size_mm;
    if w <= 0.0 || h <= 0.0 || area.width() < 4.0 || area.height() < 4.0 {
        return;
    }
    let k = (area.width() / w).min(area.height() / h);
    let paper = Rect::from_center_size(area.center(), vec2(w, h) * k);
    painter.rect_filled(paper, 1.0, novo_theme::paper::PAPER);
    let clip = painter.with_clip_rect(paper);
    let map = |p: Vec2| -> Pos2 { paper.min + vec2(p.x, p.y) * k };
    let ink = |c: novo_canvas::Color| {
        let [r, g, b, a] = c.0;
        novo_theme::paper::rgba(r, g, b, a)
    };
    for op in &sheet.ops {
        match op {
            DrawOp::Primitive(p) => {
                crate::app::print_preview::paint_primitive(&clip, p, &map, k, &ink)
            }
            DrawOp::Label(l) => crate::app::print_preview::paint_label(&clip, l, &map, k, &ink),
        }
    }
    painter.rect_stroke(
        paper,
        1.0,
        Stroke::new(1.0, novo_theme::paper::INK_FAINT),
        egui::StrokeKind::Outside,
    );
}

/// How many columns the cards take and how wide each is, so the list fills
/// `width` and, when it can, `height` too without a scrollbar: the biggest
/// cards (at most [`MAX_CARD`] wide) that still all fit, else the smallest
/// readable ones, which scroll. `groups` holds the card count of each
/// section.
pub(crate) fn grid(width: f32, height: f32, groups: &[usize], gap: f32) -> (usize, f32) {
    let width = width.max(MIN_CARD);
    let cols_for = |c: usize| (width - gap * (c as f32 - 1.0)) / c as f32;
    let first = (1..=12).find(|&c| cols_for(c) <= MAX_CARD).unwrap_or(12);
    let needed = |c: usize| -> f32 {
        let w = cols_for(c);
        groups
            .iter()
            .map(|n| {
                let rows = n.div_ceil(c) as f32;
                HEADER + rows * (card_height(w) + gap)
            })
            .sum()
    };
    let mut best = first;
    let mut fits = false;
    for c in first..=12 {
        if cols_for(c) < MIN_CARD {
            break;
        }
        best = c;
        if needed(c) <= height {
            fits = true;
            break;
        }
    }
    let _ = fits;
    (best, cols_for(best))
}

pub(crate) const MIN_CARD: f32 = 210.0;
pub(crate) const MAX_CARD: f32 = 440.0;
/// A section's heading with the space around it.
pub(crate) const HEADER: f32 = 34.0;

/// The height of a card of width `w`: the icon, the title and two lines of
/// description, growing with the card.
pub(crate) fn card_height(w: f32) -> f32 {
    (w * 0.3).clamp(66.0, 124.0).round()
}

/// Title and description sizes of a card of width `w`: bigger cards read
/// bigger.
pub(crate) fn type_sizes(w: f32) -> (f32, f32) {
    ((w / 22.0).clamp(13.0, 19.0), (w / 31.0).clamp(11.0, 14.0))
}
