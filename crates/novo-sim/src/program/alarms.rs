//! The alarm model and the HMI mock of the simulated PLC: what an operator panel shows and what
//! the alarm list does with it. Pure: it reads a [`Controller`] and never changes it.
//!
//! ```text
//! ALARM "Tank high"  WHEN level >= 90   CLASS alarm   DELAY 2 s   GROUP tank
//! ALARM "Motor trip" WHEN trip = TRUE   CLASS trip    LATCH
//!
//! PANEL "Pump station"
//!     BUTTON  "Start"  -> %IX0.0
//!     LAMP    "Run"    <- motor
//!     NUMERIC "Level"  <- level  UNIT "%"
//!     SWITCH   "Auto"   -> %IX0.2                       (stays on until switched off)
//!     SETPOINT "Level target" -> target  RANGE 0..100  UNIT "%"   (type a number; written to a variable)
//!     BAR      "Level"  <- level  RANGE 0..100  UNIT "%"
//! ```
//!
//! An alarm has a class (`info`, `warning`, `alarm`, `trip`; the class sets the order and colour),
//! an on-delay, and a group. It goes through the usual states: it is raised when its condition has
//! held for the delay, stays *unacknowledged* until the operator acknowledges it, and when the
//! condition goes away it is *returned to normal*, still to be acknowledged if it was not. A
//! `LATCH` alarm stays raised after the condition goes away, until it is acknowledged and reset.
//! The first alarm raised in a group within [`FIRST_OUT_WINDOW_US`] of each other is marked
//! *first-out*, which is the one that started the chain. Every change goes in the diagnostics
//! buffer with the controller time. Text after `#`, `//` or inside `(* *)` is a comment.

use std::collections::VecDeque;

use super::controller::{Condition, Controller};

/// Alarms raised in one group within this time of the first belong to the same chain.
pub const FIRST_OUT_WINDOW_US: i64 = 1_000_000;
/// The diagnostics buffer keeps this many entries, newest last.
pub const LOG_CAPACITY: usize = 500;
const MAX_ITEMS: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlarmClass {
    Info,
    Warning,
    Alarm,
    Trip,
}

