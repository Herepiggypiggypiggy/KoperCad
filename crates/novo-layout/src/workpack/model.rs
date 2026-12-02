//! Part of the former single-file `workpack.rs`; no behaviour change.

use super::*;

/// What the cut list's size column carries between a wire's size and the cable
/// it is a core of: `1.5 mm2 black core =A1-W1`.
pub const CORE_MARK: &str = " core ";

/// Wire rows on one card; more wires continue on the next card.
pub const WIRES_PER_CARD: usize = 9;
/// Label rows on one card.
pub const LABELS_PER_CARD: usize = 12;
/// Wires listed on a device card before "and n more".
pub const WIRES_ON_DEVICE_CARD: usize = 6;
/// Clipped devices the rail card names in words; all of them are drawn.
pub const CLIPS_LISTED: usize = 6;

/// One wire to cut, as the cut list gives it.
#[derive(Debug, Clone, PartialEq)]
pub struct WireCut {
    pub number: String,
    pub from: String,
    pub to: String,
    /// Size and colour, `1.5 mm2 black`.
    pub kind: String,
    /// Length to cut in mm, end allowances included.
    pub cut_mm: f64,
    /// The length is an estimate, not routed through the ducts.
    pub estimated: bool,
    /// What each end adds to the routed length (strip plus ferrule collar
    /// or lug barrel, the project's wire rules), mm; already in `cut_mm`.
    /// `None` when the cut list gave none.
    pub end_mm: Option<f64>,
    /// `ferrule` or `lug` when the allowance says which (the wire rules give
    /// the two different values), else empty.
    pub fitting: &'static str,
    /// Which of several wires carrying this number this is, `(1, 2)`: a
    /// number runs on through a terminal, so two rows can share it. `None`
    /// when the number is used once.
    pub part: Option<(usize, usize)>,
    /// The insulation to strip at the `from` end and at the `to` end, mm,
    /// as the cut list's own wire-cut jobs decide it (the part's or the
    /// wire's stated length first, else the typical one for the size).
    /// `None` when the size is not known.
    pub strip_from_mm: Option<f64>,
    pub strip_to_mm: Option<f64>,
    /// Where the strip length came from: `typical`, `part` or `stated`;
    /// empty when there is none.
    pub strip_basis: &'static str,
    /// The ferrule to pick from the box, as the project's ferrule standard
    /// gives it for this size: `1.5 mm2 black, 8 mm`, `lug` for a lug end;
    /// empty when the size is not known.
    pub ferrule: String,
}

impl WireCut {
    /// The cable this wire is a core of, if it is one.
    pub fn cable(&self) -> Option<&str> {
        self.kind.split(CORE_MARK).nth(1)
    }

    /// `1 of 2` for a number used on several wires, empty otherwise.
    pub fn part_text(&self) -> String {
        self.part
            .map(|(i, n)| format!("{i} of {n}"))
            .unwrap_or_default()
    }

    /// `strip 10 mm typ.` (`part`, `stated` for the others), `strip 8 / 10 mm`
    /// from end / to end when the ends differ; empty without a strip length
    /// and for a lug, whose barrel length counts, not a strip length.
    pub fn strip_text(&self) -> String {
        if self.fitting == "lug" {
            return String::new();
        }
        let word = match self.strip_basis {
            "typical" => "typ.",
            other => other,
        };
        self.strip_with(word)
    }

    pub(super) fn strip_with(&self, word: &str) -> String {
        let say = |v: Option<f64>| v.map_or("?".to_owned(), mm);
        let word = if word.is_empty() {
            String::new()
        } else {
            format!(" {word}")
        };
        match (self.strip_from_mm, self.strip_to_mm) {
            (None, None) => String::new(),
            (Some(a), Some(b)) if (a - b).abs() < 0.05 => format!("strip {} mm{word}", mm(a)),
            // The ends differ, or one is not known: both, with the source.
            (a, b) => format!("strip {}/{} mm{word}", say(a), say(b)),
        }
    }

    /// `10 mm ferrule`, `20 mm lug`, `10 mm` when the fitting is not known,
    /// empty without an allowance.
    pub fn end_text(&self) -> String {
        match self.end_mm {
            Some(e) if e > 0.0 => {
                if self.fitting.is_empty() {
                    format!("{} mm", mm(e))
                } else {
                    format!("{} mm {}", mm(e), self.fitting)
                }
            }
            _ => String::new(),
        }
    }
}

/// The wires of one group of the build order (a circuit), in the order they
/// are to be run.
#[derive(Debug, Clone, PartialEq)]
pub struct WireGroup {
    /// `Power`, `Control`.
    pub title: String,
    pub wires: Vec<WireCut>,
}

/// A hole of a hand template, in the template's own millimetres (y down).
#[derive(Debug, Clone, PartialEq)]
pub struct TemplateHole {
    pub x: f64,
    pub y: f64,
    pub dia: f64,
    /// Number on the tiled drilling template, 0 if none.
    pub no: usize,
}

/// The cut-out of a hand template, centre in template millimetres.
#[derive(Debug, Clone, PartialEq)]
pub struct TemplateCutout {
    pub shape: CutoutShape,
    pub x: f64,
    pub y: f64,
}

/// A device clipped on a rail strip: where it sits along the rail.
#[derive(Debug, Clone, PartialEq)]
pub struct TemplateClip {
    /// Distance of the device's start from the rail's start, mm.
    pub at: f64,
    /// Its extent along the rail, mm.
    pub len: f64,
    /// The device tag as shown on the drawing.
    pub tag: String,
}

impl TemplateClip {
    /// The short designation drawn on the strip: `K1` of `=A1+CAB1-K1`.
    pub fn short(&self) -> &str {
        self.tag.rsplit('-').next().unwrap_or(&self.tag)
    }
}

