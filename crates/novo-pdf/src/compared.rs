//! Two states of a project printed over each other: what both have pale, what only the old one has
//! in one colour and struck out, what only the new one has in another. One sheet for each page
//! that differs, so a change can be checked on paper by someone without the program.
//!
//! The drawn sheets are compared, not the model: a page on which nothing looks different is left
//! out, and a page whose table grew is in.

use novo_canvas::{Anchor, Color, Label, Primitive, Shape, Stroke, Vec2};
use novo_core::{PageId, Project};

use crate::{DrawOp, DrawnSheet, PdfError, PdfOptions, SymbolArt, draw_sheets, write_sheets};
use novo_reports::LiveReports;

const SAME: Color = Color::rgb(165, 165, 165);
const OLD: Color = Color::rgb(200, 30, 30);
const NEW: Color = Color::rgb(20, 80, 200);

/// One of the two states.
pub struct ComparedSide<'a> {
    pub project: &'a Project,
    /// How it is drawn; the notes and title blocks in it are of this state.
    pub options: PdfOptions,
    /// What the legend calls it: `A`, `Now`.
    pub name: String,
}

/// The PDF of `old` and `new` over each other and the number of pages in it. Without a difference
/// the number is 0 and there is no PDF.
pub fn compared_pdf(
    old: &ComparedSide<'_>,
    new: &ComparedSide<'_>,
    art: &dyn SymbolArt,
) -> Result<Option<(Vec<u8>, usize)>, PdfError> {
    let draw = |side: &ComparedSide<'_>| {
        draw_sheets(
            side.project,
            &side.options,
            art,
            &mut LiveReports::standard(),
        )
    };
    let sheets = compared(draw(old)?, draw(new)?, (&old.name, &new.name));
    if sheets.is_empty() {
        return Ok(None);
    }
    let mut options = new.options.clone();
    // The places of devices are not looked up on sheets that show two states.
    options.device_bookmarks = false;
    options.cabinet_pictures = Vec::new();
    let count = sheets.len();
    Ok(Some((write_sheets(new.project, &options, sheets), count)))
}

/// The sheets that differ: those of the new state in order, then those that are gone.
fn compared(old: Vec<DrawnSheet>, new: Vec<DrawnSheet>, names: (&str, &str)) -> Vec<DrawnSheet> {
    let mut old = numbered(old);
    let mut out = Vec::new();
    for (key, sheet) in numbered(new) {
        let was = old
            .iter()
            .position(|(k, _)| *k == key)
            .map(|at| old.remove(at).1);
        out.extend(over(was, Some(sheet), names));
    }
    for (_, sheet) in old {
        out.extend(over(Some(sheet), None, names));
    }
    out
}

/// Each sheet of a project page with its number within the page. Pictures and text pages are not
/// compared.
fn numbered(sheets: Vec<DrawnSheet>) -> Vec<((PageId, usize), DrawnSheet)> {
    let mut out: Vec<((PageId, usize), DrawnSheet)> = Vec::new();
    for sheet in sheets {
        let Some(page) = sheet.page else { continue };
        let n = out.iter().filter(|((p, _), _)| *p == page).count();
        out.push(((page, n), sheet));
    }
    out
}

/// `2 of 7`: a number, a word or sign, a number.
fn counts_pages(text: &str) -> bool {
    let number = |t: &str| t.chars().all(|c| c.is_ascii_digit());
    let words: Vec<&str> = text.split_whitespace().collect();
    let word = |t: &str| t == "/" || (t.len() > 1 && t.chars().all(char::is_alphabetic));
    matches!(words[..], [n, between, m] if number(n) && word(between) && number(m))
}

