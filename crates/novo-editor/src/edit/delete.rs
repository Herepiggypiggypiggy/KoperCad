//! Re-routing, deleting and tidying junctions.

use super::*;

/// Replaces a wire's bends with a fresh orthogonal route between its ends,
/// moving the router's cross-over clear of other wires where it can.
pub fn reroute(tx: &mut Tx<'_>, wire: WireId) -> Result<()> {
    reroute_with(tx, wire, false)
}

/// [`reroute`]; with `refuse`, a wire that cannot be kept clear fails the
/// transaction instead of keeping the plain route.
pub(super) fn reroute_with(tx: &mut Tx<'_>, wire: WireId, refuse: bool) -> Result<()> {
    let project = tx.project();
    let Some(w) = project.wire(wire) else {
        return Ok(());
    };
    let (Some(a), Some(b)) = (
        project.endpoint_position(w.from),
        project.endpoint_position(w.to),
    ) else {
        return Ok(());
    };
    let (from_dir, to_dir) = (
        endpoint_direction(project, w.from),
        endpoint_direction(project, w.to),
    );
    // The wire's own old bends no longer lead anywhere: clear them so they
    // do not count as another wire's stretch.
    let (from_wires, to_wires) = (
        pin_wires(tx.project(), w.from, &[wire]),
        pin_wires(tx.project(), w.to, &[wire]),
    );
    let page = w.page;
    tx.update::<Wire>(wire, |w| w.route.clear())?;
    let planned = plan_route(
        tx.project(),
        page,
        a,
        from_dir,
        &[],
        b,
        to_dir,
        &from_wires,
        &to_wires,
        &[wire],
    );
    let bends = match planned {
        Ok(bends) => bends,
        Err(r) if refuse => return Err(refused(r)),
        Err(_) => route(a, from_dir, b, to_dir),
    };
    tx.update::<Wire>(wire, |w| w.route = bends)
}

/// Deletes objects and tidies up behind them: wires on deleted pins go too,
/// a junction left with two wires joins them into one, a junction left with
/// none disappears, and devices and terminals no longer drawn anywhere are
/// removed.
pub fn delete(tx: &mut Tx<'_>, ids: &[AnyId]) -> Result<()> {
    let pages: BTreeSet<PageId> = ids
        .iter()
        .filter_map(|&id| tx.project().record(id).and_then(|r| r.page()))
        .collect();
    // The wires at each junction before the delete: only junctions the
    // delete touches are tidied, never others elsewhere on the page.
    let before: BTreeMap<JunctionId, BTreeSet<WireId>> = pages
        .iter()
        .flat_map(|&page| tx.project().page_contents(page).junctions)
        .map(|j| (j, tx.project().wires_at(Endpoint::junction(j)).collect()))
        .collect();
    let mut devices: BTreeSet<DeviceId> = BTreeSet::new();
    let mut terminals: BTreeSet<TerminalId> = BTreeSet::new();
    for id in ids {
        let project = tx.project();
        if !project.contains(*id) {
            continue;
        }
        match *id {
            AnyId::Symbol(s) => {
                keep_wires_through(tx, s)?;
                let project = tx.project();
                let sym = project.symbol(s).expect("checked above");
                match &sym.role {
                    SymbolRole::Device { device, .. } => {
                        devices.insert(*device);
                    }
                    SymbolRole::Terminal { terminals: ts } => terminals.extend(ts.iter().copied()),
                    _ => {}
                }
            }
            AnyId::Device(d) => {
                devices.remove(&d);
            }
            _ => {}
        }
        tx.remove(*id)?;
    }
    let touched: Vec<JunctionId> = pages
        .iter()
        .flat_map(|&page| tx.project().page_contents(page).junctions)
        .filter(|j| {
            let now: BTreeSet<WireId> = tx.project().wires_at(Endpoint::junction(*j)).collect();
            before.get(j) != Some(&now)
        })
        .collect();
    tidy_junctions(tx, &touched)?;
    let mut strips: BTreeSet<DeviceId> = BTreeSet::new();
    for t in terminals {
        let project = tx.project();
        if project.terminal(t).is_some() && project.symbols_of_terminal(t).is_empty() {
            strips.extend(project.terminal(t).map(|t| t.strip));
            tx.remove(t)?;
        }
    }
    for d in devices.into_iter().chain(strips) {
        let project = tx.project();
        let Some(device) = project.device(d) else {
            continue;
        };
        let unused = project.symbols_of_device(d).is_empty()
            && project.terminals_of_strip(d).is_empty()
            && device.parts.is_empty();
        if unused {
            tx.remove(d)?;
        }
    }
    Ok(())
}

