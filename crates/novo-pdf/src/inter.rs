//! Text that Helvetica's WinAnsi encoding cannot carry (Ω, Greek, ≤, CJK
//! where Inter has it), in an embedded subset of the Inter font novo-theme
//! bundles for the interface.
//!
//! A line that fits WinAnsi stays in Helvetica, which every reader has, so
//! most exports embed nothing. Any other line is set in Inter, and a
//! character Inter lacks comes from the first font pack font that has it, so
//! a line may be drawn in several runs on one baseline. Only the glyphs used
//! are embedded, as a CID font with a ToUnicode map, so the text can be
//! searched and copied. Characters no face has print as the empty `.notdef` box.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use novo_canvas::Vec2;
use pdf_writer::types::{CidFontType, FontFlags, SystemInfo, UnicodeCmap};
use pdf_writer::{Finish, Name, Pdf, Rect, Ref, Str};
use subsetter::GlyphRemapper;
use ttf_parser::{Face, GlyphId};

/// Inter Regular, the interface font (SIL Open Font License, see
/// `crates/novo-theme/assets/fonts/Inter-LICENSE.txt`).
const INTER: &[u8] = include_bytes!("../../novo-theme/assets/fonts/Inter-Regular.ttf");

/// Resource names of the faces: Inter, then the font pack's fonts.
const FACE_NAMES: [&[u8]; 9] = [
    b"F2", b"FP1", b"FP2", b"FP3", b"FP4", b"FP5", b"FP6", b"FP7", b"FP8",
];

/// The resource name of face `face` (0 is Inter, 1.. the font pack).
pub fn font_name(face: usize) -> &'static [u8] {
    FACE_NAMES[face.min(FACE_NAMES.len() - 1)]
}

const IDENTITY: SystemInfo = SystemInfo {
    registry: Str(b"Adobe"),
    ordering: Str(b"Identity"),
    supplement: 0,
};

static PACK: OnceLock<Vec<&'static [u8]>> = OnceLock::new();

/// Fonts for scripts Inter lacks (the person's font pack), tried in order for
/// a line Inter cannot carry. Set once at start-up; later calls are ignored.
/// The files are kept for the life of the program.
pub fn set_fallback_fonts(fonts: Vec<Vec<u8>>) {
    let usable: Vec<&'static [u8]> = fonts
        .into_iter()
        .filter(|b| embeddable(b))
        .take(FACE_NAMES.len() - 1)
        .map(|b| &*Box::leak(b.into_boxed_slice()))
        .collect();
    let _ = PACK.set(usable);
}

/// Characters that only shape an emoji sequence and draw nothing in a one-colour font:
/// variation selectors (the emoji or text form), the zero-width joiner and space, and the
/// skin-tone modifiers. A sequence such as "👍🏽" prints as its base character.
fn is_sequence_mark(c: char) -> bool {
    matches!(c as u32, 0xFE00..=0xFE0F | 0x200B | 0x200D | 0x1F3FB..=0x1F3FF)
}

/// Whether `c` is a Hebrew letter or point (Hebrew block and its presentation forms).
fn is_hebrew(c: char) -> bool {
    matches!(c as u32, 0x0590..=0x05FF | 0xFB1D..=0xFB4F)
}

/// Whether `c` is a combining mark that sits on the letter before it (Hebrew points and
/// cantillation, Arabic vowel signs and Quranic marks, the general combining diacritics).
fn is_mark(c: char) -> bool {
    matches!(c as u32,
        0x0300..=0x036F
        | 0x0591..=0x05BD
        | 0x05BF
        | 0x05C1..=0x05C2
        | 0x05C4..=0x05C5
        | 0x05C7
        | 0x064B..=0x065F
        | 0x0670
        | 0x06D6..=0x06DC
        | 0x06DF..=0x06E4
        | 0x06E7..=0x06E8
        | 0x06EA..=0x06ED)
}

/// `text` with its letters in reverse order but each combining mark kept after its letter,
/// as a right-to-left run is laid out left to right (brackets mirrored).
fn reversed_clusters(text: &str) -> impl Iterator<Item = char> {
    let mut clusters: Vec<Vec<char>> = Vec::new();
    for c in text.chars() {
        match clusters.last_mut() {
            Some(last) if is_mark(c) => last.push(c),
            _ => clusters.push(vec![c]),
        }
    }
    clusters.into_iter().rev().flatten().map(mirrored)
}

