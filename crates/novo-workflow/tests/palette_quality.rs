//! What the command field ranks and shows (DESIGN §3): the key next to every
//! command, labels before keywords, a typo that still finds the command,
//! and recent picks first for a short query.

use novo_symbols::Library;
use novo_workflow::commands::Context;
use novo_workflow::keymap::Keymap;
use novo_workflow::palette::{Kind, LessonEntry, MacroEntry, Mode, Palette, Row, Sources, Target};

fn context() -> Context {
    Context {
        has_project: true,
        has_page: true,
        // Something selected and copied, so the editing commands can run
        // and these tests judge the match, not the greying.
        selection: 1,
        has_device: true,
        has_devices: true,
        clipboard: true,
        can_undo: true,
        can_redo: true,
        ..Context::default()
    }
}

fn search(palette: &Palette, keymap: &Keymap, query: &str) -> Vec<Row> {
    let library = Library::builtin().unwrap();
    let sources = Sources {
        project: None,
        library: Some(&library),
        keymap,
        context: context(),
        lessons: &[],
        macros: &[],
        addons: &[],
    };
    palette.search(query, &sources)
}

fn position(rows: &[Row], command: &str) -> Option<usize> {
    rows.iter()
        .position(|r| matches!(&r.target, Target::Command(id) if *id == command))
}

#[test]
fn a_command_row_shows_its_key() {
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    let rows = search(&palette, &keymap, "dup");
    assert_eq!(rows[0].target, Target::Command("edit.duplicate"));
    assert_eq!(rows[0].shortcut.as_deref(), Some("Ctrl+D"));
}

#[test]
fn a_typo_and_a_dutch_word_still_find_the_command() {
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    assert_eq!(
        search(&palette, &keymap, "duplcate")[0].target,
        Target::Command("edit.duplicate")
    );
    assert_eq!(
        search(&palette, &keymap, "dupliceren")[0].target,
        Target::Command("edit.duplicate")
    );
}

#[test]
fn the_start_of_a_label_beats_a_keyword() {
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    let rows = search(&palette, &keymap, "ro");
    let rotate = position(&rows, "edit.rotate").expect("Rotate is listed");
    let wiring = position(&rows, "tool.wiring_mode");
    assert!(
        wiring.is_none_or(|w| rotate < w),
        "Rotate before commands that only have a keyword starting with ro"
    );
}

#[test]
fn recent_picks_lead_a_short_query_but_only_when_they_match() {
    let keymap = Keymap::workflow();
    let mut palette = Palette::default();
    let before = search(&palette, &keymap, "m");
    palette.picked(Target::Command("edit.mirror"));
    let after = search(&palette, &keymap, "m");
    let (was, is) = (
        position(&before, "edit.mirror").unwrap(),
        position(&after, "edit.mirror").unwrap(),
    );
    assert!(is <= was, "a recent pick does not drop: {was} -> {is}");
    assert_eq!(is, 0, "and leads a query it matches");

    // `ro` only scatters across Mirror's letters: no lift over Rotate.
    let rows = search(&palette, &keymap, "ro");
    let rotate = position(&rows, "edit.rotate").unwrap();
    assert!(position(&rows, "edit.mirror").is_none_or(|m| rotate < m));
}

#[test]
fn a_part_word_finds_the_part_before_a_command_that_only_has_it_as_a_keyword() {
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    for word in [
        "overload",
        "contactor",
        "relay",
        "breaker",
        "terminal",
        "motor",
        "fuse",
        "transformer",
        "coil",
    ] {
        let rows = search(&palette, &keymap, word);
        assert_eq!(
            rows[0].kind,
            novo_workflow::palette::Kind::Symbol,
            "`{word}` starts with a part, not {:?}",
            rows[0].label
        );
    }
}

#[test]
fn overload_is_the_overload_relay_and_fault_scenarios_stay_reachable() {
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    let rows = search(&palette, &keymap, "overload");
    assert!(rows[0].label.contains("overload"), "{:?}", rows[0].label);
    assert!(position(&rows, "sim.faults").is_some(), "still listed");
    // The command's own words still lead to it.
    let rows = search(&palette, &keymap, "fault");
    assert_eq!(rows[0].target, Target::Command("sim.faults"));
    let rows = search(&palette, &keymap, "short circuit");
    assert_eq!(rows[0].target, Target::Command("sim.faults"));
}

fn lessons() -> Vec<LessonEntry> {
    let entry = |id: &str, title: &str, words: &str| LessonEntry {
        id: id.to_owned(),
        title: title.to_owned(),
        detail: String::new(),
        words: words.to_owned(),
    };
    vec![
        entry(
            "terminal-strips",
            "Terminal strips",
            "klemmenstrook rij klemmen",
        ),
        entry(
            "wire-numbers",
            "Wire numbers",
            "wire numbering potentials draadnummers",
        ),
        entry(
            "hazardous-zone",
            "Hazardous areas: the zone of the site",
            "atex zone classification",
        ),
        entry(
            "blocks-and-macros",
            "Save a circuit once, place it anywhere",
            "save a circuit as a macro and place it anywhere macros block reuse",
        ),
    ]
}

fn search_lessons(query: &str) -> Vec<Row> {
    let library = Library::builtin().unwrap();
    let keymap = Keymap::workflow();
    let lessons = lessons();
    let sources = Sources {
        project: None,
        library: Some(&library),
        keymap: &keymap,
        context: context(),
        lessons: &lessons,
        macros: &[],
        addons: &[],
    };
    Palette::default().search(query, &sources)
}

