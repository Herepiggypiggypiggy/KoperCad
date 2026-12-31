//! The four PLC fault lessons (TIN-211) tell a whole-card story: every output of the card is on,
//! or dead; every input of the card reads on, or off. This checks that the fault a lesson plants
//! really reaches every channel of the card it names, so the planted fault and the text and the
//! right answer cannot differ again (ledger rows B7-567, B7-578, B7-588, B7-599).

use std::collections::BTreeSet;

use novo_core::{Document, SymbolId};
use novo_learn::lesson::Lesson;
use novo_sim::inject::{Defect, DefectSet};

const LESSONS: [(&str, &str, bool, &str); 4] = [
    (
        "tin-fault-plc-output-dead",
        include_str!("../../../../../assets/lessons/tin-fault-plc-output-dead/lesson.toml"),
        true,
        "plc_output_dead",
    ),
    (
        "tin-fault-plc-output-stuck-on",
        include_str!("../../../../../assets/lessons/tin-fault-plc-output-stuck-on/lesson.toml"),
        true,
        "plc_output_stuck_on",
    ),
    (
        "tin-fault-plc-input-dead",
        include_str!("../../../../../assets/lessons/tin-fault-plc-input-dead/lesson.toml"),
        false,
        "plc_input_dead",
    ),
    (
        "tin-fault-plc-input-stuck-on",
        include_str!("../../../../../assets/lessons/tin-fault-plc-input-stuck-on/lesson.toml"),
        false,
        "plc_input_stuck_on",
    ),
];

#[test]
fn each_plc_fault_lesson_plants_its_fault_on_every_channel_of_the_card_its_story_names() {
    let mut doc = Document::default();
    novo_examples::gallery::plc::build_plc_example(&mut doc).unwrap();
    let project = doc.project();
    for (id, text, output, kind) in LESSONS {
        let lesson = Lesson::parse(text).unwrap();
        let planted: Vec<_> = lesson.steps.iter().flat_map(|s| s.plant.iter()).collect();
        assert_eq!(planted.len(), 1, "{id}: one planted fault");
        let spec = planted[0];
        assert_eq!(spec.defect, kind, "{id}");
        let at = spec.at.clone().unwrap();
        assert!(
            !at.contains(':'),
            "{id}: the story is about the whole card, so the fault names the card, not the pin {at}"
        );
        let defect: Defect = serde_json::from_value(serde_json::json!({
            "defect": spec.defect, "at": at
        }))
        .unwrap();
        let mut set = DefectSet::new();
        set.inject(defect);
        let prepared = set.prepare(project);
        assert!(
            prepared.problems.is_empty(),
            "{id}: {:?}",
            prepared.problems
        );
        let f = prepared.faults();
        let hit: &BTreeSet<SymbolId> = match kind {
            "plc_output_dead" => &f.plc_out_dead,
            "plc_output_stuck_on" => &f.plc_out_stuck_on,
            "plc_input_dead" => &f.plc_in_dead,
            _ => &f.plc_in_stuck_on,
        };
        let card = novo_sim::inject::device_by_text(project, &at).unwrap();
        let all: BTreeSet<SymbolId> = project
            .symbols_of_device(card)
            .into_iter()
            .filter(|s| {
                if output {
                    novo_sim::is_plc_output(s)
                } else {
                    novo_sim::is_plc_input(s)
                }
            })
            .map(|s| s.id)
            .collect();
        assert!(all.len() > 1, "{id}: {at} has several channels");
        assert_eq!(
            hit, &all,
            "{id}: every channel of {at} fails, as the lesson says"
        );
        if id == "tin-fault-plc-output-stuck-on" {
            assert!(
                text.to_lowercase().contains("all six outputs") && all.len() == 6,
                "the text says six outputs and {at} has {}",
                all.len()
            );
        }
    }
}
