use std::collections::HashSet;
use std::path::Path;

use novo_symbols::{Library, Pack, SvgOptions, Symbol, to_svg, validate};

fn builtin() -> Library {
    Library::builtin().unwrap_or_else(|e| panic!("built-in library failed to load: {e}"))
}

#[test]
fn builtin_library_loads_and_validates() {
    let lib = builtin();
    assert!(lib.len() >= 145, "only {} symbols", lib.len());
    for symbol in lib.iter() {
        assert_eq!(validate(symbol), vec![], "{}", symbol.id);
    }
}

#[test]
fn directory_loader_matches_builtin() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("symbols");
    let from_dir = Library::load_dir_pack(&dir, Pack::Iec).unwrap();
    let builtin = builtin();
    assert_eq!(from_dir.len(), builtin.len());
    for symbol in builtin.iter() {
        assert_eq!(from_dir.get(&symbol.id), Some(symbol));
    }
}

#[test]
fn core_set_is_present() {
    let lib = builtin();
    for id in [
        "iec/contacts/no",
        "iec/contacts/nc",
        "iec/contacts/changeover",
        "iec/coils/relay",
        "iec/contactors/main_3p",
        "iec/protection/fuse",
        "iec/protection/mcb_1p",
        "iec/protection/mcb_3p",
        "iec/protection/motor_protection_breaker",
        "iec/protection/overload_relay",
        "iec/contacts/thermal_nc",
        "iec/operators/pushbutton_no",
        "iec/operators/pushbutton_nc",
        "iec/operators/emergency_stop",
        "iec/motors/motor_3ph",
        "iec/signalling/lamp",
        "iec/plc/digital_input",
        "iec/plc/digital_output",
        "iec/terminals/terminal",
        "iec/terminals/terminal_pe",
    ] {
        assert!(lib.get(id).is_some(), "missing {id}");
    }
}

#[test]
fn coil_and_contacts_use_en_50005_numbers() {
    let lib = builtin();
    let ids = |id: &str| -> Vec<String> {
        lib.get(id)
            .unwrap()
            .connections
            .iter()
            .map(|c| c.id.clone())
            .collect()
    };
    assert_eq!(ids("iec/coils/relay"), ["A1", "A2"]);
    assert_eq!(ids("iec/contacts/no"), ["13", "14"]);
    assert_eq!(ids("iec/contacts/nc"), ["21", "22"]);
    assert_eq!(ids("iec/contacts/thermal_nc"), ["95", "96"]);
    assert_eq!(
        ids("iec/contactors/main_3p"),
        ["1", "2", "3", "4", "5", "6"]
    );
    assert_eq!(ids("iec/motors/motor_3ph"), ["U1", "V1", "W1", "PE"]);
}

#[test]
fn every_connection_lies_on_a_wire_axis_through_its_direction() {
    // A wire leaves each point in its direction; nothing in the symbol may
    // sit on the first grid step of that path, or the wire would overlap
    // the artwork.
    for symbol in builtin().iter() {
        // The chain and stack blocks put their pins on the clamps of a line;
        // the wire leaves across the line, which the bounding box cannot tell.
        if symbol.function == "terminal.block.chain" || symbol.function == "terminal.block.stack" {
            continue;
        }
        let (min, max) = symbol.bounds();
        for c in &symbol.connections {
            let v = c.dir.vector();
            let outside = [c.at[0] + v[0] * 0.01, c.at[1] + v[1] * 0.01];
            let inside_x = outside[0] > min[0] && outside[0] < max[0];
            let inside_y = outside[1] > min[1] && outside[1] < max[1];
            let leaves = match c.dir {
                novo_symbols::Direction::Up => outside[1] < min[1] || !inside_x,
                novo_symbols::Direction::Down => outside[1] > max[1] || !inside_x,
                novo_symbols::Direction::Left => outside[0] < min[0] || !inside_y,
                novo_symbols::Direction::Right => outside[0] > max[0] || !inside_y,
            };
            assert!(
                leaves,
                "{}: connection {} does not face out of the symbol",
                symbol.id, c.id
            );
        }
    }
}

