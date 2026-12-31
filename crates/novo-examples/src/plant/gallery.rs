//! The plant gallery: one card per training plant, for a picker with a short description, the
//! signals the plant wires up, the faults it offers and how hard its program is to write.

use novo_scene3d::scene::Scene;

use super::demo::{DemoKind, FaultInfo, SignalRow};
use super::io::IoImage;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Difficulty {
    /// One or two outputs, no timing to get right.
    First,
    /// A sequence with sensors and timers.
    Sequence,
    /// Several things at once, analog values or a control loop.
    Process,
}

impl Difficulty {
    pub fn label(self) -> &'static str {
        match self {
            Difficulty::First => "First program",
            Difficulty::Sequence => "Sequence",
            Difficulty::Process => "Process",
        }
    }
}

/// One plant in the gallery.
pub struct PlantCard {
    pub kind: DemoKind,
    pub title: &'static str,
    pub summary: &'static str,
    pub difficulty: Difficulty,
    /// Every wired signal: name, address, and whether the PLC writes it.
    pub signals: Vec<SignalRow>,
    pub faults: Vec<FaultInfo>,
}

impl PlantCard {
    /// The 3D scene of the plant at rest, to draw the card's preview with the same renderer as the window.
    pub fn preview(&self) -> Scene {
        let demo = self.kind.build();
        let inputs = demo.operator_defaults();
        demo.scene(&inputs, &IoImage::default())
    }
}

/// The one-line description and difficulty of a plant, for the window and the picker.
pub fn describe(kind: DemoKind) -> (&'static str, Difficulty) {
    use Difficulty::*;
    match kind {
        DemoKind::SortingConveyor => (
            "A belt with a photo-eye: short products pass, long ones are pushed off at the diverter.",
            First,
        ),
        DemoKind::TankAndPump => (
            "A tank with a pump and level switches: keep the level between low and high.",
            First,
        ),
        DemoKind::SlidingDoor => (
            "A sliding door with a request button, end switches and a light barrier that must stop it closing on a person.",
            Sequence,
        ),
        DemoKind::PressStation => (
            "A press with end switches, a part sensor and a counter: place, press, release.",
            Sequence,
        ),
        DemoKind::OvenThermostat => (
            "An oven with a heater and a thermostat: on-off control with a hysteresis.",
            First,
        ),
        DemoKind::OvenPid => (
            "The same oven on an analog heater output: a PI controller follows the setpoint.",
            Process,
        ),
        DemoKind::BottleFiller => (
            "Bottles are held, filled to 500 mL by a valve and a flow meter, and released.",
            Sequence,
        ),
        DemoKind::PickPlace => (
            "Two pneumatic axes and a vacuum gripper move a part from the pick to the place station.",
            Sequence,
        ),
        DemoKind::CarPark => (
            "A boom barrier with loops: open for a ticket, close behind the car, never on it.",
            Sequence,
        ),
        DemoKind::Lift => (
            "A four-floor lift with doors and slow zones that goes to the nearest call and does not stop for the calls it passes.",
            Process,
        ),
        DemoKind::Mixer => (
            "A batch mixer: weigh two ingredients on a load cell, heat to the recipe temperature, drain.",
            Process,
        ),
        DemoKind::PackLine => (
            "Three stations load, seal and label cases, and check the order before they leave.",
            Sequence,
        ),
        DemoKind::Stacker => (
            "A stacker crane stores a pallet in a rack slot with two-speed drives and encoders.",
            Process,
        ),
        DemoKind::Heating => (
            "A boiler, a pump and a mixing valve: weather-compensated flow temperature and a safety limit.",
            Process,
        ),
        DemoKind::Palletiser => (
            "A servo gantry stacks boxes in a brick pattern, layer by layer, without crushing the lowest ones.",
            Process,
        ),
        DemoKind::Neutral => (
            "A batch of acid or alkaline waste water is dosed in pulses to pH 6..9 before it may be discharged; the pH curve is steep near 7.",
            Process,
        ),
        DemoKind::Robot => (
            "A servo arm with a vacuum gripper sorts plastic and metal parts from a belt into two bins; the position is an analog setpoint.",
            Process,
        ),
        DemoKind::Custom => (
            "A plant you describe with text blocks (cylinders, valves, tanks, lag and servo blocks, buttons, switches, lamps) bound to your addresses.",
            First,
        ),
    }
}

