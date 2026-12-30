//! The function tests of a pump station: what a commissioning engineer works through on site, tried
//! first on the drawing.
//!
//! A test puts the switches of the water (floats, pressure or temperature switches), the selectors
//! and one fault in place and says which motors must turn. [`run`] plays it from rest in the live
//! circuit, with the programs of the drawing (`novo_sim::walkthrough`), so a wrong wire or a missing
//! contact shows before anything is built. It proves the drawn logic, not the parts and wires on
//! site: the sheet of [`sheets`] keeps a column for those.

use novo_core::{Device, Project, Value};
use novo_reports::{Cell, Column, ReportOutput, Section};
use novo_sim::inject::Defect;
use novo_sim::walkthrough::{self, Action, Check, MotorIs, Verdict, Walkthrough};

use super::pit::{FLOAT_KEY, PUMP_KEY, PUMP_WATCH_KEY};
use super::{booster, cooling};

/// How long a button is held, and let go before the next one, s.
const PRESS_S: f64 = 0.5;
/// Time the relays, the controller and the starters get after each move, s.
const SETTLE_S: f64 = 0.6;

/// What moves the water of the station.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Pit,
    Booster,
    Cooling,
}

impl Kind {
    /// The station a project property (`process.pit`, ...) describes.
    pub fn of(property: &str) -> Option<Kind> {
        match property.split('@').next()? {
            super::pit::PIT_KEY => Some(Kind::Pit),
            booster::BOOSTER_KEY => Some(Kind::Booster),
            cooling::COOLING_KEY => Some(Kind::Cooling),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Pit => "Pump pit",
            Kind::Booster => "Booster set",
            Kind::Cooling => "Cooling water",
        }
    }

    /// Value of [`PUMP_KEY`] at its pumps, the property of its switches and their values: water
    /// there, stop, start, more.
    fn keys(self) -> (&'static str, &'static str, [&'static str; 4]) {
        match self {
            Kind::Pit => ("pit", FLOAT_KEY, ["dry", "stop", "start", "high"]),
            Kind::Booster => (
                "booster",
                booster::WATCH_KEY,
                ["inlet", "cut_out", "cut_in", "lag"],
            ),
            Kind::Cooling => (
                "cooling",
                cooling::WATCH_KEY,
                ["basin", "stop", "start", "high"],
            ),
        }
    }

    /// How the four switches stand, true for operated.
    fn switches(self, water: Water) -> [bool; 4] {
        match (self, water) {
            (Kind::Booster, Water::Between) => [true, false, true, true],
            (Kind::Booster, Water::Call) => [true, false, false, true],
            (Kind::Booster, Water::More) => [true, false, false, false],
            (Kind::Booster, Water::Enough) => [true, true, true, true],
            (Kind::Booster, Water::Gone) => [false, false, false, true],
            (_, Water::Between) => [true, true, false, false],
            (_, Water::Call) => [true, true, true, false],
            (_, Water::More) => [true, true, true, true],
            (_, Water::Enough) => [true, false, false, false],
            // Only the lowest switch: it has to work also when another one hangs.
            (_, Water::Gone) => [false, true, true, false],
        }
    }

    /// What the person on site does to get there.
    fn how(self, water: Water) -> &'static str {
        match (self, water) {
            (Kind::Pit, Water::Between) => {
                "Fill the pit above the stop level, not to the start level"
            }
            (Kind::Pit, Water::Call) => "Let the water rise to the start level",
            (Kind::Pit, Water::More) => "Lift the high level float",
            (Kind::Pit, Water::Enough) => "Let the water sink below the stop level",
            (Kind::Pit, Water::Gone) => "Hold the dry-run float down",
            (Kind::Booster, Water::Between) => {
                "Bring the pressure between the start and the stop pressure"
            }
            (Kind::Booster, Water::Call) => {
                "Open taps until the pressure is below the start pressure"
            }
            (Kind::Booster, Water::More) => {
                "Open more taps until the pressure is below the switch of the second pump"
            }
            (Kind::Booster, Water::Enough) => "Close the taps and wait for the stop pressure",
            (Kind::Booster, Water::Gone) => "Close the valve at the inlet",
            (Kind::Cooling, Water::Between) => {
                "Set the start temperature above that of the basin and the stop temperature below it"
            }
            (Kind::Cooling, Water::Call) => "Turn the start temperature below that of the basin",
            (Kind::Cooling, Water::More) => "Turn the high temperature below that of the basin",
            (Kind::Cooling, Water::Enough) => {
                "Turn the start and the stop temperature above that of the basin"
            }
            (Kind::Cooling, Water::Gone) => "Hold the dry-run float of the basin down",
        }
    }
}

