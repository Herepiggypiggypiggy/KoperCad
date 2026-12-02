//! Part of the former single-file `workpack.rs`; no behaviour change.

use super::*;

/// Margin of an opening's template frame around the cut-out outline, mm.
pub const OPENING_FRAME_MM: f64 = 10.0;

/// The wall of the enclosure an opening is cut into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpeningWall {
    Door,
    Top,
    Bottom,
    Left,
    Right,
}

impl OpeningWall {
    pub fn name(self) -> &'static str {
        match self {
            OpeningWall::Door => "door",
            OpeningWall::Top => "top wall",
            OpeningWall::Bottom => "bottom wall",
            OpeningWall::Left => "left wall",
            OpeningWall::Right => "right wall",
        }
    }
}

/// A grille or fan cut-out as the Heat panel stores it. `along` is the
/// centre along the wall (x from the left edge for the door, top and bottom;
/// y from the top edge for a side wall), `down` the centre from the top edge
/// on the door only. `size` is the interior's width and height as seen
/// from the front, `depth` its depth.
#[derive(Debug, Clone, PartialEq)]
pub struct OpeningJob {
    pub name: String,
    /// `grille`, `fan` or `filter fan`.
    pub what: String,
    pub wall: OpeningWall,
    pub along: f64,
    pub down: Option<f64>,
    pub width: f64,
    pub height: f64,
    pub size: (f64, f64),
    pub depth: f64,
}

/// The mark of card `part` (from 0) of `parts` that share a title: a title
/// alone for one card, else "Control (2 of 3)". A mark names one card of a
/// pack (print records, CHANGED marks and "print this step" look cards up by
/// it), so cards of one group must not share it.
pub(super) fn part_mark(title: &str, part: usize, parts: usize) -> String {
    if parts <= 1 {
        title.to_owned()
    } else {
        format!("{title} ({} of {parts})", part + 1)
    }
}

/// `mark`, or `mark (2)`, `mark (3)` ... when the pack already has a card
/// with it.
pub(super) fn unique_mark(pack: &Pack, mark: String) -> String {
    let taken = |m: &str| pack.cards.iter().any(|c| c.mark == m);
    if !taken(&mark) {
        return mark;
    }
    (2..)
        .map(|n| format!("{mark} ({n})"))
        .find(|m| !taken(m))
        .expect("an unused number")
}

/// Wire cards for the cut-list wires that have no end inside this cabinet's
/// plate (supply feeds, field wires): outside the build order, after the
/// step cards, steps 0.
pub fn add_outside_wire_cards(pack: &mut Pack, wires: Vec<WireCut>) {
    let parts = wires.chunks(WIRES_PER_CARD).count();
    for (part, chunk) in wires.chunks(WIRES_PER_CARD).enumerate() {
        pack.cards.push(Card {
            kind: CardKind::Outside,
            steps: (0, 0),
            total: 0,
            phase: Phase::Wires,
            mark: part_mark("Wires outside the plate", part, parts),
            text: "Supply and field wires: they have no end on this plate, so they are not steps of the build order. Cut them with the cabinet wires and run them last. Lengths are from the cut list; the ducts and the field are not measured, so cut long and trim (~).".to_owned(),
            tools: vec![
                "Wire cutter and stripper".to_owned(),
                "Ferrule or lug crimp tool".to_owned(),
                "Tape measure".to_owned(),
            ],
            template: None,
            dims: Vec::new(),
            wires: chunk.to_vec(),
            wires_more: 0,
            labels: Vec::new(),
            notes: Vec::new(),
            ticks: ticks(&["Cut", "Run"]),
        });
    }
}

