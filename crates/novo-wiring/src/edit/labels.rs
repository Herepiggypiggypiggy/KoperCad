//! Renaming, potentials by name, and finding what is under a point.

use novo_core::Value;

use super::*;
use crate::potential_menu::{chips, new_spec};

/// Renames what a symbol's label names when it is not a device: its
/// terminal (and the others of the symbol that share the name), the
/// potential a feed carries (an existing one by that name, else a new one
/// of the same kind), or an interruption point. Refused with the reason
/// when the name is empty or already taken on the strip's level.
pub fn rename_label(
    tx: &mut Tx<'_>,
    symbol: SymbolId,
    name: &str,
) -> std::result::Result<(), String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("A name cannot be empty".into());
    }
    let role = tx
        .project()
        .symbol(symbol)
        .map(|s| s.role.clone())
        .ok_or("The symbol no longer exists")?;
    let fail = |e: novo_core::ModelError| e.to_string();
    match role {
        SymbolRole::Terminal { terminals } => {
            let Some(first) = terminals.first().and_then(|t| tx.project().terminal(*t)) else {
                return Err("The terminal no longer exists".into());
            };
            let old = first.name.clone();
            if old == name {
                return Ok(());
            }
            let mine: Vec<_> = terminals
                .iter()
                .filter(|t| tx.project().terminal(**t).is_some_and(|t| t.name == old))
                .copied()
                .collect();
            for &t in &mine {
                let this = tx.project().terminal(t).ok_or("The terminal is gone")?;
                let taken = tx.project().terminals_of_strip(this.strip).iter().any(|o| {
                    o.id != t && !mine.contains(&o.id) && o.level == this.level && o.name == name
                });
                if taken {
                    return Err(format!("{name} is already used on this strip"));
                }
            }
            let implied = novo_terminals::kind_for_terminal_name(tx.project(), name);
            for t in mine {
                tx.update::<novo_core::Terminal>(t, |t| t.name = name.to_string())
                    .map_err(fail)?;
                // N and PE name their kind: a plain terminal becomes it.
                let plain = tx
                    .project()
                    .terminal(t)
                    .is_some_and(|t| t.kind == TerminalKind::Feedthrough);
                if let Some(kind) = implied.filter(|_| plain) {
                    novo_terminals::set_kind(tx, t, kind).map_err(fail)?;
                }
            }
            Ok(())
        }
        SymbolRole::PotentialFeed { potential } => {
            let (kind, voltage) = tx
                .project()
                .potential(potential)
                .map(|p| (p.kind, p.voltage))
                .ok_or("The potential no longer exists")?;
            // A usual name says its kind: a feed renamed N is a neutral, not a
            // second line.
            let named = new_spec(name).filter(|s| s.kind != PotentialKind::Signal);
            let (kind, voltage) = match named {
                Some(s) if s.kind != kind => (
                    s.kind,
                    chips()
                        .into_iter()
                        .find(|c| c.name == name)
                        .and_then(|c| c.voltage),
                ),
                _ => (kind, voltage),
            };
            let id = find_or_add_potential(tx, name, kind, voltage).map_err(fail)?;
            let taken = is_drawn(tx.project(), id);
            tx.set_role(symbol, SymbolRole::PotentialFeed { potential: id })
                .map_err(fail)?;
            // The last feed of a name takes a drive's statement of it along, but not into a
            // name already drawn: that is another supply, not this one renamed.
            if id != potential && !taken && !is_drawn(tx.project(), potential) {
                let old = tx.project().potential(potential).map(|p| p.name.clone());
                if let Some(old) = old {
                    follow_statements(tx, &old, name).map_err(fail)?;
                }
            }
            Ok(())
        }
        SymbolRole::Interruption { .. } => tx
            .set_role(
                symbol,
                SymbolRole::Interruption {
                    name: name.to_string(),
                },
            )
            .map_err(fail),
        _ => Err("This label cannot be renamed here".into()),
    }
}

