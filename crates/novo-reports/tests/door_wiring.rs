//! The door wiring report: what each wiring opening carries.

use novo_reports::bundle_diameter_mm;

#[test]
fn a_bundle_grows_with_the_area_it_holds() {
    // One 3 mm wire at 60 % packing sits in a bundle a little wider than itself.
    let one = bundle_diameter_mm(std::f64::consts::PI * 9.0 / 4.0);
    assert!(one > 3.0 && one < 4.0, "{one}");
    assert!(bundle_diameter_mm(100.0) > bundle_diameter_mm(50.0));
    assert_eq!(bundle_diameter_mm(0.0), 0.0);
}
