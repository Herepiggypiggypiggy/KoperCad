//! The instrument list: every field instrument with its tag, service, range, signal and part, from
//! which the list pages, one data sheet per instrument and the loop diagrams are generated.
//!
//! A figure with no maker data sheet link is an estimate, and the data sheet says so.

use super::draw::channels;
use super::hart;
use super::{
    AnalogProject, Calibration, Chain, Level, LoopResult, LoopSpec, Scaling, SetpointRange, Setup,
    Signal, TextPage, Wiring, chain, evaluate,
};
use crate::lineup::LineupError;

/// What an instrument measures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Measured {
    Pressure,
    Temperature,
    Level,
    Flow,
    Position,
    Analysis,
    Other,
}

impl Measured {
    pub fn words(self) -> &'static str {
        match self {
            Measured::Pressure => "pressure",
            Measured::Temperature => "temperature",
            Measured::Level => "level",
            Measured::Flow => "flow",
            Measured::Position => "position",
            Measured::Analysis => "analysis",
            Measured::Other => "other",
        }
    }

    /// The word the wizard uses.
    pub fn from_word(word: &str) -> Option<Measured> {
        [
            Measured::Pressure,
            Measured::Temperature,
            Measured::Level,
            Measured::Flow,
            Measured::Position,
            Measured::Analysis,
            Measured::Other,
        ]
        .into_iter()
        .find(|m| m.words() == word)
    }
}

/// One field instrument.
#[derive(Debug, Clone, PartialEq)]
pub struct Instrument {
    /// The plant's own tag, such as `TT101`.
    pub tag: String,
    /// What it is for, such as `Tank 1 outlet`.
    pub service: String,
    pub measured: Measured,
    /// Signal, wiring, cable and range. The name is set from the tag and service.
    pub spec: LoopSpec,
    pub maker: String,
    pub model: String,
    /// Link to the maker's data sheet, or empty.
    pub source: String,
    /// Accuracy in percent of span, from the data sheet; `None` takes the planning figure.
    pub accuracy_pct: Option<f64>,
    /// Lowest terminal voltage from the data sheet; `None` takes the planning figure.
    pub tx_min_v: Option<f64>,
    /// The transmitter also talks HART.
    pub hart: bool,
    /// Sensor limits, program scaling and alarms, as far as they are known.
    pub scaling: Scaling,
}

impl Instrument {
    fn name(&self) -> String {
        format!("{} {}", self.tag, self.service).trim().to_owned()
    }

    fn loop_spec(&self) -> LoopSpec {
        LoopSpec {
            name: self.name(),
            ..self.spec.clone()
        }
    }

    /// The setup this instrument's loop is worked with.
    pub(super) fn setup(&self, shared: &Setup) -> Setup {
        Setup {
            tx_min_v: self.tx_min_v.unwrap_or(shared.tx_min_v),
            tx_accuracy_pct: self.accuracy_pct.unwrap_or(shared.tx_accuracy_pct),
            ..shared.clone()
        }
    }

    /// The signal as a data sheet writes it.
    pub fn signal_words(&self) -> String {
        match self.spec.signal {
            Signal::Current => format!("4-20 mA, {}", self.spec.wiring.words()),
            Signal::Voltage => format!("0-10 V, {}", self.spec.wiring.words()),
            Signal::Rtd(r) => format!("{}, {}", r.name(), self.spec.wiring.words()),
            Signal::Thermocouple(t) => format!("thermocouple {}", t.name()),
        }
    }

    /// The signal chain to the program's value; `None` for a temperature sensor.
    pub fn chain(&self, setup: &Setup) -> Option<Chain> {
        chain(
            self.spec.signal,
            setup.card,
            (self.spec.low, self.spec.high),
            &self.spec.unit,
            &self.scaling,
        )
    }

    /// The calibration of this instrument, with its accuracy as tolerance.
    pub fn calibration(&self, setup: &Setup) -> Calibration {
        Calibration {
            tag: self.tag.clone(),
            signal: self.spec.signal,
            low: self.spec.low,
            high: self.spec.high,
            unit: self.spec.unit.clone(),
            tolerance_pct: self.accuracy_pct.unwrap_or(setup.tx_accuracy_pct).max(0.01),
        }
    }

    fn range(&self) -> String {
        format!("{} to {} {}", self.spec.low, self.spec.high, self.spec.unit)
    }
}

/// Every instrument of a plant.
#[derive(Debug, Clone, PartialEq)]
pub struct InstrumentList {
    pub name: String,
    pub plant: String,
    pub short_circuit_ka: f64,
    pub setup: Setup,
    pub instruments: Vec<Instrument>,
}