/// A potential by name, created with `kind` and `voltage` when missing.
pub fn find_or_add_potential(
    tx: &mut Tx<'_>,
    name: &str,
    kind: PotentialKind,
    voltage: Option<f64>,
) -> Result<PotentialId> {
    let existing = tx
        .project()
        .potentials()
        .find(|p| p.name == name)
        .map(|p| (p.id, p.voltage));
    if let Some((id, old)) = existing {
        if old.is_none() && voltage.is_some() {
            tx.update::<novo_core::Potential>(id, |p| p.voltage = voltage)?;
        }
        return Ok(id);
    }
    let id = tx.add_potential(name, kind)?;
    if voltage.is_some() {
        tx.update::<novo_core::Potential>(id, |p| p.voltage = voltage)?;
    }
    Ok(id)
}

/// Device property in which a frequency drive lists the supplies it makes itself, by potential
/// name (`novo_sim::OWN_SUPPLY_KEY`).
pub const SUPPLY_STATEMENT_KEY: &str = "own_supply";

/// Renames a potential. A device statement that names it follows, unless another potential
/// still has the old name or the new name is already drawn.
pub fn rename_potential(tx: &mut Tx<'_>, id: PotentialId, name: &str) -> Result<()> {
    let Some(old) = tx.project().potential(id).map(|p| p.name.clone()) else {
        return Ok(());
    };
    let taken = tx
        .project()
        .potentials()
        .any(|p| p.id != id && p.name == name && is_drawn(tx.project(), p.id));
    tx.update::<novo_core::Potential>(id, |p| name.clone_into(&mut p.name))?;
    if taken || old == name || tx.project().potentials().any(|p| p.name == old) {
        return Ok(());
    }
    follow_statements(tx, &old, name)
}

/// Rewrites every device statement that lists `old` to list `new`.
fn follow_statements(tx: &mut Tx<'_>, old: &str, new: &str) -> Result<()> {
    let follow: Vec<(DeviceId, String)> = tx
        .project()
        .devices()
        .filter_map(|d| match d.properties.get(SUPPLY_STATEMENT_KEY) {
            Some(Value::Text(list)) if list.split(',').any(|n| n.trim() == old) => {
                let renamed: Vec<&str> = list
                    .split(',')
                    .map(str::trim)
                    .map(|n| if n == old { new } else { n })
                    .collect();
                Some((d.id, renamed.join(", ")))
            }
            _ => None,
        })
        .collect();
    for (device, list) in follow {
        tx.update::<novo_core::Device>(device, |d| {
            d.properties
                .insert(SUPPLY_STATEMENT_KEY.to_owned(), Value::Text(list));
        })?;
    }
    Ok(())
}

/// Whether anything in the drawing still gives a net this potential.
fn is_drawn(project: &Project, id: PotentialId) -> bool {
    project.symbols().any(|s| {
        matches!(&s.role, SymbolRole::PotentialFeed { potential } if *potential == id)
            || s.feeds.iter().any(|f| f.potential == id)
    }) || project.wires().any(|w| w.potential == Some(id))
        || project.terminals().any(|t| t.feed == Some(id))
}

/// Renames a device after checking the new tag, so a refused rename never
/// reaches the model. Contacts and references follow automatically: they
/// point at the device, not at its tag.
pub fn rename(tx: &mut Tx<'_>, device: DeviceId, tag: DeviceTag) -> Result<()> {
    tx.set_tag(device, tag)
}

