//! Add-on dependencies (add-on API 3 `[dependencies]`): what one add-on needs from the others.
//!
//! Pure and small. [`check`] judges one manifest against what is installed;
//! [`enforce`] is what a scan applies, so an add-on whose required companions are missing,
//! switched off or too old stays off with a sentence that says why (a chain of such add-ons
//! settles in a few rounds). Recommended companions never switch anything off.

use std::collections::BTreeMap;

use crate::manifest::{Dependency, Manifest};
use crate::store::{Entry, Status};
use crate::version::Version;

/// How one companion stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DepState {
    /// Installed, running and in range.
    Met { version: Version },
    /// Not installed.
    Missing,
    /// Installed but switched off, or not running (failed or incompatible).
    NotRunning { name: String, why: String },
    /// Running, but a version the range excludes.
    WrongVersion { name: String, have: Version },
}

impl DepState {
    pub fn is_met(&self) -> bool {
        matches!(self, DepState::Met { .. })
    }
}

/// One companion with its state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DepRow {
    pub dep: Dependency,
    pub state: DepState,
}

impl DepRow {
    /// A plain sentence for the details page, or `None` when met.
    pub fn problem(&self) -> Option<String> {
        let id = &self.dep.id;
        let range = &self.dep.version;
        match &self.state {
            DepState::Met { .. } => None,
            DepState::Missing => Some(format!("needs {id} {range}, which is not installed")),
            DepState::NotRunning { name, why } => Some(format!("needs {name}, which is {why}")),
            DepState::WrongVersion { name, have } => Some(format!(
                "needs {name} {range} (version {have} is installed)"
            )),
        }
    }
}

/// The companions of one add-on.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DepReport {
    pub requires: Vec<DepRow>,
    pub recommends: Vec<DepRow>,
}

impl DepReport {
    /// All hard requirements met.
    pub fn satisfied(&self) -> bool {
        self.requires.iter().all(|r| r.state.is_met())
    }

    /// The first unmet requirement as a sentence.
    pub fn first_problem(&self) -> Option<String> {
        self.requires.iter().find_map(DepRow::problem)
    }

    /// Recommended companions that are not running (what "Install selected" offers).
    pub fn missing_recommended(&self) -> Vec<&DepRow> {
        self.recommends
            .iter()
            .filter(|r| !r.state.is_met())
            .collect()
    }
}

fn state_of(dep: &Dependency, entries: &[Entry]) -> DepState {
    let Some(e) = entries.iter().find(|e| e.id == dep.id) else {
        return DepState::Missing;
    };
    let name = e.display_name().to_owned();
    match &e.status {
        Status::Enabled => {
            if dep.requirement().matches(e.active) {
                DepState::Met { version: e.active }
            } else {
                DepState::WrongVersion {
                    name,
                    have: e.active,
                }
            }
        }
        Status::Disabled => DepState::NotRunning {
            name,
            why: "switched off".into(),
        },
        Status::Incompatible(_) => DepState::NotRunning {
            name,
            why: "not compatible here".into(),
        },
        Status::Failed(_) => DepState::NotRunning {
            name,
            why: "not working (see its details)".into(),
        },
    }
}

/// Whether an `Incompatible` reason comes from a missing or unusable companion add-on (as written
/// by [`enforce`]) and not from the program version. The window words the pill from this.
pub fn is_companion_reason(why: &str) -> bool {
    why.starts_with("needs ") && !why.starts_with("needs KoperCAD")
}

/// Judges the companions of `manifest` against `entries` (a scan's result).
pub fn check(manifest: &Manifest, entries: &[Entry]) -> DepReport {
    let row = |d: &Dependency| DepRow {
        dep: d.clone(),
        state: state_of(d, entries),
    };
    DepReport {
        requires: manifest.dependencies.requires.iter().map(row).collect(),
        recommends: manifest.dependencies.recommends.iter().map(row).collect(),
    }
}

/// Switches off every running add-on whose requirements are not met by the others still running,
/// until nothing changes. Used by `Store::scan`.
pub fn enforce(entries: &mut [Entry]) {
    loop {
        let mut changed = false;
        for i in 0..entries.len() {
            if !entries[i].status.is_enabled() {
                continue;
            }
            let Some(m) = entries[i].manifest.clone() else {
                continue;
            };
            if m.dependencies.requires.is_empty() {
                continue;
            }
            let report = check(&m, entries);
            if let Some(why) = report.first_problem() {
                entries[i].status = Status::Incompatible(why);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
}

/// Version of each running add-on, by id.
pub fn running(entries: &[Entry]) -> BTreeMap<String, Version> {
    entries
        .iter()
        .filter(|e| e.status.is_enabled())
        .map(|e| (e.id.clone(), e.active))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::is_companion_reason;

    #[test]
    fn companion_reasons_are_told_from_version_reasons() {
        assert!(is_companion_reason(
            "needs plc-kit >=0.2, which is not installed"
        ));
        assert!(is_companion_reason(
            "needs Crane kit, which is switched off"
        ));
        assert!(!is_companion_reason(
            "needs KoperCAD 0.3.0 or newer (this is 0.1.0)"
        ));
        assert!(!is_companion_reason(
            "works with KoperCAD >=0.1, <0.3 (this is 0.4.0)"
        ));
        assert!(!is_companion_reason(
            "built for add-on API 9; this KoperCAD speaks API 3 (update KoperCAD or the add-on)"
        ));
    }
}
