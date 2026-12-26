//! Moved out of the former single-file `workpack.rs`; no behaviour change.

use super::*;

/// The marks of one card with its top left at `(CARD_X, y0)`.
pub(super) fn card_marks(card: &Card, cabinet: &str, y0: f64) -> Marks {
    let mut m = Marks::default();
    let x0 = CARD_X;
    let w = CARD_W;
    rect(&mut m, Layer::Plate, (x0, y0), (x0 + w, y0 + CARD_H));
    line(
        &mut m,
        Layer::Table,
        (x0, y0 + HEAD_H),
        (x0 + w, y0 + HEAD_H),
    );
    text(
        &mut m,
        (x0 + 3.0, y0 + 2.2),
        5.6,
        HAlign::Left,
        true,
        if card.kind == CardKind::Opening {
            "CUT-OUT".to_owned()
        } else if matches!(card.kind, CardKind::Outside | CardKind::Strips) {
            "EXTRA CARD".to_owned()
        } else {
            format!(
                "CARD STEP{} {} of {}",
                if card.steps.0 == card.steps.1 {
                    ""
                } else {
                    "S"
                },
                card.steps_text(),
                card.total
            )
        },
    );
    text(
        &mut m,
        (x0 + 60.0, y0 + 3.0),
        4.4,
        HAlign::Left,
        true,
        clip(
            &if card.mark == card.phase.name()
                || matches!(
                    card.kind,
                    CardKind::Opening | CardKind::Outside | CardKind::Strips
                )
            {
                card.mark.clone()
            } else {
                format!("{}  {}", card.phase.name(), card.mark)
            },
            85.0,
            4.4,
        ),
    );
    text(
        &mut m,
        (x0 + w - 3.0, y0 + 3.4),
        3.4,
        HAlign::Right,
        false,
        cabinet.to_owned(),
    );

    // What to do.
    let mut y = y0 + HEAD_H + 2.5;
    let block = is_block(card);
    let text_lines: Vec<String> = wrap(
        &card.text,
        if block { LEFT_W - 4.0 } else { w - 8.0 },
        BODY_TEXT_MM,
    )
    .into_iter()
    .take(if block { 6 } else { 3 })
    .collect();
    for l in &text_lines {
        text(
            &mut m,
            (x0 + 4.0, y),
            BODY_TEXT_MM,
            HAlign::Left,
            false,
            l.clone(),
        );
        y += BODY_TEXT_MM * 1.45;
    }
    y += 1.5;
    let bottom = y0 + FOOT_Y - 1.0;

    match card.kind {
        CardKind::Wires | CardKind::Outside => wire_table(&mut m, card, x0, y, bottom),
        CardKind::Strips => strip_table(&mut m, card, x0, y, bottom),
        CardKind::Labels => label_table(&mut m, card, x0, y, bottom),
        _ => body(&mut m, card, (x0, y0), y, bottom),
    }

    // Foot: ticks, honesty note, ruler.
    let fy = y0 + FOOT_Y;
    line(&mut m, Layer::Table, (x0, fy), (x0 + w, fy));
    tick_row(&mut m, x0 + 4.0, fy + 2.5, &card.ticks);
    ruler(&mut m, x0 + 4.0, y0 + CARD_H - 5.5);
    m
}

pub(super) fn is_block(card: &Card) -> bool {
    card.template
        .as_ref()
        .is_some_and(|t| t.width <= t.height * 3.0)
}

pub(super) const HONESTY_OPENING: &str = "Positions come from the cabinet model (Heat panel or opening settings), not from your cabinet: check the first cut-out against the real wall, door or plate.";
pub(super) const HONESTY: &str = "Positions come from the cabinet layout, not from your plate: check the first part against the real plate.";