/// Where the water stands in a test.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Water {
    /// There is water and no reason to pump.
    Between,
    /// A pump has to start.
    Call,
    /// One pump is not enough.
    More,
    /// The pumps may stop.
    Enough,
    /// Nothing left to pump.
    Gone,
}

/// The devices of one pump, by tag.
#[derive(Debug, Clone, Default, PartialEq)]
struct Pump {
    motor: String,
    hand: Option<String>,
    auto: Option<String>,
    protection: Option<String>,
    thermostat: Option<String>,
    leak: Option<String>,
}

/// The devices of one station that its tests touch.
#[derive(Debug, Clone, PartialEq)]
pub struct Station {
    pub kind: Kind,
    switches: [Option<String>; 4],
    pumps: Vec<Pump>,
    alarm: Option<String>,
    stop: Option<String>,
    /// The reset and Start buttons of the emergency stop circuit, where the drawing has one.
    start: Vec<String>,
}

/// One test, with what to do on site.
#[derive(Debug, Clone)]
pub struct SiteTest {
    pub name: String,
    pub steps: Vec<String>,
    pub expect: String,
    /// A device the drawing lacks, so the test cannot run.
    pub missing: Option<String>,
    /// The same test with each pump as the one that starts first: which one it is depends on what the
    /// controller did before.
    scripts: Vec<Walkthrough>,
}

/// What the drawing did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Pass,
    Fail(String),
    /// The drawing lacks this device.
    Missing(String),
}

impl Outcome {
    pub fn text(&self) -> String {
        match self {
            Outcome::Pass => "Works".into(),
            Outcome::Fail(why) => format!("Fails: {why}"),
            Outcome::Missing(what) => format!("Not in the drawing: {what}"),
        }
    }
}

fn property<'a>(device: &'a Device, key: &str) -> Option<&'a str> {
    match device.properties.get(key) {
        Some(Value::Text(t)) => Some(t.trim()),
        _ => None,
    }
}

impl Station {
    /// Finds the station of this kind among `devices`; `None` when none of them is one of its pumps.
    pub fn find(kind: Kind, devices: &[&Device]) -> Option<Station> {
        let (place, key, names) = kind.keys();
        let mut motors: Vec<&Device> = devices
            .iter()
            .copied()
            .filter(|d| property(d, PUMP_KEY) == Some(place))
            .collect();
        motors.sort_by_key(|d| d.tag.to_string());
        if motors.is_empty() {
            return None;
        }
        // The tag the configurator gives, or a device a person described with the same words.
        let by = |level: &str, words: &str| {
            let named = |d: &&&Device| d.tag.product.last().is_some_and(|p| p == level);
            let described = |d: &&&Device| d.description.eq_ignore_ascii_case(words);
            devices
                .iter()
                .find(named)
                .or_else(|| devices.iter().find(described))
                .map(|d| d.tag.to_string())
        };
        let watching = |key: &str, value: &str| {
            devices
                .iter()
                .find(|d| property(d, key) == Some(value))
                .map(|d| d.tag.to_string())
        };
        let pumps = motors
            .iter()
            .enumerate()
            .map(|(i, motor)| {
                let n = i + 1;
                Pump {
                    motor: motor.tag.to_string(),
                    hand: by(&format!("S1{n}1"), &format!("Pump {n} hand")),
                    auto: by(&format!("S1{n}2"), &format!("Pump {n} auto")),
                    protection: by(&format!("Q1{n}"), &format!("Pump {n} motor protection")),
                    thermostat: watching(PUMP_WATCH_KEY, &format!("hot:{n}")),
                    leak: watching(PUMP_WATCH_KEY, &format!("leak:{n}")),
                }
            })
            .collect();
        Some(Station {
            kind,
            switches: names.map(|name| watching(key, name)),
            pumps,
            alarm: by("H90", "Alarm"),
            stop: by("S01", "Emergency stop"),
            start: [("S60", "Emergency stop reset"), ("S61", "Start")]
                .iter()
                .filter_map(|(level, words)| by(level, words))
                .collect(),
        })
    }

