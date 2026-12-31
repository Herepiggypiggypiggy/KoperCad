//! The fault current at a building board: the site's supply, reduced by the cable that feeds the
//! board, with the project's own short circuit formulas. The board's breakers are judged against
//! this figure, not against the value at the main switchboard.

use std::collections::BTreeMap;

use novo_checks::calc::Insulation;
use novo_checks::calc::cable::Loaded;
use novo_checks::calc::cable::{Method, smallest_section};
use novo_checks::calc::short_circuit::{Source, cable_impedance, ik3_max};
use novo_examples::board::{PLANNING_ICU_KA, presets};
use novo_site::model::regen::Owner;
use novo_site::model::{Finding, Instance, InstanceId, LinkKind, Severity, Site};
use novo_site::plan::PlanData;
use novo_site::plan::route::route_all;

/// The name of the site's fault current field, as it is shown and as refusals point to it.
pub(super) const SUPPLY_FIELD: &str = "Fault current at the main switchboard";
/// The field is only on screen in Design; the refusal also shows in Check and Deliver.
const SUPPLY_WHERE: &str = "(step Design, right panel)";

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
    /// Nobody entered it and the plan has no route: not known.
    Unknown,
    /// The site's mains comes in at this board: it has no feeder.
    Mains,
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
            From::Mains => {
                return format!(
                    "{} kA at the main switchboard: the site's mains comes in here, so there is no feeder",
                    self.supply_ka
                );
            }
            From::Unknown => {
                return format!(
                    "{} kA at the main switchboard, feeder length not entered: judged as if the board stood next to it, {:.1} kA",
                    self.supply_ka, self.ik_ka
                );
            }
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
pub(super) fn feed(site: &Site, inst: &Instance) -> Feed {
    let answers = &inst.wizard;
    let supply_ka = site.supply.short_circuit_ka.value;
    let (length_m, length_from) = match (number(answers, LENGTH), number(answers, ROUTED)) {
        // A length typed or routed here would count the supplier's cable twice: the site's
        // figure is already the current at the main switchboard.
        _ if inst.fed_by_mains => (0.0, From::Mains),
        (Some(m), _) => (m, From::User),
        (None, Some(m)) => (m, From::Routed),
        // For breaking capacity the unfavourable side of an unknown length is no length.
        (None, None) => (0.0, From::Unknown),
    };
    let entered = number(answers, SECTION);
    let section_mm2 = entered.unwrap_or_else(|| proposed_section(answers));
    let ik_ka = Source::from_ik(supply_ka, site.supply.voltage_v.value)
        .zip(cable_impedance(section_mm2, length_m, 20.0))
        .filter(|_| !matches!(length_from, From::Unknown | From::Mains))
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

/// A board whose breakers cannot be chosen: its feeder length is not known, and next to the
/// main switchboard the fault current would be above what they break. Generate draws the rest
/// of the site and leaves this board's circuits out.
pub(super) fn undrawn(site: &Site, inst: &Instance) -> bool {
    if !is_board(inst) {
        return false;
    }
    let f = feed(site, inst);
    matches!(f.length_from, From::Unknown | From::Mains) && f.refused() && !drawn_before(site, inst)
}

/// A drawing of this machine is in the project, as far as the site's marks say. It is never
/// taken for granted again: Generate is refused instead of leaving it behind unmarked.
fn drawn_before(site: &Site, inst: &Instance) -> bool {
    let key = (
        Owner::Instance(inst.id),
        super::logic::PROJECT_KEY.to_owned(),
    );
    site.ownership.get(&key).is_some()
}

/// What a board's summary page says of the fault current.
pub(super) fn page_lines(site: &Site, inst: &Instance) -> Vec<String> {
    if !is_board(inst) {
        return Vec::new();
    }
    let f = feed(site, inst);
    let mut lines = vec![format!("Fault current: {}.", f.basis())];
    if undrawn(site, inst) {
        lines.push(if f.length_from == From::Unknown {
            format!(
                "Circuits not drawn: enter the feeder length. Its breakers break {PLANNING_ICU_KA:.0} kA."
            )
        } else {
            format!(
                "Circuits not drawn: the breakers here break {PLANNING_ICU_KA:.0} kA, less than the fault current."
            )
        });
    }
    // The summary page draws these in one of two columns; a longer line leaves the sheet.
    lines
        .iter()
        .flat_map(|l| super::logic::wrap(l, 90))
        .collect()
}

/// An error for each board whose fault current its breakers cannot break, and a warning for
/// each that is left undrawn because its feeder length is not known.
pub(super) fn findings(site: &Site, plan: &PlanData) -> Vec<Finding> {
    let site = with_routed(site, plan);
    site.instances
        .values()
        .filter(|i| is_board(i))
        .filter_map(|i| {
            let f = feed(&site, i);
            if !f.refused() {
                return None;
            }
            // Only an assumed supply figure can be replaced by the real one.
            let assumed = site.supply.short_circuit_ka.basis.is_assumed();
            let or_supply = if assumed {
                format!(" or your supply's real value in {SUPPLY_FIELD} {SUPPLY_WHERE}")
            } else {
                String::new()
            };
            let supply = if assumed {
                format!("Put your supply's real value in {SUPPLY_FIELD} {SUPPLY_WHERE}.")
            } else {
                "Its breakers are too weak for the supply you entered.".to_owned()
            };
            // Without a feeder, stronger protection is all that is left to do.
            let stronger = if assumed || f.length_from != From::Mains {
                ""
            } else {
                " Use breakers that break more, or a back-up device whose combination their maker documents (this program cannot draw a board with those yet)."
            };
            let (severity, message, basis) = if undrawn(&site, i) {
                let why = if f.length_from == From::Mains {
                    format!(
                        "The site's mains comes in here, so its breakers would have to break {:.1} kA and the parts here break {PLANNING_ICU_KA:.0} kA. {supply}{stronger}",
                        f.ik_ka
                    )
                } else {
                    format!(
                        "The feeder length is not entered, so its breakers would have to break {:.1} kA and the parts here break {PLANNING_ICU_KA:.0} kA. Enter the feeder length (select the board in step Design){or_supply}",
                        f.ik_ka
                    )
                };
                (
                    Severity::Warning,
                    format!("{}: its circuits are not drawn. {why}", i.name),
                    "NEN 1010 434.5.1; nothing is assumed about the feeder",
                )
            } else if f.length_from == From::Unknown {
                (
                    Severity::Error,
                    format!(
                        "{}: its drawing in the project has breakers that break {PLANNING_ICU_KA:.0} kA, and with no feeder length entered they could have to break {:.1} kA. Nothing is generated until you enter the feeder length (select the board in step Design){or_supply}",
                        i.name, f.ik_ka
                    ),
                    "NEN 1010 434.5.1; nothing is assumed about the feeder",
                )
            } else if f.length_from == From::Mains {
                (
                    Severity::Error,
                    format!(
                        "{}: its drawing in the project has breakers that break {PLANNING_ICU_KA:.0} kA, and the site's mains comes in here with {:.1} kA. Nothing is generated while that is so. {supply}{stronger} If the mains does not come in here, untick that on the board (step Design).",
                        i.name, f.ik_ka
                    ),
                    "NEN 1010 434.5.1; the formulas of the project's short circuit check",
                )
            } else {
                (
                    Severity::Error,
                    format!(
                        "{}: {}, above the {PLANNING_ICU_KA:.0} kA its breakers break. {supply} A longer or thinner feeder that is really there also lowers it (select the board in step Design). Otherwise use breakers that break more, or a back-up device whose combination their maker documents (this program cannot draw a board with those yet)",
                        i.name,
                        f.basis()
                    ),
                    "NEN 1010 434.5.1; the formulas of the project's short circuit check",
                )
            };
            Some(Finding {
                code: "SB-07",
                severity,
                message,
                basis,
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
    use novo_site::model::regen::Mark;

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
            let f = feed(&site, &site.instances[&id]);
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
        let (site, id) = board_site("3");
        let f = feed(&site, &site.instances[&id]);
        assert_eq!((f.length_from, f.ik_ka), (From::Unknown, 20.0));
    }

    /// PW-B-273: the site as it starts, with one board on it, generates, and draws no breaker
    /// that might be too weak. A short entered length is refused, a long one is drawn.
    #[test]
    fn an_empty_a_short_and_a_long_feeder_length() {
        for phases in ["1", "3"] {
            let (mut site, id) = board_site(phases);
            let found = findings(&site, &PlanData::default());
            assert_eq!(found.len(), 1, "{phases} phases");
            assert_eq!(found[0].severity, Severity::Warning);
            assert!(
                found[0].message.contains("not drawn"),
                "{}",
                found[0].message
            );
            assert!(found[0].message.contains("20.0 kA"), "{}", found[0].message);
            let unknown = feed(&site, &site.instances[&id]);
            assert_eq!(unknown.length_m, 0.0, "no length is assumed");
            assert!(undrawn(&site, &site.instances[&id]));
            let (want, _) = super::super::logic::desired(&site);
            assert!(
                !want
                    .iter()
                    .any(|d| d.key == super::super::logic::PROJECT_KEY),
                "no circuits are wanted for it"
            );
            let lines = page_lines(&site, &site.instances[&id]);
            assert!(lines.iter().all(|l| l.len() <= 90), "{lines:?}");
            let text = lines.join(" ");
            assert!(text.contains("not entered"), "{lines:?}");
            assert!(text.contains("Circuits not drawn"), "{lines:?}");

            set(&mut site, id, LENGTH, "2");
            let found = findings(&site, &PlanData::default());
            assert_eq!(found[0].severity, Severity::Error, "{phases} phases");

            set(&mut site, id, LENGTH, "60");
            assert!(findings(&site, &PlanData::default()).is_empty());
            assert!(!undrawn(&site, &site.instances[&id]));
            let lines = page_lines(&site, &site.instances[&id]);
            assert!(lines.iter().all(|l| l.len() <= 90), "{lines:?}");
            let text = lines.join(" ");
            assert!(text.contains("60.0 m (entered)"), "{lines:?}");
            assert!(!text.contains("not drawn"), "{lines:?}");
            let wizard = super::super::machine::wizard(&site, &site.instances[&id]);
            super::super::machine::build(&wizard["generator"], &wizard)
                .unwrap_or_else(|e| panic!("{phases} phases: {e}"));
        }
    }

    #[test]
    fn an_entered_supply_that_is_still_too_high_is_not_asked_for_again() {
        let (mut site, id) = board_site("3");
        site.supply.short_circuit_ka = novo_site::model::Quantity::entered(20.0);
        set(&mut site, id, LENGTH, "10");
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

    /// Where the mains comes in there is no feeder: a length is not asked for, and one that is
    /// there anyway does not lower the figure.
    #[test]
    fn the_board_where_the_mains_comes_in_is_judged_at_the_supply() {
        let (mut site, id) = board_site("3");
        site.supply.short_circuit_ka = novo_site::model::Quantity::entered(20.0);
        site.instance_mut(id).unwrap().fed_by_mains = true;
        set(&mut site, id, LENGTH, "60");
        let f = feed(&site, &site.instances[&id]);
        assert_eq!((f.length_from, f.ik_ka), (From::Mains, 20.0));
        assert!(undrawn(&site, &site.instances[&id]));
        let found = findings(&site, &PlanData::default());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].severity, Severity::Warning);
        let message = &found[0].message;
        assert!(message.contains("mains comes in here"), "{message}");
        assert!(!message.contains("feeder"), "{message}");
        let page = page_lines(&site, &site.instances[&id]).join(" ");
        assert!(page.contains("Circuits not drawn"), "{page}");
        assert!(!page.contains("feeder length"), "{page}");

        site.supply.short_circuit_ka = novo_site::model::Quantity::entered(6.0);
        assert!(findings(&site, &PlanData::default()).is_empty());
        assert!(!undrawn(&site, &site.instances[&id]));
    }

    /// A board drawn for a 6 kA supply that is then entered as 20 kA holds Generate back, and
    /// the message names what is left to do.
    #[test]
    fn a_drawn_mains_board_that_becomes_too_weak_is_an_error() {
        let (mut site, id) = board_site("3");
        site.instance_mut(id).unwrap().fed_by_mains = true;
        site.supply.short_circuit_ka = novo_site::model::Quantity::entered(20.0);
        site.ownership.set(
            (
                Owner::Instance(id),
                super::super::logic::PROJECT_KEY.to_owned(),
            ),
            Mark {
                id: novo_core::DeviceId(1).into(),
                group: "machines".to_owned(),
                content_hash: 0,
                object_hash: 0,
            },
        );
        let found = findings(&site, &PlanData::default());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].severity, Severity::Error);
        let message = &found[0].message;
        for part in ["mains comes in here", "back-up device", "untick"] {
            assert!(message.contains(part), "{message}");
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
        let f = feed(&fed, &fed.instances[&id]);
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
        assert!(
            found[0].message.contains("step Design, right panel"),
            "{}",
            found[0].message
        );
        site.supply.short_circuit_ka = novo_site::model::Quantity::entered(6.0);
        assert!(findings(&site, &PlanData::default()).is_empty());
    }
}
