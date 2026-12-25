//! The model behind the conveyor designer: a line as a list of sections you add, move and change,
//! the four steps (start, design, check, deliver) with going back that loses nothing, undo and
//! redo of every edit, the facts that change under the preview, and the strip painter that draws
//! the line to scale as plain shapes.
//!
//! The model has no screen in it. The window draws the shapes, the table fallback edits the same
//! sections, and the wizards of the kit read the same rows. Nothing is written to a project until
//! the deliver step says so; [`Design::rows`] gives the belt rows the line generator takes.
//!
//! Figures are planning values (estimate), as in the engines this model calls.

use super::belt::{BeltLoad, Support, size};
use super::zones::{BeltInfo, ZoneRules, plan as zone_plan};
use crate::lineup::BeltRow;

/// What a section is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Belt,
    Roller,
    /// A zero-pressure accumulation stretch (zones of one item each).
    ZeroPressure,
    Lift,
    Turntable,
    /// A sorter stretch: a scanner and diverters along a belt.
    Sorter,
    /// Where a feeder joins the line.
    Merge,
}

impl Kind {
    pub fn word(self) -> &'static str {
        match self {
            Kind::Belt => "belt",
            Kind::Roller => "roller conveyor",
            Kind::ZeroPressure => "zero-pressure zone",
            Kind::Lift => "lift",
            Kind::Turntable => "turntable",
            Kind::Sorter => "sorter",
            Kind::Merge => "merge",
        }
    }

    /// Whether the line generator draws this section as a belt with a motor feeder.
    pub fn is_belt(self) -> bool {
        matches!(
            self,
            Kind::Belt | Kind::Roller | Kind::ZeroPressure | Kind::Sorter | Kind::Merge
        )
    }
}

/// One section of the line.
#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    pub kind: Kind,
    pub name: String,
    pub length_m: f64,
    pub width_mm: f64,
    pub speed_m_s: f64,
    pub load_kg_per_m: f64,
    pub incline_deg: f64,
    pub support: Support,
    pub sensor: bool,
    /// A person can reach the section (needs a pull cord when not guarded).
    pub accessible: bool,
}

impl Section {
    pub fn new(kind: Kind, name: &str) -> Self {
        let (length_m, speed) = match kind {
            Kind::Lift | Kind::Turntable => (1.2, 0.5),
            Kind::Merge => (1.5, 0.5),
            Kind::Sorter => (6.0, 0.8),
            _ => (6.0, 0.5),
        };
        Section {
            kind,
            name: name.to_owned(),
            length_m,
            width_mm: 500.0,
            speed_m_s: speed,
            load_kg_per_m: 15.0,
            incline_deg: 0.0,
            support: Support::Rollers,
            sensor: matches!(kind, Kind::Belt | Kind::ZeroPressure | Kind::Roller),
            accessible: true,
        }
    }
}

/// The line being designed.
#[derive(Debug, Clone, PartialEq)]
pub struct Design {
    pub name: String,
    pub sections: Vec<Section>,
    /// Item length and the gap in front of each, mm (for the throughput fact).
    pub item_mm: f64,
    pub gap_mm: f64,
}

impl Design {
    pub fn empty(name: &str) -> Self {
        Design {
            name: name.to_owned(),
            sections: Vec::new(),
            item_mm: 400.0,
            gap_mm: 600.0,
        }
    }

    /// The belt rows the line generator takes, in flow order.
    pub fn rows(&self) -> Vec<BeltRow> {
        self.sections
            .iter()
            .filter(|s| s.kind.is_belt())
            .map(|s| BeltRow {
                name: s.name.clone(),
                length_m: s.length_m,
                width_mm: s.width_mm,
                speed_m_s: s.speed_m_s,
                load_kg_per_m: s.load_kg_per_m,
                incline_deg: s.incline_deg,
                support: match s.support {
                    Support::Rollers => "rollers".into(),
                    Support::Slider => "slider".into(),
                },
                drive: "auto".into(),
                motor_kw: 0.0,
                sensor: s.sensor,
                cable_m: 12.0,
            })
            .collect()
    }

    pub fn total_length_m(&self) -> f64 {
        self.sections.iter().map(|s| s.length_m).sum()
    }
}

