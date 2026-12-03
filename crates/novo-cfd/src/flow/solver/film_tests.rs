use super::film_conductance;

#[test]
fn the_film_runs_from_the_correlation_to_plain_conduction() {
    let (h, k) = (6.0, 0.026);
    let delta = 2.0 * k / h;
    // outside the layer: the film as given, radiation included
    assert_eq!(film_conductance(h + 3.0, 3.0, 2.0 * delta, k), h + 3.0);
    // at the edge of the layer the two branches meet
    let edge = film_conductance(h, 0.0, delta, k);
    let inside = film_conductance(h, 0.0, delta * 0.999, k);
    assert!((edge - inside).abs() < 0.01 * h, "{edge} {inside}");
    // far inside: conduction to the cell centre, k / y
    let y = delta * 1e-3;
    let g = film_conductance(h, 0.0, y, k);
    assert!((g * y / k - 1.0).abs() < 0.01, "{g}");
    // never below the film
    for i in 1..100 {
        assert!(film_conductance(h, 0.0, delta * i as f64 / 50.0, k) >= h - 1e-12);
    }
}