/// Cut-and-label strip cards: one set per wire group, wires longest first
/// (ties by wire number), [`WIRES_PER_CARD`] to a card. Each row carries the
/// length to cut, the ferrule to pick and the marker text to wrap on the
/// wire, so a wire is cut, crimped and marked from one row without a
/// calculator. They sit after the other cards and are not build order steps.
pub fn add_strip_cards(pack: &mut Pack, groups: &[WireGroup]) {
    for g in groups.iter().filter(|g| !g.wires.is_empty()) {
        // A core of a cable is not cut to length: the cable is bought and run
        // once. Cores get their own cards, and stay out of the total.
        let (mut wires, cores): (Vec<WireCut>, Vec<WireCut>) = g
            .wires
            .iter()
            .cloned()
            .partition(|w| !w.kind.contains(CORE_MARK));
        wires.sort_by(|a, b| {
            b.cut_mm
                .total_cmp(&a.cut_mm)
                .then_with(|| a.number.cmp(&b.number))
        });
        let total: f64 = wires.iter().map(|w| w.cut_mm).sum();
        let n = wires.len();
        let cards = n.div_ceil(WIRES_PER_CARD);
        for (i, chunk) in wires.chunks(WIRES_PER_CARD).enumerate() {
            pack.cards.push(Card {
                kind: CardKind::Strips,
                steps: (0, 0),
                total: 0,
                phase: Phase::Wires,
                mark: if cards == 1 {
                    format!("{} cut strip", g.title)
                } else {
                    format!("{} cut strip {} of {cards}", g.title, i + 1)
                },
                text: format!(
                    "{} wire{} of group {}, {} mm of wire in all, longest first. Cut each wire, crimp the ferrule named on its row, cut out its marker, wrap it round the wire near each end and tick the row. ~ marks an estimated length: cut it long and trim.",
                    n,
                    if n == 1 { "" } else { "s" },
                    g.title,
                    mm(total.round())
                ),
                tools: vec![
                    "Wire cutter and stripper".to_owned(),
                    "Ferrule crimp tool".to_owned(),
                    "Tape measure".to_owned(),
                    "Scissors for the markers".to_owned(),
                ],
                template: None,
                dims: Vec::new(),
                wires: chunk.to_vec(),
                wires_more: 0,
                labels: Vec::new(),
                notes: Vec::new(),
                ticks: ticks(&["Cut", "Ferrule", "Marked"]),
            });
        }
        let mut by_cable: BTreeMap<String, Vec<WireCut>> = BTreeMap::new();
        for w in cores {
            let cable = w.kind.split(CORE_MARK).nth(1).unwrap_or("").to_owned();
            by_cable.entry(cable).or_default().push(w);
        }
        for (cable, mut cores) in by_cable {
            cores.sort_by(|a, b| a.number.cmp(&b.number));
            let n = cores.len();
            let cards = n.div_ceil(WIRES_PER_CARD);
            for (i, chunk) in cores.chunks(WIRES_PER_CARD).enumerate() {
                pack.cards.push(Card {
                    kind: CardKind::Strips,
                    steps: (0, 0),
                    total: 0,
                    phase: Phase::Wires,
                    mark: if cards == 1 {
                        format!("{} cores of {cable}", g.title)
                    } else {
                        format!("{} cores of {cable} {} of {cards}", g.title, i + 1)
                    },
                    text: format!(
                        "Cores of cable {cable}: strip the sheath and fit the ferrules, do not cut a core to length. The cable is bought and run once; the length on a row is the cable's length plus the ends and is not part of the wire total. Cut out the markers and wrap one round each core near each end."
                    ),
                    tools: vec![
                        "Cable stripper".to_owned(),
                        "Ferrule crimp tool".to_owned(),
                        "Scissors for the markers".to_owned(),
                    ],
                    template: None,
                    dims: Vec::new(),
                    wires: chunk.to_vec(),
                    wires_more: 0,
                    labels: Vec::new(),
                    notes: Vec::new(),
                    ticks: ticks(&["Cable run", "Ferrule", "Marked"]),
                });
            }
        }
    }
    refresh_wire_tool(pack);
}

