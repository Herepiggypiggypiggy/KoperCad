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

/// Pairs whose two points sit on one page.
pub fn same_page(points: &[Point], pairs: &[[usize; 2]]) -> Vec<[usize; 2]> {
    pairs
        .iter()
        .copied()
        .filter(|[a, b]| points[*a].page == points[*b].page)
        .collect()
}
