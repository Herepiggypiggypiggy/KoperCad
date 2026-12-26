//! The box a plate belongs to.

use novo_layout::sizing::stock_box_for;

#[test]
fn a_stock_plate_names_its_box() {
    let found = stock_box_for(550.0, 1700.0, 597.0, 1797.0).expect("a stock box");
    assert_eq!((found.width, found.height), (600.0, 1800.0));
}

#[test]
fn a_typed_size_names_none() {
    assert!(stock_box_for(550.0, 1650.0, 597.0, 1797.0).is_none());
    assert!(stock_box_for(550.0, 1700.0, 800.0, 1797.0).is_none());
}

#[test]
fn a_box_with_thick_walls_is_named_too() {
    let found = stock_box_for(250.0, 350.0, 292.0, 392.0).expect("the small box");
    assert_eq!((found.width, found.height), (300.0, 400.0));
}