#[test]
fn function_lookup_matches_prefixes() {
    let lib = builtin();
    let contacts: HashSet<_> = lib
        .by_function("contact.no")
        .map(|s| s.id.as_str())
        .collect();
    assert!(contacts.contains("iec/contacts/no"));
    assert!(contacts.contains("iec/operators/pushbutton_no"));
    assert!(!contacts.contains("iec/contacts/nc"));
    assert!(lib.by_function("contact.n").next().is_none());
}

#[test]
fn round_trips_through_toml() {
    for symbol in builtin().iter() {
        let text = toml::to_string(symbol).unwrap();
        let back = Symbol::from_toml(&text).unwrap();
        assert_eq!(&back, symbol);
    }
}

#[test]
fn renders_svg() {
    let lib = builtin();
    let svg = to_svg(
        lib.get("iec/motors/motor_3ph").unwrap(),
        &SvgOptions::default(),
    );
    assert!(svg.starts_with("<svg"));
    assert!(svg.contains(">M</text>"));
    assert!(svg.contains(">U1</text>"));
}

#[test]
fn rejects_bad_symbols() {
    let text = r#"
format = 1
id = "iec/contacts/bad"
name = "Bad"
standard = "IEC 60617"
category = "relays"
function = "contact.no"
connections = [
  { id = "1", at = [0, 0], dir = "up" },
  { id = "1", at = [1, 16], dir = "down" },
]
anchors = []
graphics = [ { kind = "line", from = [0, 0], to = [0, 5] } ]

[behavior]
kind = "contact"
poles = [["1", "9"]]
"#;
    let symbol = Symbol::from_toml(text).unwrap();
    let messages: Vec<_> = validate(&symbol).into_iter().map(|i| i.message).collect();
    let has = |needle: &str| messages.iter().any(|m| m.contains(needle));
    assert!(has("category"), "{messages:?}");
    assert!(has("defined twice"), "{messages:?}");
    assert!(has("not on the 4 mm grid"), "{messages:?}");
    assert!(has("not the end of a line"), "{messages:?}");
    assert!(has("no 'tag' anchor"), "{messages:?}");
    assert!(has("needs 'normally'"), "{messages:?}");
    assert!(has("unknown connection '9'"), "{messages:?}");
}

#[test]
fn rejects_unknown_fields() {
    let text = r#"
format = 1
id = "iec/contacts/x"
name = "X"
standard = "IEC 60617"
category = "contacts"
function = "contact.no"
colour = "red"
connections = []
graphics = []
[behavior]
kind = "none"
"#;
    assert!(Symbol::from_toml(text).is_err());
    let text = text.replace("colour = \"red\"\n", "").replace(
        "graphics = []",
        "graphics = [ { kind = \"line\", from = [0, 0], to = [0, 1], width = 2 } ]",
    );
    assert!(Symbol::from_toml(&text).is_err());
}

#[test]
fn bridges_join_terminal_sides_but_not_contacts() {
    let lib = builtin();
    assert_eq!(
        lib.get("iec/terminals/terminal").unwrap().bridges(),
        vec![vec![0, 1]]
    );
    assert_eq!(
        lib.get("iec/terminals/terminal_2level").unwrap().bridges(),
        vec![vec![0, 1], vec![2, 3]]
    );
    assert_eq!(
        lib.get("iec/connectivity/bridge_4").unwrap().bridges(),
        vec![vec![0, 1, 2, 3]]
    );
    assert!(lib.get("iec/contacts/no").unwrap().bridges().is_empty());
    assert!(
        lib.get("iec/connectivity/interruption_point")
            .unwrap()
            .bridges()
            .is_empty()
    );
}

