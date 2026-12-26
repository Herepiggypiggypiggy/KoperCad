//! PC2-199: a wire past a break never shows as live, in a power, a control and a neutral wire.

use novo_core::{
    DeviceTag, Document, Endpoint, PageId, Pin, Placement, Point, PotentialKind, SymbolRole, Tx,
    WireId,
};
use novo_sim::Live;
use novo_sim::inject::Defect;

use super::super::{LiveView, lit_wires};

fn feed(tx: &mut Tx<'_>, page: PageId, x: f64, name: &str, kind: PotentialKind) -> Endpoint {
    let potential = tx.add_potential(name, kind).unwrap();
    let id = tx
        .place_symbol(
            page,
            "test/feed",
            Placement::at(Point::new(x, 0.0)),
            vec![Pin::new("1", 0.0, 0.0)],
            SymbolRole::PotentialFeed { potential },
        )
        .unwrap();
    Endpoint::pin(id, 0)
}

/// A two-pin device; `through` joins its pins, as a closed contact does.
fn part(tx: &mut Tx<'_>, page: PageId, x: f64, y: f64, tag: &str, through: bool) -> [Endpoint; 2] {
    let device = tx
        .add_device(DeviceTag::parse(tag).unwrap(), "test")
        .unwrap();
    let id = tx
        .place_symbol(
            page,
            "test/part",
            Placement::at(Point::new(x, y)),
            vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 8.0)],
            SymbolRole::Device { device, main: true },
        )
        .unwrap();
    if through {
        tx.update::<novo_core::SymbolInstance>(id, |s| s.pass_through = vec![vec![0, 1]])
            .unwrap();
    }
    [Endpoint::pin(id, 0), Endpoint::pin(id, 1)]
}

struct Plant {
    doc: Document,
    page: PageId,
    /// Supply contact to motor.
    power: WireId,
    /// Button contact to coil.
    control: WireId,
    /// Neutral terminal to the coil's return.
    neutral: WireId,
}

fn plant() -> Plant {
    let mut doc = Document::default();
    let ((page, power, control, neutral), _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let l1 = feed(tx, page, 0.0, "L1", PotentialKind::Line);
            let l2 = feed(tx, page, 40.0, "L2", PotentialKind::Line);
            let n = feed(tx, page, 80.0, "N", PotentialKind::Neutral);
            let contact = part(tx, page, 0.0, 20.0, "-Q1", true);
            let motor = part(tx, page, 0.0, 60.0, "-M1", false);
            let button = part(tx, page, 40.0, 20.0, "-S1", true);
            let coil = part(tx, page, 40.0, 60.0, "-K1", false);
            let strip = part(tx, page, 80.0, 20.0, "-X1", true);
            tx.connect(l1, contact[0])?;
            tx.connect(l2, button[0])?;
            tx.connect(n, strip[0])?;
            let power = tx.connect(contact[1], motor[0])?;
            let control = tx.connect(button[1], coil[0])?;
            let neutral = tx.connect(strip[1], coil[1])?;
            Ok((page, power, control, neutral))
        })
        .unwrap();
    Plant {
        doc,
        page,
        power,
        control,
        neutral,
    }
}

impl Plant {
    /// Whether each of the power, control and neutral wires shows as live with `defect` in.
    fn shown_live(&self, defect: Option<Defect>) -> [bool; 3] {
        let mut live = LiveView::default();
        let project = self.doc.project();
        for symbol in project.symbols().filter(|s| !s.pass_through.is_empty()) {
            live.flip(symbol.id, 0);
        }
        if let Some(defect) = defect {
            live.defects.inject(defect);
        }
        let solved = live.solved(project, 0.0);
        let wires = lit_wires(project, self.page, solved);
        [self.power, self.control, self.neutral].map(|id| {
            let wire = wires.iter().find(|w| w.id == id).unwrap();
            !matches!(wire.live, Live::Dead)
        })
    }
}

fn open_at(at: &str) -> Option<Defect> {
    Some(Defect::ConductorOpen { at: at.to_owned() })
}

#[test]
fn a_wire_past_a_break_at_the_supply_end_shows_dead() {
    let plant = plant();
    assert_eq!(plant.shown_live(None), [true, true, true]);
    assert_eq!(plant.shown_live(open_at("-Q1:2")), [false, true, true]);
    assert_eq!(plant.shown_live(open_at("-S1:2")), [true, false, true]);
    assert_eq!(plant.shown_live(open_at("-X1:2")), [true, true, false]);
}

#[test]
fn a_wire_broken_at_the_load_end_is_live_up_to_the_loose_end() {
    let plant = plant();
    assert_eq!(plant.shown_live(open_at("-M1:1")), [true, true, true]);
    assert_eq!(plant.shown_live(open_at("-K1:1")), [true, true, true]);
}

#[test]
fn a_wire_broken_somewhere_along_it_shows_dead() {
    let mut plant = plant();
    let power = plant.power;
    plant
        .doc
        .transact("Number", |tx| {
            tx.update::<novo_core::Wire>(power, |w| w.number = Some("7".to_owned()))
        })
        .unwrap();
    let broken = Some(Defect::WireBroken {
        number: "7".to_owned(),
    });
    assert_eq!(plant.shown_live(broken), [false, true, true]);
}