pub(super) fn body(m: &mut Marks, card: &Card, (x0, y0): (f64, f64), y: f64, bottom: f64) {
    let honesty = if card.kind == CardKind::Opening {
        HONESTY_OPENING
    } else {
        HONESTY
    };
    let mut tools: Vec<String> = card.tools.iter().map(|t| format!("- {t}")).collect();
    tools.extend(card.notes.iter().map(|n| format!("Note: {n}")));
    let dims: Vec<String> = card.dims.iter().map(|d| format!("- {d}")).collect();
    let wires: Vec<String> = card
        .wires
        .iter()
        .map(|w| {
            format!(
                "- {}  {} to {}  {}",
                w.number,
                w.from,
                w.to,
                novo_layout::workpack::run_or_cut(w)
            )
        })
        .collect();

    // Two columns of lists: (x, width, top) of the tools and of the dims.
    let (tools_at, dims_at);
    let mut bottom = bottom;
    match &card.template {
        Some(t) if is_block(card) => {
            // Template on the right, true size where it fits; the lists in
            // the left column under the instruction.
            let s = template_scale(t.width, t.height, BLOCK_W - 8.0, BLOCK_H - 3.0);
            let ox = x0 + BLOCK_X + 8.0;
            let top = y0 + HEAD_H + 2.5;
            // A scaled template carries a second heading line: start it lower so
            // the dimension labels above the frame stay clear of the hint.
            draw_template(m, t, ox, top + if s < 0.9999 { 11.0 } else { 8.0 }, s);
            text(
                m,
                (x0 + BLOCK_X, top),
                2.6,
                HAlign::Left,
                true,
                clip(&format!("Template, {}", scale_text(s)), BLOCK_W, 2.6),
            );
            if s < 0.9999 {
                text(
                    m,
                    (x0 + BLOCK_X, top + 3.4),
                    2.4,
                    HAlign::Left,
                    false,
                    clip(SCALE_HINT, BLOCK_W, 2.4),
                );
            }
            tools.push(format!("- {}", t.origin));
            tools_at = (x0 + 4.0, LEFT_W - 4.0, y);
            dims_at = None;
        }
        Some(t) if t.rail => {
            // A rail strip across the card, as large as the card holds: a
            // long rail is drawn in windows, one under the other.
            let aw = CARD_W - 24.0;
            let strip = rail_strip(m, t, x0 + 12.0, y, aw);
            let below = strip.bottom + 2.0;
            text(
                m,
                (x0 + 4.0, below),
                2.6,
                HAlign::Left,
                false,
                t.origin.clone(),
            );
            // The tools and notes list the clipped devices: give them the wider
            // column so no position is cut off.
            tools_at = (x0 + 4.0, 96.0, below + 5.0);
            dims_at = Some((x0 + 104.0, CARD_W - 108.0, below + 5.0));
        }
        Some(t) => {
            // A duct strip across the card, lists below it.
            let aw = CARD_W - 24.0;
            let s = template_scale(t.width, t.height, aw, t.height);
            let oy = y + 11.0;
            text(
                m,
                (x0 + 4.0, y),
                2.8,
                HAlign::Left,
                true,
                if s < 0.9999 {
                    format!("Template, {}. {SCALE_HINT}", scale_text(s))
                } else {
                    format!("Template, {}", scale_text(s))
                },
            );
            draw_template(m, t, x0 + 12.0, oy, s);
            let below = oy + t.height * s + 6.0;
            text(
                m,
                (x0 + 4.0, below),
                2.6,
                HAlign::Left,
                false,
                t.origin.clone(),
            );
            tools_at = (x0 + 4.0, 78.0, below + 5.0);
            dims_at = Some((x0 + 86.0, CARD_W - 90.0, below + 5.0));
        }
        None => {
            tools_at = (x0 + 4.0, 82.0, y);
            dims_at = Some((x0 + 94.0, CARD_W - 98.0, y));
        }
    }
    let (tx, tw, ttop) = tools_at;
    // Block cards keep the honesty note at the foot of the left column.
    if is_block(card) {
        let lines = wrap(honesty, LEFT_W - 4.0, 2.5);
        let h = lines.len() as f64 * 3.5;
        for (i, l) in lines.into_iter().enumerate() {
            text(
                m,
                (tx, bottom - h + i as f64 * 3.5),
                2.5,
                HAlign::Left,
                false,
                l,
            );
        }
        bottom -= h + 1.5;
    } else {
        text(
            m,
            (x0 + 4.0, bottom - 2.6),
            2.5,
            HAlign::Left,
            false,
            honesty,
        );
        bottom -= 5.0;
    }

    text(m, (tx, ttop), SMALL_TEXT_MM, HAlign::Left, true, "Tools");
    let (mut ty, _) = lines_down(m, tx, ttop + LINE_MM, tw, bottom, SMALL_TEXT_MM, &tools);
    let (dx, dw, mut dy) = dims_at.unwrap_or((tx, tw, ty + 1.5));
    if !dims.is_empty() {
        text(
            m,
            (dx, dy),
            SMALL_TEXT_MM,
            HAlign::Left,
            true,
            "Mark and drill (nearest edges)",
        );
        let (ny, left) = lines_down(m, dx, dy + LINE_MM, dw, bottom, SMALL_TEXT_MM, &dims);
        dy = ny;
        if left > 0 {
            text(
                m,
                (dx, dy),
                SMALL_TEXT_MM,
                HAlign::Left,
                false,
                format!("... and {left} more lines: see the drilling template"),
            );
            dy += LINE_MM;
        }
    }
    if !wires.is_empty() {
        let same_column = dims_at.is_none();
        let (wx, ww, wy) = if same_column {
            (dx, dw, dy + 1.5)
        } else {
            ty += 1.5;
            (tx, tw, ty)
        };
        text(
            m,
            (wx, wy),
            SMALL_TEXT_MM,
            HAlign::Left,
            true,
            "Wires that end here (cut later)",
        );
        let (ny, left) = lines_down(m, wx, wy + LINE_MM, ww, bottom, SMALL_TEXT_MM, &wires);
        if card.wires_more + left > 0 {
            text(
                m,
                (wx, ny),
                SMALL_TEXT_MM,
                HAlign::Left,
                false,
                format!("... and {} more on the wire cards", card.wires_more + left),
            );
        }
    }
}

/// The cover and tick-off sheet line about the cut-out cards, which sit
/// before the step cards but are done before the plate goes in.
pub(super) fn cut_out_note(n: usize) -> String {
    format!(
        "{n} cut-out card{} at the front of the cards ({} for grilles, fans and wiring openings): do {} FIRST, before the plate goes in. They are not numbered steps.",
        if n == 1 { "" } else { "s" },
        "CUT-OUT",
        if n == 1 { "it" } else { "them" }
    )
}

/// The cover line about the wire cards for wires with no end on the plate.
pub(super) fn outside_note(n: usize) -> String {
    format!(
        "{n} wire card{} \"Wires outside the plate\" at the end, not numbered because they are not build steps: supply and field wires that have no end on this plate. Cut them with the cabinet wires and run them last.",
        if n == 1 { "" } else { "s" }
    )
}

/// The cover line about the cut-and-label strip cards.
pub(super) fn strip_note(n: usize) -> String {
    format!(
        "{n} cut strip card{} at the end, not build steps: the wires of each group longest first, with the ferrule to pick and a marker to cut out and wrap. Use {} to cut and mark the wires before the wire steps.",
        if n == 1 { "" } else { "s" },
        if n == 1 { "it" } else { "them" }
    )
}