impl AlarmClass {
    pub fn label(self) -> &'static str {
        match self {
            AlarmClass::Info => "info",
            AlarmClass::Warning => "warning",
            AlarmClass::Alarm => "alarm",
            AlarmClass::Trip => "trip",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlarmDef {
    pub name: String,
    pub condition: Condition,
    pub class: AlarmClass,
    pub delay_us: i64,
    pub group: String,
    pub latch: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PanelItem {
    /// Held while pressed; drives the input address.
    Button { label: String, address: String },
    /// Shows a signal as on or off.
    Lamp { label: String, signal: String },
    /// Shows a number.
    Numeric {
        label: String,
        signal: String,
        unit: String,
    },
    /// A toggle: holds the input address on until it is switched off.
    Switch { label: String, address: String },
    /// A number the operator types; it is written to the variable `target` when it changes.
    Setpoint {
        label: String,
        target: String,
        lo: f64,
        hi: f64,
        unit: String,
    },
    /// A number drawn as a bar between `lo` and `hi`.
    Bar {
        label: String,
        signal: String,
        lo: f64,
        hi: f64,
        unit: String,
    },
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Panel {
    pub title: String,
    pub items: Vec<PanelItem>,
}

/// Everything a script declares.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HmiConfig {
    pub alarms: Vec<AlarmDef>,
    pub panels: Vec<Panel>,
}

// ---- parsing ---------------------------------------------------------------------------------

fn strip_comments(line: &str) -> String {
    let mut out = String::new();
    let mut chars = line.char_indices().peekable();
    let mut in_str = false;
    let mut depth = 0;
    while let Some((i, c)) = chars.next() {
        if depth > 0 {
            if c == '*' && line[i + 1..].starts_with(')') {
                chars.next();
                depth -= 1;
            }
            continue;
        }
        match c {
            '"' => {
                in_str = !in_str;
                out.push(c);
            }
            '(' if !in_str && line[i + 1..].starts_with('*') => {
                chars.next();
                depth += 1;
            }
            '/' if !in_str && line[i + 1..].starts_with('/') => break,
            '#' if !in_str && (i == 0 || line[..i].ends_with(char::is_whitespace)) => break,
            _ => out.push(c),
        }
    }
    out
}

/// A quoted string at the start of `s`; returns it and the rest.
fn quoted(s: &str) -> Option<(String, &str)> {
    let s = s.trim_start().strip_prefix('"')?;
    let end = s.find('"')?;
    Some((s[..end].to_owned(), &s[end + 1..]))
}

fn duration_us(text: &str) -> Result<i64, String> {
    let t = text.trim();
    let split = t
        .find(|c: char| c.is_ascii_alphabetic())
        .ok_or_else(|| format!("`{t}` needs a unit: us, ms, s or min"))?;
    let n: f64 = t[..split]
        .trim()
        .parse()
        .map_err(|_| format!("`{t}` is not a duration"))?;
    let unit = match t[split..].trim() {
        "us" => 1.0,
        "ms" => 1_000.0,
        "s" => 1_000_000.0,
        "min" => 60_000_000.0,
        u => return Err(format!("unknown time unit `{u}`")),
    };
    if !(0.0..=86_400.0e6).contains(&(n * unit)) {
        return Err(format!("`{t}` is out of range (0 to 24 h)"));
    }
    Ok((n * unit) as i64)
}

impl HmiConfig {
    pub fn parse(text: &str) -> Result<HmiConfig, String> {
        let mut cfg = HmiConfig::default();
        // A `(* ... *)` may span lines: blank the lines inside by tracking depth per line only;
        // the declarations are one line each, so a multi-line comment must repeat its markers.
        for (n, raw) in text.lines().enumerate() {
            let line = strip_comments(raw);
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let at = |e: String| format!("line {}: {e}", n + 1);
            let (word, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
            match word.to_ascii_uppercase().as_str() {
                "ALARM" => {
                    if cfg.alarms.len() >= MAX_ITEMS {
                        return Err(at("too many alarms".into()));
                    }
                    cfg.alarms.push(parse_alarm(rest).map_err(at)?);
                }
                "PANEL" => {
                    let (title, _) =
                        quoted(rest).ok_or_else(|| at("PANEL needs a \"title\"".into()))?;
                    cfg.panels.push(Panel {
                        title,
                        items: Vec::new(),
                    });
                }
                "BUTTON" | "LAMP" | "NUMERIC" | "SWITCH" | "SETPOINT" | "BAR" => {
                    let panel = cfg
                        .panels
                        .last_mut()
                        .ok_or_else(|| at(format!("{word} comes after a PANEL line")))?;
                    if panel.items.len() >= MAX_ITEMS {
                        return Err(at("too many items on the panel".into()));
                    }
                    panel
                        .items
                        .push(parse_item(&word.to_ascii_uppercase(), rest).map_err(at)?);
                }
                other => {
                    return Err(at(format!(
                        "`{other}` is not ALARM, PANEL, BUTTON, LAMP, NUMERIC, SWITCH, SETPOINT or BAR"
                    )));
                }
            }
        }
        Ok(cfg)
    }
}

fn parse_alarm(rest: &str) -> Result<AlarmDef, String> {
    let (name, rest) = quoted(rest).ok_or("ALARM needs a \"name\"")?;
    let rest = rest.trim();
    let upper = rest.to_ascii_uppercase();
    let rest = if upper.starts_with("WHEN ") || upper.starts_with("WHEN\t") {
        &rest[5..]
    } else {
        return Err("ALARM \"name\" is followed by WHEN condition".into());
    };
    // The condition runs up to the first option keyword.
    let up = rest.to_ascii_uppercase();
    let keys = [" CLASS ", " DELAY ", " GROUP ", " LATCH"];
    let cut = keys
        .iter()
        .filter_map(|k| up.find(k))
        .min()
        .unwrap_or(rest.len());
    let condition = Condition::parse(rest[..cut].trim())?;
    let mut def = AlarmDef {
        name,
        condition,
        class: AlarmClass::Alarm,
        delay_us: 0,
        group: String::new(),
        latch: false,
    };
    let mut words = rest[cut..].split_whitespace().peekable();
    while let Some(w) = words.next() {
        match w.to_ascii_uppercase().as_str() {
            "CLASS" => {
                def.class = match words.next().map(str::to_ascii_lowercase).as_deref() {
                    Some("info") => AlarmClass::Info,
                    Some("warning") => AlarmClass::Warning,
                    Some("alarm") => AlarmClass::Alarm,
                    Some("trip") => AlarmClass::Trip,
                    _ => return Err("CLASS is info, warning, alarm or trip".into()),
                }
            }
            "DELAY" => {
                let n = words.next().ok_or("DELAY needs a time such as 2 s")?;
                let u = words.next().ok_or("DELAY needs a unit (us, ms, s, min)")?;
                def.delay_us = duration_us(&format!("{n} {u}"))?;
            }
            "GROUP" => def.group = words.next().ok_or("GROUP needs a name")?.to_owned(),
            "LATCH" => def.latch = true,
            other => return Err(format!("`{other}` is not CLASS, DELAY, GROUP or LATCH")),
        }
    }
    Ok(def)
}

/// `RANGE lo..hi` and `UNIT "x"` after the signal of an item.
fn parse_tail(kind: &str, tail: &str) -> Result<(Option<(f64, f64)>, String), String> {
    let mut range = None;
    let mut unit = String::new();
    let mut rest = tail.trim();
    while !rest.is_empty() {
        let (word, after) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
        match word.to_ascii_uppercase().as_str() {
            "UNIT" => {
                let (u, r) = quoted(after).ok_or(format!("{kind}: UNIT needs a \"text\""))?;
                unit = u;
                rest = r.trim();
            }
            "RANGE" => {
                let (r, next) = after
                    .trim_start()
                    .split_once(char::is_whitespace)
                    .unwrap_or((after.trim(), ""));
                let (lo, hi) = r
                    .split_once("..")
                    .ok_or(format!("{kind}: RANGE is written lo..hi, such as 0..100"))?;
                let lo: f64 = lo
                    .parse()
                    .map_err(|_| format!("{kind}: `{lo}` is not a number"))?;
                let hi: f64 = hi
                    .parse()
                    .map_err(|_| format!("{kind}: `{hi}` is not a number"))?;
                if lo.is_nan() || hi.is_nan() || lo >= hi {
                    return Err(format!("{kind}: RANGE needs lo below hi"));
                }
                range = Some((lo, hi));
                rest = next.trim();
            }
            other => return Err(format!("{kind}: `{other}` is not RANGE or UNIT")),
        }
    }
    Ok((range, unit))
}

fn parse_item(kind: &str, rest: &str) -> Result<PanelItem, String> {
    let (label, rest) = quoted(rest).ok_or(format!("{kind} needs a \"label\""))?;
    let rest = rest.trim();
    let arrow = if matches!(kind, "BUTTON" | "SWITCH" | "SETPOINT") {
        "->"
    } else {
        "<-"
    };
    let rest = rest
        .strip_prefix(arrow)
        .ok_or(format!(
            "{kind} \"label\" is followed by {arrow} and a name"
        ))?
        .trim();
    let (target, tail) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
    if target.is_empty() {
        return Err(format!("{kind} \"{label}\" has no signal"));
    }
    let (range, unit) = parse_tail(kind, tail)?;
    Ok(match kind {
        "BUTTON" => PanelItem::Button {
            label,
            address: target.to_owned(),
        },
        "SWITCH" => PanelItem::Switch {
            label,
            address: target.to_owned(),
        },
        "LAMP" => PanelItem::Lamp {
            label,
            signal: target.to_owned(),
        },
        "SETPOINT" => {
            let (lo, hi) = range.unwrap_or((0.0, 100.0));
            PanelItem::Setpoint {
                label,
                target: target.to_owned(),
                lo,
                hi,
                unit,
            }
        }
        "BAR" => {
            let (lo, hi) = range.unwrap_or((0.0, 100.0));
            PanelItem::Bar {
                label,
                signal: target.to_owned(),
                lo,
                hi,
                unit,
            }
        }
        _ => PanelItem::Numeric {
            label,
            signal: target.to_owned(),
            unit,
        },
    })
}

// ---- the alarm list ----------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlarmState {
    Normal,
    /// Raised and not yet acknowledged.
    ActiveUnacked,
    /// Raised and acknowledged.
    Active,
    /// The condition has gone but nobody acknowledged it yet.
    ReturnedUnacked,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlarmStatus {
    pub state: AlarmState,
    pub raised_us: Option<i64>,
    /// The condition has held since this time and the delay is running.
    pending_since: Option<i64>,
    /// A latched alarm whose condition has gone: waits for acknowledge and reset.
    held: bool,
    pub first_out: bool,
    pub count: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LogEntry {
    pub time_us: i64,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct AlarmEngine {
    defs: Vec<AlarmDef>,
    status: Vec<AlarmStatus>,
    log: VecDeque<LogEntry>,
}

impl AlarmEngine {
    pub fn new(defs: Vec<AlarmDef>) -> AlarmEngine {
        let status = defs
            .iter()
            .map(|_| AlarmStatus {
                state: AlarmState::Normal,
                raised_us: None,
                pending_since: None,
                held: false,
                first_out: false,
                count: 0,
            })
            .collect();
        AlarmEngine {
            defs,
            status,
            log: VecDeque::new(),
        }
    }

    pub fn defs(&self) -> &[AlarmDef] {
        &self.defs
    }

    pub fn status(&self, index: usize) -> Option<&AlarmStatus> {
        self.status.get(index)
    }

    pub fn log(&self) -> impl Iterator<Item = &LogEntry> {
        self.log.iter()
    }

    fn note(&mut self, time_us: i64, text: String) {
        if self.log.len() == LOG_CAPACITY {
            self.log.pop_front();
        }
        self.log.push_back(LogEntry { time_us, text });
    }

    /// Reads the controller once; call it after every scan frame.
    pub fn update(&mut self, ctrl: &Controller) {
        let now = ctrl.time_us();
        for i in 0..self.defs.len() {
            let holds = ctrl
                .read(&self.defs[i].condition.signal)
                .is_some_and(|v| self.defs[i].condition.holds(v));
            let def_delay = self.defs[i].delay_us;
            let latch = self.defs[i].latch;
            let mut events = Vec::new();
            let st = &mut self.status[i];
            if holds {
                let since = *st.pending_since.get_or_insert(now);
                st.held = false;
                match st.state {
                    AlarmState::Normal | AlarmState::ReturnedUnacked
                        if now - since >= def_delay =>
                    {
                        st.state = AlarmState::ActiveUnacked;
                        st.raised_us = Some(now);
                        st.count += 1;
                        events.push("raised");
                    }
                    _ => {}
                }
            } else {
                st.pending_since = None;
                match st.state {
                    AlarmState::ActiveUnacked | AlarmState::Active if latch => st.held = true,
                    AlarmState::ActiveUnacked => {
                        st.state = AlarmState::ReturnedUnacked;
                        events.push("returned to normal, not acknowledged");
                    }
                    AlarmState::Active => {
                        st.state = AlarmState::Normal;
                        st.first_out = false;
                        events.push("returned to normal");
                    }
                    _ => {}
                }
            }
            for e in events {
                let text = format!("{} {e}", self.defs[i].name);
                self.note(now, text);
            }
        }
        self.mark_first_out();
    }

    /// In every group, the earliest raised alarm of the current chain is the first-out.
    fn mark_first_out(&mut self) {
        for i in 0..self.defs.len() {
            let live = |s: &AlarmStatus| {
                matches!(s.state, AlarmState::ActiveUnacked | AlarmState::Active)
                    && s.raised_us.is_some()
            };
            if self.defs[i].group.is_empty() || !live(&self.status[i]) {
                self.status[i].first_out = false;
                continue;
            }
            let mine = self.status[i].raised_us.unwrap_or(0);
            let earlier = (0..self.defs.len()).any(|j| {
                j != i
                    && self.defs[j].group == self.defs[i].group
                    && live(&self.status[j])
                    && self.status[j].raised_us.is_some_and(|t| {
                        (t < mine || (t == mine && j < i)) && mine - t <= FIRST_OUT_WINDOW_US
                    })
            });
            self.status[i].first_out = !earlier;
        }
    }

    pub fn acknowledge(&mut self, index: usize, now_us: i64) {
        let Some(st) = self.status.get_mut(index) else {
            return;
        };
        let name = self.defs[index].name.clone();
        match st.state {
            AlarmState::ActiveUnacked => {
                st.state = AlarmState::Active;
                self.note(now_us, format!("{name} acknowledged"));
            }
            AlarmState::ReturnedUnacked => {
                st.state = AlarmState::Normal;
                st.first_out = false;
                self.note(now_us, format!("{name} acknowledged"));
            }
            _ => {}
        }
    }

    pub fn acknowledge_all(&mut self, now_us: i64) {
        for i in 0..self.defs.len() {
            self.acknowledge(i, now_us);
        }
    }

    /// Clears the latched alarms whose condition is gone and that were acknowledged.
    pub fn reset(&mut self, now_us: i64) {
        for i in 0..self.defs.len() {
            let st = &mut self.status[i];
            if st.held && st.state == AlarmState::Active {
                st.state = AlarmState::Normal;
                st.held = false;
                st.first_out = false;
                let name = self.defs[i].name.clone();
                self.note(now_us, format!("{name} reset"));
            }
        }
    }

    pub fn unacknowledged(&self) -> usize {
        self.status
            .iter()
            .filter(|s| {
                matches!(
                    s.state,
                    AlarmState::ActiveUnacked | AlarmState::ReturnedUnacked
                )
            })
            .count()
    }

    pub fn active(&self) -> usize {
        self.status
            .iter()
            .filter(|s| matches!(s.state, AlarmState::ActiveUnacked | AlarmState::Active))
            .count()
    }

    /// The alarm list the operator sees: raised and unacknowledged-returned alarms, worst class
    /// first, then the newest.
    pub fn list(&self) -> Vec<usize> {
        let mut v: Vec<usize> = (0..self.defs.len())
            .filter(|&i| self.status[i].state != AlarmState::Normal)
            .collect();
        v.sort_by_key(|&i| {
            (
                std::cmp::Reverse(self.defs[i].class),
                std::cmp::Reverse(self.status[i].raised_us.unwrap_or(0)),
            )
        });
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_parses_alarms_and_a_panel() {
        let cfg = HmiConfig::parse(
            "ALARM \"Tank high\" WHEN level >= 90 CLASS warning DELAY 2 s GROUP tank // note\n\
             ALARM \"Trip\" WHEN trip = TRUE CLASS trip LATCH\n\
             PANEL \"P\"\n BUTTON \"Start\" -> %IX0.0\n LAMP \"Run\" <- motor\n NUMERIC \"Level\" <- level UNIT \"%\"\n",
        )
        .unwrap();
        assert_eq!(cfg.alarms.len(), 2);
        assert_eq!(cfg.alarms[0].delay_us, 2_000_000);
        assert_eq!(cfg.alarms[0].group, "tank");
        assert!(cfg.alarms[1].latch && cfg.alarms[1].class == AlarmClass::Trip);
        assert_eq!(cfg.panels[0].items.len(), 3);
        assert!(matches!(&cfg.panels[0].items[2], PanelItem::Numeric { unit, .. } if unit == "%"));
    }

    #[test]
    fn the_new_panel_widgets_parse_with_ranges_and_units() {
        let cfg = HmiConfig::parse(
            "PANEL \"P\"\n SWITCH \"Auto\" -> %IX0.2\n SETPOINT \"Target\" -> target RANGE 10..90 UNIT \"%\"\n BAR \"Level\" <- level RANGE 0..200 UNIT \"l\"\n BAR \"Plain\" <- x\n",
        )
        .unwrap();
        let items = &cfg.panels[0].items;
        assert_eq!(
            items[0],
            PanelItem::Switch {
                label: "Auto".into(),
                address: "%IX0.2".into()
            }
        );
        assert_eq!(
            items[1],
            PanelItem::Setpoint {
                label: "Target".into(),
                target: "target".into(),
                lo: 10.0,
                hi: 90.0,
                unit: "%".into()
            }
        );
        assert!(matches!(&items[2], PanelItem::Bar { lo, hi, .. } if *lo == 0.0 && *hi == 200.0));
        assert!(
            matches!(&items[3], PanelItem::Bar { hi, .. } if *hi == 100.0),
            "default range"
        );
        for bad in [
            "PANEL \"P\"\n SETPOINT \"t\" <- x",
            "PANEL \"P\"\n BAR \"b\" <- x RANGE 5",
            "PANEL \"P\"\n BAR \"b\" <- x RANGE 9..1",
            "PANEL \"P\"\n BAR \"b\" <- x COLOUR red",
        ] {
            assert!(HmiConfig::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn mistakes_name_the_line() {
        let e = HmiConfig::parse("ALARM \"x\" WHEN a > 1\nBUTTON \"b\" -> %IX0.0").unwrap_err();
        assert!(e.starts_with("line 2") && e.contains("PANEL"), "{e}");
        let e = HmiConfig::parse("ALARM \"x\" WHEN a > 1 DELAY 2").unwrap_err();
        assert!(e.contains("unit"), "{e}");
        assert!(HmiConfig::parse("ALARM x WHEN a > 1").is_err());
        assert!(HmiConfig::parse("ALARM \"x\" WHEN a > 1 CLASS loud").is_err());
    }
}