#[test]
fn a_lesson_is_found_by_title_topic_or_the_word_lesson() {
    let lesson = |rows: &[Row]| {
        rows.iter()
            .position(|r| matches!(&r.target, Target::Lesson(_)))
    };
    // By title. The `lesson` verb (help.learn) may run first; the lesson row
    // is among the first few.
    let rows = search_lessons("lesson terminal");
    assert!(lesson(&rows).is_some_and(|i| i < 3), "{rows:?}");
    assert_eq!(
        rows[lesson(&rows).unwrap()].target,
        Target::Lesson("terminal-strips".into())
    );
    // By a topic word in either language.
    let rows = search_lessons("klemmenstrook");
    assert_eq!(
        rows[lesson(&rows).unwrap()].target,
        Target::Lesson("terminal-strips".into())
    );
    let rows = search_lessons("les draadnummers");
    assert_eq!(
        rows[lesson(&rows).unwrap()].target,
        Target::Lesson("wire-numbers".into())
    );
    // A word that matches no lesson shows none.
    assert!(lesson(&search_lessons("lesson zzzz")).is_none());
}

#[test]
fn a_lesson_does_not_lead_a_query_that_names_a_command() {
    // `wire numbers` is the lesson title and also words of commands: Enter on
    // the first row must run a command, not replace the view with a lesson.
    let rows = search_lessons("wire numbers");
    assert_ne!(
        rows[0].kind,
        novo_workflow::palette::Kind::Lesson,
        "{rows:?}"
    );
    assert!(
        rows.iter()
            .any(|r| r.target == Target::Lesson("wire-numbers".into())),
        "the lesson is still listed: {rows:?}"
    );
    // Asked for by name, it is among the first rows (the `lesson` verb runs first).
    let rows = search_lessons("lesson wire numbers");
    let at = rows
        .iter()
        .position(|r| r.target == Target::Lesson("wire-numbers".into()));
    assert!(at.is_some_and(|i| i < 3), "{rows:?}");
}

#[test]
fn a_command_with_the_word_in_its_label_beats_a_part_that_only_starts_with_it() {
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    let rows = search(&palette, &keymap, "heat");
    assert_eq!(
        rows[0].kind,
        novo_workflow::palette::Kind::Command,
        "`heat` starts with a command, not {:?}",
        rows[0].label
    );
    let simulate = position(&rows, "heat.simulate").expect("listed");
    let element = rows
        .iter()
        .position(|r| r.label == "Heating element")
        .expect("the part is still listed");
    assert!(simulate < element);
}

#[test]
fn a_command_that_cannot_run_now_scores_below_the_same_command_that_can() {
    let library = Library::builtin().unwrap();
    let keymap = Keymap::workflow();
    let palette = Palette::default();
    let score = |can_undo: bool| {
        let sources = Sources {
            project: None,
            library: Some(&library),
            keymap: &keymap,
            context: Context {
                can_undo,
                ..context()
            },
            lessons: &[],
            macros: &[],
            addons: &[],
        };
        let rows = palette.search("undo", &sources);
        let at = position(&rows, "edit.undo").expect("Undo is found");
        (rows[at].score, rows[at].disabled.is_some())
    };
    let (ready, ready_greyed) = score(true);
    let (idle, idle_greyed) = score(false);
    assert!(!ready_greyed && idle_greyed);
    assert!(idle <= ready - 300, "{idle} vs {ready}");
}

fn macros() -> Vec<MacroEntry> {
    [
        (
            "Motor starter",
            "Direct on line starter",
            "motor starter dol contactor",
        ),
        (
            "Reversing starter",
            "Forward and reverse",
            "reversing motor contactor",
        ),
        (
            "Emergency stop",
            "E-stop with a safety relay",
            "safety emergency stop e-stop relay",
        ),
    ]
    .into_iter()
    .map(|(name, detail, words)| MacroEntry {
        name: name.into(),
        folder: String::new(),
        detail: detail.into(),
        words: format!("{words} {}", detail.to_lowercase()),
    })
    .collect()
}

fn search_macros(query: &str) -> Vec<Row> {
    let library = Library::builtin().unwrap();
    let keymap = Keymap::workflow();
    let macros = macros();
    let sources = Sources {
        project: None,
        library: Some(&library),
        keymap: &keymap,
        context: context(),
        lessons: &[],
        macros: &macros,
        addons: &[],
    };
    Palette::default().search(query, &sources)
}

#[test]
fn a_circuit_is_found_by_name_by_tag_and_leads_what_only_contains_the_words() {
    let rows = search_macros("motor starter");
    assert_eq!(rows[0].target, Target::Macro("Motor starter".into()));
    let rows = search_macros("reversing");
    assert_eq!(rows[0].target, Target::Macro("Reversing starter".into()));
    let rows = search_macros("e-stop");
    assert!(
        rows.iter()
            .take(3)
            .any(|r| r.target == Target::Macro("Emergency stop".into())),
        "{:?}",
        rows.iter().take(3).map(|r| &r.label).collect::<Vec<_>>()
    );
}

