//! Part of the former single-file `workpack.rs`; no behaviour change.

use super::*;

/// Builds the pack. `name` gives a device's tag. `groups` are the wire cut
/// groups in the order the wires are to be run.
pub fn build(
    cabinet: &str,
    layout: &CabinetLayout,
    features: &[DeviceFeatures],
    name: &dyn Fn(u64) -> String,
    groups: &[WireGroup],
) -> Pack {
    let table = drill_table(layout, features);
    let jobs: Vec<WireJob> = groups
        .iter()
        .flat_map(|g| &g.wires)
        .map(|w| WireJob {
            name: w.number.clone(),
            text: wire_text(w),
        })
        .collect();
    let list = steps(layout, name, &jobs);
    let total = list.len();
    let plate = (layout.plate.width, layout.plate.height);

    let overview = list
        .iter()
        .map(|s| OverviewRow {
            step: s.number,
            phase: s.phase,
            mark: s.mark.clone(),
            text: s.text.clone(),
        })
        .collect();

    let device_wires = wires_by_device(groups);
    let features_of: BTreeMap<u64, &DeviceFeatures> = features.iter().map(|f| (f.id, f)).collect();
    let placement_of: BTreeMap<u64, &Placement> =
        layout.placements.iter().map(|p| (p.id, p)).collect();
    let rails = sorted_rails(layout);
    let rail_index: BTreeMap<u64, usize> = rails
        .iter()
        .enumerate()
        .map(|(i, r)| (r.id, i + 1))
        .collect();
    let cx = CardCx {
        layout,
        table: &table,
        name,
        plate,
        total,
        rails,
        rail_index,
        features_of,
        placement_of,
        device_wires,
    };

    let mut cards: Vec<Card> = Vec::new();
    let mut wire_steps: Vec<usize> = Vec::new();
    let mut label_steps: Vec<(usize, String)> = Vec::new();

    for step in &list {
        match step.phase {
            Phase::Rails => cards.extend(rail_card(&cx, step)),
            Phase::Ducts => cards.extend(duct_card(&cx, step)),
            Phase::Devices => cards.extend(device_card(&cx, step)),
            Phase::Wires => wire_steps.push(step.number),
            Phase::Labels => label_steps.push((step.number, step.mark.clone())),
        }
    }
    wire_cards(&mut cards, groups, &wire_steps, total);
    label_cards(&mut cards, &label_steps, total);

    let tools = tool_list(&cards, &table, groups);
    Pack {
        cabinet: cabinet.to_owned(),
        plate,
        overview,
        tools,
        cards,
        problems: table.problems.clone(),
    }
}

/// What the cards of the pack are made from: the layout, its drill table and the lookups by id.
pub(super) struct CardCx<'a> {
    pub(super) layout: &'a CabinetLayout,
    pub(super) table: &'a DrillTable,
    pub(super) name: &'a dyn Fn(u64) -> String,
    pub(super) plate: (f64, f64),
    pub(super) total: usize,
    /// Rails in card order (top to bottom, left to right).
    pub(super) rails: Vec<&'a crate::Rail>,
    pub(super) rail_index: BTreeMap<u64, usize>,
    pub(super) features_of: BTreeMap<u64, &'a DeviceFeatures>,
    pub(super) placement_of: BTreeMap<u64, &'a Placement>,
    pub(super) device_wires: BTreeMap<String, Vec<WireCut>>,
}

/// Wires by the device they end at, for the device cards.
pub(super) fn wires_by_device(groups: &[WireGroup]) -> BTreeMap<String, Vec<WireCut>> {
    let mut device_wires: BTreeMap<String, Vec<WireCut>> = BTreeMap::new();
    for w in groups.iter().flat_map(|g| &g.wires) {
        for end in [&w.from, &w.to] {
            let tag = end.split(':').next().unwrap_or_default();
            if !tag.is_empty() {
                let list = device_wires.entry(tag.to_owned()).or_default();
                if !list.contains(w) {
                    list.push(w.clone());
                }
            }
        }
    }
    device_wires
}

