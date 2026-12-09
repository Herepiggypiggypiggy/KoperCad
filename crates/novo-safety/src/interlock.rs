//! Checks for an interlocking guard device, in our own words and following the
//! ideas of ISO 14119: how easy the device is to defeat, whether the guard
//! must be locked while the machine runs down, and the traps of wiring.
//!
//! These are plain-language findings. Which coding level a given risk needs
//! and the exact lock rules are to be confirmed in a licensed edition
//! ([`NEEDS_LICENSED_EDITION`]).

pub const NEEDS_LICENSED_EDITION: bool = true;

/// Speed used to estimate how fast a person reaches the hazard, mm/s.
pub const REACH_SPEED_MM_S: f64 = 1600.0;

/// How uniquely the actuator is coded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Coding {
    /// Many actuators fit (a plain magnet or a common key).
    Low,
    /// A limited number of variants.
    Medium,
    /// Unique coding, hard to copy.
    High,
}

/// How the guard lock works.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lock {
    /// No guard locking.
    None,
    /// Spring locks, power releases: stays locked when power fails.
    SpringLocked,
    /// Power locks, spring releases: unlocks when power fails.
    PowerLocked,
}

/// What is known about one guard door and its interlock device.
#[derive(Debug, Clone, PartialEq)]
pub struct InterlockFacts {
    pub coding: Coding,
    pub lock: Lock,
    /// Time from the stop command to a standstill, seconds.
    pub stop_time_s: f64,
    /// Distance from the opening of the door to the hazard, mm.
    pub hazard_distance_mm: f64,
    /// Delay before the lock releases (or standstill monitoring), seconds.
    pub unlock_delay_s: f64,
    /// The lock releases only on a standstill signal.
    pub standstill_monitored: bool,
    /// A spare actuator, a magnet or a tool can be had or fitted easily.
    pub defeat_easy: bool,
    /// The device is mounted so it is hard to reach or hidden.
    pub defeat_hidden_or_fixed: bool,
    /// Contacts open by force (direct opening).
    pub direct_opening: bool,
    /// Two channels reach the logic.
    pub two_channels: bool,
    /// Number of interlock devices in one series chain.
    pub series_count: u32,
    /// Required PL at least d (or SIL 2).
    pub high_integrity: bool,
    /// A person can pass the door and close it behind them.
    pub person_can_stay_inside: bool,
    /// Closing the door alone restarts the machine.
    pub restart_on_close: bool,
    /// The function can be bypassed or muted.
    pub bypass: bool,
}

impl Default for InterlockFacts {
    fn default() -> Self {
        Self {
            coding: Coding::Medium,
            lock: Lock::None,
            stop_time_s: 0.0,
            hazard_distance_mm: 1000.0,
            unlock_delay_s: 0.0,
            standstill_monitored: false,
            defeat_easy: false,
            defeat_hidden_or_fixed: false,
            direct_opening: true,
            two_channels: true,
            series_count: 1,
            high_integrity: false,
            person_can_stay_inside: false,
            restart_on_close: false,
            bypass: false,
        }
    }
}

/// Seriousness of a finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    pub severity: Severity,
    pub message: String,
}

/// Time a person needs to reach the hazard after the door opens, seconds.
pub fn access_time_s(hazard_distance_mm: f64) -> f64 {
    hazard_distance_mm.max(0.0) / REACH_SPEED_MM_S
}

fn add(out: &mut Vec<Finding>, severity: Severity, message: String) {
    out.push(Finding { severity, message });
}