fn behavior_messages(behavior: &str) -> Vec<String> {
    let text = format!(
        r#"
format = 1
id = "iec/contacts/x"
name = "X"
standard = "IEC 60617"
category = "contacts"
function = "contact.no"
connections = [
  {{ id = "1", at = [0, 0], dir = "up" }},
  {{ id = "2", at = [0, 16], dir = "down" }},
  {{ id = "3", at = [8, 0], dir = "up" }},
]
anchors = [ {{ role = "tag", at = [-6, 8], align = "right" }} ]
graphics = [
  {{ kind = "line", from = [0, 0], to = [0, 16] }},
  {{ kind = "line", from = [8, 0], to = [8, 4] }},
]
{behavior}
"#
    );
    let symbol = Symbol::from_toml(&text).unwrap();
    validate(&symbol).into_iter().map(|i| i.message).collect()
}

#[test]
fn rejects_malformed_poles() {
    let m = behavior_messages(
        "[behavior]\nkind = \"conductor\"\npoles = [[\"1\", 2], [\"1\", \"2\"], [\"2\"]]",
    );
    let has = |needle: &str| m.iter().any(|s| s.contains(needle));
    assert!(has("must be a list of lists"), "{m:?}");
    assert!(has("more than once"), "{m:?}");
    assert!(has("needs at least 2 connections"), "{m:?}");
}

#[test]
fn rejects_unknown_behavior_keys_and_values() {
    let m = behavior_messages(
        "[behavior]\nkind = \"contact\"\nnormaly = \"open\"\npoles = [[\"1\", \"2\"]]",
    );
    assert!(
        m.iter().any(|s| s.contains("no parameter 'normaly'")),
        "{m:?}"
    );
    assert!(m.iter().any(|s| s.contains("needs 'normally'")), "{m:?}");

    let m = behavior_messages(
        "[behavior]\nkind = \"contact\"\nnormally = \"sometimes\"\npoles = [[\"1\", \"2\"]]",
    );
    assert!(m.iter().any(|s| s.contains("behavior.normally")), "{m:?}");

    let m = behavior_messages("[behavior]\nkind = \"teleport\"");
    assert!(
        m.iter().any(|s| s.contains("unknown behavior kind")),
        "{m:?}"
    );
}

#[test]
fn changeover_poles_have_three_connections() {
    let ok = behavior_messages(
        "[behavior]\nkind = \"contact\"\nnormally = \"changeover\"\npoles = [[\"2\", \"1\", \"3\"]]",
    );
    assert_eq!(ok, Vec::<String>::new());
}

#[test]
fn top_level_bridges_join_connections_of_any_kind() {
    let lib = builtin();
    let vfd = lib.get("iec/drives/frequency_converter").unwrap();
    let pe = vfd.connections.iter().position(|c| c.id == "PE").unwrap();
    let pe2 = vfd.connections.iter().position(|c| c.id == "PE2").unwrap();
    assert_eq!(vfd.bridges(), vec![vec![pe, pe2]]);

    let text = "bridges = [[\"1\", \"9\"], [\"1\", \"2\"]]\n[behavior]\nkind = \"none\"";
    let m = behavior_messages(text);
    assert!(
        m.iter().any(|s| s.contains("unknown connection '9'")),
        "{m:?}"
    );
    assert!(
        m.iter().any(|s| s.contains("more than one bridges group")),
        "{m:?}"
    );
}

#[test]
fn rejects_non_finite_sizes() {
    let text = r#"
format = 1
id = "iec/contacts/x"
name = "X"
standard = "IEC 60617"
category = "contacts"
function = "x"
connections = []
graphics = [ { kind = "rect", at = [0, 0], size = [inf, 1] } ]
[behavior]
kind = "none"
"#;
    let symbol = Symbol::from_toml(text).unwrap();
    assert!(!validate(&symbol).is_empty());
}

#[test]
fn library_rejects_duplicates_and_lenient_load_keeps_good_symbols() {
    let good = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("symbols/iec/contacts/no.toml"),
    )
    .unwrap();
    let bad = good.replace("kind = \"contact\"", "kind = \"teleport\"");
    let dup = Library::from_sources([
        ("iec/contacts/no".to_string(), good.as_str()),
        ("iec/contacts/no".to_string(), good.as_str()),
    ]);
    assert!(matches!(
        dup,
        Err(novo_symbols::LoadError::Duplicate { .. })
    ));

    let other = good.replace("iec/contacts/no", "iec/contacts/other");
    let (lib, problems) = Library::from_sources_lenient([
        ("iec/contacts/other".to_string(), other.as_str()),
        ("iec/contacts/no".to_string(), bad.as_str()),
    ]);
    assert_eq!(lib.len(), 1);
    assert!(lib.get("iec/contacts/other").is_some());
    assert_eq!(problems.len(), 1);
}