impl Default for InstrumentList {
    fn default() -> Self {
        InstrumentList {
            name: "Instrumentation".into(),
            plant: "=ANA".into(),
            short_circuit_ka: 10.0,
            setup: Setup::default(),
            instruments: Vec::new(),
        }
    }
}

/// Text rows on one page before the next one starts.
pub(super) const ROWS: usize = 28;
/// Characters a data sheet value line holds.
const WIDTH: usize = 90;

/// `text` cut into lines of at most `WIDTH` characters, at a space where there is one.
fn wrap(text: &str) -> Vec<String> {
    let mut left: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    while left.len() > WIDTH {
        let cut = left[..WIDTH]
            .iter()
            .rposition(|c| *c == ' ')
            .map_or(WIDTH, |i| i + 1);
        out.push(left[..cut].iter().collect::<String>().trim_end().to_owned());
        left.drain(..cut);
    }
    out.push(left.into_iter().collect());
    out
}

impl InstrumentList {
    pub(super) fn setup_for(&self, i: &Instrument) -> Setup {
        i.setup(&self.setup)
    }

    fn check_list(&self) -> Result<(), LineupError> {
        if self.instruments.is_empty() {
            return Err(LineupError("add at least one instrument".into()));
        }
        let mut seen: Vec<&str> = Vec::new();
        for i in &self.instruments {
            let tag = i.tag.trim();
            if tag.is_empty() {
                return Err(LineupError("every instrument needs a tag".into()));
            }
            if seen.contains(&tag) {
                return Err(LineupError(format!("the tag {tag} is used twice")));
            }
            seen.push(tag);
            if !i.source.is_empty() && !i.source.starts_with("https://") {
                return Err(LineupError(format!(
                    "{tag}: the data sheet link starts with https://"
                )));
            }
            if i.hart && i.spec.signal != Signal::Current {
                return Err(LineupError(format!(
                    "{tag}: HART rides on a 4-20 mA signal"
                )));
            }
            if i.accuracy_pct.is_some_and(|a| !(0.0..=20.0).contains(&a)) {
                return Err(LineupError(format!("{tag}: accuracy is 0 to 20 %")));
            }
            if i.tx_min_v.is_some_and(|v| !(1.0..=30.0).contains(&v)) {
                return Err(LineupError(format!(
                    "{tag}: the minimum voltage is 1 to 30 V"
                )));
            }
        }
        Ok(())
    }

    /// The loop budget of every instrument, each with its own data sheet figures.
    pub fn check(&self) -> Result<Vec<LoopResult>, LineupError> {
        self.check_list()?;
        self.instruments
            .iter()
            .map(|i| {
                let (spec, setup) = (i.loop_spec(), i.setup(&self.setup));
                let mut r = evaluate(&spec, &setup)?;
                if i.hart {
                    hart::check(&spec, &setup, &mut r);
                }
                Ok(r)
            })
            .collect()
    }

    /// Where each instrument lands: card tag, channel and loop page number.
    fn places(&self, sheets: usize) -> Vec<(String, usize, usize)> {
        let loops: Vec<LoopSpec> = self.instruments.iter().map(Instrument::loop_spec).collect();
        channels(&loops, self.setup.card.data().channels)
            .into_iter()
            .enumerate()
            // Sheets, then the supply pages and the card supplies, then two loops a page.
            .map(|(n, (card, ch))| {
                (
                    format!("{}+CAB-A{}", self.plant, card + 2),
                    ch,
                    sheets + 3 + n / 2 + 1,
                )
            })
            .collect()
    }

    fn sheet_count(&self) -> usize {
        let chains = self
            .instruments
            .iter()
            .filter(|i| i.chain(&self.setup).is_some())
            .count();
        self.instruments.len().div_ceil(ROWS)
            + 2 * self.instruments.len()
            + chains
            + self.supply_page_count()
    }

