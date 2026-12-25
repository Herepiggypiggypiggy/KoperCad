//! End-to-end tests of the model API: building circuits, integrity rules,
//! connectivity, undo/redo, commands and serialization.

use novo_core::*;

fn tag(text: &str) -> DeviceTag {
    DeviceTag::parse(text).unwrap()
}

/// The project as JSON without `next_id`, which undo deliberately does not
/// roll back (ids are never reused).
fn state(project: &Project) -> String {
    project
        .to_json()
        .lines()
        .filter(|l| !l.trim_start().starts_with("\"next_id\""))
        .collect::<Vec<_>>()
        .join("\n")
}

fn two_pins() -> Vec<Pin> {
    vec![Pin::new("1", 0.0, -5.0), Pin::new("2", 0.0, 5.0)]
}

fn at(x: f64, y: f64) -> Placement {
    Placement::at(Point::new(x, y))
}

/// Handles to the objects of the Gate 1 control circuit.
struct Starter {
    page1: PageId,
    page2: PageId,
    k1: DeviceId,
    coil: SymbolId,
    self_hold: SymbolId,
    stop: SymbolId,
    start: SymbolId,
    l: PotentialId,
    n: PotentialId,
    x1: DeviceId,
    x1_1: SymbolId,
    w_start_coil: WireId,
}

/// A direct-on-line starter control circuit: L -> -X1:1 -> -S0 (stop) ->
/// -S1 (start) parallel with -K1 13/14 (self-hold) -> -K1 coil A1/A2 -> N,
/// with the coil continued to page 2 through an interruption point.
fn build_starter(doc: &mut Document) -> Starter {
    let (s, _) = doc
        .transact("Draw starter", |tx| {
            let page1 = tx.add_page("1")?;
            let page2 = tx.add_page("2")?;
            let l = tx.add_potential("L", PotentialKind::Line)?;
            let n = tx.add_potential("N", PotentialKind::Neutral)?;
            let k1 = tx.add_device(tag("=A1-K1"), "Main contactor")?;
            let s0 = tx.add_device(tag("=A1-S0"), "Stop")?;
            let s1 = tx.add_device(tag("=A1-S1"), "Start")?;
            let x1 = tx.add_terminal_strip(tag("=A1-X1"))?;
            let t1 = tx.add_terminal(x1, "1")?;

            let feed_l = tx.place_symbol(
                page1,
                "iec/potential",
                at(10.0, 10.0),
                vec![Pin::new("1", 0.0, 0.0)],
                SymbolRole::PotentialFeed { potential: l },
            )?;
            let x1_1 = tx.place_symbol(
                page1,
                "iec/terminal",
                at(10.0, 30.0),
                two_pins(),
                SymbolRole::Terminal {
                    terminals: vec![t1],
                },
            )?;
            let stop = tx.place_symbol(
                page1,
                "iec/contact_nc",
                at(10.0, 60.0),
                vec![Pin::new("11", 0.0, -5.0), Pin::new("12", 0.0, 5.0)],
                SymbolRole::Device {
                    device: s0,
                    main: true,
                },
            )?;
            let start = tx.place_symbol(
                page1,
                "iec/contact_no",
                at(10.0, 90.0),
                vec![Pin::new("13", 0.0, -5.0), Pin::new("14", 0.0, 5.0)],
                SymbolRole::Device {
                    device: s1,
                    main: true,
                },
            )?;
            let self_hold = tx.place_symbol(
                page1,
                "iec/contact_no",
                at(30.0, 90.0),
                vec![Pin::new("13", 0.0, -5.0), Pin::new("14", 0.0, 5.0)],
                SymbolRole::Device {
                    device: k1,
                    main: false,
                },
            )?;
            let to_page2 = tx.place_symbol(
                page1,
                "iec/interruption",
                at(10.0, 120.0),
                vec![Pin::new("1", 0.0, 0.0)],
                SymbolRole::Interruption {
                    name: "K1.A1".into(),
                },
            )?;
            let from_page1 = tx.place_symbol(
                page2,
                "iec/interruption",
                at(10.0, 10.0),
                vec![Pin::new("1", 0.0, 0.0)],
                SymbolRole::Interruption {
                    name: "K1.A1".into(),
                },
            )?;
            let coil = tx.place_symbol(
                page2,
                "iec/coil",
                at(10.0, 40.0),
                vec![Pin::new("A1", 0.0, -5.0), Pin::new("A2", 0.0, 5.0)],
                SymbolRole::Device {
                    device: k1,
                    main: true,
                },
            )?;
            let feed_n = tx.place_symbol(
                page2,
                "iec/potential",
                at(10.0, 70.0),
                vec![Pin::new("1", 0.0, 0.0)],
                SymbolRole::PotentialFeed { potential: n },
            )?;

            tx.connect(Endpoint::pin(feed_l, 0), Endpoint::pin(x1_1, 0))?;
            tx.connect(Endpoint::pin(x1_1, 1), Endpoint::pin(stop, 0))?;
            // Stop feeds both the start button and the self-hold contact.
            let split = tx.add_junction(page1, Point::new(10.0, 75.0))?;
            tx.connect(Endpoint::pin(stop, 1), split)?;
            tx.connect(split, Endpoint::pin(start, 0))?;
            tx.connect(split, Endpoint::pin(self_hold, 0))?;
            let join = tx.add_junction(page1, Point::new(10.0, 105.0))?;
            let w_start_coil = tx.connect(Endpoint::pin(start, 1), join)?;
            tx.connect(Endpoint::pin(self_hold, 1), join)?;
            tx.connect(join, Endpoint::pin(to_page2, 0))?;
            tx.connect(Endpoint::pin(from_page1, 0), Endpoint::pin(coil, 0))?;
            tx.connect(Endpoint::pin(coil, 1), Endpoint::pin(feed_n, 0))?;
            Ok(Starter {
                page1,
                page2,
                k1,
                coil,
                self_hold,
                stop,
                start,
                l,
                n,
                x1,
                x1_1,
                w_start_coil,
            })
        })
        .unwrap();
    s
}
mod connectivity_and_edits;
mod levels_and_validation;
mod pages_and_history;
mod parts_pages_marks;
mod potentials;
mod records_and_ids;
mod serialization_and_commands;
