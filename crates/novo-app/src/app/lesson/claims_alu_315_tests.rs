//! Numbers the Aluminium lessons of ALU-315 quote: the rated current the motor starter macro
//! calculates for the powers and voltages they type, and the tag the second starter gets.

use novo_core::Document;
use novo_workflow::generate::{self, Mode, SpecSheet};
use novo_workflow::options;

/// Generates the sheet on an empty project and returns `(tag, description)` of every motor.
fn motors(csv: &str) -> Vec<(String, String)> {
    let sheet = SpecSheet::from_csv(csv);
    let (macros, missing) = crate::app::variants::load_macros(&["Motor starter DOL".to_string()]);
    assert!(missing.is_empty(), "{missing:?}");
    let lookup = move |n: &str| macros.get(&n.to_lowercase()).cloned();
    let mut doc = Document::default();
    let assignment = options::current(doc.project());
    let (result, _) = doc
        .transact("Generate", |tx| {
            generate::generate(tx, &sheet, &lookup, &assignment, Mode::Add)
        })
        .unwrap();
    result.unwrap();
    let mut out: Vec<(String, String)> = doc
        .project()
        .devices()
        .filter(|d| d.description.contains(" kW"))
        .map(|d| (d.tag.to_string(), d.description.clone()))
        .collect();
    out.sort();
    out
}

#[test]
fn the_spec_sheet_lesson_quotes_the_rated_currents_of_its_two_motors() {
    // The sheet the lesson has the learner type: 7.5 kW on 400 V, 15 kW on 480 V.
    let first = motors(
        "Macro,Page,Structure,power,voltage\n\
Motor starter DOL,Pumps,=A1,7.5,400\n\
Motor starter DOL,Pumps,=A1,15,480\n",
    );
    let text: Vec<&str> = first.iter().map(|(_, d)| d.as_str()).collect();
    assert_eq!(text, ["Motor 7.5 kW, 13.5 A", "Motor 15 kW, 22.6 A"]);
    // The edited sheet: the second row is 11 kW on 400 V, about 19.8 A, and is the tag -M2 the
    // last step checks.
    let edited = motors(
        "Macro,Page,Structure,power,voltage\n\
Motor starter DOL,Pumps,=A1,7.5,400\n\
Motor starter DOL,Pumps,=A1,11,400\n",
    );
    let second = edited
        .iter()
        .find(|(t, _)| t.ends_with("-M2"))
        .expect("the second starter is -M2");
    assert_eq!(second.1, "Motor 11 kW, 19.8 A");
}

#[test]
fn the_parametric_macro_lesson_quotes_4_kw_on_400_v_and_15_kw_on_480_v() {
    let four = motors("Macro,Page,Structure,power,voltage\nMotor starter DOL,P,=A1,4,400\n");
    assert_eq!(four[0].1, "Motor 4 kW, 7.2 A");
    // The lesson's last placement is the first starter of an empty page: tag -M1.
    let fifteen = motors("Macro,Page,Structure,power,voltage\nMotor starter DOL,P,=A1,15,480\n");
    assert!(fifteen[0].0.ends_with("-M1"), "{:?}", fifteen[0]);
    assert_eq!(fifteen[0].1, "Motor 15 kW, 22.6 A");
}
