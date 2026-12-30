//! The gaps on a site that can be wired in one step: a machine without a supply, without a
//! command or status signal, off the bus, or out of reach of the emergency stop.
//!
//! Each suggestion is one link or one safety actuation the user can look at before applying.
//! A supply is only suggested from an output of the same voltage and kind of current.

use super::{Ratings, power_of, tag};
use crate::interface::{
    BusRole, Direction, Domain, PortSpec, SafetyFunction, SignalForm, SignalRole,
};
use crate::model::{
    Actuation, FunctionKind, InstanceId, LinkKind, PortRef, ResetKind, SafeAction, Site,
    StopCategory,
};

#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    Link {
        from: PortRef,
        to: PortRef,
    },
    /// Put a machine under the site emergency stop, sensed by the E-stop chain.
    Stop {
        chain: InstanceId,
        machine: InstanceId,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Fix {
    pub title: String,
    pub change: Change,
}

/// Applies one suggestion.
pub fn apply(site: &mut Site, change: &Change) -> Result<(), String> {
    match change {
        Change::Link { from, to } => site
            .add_link(from.clone(), to.clone())
            .map(|_| ())
            .map_err(|e| e.to_string()),
        Change::Stop { chain, machine } => {
            let found = site
                .safety
                .functions
                .values()
                .find(|f| f.kind == FunctionKind::EmergencyStop)
                .map(|f| f.id);
            let id = match found {
                Some(id) => id,
                None => {
                    let id = site
                        .safety
                        .add_function("Site emergency stop", FunctionKind::EmergencyStop);
                    if let Some(f) = site.safety.functions.get_mut(&id) {
                        f.reset = ResetKind::Manual;
                        f.reset_point = Some(PortRef::new(*chain, "reset"));
                        f.safe_state = "Motors de-energised, brakes applied".into();
                    }
                    id
                }
            };
            let Some(f) = site.safety.functions.get_mut(&id) else {
                return Err("The emergency stop function is gone.".into());
            };
            let sensor = PortRef::new(*chain, "chain");
            if !f.sensors.contains(&sensor) {
                f.sensors.push(sensor);
            }
            if !f.actuations.iter().any(|a| a.instance == *machine) {
                f.actuations.push(Actuation::new(
                    *machine,
                    SafeAction::PowerOff,
                    StopCategory::Cat0,
                ));
            }
            Ok(())
        }
    }
}

/// The E-stop chain and the machine it stops, when a link between these two ports carries the
/// emergency stop: from a chain's safety output to a machine's stop input (an E-stop, pull-cord
/// or zone stop; a guard door or light curtain input is not one).
fn stop_ends(
    site: &Site,
    ratings: &Ratings,
    a: &PortRef,
    b: &PortRef,
) -> Option<(InstanceId, InstanceId)> {
    let safety = |r: &PortRef| {
        ports(site, ratings, r.instance)
            .find(|p| p.id.as_str() == r.port)
            .and_then(|p| match &p.spec {
                PortSpec::Safety(s) => Some((p.direction, s.function)),
                _ => None,
            })
    };
    let ((da, fa), (db, fb)) = (safety(a)?, safety(b)?);
    let stops = |f| matches!(f, SafetyFunction::EStop | SafetyFunction::ZoneStop);
    match (da, db) {
        (Direction::Out, Direction::In) if fa == SafetyFunction::EStop && stops(fb) => {
            Some((a.instance, b.instance))
        }
        (Direction::In, Direction::Out) if fb == SafetyFunction::EStop && stops(fa) => {
            Some((b.instance, a.instance))
        }
        _ => None,
    }
}

/// A link that carries the emergency stop puts its machine under the site's stop function, which
/// is made when the site has none. Returns whether the link is such a link.
pub fn stop_linked(site: &mut Site, ratings: &Ratings, a: &PortRef, b: &PortRef) -> bool {
    stop_ends(site, ratings, a, b)
        .is_some_and(|(chain, machine)| apply(site, &Change::Stop { chain, machine }).is_ok())
}

/// The counterpart of [`stop_linked`] after a link was removed: the machine leaves the stop
/// function unless another link still carries the stop to it.
pub fn stop_unlinked(site: &mut Site, ratings: &Ratings, a: &PortRef, b: &PortRef) {
    let Some((chain, machine)) = stop_ends(site, ratings, a, b) else {
        return;
    };
    let still = site
        .links
        .values()
        .any(|l| stop_ends(site, ratings, &l.from, &l.to).is_some_and(|(_, m)| m == machine));
    if still {
        return;
    }
    let sensor = PortRef::new(chain, "chain");
    site.safety.functions.retain(|_, f| {
        if f.kind != FunctionKind::EmergencyStop || !f.sensors.contains(&sensor) {
            return true;
        }
        f.actuations.retain(|a| a.instance != machine);
        !f.actuations.is_empty()
    });
}

/// The ports of one machine, with their specs.
fn ports<'a>(
    site: &Site,
    ratings: &'a Ratings,
    id: InstanceId,
) -> impl Iterator<Item = &'a crate::interface::Port> {
    site.instances
        .get(&id)
        .and_then(|i| ratings.get(&i.snapshot.module_id))
        .into_iter()
        .flat_map(|d| d.ports.iter())
}