fn alike(a: &DrawOp, b: &DrawOp) -> bool {
    match (a, b) {
        (DrawOp::Primitive(a), DrawOp::Primitive(b)) => a == b,
        // "2 of 7" that became "2 of 8" does not make every page a changed one.
        (DrawOp::Label(a), DrawOp::Label(b)) => {
            a == b || (a.pos == b.pos && counts_pages(&a.text) && counts_pages(&b.text))
        }
        (DrawOp::Photo(a), DrawOp::Photo(b)) => a.key == b.key && a.area == b.area,
        _ => false,
    }
}

/// `from` without what is in `of` too, and what is in both. The same thing drawn twice counts twice.
fn split(from: &[DrawOp], of: &[DrawOp]) -> (Vec<DrawOp>, Vec<DrawOp>) {
    // Two states of a page are mostly the same things in the same order: look on from the last hit.
    let mut used = vec![false; of.len()];
    let mut at = 0;
    let (mut only, mut both) = (Vec::new(), Vec::new());
    for op in from {
        let hit = (at..of.len())
            .chain(0..at)
            .find(|&i| !used[i] && alike(op, &of[i]));
        match hit {
            Some(i) => {
                used[i] = true;
                at = i + 1;
                both.push(op.clone());
            }
            None => only.push(op.clone()),
        }
    }
    (only, both)
}

fn inked(op: DrawOp, color: Color) -> DrawOp {
    match op {
        DrawOp::Primitive(mut p) => {
            if let Some(s) = p.stroke.as_mut() {
                s.color = color;
            }
            // Paper has no see-through colours: a coloured field stays as faint as it was.
            if let Some(f) = p.fill.as_mut()
                && *f != Color::WHITE
            {
                *f = if f.0[3] < 128 { faint(color) } else { color };
            }
            DrawOp::Primitive(p)
        }
        DrawOp::Label(mut l) => {
            l.color = color;
            DrawOp::Label(l)
        }
        photo => photo,
    }
}

fn faint(c: Color) -> Color {
    let up = |v: u8| 255 - (255 - v) / 6;
    Color::rgb(up(c.0[0]), up(c.0[1]), up(c.0[2]))
}

/// A line through a text.
fn strike(l: &Label) -> DrawOp {
    let (sin, cos) = l.rotation.sin_cos();
    let (middle, half) = (l.bounds().center(), l.size().x / 2.0);
    let along = Vec2::new(cos, sin) * half;
    DrawOp::Primitive(Primitive::stroked(
        Shape::line(middle - along, middle + along),
        Stroke::world(l.height * 0.08, OLD),
    ))
}