#[test]
fn q_finds_a_circuit_too() {
    let library = Library::builtin().unwrap();
    let keymap = Keymap::workflow();
    let macros = macros();
    let sources = Sources {
        project: None,
        library: Some(&library),
        keymap: &keymap,
        context: context(),
        lessons: &[],
        macros: &macros,
        addons: &[],
    };
    let rows = Palette::default().search_in(Mode::Place, "motor starter", &sources);
    assert!(
        rows.iter()
            .any(|r| r.target == Target::Macro("Motor starter".into()))
    );
}

#[test]
fn two_letters_do_not_list_every_circuit() {
    assert!(
        !search_macros("mo")
            .iter()
            .any(|r| matches!(r.target, Target::Macro(_)))
    );
}

#[test]
fn print_opens_the_preview_and_does_not_export_at_once() {
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    let rows = search(&palette, &keymap, "print");
    assert_eq!(rows[0].target, Target::Command("export.print_preview"));
}

#[test]
fn the_3d_run_card_is_found_by_cable_run_and_route() {
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    for query in ["cable run", "cable runs", "run card", "route", "wire runs"] {
        let rows = search(&palette, &keymap, query);
        let at = position(&rows, "view.3d_wire_runs")
            .unwrap_or_else(|| panic!("{query:?} does not find the 3D runs command"));
        assert!(
            at < 3,
            "{query:?} ranks it {at}th: {:?}",
            rows.iter().take(5).map(|r| &r.target).collect::<Vec<_>>()
        );
    }
}

#[test]
fn cut_out_and_drill_template_searches_find_the_workshop_pack() {
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    // "door" is also the name of the door switch symbols and the cabinet door
    // command, so the pack only has to be on the first screen of rows there.
    for (query, within) in [
        ("cut-out", 3),
        ("cutout", 3),
        ("cut out", 3),
        ("cut-out cards", 3),
        ("drill template", 3),
        ("door", 8),
    ] {
        let rows = search(&palette, &keymap, query);
        let at = position(&rows, "export.workshop")
            .unwrap_or_else(|| panic!("{query:?} does not find the workshop pack"));
        assert!(
            at < within,
            "{query:?} ranks it {at}th: {:?}",
            rows.iter().take(5).map(|r| &r.target).collect::<Vec<_>>()
        );
    }
}

#[test]
fn duct_heat_and_wire_heat_find_the_heat_run() {
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    // The heat of the wires in the cable ducts comes with the heat run.
    for query in ["duct heat", "wire heat"] {
        let rows = search(&palette, &keymap, query);
        let at = position(&rows, "heat.simulate")
            .unwrap_or_else(|| panic!("{query:?} does not find the heat run"));
        assert!(at < 3, "{query:?} ranks it {at}th");
    }
}

#[test]
fn learning_paths_finds_the_learn_window() {
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    // Help > Learning paths opens the Learn window at its paths; the command field must find it.
    for query in ["learning paths", "paths", "learn"] {
        let rows = search(&palette, &keymap, query);
        let at = position(&rows, "help.learn")
            .unwrap_or_else(|| panic!("{query:?} does not find Learn"));
        assert!(at < 3, "{query:?} ranks it {at}th");
    }
}

#[test]
fn handover_ranks_the_handover_package_first() {
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    let rows = search(&palette, &keymap, "handover");
    assert_eq!(position(&rows, "export.handover"), Some(0));
}

#[test]
fn a_word_in_a_label_beats_the_same_word_as_a_keyword() {
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    // "handover" is a keyword of the commissioning report and in the label of
    // the handover package: the label wins for Enter.
    let rows = search(&palette, &keymap, "handover");
    let package = position(&rows, "export.handover").unwrap();
    let report = position(&rows, "export.commissioning");
    assert!(report.is_none_or(|r| package < r));
}

#[test]
fn a_word_does_not_match_letters_scattered_across_unrelated_labels() {
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    let rows = search(&palette, &keymap, "option");
    assert!(!rows.is_empty(), "the options commands are found");
    for row in &rows {
        let label = row.label.to_lowercase();
        let keywords_hit = matches!(&row.target, Target::Command(id)
            if novo_workflow::commands::get(id)
                .is_some_and(|c| c.keywords.iter().chain(c.verbs.iter()).any(|k| k.contains("option"))));
        assert!(
            label.contains("option") || keywords_hit,
            "{:?} matched `option` by scattered letters only",
            row.label
        );
    }
    // A typo and an initialism still find their command.
    let rows = search(&palette, &keymap, "duplicte");
    assert_eq!(rows[0].target, Target::Command("edit.duplicate"));
}

#[test]
fn a_report_is_found_first_by_its_own_name_and_by_its_old_one() {
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    for (query, command) in [
        ("cut list", "report.cutlist"),
        ("table of contents", "report.toc"),
        ("contents", "report.toc"),
        ("wire production", "report.wirecut"),
        ("plug connection list", "report.plugs"),
        ("plug list", "report.plugs"),
    ] {
        let rows = search(&palette, &keymap, query);
        assert_eq!(
            rows[0].target,
            Target::Command(command),
            "{query:?} ranks {:?} first",
            rows[0].label
        );
    }
}

#[test]
fn live_view_finds_the_live_view_before_any_lesson_about_it() {
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    for query in ["live view", "live"] {
        let rows = search(&palette, &keymap, query);
        assert_eq!(
            position(&rows, "sim.live"),
            Some(0),
            "{query:?} leads to the Live view, not {:?}",
            rows[0].label
        );
    }
}

