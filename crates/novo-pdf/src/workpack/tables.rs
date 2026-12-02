//! Moved out of the former single-file `workpack.rs`; no behaviour change.

use super::*;

/// Room for the strip text between the size column and the cut length.
pub(super) const STRIP_MAX_MM: f64 = 21.0;

pub(super) fn wire_table(m: &mut Marks, card: &Card, x0: f64, y: f64, bottom: f64) {
    let cols = [4.0, 16.0, 44.0, 92.0, 146.0, 166.0];
    // Each end's allowance sits in the Size column's right part.
    const ENDS_X: f64 = 126.0;
    for (c, h) in ["Wire", "From", "To", "Size, colour", "Cut mm", "Cut"]
        .iter()
        .enumerate()
    {
        let (x, align) = if c == 4 {
            (x0 + cols[c] + 12.0, HAlign::Right)
        } else {
            (x0 + cols[c], HAlign::Left)
        };
        text(m, (x, y), SMALL_TEXT_MM, align, true, *h);
    }
    text(
        m,
        (x0 + cols[5] + 10.0, y),
        SMALL_TEXT_MM,
        HAlign::Left,
        true,
        "Run",
    );
    text(
        m,
        (x0 + ENDS_X, y),
        SMALL_TEXT_MM,
        HAlign::Left,
        true,
        "Per end",
    );
    line(m, Layer::Table, (x0, y + 4.2), (x0 + CARD_W, y + 4.2));
    let row_h = ((bottom - y - 6.0) / 9.0).clamp(6.0, 9.0);
    for (i, w) in card.wires.iter().enumerate() {
        let ry = y + 6.0 + i as f64 * row_h;
        let ty = ry + (row_h - 3.4) / 2.0 - 0.6;
        text(
            m,
            (x0 + cols[0], ty),
            3.2,
            HAlign::Left,
            true,
            clip(&w.number, 11.0, 3.2),
        );
        text(
            m,
            (x0 + cols[0], ty + 3.4),
            2.4,
            HAlign::Left,
            false,
            clip(&w.part_text(), 11.0, 2.4),
        );
        text(
            m,
            (x0 + cols[1], ty),
            3.0,
            HAlign::Left,
            false,
            clip(&w.from, 27.0, 3.0),
        );
        text(
            m,
            (x0 + cols[2], ty),
            3.0,
            HAlign::Left,
            false,
            clip(&w.to, 46.0, 3.0),
        );
        text(
            m,
            (x0 + cols[3], ty),
            3.0,
            HAlign::Left,
            false,
            clip(&w.kind, ENDS_X - cols[3] - 1.0, 3.0),
        );
        text(
            m,
            (x0 + ENDS_X, ty),
            3.0,
            HAlign::Left,
            false,
            clip(&w.end_text(), 20.0, 3.0),
        );
        // A longer text (two strip lengths) gets a smaller font, so the source
        // word stays inside the room between the size and the cut length.
        let strip = w.strip_text();
        let size = if strip.chars().count() > 16 { 2.1 } else { 2.6 };
        text(
            m,
            (x0 + ENDS_X, ty + 3.1),
            size,
            HAlign::Left,
            false,
            clip(&strip, STRIP_MAX_MM, size),
        );
        text(
            m,
            (x0 + cols[4] + 12.0, ty),
            3.4,
            HAlign::Right,
            true,
            format!("{}{}", if w.estimated { "~" } else { "" }, mm(w.cut_mm)),
        );
        for k in 0..2 {
            let bx = x0 + cols[5] + k as f64 * 10.0;
            rect(m, Layer::Table, (bx, ry + 0.6), (bx + 6.0, ry + 6.6));
        }
        line(
            m,
            Layer::Margin,
            (x0 + 3.0, ry + row_h),
            (x0 + CARD_W - 3.0, ry + row_h),
        );
    }
}