fn is_controller(site: &Site, ratings: &Ratings, id: InstanceId) -> bool {
    site.instances.get(&id).is_some_and(|i| {
        ratings
            .get(&i.snapshot.module_id)
            .is_some_and(|d| d.module.domain == Domain::Plc)
    })
}

fn linked(site: &Site, id: InstanceId, port: &str) -> bool {
    site.links.values().any(|l| {
        (l.from.instance == id && l.from.port == port) || (l.to.instance == id && l.to.port == port)
    })
}

fn supply(site: &Site, ratings: &Ratings, id: InstanceId, port: &str) -> Option<PortRef> {
    let want = power_of(ratings, site.instances.get(&id)?, port)?;
    site.instances
        .keys()
        .filter(|other| **other != id)
        .find_map(|other| {
            ports(site, ratings, *other)
                .find(|p| {
                    p.direction == Direction::Out
                        && matches!(&p.spec, PortSpec::Power(s)
                            if s.current == want.current
                                && (s.voltage_v - want.voltage_v).abs() < 0.5
                                && s.phases >= want.phases)
                })
                .map(|p| PortRef::new(*other, p.id.as_str()))
        })
}

/// A free digital channel of a controller: an output for a command, an input for a status.
fn channel(site: &Site, ratings: &Ratings, output: bool, command: bool) -> Option<PortRef> {
    site.instances
        .keys()
        .filter(|id| is_controller(site, ratings, **id))
        .find_map(|id| {
            ports(site, ratings, *id)
                .find(|p| {
                    let direction = if output {
                        Direction::Out
                    } else {
                        Direction::In
                    };
                    p.direction == direction
                        && !linked(site, *id, p.id.as_str())
                        && matches!(&p.spec, PortSpec::Signal(s)
                            if s.form == SignalForm::Digital
                                && (!command || s.role == SignalRole::RunCmd))
                })
                .map(|p| PortRef::new(*id, p.id.as_str()))
        })
}