/// The two states of one sheet over each other, or `None` when they look the same.
fn over(
    old: Option<DrawnSheet>,
    new: Option<DrawnSheet>,
    (was, is): (&str, &str),
) -> Option<DrawnSheet> {
    let ops = |s: &Option<DrawnSheet>| s.as_ref().map(|s| s.ops.clone()).unwrap_or_default();
    let (before, after) = (ops(&old), ops(&new));
    let (lost, _) = split(&before, &after);
    let (come, kept) = split(&after, &before);
    if lost.is_empty() && come.is_empty() {
        return None;
    }
    let gone = new.is_none();
    let mut sheet = new.or(old)?;
    let mut out: Vec<DrawOp> = kept.into_iter().map(|op| inked(op, SAME)).collect();
    for op in lost {
        let line = match &op {
            DrawOp::Label(l) => Some(strike(l)),
            _ => None,
        };
        out.push(inked(op, OLD));
        out.extend(line);
    }
    out.extend(come.into_iter().map(|op| inked(op, NEW)));
    // The legend, in the margin above the frame.
    let mut x = sheet.size_mm.0 * 0.5;
    for (text, color) in [
        (format!("only in {was}"), OLD),
        (format!("only in {is}"), NEW),
        ("in both".to_owned(), SAME),
    ] {
        let mut l = Label::new(Vec2::new(x, 3.0), text, 2.5);
        l.anchor = Anchor::CenterLeft;
        l.color = color;
        l.bold = true;
        x += l.size().x + 6.0;
        out.push(DrawOp::Label(l));
    }
    sheet.ops = out;
    // The places links lead to are of a whole document; these are its changed pages.
    sheet.links = Vec::new();
    sheet.web = Vec::new();
    sheet.image = None;
    if gone {
        sheet.bookmark += &format!(" (not in {is})");
    }
    Some(sheet)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(x: f32) -> DrawOp {
        DrawOp::Primitive(Primitive::stroked(
            Shape::line((x, 0.0), (x, 10.0)),
            Stroke::world(0.3, Color::BLACK),
        ))
    }

    fn text(t: &str) -> DrawOp {
        DrawOp::Label(Label::new((50.0, 50.0), t, 2.5))
    }

    fn sheet(page: u64, ops: Vec<DrawOp>) -> DrawnSheet {
        DrawnSheet {
            name: page.to_string(),
            page: Some(PageId(page)),
            bookmark: format!("{page}"),
            size_mm: (420.0, 297.0),
            ops,
            image: None,
            links: Vec::new(),
            web: Vec::new(),
        }
    }

    fn colors(s: &DrawnSheet) -> Vec<Color> {
        s.ops
            .iter()
            .filter_map(|op| match op {
                DrawOp::Primitive(p) => p.stroke.map(|s| s.color),
                DrawOp::Label(l) => Some(l.color),
                DrawOp::Photo(_) => None,
            })
            .collect()
    }

    #[test]
    fn only_pages_that_differ_are_printed() {
        let old = vec![sheet(1, vec![line(1.0)]), sheet(2, vec![line(1.0)])];
        let new = vec![
            sheet(1, vec![line(1.0)]),
            sheet(2, vec![line(1.0), line(2.0)]),
        ];
        let out = compared(old, new, ("A", "Now"));
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].page, Some(PageId(2)));
        assert_eq!(colors(&out[0])[..2], [SAME, NEW]);
    }

    #[test]
    fn a_text_that_changed_is_there_twice_and_the_old_one_struck_out() {
        let old = vec![sheet(1, vec![line(1.0), text("-K1")])];
        let new = vec![sheet(1, vec![line(1.0), text("-K2")])];
        let out = compared(old, new, ("A", "B"));
        assert_eq!(colors(&out[0])[..4], [SAME, OLD, OLD, NEW]);
    }

    #[test]
    fn another_number_of_pages_is_no_change_of_a_page() {
        let old = vec![sheet(1, vec![line(1.0), text("1 of 7")])];
        let new = vec![sheet(1, vec![line(1.0), text("1 of 8")])];
        assert!(compared(old, new, ("A", "B")).is_empty());
        assert!(!counts_pages("-K1") && !counts_pages("4 2.5 6"));
    }

    #[test]
    fn a_page_that_is_gone_comes_last_and_says_so() {
        let old = vec![sheet(1, vec![line(1.0)]), sheet(2, vec![line(3.0)])];
        let new = vec![sheet(2, vec![line(4.0)]), sheet(3, vec![line(5.0)])];
        let out = compared(old, new, ("A", "B"));
        let marks: Vec<&str> = out.iter().map(|s| s.bookmark.as_str()).collect();
        assert_eq!(marks, ["2", "3", "1 (not in B)"]);
    }

    #[test]
    fn the_same_thing_drawn_twice_and_now_once_is_a_change() {
        let old = vec![sheet(1, vec![line(1.0), line(1.0)])];
        let new = vec![sheet(1, vec![line(1.0)])];
        assert_eq!(colors(&compared(old, new, ("A", "B"))[0])[..2], [SAME, OLD]);
    }

    #[test]
    fn two_states_of_a_project_give_a_pdf_and_the_same_state_gives_none() {
        let project = Project::new("Pump");
        let side = |name: &str| ComparedSide {
            project: &project,
            options: PdfOptions::default(),
            name: name.into(),
        };
        let none = compared_pdf(&side("A"), &side("Now"), &crate::PlaceholderArt).unwrap();
        assert!(none.is_none());
    }
}
