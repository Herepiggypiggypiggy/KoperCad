//! Three-vectors as `[f64; 3]`: the one home of the small vector math that
//! `novo-layout`, `novo-thermal`, `novo-emc` and `novo-interop` each wrote
//! out by hand. Every function is the same expression the copies used, so
//! results are bit-identical.

pub type V3 = [f64; 3];

pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn scale(a: V3, k: f64) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
pub fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
pub fn len(a: V3) -> f64 {
    dot(a, a).sqrt()
}
pub fn dist(a: V3, b: V3) -> f64 {
    len(sub(a, b))
}
/// Unit vector, or `fallback` for a zero vector.
pub fn unit_or(a: V3, fallback: V3) -> V3 {
    let l = len(a);
    if l < 1e-12 {
        fallback
    } else {
        scale(a, 1.0 / l)
    }
}
pub fn unit(a: V3) -> V3 {
    unit_or(a, [0.0, 0.0, 1.0])
}
pub fn lerp(a: V3, b: V3, t: f64) -> V3 {
    add(scale(a, 1.0 - t), scale(b, t))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_operators() {
        assert_eq!(add([1.0, 2.0, 3.0], [4.0, 5.0, 6.0]), [5.0, 7.0, 9.0]);
        assert_eq!(sub([4.0, 5.0, 6.0], [1.0, 2.0, 3.0]), [3.0, 3.0, 3.0]);
        assert_eq!(scale([1.0, -2.0, 3.0], 2.0), [2.0, -4.0, 6.0]);
        assert_eq!(dot([1.0, 2.0, 3.0], [4.0, -5.0, 6.0]), 12.0);
        assert_eq!(cross([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]), [0.0, 0.0, 1.0]);
        assert_eq!(cross([0.0, 1.0, 0.0], [1.0, 0.0, 0.0]), [0.0, 0.0, -1.0]);
        assert_eq!(len([3.0, 4.0, 0.0]), 5.0);
        assert_eq!(dist([1.0, 1.0, 1.0], [4.0, 5.0, 1.0]), 5.0);
    }

    #[test]
    fn unit_vectors_and_zero_fallback() {
        assert_eq!(unit_or([0.0, 0.0, 2.0], [1.0, 0.0, 0.0]), [0.0, 0.0, 1.0]);
        assert_eq!(unit_or([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]), [1.0, 0.0, 0.0]);
        // Below the 1e-12 cut-off counts as zero.
        assert_eq!(unit_or([1e-13, 0.0, 0.0], [0.0, 1.0, 0.0]), [0.0, 1.0, 0.0]);
        assert_eq!(unit([0.0, 0.0, 0.0]), [0.0, 0.0, 1.0]);
    }

    #[test]
    fn lerp_runs_from_a_to_b() {
        let (a, b) = ([0.0, 10.0, -4.0], [10.0, 20.0, 4.0]);
        assert_eq!(lerp(a, b, 0.0), a);
        assert_eq!(lerp(a, b, 1.0), b);
        assert_eq!(lerp(a, b, 0.5), [5.0, 15.0, 0.0]);
    }
}