/// A symbol with one pin that sits on a wire (a potential feed, an
/// interruption point hung on a T) must not cut the wire when it goes: its
/// wires move to a junction at the pin, which the tidy-up then joins.
fn keep_wires_through(tx: &mut Tx<'_>, symbol: SymbolId) -> Result<()> {
    let project = tx.project();
    let Some(sym) = project.symbol(symbol) else {
        return Ok(());
    };
    if sym.pins.len() != 1 {
        return Ok(());
    }
    let end = Endpoint::pin(symbol, 0);
    let wires: Vec<WireId> = project.wires_at(end).collect();
    let Some(at) = sym.pin_position(0) else {
        return Ok(());
    };
    if wires.len() < 2 {
        return Ok(());
    }
    let page = sym.page;
    let junction = tx.add_junction(page, at)?;
    for w in wires {
        tx.update::<Wire>(w, |w| {
            if w.from == end {
                w.from = Endpoint::junction(junction);
            }
            if w.to == end {
                w.to = Endpoint::junction(junction);
            }
        })?;
    }
    Ok(())
}

/// Tidies the given junctions and whatever that tidy-up reaches: a
/// junction without wires goes, a junction left with two wires joins them
/// into one, and a junction left with one wire is a dead stub, so that wire
/// goes too and the junction at its other end is looked at in turn. Two
/// wires that both run from the junction back to the same point lead
/// nowhere either and go the same way.
///
/// Every step removes at least one object, so this always ends.
pub fn tidy_junctions(tx: &mut Tx<'_>, junctions: &[JunctionId]) -> Result<()> {
    let mut work: Vec<JunctionId> = junctions.to_vec();
    while let Some(j) = work.pop() {
        if tx.project().junction(j).is_none() {
            continue;
        }
        let end = Endpoint::junction(j);
        let mut wires: Vec<WireId> = tx.project().wires_at(end).collect();
        wires.sort();
        wires.dedup();
        // A wire with both ends here connects nothing.
        let (looped, wires): (Vec<WireId>, Vec<WireId>) = wires
            .into_iter()
            .partition(|&w| far_end(tx.project(), w, end).is_none());
        if !looped.is_empty() {
            for w in looped {
                tx.remove(w)?;
            }
            work.push(j);
            continue;
        }
        let far: Vec<Endpoint> = wires
            .iter()
            .filter_map(|&w| far_end(tx.project(), w, end))
            .collect();
        match far.as_slice() {
            // No wires, or a dot on a dead stub: removed below.
            [] | [_] => {}
            // Two wires that both go back to the same point: a loop that
            // reaches nothing else, removed below.
            [a, b] if a == b => {}
            [_, _] => {
                join_wires(tx, j, wires[0], wires[1])?;
                continue;
            }
            // A real T or more: nothing to tidy.
            _ => continue,
        }
        for (w, far) in wires.iter().zip(&far) {
            tx.remove(*w)?;
            if let Endpoint::Junction { junction } = far {
                work.push(*junction);
            }
        }
        if tx.project().junction(j).is_some() {
            tx.remove(j)?;
        }
    }
    Ok(())
}

/// The end of `wire` that is not `at` (`None` for a wire with both ends
/// there, or no such wire).
fn far_end(project: &Project, wire: WireId, at: Endpoint) -> Option<Endpoint> {
    let w = project.wire(wire)?;
    match (w.from == at, w.to == at) {
        (true, false) => Some(w.to),
        (false, true) => Some(w.from),
        _ => None,
    }
}

/// Joins the two wires of a junction into one and removes the junction.
/// Returns whether it did: two wires whose far ends are the same point are
/// left alone.
fn join_wires(tx: &mut Tx<'_>, junction: JunctionId, keep: WireId, other: WireId) -> Result<bool> {
    let project = tx.project();
    let at = Endpoint::junction(junction);
    let jpos = project
        .junction(junction)
        .map(|j| j.position)
        .ok_or(ModelError::NotFound(junction.into()))?;
    let k = project
        .wire(keep)
        .cloned()
        .ok_or(ModelError::NotFound(keep.into()))?;
    let o = project
        .wire(other)
        .cloned()
        .ok_or(ModelError::NotFound(other.into()))?;
    // `keep` oriented to end at the junction, `other` to start there.
    let (k_from, mut k_route) = if k.to == at {
        (k.from, k.route.clone())
    } else {
        (k.to, k.route.iter().rev().copied().collect())
    };
    let (o_to, o_route): (Endpoint, Vec<Point>) = if o.from == at {
        (o.to, o.route.clone())
    } else {
        (o.from, o.route.iter().rev().copied().collect())
    };
    if k_from == o_to {
        return Ok(false); // a loop back to the same point; leave it alone
    }
    k_route.push(jpos);
    k_route.extend(o_route);
    let a = project.endpoint_position(k_from).unwrap_or(jpos);
    let b = project.endpoint_position(o_to).unwrap_or(jpos);
    let route = simplify(a, k_route, b);
    tx.remove(other)?;
    tx.update::<Wire>(keep, |w| {
        w.from = k_from;
        w.to = o_to;
        w.route = route;
        if w.number.is_none() {
            w.number = o.number.clone();
        }
    })?;
    tx.remove(junction)?;
    Ok(true)
}
