//! QR codes for a page: an address or a few words that a phone reads from
//! the drawing on the door of the cabinet. Bytes only, versions 1 to 10, error correction M, which
//! still reads with about a seventh of it dirty.

/// The most bytes that fit.
pub const MOST_BYTES: usize = 213;
/// The white edge a reader needs, in modules.
pub const QUIET: usize = 4;

/// Per version: error correction bytes of a block, blocks, data bytes of a block, and how many of
/// the blocks at the end have one byte more.
const BLOCKS: [(usize, usize, usize, usize); 10] = [
    (10, 1, 16, 0),
    (16, 1, 28, 0),
    (26, 1, 44, 0),
    (18, 2, 32, 0),
    (24, 2, 43, 0),
    (16, 4, 27, 0),
    (18, 4, 31, 0),
    (22, 4, 38, 2),
    (22, 5, 36, 2),
    (26, 5, 43, 1),
];

/// The middles of the alignment marks beside the one at 6.
const ALIGN: [&[usize]; 10] = [
    &[],
    &[18],
    &[22],
    &[26],
    &[30],
    &[34],
    &[22, 38],
    &[24, 42],
    &[26, 46],
    &[28, 50],
];

/// A code: square, `dark` row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Qr {
    pub size: usize,
    dark: Vec<bool>,
    /// The modules that carry no data.
    fixed: Vec<bool>,
}

impl Qr {
    /// The code of `text`; `None` when it is empty or longer than [`MOST_BYTES`].
    pub fn new(text: &str) -> Option<Self> {
        (0..8)
            .filter_map(|mask| Self::with_mask(text, mask))
            .min_by_key(Self::penalty)
    }

    pub fn dark(&self, row: usize, column: usize) -> bool {
        self.dark[row * self.size + column]
    }

    /// The dark stretches: row, first column and length.
    pub fn runs(&self) -> Vec<(usize, usize, usize)> {
        let mut out: Vec<(usize, usize, usize)> = Vec::new();
        for row in 0..self.size {
            for column in 0..self.size {
                if !self.dark(row, column) {
                    continue;
                }
                match out.last_mut() {
                    Some((r, c, n)) if *r == row && *c + *n == column => *n += 1,
                    _ => out.push((row, column, 1)),
                }
            }
        }
        out
    }

    fn with_mask(text: &str, mask: usize) -> Option<Self> {
        let bytes = text.as_bytes();
        if bytes.is_empty() {
            return None;
        }
        let version = (0..BLOCKS.len()).find(|&v| bytes.len() <= room(v))? + 1;
        let size = 17 + 4 * version;
        let mut code = Qr {
            size,
            dark: vec![false; size * size],
            fixed: vec![false; size * size],
        };
        code.marks(version);
        code.write(&codewords(version, bytes), mask);
        code.format(mask);
        Some(code)
    }

    fn set(&mut self, row: usize, column: usize, dark: bool) {
        self.dark[row * self.size + column] = dark;
        self.fixed[row * self.size + column] = true;
    }

    /// Everything that says how to read the code.
    fn marks(&mut self, version: usize) {
        let n = self.size;
        for i in 0..n {
            self.set(6, i, i.is_multiple_of(2));
            self.set(i, 6, i.is_multiple_of(2));
        }
        for (top, left) in [(0, 0), (0, n - 7), (n - 7, 0)] {
            // With the light line round the mark, as far as it is inside.
            for row in top.saturating_sub(1)..(top + 8).min(n) {
                for column in left.saturating_sub(1)..(left + 8).min(n) {
                    let far = |at: usize, from: usize| at.abs_diff(from + 3);
                    let ring = far(row, top).max(far(column, left));
                    self.set(row, column, ring != 2 && ring != 4);
                }
            }
        }
        let places: Vec<usize> = std::iter::once(6)
            .chain(ALIGN[version - 1].iter().copied())
            .collect();
        let last = *places.last().unwrap_or(&6);
        for &y in &places {
            for &x in &places {
                // Not where the three large marks are.
                if version == 1 || [(6, 6), (6, last), (last, 6)].contains(&(y, x)) {
                    continue;
                }
                for row in y - 2..=y + 2 {
                    for column in x - 2..=x + 2 {
                        let ring = row.abs_diff(y).max(column.abs_diff(x));
                        self.set(row, column, ring != 1);
                    }
                }
            }
        }
        // Room for the format; written last.
        self.format(0);
        if version >= 7 {
            let bits = (version << 12) | remainder(version << 12, 0x1f25, 12);
            for i in 0..18 {
                let on = bits >> i & 1 == 1;
                let (a, b) = (i / 3, n - 11 + i % 3);
                self.set(a, b, on);
                self.set(b, a, on);
            }
        }
    }