/// The cut-and-label strip: per row the length to cut (large, the thing the
/// hand needs), the wire, its ends, the ferrule to pick, and a marker flag to
/// cut out and wrap (the number twice either side of a fold line, so it reads
/// from both sides of a wrapped wire). Three tick boxes close the row.
pub(super) fn strip_table(m: &mut Marks, card: &Card, x0: f64, y: f64, bottom: f64) {
    // Cores of a cable are run, not cut.
    let cores = card.ticks.first().is_some_and(|t| t == "Cable run");
    for (x, align, h) in [
        (
            4.0 + 20.0,
            HAlign::Right,
            if cores { "Cable mm" } else { "Cut mm" },
        ),
        (28.0, HAlign::Left, "Wire"),
        (46.0, HAlign::Left, "From / to"),
        (88.0, HAlign::Left, "Size, ferrule"),
        (128.0, HAlign::Left, "Marker (cut out, wrap)"),
    ] {
        text(m, (x0 + x, y), SMALL_TEXT_MM, align, true, h);
    }
    // One short header over each of the three tick boxes, inside the card.
    for (k, h) in [if cores { "Run" } else { "Cut" }, "Fer", "Mrk"]
        .iter()
        .enumerate()
    {
        let bx = x0 + STRIP_BOX_X + k as f64 * STRIP_BOX_STEP;
        text(m, (bx - 0.4, y), SMALL_TEXT_MM, HAlign::Left, true, *h);
    }
    line(m, Layer::Table, (x0, y + 4.2), (x0 + CARD_W, y + 4.2));
    let row_h = ((bottom - y - 6.0) / 9.0).clamp(6.0, 9.0);
    for (i, w) in card.wires.iter().enumerate() {
        let ry = y + 6.0 + i as f64 * row_h;
        let ty = ry + (row_h - 3.4) / 2.0 - 0.6;
        text(
            m,
            (x0 + 24.0, ty),
            4.6,
            HAlign::Right,
            true,
            format!("{}{}", if w.estimated { "~" } else { "" }, mm(w.cut_mm)),
        );
        text(
            m,
            (x0 + 28.0, ty),
            3.2,
            HAlign::Left,
            true,
            clip(&w.number, 16.0, 3.2),
        );
        text(
            m,
            (x0 + 28.0, ty + 3.4),
            2.4,
            HAlign::Left,
            false,
            clip(&w.part_text(), 16.0, 2.4),
        );
        text(
            m,
            (x0 + 46.0, ty),
            3.0,
            HAlign::Left,
            false,
            clip(&w.from, 40.0, 3.0),
        );
        text(
            m,
            (x0 + 46.0, ty + 3.2),
            3.0,
            HAlign::Left,
            false,
            clip(&format!("to {}", w.to), 40.0, 3.0),
        );
        text(
            m,
            (x0 + 88.0, ty),
            3.0,
            HAlign::Left,
            false,
            clip(&w.kind, 38.0, 3.0),
        );
        let ferrule = if w.ferrule.is_empty() {
            "ferrule: check size".to_owned()
        } else {
            w.ferrule.clone()
        };
        text(
            m,
            (x0 + 88.0, ty + 3.2),
            2.8,
            HAlign::Left,
            true,
            clip(&ferrule, 38.0, 2.8),
        );
        // The marker flag: two halves either side of a fold line.
        let (fx0, fx1) = (x0 + 128.0, x0 + 166.0);
        let (fy0, fy1) = (ry + 0.8, ry + row_h - 0.8);
        let marker = if w.number.is_empty() {
            "-".to_owned()
        } else {
            w.number.clone()
        };
        dashed(m, Layer::Table, (fx0, fy0), (fx1, fy0));
        dashed(m, Layer::Table, (fx0, fy1), (fx1, fy1));
        dashed(m, Layer::Table, (fx0, fy0), (fx0, fy1));
        dashed(m, Layer::Table, (fx1, fy0), (fx1, fy1));
        line(
            m,
            Layer::Margin,
            ((fx0 + fx1) / 2.0, fy0),
            ((fx0 + fx1) / 2.0, fy1),
        );
        for cx in [fx0 + 9.5, fx1 - 9.5] {
            text(
                m,
                (cx, (fy0 + fy1) / 2.0 - 1.6),
                3.4,
                HAlign::Center,
                true,
                clip(&marker, 17.0, 3.4),
            );
        }
        for k in 0..3 {
            let bx = x0 + STRIP_BOX_X + k as f64 * STRIP_BOX_STEP;
            rect(m, Layer::Table, (bx, ry + 0.8), (bx + 4.6, ry + 5.4));
        }
        line(
            m,
            Layer::Margin,
            (x0 + 3.0, ry + row_h),
            (x0 + CARD_W - 3.0, ry + row_h),
        );
    }
}

pub(super) fn label_table(m: &mut Marks, card: &Card, x0: f64, y: f64, bottom: f64) {
    for (i, l) in card.labels.iter().enumerate() {
        let (col, row) = (i / 6, i % 6);
        let x = x0 + 4.0 + col as f64 * 92.0;
        let ry = y + row as f64 * 11.0;
        rect(m, Layer::Table, (x, ry), (x + BOX_MM, ry + BOX_MM));
        text(
            m,
            (x + BOX_MM + 3.0, ry + 0.8),
            4.2,
            HAlign::Left,
            true,
            clip(l, 70.0, 4.2),
        );
    }
    // The label stock and what the label says, under the rows.
    let mut ty = (y + 6.0 * 11.0 + 1.0).min(bottom - 10.0);
    for line in card.tools.iter().chain(&card.notes) {
        text(
            m,
            (x0 + 4.0, ty),
            2.6,
            HAlign::Left,
            false,
            clip(line, CARD_W - 8.0, 2.6),
        );
        ty += 3.6;
    }
}
