//! Screws for rails and ducts.

use novo_reports::fixing_screws;

#[test]
fn a_screw_at_each_end_and_none_further_apart_than_the_spacing() {
    assert_eq!(fixing_screws(65.0, 200.0), 2);
    assert_eq!(fixing_screws(200.0, 200.0), 2);
    assert_eq!(fixing_screws(201.0, 200.0), 3);
    assert_eq!(fixing_screws(600.0, 200.0), 4);
    assert_eq!(fixing_screws(0.0, 200.0), 0);
}