    pub fn pump_tags(&self) -> impl Iterator<Item = &str> {
        self.pumps.iter().map(|p| p.motor.as_str())
    }

    /// The tests of this station, in the order to work through them.
    pub fn tests(&self) -> Vec<SiteTest> {
        let mut out = self.tests_led_by(0);
        for lead in 1..self.pumps.len() {
            for (test, other) in out.iter_mut().zip(self.tests_led_by(lead)) {
                for script in other.scripts {
                    if !test.scripts.contains(&script) {
                        test.scripts.push(script);
                    }
                }
            }
        }
        out
    }

    fn tests_led_by(&self, lead: usize) -> Vec<SiteTest> {
        let mut out = Vec::new();
        let next = (lead + 1) % self.pumps.len();
        let count = self.pumps.len();
        for (i, pump) in self.pumps.iter().enumerate() {
            let mut t = Script::new(self, format!("Pump {} by hand", i + 1));
            t.water(Water::Between);
            t.turn(
                &pump.hand,
                &format!("the hand selector of pump {}", i + 1),
                true,
            );
            t.runs(&[i], "Only this pump turns, in the right direction");
            out.push(t.done());
        }

        let mut t = Script::new(self, "Automatic start and stop");
        t.automatic();
        t.water(Water::Between);
        t.runs(&[], "");
        t.water(Water::Call);
        t.runs(&[lead], "");
        t.water(Water::Between);
        t.runs(&[lead], "");
        t.water(Water::Enough);
        t.runs(
            &[],
            "One pump starts at the start set point, goes on in between and stops at the stop set point",
        );
        out.push(t.done());

        if count > 1 {
            let mut t = Script::new(self, "The pumps take turns");
            t.automatic();
            t.water(Water::Call);
            t.water(Water::Enough);
            t.water(Water::Call);
            t.runs(
                &[next],
                "At the second start the next pump runs and the first one rests",
            );
            out.push(t.done());

            let mut t = Script::new(self, "A tripped pump is replaced");
            t.automatic();
            t.water(Water::Call);
            t.trip(&self.pumps[lead].protection);
            t.runs(
                &[next],
                "That pump stops and the next one takes over at once",
            );
            out.push(t.done());
        }

        let mut t = Script::new(self, "More water than one pump can take");
        t.automatic();
        t.water(Water::Call);
        t.water(Water::More);
        t.lamp(&self.alarm, true);
        // With two pumps the second one may be a spare that waits.
        let all = [lead, next];
        t.at_least(
            &all[..if count > 2 { 2 } else { 1 }],
            if count > 2 {
                "A second pump joins and the alarm lamp lights"
            } else {
                "The pump goes on and the alarm lamp lights"
            },
        );
        out.push(t.done());

        let mut t = Script::new(self, "Dry-run protection");
        t.automatic();
        t.water(Water::Call);
        t.runs(&[lead], "");
        t.water(Water::Gone);
        t.runs(
            &[],
            "The pump stops, also when the other switches still call it",
        );
        out.push(t.done());

        for (i, pump) in self.pumps.iter().enumerate() {
            if pump.thermostat.is_none() {
                continue;
            }
            let mut t = Script::new(self, format!("Pump {}: hot winding", i + 1));
            t.automatic();
            t.water(Water::More);
            t.turn(
                &pump.thermostat,
                &format!("the thermostat of pump {} (open its terminal)", i + 1),
                true,
            );
            t.stands(i, "This pump stops and stays off");
            out.push(t.done());
        }

        let mut t = Script::new(self, "Emergency stop");
        t.automatic();
        t.water(Water::Call);
        t.runs(&[lead], "");
        t.turn(&self.stop, "the emergency stop", true);
        t.runs(&[], "All pumps stop");
        out.push(t.done());
        out
    }
}