    fn scaling_pages(&self) -> Vec<TextPage> {
        const COLUMNS: [(f64, &str); 5] = [
            (30.0, "% of range"),
            (80.0, "Process value"),
            (140.0, "Signal"),
            (190.0, "Raw value"),
            (240.0, "Program reads"),
        ];
        self.instruments
            .iter()
            .filter_map(|i| Some((i, i.chain(&self.setup)?)))
            .map(|(i, c)| {
                let unit = &i.spec.unit;
                let volts = i.spec.signal == Signal::Voltage;
                let mut texts: Vec<(f64, f64, String)> = vec![(
                    30.0,
                    24.0,
                    format!("{} {}: range {}", i.tag, i.service, i.range()),
                )];
                texts.extend(COLUMNS.iter().map(|(x, h)| (*x, 36.0, (*h).to_owned())));
                let mut y = 46.0;
                for p in &c.points {
                    let cells = [
                        format!("{:.0}", p.percent),
                        format!("{:.3} {unit}", p.value),
                        format!("{:.2} {}", p.signal, if volts { "V" } else { "mA" }),
                        p.counts.to_string(),
                        format!("{:.3} {unit}", p.reads),
                    ];
                    texts.extend(COLUMNS.iter().zip(cells).map(|((x, _), t)| (*x, y, t)));
                    y += 7.0;
                }
                y += 7.0;
                let notes = c.lines.iter().cloned().chain(
                    c.checks
                        .iter()
                        .map(|(l, t)| format!("[{}] {t}", verdict(*l))),
                );
                for note in notes {
                    for line in wrap(note.as_str()) {
                        texts.push((30.0, y, line));
                        y += 7.0;
                    }
                }
                TextPage {
                    title: format!("Scaling {}", i.tag),
                    texts,
                }
            })
            .collect()
    }

    fn list_pages(&self) -> Vec<TextPage> {
        const COLUMNS: [(f64, &str); 7] = [
            (20.0, "Tag"),
            (44.0, "Service"),
            (112.0, "Measures"),
            (140.0, "Range"),
            (184.0, "Signal"),
            (230.0, "Card and channel"),
            (282.0, "Field device, page"),
        ];
        let places = self.places(self.sheet_count());
        let rows: Vec<(usize, &Instrument)> = self.instruments.iter().enumerate().collect();
        rows.chunks(ROWS)
            .enumerate()
            .map(|(p, chunk)| {
                let mut texts: Vec<(f64, f64, String)> = COLUMNS
                    .iter()
                    .map(|(x, h)| (*x, 24.0, (*h).to_owned()))
                    .collect();
                for (row, (n, i)) in chunk.iter().enumerate() {
                    let y = 34.0 + 7.0 * row as f64;
                    let (card, ch, page) = &places[*n];
                    let cells = [
                        i.tag.clone(),
                        i.service.chars().take(34).collect(),
                        i.measured.words().to_owned(),
                        i.range(),
                        i.signal_words(),
                        format!("{card} AI {ch}"),
                        format!("{}+FLD-B{}, {page}", self.plant, n + 1),
                    ];
                    for ((x, _), cell) in COLUMNS.iter().zip(cells) {
                        texts.push((*x, y, cell));
                    }
                }
                TextPage {
                    title: format!("Instrument list {}", p + 1),
                    texts,
                }
            })
            .collect()
    }

    fn data_sheets(&self, results: &[LoopResult]) -> Vec<TextPage> {
        let places = self.places(self.sheet_count());
        self.instruments
            .iter()
            .zip(results)
            .enumerate()
            .map(|(n, (i, r))| {
                let (card, ch, page) = &places[n];
                let part = match (i.maker.trim(), i.model.trim()) {
                    ("", "") => "not chosen".to_owned(),
                    (maker, model) => format!("{maker} {model}").trim().to_owned(),
                };
                let from = if i.source.is_empty() {
                    "none: every instrument figure is an estimate".to_owned()
                } else {
                    i.source.clone()
                };
                let s = i.setup(&self.setup);
                let figure = |given: Option<f64>, used: f64, unit: &str| match given {
                    Some(_) if !i.source.is_empty() => format!("{used} {unit} (data sheet)"),
                    Some(_) => format!("{used} {unit} (entered, no data sheet link)"),
                    None => format!("{used} {unit} (estimate)"),
                };
                let mut rows: Vec<(&str, String)> = vec![
                    ("Tag", i.tag.clone()),
                    ("Service", i.service.clone()),
                    ("Measures", i.measured.words().to_owned()),
                    ("Range", i.range()),
                    ("Signal", i.signal_words()),
                    ("HART", if i.hart { "yes" } else { "no" }.to_owned()),
                    ("Part", part),
                    ("Data sheet", from),
                    (
                        "Accuracy of span",
                        figure(i.accuracy_pct, s.tx_accuracy_pct, "%"),
                    ),
                    (
                        "Lowest terminal voltage",
                        figure(i.tx_min_v, s.tx_min_v, "V"),
                    ),
                    (
                        "Cable",
                        format!(
                            "{}-W{}, {} m of {} mm2, screened",
                            self.plant,
                            n + 1,
                            i.spec.length_m,
                            i.spec.mm2
                        ),
                    ),
                    ("Input", format!("{card} AI {ch}")),
                    ("Loop diagram", format!("page {page}")),
                    ("Loop check", verdict(r.worst()).to_owned()),
                ];
                if matches!(i.spec.signal, Signal::Rtd(_) | Signal::Thermocouple(_)) {
                    rows.retain(|row| row.0 != "Lowest terminal voltage");
                }
                for line in &r.lines {
                    rows.push(("", line.clone()));
                }
                for (level, text) in &r.checks {
                    rows.push(("", format!("[{}] {text}", verdict(*level))));
                }
                let mut texts = Vec::new();
                let mut y = 24.0;
                for (label, value) in rows {
                    for (k, line) in wrap(&value).into_iter().enumerate() {
                        if k == 0 && !label.is_empty() {
                            texts.push((30.0, y, label.to_owned()));
                        }
                        texts.push((90.0, y, line));
                        y += 7.0;
                    }
                }
                TextPage {
                    title: format!("Data sheet {}", i.tag),
                    texts,
                }
            })
            .collect()
    }

