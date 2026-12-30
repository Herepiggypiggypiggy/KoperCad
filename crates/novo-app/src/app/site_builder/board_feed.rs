//! The fault current at a building board: the site's supply, reduced by the cable that feeds the
//! board, with the project's own short circuit formulas. The board's breakers are judged against
//! this figure, not against the value at the main switchboard.

use std::collections::BTreeMap;

use novo_checks::calc::Insulation;
use novo_checks::calc::cable::Loaded;
use novo_checks::calc::cable::{Method, smallest_section};
use novo_checks::calc::short_circuit::{Source, cable_impedance, ik3_max};
use novo_examples::board::{PLANNING_ICU_KA, presets};
use novo_site::model::{Finding, Instance, InstanceId, LinkKind, Severity, Site};
use novo_site::plan::PlanData;
use novo_site::plan::route::route_all;

/// The name of the site's fault current field, as it is shown and as refusals point to it.
pub(super) const SUPPLY_FIELD: &str = "Fault current at the main switchboard";

/// The feeder length taken when the site has no routed connection into the board: a board in
/// another room or on another floor than the main switchboard. An assumption, shown as one and
/// changed on the board; a board that is really closer is judged on its real length.
pub(super) const DEFAULT_FEEDER_M: f64 = 25.0;
/// The user's answers, kept with the machine.
pub(super) const LENGTH: &str = "feeder_m";
pub(super) const SECTION: &str = "feeder_mm2";
/// The routed length of the connection into the board; filled in for one Generate, never kept.
const ROUTED: &str = "feeder_routed_m";

pub(super) fn is_board(inst: &Instance) -> bool {
    inst.wizard
        .get("generator")
        .is_some_and(|g| g == "generate.board_from_room_list")
}

/// Where the length of the feeder comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum From {
    User,
    Routed,
    Assumed,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Feed {
    pub supply_ka: f64,
    pub length_m: f64,
    pub length_from: From,
    pub section_mm2: f64,
    pub section_proposed: bool,
    pub ik_ka: f64,
}

impl Feed {
    /// The calculation in one line, as it is shown and kept with the board.
    pub(super) fn basis(&self) -> String {
        let length = match self.length_from {
            From::User => "entered",
            From::Routed => "routed on the site plan",
            From::Assumed => "assumed: no routed connection",
        };
        let section = if self.section_proposed {
            "proposed from the main rating"
        } else {
            "entered"
        };
        format!(
            "{} kA at the main switchboard, {:.1} m ({length}) of {} mm2 copper ({section}): {:.1} kA at the board",
            self.supply_ka, self.length_m, self.section_mm2, self.ik_ka
        )
    }

    pub(super) fn refused(&self) -> bool {
        self.ik_ka > PLANNING_ICU_KA
    }
}

fn number(answers: &BTreeMap<String, String>, key: &str) -> Option<f64> {
    answers
        .get(key)
        .and_then(|v| v.trim().replace(',', ".").parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v > 0.0)
}

/// The cable proposed for a board of this main rating: the smallest PVC copper cable that
/// carries it when clipped or on a tray.
fn proposed_section(answers: &BTreeMap<String, String>) -> f64 {
    let three = answers.get("phases").is_none_or(|p| p.trim() != "1");
    let main_a = number(answers, "main_a").unwrap_or_else(|| {
        if three {
            presets::house_ev().0.main_a
        } else {
            presets::apartment().0.main_a
        }
    });
    let loaded = if three { Loaded::Three } else { Loaded::Two };
    smallest_section(main_a, Insulation::Pvc, Method::C, loaded, 1.0).unwrap_or(120.0)
}

