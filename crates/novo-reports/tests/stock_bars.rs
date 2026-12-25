//! The saw plan for rails and ducts.

use novo_reports::cut_plan;

#[test]
fn pieces_share_bars_and_the_saw_takes_its_cut() {
    let (bars, long) = cut_plan(&[900.0, 1200.0, 750.0, 500.0], 2000.0, 3.0);
    assert!(long.is_empty());
    // 1200 + 750, then 900 + 500.
    assert_eq!(bars, vec![vec![1, 2], vec![0, 3]]);
}

#[test]
fn two_halves_do_not_fit_one_bar_because_of_the_cut() {
    assert_eq!(cut_plan(&[1000.0, 1000.0], 2000.0, 3.0).0.len(), 2);
    assert_eq!(cut_plan(&[2000.0], 2000.0, 3.0).0.len(), 1);
    assert_eq!(cut_plan(&[997.0, 1000.0], 2000.0, 3.0).0.len(), 1);
}

#[test]
fn a_piece_longer_than_a_bar_is_said() {
    let (bars, long) = cut_plan(&[2400.0, 300.0], 2000.0, 3.0);
    assert_eq!((bars, long), (vec![vec![1]], vec![0]));
}