#[test]
fn the_controller_panel_is_found_by_what_a_crane_person_calls_it() {
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    for query in ["controller panel", "radio", "pendant", "afstandsbediening"] {
        let rows = search(&palette, &keymap, query);
        assert!(
            position(&rows, "sim.controller").is_some_and(|p| p < 3),
            "{query:?} leads to the controller panel, not {:?}",
            rows[0].label
        );
    }
}

#[test]
fn the_single_line_diagram_is_found_by_what_people_call_it() {
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    for query in ["single line", "one-line diagram", "voltage drop overview"] {
        let rows = search(&palette, &keymap, query);
        let at = position(&rows, "report.singleline");
        assert!(
            at.is_some_and(|i| i < 5),
            "{query:?} does not find the single-line diagram near the top"
        );
    }
}

#[test]
fn the_table_import_ranks_first_for_its_own_name() {
    // Audit C-53: "import parts from a table" opened the folder import
    // ("Import parts from a folder: from a table") and the real command was third.
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    for query in [
        "Import parts from a table",
        "import parts from a table (csv or excel)",
        "import parts from a tab",
        "import parts table",
        "import excel parts",
    ] {
        let rows = search(&palette, &keymap, query);
        assert_eq!(
            rows[0].target,
            Target::Command("parts.import_table"),
            "{query}: {:?}",
            rows.iter().take(3).map(|r| &r.label).collect::<Vec<_>>()
        );
        assert!(
            rows.iter().all(|r| !r.label.contains(": from a table")),
            "{query}: a garbled run row is offered"
        );
    }
    // The folder import stays reachable by its name and by the old words.
    let rows = search(&palette, &keymap, "import parts from a folder");
    assert_eq!(rows[0].target, Target::Command("parts.import_folder"));
    assert!(
        position(
            &search(&palette, &keymap, "import catalog"),
            "parts.import_folder"
        )
        .is_some()
    );
}

#[test]
fn recovering_a_damaged_project_is_found_by_the_words_people_try() {
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    for word in [
        "recover",
        "recover a damaged",
        "repair",
        "corrupt",
        "salvage",
    ] {
        let rows = search(&palette, &keymap, word);
        assert_eq!(
            rows[0].target,
            Target::Command("file.recover"),
            "`{word}` should list the recovery command first"
        );
    }
}

#[test]
fn a_typed_label_beats_a_shorter_verb_run_on_the_rest() {
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    // `import parts` is a verb of the folder importer, but the whole phrase is
    // the start of the table importer's label: Enter must open the table one.
    for query in [
        "import parts from a table",
        "Import parts from a table (CSV",
    ] {
        let rows = search(&palette, &keymap, query);
        assert_eq!(position(&rows, "parts.import_table"), Some(0), "{query:?}");
    }
    let rows = search(&palette, &keymap, "import parts from a folder");
    assert_eq!(position(&rows, "parts.import_folder"), Some(0));
}

/// The empty-report hints quote these words for Ctrl+K; each must land on its command.
#[test]
fn the_words_an_empty_report_hint_quotes_find_their_command() {
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    for (query, command) in [
        ("import io list", "plc.import_list"),
        ("add plc card", "plc.add_card"),
    ] {
        let rows = search(&palette, &keymap, query);
        assert_eq!(rows[0].target, Target::Command(command), "{query}");
    }
}

#[test]
fn the_symbol_words_an_empty_report_hint_quotes_find_symbols() {
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    for query in ["plug", "terminal"] {
        let rows = search(&palette, &keymap, query);
        assert!(
            rows.iter().any(|r| matches!(r.target, Target::Symbol(_))),
            "{query} finds no symbol"
        );
    }
}

#[test]
fn continue_lesson_finds_the_lesson_on_offer() {
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    // Help shows "Continue lesson: <title>" for this command while a lesson is under way.
    for query in ["continue lesson", "resume lesson", "continue learning"] {
        let rows = search(&palette, &keymap, query);
        let at = position(&rows, "help.next_lesson")
            .unwrap_or_else(|| panic!("{query:?} does not find the lesson command"));
        assert!(at < 3, "{query:?} ranks it {at}th");
    }
}

/// A PLC address style is found by the vendor's name: it leads to the places that have the choice.
#[test]
fn siemens_and_rockwell_find_the_places_that_choose_the_address_style() {
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    for query in ["siemens", "rockwell", "address style"] {
        let rows = search(&palette, &keymap, query);
        for command in ["plc.add_card", "report.io"] {
            assert!(
                position(&rows, command).is_some_and(|p| p < 8),
                "{query}: {command} is not among the first rows"
            );
        }
    }
}

#[test]
fn the_icon_gallery_is_found_by_name_and_by_its_dutch_word() {
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    assert_eq!(
        search(&palette, &keymap, "icon gallery")[0].target,
        Target::Command("view.icon_gallery")
    );
    assert_eq!(
        search(&palette, &keymap, "pictogrammen")[0].target,
        Target::Command("view.icon_gallery")
    );
}

#[test]
fn auto_reconfigure_and_the_autogroup_commands_each_rank_first_for_their_own_words() {
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    for (query, command) in [
        ("auto-reconfigure", "cabinet.arrange_all"),
        ("auto reconfigure", "cabinet.arrange_all"),
        ("autogroup wiring", "cabinet.arrange_group_wiring"),
        ("group by heat", "cabinet.arrange_group_heat"),
        ("regroup", "cabinet.arrange_group_both"),
    ] {
        let rows = search(&palette, &keymap, query);
        assert_eq!(rows[0].target, Target::Command(command), "{query}");
    }
}

