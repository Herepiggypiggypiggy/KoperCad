//! Moved out of the former single-file `workpack.rs`; no behaviour change.

use super::*;

/// What a print says about itself: the date, and, when the pack was printed
/// before, which cards differ from that print.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stamp {
    /// `YYYY-MM-DD` of this print.
    pub printed: String,
    /// Date of the earlier print the changes are measured against.
    pub since: Option<String>,
    pub changes: Changes,
}

impl Stamp {
    fn is_changed(&self, cabinet: &str, mark: &str) -> bool {
        self.since.is_some()
            && self
                .changes
                .changed
                .iter()
                .any(|(c, m)| c == cabinet && m == mark)
    }

    fn changed_in(&self, cabinet: &str) -> usize {
        self.changes
            .changed
            .iter()
            .filter(|(c, _)| c == cabinet)
            .count()
    }
}

/// The revision and print date in the card header, and a CHANGED banner when
/// the card differs from the earlier print.
pub(super) fn stamp_card(m: &mut Marks, card: &Card, pack: &Pack, y0: f64, stamp: &Stamp) {
    let x1 = CARD_X + CARD_W - 3.0;
    text(
        m,
        (x1, y0 + 7.6),
        2.4,
        HAlign::Right,
        false,
        format!("Rev {}  printed {}", pack.revision(), stamp.printed),
    );
    if let (true, Some(since)) = (stamp.is_changed(&pack.cabinet, &card.mark), &stamp.since) {
        rect(
            m,
            Layer::Plate,
            (CARD_X + 60.0, y0 + 7.0),
            (CARD_X + 60.0 + 76.0, y0 + 10.4),
        );
        text(
            m,
            (CARD_X + 62.0, y0 + 7.5),
            2.6,
            HAlign::Left,
            true,
            format!("CHANGED since the print of {since}: check this card"),
        );
    }
}

pub(super) fn cover_marks(pack: &Pack, project: &str, stamp: Option<&Stamp>) -> Marks {
    let mut m = Marks::default();
    if let Some(st) = stamp {
        let mut line = format!("Revision {}   printed {}", pack.revision(), st.printed);
        if let Some(since) = &st.since {
            let n = st.changed_in(&pack.cabinet);
            if n == 0 && st.changes.removed == 0 {
                line.push_str(&format!("   unchanged since the print of {since}"));
            } else {
                line.push_str(&format!(
                    "   {n} card{} CHANGED since the print of {since}{}",
                    if n == 1 { "" } else { "s" },
                    if st.changes.removed > 0 {
                        format!(", {} removed", st.changes.removed)
                    } else {
                        String::new()
                    }
                ));
            }
        }
        text(&mut m, (15.0, 31.2), 3.0, HAlign::Left, true, line);
    }
    let x0 = 15.0;
    let w = A4.0 - 30.0;
    text(
        &mut m,
        (x0, 15.0),
        8.0,
        HAlign::Left,
        true,
        format!("Workshop pack {}", pack.cabinet),
    );
    text(
        &mut m,
        (x0, 26.0),
        3.4,
        HAlign::Left,
        false,
        format!(
            "{project}   plate {} x {} mm   {} steps on {} cards",
            mm(pack.plate.0),
            mm(pack.plate.1),
            pack.overview.len(),
            pack.cards.len()
        ),
    );
    let mut y = 36.0;
    let how = [
        "How to use: print at 100 % (actual size), no fit-to-page. Check the 100 mm ruler on any card with a tape measure before you trust a template. Cut the sheets in half or fold them at the dashed line: each half is one step. Work in the order of the step numbers; tick the boxes as you go.",
        "How exact: the sizes and positions come from the cabinet layout and the part data. The template is as exact as your printer scale and your taping, about 0.5 mm if the ruler reads 100 mm (an estimate, not measured here). Wire lengths come from the cut list: routed lengths follow the duct model, estimates are marked as such. \"Per end\" is what each end adds to the routed length (strip plus ferrule collar or lug barrel, the project's wire rules), already in the cut length; the model has the same allowance at both ends. \"strip\" is the length to strip, the same as the cut list and the bench output use: a part's or the wire's stated length, else the typical length for the size (typ., a planning value, the datasheet of the clamp or ferrule wins). Two numbers are the from end and the to end. Beside a lug there is none: its barrel length counts. Check the first part against your real plate before drilling the rest.",
    ];
    let cut_outs = pack
        .cards
        .iter()
        .filter(|c| c.kind == CardKind::Opening)
        .count();
    let mut how: Vec<String> = how.iter().map(|p| (*p).to_owned()).collect();
    if cut_outs > 0 {
        how.insert(1, cut_out_note(cut_outs));
    }
    let outside = pack
        .cards
        .iter()
        .filter(|c| c.kind == CardKind::Outside)
        .count();
    if outside > 0 {
        how.insert(1, outside_note(outside));
    }
    let strips = pack
        .cards
        .iter()
        .filter(|c| c.kind == CardKind::Strips)
        .count();
    if strips > 0 {
        how.insert(1, strip_note(strips));
    }
    for p in how {
        let (ny, _) = lines_down(&mut m, x0, y, w, 120.0, 3.4, &[p]);
        y = ny + 3.0;
    }
    text(
        &mut m,
        (x0, y),
        5.0,
        HAlign::Left,
        true,
        "Tools and materials",
    );
    y += 8.0;
    text(&mut m, (x0, y), 3.0, HAlign::Left, true, "Tool");
    text(&mut m, (x0 + 80.0, y), 3.0, HAlign::Left, true, "For");
    line(&mut m, Layer::Table, (x0, y + 4.2), (x0 + w, y + 4.2));
    y += 6.0;
    for t in &pack.tools {
        if y > A4.1 - 30.0 {
            text(
                &mut m,
                (x0, y),
                3.0,
                HAlign::Left,
                false,
                "... more tools on the cards",
            );
            break;
        }
        text(
            &mut m,
            (x0, y),
            3.2,
            HAlign::Left,
            false,
            clip(&t.tool, 78.0, 3.2),
        );
        text(
            &mut m,
            (x0 + 80.0, y),
            3.2,
            HAlign::Left,
            false,
            clip(&t.for_what, w - 80.0, 3.2),
        );
        y += 5.2;
    }
    if !pack.problems.is_empty() {
        y += 3.0;
        text(
            &mut m,
            (x0, y),
            3.6,
            HAlign::Left,
            true,
            "Left out or not read:",
        );
        y += 5.0;
        let items: Vec<String> = pack.problems.iter().map(|p| format!("- {p}")).collect();
        lines_down(&mut m, x0, y, w, A4.1 - 15.0, 3.0, &items);
    }
    ruler(&mut m, x0, A4.1 - 12.0);
    m
}

