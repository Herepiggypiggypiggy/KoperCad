//! Arabic letter shaping: each letter takes its isolated, final, initial or medial form from
//! the Unicode Arabic Presentation Forms-B block (and Forms-A for the Persian and Urdu letters),
//! and lam followed by alef becomes one ligature, so a joined word draws joined.
//!
//! This is the classic table method: it needs a font that has those presentation glyphs
//! (Noto Sans Arabic and most system Arabic fonts do). Where the font has no glyph for a form
//! the letter keeps its base form, unjoined. Tashkeel (the vowel marks) are transparent: they
//! do not break a join. The ordering of the line, right to left, is done by `unicode-bidi`
//! after shaping, in `inter.rs`.

/// (letter, [isolated, final, initial, medial]); `\0` where the letter has no such form.
const FORMS: &[(char, [char; 4])] = &[
    ('\u{0621}', ['\u{FE80}', '\0', '\0', '\0']),
    ('\u{0622}', ['\u{FE81}', '\u{FE82}', '\0', '\0']),
    ('\u{0623}', ['\u{FE83}', '\u{FE84}', '\0', '\0']),
    ('\u{0624}', ['\u{FE85}', '\u{FE86}', '\0', '\0']),
    ('\u{0625}', ['\u{FE87}', '\u{FE88}', '\0', '\0']),
    ('\u{0626}', ['\u{FE89}', '\u{FE8A}', '\u{FE8B}', '\u{FE8C}']),
    ('\u{0627}', ['\u{FE8D}', '\u{FE8E}', '\0', '\0']),
    ('\u{0628}', ['\u{FE8F}', '\u{FE90}', '\u{FE91}', '\u{FE92}']),
    ('\u{0629}', ['\u{FE93}', '\u{FE94}', '\0', '\0']),
    ('\u{062A}', ['\u{FE95}', '\u{FE96}', '\u{FE97}', '\u{FE98}']),
    ('\u{062B}', ['\u{FE99}', '\u{FE9A}', '\u{FE9B}', '\u{FE9C}']),
    ('\u{062C}', ['\u{FE9D}', '\u{FE9E}', '\u{FE9F}', '\u{FEA0}']),
    ('\u{062D}', ['\u{FEA1}', '\u{FEA2}', '\u{FEA3}', '\u{FEA4}']),
    ('\u{062E}', ['\u{FEA5}', '\u{FEA6}', '\u{FEA7}', '\u{FEA8}']),
    ('\u{062F}', ['\u{FEA9}', '\u{FEAA}', '\0', '\0']),
    ('\u{0630}', ['\u{FEAB}', '\u{FEAC}', '\0', '\0']),
    ('\u{0631}', ['\u{FEAD}', '\u{FEAE}', '\0', '\0']),
    ('\u{0632}', ['\u{FEAF}', '\u{FEB0}', '\0', '\0']),
    ('\u{0633}', ['\u{FEB1}', '\u{FEB2}', '\u{FEB3}', '\u{FEB4}']),
    ('\u{0634}', ['\u{FEB5}', '\u{FEB6}', '\u{FEB7}', '\u{FEB8}']),
    ('\u{0635}', ['\u{FEB9}', '\u{FEBA}', '\u{FEBB}', '\u{FEBC}']),
    ('\u{0636}', ['\u{FEBD}', '\u{FEBE}', '\u{FEBF}', '\u{FEC0}']),
    ('\u{0637}', ['\u{FEC1}', '\u{FEC2}', '\u{FEC3}', '\u{FEC4}']),
    ('\u{0638}', ['\u{FEC5}', '\u{FEC6}', '\u{FEC7}', '\u{FEC8}']),
    ('\u{0639}', ['\u{FEC9}', '\u{FECA}', '\u{FECB}', '\u{FECC}']),
    ('\u{063A}', ['\u{FECD}', '\u{FECE}', '\u{FECF}', '\u{FED0}']),
    ('\u{0641}', ['\u{FED1}', '\u{FED2}', '\u{FED3}', '\u{FED4}']),
    ('\u{0642}', ['\u{FED5}', '\u{FED6}', '\u{FED7}', '\u{FED8}']),
    ('\u{0643}', ['\u{FED9}', '\u{FEDA}', '\u{FEDB}', '\u{FEDC}']),
    ('\u{0644}', ['\u{FEDD}', '\u{FEDE}', '\u{FEDF}', '\u{FEE0}']),
    ('\u{0645}', ['\u{FEE1}', '\u{FEE2}', '\u{FEE3}', '\u{FEE4}']),
    ('\u{0646}', ['\u{FEE5}', '\u{FEE6}', '\u{FEE7}', '\u{FEE8}']),
    ('\u{0647}', ['\u{FEE9}', '\u{FEEA}', '\u{FEEB}', '\u{FEEC}']),
    ('\u{0648}', ['\u{FEED}', '\u{FEEE}', '\0', '\0']),
    ('\u{0649}', ['\u{FEEF}', '\u{FEF0}', '\u{FBE8}', '\u{FBE9}']),
    ('\u{064A}', ['\u{FEF1}', '\u{FEF2}', '\u{FEF3}', '\u{FEF4}']),
    ('\u{0671}', ['\u{FB50}', '\u{FB51}', '\0', '\0']),
    ('\u{0677}', ['\u{FBDD}', '\0', '\0', '\0']),
    ('\u{0679}', ['\u{FB66}', '\u{FB67}', '\u{FB68}', '\u{FB69}']),
    ('\u{067A}', ['\u{FB5E}', '\u{FB5F}', '\u{FB60}', '\u{FB61}']),
    ('\u{067B}', ['\u{FB52}', '\u{FB53}', '\u{FB54}', '\u{FB55}']),
    ('\u{067E}', ['\u{FB56}', '\u{FB57}', '\u{FB58}', '\u{FB59}']),
    ('\u{067F}', ['\u{FB62}', '\u{FB63}', '\u{FB64}', '\u{FB65}']),
    ('\u{0680}', ['\u{FB5A}', '\u{FB5B}', '\u{FB5C}', '\u{FB5D}']),
    ('\u{0683}', ['\u{FB76}', '\u{FB77}', '\u{FB78}', '\u{FB79}']),
    ('\u{0684}', ['\u{FB72}', '\u{FB73}', '\u{FB74}', '\u{FB75}']),
    ('\u{0686}', ['\u{FB7A}', '\u{FB7B}', '\u{FB7C}', '\u{FB7D}']),
    ('\u{0687}', ['\u{FB7E}', '\u{FB7F}', '\u{FB80}', '\u{FB81}']),
    ('\u{0688}', ['\u{FB88}', '\u{FB89}', '\0', '\0']),
    ('\u{068C}', ['\u{FB84}', '\u{FB85}', '\0', '\0']),
    ('\u{068D}', ['\u{FB82}', '\u{FB83}', '\0', '\0']),
    ('\u{068E}', ['\u{FB86}', '\u{FB87}', '\0', '\0']),
    ('\u{0691}', ['\u{FB8C}', '\u{FB8D}', '\0', '\0']),
    ('\u{0698}', ['\u{FB8A}', '\u{FB8B}', '\0', '\0']),
    ('\u{06A4}', ['\u{FB6A}', '\u{FB6B}', '\u{FB6C}', '\u{FB6D}']),
    ('\u{06A6}', ['\u{FB6E}', '\u{FB6F}', '\u{FB70}', '\u{FB71}']),
    ('\u{06A9}', ['\u{FB8E}', '\u{FB8F}', '\u{FB90}', '\u{FB91}']),
    ('\u{06AD}', ['\u{FBD3}', '\u{FBD4}', '\u{FBD5}', '\u{FBD6}']),
    ('\u{06AF}', ['\u{FB92}', '\u{FB93}', '\u{FB94}', '\u{FB95}']),
    ('\u{06B1}', ['\u{FB9A}', '\u{FB9B}', '\u{FB9C}', '\u{FB9D}']),
    ('\u{06B3}', ['\u{FB96}', '\u{FB97}', '\u{FB98}', '\u{FB99}']),
    ('\u{06BA}', ['\u{FB9E}', '\u{FB9F}', '\0', '\0']),
    ('\u{06BB}', ['\u{FBA0}', '\u{FBA1}', '\u{FBA2}', '\u{FBA3}']),
    ('\u{06BE}', ['\u{FBAA}', '\u{FBAB}', '\u{FBAC}', '\u{FBAD}']),
    ('\u{06C0}', ['\u{FBA4}', '\u{FBA5}', '\0', '\0']),
    ('\u{06C1}', ['\u{FBA6}', '\u{FBA7}', '\u{FBA8}', '\u{FBA9}']),
    ('\u{06C5}', ['\u{FBE0}', '\u{FBE1}', '\0', '\0']),
    ('\u{06C6}', ['\u{FBD9}', '\u{FBDA}', '\0', '\0']),
    ('\u{06C7}', ['\u{FBD7}', '\u{FBD8}', '\0', '\0']),
    ('\u{06C8}', ['\u{FBDB}', '\u{FBDC}', '\0', '\0']),
    ('\u{06C9}', ['\u{FBE2}', '\u{FBE3}', '\0', '\0']),
    ('\u{06CB}', ['\u{FBDE}', '\u{FBDF}', '\0', '\0']),
    ('\u{06CC}', ['\u{FBFC}', '\u{FBFD}', '\u{FBFE}', '\u{FBFF}']),
    ('\u{06D0}', ['\u{FBE4}', '\u{FBE5}', '\u{FBE6}', '\u{FBE7}']),
    ('\u{06D2}', ['\u{FBAE}', '\u{FBAF}', '\0', '\0']),
    ('\u{06D3}', ['\u{FBB0}', '\u{FBB1}', '\0', '\0']),
];