/// The rails in card order: top to bottom, then left to right.
pub(super) fn sorted_rails(layout: &CabinetLayout) -> Vec<&crate::Rail> {
    let mut rails: Vec<&crate::Rail> = layout.rails.iter().collect();
    rails.sort_by(|a, b| {
        a.y.total_cmp(&b.y)
            .then(a.x.total_cmp(&b.x))
            .then(a.id.cmp(&b.id))
    });
    rails
}

/// The card of one rail: the strip to drill and cut.
pub(super) fn rail_card(cx: &CardCx, step: &crate::assembly::Step) -> Option<Card> {
    let (layout, table, name, plate, total) = (cx.layout, cx.table, cx.name, cx.plate, cx.total);
    let (rails, rail_index) = (&cx.rails, &cx.rail_index);
    let rail = rails.iter().find(|r| Some(r.id) == step.subject)?;
    let i = rail_index[&rail.id];
    let holes = rail_holes(rail);
    let source = crate::marks::rail_name(i);
    let tmpl_holes: Vec<TemplateHole> = holes
        .iter()
        .map(|&(x, y)| TemplateHole {
            x: if rail.vertical {
                y - rail.y
            } else {
                x - rail.x
            },
            y: RAIL_BAND_MM / 2.0,
            dia: crate::drill::RAIL_HOLE_DIA_MM,
            no: hole_no(table, &Surface::Plate, &source, x, y),
        })
        .collect();
    let dims = rail_pitch_lines(
        &tmpl_holes.iter().map(|h| h.x).collect::<Vec<_>>(),
        rail.length,
    );
    // The devices clipped on this rail, along it from its start.
    let mut clips: Vec<TemplateClip> = layout
        .placements
        .iter()
        .filter(|p| p.rail == Some(rail.id))
        .map(|p| {
            let fp = p.footprint();
            let (at, len) = if rail.vertical {
                (fp.y - rail.y, fp.h)
            } else {
                (fp.x - rail.x, fp.w)
            };
            TemplateClip {
                at,
                len,
                tag: name(p.id),
            }
        })
        .collect();
    clips.sort_by(|a, b| a.at.total_cmp(&b.at).then_with(|| a.tag.cmp(&b.tag)));
    let mut notes = vec![format!(
        "Rail starts at x {}, y {} on the plate ({}).",
        mm(rail.x),
        mm(rail.y),
        from_edges(rail.x, rail.y, plate)
    )];
    if !clips.is_empty() {
        let shown: Vec<String> = clips
            .iter()
            .take(CLIPS_LISTED)
            .map(|c| format!("{} at {}", c.short(), mm(c.at)))
            .collect();
        let more = clips.len().saturating_sub(CLIPS_LISTED);
        notes.push(format!(
            "Clipped on this rail, mm from its start: {}{}.",
            shown.join(", "),
            if more > 0 {
                format!(" and {more} more (drawn on the strip)")
            } else {
                String::new()
            }
        ));
    }
    Some(Card {
        kind: CardKind::Rail,
        steps: (step.number, step.number),
        total,
        phase: step.phase,
        mark: step.mark.clone(),
        text: step.text.clone(),
        tools: vec![
            format!("Rail cutter or hacksaw: cut to {} mm", mm(rail.length)),
            format!(
                "Centre punch, drill dia {} mm: {} holes",
                mm(crate::drill::RAIL_HOLE_DIA_MM),
                holes.len()
            ),
            "Tape measure, pencil".to_owned(),
        ],
        template: Some(Template {
            width: rail.length,
            height: RAIL_BAND_MM,
            caption: format!("{} rail strip, {} mm", step.mark, mm(rail.length)),
            origin: if rail.vertical {
                "Strip top = rail start (top end); the rail stands upright".to_owned()
            } else {
                "Strip left = rail start (left end)".to_owned()
            },
            rail: true,
            holes: tmpl_holes,
            cutout: None,
            clips,
        }),
        dims,
        wires: Vec::new(),
        wires_more: 0,
        labels: Vec::new(),
        notes,
        ticks: ticks(&["Cut", "Holes drilled", "Rail fitted"]),
    })
}