    /// Error correction M and the mask, twice.
    fn format(&mut self, mask: usize) {
        let n = self.size;
        let bits = ((mask << 10) | remainder(mask << 10, 0x537, 10)) ^ 0x5412;
        for i in 0..15 {
            let on = bits >> i & 1 == 1;
            let (row, column) = match i {
                0..=5 => (i, 8),
                6 | 7 => (i + 1, 8),
                8 => (8, 7),
                _ => (8, 14 - i),
            };
            self.set(row, column, on);
            if i < 8 {
                self.set(8, n - 1 - i, on);
            } else {
                self.set(n - 15 + i, 8, on);
            }
        }
        self.set(n - 8, 8, true);
    }

    /// The data, up and down in pairs of columns from the right.
    fn write(&mut self, data: &[u8], mask: usize) {
        let n = self.size;
        let mut bits = data
            .iter()
            .flat_map(|byte| (0..8).rev().map(move |i| byte >> i & 1 == 1));
        let mut up = true;
        let columns = (0..n).rev().filter(|c| *c != 6).collect::<Vec<_>>();
        for pair in columns.chunks(2) {
            for step in 0..n {
                let row = if up { n - 1 - step } else { step };
                for &column in pair {
                    let at = row * n + column;
                    if !self.fixed[at] {
                        let bit = bits.next().unwrap_or(false);
                        self.dark[at] = bit ^ masked(mask, row, column);
                    }
                }
            }
            up = !up;
        }
    }

    /// How hard the code is to read, by the usual four rules.
    fn penalty(&self) -> usize {
        let n = self.size;
        let mut out = 0;
        for turned in [false, true] {
            let at = |line: usize, i: usize| {
                if turned {
                    self.dark(i, line)
                } else {
                    self.dark(line, i)
                }
            };
            for line in 0..n {
                let mut run = 1;
                for i in 1..=n {
                    if i < n && at(line, i) == at(line, i - 1) {
                        run += 1;
                    } else {
                        out += if run >= 5 { run - 2 } else { 0 };
                        run = 1;
                    }
                }
                // What looks like one of the large marks.
                for i in 0..=n - 11 {
                    let seen = (0..11).fold(0, |v, k| v << 1 | usize::from(at(line, i + k)));
                    out += if [0b101_1101_0000, 0b000_0101_1101].contains(&seen) {
                        40
                    } else {
                        0
                    };
                }
            }
        }
        for row in 1..n {
            for column in 1..n {
                let one = self.dark(row, column);
                let same = [(1, 0), (0, 1), (1, 1)]
                    .iter()
                    .all(|(a, b)| self.dark(row - a, column - b) == one);
                out += if same { 3 } else { 0 };
            }
        }
        let dark = self.dark.iter().filter(|d| **d).count();
        out + (dark * 20).abs_diff(n * n * 10) / (n * n) * 10
    }
}

/// How many bytes of text version `v + 1` takes: the kind of data and the length come first.
fn room(v: usize) -> usize {
    let (_, blocks, data, longer) = BLOCKS[v];
    let header = if v + 1 < 10 { 12 } else { 20 };
    ((blocks * data + longer) * 8 - header) / 8
}

/// What is left of `value` after division by a polynomial of `degree` over two elements.
fn remainder(value: usize, by: usize, degree: u32) -> usize {
    let mut left = value;
    while left >= 1 << degree {
        left ^= by << (left.ilog2() - degree);
    }
    left
}

fn masked(mask: usize, row: usize, column: usize) -> bool {
    let (r, c) = (row, column);
    match mask {
        0 => (r + c).is_multiple_of(2),
        1 => r.is_multiple_of(2),
        2 => c.is_multiple_of(3),
        3 => (r + c).is_multiple_of(3),
        4 => (r / 2 + c / 3).is_multiple_of(2),
        5 => r * c % 2 + r * c % 3 == 0,
        6 => (r * c % 2 + r * c % 3).is_multiple_of(2),
        _ => ((r + c) % 2 + r * c % 3).is_multiple_of(2),
    }
}

/// The product of two elements of the field of 256.
fn times(a: u8, b: u8) -> u8 {
    let (mut a, mut b, mut out) = (u16::from(a), b, 0u16);
    while b > 0 {
        if b & 1 == 1 {
            out ^= a;
        }
        a <<= 1;
        if a & 0x100 != 0 {
            a ^= 0x11d;
        }
        b >>= 1;
    }
    out.to_le_bytes()[0]
}

