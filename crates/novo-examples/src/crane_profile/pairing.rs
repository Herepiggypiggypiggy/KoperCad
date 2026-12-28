//! Interruption point pairing by full name in page order.

/// Interruption points with this prefix are a collecting line: any number of points of one crane
/// share the name and form one net, which no potential feeds.
pub const BUS_PREFIX: &str = "BUS_";
/// The `partner` a module set writes on such a point.
pub const BUS: &str = "bus";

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

/// Like [`pair`], but points pair with their nearest neighbours first. `scope_of[i]` is the
/// (crane, hoist unit) of point `i`. Points of one unit of one crane pair with each other first, then
/// what is left pairs within its crane. Across cranes only the status signals of the tandem link
/// (`TDM_`) pair: two cranes are two installations, and any other point left over is an end of its
/// own crane (pairing those would wire one crane's commands into the other's). Without this the first points of two
/// cranes, or of two hoist units of one crane, met each other and the second points did too, and
/// the pairs ran between the cranes and the units.
pub fn pair_scoped(points: &[Point], scope_of: &[(u32, u32)]) -> (Vec<[usize; 2]>, Vec<usize>) {
    let mut pairs = Vec::new();
    let mut rest: Vec<usize> = (0..points.len()).collect();
    // Each level groups what is left by its key and name and pairs the points of a group in page order.
    let levels: [&dyn Fn(usize) -> (u32, u32); 3] =
        [&|i| scope_of[i], &|i| (scope_of[i].0, 0), &|_| (0, 0)];
    for key in levels {
        let mut groups: std::collections::BTreeMap<((u32, u32), &str), Vec<usize>> =
            Default::default();
        for &i in &rest {
            groups
                .entry((key(i), points[i].name.as_str()))
                .or_default()
                .push(i);
        }
        rest = Vec::new();
        for ((scope, name), mut v) in groups {
            if scope == (0, 0) && !name.starts_with("TDM_") {
                rest.extend(v);
                continue;
            }
            v.sort_by_key(|&i| (points[i].page, i));
            for ch in v.chunks(2) {
                match ch {
                    [a, b] => pairs.push([*a, *b]),
                    [a] => rest.push(*a),
                    _ => {}
                }
            }
        }
    }
    pairs.sort();
    rest.sort();
    (pairs, rest)
}

/// Pairs whose two points sit on one page.
pub fn same_page(points: &[Point], pairs: &[[usize; 2]]) -> Vec<[usize; 2]> {
    pairs
        .iter()
        .copied()
        .filter(|[a, b]| points[*a].page == points[*b].page)
        .collect()
}