/// The card of one duct.
pub(super) fn duct_card(cx: &CardCx, step: &crate::assembly::Step) -> Option<Card> {
    let (layout, plate, total) = (cx.layout, cx.plate, cx.total);
    let duct = layout.ducts.iter().find(|d| Some(d.id) == step.subject)?;
    let f = duct.footprint();
    Some(Card {
        kind: CardKind::Duct,
        steps: (step.number, step.number),
        total,
        phase: step.phase,
        mark: step.mark.clone(),
        text: step.text.clone(),
        tools: vec![
            format!(
                "Duct cutter or hacksaw: cut to {} mm ({} mm wide)",
                mm(duct.length),
                mm(duct.width)
            ),
            "Tape measure, pencil".to_owned(),
        ],
        template: Some(Template {
            width: duct.length,
            height: duct.width,
            caption: format!(
                "{} duct, {} x {} mm",
                step.mark,
                mm(duct.length),
                mm(duct.width)
            ),
            origin: if duct.vertical {
                "Strip top = duct start (top end); the duct stands upright".to_owned()
            } else {
                "Strip left = duct start (left end)".to_owned()
            },
            rail: false,
            holes: Vec::new(),
            cutout: None,
            clips: Vec::new(),
        }),
        dims: vec![format!("Top left corner: {}", from_edges(f.x, f.y, plate))],
        wires: Vec::new(),
        wires_more: 0,
        labels: Vec::new(),
        notes: vec![
            "The duct is placed from the layout.".to_owned(),
            duct_fixing_note(duct.length),
        ],
        ticks: ticks(&["Cut", "Duct fitted"]),
    })
}