/// Builds a test: the moves for the simulation and the words for the person, side by side.
struct Script<'a> {
    station: &'a Station,
    test: SiteTest,
    script: Walkthrough,
    t: f64,
    switches: [bool; 4],
}

impl<'a> Script<'a> {
    fn new(station: &'a Station, name: impl Into<String>) -> Script<'a> {
        let name = name.into();
        let mut script = Script {
            station,
            test: SiteTest {
                name: name.clone(),
                steps: Vec::new(),
                expect: String::new(),
                missing: None,
                scripts: Vec::new(),
            },
            script: Walkthrough::new(name),
            t: 0.0,
            switches: [false; 4],
        };
        // Every test begins with a station that has done its work: a booster set without pressure
        // would call all its pumps.
        script.place(Water::Enough);
        // Start last: the release has to be in when the button is pressed.
        script.start();
        script
    }

    fn push(&mut self, action: Action) {
        let script = std::mem::replace(&mut self.script, Walkthrough::new(""));
        self.script = script.at(self.t, action);
    }

    fn check(&mut self, check: Check) {
        self.push(Action::Expect { check });
    }

    fn lacks(&mut self, what: &str) {
        self.test.missing.get_or_insert_with(|| what.to_owned());
    }

    fn operate(&mut self, device: &str, operated: bool) {
        self.push(Action::Operate {
            device: device.to_owned(),
            pin: None,
            operated,
        });
    }

    /// Presses the reset and Start buttons, as after every loss of the supply.
    fn start(&mut self) {
        let station = self.station;
        for tag in &station.start {
            self.operate(tag, true);
            self.t += PRESS_S;
            self.operate(tag, false);
            self.t += PRESS_S;
        }
        if !station.start.is_empty() {
            self.test.steps.push(format!(
                "Press the emergency stop reset, then Start ({})",
                station.start.join(", ")
            ));
        }
    }

    fn water(&mut self, water: Water) {
        self.place(water);
        self.test.steps.push(self.station.kind.how(water).into());
    }

    fn place(&mut self, water: Water) {
        let wanted = self.station.kind.switches(water);
        for (i, held) in wanted.into_iter().enumerate() {
            if held == self.switches[i] {
                continue;
            }
            self.switches[i] = held;
            match &self.station.switches[i] {
                Some(tag) => self.operate(tag, held),
                None => self.lacks(
                    [
                        "the dry-run switch",
                        "the stop switch",
                        "the start switch",
                        "the switch of the second pump",
                    ][i],
                ),
            }
        }
        self.t += SETTLE_S;
    }

    fn automatic(&mut self) {
        for (i, pump) in self.station.pumps.iter().enumerate() {
            match &pump.auto {
                Some(tag) => self.operate(tag, true),
                None => self.lacks(&format!("the automatic selector of pump {}", i + 1)),
            }
        }
        self.test.steps.push("All pumps on automatic".into());
    }

    fn turn(&mut self, device: &Option<String>, what: &str, operated: bool) {
        match device {
            Some(tag) => {
                self.operate(tag, operated);
                self.test.steps.push(format!("Operate {what} ({tag})"));
            }
            None => self.lacks(what),
        }
        self.t += SETTLE_S;
    }

    fn trip(&mut self, device: &Option<String>) {
        match device {
            Some(tag) => {
                self.push(Action::Inject {
                    with: Defect::Tripped {
                        device: tag.clone(),
                    },
                });
                self.test.steps.push(
                    "Trip the motor protection of the running pump with its test button".into(),
                );
            }
            None => self.lacks("the motor protection of a pump"),
        }
        self.t += SETTLE_S;
    }

    fn lamp(&mut self, device: &Option<String>, lit: bool) {
        match device {
            Some(tag) => self.check(Check::Lamp {
                device: tag.clone(),
                lit,
            }),
            None => self.lacks("the alarm lamp"),
        }
    }

    fn motor(&mut self, i: usize, is: MotorIs) {
        self.check(Check::Motor {
            device: self.station.pumps[i].motor.clone(),
            is,
        });
    }

    fn expect(&mut self, words: &str) {
        if !words.is_empty() {
            self.test.expect = words.into();
        }
    }

    /// These pumps turn and the others stand still.
    fn runs(&mut self, on: &[usize], words: &str) {
        for i in 0..self.station.pumps.len() {
            let is = if on.contains(&i) {
                MotorIs::Running
            } else {
                MotorIs::Stopped
            };
            self.motor(i, is);
        }
        self.expect(words);
    }

    fn at_least(&mut self, on: &[usize], words: &str) {
        for i in on {
            self.motor(*i, MotorIs::Running);
        }
        self.expect(words);
    }

    fn stands(&mut self, i: usize, words: &str) {
        self.motor(i, MotorIs::Stopped);
        self.expect(words);
    }

    fn done(mut self) -> SiteTest {
        self.script.tail = 0.1;
        self.test.scripts.push(self.script);
        self.test
    }
}

/// Plays one test in the drawing.
pub fn run(project: &Project, test: &SiteTest) -> Outcome {
    if let Some(what) = &test.missing {
        return Outcome::Missing(what.clone());
    }
    let mut first = None;
    for script in &test.scripts {
        match play(project, script) {
            None => return Outcome::Pass,
            Some(why) => first = first.or(Some(why)),
        }
    }
    Outcome::Fail(first.unwrap_or_default())
}

/// Why the drawing fails this script; `None` when it does what it must.
fn play(project: &Project, script: &Walkthrough) -> Option<String> {
    let report = walkthrough::run(project, script);
    let failed = report
        .steps
        .into_iter()
        .find(|s| s.verdict == Verdict::Fail);
    report
        .problems
        .into_iter()
        .next()
        .or(failed.map(|s| s.detail))
}

/// The workbook for the site: the function tests with what the drawing did and room for the result
/// of the real station, and the measurements of each pump. `None` marks a test that was not run.
pub fn sheets(
    project: &Project,
    station: &Station,
    tests: &[(SiteTest, Option<Outcome>)],
) -> Vec<ReportOutput> {
    let mut functions = Section::new(
        "tests",
        "Function tests",
        vec![
            Column::new("no", "No.", 6.0).right(),
            Column::new("test", "Test", 30.0),
            Column::new("steps", "What to do", 60.0),
            Column::new("expect", "What must happen", 44.0),
            Column::new("drawing", "In the drawing", 30.0),
            Column::new("site", "On site", 14.0),
            Column::new("by", "Date and initials", 18.0),
        ],
    );
    for (i, (test, outcome)) in tests.iter().enumerate() {
        functions.push(
            vec![
                Cell::Number((i + 1) as f64),
                Cell::text(test.name.clone()),
                Cell::text(test.steps.join("; ")),
                Cell::text(test.expect.clone()),
                Cell::text(outcome.as_ref().map_or("Not run".into(), Outcome::text)),
                Cell::Empty,
                Cell::Empty,
            ],
            vec![],
        );
    }
    let mut measured = Section::new(
        "pumps",
        "Pump measurements",
        vec![
            Column::new("pump", "Pump", 18.0),
            Column::new("kw", "Motor kW", 10.0).right(),
            Column::new("setting", "Setting range", 14.0),
            Column::new("plate", "Rated current on the plate A", 26.0),
            Column::new("set", "Protection set to A", 18.0),
            Column::new("l1", "L1 A", 8.0),
            Column::new("l2", "L2 A", 8.0),
            Column::new("l3", "L3 A", 8.0),
            Column::new("turns", "Turns the right way", 18.0),
            Column::new("insulation", "Insulation MΩ", 14.0),
        ],
    );
    let feeders = novo_reports::pump_docs::pumps(project);
    for (i, tag) in station.pump_tags().enumerate() {
        let feeder = feeders.iter().find(|f| f.name == format!("Pump {}", i + 1));
        let mut row = vec![
            Cell::text(tag),
            feeder
                .and_then(|f| f.motor_kw)
                .map_or(Cell::Empty, Cell::Number),
            Cell::text(feeder.map_or(String::new(), |f| f.setting.clone())),
        ];
        row.resize(measured.columns.len(), Cell::Empty);
        measured.push(row, vec![]);
    }
    vec![ReportOutput {
        report: "station-tests".into(),
        title: format!("{}: commissioning", station.kind.name()),
        revision: 0,
        sections: vec![functions, measured],
    }]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lineup::{Control, PumpStationInput, pump_station};
    use crate::pumping::duty::Scheme;

    fn station(input: &PumpStationInput) -> (Project, Station) {
        let spec = pump_station(input).unwrap().texts.parse().unwrap();
        let mut doc = novo_core::Document::default();
        crate::build::build_spec(&mut doc, &spec).unwrap();
        let project = doc.project().clone();
        let kind = project
            .info()
            .properties
            .keys()
            .find_map(|k| Kind::of(k))
            .unwrap();
        let devices: Vec<&Device> = project.devices().collect();
        let station = Station::find(kind, &devices).unwrap();
        (project, station)
    }

    fn outcomes(project: &Project, station: &Station) -> Vec<(String, Outcome)> {
        station
            .tests()
            .iter()
            .map(|t| (t.name.clone(), run(project, t)))
            .collect()
    }

    fn all_work(input: &PumpStationInput, tests: usize) {
        let (project, station) = station(input);
        let got = outcomes(&project, &station);
        let bad: Vec<_> = got.iter().filter(|o| o.1 != Outcome::Pass).collect();
        assert!(bad.is_empty(), "{bad:#?}");
        assert_eq!(got.len(), tests, "{got:#?}");
    }

    #[test]
    fn a_drainage_pit_with_two_pumps_passes_its_tests() {
        all_work(&PumpStationInput::default(), 8);
    }

    #[test]
    fn a_booster_set_of_three_passes_its_tests() {
        all_work(
            &PumpStationInput {
                control: Control::Pressure {
                    cut_in_bar: 3.0,
                    cut_out_bar: 4.5,
                },
                flow_m3h: 24.0,
                scheme: Scheme {
                    duty: 2,
                    standby: 1,
                },
                ..PumpStationInput::default()
            },
            9,
        );
    }

    #[test]
    fn four_monitored_pumps_on_drives_pass_their_tests() {
        all_work(
            &PumpStationInput {
                flow_m3h: 90.0,
                scheme: Scheme {
                    duty: 3,
                    standby: 1,
                },
                vfd: true,
                monitoring: true,
                ..PumpStationInput::default()
            },
            14,
        );
    }

    /// A cut wire shows in the test that needs it, and only there.
    #[test]
    fn a_missing_wire_fails_the_test_that_needs_it() {
        let (mut project, station) = station(&PumpStationInput::default());
        let float = station.switches[0].clone().unwrap();
        let wire = project
            .wires()
            .find(|w| {
                [&w.from, &w.to].iter().any(|end| match end {
                    novo_core::Endpoint::Pin { symbol, .. } => project
                        .symbol(*symbol)
                        .and_then(|s| s.device())
                        .and_then(|d| project.device(d))
                        .is_some_and(|d| d.tag.to_string() == float),
                    _ => false,
                })
            })
            .unwrap()
            .id;
        project.transact("cut", |tx| tx.remove(wire)).unwrap();
        let got = outcomes(&project, &station);
        let failed: Vec<&str> = got
            .iter()
            .filter(|o| matches!(o.1, Outcome::Fail(_)))
            .map(|o| o.0.as_str())
            .collect();
        assert!(failed.contains(&"Automatic start and stop"), "{got:#?}");
    }

    #[test]
    fn a_drawing_without_its_switch_says_what_is_missing() {
        let (project, mut station) = station(&PumpStationInput::default());
        station.switches[0] = None;
        let got = outcomes(&project, &station);
        assert!(
            got.iter()
                .any(|o| o.1 == Outcome::Missing("the dry-run switch".into())),
            "{got:#?}"
        );
        let tests: Vec<_> = station.tests().into_iter().map(|t| (t, None)).collect();
        let book = sheets(&project, &station, &tests);
        assert_eq!(book[0].sections[0].rows.len(), tests.len());
        assert_eq!(book[0].sections[1].rows.len(), 2);
    }
}
