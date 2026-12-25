//! The single-line diagram of the whole site: the supply, the boards, their feeders and every
//! load, with the protective device and cable of each run.
//!
//! The diagram is a tree drawn top down, in millimetres with `y` growing downwards. It is built
//! from the load balance and the cable schedule, so it always says the same as those lists. It
//! is a plan view of the distribution, not a schematic: one line stands for all conductors.

use std::collections::BTreeSet;

use super::cables::{Cable, Purpose, Schedule};
use super::load::{Board, LoadBalance};
use crate::model::{InstanceId, Site};

/// Width given to one load.
const COLUMN: f64 = 34.0;
/// Height from a bus to the loads below it.
const DROP: f64 = 58.0;
const BOX_H: f64 = 14.0;
const MARGIN: f64 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    Start,
    Middle,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Text {
    pub x: f64,
    pub y: f64,
    pub size: f64,
    pub anchor: Anchor,
    pub text: String,
    /// Draw it as a warning (an overloaded feeder, a missing cable size).
    pub warn: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Diagram {
    pub width: f64,
    pub height: f64,
    /// Straight lines `((x1, y1), (x2, y2))`.
    pub lines: Vec<((f64, f64), (f64, f64))>,
    /// Outlined boxes `(x, y, width, height)`.
    pub boxes: Vec<(f64, f64, f64, f64)>,
    /// Circles `(x, y, radius)`.
    pub circles: Vec<(f64, f64, f64)>,
    pub texts: Vec<Text>,
}

impl Diagram {
    fn line(&mut self, a: (f64, f64), b: (f64, f64)) {
        self.lines.push((a, b));
    }
    fn text(&mut self, x: f64, y: f64, size: f64, anchor: Anchor, text: impl Into<String>) {
        self.texts.push(Text {
            x,
            y,
            size,
            anchor,
            text: text.into(),
            warn: false,
        });
    }
    fn warn(&mut self, x: f64, y: f64, size: f64, anchor: Anchor, text: impl Into<String>) {
        self.text(x, y, size, anchor, text);
        if let Some(t) = self.texts.last_mut() {
            t.warn = true;
        }
    }

    /// The diagram as a standalone SVG document.
    pub fn to_svg(&self) -> String {
        let mut out = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}mm\" height=\"{h}mm\" viewBox=\"0 0 {w} {h}\">\n<rect width=\"100%\" height=\"100%\" fill=\"white\"/>\n",
            w = self.width,
            h = self.height
        );
        for ((x1, y1), (x2, y2)) in &self.lines {
            out.push_str(&format!(
                "<line x1=\"{x1:.2}\" y1=\"{y1:.2}\" x2=\"{x2:.2}\" y2=\"{y2:.2}\" stroke=\"black\" stroke-width=\"0.35\"/>\n"
            ));
        }
        for (x, y, w, h) in &self.boxes {
            out.push_str(&format!(
                "<rect x=\"{x:.2}\" y=\"{y:.2}\" width=\"{w:.2}\" height=\"{h:.2}\" fill=\"white\" stroke=\"black\" stroke-width=\"0.35\"/>\n"
            ));
        }
        for (x, y, r) in &self.circles {
            out.push_str(&format!(
                "<circle cx=\"{x:.2}\" cy=\"{y:.2}\" r=\"{r:.2}\" fill=\"white\" stroke=\"black\" stroke-width=\"0.35\"/>\n"
            ));
        }
        for t in &self.texts {
            let anchor = match t.anchor {
                Anchor::Start => "start",
                Anchor::Middle => "middle",
            };
            let colour = if t.warn { "#b00020" } else { "black" };
            let body = t
                .text
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
            out.push_str(&format!(
                "<text x=\"{:.2}\" y=\"{:.2}\" font-size=\"{}\" font-family=\"sans-serif\" text-anchor=\"{anchor}\" fill=\"{colour}\">{body}</text>\n",
                t.x, t.y, t.size
            ));
        }
        out.push_str("</svg>\n");
        out
    }
}