/// Every training plant as a card, in the order of the tabs.
pub fn gallery() -> Vec<PlantCard> {
    DemoKind::ALL
        .into_iter()
        .map(|kind| {
            let demo = kind.build();
            let inputs = demo.operator_defaults();
            let (summary, difficulty) = describe(kind);
            PlantCard {
                kind,
                title: kind.title(),
                summary,
                difficulty,
                signals: demo.signals(&inputs, &IoImage::default()),
                faults: demo.faults(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_plant_has_a_card_with_signals_and_a_preview() {
        let cards = gallery();
        assert_eq!(cards.len(), DemoKind::ALL.len());
        for c in &cards {
            assert!(!c.summary.is_empty(), "{}", c.title);
            assert!(!c.signals.is_empty(), "{} lists no signals", c.title);
            assert!(
                !c.preview().items.is_empty(),
                "{} has an empty scene",
                c.title
            );
        }
        let titles: std::collections::BTreeSet<_> = cards.iter().map(|c| c.title).collect();
        assert_eq!(titles.len(), cards.len(), "titles are unique");
    }

    #[test]
    fn the_planted_faults_start_cleared() {
        for c in gallery() {
            assert!(c.faults.iter().all(|f| !f.on), "{} starts faulty", c.title);
        }
    }

    #[test]
    fn a_planted_wire_break_changes_what_the_plc_reads() {
        let mut oven = DemoKind::OvenThermostat.build();
        assert_eq!(oven.faults().len(), 2);
        oven.set_fault("Probe wire broken", true);
        assert!(oven.faults()[0].on && !oven.faults()[1].on);
        oven.set_fault("Probe wire broken", false);
        assert!(oven.faults().iter().all(|f| !f.on));
        let mut tank = DemoKind::TankAndPump.build();
        tank.set_fault("Low level wire broken", true);
        tank.set_fault("Level transmitter wire broken", true);
        let on: Vec<_> = tank
            .faults()
            .into_iter()
            .filter(|f| f.on)
            .map(|f| f.name)
            .collect();
        assert_eq!(
            on,
            ["Low level wire broken", "Level transmitter wire broken"]
        );
        tank.set_fault("Low level wire broken", false);
        assert_eq!(tank.faults().iter().filter(|f| f.on).count(), 1);
    }

    #[test]
    fn every_listed_fault_can_be_planted_and_cleared_by_name() {
        for kind in DemoKind::ALL {
            let mut demo = kind.build();
            for f in demo.faults() {
                demo.set_fault(f.name, true);
                let now = demo.faults();
                assert!(
                    now.iter().any(|g| g.name == f.name && g.on),
                    "{}: {} did not switch on",
                    kind.title(),
                    f.name
                );
                demo.set_fault(f.name, false);
                assert!(
                    demo.faults().iter().all(|g| !g.on),
                    "{}: {} did not clear",
                    kind.title(),
                    f.name
                );
            }
        }
    }

    #[test]
    fn the_older_plants_list_faults_too() {
        for kind in [
            DemoKind::SlidingDoor,
            DemoKind::PressStation,
            DemoKind::OvenThermostat,
            DemoKind::OvenPid,
            DemoKind::TankAndPump,
            DemoKind::BottleFiller,
            DemoKind::CarPark,
            DemoKind::Lift,
        ] {
            assert!(!kind.build().faults().is_empty(), "{}", kind.title());
        }
    }
}