/// The feed of a board from the site's supply and the machine's answers. Cold conductor and the
/// highest voltage factor: the largest current that can be expected. A single-phase board is
/// judged by the same figure, which is on the safe side.
pub(super) fn feed(site: &Site, answers: &BTreeMap<String, String>) -> Feed {
    let supply_ka = site.supply.short_circuit_ka.value;
    let (length_m, length_from) = match (number(answers, LENGTH), number(answers, ROUTED)) {
        (Some(m), _) => (m, From::User),
        (None, Some(m)) => (m, From::Routed),
        (None, None) => (DEFAULT_FEEDER_M, From::Assumed),
    };
    let entered = number(answers, SECTION);
    let section_mm2 = entered.unwrap_or_else(|| proposed_section(answers));
    let ik_ka = Source::from_ik(supply_ka, site.supply.voltage_v.value)
        .zip(cable_impedance(section_mm2, length_m, 20.0))
        .map_or(supply_ka, |(source, cable)| {
            ik3_max(&source, &[cable]) / 1000.0
        });
    Feed {
        supply_ka,
        length_m,
        length_from,
        section_mm2,
        section_proposed: entered.is_none(),
        ik_ka,
    }
}

/// The routed length of the power connection into a board, when the site has one.
fn routed_lengths(site: &Site, plan: &PlanData) -> BTreeMap<InstanceId, f64> {
    let routed = route_all(site, plan);
    site.links
        .iter()
        .filter(|(_, l)| l.kind == LinkKind::Power)
        .filter_map(|(id, l)| Some((l.to.instance, routed.routes.get(id)?.length_m)))
        .collect()
}

/// The site with each board's routed feeder length among its answers, for one Generate.
pub(super) fn with_routed(site: &Site, plan: &PlanData) -> Site {
    let mut out = site.clone();
    for (id, length) in routed_lengths(site, plan) {
        if let Ok(inst) = out.instance_mut(id)
            && is_board(inst)
        {
            inst.wizard
                .insert(ROUTED.to_owned(), format!("{length:.1}"));
        }
    }
    out
}

/// The feeder length below which a board whose length is only assumed would be refused.
/// `None` when the length is known, or when not even the shortest feeder would be too short.
fn too_weak_below_m(site: &Site, answers: &BTreeMap<String, String>) -> Option<f64> {
    let now = feed(site, answers);
    if now.length_from != From::Assumed || now.refused() {
        return None;
    }
    let refused_at = |m: f64| {
        let mut with = answers.clone();
        with.insert(LENGTH.to_owned(), m.to_string());
        feed(site, &with).refused()
    };
    if !refused_at(1.0) {
        return None;
    }
    let (mut low, mut high) = (1.0, DEFAULT_FEEDER_M);
    for _ in 0..20 {
        let mid = f64::midpoint(low, high);
        if refused_at(mid) {
            low = mid;
        } else {
            high = mid;
        }
    }
    Some((high * 10.0).ceil() / 10.0)
}

fn assumed_warning(site: &Site, inst: &Instance) -> Option<String> {
    let below = too_weak_below_m(site, &inst.wizard)?;
    Some(format!(
        "{}: the feeder length of {DEFAULT_FEEDER_M:.0} m is assumed. Closer than {below:.1} m to the main switchboard its {PLANNING_ICU_KA:.0} kA breakers are too weak: enter the real length (select the board)",
        inst.name
    ))
}

/// What a board's summary page says of the fault current its breakers were chosen for.
pub(super) fn page_lines(site: &Site, inst: &Instance) -> Vec<String> {
    if !is_board(inst) {
        return Vec::new();
    }
    let mut lines = vec![format!(
        "Fault current: {}.",
        feed(site, &inst.wizard).basis()
    )];
    if let Some(below) = too_weak_below_m(site, &inst.wizard) {
        lines.push(format!(
            "Check the feeder length: closer than {below:.1} m these breakers are too weak."
        ));
    }
    lines
}