/// Every gap that can be wired, in the order to apply them. Applying all of them never uses one
/// channel twice.
pub fn suggestions(site: &Site, ratings: &Ratings) -> Vec<Fix> {
    let mut scratch = site.clone();
    let mut out: Vec<Fix> = Vec::new();
    let mut add = |scratch: &mut Site, title: String, change: Change| {
        if apply(scratch, &change).is_ok() {
            out.push(Fix { title, change });
        }
    };
    let ids: Vec<InstanceId> = site.instances.keys().copied().collect();
    // Supplies.
    for &id in &ids {
        let fed_by_mains = site.instances.get(&id).is_some_and(|i| i.fed_by_mains);
        let inputs: Vec<String> = ports(site, ratings, id)
            .filter(|p| p.direction == Direction::In && matches!(p.spec, PortSpec::Power(_)))
            .map(|p| p.id.as_str().to_string())
            .collect();
        for port in inputs {
            if fed_by_mains || linked(&scratch, id, &port) {
                continue;
            }
            if let Some(from) = supply(&scratch, ratings, id, &port) {
                let title = format!("Feed {} from {}", tag(site, id), tag(site, from.instance));
                add(
                    &mut scratch,
                    title,
                    Change::Link {
                        from,
                        to: PortRef::new(id, &port),
                    },
                );
            }
        }
    }
    // Commands and running signals.
    for &id in &ids {
        if is_controller(site, ratings, id) {
            continue;
        }
        let mut signals: Vec<(String, SignalRole)> = ports(site, ratings, id)
            .filter_map(|p| match &p.spec {
                PortSpec::Signal(s) => Some((p.id.as_str().to_string(), s.role)),
                _ => None,
            })
            .collect();
        signals.sort_by_key(|(_, role)| *role != SignalRole::RunCmd);
        for (port, role) in signals {
            if linked(&scratch, id, &port) {
                continue;
            }
            match role {
                SignalRole::RunCmd => {
                    if let Some(from) = channel(&scratch, ratings, true, true) {
                        let title = format!(
                            "Command {} from {} {}",
                            tag(site, id),
                            tag(site, from.instance),
                            from.port
                        );
                        add(
                            &mut scratch,
                            title,
                            Change::Link {
                                from,
                                to: PortRef::new(id, &port),
                            },
                        );
                    }
                }
                SignalRole::RunFb => {
                    if let Some(to) = channel(&scratch, ratings, false, false) {
                        let title = format!(
                            "Read that {} runs on {} {}",
                            tag(site, id),
                            tag(site, to.instance),
                            to.port
                        );
                        add(
                            &mut scratch,
                            title,
                            Change::Link {
                                from: PortRef::new(id, &port),
                                to,
                            },
                        );
                    }
                }
                _ => {}
            }
        }
    }
    // The bus.
    let bus = |id: InstanceId| {
        ports(site, ratings, id).find_map(|p| match &p.spec {
            PortSpec::Bus(b) => Some((p.id.as_str().to_string(), b.protocol.clone(), b.role)),
            _ => None,
        })
    };
    for &id in &ids {
        let Some((port, protocol, role)) = bus(id) else {
            continue;
        };
        let joined = scratch
            .links
            .values()
            .any(|l| l.kind == LinkKind::Bus && (l.from.instance == id || l.to.instance == id));
        if role == BusRole::Master || joined {
            continue;
        }
        let master = ids.iter().find_map(|&m| {
            bus(m)
                .filter(|(_, p, r)| *r == BusRole::Master && *p == protocol)
                .map(|(mp, _, _)| PortRef::new(m, &mp))
        });
        if let Some(from) = master {
            let title = format!(
                "Put {} on the bus of {}",
                tag(site, id),
                tag(site, from.instance)
            );
            add(
                &mut scratch,
                title,
                Change::Link {
                    from,
                    to: PortRef::new(id, &port),
                },
            );
        }
    }
    // The emergency stop.
    let chain = ids.iter().copied().find(|&id| {
        ports(site, ratings, id)
            .any(|p| p.direction == Direction::Out && matches!(p.spec, PortSpec::Safety(_)))
    });
    if let Some(chain) = chain {
        let stopped: Vec<InstanceId> = site
            .safety
            .functions
            .values()
            .filter(|f| f.kind == FunctionKind::EmergencyStop)
            .flat_map(|f| f.actuations.iter().map(|a| a.instance))
            .collect();
        for &id in &ids {
            let needs = site.instances.get(&id).is_some_and(|i| i.needs_estop);
            let powered = ports(site, ratings, id)
                .any(|p| p.direction == Direction::In && matches!(p.spec, PortSpec::Power(_)));
            let supplies = ports(site, ratings, id)
                .any(|p| p.direction == Direction::Out && matches!(p.spec, PortSpec::Power(_)));
            if id == chain || !needs || !powered || supplies || stopped.contains(&id) {
                continue;
            }
            if is_controller(site, ratings, id) {
                continue;
            }
            let title = format!("Stop {} with the emergency stop", tag(site, id));
            add(&mut scratch, title, Change::Stop { chain, machine: id });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::testing::{add, ratings};

    #[test]
    fn applying_every_suggestion_leaves_none_and_wires_supply_signals_and_stop() {
        let mut site = Site::new("a");
        let board = add(&mut site, "core.board", "B1", 0.0);
        let plc = add(&mut site, "core.plc", "PLC", 3000.0);
        let hmi = add(&mut site, "core.hmi", "H1", 6000.0);
        let pump = add(&mut site, "core.pump", "P1", 9000.0);
        let pump2 = add(&mut site, "core.pump", "P2", 12_000.0);
        let stop = add(&mut site, "core.e-stop", "ES", 15_000.0);
        site.instances.get_mut(&board).expect("board").fed_by_mains = true;
        for id in [board, plc, hmi, stop] {
            site.instances.get_mut(&id).expect("i").needs_estop = false;
        }
        let r = ratings();
        let fixes = suggestions(&site, &r);
        assert!(!fixes.is_empty());
        for f in &fixes {
            apply(&mut site, &f.change).expect(&f.title);
        }
        assert_eq!(suggestions(&site, &r), vec![], "nothing left");
        let has = |from: InstanceId, to: InstanceId| {
            site.links
                .values()
                .any(|l| l.from.instance == from && l.to.instance == to)
        };
        assert!(has(board, pump) && has(board, pump2) && has(board, plc));
        assert!(has(plc, pump) && has(pump, plc) && has(plc, hmi));
        let function = site.safety.functions.values().next().expect("stop");
        assert_eq!(function.actuations.len(), 2);
    }

    #[test]
    fn a_supply_of_another_voltage_is_not_suggested() {
        let mut site = Site::new("a");
        add(&mut site, "core.plc", "PLC", 0.0);
        add(&mut site, "core.pump", "P1", 3000.0);
        assert!(
            suggestions(&site, &ratings())
                .iter()
                .all(|f| !f.title.starts_with("Feed")),
        );
    }
}