/// (alef, lam-alef isolated, lam-alef final): lam followed by this alef is one ligature.
const LAM_ALEF: &[(char, char, char)] = &[
    ('\u{0622}', '\u{FEF5}', '\u{FEF6}'),
    ('\u{0623}', '\u{FEF7}', '\u{FEF8}'),
    ('\u{0625}', '\u{FEF9}', '\u{FEFA}'),
    ('\u{0627}', '\u{FEFB}', '\u{FEFC}'),
];

const ISOLATED: usize = 0;
const FINAL: usize = 1;
const INITIAL: usize = 2;
const MEDIAL: usize = 3;

const TATWEEL: char = '\u{0640}';
const LAM: char = '\u{0644}';

fn forms_of(c: char) -> Option<&'static [char; 4]> {
    FORMS.iter().find(|(b, _)| *b == c).map(|(_, f)| f)
}

/// Whether `c` is an Arabic letter this module shapes or a mark that joins through.
pub fn is_arabic(c: char) -> bool {
    matches!(c as u32, 0x0600..=0x06FF | 0x0750..=0x077F | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF)
}

/// Combining marks (tashkeel, Quranic marks): drawn on the letter before them, never joined.
fn is_mark(c: char) -> bool {
    matches!(c as u32, 0x064B..=0x065F | 0x0670 | 0x06D6..=0x06DC | 0x06DF..=0x06E4 | 0x06E7 | 0x06E8 | 0x06EA..=0x06ED)
}