#[test]
fn every_behavior_kind_has_a_schema() {
    for kind in novo_symbols::BEHAVIOR_KINDS {
        assert!(novo_symbols::behavior_keys(kind).is_some(), "{kind}");
    }
}

#[test]
fn overload_main_circuit_is_permanently_connected() {
    let lib = builtin();
    let ol = lib.get("iec/protection/overload_relay").unwrap();
    assert_eq!(ol.bridges(), vec![vec![0, 1], vec![2, 3], vec![4, 5]]);
    assert_eq!(ol.pass_through().paths(), ol.bridges().as_slice());
}

#[test]
fn switching_devices_pass_potentials_but_loads_do_not() {
    let lib = builtin();
    for id in [
        "iec/contactors/main_3p",
        "iec/protection/motor_protection_breaker",
        "iec/protection/mcb_3p",
        "iec/protection/fuse_3p",
        "iec/switches/main_switch_3p",
    ] {
        let s = lib.get(id).unwrap();
        assert!(s.bridges().is_empty(), "{id} must not be bridged");
        assert_eq!(
            s.pass_through().paths(),
            [vec![0, 1], vec![2, 3], vec![4, 5]],
            "{id}"
        );
    }
    for id in [
        "iec/coils/relay",
        "iec/signalling/lamp",
        "iec/motors/motor_3ph",
    ] {
        assert!(
            lib.get(id).unwrap().pass_through().paths().is_empty(),
            "{id}"
        );
    }
}

#[test]
fn series_elements_that_always_conduct_are_bridged() {
    let lib = builtin();
    let pairs = |id: &str| -> Vec<Vec<String>> {
        let s = lib.get(id).unwrap();
        s.bridges()
            .iter()
            .map(|g| g.iter().map(|&i| s.connections[i].id.clone()).collect())
            .collect()
    };
    assert_eq!(pairs("iec/measuring/current_transformer"), [["P1", "P2"]]);
    assert_eq!(pairs("iec/measuring/ammeter"), [["1", "2"]]);
    assert!(pairs("iec/measuring/voltmeter").is_empty());
    assert_eq!(pairs("iec/transformers/reactor_3ph").len(), 3);
    assert_eq!(pairs("iec/transformers/emc_filter").len(), 4);
}

#[test]
fn changeover_passes_through_from_the_common_side_only() {
    let lib = builtin();
    let co = lib.get("iec/contacts/changeover").unwrap();
    // connections: 11 (common), 12 (break), 14 (make)
    assert_eq!(co.pass_through().paths(), [vec![0, 1], vec![0, 2]]);
}

#[test]
fn palette_aliases_find_common_symbols() {
    let lib = builtin();
    for (alias, id) in [
        ("no", "iec/contacts/no"),
        ("nc", "iec/contacts/nc"),
        ("coil", "iec/coils/relay"),
        ("mcb3", "iec/protection/mcb_3p"),
        ("motor3", "iec/motors/motor_3ph"),
        ("x", "iec/terminals/terminal_end"),
        ("term", "iec/terminals/terminal"),
        ("br2", "iec/connectivity/bridge_2"),
    ] {
        assert_eq!(
            lib.by_alias(alias).map(|s| s.id.as_str()),
            Some(id),
            "{alias}"
        );
    }
    assert_eq!(
        lib.by_alias(" MCB3 ").map(|s| s.id.as_str()),
        Some("iec/protection/mcb_3p")
    );
    assert!(lib.by_alias("nothing").is_none());

    let favorites: Vec<_> = lib.favorites().map(|s| s.id.as_str()).collect();
    assert_eq!(favorites.len(), 20, "{favorites:?}");
    assert!(favorites.contains(&"iec/terminals/terminal_end"));
    assert_eq!(lib.by_function("accessory.terminal").count(), 2);
}

