//! `Csr::mul` against a plain product, bit for bit on the same machine (the sweep's numbers
//! must not move when the product is made faster).

use crate::linalg::Builder;

/// A small deterministic generator (no dependencies in this crate).
fn next(state: &mut u64) -> u64 {
    *state = state
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    *state >> 33
}

/// `A x` the plain way: per row, the entries as they were added, merged by column in column
/// order (duplicates summed in the order added), then summed left to right.
fn reference(rows: &[Vec<(usize, f64)>], x: &[f64]) -> Vec<f64> {
    rows.iter()
        .map(|row| {
            let mut merged: Vec<(usize, f64)> = Vec::new();
            let mut sorted = row.clone();
            sorted.sort_by_key(|e| e.0);
            for (c, v) in sorted {
                match merged.last_mut() {
                    Some(last) if last.0 == c => last.1 += v,
                    _ => merged.push((c, v)),
                }
            }
            let mut s = 0.0;
            for (c, v) in merged {
                s += v * x[c];
            }
            s
        })
        .collect()
}

#[test]
fn the_matrix_product_equals_the_plain_product_bit_for_bit() {
    let (n, mut state) = (300, 12345_u64);
    let mut rows: Vec<Vec<(usize, f64)>> = vec![Vec::new(); n];
    let mut builder = Builder::new(n);
    for (r, row) in rows.iter_mut().enumerate() {
        // A diagonal, some neighbours and a few repeated and far entries, out of order.
        for _ in 0..(4 + next(&mut state) % 6) {
            let c = match next(&mut state) % 3 {
                0 => r,
                1 => (r + 1 + (next(&mut state) as usize % 3)) % n,
                _ => next(&mut state) as usize % n,
            };
            let v = (next(&mut state) % 20_001) as f64 / 1000.0 - 10.0;
            row.push((c, v));
            builder.add(r, c, v);
        }
    }
    let x: Vec<f64> = (0..n)
        .map(|_| (next(&mut state) % 100_001) as f64 / 777.0 - 60.0)
        .collect();
    let a = builder.finish();
    let mut out = vec![0.0; n];
    a.mul(&x, &mut out);
    let plain = reference(&rows, &x);
    for (i, (got, want)) in out.iter().zip(&plain).enumerate() {
        assert_eq!(
            got.to_bits(),
            want.to_bits(),
            "row {i}: {got:?} against {want:?}"
        );
    }
}
