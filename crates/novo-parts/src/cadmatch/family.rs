//! Part of the former single-file `cadmatch.rs`; no behaviour change.

use super::*;

/// `LC1D09-18-DC`: a model for the articles `LC1D09` to `LC1D18` with the
/// letters after them to be chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Family {
    pub(super) stem: String,
    pub(super) lo: u64,
    pub(super) hi: u64,
    pub(super) width: usize,
    /// What follows the range (`DC`, `3D_ASM`).
    pub(super) rest: Vec<String>,
}

pub(super) fn family_of(token: &str) -> Option<Family> {
    let segs: Vec<&str> = token.split('-').collect();
    if segs.len() < 2 {
        return None;
    }
    let first = segs[0];
    let digits_from = first
        .char_indices()
        .rev()
        .take_while(|(_, c)| c.is_ascii_digit())
        .last()?
        .0;
    let (stem, lo_s) = first.split_at(digits_from);
    let stem = normalize_code(stem);
    if stem.len() < 3 {
        return None;
    }
    let second = segs[1];
    let d_end = second
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(second.len());
    let (hi_s, tail) = second.split_at(d_end);
    if hi_s.len() != lo_s.len() || tail.len() > 2 || !tail.chars().all(char::is_alphabetic) {
        return None;
    }
    let (lo, hi): (u64, u64) = (lo_s.parse().ok()?, hi_s.parse().ok()?);
    if hi <= lo || hi - lo > 200 {
        return None;
    }
    let mut rest: Vec<String> = Vec::new();
    if !tail.is_empty() {
        rest.push(tail.to_owned());
    }
    rest.extend(segs[2..].iter().map(|s| (*s).to_owned()));
    Some(Family {
        stem,
        lo,
        hi,
        width: lo_s.len(),
        rest,
    })
}

impl Family {
    pub(super) fn covers(&self, code: &str) -> bool {
        let Some(after) = code.strip_prefix(&self.stem) else {
            return false;
        };
        let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
        digits.len() == self.width
            && digits
                .parse::<u64>()
                .is_ok_and(|n| (self.lo..=self.hi).contains(&n))
    }
}

/// Whether `hay` (normalized) holds `code` as a whole code, not inside a
/// longer run of the same kind (`120021201` does not hold `20021201`).
pub(super) fn holds_code(hay: &str, code: &str) -> bool {
    if code.is_empty() {
        return false;
    }
    let first_digit = code.as_bytes()[0].is_ascii_digit();
    let last_digit = code.as_bytes()[code.len() - 1].is_ascii_digit();
    hay.match_indices(code).any(|(at, _)| {
        let before = hay[..at].chars().next_back();
        let after = hay[at + code.len()..].chars().next();
        before.is_none_or(|c| c.is_ascii_digit() != first_digit || !c.is_alphanumeric())
            && after.is_none_or(|c| c.is_ascii_digit() != last_digit || !c.is_alphanumeric())
    })
}
