//! Terminal fixes from the feature tests: bridges need neighbours, Reset PE
//! override resets, a name that is a kind sets it, room messages name wires.

use novo_core::{
    DeviceTag, Document, Endpoint, Pin, Placement, Point, PotentialKind, SymbolRole, TerminalId,
    TerminalKind,
};
use novo_terminals::*;

fn three_terminals(doc: &mut Document) -> (novo_core::DeviceId, Vec<TerminalId>) {
    doc.transact("strip", |tx| {
        let strip = tx.add_terminal_strip(DeviceTag::parse("-X1")?)?;
        let mut ids = Vec::new();
        for n in ["1", "2", "3"] {
            ids.push(tx.add_terminal(strip, n)?);
        }
        Ok((strip, ids))
    })
    .unwrap()
    .0
}

#[test]
fn a_bridge_over_a_terminal_is_refused_and_names_the_one_it_skips() {
    let mut doc = Document::default();
    let (strip, t) = three_terminals(&mut doc);
    assert_eq!(
        skipped_by_bridge(doc.project(), strip, &[t[0], t[2]]),
        ["2"]
    );
    assert!(skipped_by_bridge(doc.project(), strip, &[t[0], t[1]]).is_empty());
    let refused = doc.transact("connect", |tx| connect_terminals(tx, &[t[0], t[2]]));
    let reason = refused.unwrap_err().to_string();
    assert!(reason.contains("terminal 2 lies between"), "{reason}");
    assert!(doc.project().terminal(t[0]).unwrap().jumper.is_none());
    // The neighbours, or all three, bridge fine.
    doc.transact("connect", |tx| connect_terminals(tx, &t))
        .unwrap();
    assert!(doc.project().terminal(t[1]).unwrap().jumper.is_some());
}

#[test]
fn reset_pe_override_turns_a_hand_made_pe_terminal_back_when_nothing_earths_it() {
    let mut doc = Document::default();
    let (_, t) = three_terminals(&mut doc);
    doc.transact("pe", |tx| toggle_pe(tx, &[t[0]])).unwrap();
    let terminal = |doc: &Document| doc.project().terminal(t[0]).unwrap().clone();
    assert_eq!(terminal(&doc).kind, TerminalKind::ProtectiveEarth);
    doc.transact("reset", |tx| reset_pe_override(tx, &[t[0]]))
        .unwrap();
    assert_eq!(terminal(&doc).kind, TerminalKind::Feedthrough);
    assert!(terminal(&doc).pe_override.is_auto());
}

#[test]
fn reset_pe_override_keeps_pe_where_the_net_is_earthed() {
    let mut doc = Document::default();
    let t = doc
        .transact("circuit", |tx| {
            let page = tx.add_page("1")?;
            let pe = tx.add_potential("PE", PotentialKind::ProtectiveEarth)?;
            let feed = tx.place_symbol(
                page,
                "iec/connectivity/potential_feed_pe",
                Placement::at(Point::new(40.0, 0.0)),
                vec![Pin::new("1", 0.0, 8.0)],
                SymbolRole::PotentialFeed { potential: pe },
            )?;
            let strip = tx.add_terminal_strip(DeviceTag::parse("-X1")?)?;
            let t = tx.add_terminal(strip, "1")?;
            let s = tx.place_symbol(
                page,
                "iec/terminals/terminal",
                Placement::at(Point::new(40.0, 24.0)),
                terminal_pins(8.0),
                SymbolRole::Terminal { terminals: vec![t] },
            )?;
            tx.connect(Endpoint::pin(feed, 0), Endpoint::pin(s, 0))?;
            Ok(t)
        })
        .unwrap()
        .0;
    doc.transact("toggle", |tx| toggle_pe(tx, &[t])).unwrap();
    doc.transact("toggle", |tx| toggle_pe(tx, &[t])).unwrap();
    doc.transact("reset", |tx| reset_pe_override(tx, &[t]))
        .unwrap();
    assert_eq!(
        doc.project().terminal(t).unwrap().kind,
        TerminalKind::ProtectiveEarth
    );
}

#[test]
fn renaming_a_terminal_to_n_or_pe_gives_it_that_kind() {
    let mut doc = Document::default();
    let (strip, t) = three_terminals(&mut doc);
    doc.transact("rename", |tx| rename(tx, strip, "3", "N"))
        .unwrap();
    assert_eq!(
        doc.project().terminal(t[2]).unwrap().kind,
        TerminalKind::Neutral
    );
    doc.transact("rename", |tx| rename(tx, strip, "2", "PE"))
        .unwrap();
    assert_eq!(
        doc.project().terminal(t[1]).unwrap().kind,
        TerminalKind::ProtectiveEarth
    );
    // A plain number stays feed-through.
    assert_eq!(
        doc.project().terminal(t[0]).unwrap().kind,
        TerminalKind::Feedthrough
    );
}

#[test]
fn a_no_room_message_names_the_wire_not_its_internal_id() {
    let mut doc = Document::default();
    let wire = doc
        .transact("wire", |tx| {
            let page = tx.add_page("1")?;
            let w = tx.connect_on(
                page,
                Endpoint::Free {
                    at: Point::new(0.0, 0.0),
                },
                Endpoint::Free {
                    at: Point::new(0.0, 4.0),
                },
            )?;
            tx.update::<novo_core::Wire>(w, |w| w.number = Some("7".into()))?;
            Ok(w)
        })
        .unwrap()
        .0;
    let drop = Drop {
        wire,
        at: Point::new(0.0, 2.0),
    };
    assert!(!has_room(doc.project(), drop, TerminalKind::Feedthrough));
    let text = wire_description(doc.project(), wire);
    assert_eq!(text, "wire 7");
    assert!(!text.contains('#'));
}

#[test]
fn a_rename_to_a_name_with_a_space_or_too_long_is_a_problem_and_refused() {
    let mut doc = Document::default();
    let (strip, t) = three_terminals(&mut doc);
    let long = "x".repeat(MAX_NAME_CHARS + 1);
    for (replace, want) in [
        ("A B", RenameProblem::Invalid),
        (long.as_str(), RenameProblem::TooLong),
    ] {
        let preview = rename_preview(doc.project(), strip, "2", replace);
        assert_eq!(preview[0].problem, Some(want), "{replace}");
        let refused = doc.transact("rename", |tx| rename(tx, strip, "2", replace));
        assert!(refused.is_err());
        assert_eq!(doc.project().terminal(t[1]).unwrap().name, "2");
    }
    // A name of the longest allowed length is fine.
    let ok = "y".repeat(MAX_NAME_CHARS);
    assert_eq!(
        rename_preview(doc.project(), strip, "2", &ok)[0].problem,
        None
    );
    assert_eq!(
        strings::rename_problem("A B", RenameProblem::Invalid, ""),
        "A name cannot hold a space."
    );
}