/// The facts shown under the preview.
#[derive(Debug, Clone, PartialEq)]
pub struct Facts {
    pub sections: usize,
    pub length_m: f64,
    /// Sum of the sized motors of the belt sections, kW.
    pub motor_kw: f64,
    /// Items per minute the first belt section carries at the item pitch.
    pub items_per_min: f64,
}

/// How serious a finding is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    /// The line cannot be created.
    Blocks,
    Warns,
}

/// A finding of the check step.
#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    pub section: Option<usize>,
    pub severity: Severity,
    pub text: String,
}

fn load_of(s: &Section) -> BeltLoad {
    BeltLoad {
        length_m: s.length_m,
        width_mm: s.width_mm,
        speed_m_s: s.speed_m_s,
        load_kg_per_m: s.load_kg_per_m,
        incline_deg: s.incline_deg,
        support: s.support,
    }
}

/// The facts of a design.
pub fn facts(d: &Design) -> Facts {
    let motor_kw = d
        .sections
        .iter()
        .filter(|s| s.kind.is_belt())
        .filter_map(|s| size(&load_of(s)).ok().map(|z| z.motor_kw))
        .sum();
    let first_speed = d
        .sections
        .iter()
        .find(|s| s.kind.is_belt())
        .map_or(0.0, |s| s.speed_m_s);
    Facts {
        sections: d.sections.len(),
        length_m: d.total_length_m(),
        motor_kw,
        items_per_min: super::belt::items_per_minute(first_speed, d.item_mm, d.gap_mm),
    }
}

/// The check step: what stops the line, what to look at.
pub fn check(d: &Design) -> Vec<Finding> {
    let mut out = Vec::new();
    if d.sections.is_empty() {
        out.push(Finding {
            section: None,
            severity: Severity::Blocks,
            text: "the line has no sections yet".into(),
        });
        return out;
    }
    if d.sections.iter().filter(|s| s.kind.is_belt()).count() > super::MAX_BELTS {
        out.push(Finding {
            section: None,
            severity: Severity::Blocks,
            text: format!(
                "a line takes at most {} belts; make a second line",
                super::MAX_BELTS
            ),
        });
    }
    for (k, s) in d.sections.iter().enumerate() {
        if s.kind.is_belt()
            && let Err(e) = size(&load_of(s))
        {
            out.push(Finding {
                section: Some(k),
                severity: Severity::Blocks,
                text: format!("{}: {e}", s.name),
            });
        }
        if s.kind == Kind::Merge && k == 0 {
            out.push(Finding {
                section: Some(k),
                severity: Severity::Warns,
                text: format!("{} is a merge but nothing feeds it before it", s.name),
            });
        }
    }
    let infos: Vec<BeltInfo> = d
        .sections
        .iter()
        .filter(|s| s.kind.is_belt())
        .map(|s| BeltInfo {
            name: s.name.clone(),
            length_m: s.length_m,
            speed_m_s: s.speed_m_s,
            accessible: s.accessible,
        })
        .collect();
    if let Ok(p) = zone_plan(&infos, &ZoneRules::default()) {
        for f in p.findings {
            out.push(Finding {
                section: None,
                severity: Severity::Warns,
                text: f.text,
            });
        }
    }
    out
}

/// The four steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Start,
    Design,
    Check,
    Deliver,
}

/// The designer: the design with its history and the current step.
#[derive(Debug, Clone, PartialEq)]
pub struct Designer {
    pub step: Step,
    design: Design,
    undo: Vec<Design>,
    redo: Vec<Design>,
}