/// Rewrites the wire tool line from the cut strips of the pack (outside
/// wires included, cores left out: they are run with their cable).
pub(super) fn refresh_wire_tool(pack: &mut Pack) {
    let strips: Vec<&Card> = pack
        .cards
        .iter()
        .filter(|c| c.kind == CardKind::Strips && !c.mark.contains(" cores of "))
        .collect();
    let wires: usize = strips.iter().map(|c| c.wires.len()).sum();
    let mut titles: Vec<&str> = strips
        .iter()
        .map(|c| c.mark.split(" cut strip").next().unwrap_or(&c.mark))
        .collect();
    titles.dedup();
    titles.sort_unstable();
    titles.dedup();
    let for_what = format!(
        "{wires} wire{} in {} group{}",
        if wires == 1 { "" } else { "s" },
        titles.len(),
        if titles.len() == 1 { "" } else { "s" }
    );
    match pack
        .tools
        .iter_mut()
        .find(|t| t.tool.starts_with("Wire cutter, stripper"))
    {
        Some(t) if wires > 0 => t.for_what = for_what,
        Some(_) => pack
            .tools
            .retain(|t| !t.tool.starts_with("Wire cutter, stripper")),
        None if wires > 0 => pack.tools.push(ToolLine {
            tool: "Wire cutter, stripper and crimp tool".to_owned(),
            for_what,
        }),
        None => {}
    }
}

/// Moves the cut-out cards to the front of the pack (stable), so a bench
/// user working card by card cuts the walls first. They stay outside the
/// build order (steps 0).
pub(super) fn cut_outs_first(pack: &mut Pack) {
    pack.cards.sort_by_key(|c| c.kind != CardKind::Opening);
}