/// What a hand template shows: a frame of `width` x `height` mm with holes.
#[derive(Debug, Clone, PartialEq)]
pub struct Template {
    pub width: f64,
    pub height: f64,
    /// Caption: `Rail R1, 400 mm` or `-K1 footprint`.
    pub caption: String,
    /// Where the template's top left goes, in words.
    pub origin: String,
    /// The frame is a DIN rail (drawn with its centre line).
    pub rail: bool,
    pub holes: Vec<TemplateHole>,
    pub cutout: Option<TemplateCutout>,
    /// Devices clipped on this rail strip, left to right.
    pub clips: Vec<TemplateClip>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardKind {
    Rail,
    Duct,
    /// A device clipped on a rail.
    Clip,
    /// A device screwed to a surface.
    Screw,
    Wires,
    Labels,
    /// A cut-out in a wall or the door (a grille or a fan); outside the
    /// build order, so its step numbers are 0.
    Opening,
    /// Wires with no end inside the plated cabinet (supply and field wires):
    /// not a build order step, so its step numbers are 0.
    Outside,
    /// The cut-and-label strip of a wire group: its wires longest first with
    /// ferrule, and the marker to cut and wrap on each. Outside the build
    /// order (steps 0): the wires are cut before they are run.
    Strips,
}

/// One half page of the pack.
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    pub kind: CardKind,
    /// First and last build order step the card covers.
    pub steps: (usize, usize),
    /// Steps in the whole build order.
    pub total: usize,
    pub phase: Phase,
    pub mark: String,
    pub text: String,
    pub tools: Vec<String>,
    pub template: Option<Template>,
    /// Hole and position lines, in print order.
    pub dims: Vec<String>,
    pub wires: Vec<WireCut>,
    /// Wires beyond the ones listed.
    pub wires_more: usize,
    /// Label texts of a label card.
    pub labels: Vec<String>,
    pub notes: Vec<String>,
    /// Boxes to tick at the foot of the card.
    pub ticks: Vec<String>,
}

impl Card {
    /// `12` or `35-43`.
    pub fn steps_text(&self) -> String {
        if self.steps.0 == self.steps.1 {
            self.steps.0.to_string()
        } else {
            format!("{}-{}", self.steps.0, self.steps.1)
        }
    }
}

/// FNV-1a over a card's printed content. Stable across runs and platforms
/// (no random hasher), so it can be compared with the value of an earlier print.
pub(super) fn fnv(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

impl Card {
    /// Identifies what the card prints: it changes when the card's text,
    /// holes, template, wires or ticks change, and not otherwise.
    pub fn fingerprint(&self) -> u64 {
        fnv(&format!("{self:?}"))
    }
}

impl Pack {
    /// The pack's revision: six hex digits over the plate and every card in
    /// order. It is the layout state a print was made from, not a counter.
    pub fn revision(&self) -> String {
        let all = format!("{:?}|{:?}", self.plate, self.cards);
        format!("{:06x}", fnv(&all) & 0xff_ffff)
    }
}

/// What a print was made from: the date, each pack's revision and each
/// card's fingerprint. Kept by the app after an export and compared with the
/// current packs to say which cards changed since, and whether the printed
/// pack is out of date.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PrintRecord {
    /// `YYYY-MM-DD` of the print.
    pub date: String,
    /// Revision per cabinet tag.
    pub revisions: BTreeMap<String, String>,
    /// Fingerprint per (cabinet tag, card mark).
    pub cards: BTreeMap<(String, String), u64>,
}

/// The cards that differ from a print.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Changes {
    /// (cabinet, mark) of cards that are new or whose content differs.
    pub changed: Vec<(String, String)>,
    /// Cards of the print that the pack no longer has.
    pub removed: usize,
}

impl Changes {
    pub fn is_empty(&self) -> bool {
        self.changed.is_empty() && self.removed == 0
    }
}

impl PrintRecord {
    /// The record of printing `packs` on `date`.
    pub fn of(packs: &[Pack], date: &str) -> Self {
        let mut r = PrintRecord {
            date: date.to_owned(),
            ..Self::default()
        };
        for p in packs.iter().filter(|p| !p.cards.is_empty()) {
            r.revisions.insert(p.cabinet.clone(), p.revision());
            for c in &p.cards {
                r.cards
                    .insert((p.cabinet.clone(), c.mark.clone()), c.fingerprint());
            }
        }
        r
    }

    /// How the current `packs` differ from this print.
    pub fn changes(&self, packs: &[Pack]) -> Changes {
        let now = Self::of(packs, &self.date);
        let changed = now
            .cards
            .iter()
            .filter(|(k, v)| self.cards.get(*k) != Some(*v))
            .map(|(k, _)| k.clone())
            .collect();
        let removed = self
            .cards
            .keys()
            .filter(|k| !now.cards.contains_key(*k))
            .count();
        Changes { changed, removed }
    }
}

/// One line of the pack's tool list.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolLine {
    pub tool: String,
    pub for_what: String,
}

/// One row of the tick-off overview: a step of the build order.
#[derive(Debug, Clone, PartialEq)]
pub struct OverviewRow {
    pub step: usize,
    pub phase: Phase,
    pub mark: String,
    pub text: String,
}

/// The workshop pack of one cabinet.
#[derive(Debug, Clone, PartialEq)]
pub struct Pack {
    pub cabinet: String,
    pub plate: (f64, f64),
    pub overview: Vec<OverviewRow>,
    pub tools: Vec<ToolLine>,
    pub cards: Vec<Card>,
    /// Pattern text that could not be read, as the drill table reports it.
    pub problems: Vec<String>,
}