pub(super) fn overview_marks(
    pack: &Pack,
    rows: std::ops::Range<usize>,
    number: (usize, usize),
) -> Marks {
    let mut m = Marks::default();
    let x0 = 15.0;
    let w = A4.0 - 30.0;
    text(
        &mut m,
        (x0, 12.0),
        5.5,
        HAlign::Left,
        true,
        format!("Tick-off sheet {}", pack.cabinet),
    );
    text(
        &mut m,
        (x0 + w, 14.0),
        3.2,
        HAlign::Right,
        false,
        format!("Page {} of {}", number.0, number.1),
    );
    let cut_outs = pack
        .cards
        .iter()
        .filter(|c| c.kind == CardKind::Opening)
        .count();
    if cut_outs > 0 {
        text(
            &mut m,
            (x0, 19.0),
            2.8,
            HAlign::Left,
            true,
            format!(
                "{cut_outs} CUT-OUT card{} at the front, not numbered: do {} FIRST, before the plate goes in.",
                if cut_outs == 1 { "" } else { "s" },
                if cut_outs == 1 { "it" } else { "them" }
            ),
        );
    }
    let outside = pack
        .cards
        .iter()
        .filter(|c| c.kind == CardKind::Outside)
        .count();
    if outside > 0 {
        text(
            &mut m,
            (x0, 21.4),
            2.6,
            HAlign::Left,
            true,
            format!(
                "{outside} wire card{} \"Wires outside the plate\" at the end, not numbered: supply and field wires.",
                if outside == 1 { "" } else { "s" }
            ),
        );
    }
    let top = 24.0;
    for (x, h) in [
        (0.0, "Step"),
        (11.0, "Phase"),
        (30.0, "Mark"),
        (56.0, "What to do"),
        (w - 10.0, "Done"),
    ] {
        text(&mut m, (x0 + x, top), 3.0, HAlign::Left, true, h);
    }
    line(&mut m, Layer::Table, (x0, top + 4.4), (x0 + w, top + 4.4));
    for (i, r) in pack.overview[rows].iter().enumerate() {
        let y = top + 6.5 + i as f64 * OVERVIEW_ROW_MM;
        text(&mut m, (x0, y), 3.2, HAlign::Left, true, r.step.to_string());
        text(
            &mut m,
            (x0 + 11.0, y),
            3.0,
            HAlign::Left,
            false,
            r.phase.name(),
        );
        text(
            &mut m,
            (x0 + 30.0, y),
            3.0,
            HAlign::Left,
            false,
            clip(&r.mark, 26.0, 3.0),
        );
        // The position is the point of the row: wrap to two lines, never cut it.
        let lines = wrap(&r.text, w - 56.0 - 12.0, 3.0);
        if lines.len() <= 1 {
            text(
                &mut m,
                (x0 + 56.0, y),
                3.0,
                HAlign::Left,
                false,
                r.text.clone(),
            );
        } else {
            let lines = wrap(&r.text, w - 56.0 - 12.0, 2.7);
            for (k, l) in lines.iter().take(2).enumerate() {
                text(
                    &mut m,
                    (x0 + 56.0, y - 1.0 + k as f64 * 3.1),
                    2.7,
                    HAlign::Left,
                    false,
                    l.clone(),
                );
            }
        }
        rect(
            &mut m,
            Layer::Table,
            (x0 + w - 8.0, y - 0.6),
            (x0 + w - 2.0, y + 5.0),
        );
        line(&mut m, Layer::Margin, (x0, y + 5.4), (x0 + w, y + 5.4));
    }
    m
}