/// Adds one card per opening in front of the cards of the build order, plus
/// the tool lines they need. The cards sit outside the build order (steps
/// 0): a wall is cut before the parts go in, so the text says so and they
/// are printed first.
pub fn add_opening_cards(pack: &mut Pack, openings: &[OpeningJob]) {
    for (i, o) in openings.iter().enumerate() {
        let mark = unique_mark(
            pack,
            format!("{} {} ({})", capitalised(&o.what), i + 1, o.wall.name()),
        );
        let (w, h) = (half_mm(o.width), half_mm(o.height));
        let mut dims = Vec::new();
        let mut notes = Vec::new();
        let face = match o.wall {
            OpeningWall::Door => {
                let v = o.down.unwrap_or(o.size.1 / 2.0);
                dims.push(format!("Centre: {}", from_edges(o.along, v, o.size)));
                dims.push(format!(
                    "Left edge {} mm and right edge {} mm from the left; top edge {} mm and bottom edge {} mm from the top",
                    mm(o.along - w / 2.0),
                    mm(o.along + w / 2.0),
                    mm(v - h / 2.0),
                    mm(v + h / 2.0)
                ));
                notes.push(format!(
                    "Seen from outside with the door closed. Measured on the door from the corner of the interior opening ({} x {} mm), not from the outer door edge: add the door's flange.",
                    mm(o.size.0),
                    mm(o.size.1)
                ));
                "the door"
            }
            OpeningWall::Top | OpeningWall::Bottom => {
                dims.push(format!(
                    "Centre: {} mm from the left edge of the interior, seen from the front ({} mm wide)",
                    mm(o.along),
                    mm(o.size.0)
                ));
                dims.push(format!(
                    "Left edge {} mm, right edge {} mm from the left",
                    mm(o.along - w / 2.0),
                    mm(o.along + w / 2.0)
                ));
                dims.push(format!(
                    "Across the wall the cut-out is {} mm deep (wall {} mm deep)",
                    mm(h),
                    mm(o.depth)
                ));
                notes.push("The cabinet model gives no position across the wall's depth: centre it by eye or put it where the wall is free.".to_owned());
                if o.wall == OpeningWall::Top {
                    "the roof"
                } else {
                    "the floor"
                }
            }
            OpeningWall::Left | OpeningWall::Right => {
                dims.push(format!(
                    "Centre: {} mm from the top edge of the interior ({} mm high)",
                    mm(o.along),
                    mm(o.size.1)
                ));
                dims.push(format!(
                    "Top edge {} mm, bottom edge {} mm from the top",
                    mm(o.along - w / 2.0),
                    mm(o.along + w / 2.0)
                ));
                dims.push(format!(
                    "Across the wall the cut-out is {} mm deep (wall {} mm deep)",
                    mm(h),
                    mm(o.depth)
                ));
                notes.push("The cabinet model gives no position across the wall's depth: centre it by eye or put it where the wall is free.".to_owned());
                if o.wall == OpeningWall::Left {
                    "the left wall"
                } else {
                    "the right wall"
                }
            }
        };
        if o.what.contains("fan") {
            notes.push("The Heat panel stores a rectangle: a round fan cut-out and the fan's screw holes come from the fan's datasheet.".to_owned());
        }
        let side = matches!(o.wall, OpeningWall::Left | OpeningWall::Right);
        // On a side wall the model's width runs along y: draw it that way.
        let (tw, th) = if side { (h, w) } else { (w, h) };
        let (cw, ch) = (tw + 2.0 * OPENING_FRAME_MM, th + 2.0 * OPENING_FRAME_MM);
        pack.cards.push(Card {
            kind: CardKind::Opening,
            steps: (0, 0),
            total: 0,
            phase: Phase::Devices,
            mark,
            text: format!(
                "Cut-out for a {} in {}: {} x {} mm. It is not a step of the build order: cut it before the plate goes in, with the door or wall off the cabinet.",
                o.what,
                face,
                mm(w),
                mm(h)
            ),
            tools: vec![
                format!("Punch, nibbler or jigsaw for {} x {} mm", mm(w), mm(h)),
                "Drill for the corner starter holes, file for the edges".to_owned(),
                "Tape measure, pencil, centre punch".to_owned(),
            ],
            template: Some(Template {
                width: cw,
                height: ch,
                caption: format!("{} cut-out {} x {} mm", o.what, mm(w), mm(h)),
                origin: frame_note(cw, ch),
                rail: false,
                holes: Vec::new(),
                cutout: Some(TemplateCutout {
                    shape: CutoutShape::Rect { w: tw, h: th },
                    x: cw / 2.0,
                    y: ch / 2.0,
                }),
                clips: Vec::new(),
            }),
            dims,
            wires: Vec::new(),
            wires_more: 0,
            labels: Vec::new(),
            notes,
            ticks: ticks(&["Marked", "Cut", "Edges filed", "Fitted"]),
        });
    }
    cut_outs_first(pack);
    // One tool line per size and wall, counted, as the holes are listed.
    let mut groups: Vec<(String, String, usize)> = Vec::new();
    for o in openings {
        let tool = format!(
            "Punch, nibbler or jigsaw for {} x {} mm",
            mm(half_mm(o.width)),
            mm(half_mm(o.height))
        );
        let for_what = format!("{} cut-out in the {}", o.what, o.wall.name());
        match groups.iter_mut().find(|g| g.0 == tool && g.1 == for_what) {
            Some(g) => g.2 += 1,
            None => groups.push((tool, for_what, 1)),
        }
    }
    let at = pack
        .tools
        .iter()
        .position(|t| t.for_what == "every step")
        .unwrap_or(pack.tools.len());
    for (k, (tool, for_what, n)) in groups.into_iter().enumerate() {
        pack.tools.insert(
            at + k,
            ToolLine {
                tool,
                for_what: if n > 1 {
                    format!("{n} x {for_what}")
                } else {
                    for_what
                },
            },
        );
    }
}

/// How a surface's own coordinates run, in the model's frames (`surfaces.rs`):
/// where x and y are measured from and which way the surface is seen. A wall
/// or the roof does not start at "the left edge" the way a door does.
pub(super) struct Frame {
    pub(super) x_from: &'static str,
    pub(super) y_from: &'static str,
    /// Plate and door are told by the nearest edge; the others by their origin.
    pub(super) nearest_edges: bool,
    pub(super) view: &'static str,
}