#[test]
fn aliases_are_checked_and_unique_per_library() {
    let no = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("symbols/iec/contacts/no.toml"),
    )
    .unwrap();
    let nc = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("symbols/iec/contacts/nc.toml"),
    )
    .unwrap()
    .replace("aliases = [\"nc\"]", "aliases = [\"no\"]");
    let clash = Library::from_sources([
        ("iec/contacts/no".to_string(), no.as_str()),
        ("iec/contacts/nc".to_string(), nc.as_str()),
    ]);
    assert!(
        matches!(&clash, Err(novo_symbols::LoadError::DuplicateAlias { alias, .. }) if alias == "no"),
        "{clash:?}"
    );

    for bad in [
        "\"NO\"",
        "\"\"",
        "\"make contact\"",
        "\"averyveryverylongalias\"",
    ] {
        let text = no.replace("aliases = [\"no\"]", &format!("aliases = [{bad}]"));
        let symbol = Symbol::from_toml(&text).unwrap();
        assert!(
            validate(&symbol)
                .iter()
                .any(|i| i.message.contains("alias")),
            "{bad}"
        );
    }
    let twice = no.replace("aliases = [\"no\"]", "aliases = [\"no\", \"no\"]");
    let symbol = Symbol::from_toml(&twice).unwrap();
    assert!(
        validate(&symbol)
            .iter()
            .any(|i| i.message.contains("twice"))
    );
}

/// Every clamp of a terminal strip is drawn the same way, so a strip of 400
/// terminals of one type looks uniform whatever variant each one is.
#[test]
fn terminal_clamps_share_one_drawing() {
    use novo_symbols::Graphic;
    let lib = builtin();
    // The multi-position blocks have their own drawing rules (terminal_block tests).
    let terminals: Vec<_> = lib
        .by_function("terminal")
        .filter(|s| !s.function.starts_with("terminal.block"))
        .collect();
    assert!(terminals.len() >= 6);
    for symbol in terminals {
        let clamps: Vec<_> = symbol
            .graphics
            .iter()
            .filter_map(|g| match g {
                Graphic::Circle { center, r, .. } => Some((*center, *r)),
                _ => None,
            })
            .collect();
        assert!(!clamps.is_empty(), "{} has no clamp", symbol.id);
        for (center, r) in clamps {
            assert_eq!(r, 1.2, "{}", symbol.id);
            // A one-ended terminal has its clamp at the end of the one wire.
            if let [only] = symbol.connections.as_slice() {
                assert!(
                    only.at[0] == center[0] && only.at[1] < center[1],
                    "{}: the clamp at {center:?} is not at the end of the wire",
                    symbol.id
                );
                continue;
            }
            // Each clamp sits on a conductor, between two of its connections.
            let xs: Vec<_> = symbol
                .connections
                .iter()
                .filter(|c| c.at[0] == center[0])
                .collect();
            assert!(
                xs.len() >= 2,
                "{}: clamp at {center:?} is off the conductor",
                symbol.id
            );
            assert!(
                xs.iter().any(|c| c.at[1] < center[1]) && xs.iter().any(|c| c.at[1] > center[1]),
                "{}: clamp at {center:?} is not between its connections",
                symbol.id
            );
        }
        let pitch: Vec<_> = symbol.connections.iter().map(|c| c.at[1]).collect();
        assert!(
            pitch.iter().all(|&y| y == 0.0 || y == 8.0 || y == 16.0),
            "{}: {pitch:?}",
            symbol.id
        );
    }
}

#[test]
fn changeover_switch_has_an_off_position_and_strips_have_end_pieces() {
    let lib = builtin();
    let switch = lib.get("iec/switches/changeover_switch_3p").unwrap();
    assert_eq!(
        switch
            .behavior
            .params
            .get("center_off")
            .and_then(|v| v.as_bool()),
        Some(true)
    );
    assert!(
        behavior_messages("[behavior]\nkind = \"contact\"\nnormally = \"open\"\ncenter_off = true\npoles = [[\"1\", \"2\"]]")
            .iter()
            .any(|m| m.contains("center_off only applies"))
    );
    for (alias, id) in [
        ("term", "iec/terminals/terminal"),
        ("endplate", "iec/terminals/end_plate"),
        ("NO", "iec/contacts/no"),
        ("endstop", "iec/terminals/end_bracket"),
    ] {
        assert_eq!(
            lib.by_alias(alias).map(|s| s.id.as_str()),
            Some(id),
            "{alias}"
        );
    }
}