/// The card of one device: holes, cut-out, the wires that end at it.
pub(super) fn device_card(cx: &CardCx, step: &crate::assembly::Step) -> Option<Card> {
    let (layout, table, name, total) = (cx.layout, cx.table, cx.name, cx.total);
    let (rails, rail_index) = (&cx.rails, &cx.rail_index);
    let (features_of, placement_of, device_wires) =
        (&cx.features_of, &cx.placement_of, &cx.device_wires);
    let p = step.subject.and_then(|id| placement_of.get(&id).copied())?;
    let tag = name(p.id);
    let feat = features_of.get(&p.id).copied();
    let surface = feat.map_or(Surface::Plate, |f| f.surface.clone());
    let size = surface_size(layout, &surface);
    let fp = p.footprint();
    let mut tools: Vec<String> = Vec::new();
    let mut dims: Vec<String> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    let mut tmpl_holes = Vec::new();
    let mut cutout = None;
    if let Some(f) = feat {
        for h in &f.holes {
            let (lx, ly) = local(h.dx, h.dy, p);
            let (x, y) = (fp.x + lx, fp.y + ly);
            let no = hole_no(table, &f.surface, &f.label, x, y);
            dims.push(hole_line(no, h.dia, x, y, size));
            tmpl_holes.push(TemplateHole {
                x: lx,
                y: ly,
                dia: h.dia,
                no,
            });
        }
        if let Some(c) = &f.cutout {
            let (cx, cy) = c
                .centre
                .unwrap_or((p.size.width / 2.0, p.size.height / 2.0));
            let (lx, ly) = local(cx, cy, p);
            let shape = match (half_shape(c.shape), p.rotated) {
                (CutoutShape::Rect { w, h }, true) => CutoutShape::Rect { w: h, h: w },
                (s, _) => s,
            };
            dims.push(format!(
                "Cut-out {}: centre {}",
                shape.describe(),
                from_edges(fp.x + lx, fp.y + ly, size)
            ));
            tools.push(match shape {
                CutoutShape::Round { dia } => {
                    format!("Hole saw or step drill, dia {} mm", mm(dia))
                }
                CutoutShape::Rect { w, h } => {
                    format!("Punch, nibbler or jigsaw for {} x {} mm", mm(w), mm(h))
                }
            });
            cutout = Some(TemplateCutout {
                shape,
                x: lx,
                y: ly,
            });
        }
        notes.extend(f.problems.iter().cloned());
    }
    let mut dias: Vec<f64> = tmpl_holes.iter().map(|h| h.dia).collect();
    dias.sort_by(f64::total_cmp);
    dias.dedup();
    for d in dias {
        let n = tmpl_holes.iter().filter(|h| h.dia == d).count();
        tools.push(format!("Drill dia {} mm: {n} holes", mm(d)));
    }
    if !tools.is_empty() {
        tools.push("Centre punch".to_owned());
    }
    tools.push("Screwdriver".to_owned());
    let on_rail = p.rail.and_then(|r| rail_index.get(&r));
    let kind = if on_rail.is_some() {
        CardKind::Clip
    } else {
        CardKind::Screw
    };
    if surface != Surface::Plate {
        notes.push(format!(
            "On the {}: measure from that surface's corner, not the mounting plate's.",
            surface.name().to_lowercase()
        ));
    } else if on_rail.is_none() {
        dims.insert(
            0,
            format!(
                "Top left corner of the device: {}",
                from_edges(fp.x, fp.y, size)
            ),
        );
    }
    if tmpl_holes.is_empty() && cutout.is_none() && on_rail.is_some() {
        notes.push("Nothing to drill: the rail holds it.".to_owned());
    }
    // The distance on the step is from the rail's start: say which
    // end that is here, the rail card may be out of reach.
    if let (Some(r), Some(i)) = (
        p.rail.and_then(|id| rails.iter().find(|r| r.id == id)),
        on_rail,
    ) {
        notes.push(format!(
            "Rail {i} starts at its {}, seen from the front: measure the distance from that end.",
            if r.vertical {
                "top end (the rail stands upright)"
            } else {
                "left end"
            }
        ));
    }
    let mut wires = device_wires.get(&tag).cloned().unwrap_or_default();
    let wires_more = wires.len().saturating_sub(WIRES_ON_DEVICE_CARD);
    wires.truncate(WIRES_ON_DEVICE_CARD);
    let template = (!tmpl_holes.is_empty() || cutout.is_some()).then(|| Template {
        width: fp.w,
        height: fp.h,
        caption: format!("{tag} footprint, {} x {} mm", mm(fp.w), mm(fp.h)),
        origin: format!(
            "Template top left = device top left{}",
            if p.rotated {
                " (device turned 90 degrees)"
            } else {
                ""
            }
        ),
        rail: false,
        holes: tmpl_holes,
        cutout,
        clips: Vec::new(),
    });
    let mut tick = vec!["Fitted"];
    if template.is_some() {
        tick.insert(0, "Drilled");
    }
    tick.push("Checked");
    Some(Card {
        kind,
        steps: (step.number, step.number),
        total,
        phase: step.phase,
        mark: step.mark.clone(),
        text: step.text.clone(),
        tools,
        template,
        dims,
        wires,
        wires_more,
        labels: Vec::new(),
        notes,
        ticks: ticks(&tick),
    })
}