pub(super) fn frame_of(name: &str) -> Frame {
    use crate::surfaces::SurfaceKind::*;
    match crate::surfaces::SurfaceKind::from_name(name) {
        Some(Plate) => Frame {
            x_from: "the left edge",
            y_from: "the top edge",
            nearest_edges: true,
            view: "Seen from the front of the cabinet with the door open",
        },
        Some(Door) => Frame {
            x_from: "the left edge",
            y_from: "the top edge",
            nearest_edges: true,
            view: "Seen from outside with the door closed (lying on the bench: outside face up, hinge side as on the cabinet)",
        },
        Some(LeftWall) => Frame {
            x_from: "the back wall",
            y_from: "the top edge",
            nearest_edges: false,
            view: "Seen from outside the cabinet: the back wall is on the left (from inside it is on the right)",
        },
        Some(RightWall) => Frame {
            x_from: "the back wall",
            y_from: "the top edge",
            nearest_edges: false,
            view: "Seen from inside the cabinet: the back wall is on the left (from outside it is on the right)",
        },
        Some(Roof) => Frame {
            x_from: "the left edge, seen from the front",
            y_from: "the back wall",
            nearest_edges: false,
            view: "Seen from above, outside: the back wall is at the top",
        },
        Some(Floor) => Frame {
            x_from: "the left edge, seen from the front",
            y_from: "the back wall",
            nearest_edges: false,
            view: "Seen from above, inside the cabinet: the back wall is at the top",
        },
        _ => Frame {
            x_from: "its left edge",
            y_from: "its top edge",
            nearest_edges: false,
            view: "Seen as the model draws it (extra plates and profiles have no fixed viewing side: check against the drawing)",
        },
    }
}

/// `x mm from <frame x>, y mm from <frame y>` for a point of a surface.
pub(super) fn point_words(name: &str, x: f64, y: f64, size: Option<(f64, f64)>) -> String {
    let f = frame_of(name);
    match size {
        Some(size) if f.nearest_edges => from_edges(x, y, size),
        _ => format!(
            "{} mm from {}, {} mm from {}",
            mm(x),
            f.x_from,
            mm(y),
            f.y_from
        ),
    }
}