    /// A blank calibration sheet: the five points with their limits and room for the readings.
    fn calibration_sheet(&self, i: &Instrument) -> Result<TextPage, LineupError> {
        const COLUMNS: [(f64, &str); 7] = [
            (20.0, "%"),
            (34.0, "Apply"),
            (80.0, "Expect"),
            (126.0, "Limits"),
            (196.0, "As found up"),
            (240.0, "As found down"),
            (290.0, "As left"),
        ];
        let c = i.calibration(&self.setup);
        let out = c.output_unit().to_owned();
        let mut texts: Vec<(f64, f64, String)> = vec![(
            20.0,
            24.0,
            format!(
                "{} {}: range {}, tolerance {} % of span",
                i.tag,
                i.service,
                i.range(),
                c.tolerance_pct
            ),
        )];
        texts.extend(COLUMNS.iter().map(|(x, h)| (*x, 36.0, (*h).to_owned())));
        for (row, e) in c.expected()?.iter().enumerate() {
            let y = 48.0 + 12.0 * row as f64;
            let cells = [
                format!("{:.0}", e.percent),
                format!("{:.3} {}", e.input, i.spec.unit),
                format!("{:.3} {out}", e.output),
                format!("{:.3} to {:.3}", e.min, e.max),
                "________".to_owned(),
                "________".to_owned(),
                "________".to_owned(),
            ];
            texts.extend(COLUMNS.iter().zip(cells).map(|((x, _), t)| (*x, y, t)));
        }
        for (row, line) in [
            "Reference instrument: ______________________   Certificate: ______________________",
            "Technician: ______________________   Date: ______________   Result: PASS / FAIL",
        ]
        .iter()
        .enumerate()
        {
            texts.push((20.0, 124.0 + 14.0 * row as f64, (*line).to_owned()));
        }
        Ok(TextPage {
            title: format!("Calibration {}", i.tag),
            texts,
        })
    }

    /// The cabinet and loop diagrams with the list and data sheets in front.
    pub fn project(&self) -> Result<AnalogProject, LineupError> {
        let results = self.check()?;
        let mut sheets = self.list_pages();
        sheets.extend(self.supply_pages()?);
        sheets.extend(self.data_sheets(&results));
        sheets.extend(self.scaling_pages());
        for i in &self.instruments {
            sheets.push(self.calibration_sheet(i)?);
        }
        Ok(AnalogProject {
            id: "instrumentation".into(),
            name: self.name.clone(),
            plant: self.plant.clone(),
            short_circuit_ka: self.short_circuit_ka,
            setup: self.setup.clone(),
            loops: self.instruments.iter().map(Instrument::loop_spec).collect(),
            sheets,
        })
    }