#[test]
fn a_declared_common_may_start_every_pole() {
    let ok = behavior_messages(
        "[behavior]\nkind = \"contact\"\nnormally = \"open\"\ncommon = \"1\"\npoles = [[\"1\", \"2\"], [\"1\", \"3\"]]",
    );
    assert!(ok.is_empty(), "{ok:?}");
    // Without the declaration the same poles share a connection and are refused.
    let m = behavior_messages(
        "[behavior]\nkind = \"contact\"\nnormally = \"open\"\npoles = [[\"1\", \"2\"], [\"1\", \"3\"]]",
    );
    assert!(m.iter().any(|s| s.contains("more than once")), "{m:?}");
    // The common must start each pole it appears in.
    let m = behavior_messages(
        "[behavior]\nkind = \"contact\"\nnormally = \"open\"\ncommon = \"1\"\npoles = [[\"2\", \"1\"], [\"1\", \"3\"]]",
    );
    assert!(
        m.iter().any(|s| s.contains("must start with the common")),
        "{m:?}"
    );
    // And it must be a connection of the symbol; other connections still may not repeat.
    let m = behavior_messages(
        "[behavior]\nkind = \"contact\"\nnormally = \"open\"\ncommon = \"9\"\npoles = [[\"1\", \"2\"]]",
    );
    assert!(
        m.iter().any(|s| s.contains("must name a connection")),
        "{m:?}"
    );
    let m = behavior_messages(
        "[behavior]\nkind = \"contact\"\nnormally = \"open\"\ncommon = \"1\"\npoles = [[\"1\", \"2\"], [\"1\", \"2\"]]",
    );
    assert!(m.iter().any(|s| s.contains("more than once")), "{m:?}");
}

#[test]
fn receiver_blocks_switch_each_output_against_one_common() {
    let lib = builtin();
    for (key, outputs) in [
        ("iec/controllers/outputs_6", 6),
        ("iec/controllers/outputs_9", 9),
        ("iec/controllers/outputs_12", 12),
        ("iec/controllers/outputs_16", 16),
    ] {
        let s = lib.get(key).unwrap_or_else(|| panic!("{key} ships"));
        let paths = s.pass_through().paths().to_vec();
        assert_eq!(paths.len(), outputs, "{key}");
        let com = s.connections.iter().position(|c| c.id == "COM").unwrap();
        assert!(paths.iter().all(|p| p.len() == 2 && p[0] == com), "{key}");
        assert_eq!(
            letter(s),
            Some("A"),
            "{key} is an assembly (IEC 81346 class A)"
        );
    }
    let dry = lib.get("iec/controllers/output_dry").unwrap();
    assert_eq!(dry.pass_through().paths().len(), 1);
}

fn letter(s: &Symbol) -> Option<&'static str> {
    novo_symbols::letter_code(&s.function)
}

/// The built-in symbols name their pins the way the pin template of their
/// device class says (`pin_template`), in every pack.
#[test]
fn builtin_symbols_follow_pin_templates() {
    let mut deviations = Vec::new();
    for pack in novo_symbols::Pack::ALL {
        let library = novo_symbols::Library::shared(pack);
        for symbol in library.iter() {
            let pins: Vec<&str> = symbol.connections.iter().map(|c| c.id.as_str()).collect();
            if let Some(d) = novo_symbols::check_pins(&symbol.function, &pins) {
                deviations.push(format!("{}: {}", symbol.id, d.message()));
            }
        }
    }
    assert!(deviations.is_empty(), "{}", deviations.join("\n"));
}