/// The mirror image of a bracket in right-to-left text; other characters are unchanged.
fn mirrored(c: char) -> char {
    match c {
        '(' => ')',
        ')' => '(',
        '[' => ']',
        ']' => '[',
        '{' => '}',
        '}' => '{',
        '<' => '>',
        '>' => '<',
        '«' => '»',
        '»' => '«',
        other => other,
    }
}

/// `line` in display order. A line with Hebrew is reordered by the Unicode bidirectional
/// algorithm, so right-to-left text reads right to left on the page and numbers and Latin
/// words inside it keep their order; the characters are drawn left to right, as the PDF
/// writer places them. Any other line is returned as it is, so Latin and CJK output does not
/// change. Arabic letters are joined first (see `arabic`).
fn display_order(line: &str, has: impl Fn(char) -> bool) -> std::borrow::Cow<'_, str> {
    let arabic = line.chars().any(crate::arabic::is_arabic);
    if !arabic && !line.chars().any(is_hebrew) {
        return std::borrow::Cow::Borrowed(line);
    }
    // Arabic letters take their joined forms first, then the line is put in display order.
    let shaped = if arabic {
        std::borrow::Cow::Owned(crate::arabic::shape(line, has))
    } else {
        std::borrow::Cow::Borrowed(line)
    };
    let line: &str = &shaped;
    let info = unicode_bidi::BidiInfo::new(line, None);
    let mut out = String::with_capacity(line.len());
    for para in &info.paragraphs {
        let (levels, runs) = info.visual_runs(para, para.range.clone());
        for run in runs {
            let text = &line[run.clone()];
            if levels[run.start].is_rtl() {
                out.extend(reversed_clusters(text));
            } else {
                out.push_str(text);
            }
        }
    }
    std::borrow::Cow::Owned(out)
}

/// Whether the line's paragraph reads right to left: its first letter with a strong direction
/// is Hebrew or Arabic (the Unicode bidirectional algorithm's default rule). Lines without
/// such letters, which is every Latin and CJK line, are left to right.
pub fn is_rtl(line: &str) -> bool {
    if !line
        .chars()
        .any(|c| is_hebrew(c) || crate::arabic::is_arabic(c))
    {
        return false;
    }
    let info = unicode_bidi::BidiInfo::new(line, None);
    info.paragraphs.first().is_some_and(|p| p.level.is_rtl())
}

/// Whether `bytes` is a font that may be embedded in a document: it parses and its OS/2
/// `fsType` is not "restricted license embedding" (a font with no OS/2 table is allowed).
fn embeddable(bytes: &[u8]) -> bool {
    Face::parse(bytes, 0)
        .is_ok_and(|f| f.permissions() != Some(ttf_parser::Permissions::Restricted))
}

/// A piece of a run: glyph ids to show, or a move along the baseline.
#[derive(Debug, Clone, PartialEq)]
pub enum Piece {
    /// Two-byte subset glyph ids.
    Glyphs(Vec<u8>),
    /// Move the pen right by this many thousandths of the font size (negative is left).
    Move(f32),
}

/// One face of the export: its glyphs numbered in order of first use.
struct Slot {
    data: &'static [u8],
    face: Face<'static>,
    remapper: GlyphRemapper,
    /// Subset glyph id → width (1/1000 em) and the character it shows.
    glyphs: BTreeMap<u16, (f32, Option<char>)>,
}

impl Slot {
    fn new(data: &'static [u8]) -> Option<Self> {
        Some(Self {
            data,
            face: Face::parse(data, 0).ok()?,
            remapper: GlyphRemapper::new(),
            glyphs: BTreeMap::new(),
        })
    }

    fn per_mille(&self, units: f32) -> f32 {
        units * 1000.0 / f32::from(self.face.units_per_em())
    }
}

/// One letter of a line that is drawn as a picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placed {
    face: usize,
    glyph: GlyphId,
    /// From the start of the line, in units of the font size.
    pub x: f32,
}

/// Collects the outline of a letter as lines.
struct Pen {
    em: f32,
    lines: Vec<Vec<Vec2>>,
}