/// Wire cards: per group, chunks of WIRES_PER_CARD, steps numbered in the order `steps` listed the wires.
pub(super) fn wire_cards(
    cards: &mut Vec<Card>,
    groups: &[WireGroup],
    wire_steps: &[usize],
    total: usize,
) {
    let mut next = 0;
    for g in groups {
        let parts = g.wires.chunks(WIRES_PER_CARD).count();
        for (part, chunk) in g.wires.chunks(WIRES_PER_CARD).enumerate() {
            let first = wire_steps.get(next).copied().unwrap_or(total);
            let last = wire_steps
                .get(next + chunk.len() - 1)
                .copied()
                .unwrap_or(first);
            next += chunk.len();
            cards.push(Card {
                kind: CardKind::Wires,
                steps: (first, last),
                total,
                phase: Phase::Wires,
                mark: part_mark(&g.title, part, parts),
                text: format!(
                    "Wire group {}: cut and run the wires below. Cut lengths include the end allowances of the project's wire rules; ~ marks an estimated length, cut it long and trim.",
                    g.title
                ),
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
}

/// The label cards, in mounting order.
pub(super) fn label_cards(cards: &mut Vec<Card>, label_steps: &[(usize, String)], total: usize) {
    for chunk in label_steps.chunks(LABELS_PER_CARD) {
        cards.push(Card {
            kind: CardKind::Labels,
            steps: (chunk[0].0, chunk[chunk.len() - 1].0),
            total,
            phase: Phase::Labels,
            mark: "Labels".to_owned(),
            text: "Fit the label of each device, in mounting order.".to_owned(),
            tools: vec!["Labels from the labels sheet".to_owned()],
            template: None,
            dims: Vec::new(),
            wires: Vec::new(),
            wires_more: 0,
            labels: chunk.iter().map(|(_, m)| m.clone()).collect(),
            notes: Vec::new(),
            ticks: ticks(&["Fitted"]),
        });
    }
}

/// The tools the whole pack needs, one line per tool and size.
pub(super) fn tool_list(cards: &[Card], table: &DrillTable, groups: &[WireGroup]) -> Vec<ToolLine> {
    let mut out = Vec::new();
    let summary = table.summary();
    for (surface, dia, n) in &summary {
        out.push(ToolLine {
            tool: format!("Drill dia {} mm", mm(*dia)),
            for_what: format!("{n} holes in the {}", surface.name().to_lowercase()),
        });
    }
    if !summary.is_empty() {
        out.push(ToolLine {
            tool: "Centre punch, hammer".to_owned(),
            for_what: "marking every hole through the template".to_owned(),
        });
    }
    for c in &table.cutouts {
        out.push(ToolLine {
            tool: match half_shape(c.shape) {
                CutoutShape::Round { dia } => format!("Hole saw or step drill, dia {} mm", mm(dia)),
                CutoutShape::Rect { w, h } => {
                    format!("Punch, nibbler or jigsaw, {} x {} mm", mm(w), mm(h))
                }
            },
            for_what: format!(
                "cut-out for {} on the {}",
                c.source,
                c.surface.name().to_lowercase()
            ),
        });
    }
    let mut cuts: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for c in cards {
        if matches!(c.kind, CardKind::Rail | CardKind::Duct)
            && let Some(t) = &c.template
        {
            let what = if c.kind == CardKind::Rail {
                "DIN rail"
            } else {
                "wiring duct"
            };
            cuts.entry(format!("{what} {} mm", mm(t.width)))
                .or_default()
                .push(c.mark.clone());
        }
    }
    for (cut, marks) in cuts {
        out.push(ToolLine {
            tool: "Rail cutter or hacksaw".to_owned(),
            for_what: format!("{cut}: {}", marks.join(", ")),
        });
    }
    out.push(ToolLine {
        tool: "Tape measure, pencil, screwdriver".to_owned(),
        for_what: "every step".to_owned(),
    });
    // Cores are run with their cable, not cut: they are not counted here.
    let wires: usize = groups
        .iter()
        .map(|g| g.wires.iter().filter(|w| w.cable().is_none()).count())
        .sum();
    let cut_groups = groups
        .iter()
        .filter(|g| g.wires.iter().any(|w| w.cable().is_none()))
        .count();
    if wires > 0 {
        out.push(ToolLine {
            tool: "Wire cutter, stripper and crimp tool".to_owned(),
            for_what: format!(
                "{wires} wire{} in {} group{}",
                if wires == 1 { "" } else { "s" },
                cut_groups,
                if cut_groups == 1 { "" } else { "s" }
            ),
        });
    }
    out
}