/// One error for each board whose fault current its breakers cannot break, and one warning for
/// each that is only within it because of an assumed feeder length.
pub(super) fn findings(site: &Site, plan: &PlanData) -> Vec<Finding> {
    let site = with_routed(site, plan);
    site.instances
        .values()
        .filter(|i| is_board(i))
        .filter_map(|i| {
            if let Some(message) = assumed_warning(&site, i) {
                return Some(Finding {
                    code: "SB-07",
                    severity: Severity::Warning,
                    message,
                    basis: "NEN 1010 434.5.1; the feeder length is an assumption",
                });
            }
            let f = feed(&site, &i.wizard);
            // Only an assumed supply figure can be replaced by the real one.
            let supply = if site.supply.short_circuit_ka.basis.is_assumed() {
                format!("Put your supply's real value in {SUPPLY_FIELD} (right panel).")
            } else {
                "Its breakers are too weak for the supply you entered.".to_owned()
            };
            f.refused().then(|| Finding {
                code: "SB-07",
                severity: Severity::Error,
                message: format!(
                    "{}: {}, above the {PLANNING_ICU_KA:.0} kA its breakers break. {supply} A longer or thinner feeder that is really there also lowers it (select the board). Otherwise use breakers that break more, or a back-up device whose combination their maker documents (this program cannot draw a board with those yet)",
                    i.name,
                    f.basis()
                ),
                basis: "NEN 1010 434.5.1; the formulas of the project's short circuit check",
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::logic::{link, palette, place};
    use super::*;
    use novo_site::interface::ModuleDescriptor;
    use novo_site::model::PortRef;

    fn board_site(phases: &str) -> (Site, InstanceId) {
        let text = match phases {
            "1" => include_str!(
                "../../../../../addons/building-kit/pack/data/modules/board-1ph.module.toml"
            ),
            _ => include_str!(
                "../../../../../addons/building-kit/pack/data/modules/board-3ph.module.toml"
            ),
        };
        let entry = super::super::logic::entry_of(&ModuleDescriptor::from_toml(text).unwrap());
        let mut site = Site::new("T");
        let id = place(&mut site, &entry, 20_000.0, 1000.0, 100.0).unwrap();
        (site, id)
    }

    fn set(site: &mut Site, id: InstanceId, key: &str, value: &str) {
        let inst = site.instance_mut(id).unwrap();
        inst.wizard.insert(key.to_owned(), value.to_owned());
    }

    #[test]
    fn the_figure_is_the_projects_own_formula_and_the_board_is_drawn_for_it() {
        for phases in ["1", "3"] {
            let (mut site, id) = board_site(phases);
            set(&mut site, id, LENGTH, "60");
            let f = feed(&site, &site.instances[&id].wizard);
            assert_eq!(f.supply_ka, 20.0);
            let source = Source::from_ik(20.0, site.supply.voltage_v.value).unwrap();
            let cable = cable_impedance(f.section_mm2, 60.0, 20.0).unwrap();
            assert_eq!(f.ik_ka, ik3_max(&source, &[cable]) / 1000.0);
            assert!(!f.refused(), "{}", f.basis());
            assert!(findings(&site, &PlanData::default()).is_empty());
            let wizard = super::super::machine::wizard(&site, &site.instances[&id]);
            let doc = super::super::machine::build(&wizard["generator"], &wizard)
                .unwrap_or_else(|e| panic!("{phases} phases: {e}"));
            let stated = doc
                .project()
                .info()
                .properties
                .get(novo_checks::standards::keys::SUPPLY_SHORT_CIRCUIT_KA);
            assert!(
                matches!(stated, Some(novo_core::Value::Float(k)) if (k - f.ik_ka).abs() < 0.01),
                "{stated:?} {}",
                f.ik_ka
            );
        }
    }

    #[test]
    fn a_short_feeder_is_refused_with_the_figure_and_what_helps() {
        let (mut site, id) = board_site("3");
        for length in ["10", "1"] {
            set(&mut site, id, LENGTH, length);
            let found = findings(&site, &PlanData::default());
            assert_eq!(found.len(), 1);
            let message = &found[0].message;
            assert!(message.contains("kA at the board"), "{message}");
            assert!(message.contains("longer or thinner feeder"), "{message}");
            let wizard = super::super::machine::wizard(&site, &site.instances[&id]);
            assert!(super::super::machine::build(&wizard["generator"], &wizard).is_err());
        }
        let f = feed(&site, &BTreeMap::new());
        assert!(!f.refused(), "{}", f.basis());
        assert_eq!(
            (f.length_from, f.length_m),
            (From::Assumed, DEFAULT_FEEDER_M)
        );
    }

    /// PW-B-273: the site as it starts, with one board on it, generates.
    #[test]
    fn the_default_site_draws_a_board_with_one_phase_and_with_three() {
        for phases in ["1", "3"] {
            let (site, id) = board_site(phases);
            let found = findings(&site, &PlanData::default());
            // No error, but the assumed length is pointed out.
            assert_eq!(found.len(), 1, "{phases} phases");
            assert_eq!(found[0].severity, Severity::Warning);
            assert!(
                found[0].message.contains("is assumed"),
                "{}",
                found[0].message
            );
            let wizard = super::super::machine::wizard(&site, &site.instances[&id]);
            super::super::machine::build(&wizard["generator"], &wizard)
                .unwrap_or_else(|e| panic!("{phases} phases: {e}"));
        }
    }

    #[test]
    fn an_entered_supply_that_is_still_too_high_is_not_asked_for_again() {
        let (mut site, id) = board_site("3");
        set(&mut site, id, LENGTH, "10");
        site.supply.short_circuit_ka = novo_site::model::Quantity::entered(20.0);
        let found = findings(&site, &PlanData::default());
        assert_eq!(found.len(), 1);
        let message = &found[0].message;
        assert!(!message.contains(SUPPLY_FIELD), "{message}");
        assert!(
            message.contains("too weak for the supply you entered"),
            "{message}"
        );
        assert!(message.contains("longer or thinner feeder"), "{message}");
    }

    #[test]
    fn the_warning_and_the_summary_page_give_the_length_that_is_too_short() {
        for phases in ["1", "3"] {
            let (mut site, id) = board_site(phases);
            let below = too_weak_below_m(&site, &site.instances[&id].wizard).unwrap();
            let lines = page_lines(&site, &site.instances[&id]);
            assert!(lines[0].contains("assumed"), "{lines:?}");
            assert!(lines[1].contains(&format!("{below:.1} m")), "{lines:?}");
            set(&mut site, id, LENGTH, &format!("{below:.1}"));
            assert!(!feed(&site, &site.instances[&id].wizard).refused());
            set(&mut site, id, LENGTH, &format!("{:.1}", below - 0.2));
            assert!(feed(&site, &site.instances[&id].wizard).refused());
            // A known length is stated without a warning.
            set(&mut site, id, LENGTH, "60");
            assert_eq!(page_lines(&site, &site.instances[&id]).len(), 1);
            assert!(findings(&site, &PlanData::default()).is_empty());
        }
    }

    #[test]
    fn a_connection_on_the_plan_gives_the_length() {
        let (mut site, id) = board_site("3");
        let supply = palette(None)
            .0
            .into_iter()
            .find(|e| e.snapshot.module_id == "core.board")
            .unwrap();
        let main = place(&mut site, &supply, 1000.0, 1000.0, 100.0).unwrap();
        link(
            &mut site,
            PortRef::new(main, "out400"),
            PortRef::new(id, "supply"),
        )
        .unwrap();
        let fed = with_routed(&site, &PlanData::default());
        let f = feed(&fed, &fed.instances[&id].wizard);
        assert_eq!(f.length_from, From::Routed);
        assert!(f.length_m > 15.0, "{}", f.length_m);
        assert!(f.basis().contains("routed on the site plan"));
    }

    #[test]
    fn a_refusal_names_the_supply_field_and_the_real_value_clears_it() {
        let (mut site, id) = board_site("3");
        set(&mut site, id, LENGTH, "10");
        let found = findings(&site, &PlanData::default());
        assert_eq!(found.len(), 1);
        assert!(
            found[0].message.contains(SUPPLY_FIELD),
            "{}",
            found[0].message
        );
        site.supply.short_circuit_ka = novo_site::model::Quantity::entered(6.0);
        assert!(findings(&site, &PlanData::default()).is_empty());
    }
}