fn search_with(
    palette: &Palette,
    keymap: &Keymap,
    query: &str,
    ctx: Context,
    macros: &[MacroEntry],
) -> Vec<Row> {
    let library = Library::builtin().unwrap();
    let sources = Sources {
        project: None,
        library: Some(&library),
        keymap,
        context: ctx,
        lessons: &[],
        macros,
        addons: &[],
    };
    palette.search(query, &sources)
}

#[test]
fn cabinet_words_find_their_commands() {
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    for (query, command) in [
        ("fill plate", "cabinet.place-all"),
        ("list", "cabinet.enclosures"),
        ("catalog", "cabinet.enclosures"),
        ("din rail", "cabinet.place-all"),
    ] {
        let rows = search(&palette, &keymap, query);
        assert!(
            position(&rows, command).is_some(),
            "{query} finds {command}"
        );
    }
}

#[test]
fn in_the_cabinet_workspace_its_commands_lead() {
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    let ctx = Context {
        workspace_prefix: "cabinet.",
        ..context()
    };
    for query in ["din rail", "enclosure"] {
        let rows = search_with(&palette, &keymap, query, ctx, &[]);
        let first = &rows[0];
        assert!(
            matches!(&first.target, Target::Command(id) if id.starts_with("cabinet.")),
            "{query}: first is {} ({:?})",
            first.label,
            first.target
        );
    }
}

#[test]
fn layout_in_the_cabinet_lists_place_all_near_the_top() {
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    let ctx = Context {
        workspace_prefix: "cabinet.",
        ..context()
    };
    let rows = search_with(&palette, &keymap, "layout", ctx, &[]);
    assert!(position(&rows, "cabinet.place-all").is_some_and(|p| p < 10));
}

#[test]
fn a_running_lesson_wins_the_next_step_search() {
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    let ctx = Context {
        workspace_prefix: "view.3d",
        lesson_running: true,
        ..context()
    };
    let rows = search_with(&palette, &keymap, "next step", ctx, &[]);
    assert_eq!(
        rows[0].target,
        Target::Command("learn.next"),
        "{}",
        rows[0].label
    );
}

#[test]
fn a_greyed_row_never_leads_a_match_that_can_run() {
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    let none = Context::default();
    let rows = search_with(&palette, &keymap, "import parts folder", none, &[]);
    assert!(rows[0].disabled.is_none(), "{} is greyed", rows[0].label);
    let rows = search_with(&palette, &keymap, "import", none, &[]);
    assert!(rows[0].disabled.is_none(), "{} is greyed", rows[0].label);
}

#[test]
fn a_command_id_typed_in_full_finds_the_command() {
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    let rows = search(&palette, &keymap, "report.toc");
    assert_eq!(rows[0].target, Target::Command("report.toc"));
}

#[test]
fn grid_is_a_command_with_chips() {
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    let rows = search(&palette, &keymap, "grid");
    assert_eq!(rows[0].target, Target::Command("view.grid"));
    let rows = search(&palette, &keymap, "grid 2.5");
    assert!(rows.iter().any(
        |r| matches!(&r.target, Target::Run { command: "view.grid", argument } if argument == "2.5")
    ));
}

#[test]
fn a_macro_typed_with_values_and_a_repeat_runs_with_them() {
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    let dol = MacroEntry {
        name: "Motor starter DOL".into(),
        folder: String::new(),
        detail: "Direct on line".into(),
        words: "motor starter dol".into(),
    };
    let supply = MacroEntry {
        name: "Three-phase supply".into(),
        folder: String::new(),
        detail: "Main switch".into(),
        words: "supply".into(),
    };
    let macros = [dol, supply];
    let rows = search_with(&palette, &keymap, "dol 4kW x3", context(), &macros);
    assert_eq!(
        rows[0].target,
        Target::MacroRun {
            name: "Motor starter DOL".into(),
            count: 3,
            values: vec!["4kw".into()]
        }
    );
    let rows = search_with(&palette, &keymap, "voeding 400V 32A", context(), &macros);
    assert_eq!(
        rows[0].target,
        Target::MacroRun {
            name: "Three-phase supply".into(),
            count: 1,
            values: vec!["400v".into(), "32a".into()]
        }
    );
}

#[test]
fn commands_run_from_keys_and_menus_lead_the_empty_field() {
    let keymap = Keymap::workflow();
    let mut palette = Palette::default();
    palette.sync_recent_commands(["view.grid", "edit.duplicate"]);
    let rows = search(&palette, &keymap, "");
    let recent: Vec<_> = rows.iter().filter(|r| r.group == "Recent").collect();
    assert_eq!(recent[0].target, Target::Command("view.grid"));
    assert_eq!(recent[1].target, Target::Command("edit.duplicate"));
}

#[test]
fn save_as_ranks_first_with_a_project_and_export_does_not_lead_it() {
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    let rows = search(&palette, &keymap, "save as");
    assert_eq!(
        rows[0].target,
        Target::Command("file.save_as"),
        "{}",
        rows[0].label
    );
}