impl Pen {
    /// Lines for one curve: enough for a letter of a page at 300 dots per inch.
    const STEPS: usize = 6;

    fn curve(&mut self, at: impl Fn(f32) -> Vec2) {
        if let Some(line) = self.lines.last_mut() {
            line.extend((1..=Self::STEPS).map(|i| at(i as f32 / Self::STEPS as f32)));
        }
    }

    fn last(&self) -> Vec2 {
        self.lines
            .last()
            .and_then(|l| l.last())
            .copied()
            .unwrap_or(Vec2::ZERO)
    }
}

impl ttf_parser::OutlineBuilder for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.lines.push(vec![Vec2::new(x, y) / self.em]);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let to = Vec2::new(x, y) / self.em;
        if let Some(line) = self.lines.last_mut() {
            line.push(to);
        }
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (a, b, c) = (
            self.last(),
            Vec2::new(x1, y1) / self.em,
            Vec2::new(x, y) / self.em,
        );
        self.curve(|t| a.lerp(b, t).lerp(b.lerp(c, t), t));
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let a = self.last();
        let [b, c, d] = [(x1, y1), (x2, y2), (x, y)].map(|(x, y)| Vec2::new(x, y) / self.em);
        self.curve(|t| {
            let (ab, bc, cd) = (a.lerp(b, t), b.lerp(c, t), c.lerp(d, t));
            ab.lerp(bc, t).lerp(bc.lerp(cd, t), t)
        });
    }

    fn close(&mut self) {}
}

/// The glyphs an export uses, numbered in order of first use: Inter first,
/// then the font pack's fonts for lines Inter cannot carry.
pub struct Inter {
    slots: Vec<Slot>,
}

impl Inter {
    pub fn new() -> Self {
        let mut slots = vec![Slot::new(INTER).expect("the bundled Inter font parses")];
        slots.extend(
            PACK.get()
                .into_iter()
                .flatten()
                .filter_map(|data| Slot::new(data)),
        );
        Self { slots }
    }

    /// The first face that has a glyph for `c`: Inter, else the first pack font.
    fn face_of(&self, c: char) -> Option<usize> {
        self.slots
            .iter()
            .position(|s| s.face.glyph_index(c).is_some())
    }

    /// One line as two-byte subset glyph ids, and its width in units of
    /// the font size.
    #[cfg(test)]
    pub fn encode(&mut self, line: &str) -> (Vec<u8>, f32) {
        let (runs, width) = self.encode_runs(line);
        let bytes = runs
            .into_iter()
            .flat_map(|(_, pieces)| pieces)
            .filter_map(|p| match p {
                Piece::Glyphs(b) => Some(b),
                Piece::Move(_) => None,
            })
            .flatten()
            .collect();
        (bytes, width)
    }