/// Whether the letter joins to the letter after it (it has an initial form).
fn joins_next(c: char) -> bool {
    c == TATWEEL || forms_of(c).is_some_and(|f| f[INITIAL] != '\0')
}

/// Whether the letter joins to the letter before it (it has a final form).
fn joins_prev(c: char) -> bool {
    c == TATWEEL || forms_of(c).is_some_and(|f| f[FINAL] != '\0')
}

/// `line` with its Arabic letters in their joined forms. `has` says whether the font has a
/// glyph for a character; a presentation form it lacks is not used (the base letter stays).
pub fn shape(line: &str, has: impl Fn(char) -> bool) -> String {
    let chars: Vec<char> = line.chars().collect();
    let pick = |form: char, base: char| {
        if form != '\0' && has(form) {
            form
        } else {
            base
        }
    };
    let mut out = String::with_capacity(line.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if is_mark(c) || forms_of(c).is_none() {
            out.push(c);
            i += 1;
            continue;
        }
        // The nearest letters either side, looking through marks; anything else breaks the join.
        let prev = chars[..i].iter().rev().find(|c| !is_mark(**c)).copied();
        let next_at = (i + 1..chars.len()).find(|&j| !is_mark(chars[j]));
        let next = next_at.map(|j| chars[j]);
        let connect_prev = prev.is_some_and(joins_next) && joins_prev(c);
        if c == LAM
            && let (Some(j), Some(n)) = (next_at, next)
            && let Some((_, iso, fin)) = LAM_ALEF.iter().find(|(a, _, _)| *a == n)
        {
            let lig = if connect_prev { *fin } else { *iso };
            if has(lig) {
                out.push(lig);
                // Marks between the lam and the alef follow the ligature.
                out.extend(&chars[i + 1..j]);
                i = j + 1;
                continue;
            }
        }
        let connect_next = joins_next(c) && next.is_some_and(joins_prev);
        let f = forms_of(c).expect("checked above");
        let index = match (connect_prev, connect_next) {
            (true, true) => MEDIAL,
            (true, false) => FINAL,
            (false, true) => INITIAL,
            (false, false) => ISOLATED,
        };
        out.push(pick(f[index], c));
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(_: char) -> bool {
        true
    }

    #[test]
    fn a_dual_joining_word_takes_initial_medial_and_final_forms() {
        // beh, beh, beh: initial, medial, final.
        assert_eq!(
            shape("\u{0628}\u{0628}\u{0628}", all),
            "\u{FE91}\u{FE92}\u{FE90}"
        );
        // A single letter is isolated.
        assert_eq!(shape("\u{0628}", all), "\u{FE8F}");
    }

    #[test]
    fn a_right_joining_letter_does_not_join_the_next_one() {
        // alef then beh: alef isolated, beh isolated.
        assert_eq!(shape("\u{0627}\u{0628}", all), "\u{FE8D}\u{FE8F}");
        // beh then alef: initial beh, final alef.
        assert_eq!(shape("\u{0628}\u{0627}", all), "\u{FE91}\u{FE8E}");
    }

    #[test]
    fn lam_alef_is_one_ligature_and_joins_to_the_letter_before() {
        assert_eq!(shape("\u{0644}\u{0627}", all), "\u{FEFB}");
        assert_eq!(shape("\u{0628}\u{0644}\u{0627}", all), "\u{FE91}\u{FEFC}");
    }

    #[test]
    fn marks_do_not_break_a_join() {
        // beh + fatha + beh: the first beh is initial, the second final, the fatha stays.
        assert_eq!(
            shape("\u{0628}\u{064E}\u{0628}", all),
            "\u{FE91}\u{064E}\u{FE90}"
        );
    }

    #[test]
    fn a_form_the_font_lacks_leaves_the_base_letter() {
        assert_eq!(
            shape("\u{0628}\u{0628}", |c| c == '\u{FE91}'),
            "\u{FE91}\u{0628}"
        );
    }

    #[test]
    fn text_without_arabic_is_unchanged() {
        assert_eq!(shape("Motor 123 אבג", all), "Motor 123 אבג");
    }
}
