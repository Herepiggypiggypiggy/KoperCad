//! The workshop pack as a PDF: a cover with the tool list, a tick-off
//! overview of the build order, then the work cards, two per A4 page (one
//! step per half page, cut or fold at the line between them).
//!
//! A card carries a hand template drawn at true size where it fits its area
//! and at a stated smaller scale where it does not (then it says so in
//! words and the distance list is the thing to measure from). True size
//! depends on the print dialog: every card carries a 100 mm ruler. The cards
//! come from `novo_layout::workpack`. Output is deterministic.

use novo_canvas::Vec2;
use novo_layout::assembly::Phase;
use novo_layout::drill::{CutoutShape, mm};
use novo_layout::plate_drawing::{HAlign, Layer, Marks, Shape as MarkShape};
use novo_layout::workpack::{Card, CardKind, Changes, Pack, Template};

use crate::draw::PageWriter;
use crate::plate::render;
use crate::template::{Page, line, ruler, text, write_pages};

const A4: (f64, f64) = (210.0, 297.0);
const CARD_X: f64 = 10.0;
const CARD_W: f64 = 190.0;
/// The strip card's three tick boxes: first box x and step from card left.
const STRIP_BOX_X: f64 = 168.5;
const STRIP_BOX_STEP: f64 = 6.5;
const CARD_H: f64 = 138.0;
/// Top of the two cards on a page.
const CARD_Y: [f64; 2] = [6.0, 153.0];
/// Where the bottom zone (ticks, note, ruler) of a card starts.
const FOOT_Y: f64 = CARD_H - 17.0;
/// Left text column of a card with a block template beside it.
const LEFT_W: f64 = 104.0;
/// Room for a block template: its left edge, width and height.
const BLOCK_X: f64 = 118.0;
const BLOCK_W: f64 = CARD_W - BLOCK_X - 4.0;
const BLOCK_H: f64 = 94.0;
const HEAD_H: f64 = 11.0;
const BODY_TEXT_MM: f64 = 3.4;
const SMALL_TEXT_MM: f64 = 2.9;
const LINE_MM: f64 = 4.1;
const BOX_MM: f64 = 6.0;
/// Rows of the overview on one page.
const OVERVIEW_ROWS: usize = 38;
const OVERVIEW_ROW_MM: f64 = 6.2;

fn identity(p: (f64, f64)) -> Vec2 {
    Vec2::new(p.0 as f32, p.1 as f32)
}

pub(crate) fn page(marks: Marks) -> Page<'static> {
    Page {
        size: A4,
        draw: Box::new(move |w: &mut PageWriter<'_>| render(w, &marks, &identity, 1.0)),
    }
}

fn pages(pack: &Pack, project: &str, stamp: Option<&Stamp>) -> Vec<Page<'static>> {
    let mut out = vec![page(cover_marks(pack, project, stamp))];
    let sheets = pack.overview.len().div_ceil(OVERVIEW_ROWS);
    for i in 0..sheets {
        let a = i * OVERVIEW_ROWS;
        let b = (a + OVERVIEW_ROWS).min(pack.overview.len());
        out.push(page(overview_marks(pack, a..b, (i + 1, sheets))));
    }
    for pair in pack.cards.chunks(2) {
        let mut m = Marks::default();
        for (card, y0) in pair.iter().zip(CARD_Y) {
            let mut c = card_marks(card, &pack.cabinet, y0);
            if let Some(st) = stamp {
                stamp_card(&mut c, card, pack, y0, st);
            }
            m.shapes.extend(c.shapes);
            m.texts.extend(c.texts);
        }
        dashed(&mut m, Layer::Margin, (3.0, 148.5), (A4.0 - 3.0, 148.5));
        text(
            &mut m,
            (A4.0 - 4.0, 146.0),
            2.2,
            HAlign::Right,
            false,
            "cut or fold here",
        );
        out.push(page(m));
    }
    out
}

/// Number of A4 pages the packs make.
pub fn page_count(packs: &[Pack]) -> usize {
    packs
        .iter()
        .map(|p| 1 + p.overview.len().div_ceil(OVERVIEW_ROWS) + p.cards.len().div_ceil(2))
        .sum()
}

/// The workshop pack of every cabinet as one PDF. `None` when no cabinet has
/// a step to build.
pub fn export_workpack_pdf(packs: &[Pack], project_name: &str) -> Option<Vec<u8>> {
    export_workpack_pdf_stamped(packs, project_name, None)
}

/// The same with the revision and print date on the cover and every card,
/// and the cards that changed since an earlier print marked CHANGED.
pub fn export_workpack_pdf_stamped(
    packs: &[Pack],
    project_name: &str,
    stamp: Option<&Stamp>,
) -> Option<Vec<u8>> {
    let all: Vec<Page<'static>> = packs
        .iter()
        .filter(|p| !p.cards.is_empty())
        .flat_map(|p| pages(p, project_name, stamp))
        .collect();
    if all.is_empty() {
        return None;
    }
    Some(write_pages(
        &all,
        &format!("{project_name} - workshop pack"),
    ))
}

/// One card of a pack as a one-page PDF (the card on the top half of A4).
/// `None` when the pack has no card `index`.
pub fn export_card_pdf(pack: &Pack, index: usize, project_name: &str) -> Option<Vec<u8>> {
    export_card_pdf_stamped(pack, index, project_name, None)
}

/// One card with the revision, print date and CHANGED banner.
pub fn export_card_pdf_stamped(
    pack: &Pack,
    index: usize,
    project_name: &str,
    stamp: Option<&Stamp>,
) -> Option<Vec<u8>> {
    let card = pack.cards.get(index)?;
    let mut m = card_marks(card, &pack.cabinet, CARD_Y[0]);
    if let Some(st) = stamp {
        stamp_card(&mut m, card, pack, CARD_Y[0], st);
    }
    dashed(&mut m, Layer::Margin, (3.0, 148.5), (A4.0 - 3.0, 148.5));
    Some(write_pages(
        &[page(m)],
        &format!("{project_name} - work card {}", card.mark),
    ))
}

/// Phases that have a hand template, for callers that want to say so.
pub fn has_template(phase: Phase) -> bool {
    matches!(phase, Phase::Rails | Phase::Ducts | Phase::Devices)
}

mod card;
mod cover;
mod hand_template;
mod helpers;
mod rail;
mod tables;

pub use cover::Stamp;
pub use helpers::template_scale;
pub(crate) use helpers::{clip, dashed, rect};
pub use rail::{RailStripPlan, rail_strip_plan};

use card::*;
use cover::*;
use hand_template::*;
use helpers::*;
use rail::*;
use tables::*;

#[cfg(test)]
mod overview_tests;
#[cfg(test)]
mod rail_strip_tests;
#[cfg(test)]
mod tests;