    /// The line as runs, each set in one face (a character takes the first face that has it,
    /// spaces and other characters no face has stay with the run before), with the whole
    /// line's width in units of the font size. A line one face carries is a single run.
    /// A combining mark is centred over the letter before it (moves out and back), so Hebrew
    /// points and Arabic vowel signs sit on their letters without the font's own positioning.
    pub fn encode_runs(&mut self, line: &str) -> (Vec<(usize, Vec<Piece>)>, f32) {
        let shown = display_order(line, |c| self.face_of(c).is_some());
        let chars: Vec<char> = shown
            .chars()
            .filter(|c| !is_sequence_mark(*c))
            .map(|c| if c == '\t' { ' ' } else { c })
            .collect();
        // The face of each character; blanks and unknown characters inherit.
        let own: Vec<Option<usize>> = chars
            .iter()
            .map(|c| {
                if c.is_whitespace() {
                    None
                } else {
                    self.face_of(*c)
                }
            })
            .collect();
        let first = own.iter().flatten().next().copied().unwrap_or(0);
        let mut at = first;
        let mut runs: Vec<(usize, Vec<Piece>)> = Vec::new();
        let mut width = 0.0;
        // The last letter shown: (face, advance, centre of its outline), thousandths of an em.
        let mut base: Option<(usize, f32, f32)> = None;
        for (c, own) in chars.iter().zip(&own) {
            at = own.unwrap_or(at);
            let slot = &mut self.slots[at];
            let gid = slot.face.glyph_index(*c).unwrap_or(GlyphId(0));
            let advance = slot.face.glyph_hor_advance(gid).unwrap_or(0);
            let w = slot.per_mille(f32::from(advance));
            let centre = slot
                .face
                .glyph_bounding_box(gid)
                .map(|r| slot.per_mille(f32::from(r.x_min) + f32::from(r.x_max)) / 2.0);
            let new = slot.remapper.remap(gid.0);
            slot.glyphs
                .entry(new)
                .or_insert((w, (gid.0 != 0).then_some(*c)));
            if runs.last().is_none_or(|(f, _)| *f != at) {
                runs.push((at, Vec::new()));
            }
            let pieces = &mut runs.last_mut().expect("a run was just pushed").1;
            let attach = match (is_mark(*c), base, centre) {
                (true, Some((f, base_w, base_centre)), Some(mark_centre)) if f == at => {
                    Some(base_centre - mark_centre - base_w)
                }
                _ => None,
            };
            if let Some(out) = attach {
                // Out to the centre of the letter, show the mark, and back to the letter's end.
                pieces.push(Piece::Move(out));
                pieces.push(Piece::Glyphs(new.to_be_bytes().to_vec()));
                pieces.push(Piece::Move(-(out + w)));
                continue;
            }
            match pieces.last_mut() {
                Some(Piece::Glyphs(b)) => b.extend(new.to_be_bytes()),
                _ => pieces.push(Piece::Glyphs(new.to_be_bytes().to_vec())),
            }
            width += w;
            if !is_mark(*c) {
                base = centre.map(|ctr| (at, w, ctr));
            }
        }
        (runs, width / 1000.0)
    }

    /// The line as letters with their places, for a picture instead of a PDF, and its width in
    /// units of the font size. The order, the fonts and the marks are those of
    /// [`Inter::encode_runs`].
    pub fn place(&self, line: &str) -> (Vec<Placed>, f32) {
        let shown = display_order(line, |c| self.face_of(c).is_some());
        let mut out: Vec<Placed> = Vec::new();
        let mut face = 0;
        let mut pen = 0.0;
        // The last letter: its font and the middle of its outline.
        let mut base: Option<(usize, f32)> = None;
        for c in shown.chars().filter(|c| !is_sequence_mark(*c)) {
            let c = if c == '\t' { ' ' } else { c };
            if !c.is_whitespace() {
                face = self.face_of(c).unwrap_or(face);
            }
            let slot = &self.slots[face];
            let glyph = slot.face.glyph_index(c).unwrap_or(GlyphId(0));
            let em = |units: f32| slot.per_mille(units) / 1000.0;
            let middle = slot
                .face
                .glyph_bounding_box(glyph)
                .map(|r| em(f32::from(r.x_min) + f32::from(r.x_max)) / 2.0);
            let over = match (is_mark(c), base, middle) {
                (true, Some((f, at)), Some(middle)) if f == face => Some(at - middle),
                _ => None,
            };
            out.push(Placed {
                face,
                glyph,
                x: over.unwrap_or(pen),
            });
            if over.is_none() {
                base = middle.map(|m| (face, pen + m)).filter(|_| !is_mark(c));
                pen += em(f32::from(slot.face.glyph_hor_advance(glyph).unwrap_or(0)));
            }
        }
        (out, pen)
    }

    /// The outlines of a letter, y up, in units of the font size, curves cut into short lines.
    pub fn contours(&self, placed: &Placed) -> Vec<Vec<Vec2>> {
        let slot = &self.slots[placed.face.min(self.slots.len() - 1)];
        let mut pen = Pen {
            em: f32::from(slot.face.units_per_em()),
            lines: Vec::new(),
        };
        slot.face.outline_glyph(placed.glyph, &mut pen);
        pen.lines
    }