#[test]
fn a_lesson_typed_by_its_whole_title_leads_greyed_commands() {
    // Walk AL-09: with no project open, Enter must start the lesson that was
    // typed, not sit on a greyed command that shares its words.
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    let title = "Generate the starters from a spec sheet";
    let lessons = [LessonEntry {
        id: "spec-sheet".to_owned(),
        title: title.to_owned(),
        detail: String::new(),
        words: String::new(),
    }];
    let library = Library::builtin().unwrap();
    let sources = Sources {
        project: None,
        library: Some(&library),
        keymap: &keymap,
        context: Context::default(),
        lessons: &lessons,
        macros: &[],
        addons: &[],
    };
    let rows = palette.search(title, &sources);
    assert_eq!(
        rows[0].target,
        Target::Lesson("spec-sheet".into()),
        "{rows:?}"
    );
}

#[test]
fn a_lesson_title_that_starts_like_a_command_still_leads() {
    // "Wire list ..." also reads as the Wire list command with a filter; that
    // greyed echo of the typed words must not sit above the lesson.
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    let title = "Wire List and Bill of Materials";
    let lessons = [LessonEntry {
        id: "wire-list-and-bom".to_owned(),
        title: title.to_owned(),
        detail: String::new(),
        words: String::new(),
    }];
    let library = Library::builtin().unwrap();
    let sources = Sources {
        project: None,
        library: Some(&library),
        keymap: &keymap,
        context: Context::default(),
        lessons: &lessons,
        macros: &[],
        addons: &[],
    };
    let rows = palette.search(title, &sources);
    assert_eq!(
        rows[0].target,
        Target::Lesson("wire-list-and-bom".into()),
        "{rows:?}"
    );
}

#[test]
fn a_greyed_command_still_ranks_above_the_lesson_about_it() {
    // Nothing is selected, so "Save selection as macro" is greyed; the lesson
    // about macros must not lead the list over the command that was asked for.
    let library = Library::builtin().unwrap();
    let keymap = Keymap::workflow();
    let lessons = lessons();
    let none = Context {
        has_project: true,
        has_page: true,
        ..Context::default()
    };
    for query in ["save as macro", "save macro"] {
        let sources = Sources {
            project: None,
            library: Some(&library),
            keymap: &keymap,
            context: none,
            lessons: &lessons,
            macros: &[],
            addons: &[],
        };
        let rows = Palette::default().search(query, &sources);
        assert_eq!(
            rows[0].target,
            Target::Command("macro.save"),
            "{query}: {rows:?}"
        );
    }
}

#[test]
fn rails_finds_the_rails_window_first() {
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    let rows = search(&palette, &keymap, "rails");
    let labels: Vec<_> = rows.iter().take(6).map(|r| (&r.target, r.score)).collect();
    assert_eq!(
        rows[0].target,
        Target::Command("cabinet.rails"),
        "{labels:?}"
    );
}

/// Readiness plan T3: a fixed query set. The command a person means is the
/// first row (or, where two commands share the word, among the first two),
/// and a keyword never outranks a label that starts with the typed word.
#[test]
fn a_fixed_query_set_finds_the_expected_command_first() {
    let (palette, keymap) = (Palette::default(), Keymap::default());
    let first = [
        ("undo", "edit.undo"),
        ("redo", "edit.redo"),
        ("save", "file.save"),
        ("save as", "file.save_as"),
        ("open", "file.open"),
        ("print", "export.print_preview"),
        ("pdf", "export.pdf"),
        ("copy", "edit.copy"),
        ("paste", "edit.paste"),
        ("delete", "edit.delete"),
        ("mirror", "edit.mirror"),
        ("rotate", "edit.rotate"),
        ("bom", "report.bom"),
        ("cable", "tool.cable"),
        ("cables", "view.cables_drawer"),
        ("vents", "heat.vents"),
        ("export", "file.export_centre"),
        ("import", "file.import_centre"),
        ("problems", "check.problems"),
        ("renumber", "edit.renumber"),
        ("preferences", "app.preferences"),
    ];
    for (query, command) in first {
        let rows = search(&palette, &keymap, query);
        assert_eq!(
            rows[0].target,
            Target::Command(command),
            "`{query}` should list {command} first, got {:?}",
            rows[0].target
        );
    }
    let rows = search(&palette, &keymap, "new");
    let at = |id| position(&rows, id).unwrap_or(usize::MAX);
    assert!(
        at("file.new") < 2 && at("page.new") < 2,
        "new: {:?}",
        &rows[..3]
    );
    assert!(at("help.whats_new") > at("file.new"));
}

#[test]
fn a_full_lesson_title_with_a_colon_finds_the_lesson_first() {
    for query in [
        "Hazardous areas: the zone of the site",
        "hazardous areas the zone of the site",
        "Hazardous areas:",
    ] {
        let rows = search_lessons(query);
        assert_eq!(
            rows[0].target,
            Target::Lesson("hazardous-zone".into()),
            "{query}: {rows:?}"
        );
    }
}

#[test]
fn a_label_that_starts_with_the_typed_word_leads_with_a_selection() {
    // F22-4: with a part selected, "page" listed "Pages and devices on this
    // net" ahead of New page, Rename page and Duplicate page.
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    let rows = search(&palette, &keymap, "page");
    let net = position(&rows, "net.trace");
    for id in ["page.new", "page.rename", "page.duplicate"] {
        let p = position(&rows, id).unwrap_or_else(|| panic!("{id} missing"));
        if let Some(n) = net {
            assert!(p < n, "{id} at {p} must lead net.trace at {n}");
        }
    }
}