/// Findings for one interlock.
pub fn check_interlock(f: &InterlockFacts) -> Vec<Finding> {
    let mut out = Vec::new();
    let access = access_time_s(f.hazard_distance_mm);
    let locked = f.lock != Lock::None;

    if !locked && f.stop_time_s >= access {
        add(
            &mut out,
            Severity::Error,
            format!(
                "the machine needs {:.2} s to stop but the hazard is reached in about {access:.2} s: add guard locking or a longer path",
                f.stop_time_s
            ),
        );
    }
    if locked {
        if !f.standstill_monitored && f.unlock_delay_s < f.stop_time_s {
            add(
                &mut out,
                Severity::Error,
                format!(
                    "the lock releases after {:.2} s but the machine needs {:.2} s to stop: lengthen the delay or release on a standstill signal",
                    f.unlock_delay_s, f.stop_time_s
                ),
            );
        }
        if f.lock == Lock::PowerLocked && f.stop_time_s > 0.0 {
            add(
        &mut out,
                Severity::Warning,
                "the lock opens when its power fails while the machine may still run down; a spring-locked device stays shut".to_owned(),
            );
        }
    }
    if f.coding == Coding::Low && (f.defeat_easy || !f.defeat_hidden_or_fixed) && f.high_integrity {
        add(
            &mut out,
            Severity::Error,
            "low coding is easy to defeat: use a coded actuator or hide and fix the device"
                .to_owned(),
        );
    } else if f.coding == Coding::Low && f.defeat_easy {
        add(
            &mut out,
            Severity::Warning,
            "low coding and easy to defeat: use a coded actuator or hide and fix the device"
                .to_owned(),
        );
    } else if f.coding == Coding::Medium && f.defeat_easy && f.high_integrity {
        add(
            &mut out,
            Severity::Warning,
            "a medium coded device is easy to defeat here: consider high coding".to_owned(),
        );
    }
    if !f.direct_opening {
        add(
            &mut out,
            Severity::Error,
            "the contacts must open by force (direct opening), a spring alone can weld shut unseen"
                .to_owned(),
        );
    }
    if f.high_integrity && !f.two_channels {
        add(
            &mut out,
            Severity::Error,
            "a single channel cannot reach this integrity: wire two channels".to_owned(),
        );
    }
    if f.series_count > 1 {
        add(
            &mut out,
            if f.high_integrity && f.series_count > 4 {
                Severity::Error
            } else {
                Severity::Warning
            },
            format!(
                "{} devices in series hide each other's faults: lower the diagnostic coverage in the calculation or monitor each one separately",
                f.series_count
            ),
        );
    }
    if f.person_can_stay_inside && f.restart_on_close {
        add(
        &mut out,
            Severity::Error,
            "a person can be shut inside and closing the door restarts the machine: use a reset outside the guard".to_owned(),
        );
    } else if f.restart_on_close {
        add(
            &mut out,
            Severity::Warning,
            "closing the door restarts the machine by itself: a separate start command is safer"
                .to_owned(),
        );
    }
    if f.bypass {
        add(
            &mut out,
            Severity::Warning,
            "a bypass needs its own risk assessment, a key and a visible indication".to_owned(),
        );
    }
    if out.is_empty() {
        out.push(Finding {
            severity: Severity::Info,
            message: "no findings".to_owned(),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn has(v: &[Finding], text: &str, s: Severity) -> bool {
        v.iter()
            .any(|f| f.severity == s && f.message.contains(text))
    }

    #[test]
    fn a_slow_stop_behind_an_unlocked_door_is_an_error() {
        let f = InterlockFacts {
            stop_time_s: 2.0,
            hazard_distance_mm: 800.0,
            ..Default::default()
        };
        assert!(has(
            &check_interlock(&f),
            "add guard locking",
            Severity::Error
        ));
    }

    #[test]
    fn a_lock_must_wait_for_the_stop() {
        let f = InterlockFacts {
            lock: Lock::SpringLocked,
            stop_time_s: 3.0,
            unlock_delay_s: 1.0,
            ..Default::default()
        };
        assert!(has(
            &check_interlock(&f),
            "lock releases after",
            Severity::Error
        ));
        let g = InterlockFacts {
            standstill_monitored: true,
            ..f
        };
        assert!(!has(
            &check_interlock(&g),
            "lock releases after",
            Severity::Error
        ));
    }

    #[test]
    fn low_coding_with_high_integrity_is_an_error_unless_hidden() {
        let f = InterlockFacts {
            coding: Coding::Low,
            high_integrity: true,
            ..Default::default()
        };
        assert!(has(&check_interlock(&f), "low coding", Severity::Error));
        let g = InterlockFacts {
            defeat_hidden_or_fixed: true,
            ..f
        };
        assert!(!has(&check_interlock(&g), "low coding", Severity::Error));
    }

    #[test]
    fn series_chains_and_restart_traps_are_flagged() {
        let f = InterlockFacts {
            series_count: 6,
            high_integrity: true,
            person_can_stay_inside: true,
            restart_on_close: true,
            ..Default::default()
        };
        let v = check_interlock(&f);
        assert!(has(&v, "6 devices in series", Severity::Error));
        assert!(has(&v, "shut inside", Severity::Error));
    }

    #[test]
    fn a_clean_interlock_has_no_problems() {
        let f = InterlockFacts {
            coding: Coding::High,
            lock: Lock::SpringLocked,
            stop_time_s: 1.0,
            unlock_delay_s: 1.5,
            ..Default::default()
        };
        let v = check_interlock(&f);
        assert!(v.iter().all(|x| x.severity == Severity::Info), "{v:?}");
    }
}