    /// Writes face `face` (Type 0 at `font`, with its CID font, descriptor,
    /// subset file and ToUnicode map at fresh refs from `alloc`).
    pub fn write(&self, pdf: &mut Pdf, face: usize, font: Ref, mut alloc: impl FnMut() -> Ref) {
        let slot = &self.slots[face.min(self.slots.len() - 1)];
        let (cid, descriptor, file, to_unicode) = (alloc(), alloc(), alloc(), alloc());
        // A subset is named with a tag unique to its glyphs (PDF 9.6.4),
        // derived from them so exports stay reproducible.
        let mut hash: u32 = 0x811c_9dc5;
        for gid in slot.remapper.remapped_gids() {
            for b in gid.to_be_bytes() {
                hash = (hash ^ u32::from(b)).wrapping_mul(0x0100_0193);
            }
        }
        let tag: String = (0..6)
            .map(|i| char::from(b'A' + ((hash >> (i * 5)) % 26) as u8))
            .collect();
        let base = if face == 0 {
            format!("{tag}+Inter-Regular")
        } else {
            format!("{tag}+PackFont{face}")
        };

        pdf.type0_font(font)
            .base_font(Name(base.as_bytes()))
            .encoding_predefined(Name(b"Identity-H"))
            .descendant_font(cid)
            .to_unicode(to_unicode);

        let mut cid_font = pdf.cid_font(cid);
        cid_font
            .subtype(CidFontType::Type2)
            .base_font(Name(base.as_bytes()))
            .system_info(IDENTITY)
            .font_descriptor(descriptor)
            .default_width(0.0)
            .cid_to_gid_map_predefined(Name(b"Identity"));
        let mut widths = cid_font.widths();
        for (gid, (w, _)) in &slot.glyphs {
            widths.consecutive(*gid, [*w]);
        }
        widths.finish();
        cid_font.finish();

        let b = slot.face.global_bounding_box();
        let s = |v: i16| slot.per_mille(f32::from(v));
        pdf.font_descriptor(descriptor)
            .name(Name(base.as_bytes()))
            .flags(FontFlags::NON_SYMBOLIC)
            .bbox(Rect::new(s(b.x_min), s(b.y_min), s(b.x_max), s(b.y_max)))
            .italic_angle(0.0)
            .ascent(s(slot.face.ascender()))
            .descent(s(slot.face.descender()))
            .cap_height(s(slot.face.capital_height().unwrap_or(1490)))
            .stem_v(80.0)
            .font_file2(file);

        // A collection (.ttc) is subset by its first font, as it is parsed.
        let data =
            subsetter::subset(slot.data, 0, &slot.remapper).expect("a font that parsed subsets");
        pdf.stream(file, &data)
            .pair(Name(b"Length1"), data.len() as i32);

        let mut cmap = UnicodeCmap::new(Name(b"Custom"), IDENTITY);
        for (gid, (_, c)) in &slot.glyphs {
            if let Some(c) = c {
                cmap.pair(*gid, *c);
            }
        }
        pdf.cmap(to_unicode, &cmap.finish());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inter_has_the_symbols_electrical_drawings_use() {
        let mut inter = Inter::new();
        for c in ['Ω', 'µ', '≤', '≥', 'φ', 'Δ', '√', '→'] {
            let (bytes, width) = inter.encode(&c.to_string());
            assert_ne!(bytes, [0, 0], "{c} missing from Inter");
            assert!(width > 0.0, "{c}");
        }
    }

    #[test]
    fn glyphs_are_numbered_in_order_of_first_use() {
        let mut inter = Inter::new();
        let (a, _) = inter.encode("Ωa");
        let (b, _) = inter.encode("aΩ");
        assert_eq!(a, [0, 1, 0, 2]);
        assert_eq!(b, [0, 2, 0, 1]);
    }
}

#[cfg(test)]
mod pack_tests {
    use super::*;

    /// A tiny CJK test font shipped with the tests (see its NOTICE file).
    fn cjk_font() -> Option<Vec<u8>> {
        Some(include_bytes!("../tests/fixtures/cjk-test-subset.ttf").to_vec())
    }

    #[test]
    fn a_mixed_line_is_split_into_runs_by_face() {
        set_fallback_fonts(vec![cjk_font().unwrap()]);
        let mut inter = Inter::new();
        let (runs, width) = inter.encode_runs("Ω 电机 5 kW");
        let faces: Vec<usize> = runs.iter().map(|r| r.0).collect();
        assert_eq!(faces, [0, 1, 0], "Inter, the pack font, Inter again");
        for (_, pieces) in &runs {
            for piece in pieces {
                if let Piece::Glyphs(bytes) = piece {
                    assert!(bytes.chunks(2).all(|g| g != [0, 0]), "no .notdef box");
                }
            }
        }
        assert!(width > 0.0);
    }