    /// The list and every loop budget as text.
    pub fn report(&self) -> Result<String, LineupError> {
        let results = self.check()?;
        let bad = results.iter().filter(|r| r.worst() == Level::Fail).count();
        let warn = results.iter().filter(|r| r.worst() == Level::Warn).count();
        let estimated = self
            .instruments
            .iter()
            .filter(|i| i.source.is_empty())
            .count();
        let mut out = format!(
            "Instrument list: {} instruments, {bad} loops not OK, {warn} to check, {estimated} without a data sheet\n\n",
            results.len()
        );
        for i in &self.instruments {
            out.push_str(&format!(
                "{}  {}  {}  {}\n",
                i.tag,
                i.service,
                i.range(),
                i.signal_words()
            ));
        }
        for r in &results {
            out.push('\n');
            out.push_str(&r.report());
        }
        out.push_str("\nScaling and range checks:\n");
        for i in &self.instruments {
            match i.chain(&self.setup) {
                Some(c) => {
                    for (level, text) in &c.checks {
                        out.push_str(&format!("{} [{}] {text}\n", i.tag, verdict(*level)));
                    }
                }
                None => out.push_str(&format!(
                    "{}: the card reports the temperature itself, no scaling in the program\n",
                    i.tag
                )),
            }
        }
        out.push('\n');
        out.push_str(&self.supply_report()?);
        out.push_str("Planning calculation, not a proof.\n");
        Ok(out)
    }

    /// The list as CSV, one row per instrument.
    pub fn csv(&self) -> Result<String, LineupError> {
        self.check_list()?;
        let cell = |t: &str| {
            let t = if novo_util::csv::needs_guard(t) && t.parse::<f64>().is_err() {
                novo_util::csv::guard(t, false)
            } else {
                t.to_owned()
            };
            novo_util::csv::field(&t, ',')
        };
        let mut out = String::from(
            "tag,service,measured,low,high,unit,signal,wires,isolator,hart,length_m,mm2,maker,model,datasheet\n",
        );
        for i in &self.instruments {
            let cells = [
                i.tag.clone(),
                i.service.clone(),
                i.measured.words().to_owned(),
                i.spec.low.to_string(),
                i.spec.high.to_string(),
                i.spec.unit.clone(),
                i.signal_words(),
                match i.spec.wiring {
                    Wiring::Two => "2",
                    Wiring::Three => "3",
                    Wiring::Four => "4",
                }
                .to_owned(),
                if i.spec.isolated { "yes" } else { "no" }.to_owned(),
                if i.hart { "yes" } else { "no" }.to_owned(),
                i.spec.length_m.to_string(),
                i.spec.mm2.to_string(),
                i.maker.clone(),
                i.model.clone(),
                i.source.clone(),
            ];
            let row: Vec<String> = cells.iter().map(|c| cell(c)).collect();
            out.push_str(&row.join(","));
            out.push('\n');
        }
        Ok(out)
    }
}

pub(super) fn verdict(level: Level) -> &'static str {
    match level {
        Level::Ok => "OK",
        Level::Warn => "check",
        Level::Fail => "NOT OK",
    }
}

/// The cells of one CSV line, with quoted cells unwrapped.
fn csv_cells(line: &str) -> Vec<String> {
    let mut cells = vec![String::new()];
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        let last = cells.len() - 1;
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                cells[last].push('"');
            }
            '"' => quoted = !quoted,
            ',' if !quoted => cells.push(String::new()),
            _ => cells[last].push(c),
        }
    }
    cells
}

/// The measuring ranges in the CSV an instrument list keeps in its project, and the tags that were
/// left out because they are not 4-20 mA or 0-10 V.
pub fn ranges_from_csv(csv: &str) -> (Vec<SetpointRange>, Vec<String>) {
    let mut lines = csv.lines();
    let header = csv_cells(lines.next().unwrap_or(""));
    let column = |name: &str| header.iter().position(|h| h == name);
    let (Some(tag), Some(low), Some(high), Some(unit), Some(signal)) = (
        column("tag"),
        column("low"),
        column("high"),
        column("unit"),
        column("signal"),
    ) else {
        return (Vec::new(), Vec::new());
    };
    let mut ranges = Vec::new();
    let mut left_out = Vec::new();
    for line in lines {
        let cells = csv_cells(line);
        // text that a spreadsheet could run as a formula carries a leading quote mark
        let text = |i: usize| {
            cells
                .get(i)
                .map(|c| c.strip_prefix('\'').unwrap_or(c).to_owned())
                .unwrap_or_default()
        };
        let words = text(signal);
        let kind = if words.starts_with("4-20 mA") {
            Some(Signal::Current)
        } else if words.starts_with("0-10 V") {
            Some(Signal::Voltage)
        } else {
            None
        };
        let number = |i: usize| text(i).parse::<f64>().ok();
        match (kind, number(low), number(high)) {
            (Some(kind), Some(lo), Some(hi)) => ranges.push(SetpointRange {
                tag: text(tag),
                low: lo,
                high: hi,
                unit: text(unit),
                signal: kind,
                accuracy_pct: None,
            }),
            _ => left_out.push(text(tag)),
        }
    }
    (ranges, left_out)
}