/// Which wires are under a point, by distance (for selection in tests and
/// scripts).
pub fn wire_near(project: &Project, page: PageId, p: Point, tolerance: f64) -> Option<WireId> {
    project
        .page_contents(page)
        .wires
        .into_iter()
        .filter_map(|w| {
            let pts = wire_points(project, w)?;
            let (_, _, d) = locate_on_polyline(&pts, p)?;
            (d <= tolerance).then_some((w, d))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(w, _)| w)
}

/// The device a selected object belongs to, if any.
pub fn device_of(project: &Project, id: AnyId) -> Option<DeviceId> {
    match id {
        AnyId::Device(d) => project.device(d).map(|d: &Device| d.id),
        AnyId::Symbol(s) => project.symbol(s)?.device(),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_core::Document;

    /// A device states `stated`; potentials of the names `drawn` exist; the first is renamed to
    /// `24V.T1`. The statement afterwards.
    fn after_rename(stated: &str, drawn: &[&str]) -> Option<Value> {
        let mut doc = Document::default();
        doc.transact("rename", |tx| {
            let device = tx.add_device(DeviceTag::product("U21"), "")?;
            tx.update::<novo_core::Device>(device, |d| {
                d.properties.insert(
                    SUPPLY_STATEMENT_KEY.to_owned(),
                    Value::Text(stated.to_owned()),
                );
            })?;
            let mut first = None;
            for name in drawn {
                let id = tx.add_potential(*name, PotentialKind::Signal)?;
                first.get_or_insert(id);
            }
            rename_potential(tx, first.unwrap(), "24V.T1")?;
            Ok(())
        })
        .unwrap();
        let device = doc.project().devices().next().unwrap();
        device.properties.get(SUPPLY_STATEMENT_KEY).cloned()
    }

    #[test]
    fn a_statement_follows_the_rename_and_leaves_other_names_alone() {
        let text = |t: &str| Some(Value::Text(t.to_owned()));
        assert_eq!(after_rename("24V", &["24V", "0V"]), text("24V.T1"));
        assert_eq!(
            after_rename("24V, DRIVE_24V", &["24V", "0V"]),
            text("24V.T1, DRIVE_24V")
        );
        assert_eq!(after_rename("DRIVE_24V", &["24V"]), text("DRIVE_24V"));
    }

    #[test]
    fn a_statement_follows_the_last_feed_of_a_name_when_it_is_renamed() {
        let stated_after = |feeds: usize| {
            let mut doc = Document::default();
            doc.transact("rename", |tx| {
                let page = tx.add_page("1")?;
                let device = tx.add_device(DeviceTag::product("U21"), "")?;
                tx.update::<novo_core::Device>(device, |d| {
                    d.properties.insert(
                        SUPPLY_STATEMENT_KEY.to_owned(),
                        Value::Text("24V.U21".to_owned()),
                    );
                })?;
                let supply = tx.add_potential("24V.U21", PotentialKind::Signal)?;
                let mut first = None;
                for i in 0..feeds {
                    let at = Placement::at(Point::new(i as f64 * 16.0, 0.0));
                    let role = SymbolRole::PotentialFeed { potential: supply };
                    let key = crate::potential::FEED_SYMBOL;
                    let id = tx.place_symbol(page, key, at, vec![], role)?;
                    first.get_or_insert(id);
                }
                rename_label(tx, first.unwrap(), "24V.T1").unwrap();
                Ok(())
            })
            .unwrap();
            let device = doc.project().devices().next().unwrap();
            device.properties.get(SUPPLY_STATEMENT_KEY).cloned()
        };
        assert_eq!(stated_after(1), Some(Value::Text("24V.T1".to_owned())));
        assert_eq!(stated_after(2), Some(Value::Text("24V.U21".to_owned())));
    }

    #[test]
    fn a_statement_stays_behind_when_the_new_name_is_already_drawn() {
        let mut doc = Document::default();
        doc.transact("rename", |tx| {
            let page = tx.add_page("1")?;
            let device = tx.add_device(DeviceTag::product("U21"), "")?;
            tx.update::<novo_core::Device>(device, |d| {
                d.properties.insert(
                    SUPPLY_STATEMENT_KEY.to_owned(),
                    Value::Text("24V.U21".to_owned()),
                );
            })?;
            let mut feeds = Vec::new();
            for (i, name) in ["24V.U21", "24V"].into_iter().enumerate() {
                let potential = tx.add_potential(name, PotentialKind::Signal)?;
                let at = Placement::at(Point::new(i as f64 * 16.0, 0.0));
                let role = SymbolRole::PotentialFeed { potential };
                let key = crate::potential::FEED_SYMBOL;
                feeds.push(tx.place_symbol(page, key, at, vec![], role)?);
            }
            rename_label(tx, feeds[0], "24V").unwrap();
            Ok(())
        })
        .unwrap();
        let device = doc.project().devices().next().unwrap();
        assert_eq!(
            device.properties.get(SUPPLY_STATEMENT_KEY),
            Some(&Value::Text("24V.U21".to_owned()))
        );
    }

    #[test]
    fn a_statement_stays_while_another_potential_keeps_the_old_name() {
        assert_eq!(
            after_rename("24V", &["24V", "24V"]),
            Some(Value::Text("24V".to_owned()))
        );
    }
}
