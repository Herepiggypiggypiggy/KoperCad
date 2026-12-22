//! Interruption point pairing by full name in page order.

/// One interruption point: full name (function + location + name) and page number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Point {
    pub name: String,
    pub page: u32,
}

/// Pairs points of one name in page order (first with second, third with fourth). Returns the
/// pairs as indices into `points` and the indices left over. A pair on one page is returned too:
/// the caller reports it (it connects nothing).
pub fn pair(points: &[Point]) -> (Vec<[usize; 2]>, Vec<usize>) {
    let mut by_name: std::collections::BTreeMap<&str, Vec<usize>> = Default::default();
    for (i, p) in points.iter().enumerate() {
        by_name.entry(p.name.as_str()).or_default().push(i);
    }
    let (mut pairs, mut left) = (Vec::new(), Vec::new());
    for mut v in by_name.into_values() {
        v.sort_by_key(|&i| (points[i].page, i));
        for ch in v.chunks(2) {
            match ch {
                [a, b] => pairs.push([*a, *b]),
                [a] => left.push(*a),
                _ => {}
            }
        }
    }
    pairs.sort();
    left.sort();
    (pairs, left)
}

/// Like [`pair`], but a crane's points pair with each other first (`crane_of[i]` is the crane of
/// point `i`). Only the points a crane cannot pair itself, such as those a tandem pair of cranes
/// shares, pair across cranes by name. Without this, the first points of two cranes met each other
/// and the second points of both did too, and the pairs ran between the cranes.
pub fn pair_scoped(points: &[Point], crane_of: &[u32]) -> (Vec<[usize; 2]>, Vec<usize>) {
    let mut by_key: std::collections::BTreeMap<(u32, &str), Vec<usize>> = Default::default();
    for (i, p) in points.iter().enumerate() {
        by_key
            .entry((crane_of[i], p.name.as_str()))
            .or_default()
            .push(i);
    }
    let mut pairs = Vec::new();
    let mut rest: std::collections::BTreeMap<&str, Vec<usize>> = Default::default();
    for ((_, name), mut v) in by_key {
        v.sort_by_key(|&i| (points[i].page, i));
        for ch in v.chunks(2) {
            match ch {
                [a, b] => pairs.push([*a, *b]),
                [a] => rest.entry(name).or_default().push(*a),
                _ => {}
            }
        }
    }
    let mut left = Vec::new();
    for mut v in rest.into_values() {
        v.sort_by_key(|&i| (points[i].page, i));
        for ch in v.chunks(2) {
            match ch {
                [a, b] => pairs.push([*a, *b]),
                [a] => left.push(*a),
                _ => {}
            }
        }
    }
    pairs.sort();
    left.sort();
    (pairs, left)
}

/// Pairs whose two points sit on one page.
pub fn same_page(points: &[Point], pairs: &[[usize; 2]]) -> Vec<[usize; 2]> {
    pairs
        .iter()
        .copied()
        .filter(|[a, b]| points[*a].page == points[*b].page)
        .collect()
}