    #[test]
    fn a_font_that_forbids_embedding_is_refused() {
        let mut font = include_bytes!("../tests/fixtures/cjk-test-subset.ttf").to_vec();
        assert!(embeddable(&font));
        // OS/2 fsType (offset 8 in the table) to 2: restricted license embedding.
        let at = font
            .windows(4)
            .position(|w| w == b"OS/2")
            .map(|i| u32::from_be_bytes(font[i + 8..i + 12].try_into().unwrap()) as usize)
            .unwrap();
        font[at + 8..at + 10].copy_from_slice(&2u16.to_be_bytes());
        assert!(!embeddable(&font));
    }

    #[test]
    fn a_cjk_line_is_set_in_the_pack_font_and_a_latin_line_stays_in_inter() {
        let Some(bytes) = cjk_font() else {
            return;
        };
        set_fallback_fonts(vec![bytes]);
        let mut inter = Inter::new();
        let (latin, _) = inter.encode_runs("Motor Ω");
        let (cjk, width) = inter.encode_runs("电机");
        assert_eq!(latin.len(), 1);
        assert_eq!(latin[0].0, 0);
        assert_eq!(cjk.len(), 1);
        assert_eq!(cjk[0].0, 1, "CJK goes to the first pack font");
        let Piece::Glyphs(first) = &cjk[0].1[0] else {
            panic!("glyphs first");
        };
        assert_ne!(&first[..2], [0, 0], "the CJK glyph is not .notdef");
        assert!(width > 0.0);
        let mut pdf = Pdf::new();
        let mut next = 10;
        let mut alloc = || {
            next += 1;
            Ref::new(next)
        };
        inter.write(&mut pdf, 1, Ref::new(5), &mut alloc);
        assert!(pdf.finish().len() > 200);
    }
}

#[cfg(test)]
mod bidi_tests {
    use super::*;

    #[test]
    fn hebrew_is_reordered_and_numbers_keep_their_order() {
        // Logical "אבג 123": right-to-left text with a number, displayed with the
        // number on the left and the letters reversed.
        assert_eq!(display_order("אבג 123", |_| true), "123 גבא");
        assert_eq!(display_order("אבג", |_| true), "גבא");
    }

    #[test]
    fn brackets_are_mirrored_in_right_to_left_text() {
        assert_eq!(display_order("(אב)", |_| true), "(בא)");
    }

    #[test]
    fn a_paragraph_is_right_to_left_when_its_first_letter_is() {
        assert!(is_rtl("אבג abc"));
        assert!(is_rtl("12 אבג"));
        assert!(!is_rtl("abc אבג"));
        assert!(!is_rtl("Motor 电机"));
        assert!(is_rtl("\u{0628}\u{0628}"));
    }

    #[test]
    fn a_point_stays_after_its_letter_when_a_run_is_reversed() {
        // Logical: shin, shin dot (U+05C1), lamed. Displayed right to left: lamed first,
        // then the shin with its point after it.
        assert_eq!(
            display_order("\u{05E9}\u{05C1}\u{05DC}", |_| true),
            "\u{05DC}\u{05E9}\u{05C1}"
        );
    }

    #[test]
    fn a_line_without_hebrew_is_left_alone() {
        assert!(matches!(
            display_order("Motor Ω 电机", |_| true),
            std::borrow::Cow::Borrowed(_)
        ));
    }
}

#[cfg(test)]
mod arabic_order_tests {
    use super::*;

    #[test]
    fn an_arabic_word_is_joined_and_reads_right_to_left() {
        // beh beh beh (logical, initial to final): joined forms, then reversed for display.
        assert_eq!(
            display_order("\u{0628}\u{0628}\u{0628}", |_| true),
            "\u{FE90}\u{FE92}\u{FE91}"
        );
    }

    #[test]
    fn arabic_with_a_number_keeps_the_number_in_order() {
        assert_eq!(
            display_order("\u{0628}\u{0628} 12", |_| true),
            "12 \u{FE90}\u{FE91}"
        );
    }
}