#[test]
fn coil_transformers_are_the_default_basic_transformer() {
    let lib = novo_symbols::Library::builtin().expect("builtin");
    // `tr1` is the coil drawing; the circle drawing stays under `tr1c`.
    assert_eq!(
        lib.by_alias("tr1").map(|s| s.id.as_str()),
        Some("iec/transformers/transformer_1ph_coil")
    );
    assert_eq!(
        lib.by_alias("tr1c").map(|s| s.id.as_str()),
        Some("iec/transformers/transformer_1ph")
    );
    for id in [
        "transformer_1ph_coil",
        "transformer_1ph_coil_pe",
        "transformer_1ph_coil_ct",
        "transformer_1ph_coil_taps",
    ] {
        let s = lib.get(&format!("iec/transformers/{id}")).expect(id);
        assert_eq!(s.behavior.kind, "transformer");
        // Same functional pins as the circle drawing, so output nets keep their names.
        for pin in ["1.1", "L+"] {
            assert!(s.connections.iter().any(|c| c.id == pin), "{id} {pin}");
        }
    }
    let taps = lib
        .get("iec/transformers/transformer_1ph_coil_taps")
        .unwrap();
    for pin in ["380", "1.2", "415", "115", "PE"] {
        assert!(taps.connections.iter().any(|c| c.id == pin), "{pin}");
    }
}

/// The second to fourth safety contacts and the monitoring contact of the two-channel safety relay
/// may stay unused (the example cranes use one contact): its spare contacts are optional points, so
/// design checks and the example wiring gate do not count them as open. Supply, channels, start and the
/// first contact are not optional.
#[test]
fn the_spare_contacts_of_the_safety_relay_are_optional() {
    let lib = builtin();
    let symbol = lib.get("iec/safety/relay").expect("the safety relay");
    for c in &symbol.connections {
        let spare = matches!(c.id.as_str(), "23" | "24" | "33" | "34");
        assert_eq!(c.optional, spare, "pin {}", c.id);
    }
    // The NFPA counterpart agrees (checked by `counterparts_agree_on_everything_but_artwork`).
    let nfpa = include_str!("../symbols/nfpa/safety/relay.toml");
    assert_eq!(nfpa.matches("optional = true").count(), 4);
}

#[test]
fn three_phase_coil_and_nfpa_coil_transformers_exist() {
    use novo_symbols::Pack;
    let iec = novo_symbols::Library::builtin().expect("builtin");
    let nfpa = novo_symbols::Library::builtin_pack(Pack::Nfpa).expect("nfpa");
    assert_eq!(
        iec.by_alias("tr3coil").map(|s| s.id.as_str()),
        Some("iec/transformers/transformer_3ph_coil")
    );
    assert_eq!(
        nfpa.by_alias("tr1").map(|s| s.id.as_str()),
        Some("nfpa/transformers/transformer_1ph_coil")
    );
    assert_eq!(
        nfpa.by_alias("tr1c").map(|s| s.id.as_str()),
        Some("nfpa/transformers/transformer_1ph")
    );
    for id in [
        "transformer_1ph_coil",
        "transformer_1ph_coil_pe",
        "transformer_1ph_coil_ct",
        "transformer_1ph_coil_taps",
        "transformer_3ph_coil",
    ] {
        for lib in [&iec, &nfpa] {
            let pack = lib.pack().expect("pack").id();
            let s = lib.get(&format!("{pack}/transformers/{id}")).expect(id);
            assert_eq!(s.behavior.kind, "transformer", "{id}");
            // The part and rating text hangs under the tag.
            assert!(s.anchors.iter().any(|a| a.role == "part"), "{id}");
        }
    }
    let three = iec.get("iec/transformers/transformer_3ph_coil").unwrap();
    let ids: Vec<&str> = three.connections.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, ["1U", "1V", "1W", "2U", "2V", "2W"]);
}

#[test]
fn terminal_block_presets_match_the_generator() {
    use novo_symbols::terminal_block::preset_blocks;
    let lib = builtin();
    let blocks = preset_blocks();
    assert_eq!(blocks.len(), 8);
    for block in blocks {
        let shipped = lib
            .get(&block.symbol.id)
            .unwrap_or_else(|| panic!("{} is not in the library", block.symbol.id));
        assert_eq!(
            shipped, &block.symbol,
            "{} differs from the generator; run `cargo run -p novo-symbols --example terminal_blocks`",
            block.symbol.id
        );
    }
}