/// Product walk PW-C-005: with nothing selected, "delete" then Enter must not
/// run another command (it deleted the page).
#[test]
fn a_greyed_command_typed_by_its_whole_name_leads() {
    let library = Library::builtin().unwrap();
    let keymap = Keymap::workflow();
    let palette = Palette::default();
    let sources = Sources {
        project: None,
        library: Some(&library),
        keymap: &keymap,
        context: context(),
        lessons: &[],
        macros: &[],
        addons: &[],
    };
    for (typed, id) in [
        ("cut", "edit.cut"),
        ("duplicate", "edit.duplicate"),
        ("Delete", "edit.delete"),
        ("Cut", "edit.cut"),
        ("Duplicate", "edit.duplicate"),
        ("Copy", "edit.copy"),
    ] {
        let rows = palette.search(typed, &sources);
        assert_eq!(position(&rows, id), Some(0), "{typed}");
    }
}

/// Ledger row R2B33-3.
#[test]
fn plate_in_the_cabinet_finds_the_plate_drawing_near_the_top() {
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    let library = Library::builtin().unwrap();
    let mut context = context();
    context.workspace_prefix = "cabinet.";
    let sources = Sources {
        project: None,
        library: Some(&library),
        keymap: &keymap,
        context,
        lessons: &[],
        macros: &[],
        addons: &[],
    };
    let rows = palette.search("plate", &sources);
    let at = position(&rows, "export.plate").expect("listed");
    assert!(at <= 2, "Export plate drawing is number {}", at + 1);
}

/// Build 8 walk: after "add card" the word `plc` ran Add PLC card instead of what it runs on a
/// fresh install. While a lesson runs, what was picked before never decides what a word does.
#[test]
fn recency_does_not_change_what_a_word_runs_in_a_lesson() {
    let keymap = Keymap::workflow();
    let in_lesson = |palette: &Palette, query: &str| {
        let library = Library::builtin().unwrap();
        let sources = Sources {
            project: None,
            library: Some(&library),
            keymap: &keymap,
            context: Context {
                lesson_running: true,
                ..context()
            },
            lessons: &[],
            macros: &[],
            addons: &[],
        };
        palette.search(query, &sources)[0].target.clone()
    };
    let fresh = Palette::default();
    let mut used = Palette::default();
    used.picked(Target::Command("plc.add_card"));
    used.picked(Target::Command("edit.mirror"));
    for query in ["plc", "m", "to plc", "add"] {
        assert_eq!(in_lesson(&used, query), in_lesson(&fresh, query), "{query}");
    }
}

/// MAC-CTRLK: a typed page title opens the page, not a ready-made circuit that also has the words.
#[test]
fn a_page_title_outranks_the_circuits() {
    let mut doc = novo_core::Document::default();
    doc.transact("Draw", |tx| {
        let page = tx.add_page("3")?;
        tx.update::<novo_core::Page>(page, |p| p.title = "Motor 1".to_owned())?;
        Ok(())
    })
    .unwrap();
    let library = Library::builtin().unwrap();
    let keymap = Keymap::default();
    let macros = [MacroEntry {
        name: "Motor 1 starter".to_owned(),
        folder: String::new(),
        detail: String::new(),
        words: "motor 1".to_owned(),
    }];
    let sources = Sources {
        project: Some(doc.project()),
        library: Some(&library),
        keymap: &keymap,
        context: context(),
        lessons: &[],
        macros: &macros,
        addons: &[],
    };
    let rows = Palette::default().search("Motor 1", &sources);
    assert_eq!(rows[0].kind, Kind::Page, "{:?}", &rows[..2.min(rows.len())]);
}

#[test]
fn a_two_word_phrase_in_a_label_beats_a_keyword_that_spells_it() {
    // B7-171: "filter fan" listed the cooling advice, which has it as a
    // keyword, above Add filter fan.
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    let rows = search(&palette, &keymap, "filter fan");
    let add = position(&rows, "heat.add_filter_fan").expect("Add filter fan is listed");
    let advice = position(&rows, "heat.cooling_advice").expect("the advice is listed");
    assert!(add < advice, "{:?}", &rows[..3]);
}

#[test]
fn declined_terminal_finds_the_terminal_restore_first() {
    // B7-204: the lesson says to type this; "declined" alone led with cables.
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    let rows = search(&palette, &keymap, "declined terminal");
    assert_eq!(
        position(&rows, "terminal.restore_declined"),
        Some(0),
        "{:?}",
        &rows[..rows.len().min(3)]
    );
}

#[test]
fn the_first_words_of_a_lesson_title_lead_a_greyed_echo_of_the_words() {
    // "Find and fix problems" read as Find and replace with "and fix problems" (PC2-327).
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    let lessons = [LessonEntry {
        id: "design-checks".to_owned(),
        title: "Find and fix problems before anyone else does".to_owned(),
        detail: String::new(),
        words: String::new(),
    }];
    let library = Library::builtin().unwrap();
    let sources = Sources {
        project: None,
        library: Some(&library),
        keymap: &keymap,
        context: Context::default(),
        lessons: &lessons,
        macros: &[],
        addons: &[],
    };
    let rows = palette.search("Find and fix problems", &sources);
    assert_eq!(
        rows[0].target,
        Target::Lesson("design-checks".into()),
        "{rows:?}"
    );
}