/// Adds a cut-out card for every wiring opening of the layout (grommet
/// holes, slots, cable entries on the plate, the door or a wall), the ones
/// that no device carries. Like [`add_opening_cards`] they sit in front of the
/// step cards, outside the build order; their tool lines are already in the
/// pack's list, which counts every cut-out of the drill table. An opening on
/// a surface whose size is unknown is named in the pack's problems.
pub fn add_wiring_opening_cards(pack: &mut Pack, layout: &CabinetLayout) {
    use crate::openings::OpeningShape;
    for o in &layout.openings {
        // The door is a surface of the drill table even where the enclosure
        // has no door data: its size is then the interior's, or unknown.
        let size = if o.surface == crate::surfaces::MAIN_PLATE {
            Some((layout.plate.width, layout.plate.height))
        } else {
            layout.surface_sizes.get(&o.surface).copied().or_else(|| {
                (o.surface == "door")
                    .then(|| layout.enclosure.map(|e| (e.width, e.height)))
                    .flatten()
            })
        };
        if size.is_none() && o.surface != "door" {
            pack.problems.push(format!(
                "Opening '{}' is on '{}', which this enclosure does not have: no card for it.",
                o.name, o.surface
            ));
            continue;
        }
        let shape = match o.shape {
            OpeningShape::Round { dia } => CutoutShape::Round { dia: half_mm(dia) },
            OpeningShape::Rect { w, h } => CutoutShape::Rect {
                w: half_mm(w),
                h: half_mm(h),
            },
        };
        let (w, h) = match shape {
            CutoutShape::Round { dia } => (dia, dia),
            CutoutShape::Rect { w, h } => (w, h),
        };
        let surface = if o.surface == crate::surfaces::MAIN_PLATE {
            "mounting plate".to_owned()
        } else {
            crate::surfaces::SurfaceKind::from_name(&o.surface)
                .map_or_else(|| o.surface.clone(), |k| k.label().to_owned())
        };
        let frame = frame_of(&o.surface);
        let mut dims = vec![format!(
            "Centre: {}",
            point_words(&o.surface, o.x, o.y, size)
        )];
        let edges = |w: f64, h: f64| {
            format!(
                "Outline from {} to {} mm from {}, and from {} to {} mm from {}",
                mm(o.x - w / 2.0),
                mm(o.x + w / 2.0),
                frame.x_from,
                mm(o.y - h / 2.0),
                mm(o.y + h / 2.0),
                frame.y_from
            )
        };
        let tool = match shape {
            CutoutShape::Round { dia } => {
                dims.push(edges(dia, dia));
                format!("Hole saw or step drill, dia {} mm", mm(dia))
            }
            CutoutShape::Rect { w, h } => {
                dims.push(edges(w, h));
                format!("Punch, nibbler or jigsaw for {} x {} mm", mm(w), mm(h))
            }
        };
        let mut notes = vec![
            format!("{}.", frame.view),
            match size {
                Some(size) => format!(
                    "Measured on the {surface} ({} x {} mm).",
                    mm(size.0),
                    mm(size.1)
                ),
                None => format!("Measured on the {surface}; its size is not in the model."),
            },
        ];
        if let Some(e) = &o.exit {
            let far = layout.surface_sizes.get(&e.surface).copied();
            notes.push(format!(
                "Passes through to the {} at {} ({}): cut both ends.",
                crate::surfaces::SurfaceKind::from_name(&e.surface)
                    .map_or_else(|| e.surface.clone(), |k| k.label().to_owned()),
                point_words(&e.surface, e.x, e.y, far),
                frame_of(&e.surface).view.to_lowercase()
            ));
        }
        notes.push(format!("Keep devices {} mm clear of the edge.", mm(o.keep)));
        let (cw, ch) = (w + 2.0 * OPENING_FRAME_MM, h + 2.0 * OPENING_FRAME_MM);
        pack.cards.push(Card {
            kind: CardKind::Opening,
            steps: (0, 0),
            total: 0,
            phase: Phase::Devices,
            mark: unique_mark(pack, format!("Opening {} ({surface})", o.name)),
            text: format!(
                "Wiring opening '{}' in the {surface}: {} mm. It is not a step of the build order: cut it with the {surface} off the cabinet, before parts go on.",
                o.name,
                shape.describe()
            ),
            tools: vec![
                tool,
                "Drill for starter holes, file and deburring tool for the edges".to_owned(),
                "Tape measure, pencil, centre punch".to_owned(),
            ],
            template: Some(Template {
                width: cw,
                height: ch,
                caption: format!("opening cut-out {} mm", shape.describe()),
                origin: frame_note(cw, ch),
                rail: false,
                holes: Vec::new(),
                clips: Vec::new(),
                cutout: Some(TemplateCutout {
                    shape,
                    x: cw / 2.0,
                    y: ch / 2.0,
                }),
            }),
            dims,
            wires: Vec::new(),
            wires_more: 0,
            labels: Vec::new(),
            notes,
            ticks: ticks(&["Marked", "Cut", "Edges filed", "Edge protected"]),
        });
    }
    cut_outs_first(pack);
}

/// What the numbers on a cut-out template's axes mean: the distance of the
/// cross hair (the cut-out's centre) from the frame's top left corner.
pub(super) fn frame_note(cw: f64, ch: f64) -> String {
    format!(
        "Frame {} x {} mm, {} mm larger than the cut-out on every side. The cross hair is the centre, {} mm from the left edge and {} mm from the top edge of the frame (the numbers on the template's axes)",
        mm(cw),
        mm(ch),
        mm(OPENING_FRAME_MM),
        mm(cw / 2.0),
        mm(ch / 2.0)
    )
}

pub(super) fn capitalised(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}