struct Draw<'a> {
    site: &'a Site,
    balance: &'a LoadBalance,
    schedule: &'a Schedule,
    out: Diagram,
    seen: BTreeSet<InstanceId>,
}

impl Draw<'_> {
    fn board(&self, id: InstanceId) -> Option<&Board> {
        self.balance.boards.iter().find(|b| b.instance == id)
    }

    fn cable(&self, from: InstanceId, to: InstanceId) -> Option<&Cable> {
        self.schedule
            .cables
            .iter()
            .find(|c| c.purpose == Purpose::Power && c.from == from && c.to == to)
    }

    /// Columns the subtree of a board takes.
    fn width_of(&self, id: InstanceId, path: &mut BTreeSet<InstanceId>) -> f64 {
        let Some(b) = self.board(id) else {
            return 1.0;
        };
        if !path.insert(id) {
            return 1.0;
        }
        let n: f64 = b
            .feeders
            .iter()
            .flat_map(|f| f.loads.iter())
            .map(|l| self.width_of(l.instance, path))
            .sum();
        path.remove(&id);
        n.max(2.0)
    }

    /// The protective device and the cable written beside a run that ends at `(x, y)`.
    fn run_label(&mut self, x: f64, y: f64, from: InstanceId, to: InstanceId) {
        let Some(c) = self.cable(from, to).cloned() else {
            return;
        };
        if let Some(a) = c.device_a {
            self.out.boxes.push((x - 2.5, y - 26.0, 5.0, 8.0));
            self.out.line((x - 2.5, y - 18.0), (x + 2.5, y - 26.0));
            self.out
                .text(x + 3.5, y - 20.0, 2.6, Anchor::Start, format!("{a:.0} A"));
        }
        let length = c.length_m.map_or(String::new(), |m| format!("{m:.0} m"));
        self.out
            .text(x + 1.5, y - 12.0, 2.4, Anchor::Start, &c.number);
        self.out
            .text(x + 1.5, y - 8.5, 2.4, Anchor::Start, c.size());
        self.out.text(x + 1.5, y - 5.0, 2.4, Anchor::Start, length);
        if c.section_mm2.is_none() {
            self.out
                .warn(x + 1.5, y - 1.5, 2.4, Anchor::Start, "size by hand");
        }
    }

    /// Draws a board with its box top at `(centre, top)` over `columns` columns from `left`.
    fn draw_board(&mut self, id: InstanceId, left: f64, top: f64, columns: f64) {
        let Some(b) = self.board(id).cloned() else {
            return;
        };
        if !self.seen.insert(id) {
            return;
        }
        let width = columns * COLUMN;
        let centre = left + width / 2.0;
        let box_w = (COLUMN * 1.7).min(width);
        self.out
            .boxes
            .push((centre - box_w / 2.0, top, box_w, BOX_H));
        self.out.text(
            centre,
            top + 5.5,
            3.2,
            Anchor::Middle,
            format!("{} {}", b.tag, b.name),
        );
        self.out.text(
            centre,
            top + 10.5,
            2.6,
            Anchor::Middle,
            format!("{:.1} kVA, {:.0} A", b.demand_kva, b.incomer_a),
        );
        let loads: usize = b.feeders.iter().map(|f| f.loads.len()).sum();
        if loads == 0 {
            return;
        }
        let bus_y = top + BOX_H + 6.0;
        self.out.line((centre, top + BOX_H), (centre, bus_y));
        let mut at = left;
        for f in &b.feeders {
            if f.loads.is_empty() {
                continue;
            }
            let start = at;
            let mut xs = Vec::new();
            for l in &f.loads {
                let mut path = BTreeSet::new();
                let w = self.width_of(l.instance, &mut path);
                let x = at + w * COLUMN / 2.0;
                xs.push((l, x, at, w));
                at += w * COLUMN;
            }
            // One bus per feeder, with its voltage and use.
            let first = xs.first().map_or(start, |p| p.1);
            let last = xs.last().map_or(start, |p| p.1);
            let fy = bus_y + 6.0;
            let mid = (first + last) / 2.0;
            self.out.line((centre, bus_y), (mid, bus_y));
            self.out.line((mid, bus_y), (mid, fy));
            self.out.line((first.min(mid), fy), (last.max(mid), fy));
            let label = format!(
                "{:.0} V: {:.0} of {:.0} A",
                f.voltage_v, f.demand_a, f.capacity_a
            );
            if f.demand_a > f.capacity_a {
                self.out.warn(first, fy - 1.5, 2.6, Anchor::Start, label);
            } else {
                self.out.text(first, fy - 1.5, 2.6, Anchor::Start, label);
            }
            let load_top = fy + DROP - 24.0;
            for (l, x, l_left, w) in xs {
                self.out.line((x, fy), (x, load_top));
                self.run_label(x, load_top, id, l.instance);
                if self.board(l.instance).is_some() {
                    self.draw_board(l.instance, l_left, load_top, w);
                } else {
                    self.draw_load(l.instance, x, load_top, l.rated_a);
                }
            }
        }
    }

    fn draw_load(&mut self, id: InstanceId, x: f64, top: f64, amps: f64) {
        let Some(i) = self.site.instances.get(&id) else {
            return;
        };
        let module = i.snapshot.module_id.as_str();
        let motor = ["motor", "pump", "belt", "conveyor", "fan", "crane"]
            .iter()
            .any(|w| module.contains(w));
        if motor {
            self.out.circles.push((x, top + 5.0, 5.0));
            self.out.text(x, top + 6.5, 4.0, Anchor::Middle, "M");
        } else {
            self.out.boxes.push((x - 5.0, top, 10.0, 10.0));
        }
        let tag = self
            .balance
            .boards
            .iter()
            .flat_map(|b| &b.feeders)
            .flat_map(|f| &f.loads)
            .find(|l| l.instance == id)
            .map(|l| l.tag.clone())
            .unwrap_or_default();
        self.out.text(x, top + 14.5, 2.8, Anchor::Middle, tag);
        self.out
            .text(x, top + 18.0, 2.4, Anchor::Middle, i.name.clone());
        self.out
            .text(x, top + 21.5, 2.4, Anchor::Middle, format!("{amps:.1} A"));
    }

    fn depth_bottom(&self) -> f64 {
        let lines = self.out.lines.iter().map(|(a, b)| a.1.max(b.1));
        let texts = self.out.texts.iter().map(|t| t.y);
        let boxes = self.out.boxes.iter().map(|b| b.1 + b.3);
        lines.chain(texts).chain(boxes).fold(0.0, f64::max)
    }
}