/// The `count` Reed-Solomon bytes that go with `data`.
fn correction(data: &[u8], count: usize) -> Vec<u8> {
    let mut by = vec![1u8];
    let mut root = 1u8;
    for _ in 0..count {
        let mut next = by.clone();
        next.push(0);
        for (i, b) in by.iter().enumerate() {
            next[i + 1] ^= times(*b, root);
        }
        by = next;
        root = times(root, 2);
    }
    let mut left = vec![0u8; count];
    for byte in data {
        let factor = byte ^ left[0];
        left.rotate_left(1);
        left[count - 1] = 0;
        for (l, b) in left.iter_mut().zip(&by[1..]) {
            *l ^= times(*b, factor);
        }
    }
    left
}

/// The bytes of the code in the order they are written.
fn codewords(version: usize, text: &[u8]) -> Vec<u8> {
    let (extra, blocks, data, longer) = BLOCKS[version - 1];
    let total = blocks * data + longer;
    let mut bits: Vec<bool> = Vec::with_capacity(total * 8);
    let mut push = |value: usize, count: usize| {
        bits.extend((0..count).rev().map(|i| value >> i & 1 == 1));
    };
    push(0b0100, 4);
    push(text.len(), if version < 10 { 8 } else { 16 });
    for byte in text {
        push(usize::from(*byte), 8);
    }
    let end = (bits.len() + 4).min(total * 8).next_multiple_of(8);
    bits.resize(end, false);
    let mut bytes: Vec<u8> = bits
        .chunks(8)
        .map(|b| b.iter().fold(0, |v, bit| v << 1 | u8::from(*bit)))
        .collect();
    let fill = [0xec, 0x11].into_iter().cycle();
    bytes.extend(fill.take(total - bytes.len()));

    let mut parts: Vec<&[u8]> = Vec::new();
    let mut rest = bytes.as_slice();
    for i in 0..blocks {
        let (one, after) = rest.split_at(data + usize::from(i >= blocks - longer));
        parts.push(one);
        rest = after;
    }
    let checks: Vec<Vec<u8>> = parts.iter().map(|p| correction(p, extra)).collect();
    // One byte of each block in turn, so a stain hits all of them a little.
    let mut out: Vec<u8> = Vec::new();
    for i in 0..=data {
        out.extend(parts.iter().filter_map(|p| p.get(i)));
    }
    for i in 0..extra {
        out.extend(checks.iter().map(|c| c[i]));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// FNV-1a over the modules, row by row.
    fn print_of(code: &Qr) -> u64 {
        code.dark.iter().fold(0xcbf2_9ce4_8422_2325, |h, d| {
            (h ^ u64::from(*d)).wrapping_mul(0x0100_0000_01b3)
        })
    }

    #[test]
    fn every_version_is_what_another_encoder_makes() {
        // From the Python package `qrcode` 8, byte mode, correction M: length of the text (the
        // alphabet over and over), mask, side and print.
        const KNOWN: &[(usize, usize, usize, u64)] = &[
            (14, 3, 21, 0xfc9dabdde97b3169),
            (26, 6, 25, 0x974868f505f0779f),
            (42, 1, 29, 0x3fdc13b0cdf17893),
            (62, 4, 33, 0x24babe83a0dbcead),
            (84, 7, 37, 0xf122d62eea492ce7),
            (106, 2, 41, 0x6034ad38c41b13d6),
            (122, 5, 45, 0x3a0f0af78e11d3ef),
            (152, 0, 49, 0x9e062a20cc827a43),
            (180, 3, 53, 0x563e7b24e2160530),
            (213, 6, 57, 0x39e033b480f32669),
        ];
        assert_eq!(KNOWN.len(), 10);
        for &(length, mask, size, print) in KNOWN {
            let text: String = ('a'..='z').cycle().take(length).collect();
            let code = Qr::with_mask(&text, mask).unwrap();
            assert_eq!(
                (code.size, print_of(&code)),
                (size, print),
                "{length} bytes"
            );
        }
    }

    #[test]
    fn what_is_too_long_or_empty_has_no_code() {
        assert!(Qr::new("").is_none());
        assert!(Qr::new(&"x".repeat(MOST_BYTES + 1)).is_none());
        let code = Qr::new(&"x".repeat(MOST_BYTES)).unwrap();
        assert_eq!(code.size, 57);
        let dark: usize = code.runs().iter().map(|r| r.2).sum();
        assert_eq!(dark, code.dark.iter().filter(|d| **d).count());
    }
}