#[test]
fn the_three_phase_motor_has_no_slanted_leads() {
    // The leads of the motor shown in every motor starter run straight into the circle. Slanted
    // legs read as crooked wires in the lessons' first drawing.
    use novo_symbols::Graphic;
    let lib = builtin();
    let motor = lib.get("iec/motors/motor_3ph").unwrap();
    let straight =
        |a: &[f64; 2], b: &[f64; 2]| (a[0] - b[0]).abs() < 1e-9 || (a[1] - b[1]).abs() < 1e-9;
    for g in &motor.graphics {
        match g {
            Graphic::Line { from, to, .. } => assert!(straight(from, to), "{from:?} to {to:?}"),
            Graphic::Polyline { points, .. } => {
                for w in points.windows(2) {
                    assert!(straight(&w[0], &w[1]), "{:?} to {:?}", w[0], w[1]);
                }
            }
            _ => {}
        }
    }
}

/// The junction columns of the crane kit (`modules/junction_col_N`, 1 to 32 rows) all have the same
/// shape: N pins on the left, N on the right at a 4 mm pitch, the tag above the top row and clear of
/// the pin stubs. The columns of 8 rows and more are kept out of the text stress matrix (they are
/// taller than its cells), so this checks the anchor they share instead.
#[test]
fn the_junction_columns_keep_their_tag_clear_of_the_pins() {
    for pack in novo_symbols::Pack::ALL {
        let lib = novo_symbols::Library::shared(pack);
        let pack = pack.id();
        for rows in 1..=32 {
            let id = format!("{pack}/modules/junction_col_{rows}");
            let s = lib.get(&id).unwrap_or_else(|| panic!("{id} is missing"));
            assert_eq!(s.connections.len(), 2 * rows, "{id}");
            let left = s
                .connections
                .iter()
                .filter(|c| c.dir == novo_symbols::Direction::Left)
                .count();
            let right = s
                .connections
                .iter()
                .filter(|c| c.dir == novo_symbols::Direction::Right)
                .count();
            assert_eq!((left, right), (rows, rows), "{id}");
            let tag = s
                .anchors
                .iter()
                .find(|a| a.role == "tag")
                .unwrap_or_else(|| panic!("{id} has no tag anchor"));
            // Above the top row (y = 0) with room for the text height, between the two pin columns.
            assert!(
                tag.at[1] <= -4.0,
                "{id}: tag at {:?} is not above the top row",
                tag.at
            );
            assert!(
                tag.at[0] > 0.0 && tag.at[0] < 24.0,
                "{id}: tag at {:?} is not between the pin columns",
                tag.at
            );
            // No pin of a column lies above the tag.
            assert!(s.connections.iter().all(|c| c.at[1] >= 0.0), "{id}");
        }
    }
}

/// The one-sided plug boxes of the crane kit (`modules/socket_box_N`): every pin on top at a 4 mm
/// pitch and the tag left of the pins. They are kept out of the text stress matrix (one shape at
/// many widths), so this checks what they share.
#[test]
fn the_socket_boxes_have_every_pin_on_top_and_a_clear_tag() {
    for pack in novo_symbols::Pack::ALL {
        let lib = novo_symbols::Library::shared(pack);
        let pack = pack.id();
        for n in (1..=32).chain([40, 48, 64]) {
            let id = format!("{pack}/modules/socket_box_{n}");
            let s = lib.get(&id).unwrap_or_else(|| panic!("{id} is missing"));
            assert_eq!(s.connections.len(), n, "{id}");
            assert!(
                s.connections
                    .iter()
                    .all(|c| c.dir == novo_symbols::Direction::Up && c.at[1] == 0.0),
                "{id}"
            );
            assert!(s.anchors.iter().all(|a| a.at[0] < 0.0), "{id}");
        }
    }
}
