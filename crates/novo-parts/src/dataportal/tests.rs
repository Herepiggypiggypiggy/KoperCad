use super::*;

#[test]
fn languages_and_semicolons_in_text() {
    let t = multilingual("de_DE@Schütz;en_US@Contactor; 3-pole;nl_NL@Contactor");
    assert_eq!(t.len(), 3);
    assert_eq!(t[1], ("en_US".into(), "Contactor; 3-pole".into()));
    assert_eq!(preferred(&t).unwrap().0, "en_US");
    let plain = multilingual("Just text");
    assert_eq!(plain, vec![(String::new(), "Just text".into())]);
}

#[test]
fn ids_and_stems() {
    assert_eq!(split_id("WAGO.2002-1201"), (Some("WAGO"), "2002-1201"));
    assert_eq!(split_id("RIT.SK3305.500"), (Some("RIT"), "SK3305.500"));
    assert_eq!(split_id("SK3305.500"), (None, "SK3305.500"));
    assert_eq!(
        stem_of("WAGO.2002-1201.connectionpoints.xml"),
        "WAGO.2002-1201"
    );
    assert_eq!(stem_of("C:\\x\\PXC.3044076.part.xml"), "PXC.3044076");
    assert_eq!(stem_of("plain.xml"), "plain");
}

#[test]
fn range_words() {
    assert_eq!(bound("crosssectionmin"), Some(Bound::Min));
    assert_eq!(bound("torqueto"), Some(Bound::Max));
    assert_eq!(bound("torque"), None);
}

#[test]
fn torque_units() {
    assert_eq!(torque_nm("0,5 Nm"), Some((0.5, 0.5)));
    assert_eq!(torque_nm("50 Ncm"), Some((0.5, 0.5)));
    assert_eq!(torque_nm("2 foo"), None);
}