impl Designer {
    pub fn new(design: Design) -> Self {
        Designer {
            step: Step::Start,
            design,
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    pub fn design(&self) -> &Design {
        &self.design
    }

    /// Every edit goes through here: one undo step per call.
    pub fn edit(&mut self, f: impl FnOnce(&mut Design)) {
        let before = self.design.clone();
        f(&mut self.design);
        if self.design != before {
            self.undo.push(before);
            self.redo.clear();
        }
    }

    pub fn add(&mut self, at: usize, s: Section) {
        self.edit(|d| {
            let at = at.min(d.sections.len());
            d.sections.insert(at, s);
        });
    }

    pub fn remove(&mut self, at: usize) {
        self.edit(|d| {
            if at < d.sections.len() {
                d.sections.remove(at);
            }
        });
    }

    /// Move a section from one place to another.
    pub fn move_section(&mut self, from: usize, to: usize) {
        self.edit(|d| {
            if from < d.sections.len() {
                let s = d.sections.remove(from);
                let to = to.min(d.sections.len());
                d.sections.insert(to, s);
            }
        });
    }

    pub fn undo(&mut self) -> bool {
        match self.undo.pop() {
            Some(prev) => {
                self.redo.push(std::mem::replace(&mut self.design, prev));
                true
            }
            None => false,
        }
    }

    pub fn redo(&mut self) -> bool {
        match self.redo.pop() {
            Some(next) => {
                self.undo.push(std::mem::replace(&mut self.design, next));
                true
            }
            None => false,
        }
    }

    /// Go to a step. Any step can be visited from any other and nothing is lost on the way, except
    /// that Deliver is only open when the check has no blocking finding.
    pub fn go(&mut self, to: Step) -> Result<(), String> {
        if to == Step::Deliver
            && let Some(f) = check(&self.design)
                .into_iter()
                .find(|f| f.severity == Severity::Blocks)
        {
            return Err(f.text);
        }
        self.step = to;
        Ok(())
    }
}

/// A shape of the strip, in strip units (x in pixels along the line, y in pixels, y down).
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// A section body.
    Body {
        section: usize,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
    },
    /// The belt surface of an inclined section, from the left end to the right end.
    Slope {
        section: usize,
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
    },
    /// A sensor tick at the end of a section.
    Sensor { section: usize, x: f64, y: f64 },
    /// A label under a section.
    Label {
        section: usize,
        x: f64,
        y: f64,
        text: String,
    },
}

/// Draw the design to scale into a strip `width_px` wide. Sections sit end to end; a gap of
/// 4 px keeps neighbours apart; an incline lifts the right end by the rise of the section scaled
/// like the length (limited to 40 px).
pub fn strip(d: &Design, width_px: f64) -> Vec<Shape> {
    let mut out = Vec::new();
    let total = d.total_length_m();
    if d.sections.is_empty() || total <= 0.0 || width_px <= 0.0 {
        return out;
    }
    let gaps = 4.0 * (d.sections.len().saturating_sub(1)) as f64;
    let scale = ((width_px - gaps).max(1.0)) / total;
    let base_y = 60.0;
    let mut x = 0.0;
    for (k, s) in d.sections.iter().enumerate() {
        let w = (s.length_m * scale).max(2.0);
        let rise = (s.length_m * s.incline_deg.to_radians().sin() * scale).clamp(-40.0, 40.0);
        let h = match s.kind {
            Kind::Lift => 30.0,
            Kind::Turntable => 12.0,
            _ => 10.0,
        };
        out.push(Shape::Body {
            section: k,
            x,
            y: base_y - h,
            w,
            h,
        });
        if rise.abs() > 0.5 {
            out.push(Shape::Slope {
                section: k,
                x0: x,
                y0: base_y - h,
                x1: x + w,
                y1: base_y - h - rise,
            });
        }
        if s.sensor {
            out.push(Shape::Sensor {
                section: k,
                x: x + w,
                y: base_y - h,
            });
        }
        out.push(Shape::Label {
            section: k,
            x: x + w / 2.0,
            y: base_y + 12.0,
            text: s.name.clone(),
        });
        x += w + 4.0;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line() -> Designer {
        let mut d = Designer::new(Design::empty("Test line"));
        d.add(0, Section::new(Kind::Belt, "Infeed"));
        d.add(1, Section::new(Kind::Sorter, "Sorter"));
        d.add(2, Section::new(Kind::Belt, "Outfeed"));
        d
    }

    #[test]
    fn sections_are_added_in_order_and_each_edit_is_one_undo_step() {
        let mut d = line();
        let names: Vec<_> = d
            .design()
            .sections
            .iter()
            .map(|s| s.name.as_str())
            .collect();
        assert_eq!(names, ["Infeed", "Sorter", "Outfeed"]);
        assert!(d.undo());
        assert_eq!(d.design().sections.len(), 2);
        assert!(d.redo());
        assert_eq!(d.design().sections.len(), 3);
    }

    #[test]
    fn a_new_edit_clears_redo_and_an_unchanged_edit_adds_no_step() {
        let mut d = line();
        d.undo();
        d.add(2, Section::new(Kind::Lift, "Lift"));
        assert!(!d.redo());
        let before = d.design().clone();
        d.edit(|_| {});
        d.undo();
        assert_ne!(d.design(), &before, "the no-op did not eat an undo step");
    }

    #[test]
    fn moving_a_section_reorders_and_undoes() {
        let mut d = line();
        d.move_section(2, 0);
        assert_eq!(d.design().sections[0].name, "Outfeed");
        d.undo();
        assert_eq!(d.design().sections[0].name, "Infeed");
    }

    #[test]
    fn only_belt_like_sections_become_generator_rows() {
        let mut d = line();
        d.add(1, Section::new(Kind::Lift, "Lift"));
        let rows = d.design().rows();
        assert_eq!(rows.len(), 3);
        assert!(rows.iter().all(|r| r.name != "Lift"));
    }

    #[test]
    fn facts_sum_the_motors_and_give_the_rate() {
        let d = line();
        let f = facts(d.design());
        assert_eq!(f.sections, 3);
        assert!((f.length_m - 18.0).abs() < 1e-9);
        assert!(f.motor_kw > 0.0);
        // 0.5 m/s over a 1.0 m pitch = 30 per minute
        assert!((f.items_per_min - 30.0).abs() < 1e-9);
    }

    #[test]
    fn an_empty_line_blocks_deliver_and_the_text_says_why() {
        let mut d = Designer::new(Design::empty("x"));
        let e = d.go(Step::Deliver).unwrap_err();
        assert!(e.contains("no sections"));
        assert_eq!(d.step, Step::Start);
        assert!(d.go(Step::Design).is_ok());
        assert!(d.go(Step::Check).is_ok());
    }

    #[test]
    fn a_good_line_opens_deliver_and_going_back_loses_nothing() {
        let mut d = line();
        assert!(d.go(Step::Deliver).is_ok());
        assert!(d.go(Step::Design).is_ok());
        assert_eq!(d.design().sections.len(), 3);
    }

    #[test]
    fn a_belt_that_cannot_be_sized_blocks_with_its_name() {
        let mut d = line();
        d.edit(|x| x.sections[0].length_m = 0.0);
        let f = check(d.design());
        assert!(
            f.iter()
                .any(|f| f.severity == Severity::Blocks && f.text.contains("Infeed")),
            "{f:?}"
        );
    }

    #[test]
    fn a_fast_belt_gets_a_run_on_warning_but_does_not_block() {
        let mut d = line();
        d.edit(|x| x.sections[0].speed_m_s = 2.0);
        let f = check(d.design());
        assert!(
            f.iter()
                .any(|f| f.severity == Severity::Warns && f.text.contains("runs on"))
        );
        assert!(f.iter().all(|f| f.severity != Severity::Blocks));
    }

    #[test]
    fn a_merge_at_the_start_is_flagged() {
        let mut d = Designer::new(Design::empty("x"));
        d.add(0, Section::new(Kind::Merge, "Merge"));
        let f = check(d.design());
        assert!(f.iter().any(|f| f.text.contains("nothing feeds it")));
    }

    #[test]
    fn the_strip_is_to_scale_and_fits_its_width() {
        let d = line();
        let shapes = strip(d.design(), 604.0);
        let bodies: Vec<_> = shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Body { x, w, .. } => Some((*x, *w)),
                _ => None,
            })
            .collect();
        assert_eq!(bodies.len(), 3);
        // three equal sections of 6 m: (604 - 8) / 18 px per m
        assert!((bodies[0].1 - 6.0 * 596.0 / 18.0).abs() < 1e-9);
        let (lx, lw) = bodies[2];
        assert!(lx + lw <= 604.0 + 1e-9);
    }

    #[test]
    fn an_incline_draws_a_slope_and_a_sensor_a_tick() {
        let mut d = line();
        d.edit(|x| x.sections[0].incline_deg = 10.0);
        let shapes = strip(d.design(), 600.0);
        assert!(
            shapes
                .iter()
                .any(|s| matches!(s, Shape::Slope { section: 0, y1, y0, .. } if y1 < y0))
        );
        assert!(
            shapes
                .iter()
                .any(|s| matches!(s, Shape::Sensor { section: 0, .. }))
        );
    }

    #[test]
    fn an_empty_design_draws_nothing() {
        assert!(strip(&Design::empty("x"), 600.0).is_empty());
    }
}