#[test]
fn a_lesson_title_that_starts_with_an_open_command_still_leads() {
    // "Parts from a price list ..." also reads as Parts with a search text.
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    let title = "Parts from a price list: the table import";
    let lessons = [LessonEntry {
        id: "alu-316-parts-table".to_owned(),
        title: title.to_owned(),
        detail: String::new(),
        words: String::new(),
    }];
    let library = Library::builtin().unwrap();
    let sources = Sources {
        project: None,
        library: Some(&library),
        keymap: &keymap,
        context: Context::default(),
        lessons: &lessons,
        macros: &[],
        addons: &[],
    };
    let rows = palette.search(title, &sources);
    assert_eq!(
        rows[0].target,
        Target::Lesson("alu-316-parts-table".into()),
        "{rows:?}"
    );
}

/// Walk on build 8: "plc" listed Page 2 above "Send signal to PLC".
#[test]
fn a_command_named_by_the_word_comes_before_a_page_that_only_mentions_it() {
    let mut doc = novo_core::Document::default();
    doc.transact("Add pages", |tx| {
        tx.add_page("1")?;
        let id = tx.add_page("2")?;
        tx.update::<novo_core::Page>(id, |p| p.title = "PLC outputs".into())
    })
    .unwrap();
    let library = Library::builtin().unwrap();
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    let sources = Sources {
        project: Some(doc.project()),
        library: Some(&library),
        keymap: &keymap,
        context: context(),
        lessons: &[],
        macros: &[],
        addons: &[],
    };
    let rows = palette.search("plc", &sources);
    let page = rows
        .iter()
        .position(|r| matches!(r.target, Target::Page(_)));
    // The best command with the word leads, the page is second.
    let command = rows
        .iter()
        .position(|r| {
            r.kind == novo_workflow::palette::Kind::Command
                && r.disabled.is_none()
                && r.label.to_lowercase().contains("plc")
        })
        .expect("a command with the word is listed");
    assert_eq!((command, page), (0, Some(1)), "{:?}", &rows[..5]);
}

/// A page whose whole title is the typed word is what was asked for: it stays on top.
#[test]
fn a_page_titled_by_the_word_stays_above_the_command() {
    let mut doc = novo_core::Document::default();
    doc.transact("Add pages", |tx| {
        tx.add_page("1")?;
        let id = tx.add_page("2")?;
        tx.update::<novo_core::Page>(id, |p| p.title = "PLC".into())
    })
    .unwrap();
    let library = Library::builtin().unwrap();
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    let sources = Sources {
        project: Some(doc.project()),
        library: Some(&library),
        keymap: &keymap,
        context: context(),
        lessons: &[],
        macros: &[],
        addons: &[],
    };
    let rows = palette.search("plc", &sources);
    let page = rows
        .iter()
        .position(|r| matches!(r.target, Target::Page(_)))
        .expect("the page is listed");
    let command = rows
        .iter()
        .position(|r| r.label.contains("signal to PLC"))
        .expect("the command is listed");
    assert!(page < command, "{:?}", &rows[..5]);
}

/// A page whose title holds the typed word stays at the top: first, or second right after the best
/// command with that word.
#[test]
fn a_page_with_the_word_in_its_title_stays_near_the_top() {
    for (word, title) in [
        ("cabinet", "Cabinet lighting"),
        ("terminal", "Terminal overview"),
        ("motor", "Motor circuit"),
    ] {
        let mut doc = novo_core::Document::default();
        doc.transact("Add pages", |tx| {
            tx.add_page("1")?;
            let id = tx.add_page("2")?;
            tx.update::<novo_core::Page>(id, |p| p.title = title.into())
        })
        .unwrap();
        let library = Library::builtin().unwrap();
        let (palette, keymap) = (Palette::default(), Keymap::workflow());
        let sources = Sources {
            project: Some(doc.project()),
            library: Some(&library),
            keymap: &keymap,
            context: context(),
            lessons: &[],
            macros: &[],
            addons: &[],
        };
        let rows = palette.search(word, &sources);
        let page = rows
            .iter()
            .position(|r| matches!(r.target, Target::Page(_)))
            .unwrap_or(usize::MAX);
        assert!(
            page < 2,
            "{word}: the page is at place {} of {}",
            page + 1,
            rows.len()
        );
    }
}

/// A page whose own name is the typed word is what was asked for: it stays above the command.
#[test]
fn a_page_named_by_the_word_stays_above_the_command() {
    let mut doc = novo_core::Document::default();
    doc.transact("Add pages", |tx| {
        tx.add_page("1")?;
        let id = tx.add_page("plc")?;
        tx.update::<novo_core::Page>(id, |p| p.title = "Overview".into())
    })
    .unwrap();
    let library = Library::builtin().unwrap();
    let (palette, keymap) = (Palette::default(), Keymap::workflow());
    let sources = Sources {
        project: Some(doc.project()),
        library: Some(&library),
        keymap: &keymap,
        context: context(),
        lessons: &[],
        macros: &[],
        addons: &[],
    };
    let rows = palette.search("plc", &sources);
    let page = rows
        .iter()
        .position(|r| matches!(r.target, Target::Page(_)))
        .expect("the page is listed");
    let command = rows
        .iter()
        .position(|r| r.label.contains("signal to PLC"))
        .expect("the command is listed");
    assert!(page < command, "{:?}", &rows[..4]);
}