/// The single-line diagram of `site`.
pub fn diagram(site: &Site, balance: &LoadBalance, schedule: &Schedule) -> Diagram {
    let mut draw = Draw {
        site,
        balance,
        schedule,
        out: Diagram::default(),
        seen: BTreeSet::new(),
    };
    let roots: Vec<InstanceId> = balance
        .boards
        .iter()
        .filter(|b| b.fed_by.is_none())
        .map(|b| b.instance)
        .collect();
    let widths: Vec<f64> = roots
        .iter()
        .map(|id| draw.width_of(*id, &mut BTreeSet::new()))
        .collect();
    let total: f64 = widths.iter().sum::<f64>().max(4.0) * COLUMN;
    let centre = MARGIN + total / 2.0;
    let s = &site.supply;
    let transformer = s.transformer_kva.map_or(String::new(), |t| {
        format!(", transformer {:.0} kVA", t.value)
    });
    draw.out.text(
        centre,
        MARGIN,
        3.6,
        Anchor::Middle,
        format!("{}: site single-line diagram", site.name),
    );
    draw.out.text(
        centre,
        MARGIN + 6.0,
        2.8,
        Anchor::Middle,
        format!(
            "Supply {:.0} V, {} phase, {:.0} Hz{transformer}; demand {:.1} kVA",
            s.voltage_v.value, s.phases, s.frequency_hz.value, balance.site_kva
        ),
    );
    // The transformer: two interlocking circles.
    let ty = MARGIN + 14.0;
    draw.out.circles.push((centre, ty, 4.0));
    draw.out.circles.push((centre, ty + 5.0, 4.0));
    let bus = ty + 15.0;
    draw.out.line((centre, ty + 9.0), (centre, bus));
    let mut at = MARGIN + (total - widths.iter().sum::<f64>() * COLUMN) / 2.0;
    let centres: Vec<f64> = widths
        .iter()
        .map(|w| {
            let c = at + w * COLUMN / 2.0;
            at += w * COLUMN;
            c
        })
        .collect();
    if let (Some(first), Some(last)) = (centres.first(), centres.last()) {
        draw.out
            .line((first.min(centre), bus), (last.max(centre), bus));
    }
    let mut at = MARGIN + (total - widths.iter().sum::<f64>() * COLUMN) / 2.0;
    for (i, id) in roots.iter().enumerate() {
        draw.out.line((centres[i], bus), (centres[i], bus + 8.0));
        draw.draw_board(*id, at, bus + 8.0, widths[i]);
        at += widths[i] * COLUMN;
    }
    if roots.is_empty() {
        draw.out.text(
            centre,
            bus + 8.0,
            3.0,
            Anchor::Middle,
            "No distribution board feeds anything yet",
        );
    }
    draw.out.width = total + 2.0 * MARGIN;
    draw.out.height = draw.depth_bottom() + MARGIN;
    draw.out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::PlanData;
    use crate::report::cables::schedule;
    use crate::report::load::load_balance;
    use crate::report::testing::{add, connect, ratings};

    #[test]
    fn a_sub_board_is_drawn_below_its_feeder_with_every_load_and_nothing_outside() {
        let mut site = Site::new("Two boards");
        let main = add(&mut site, "core.board", "Main", 0.0);
        site.instance_mut(main).unwrap().fed_by_mains = true;
        let sub = add(&mut site, "core.board", "Sub", 5000.0);
        let p1 = add(&mut site, "core.pump", "Pump 1", 10_000.0);
        let p2 = add(&mut site, "core.pump", "Pump 2", 20_000.0);
        connect(&mut site, main, "out400", sub, "supply");
        connect(&mut site, sub, "out400", p1, "supply");
        connect(&mut site, sub, "out400", p2, "supply");
        let r = ratings();
        let balance = load_balance(&site, &r);
        let s = schedule(&site, &PlanData::default(), &r, &balance);
        let d = diagram(&site, &balance, &s);
        let words: Vec<&str> = d.texts.iter().map(|t| t.text.as_str()).collect();
        for want in ["-Main Main", "-Sub Sub", "Pump 1", "Pump 2", "W001"] {
            assert!(words.iter().any(|w| w.contains(want)), "{want}: {words:?}");
        }
        let y = |text: &str| d.texts.iter().find(|t| t.text == text).unwrap().y;
        assert!(y("-Sub Sub") > y("-Main Main"));
        for ((x1, y1), (x2, y2)) in &d.lines {
            for (x, y) in [(x1, y1), (x2, y2)] {
                assert!(*x >= 0.0 && *x <= d.width && *y >= 0.0 && *y <= d.height);
            }
        }
        let svg = d.to_svg();
        assert!(svg.starts_with("<svg") && svg.contains("Pump 2"));
    }

    #[test]
    fn a_site_without_a_board_says_so() {
        let mut site = Site::new("Empty");
        add(&mut site, "core.pump", "Pump", 0.0);
        let r = ratings();
        let balance = load_balance(&site, &r);
        let s = schedule(&site, &PlanData::default(), &r, &balance);
        let d = diagram(&site, &balance, &s);
        assert!(
            d.texts
                .iter()
                .any(|t| t.text.contains("No distribution board"))
        );
    }
}
