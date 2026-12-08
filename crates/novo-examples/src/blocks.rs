//! Blocks shared by the plant examples and the spec builder: the potentials and the incoming
//! supply page, drawn through the [`Kit`].

use novo_core::{PotentialId, PotentialKind, Result as ModelResult, Tx};

use crate::kit::Kit;

/// The potentials every plant example uses.
#[derive(Clone, Copy)]
pub struct Pots {
    pub l1: PotentialId,
    pub l2: PotentialId,
    pub l3: PotentialId,
    pub n: PotentialId,
    pub pe: PotentialId,
    pub p24: PotentialId,
    pub p0: PotentialId,
}

impl Pots {
    pub fn add(tx: &mut Tx<'_>) -> ModelResult<Pots> {
        Ok(Pots {
            l1: tx.add_potential("L1", PotentialKind::Line)?,
            l2: tx.add_potential("L2", PotentialKind::Line)?,
            l3: tx.add_potential("L3", PotentialKind::Line)?,
            n: tx.add_potential("N", PotentialKind::Neutral)?,
            pe: tx.add_potential("PE", PotentialKind::ProtectiveEarth)?,
            p24: tx.add_potential("+24V", PotentialKind::DcPositive)?,
            p0: tx.add_potential("0V", PotentialKind::DcNegative)?,
        })
    }
}

pub const TERM: &str = "iec/terminals/terminal";
pub const TERM_PE: &str = "iec/terminals/terminal_pe";
pub const TERM_N: &str = "iec/terminals/terminal_n";

/// Page "Incoming supply and 24 V": the supply terminals `X0`, the main
/// switch `Q0`, the control supply breaker `Q10` and the 24 V power supply
/// `G1`, in `cab` (`=DOR+CAB`). The supply cable is `{plant}-W0`, `mm2` big.
pub fn supply_page(
    kit: &mut Kit<'_, '_>,
    p: &Pots,
    cab: &str,
    plant: &str,
    x0: novo_core::DeviceId,
    mm2: f64,
) -> ModelResult<()> {
    let mut supply_wires = Vec::new();
    let mut tb = Vec::new();
    for (i, (name, key)) in [
        ("L1", TERM),
        ("L2", TERM),
        ("L3", TERM),
        ("N", TERM_N),
        ("PE", TERM_PE),
    ]
    .into_iter()
    .enumerate()
    {
        tb.push(kit.term(x0, name, key, (40.0 + 16.0 * i as f64, 40.0)));
    }
    for (i, pot) in [p.l1, p.l2, p.l3, p.n].into_iter().enumerate() {
        let f = kit.feed(pot, (40.0 + 16.0 * i as f64, 12.0));
        supply_wires.push(kit.wire_mm2((f, "1"), (tb[i], "1"), mm2));
    }
    let f = kit.feed_pe(p.pe, (104.0, 12.0));
    supply_wires.push(kit.wire_mm2((f, "1"), (tb[4], "1"), mm2));
    let fnn_down = kit.feed_down(p.n, (88.0, 56.0));
    kit.wire_mm2((tb[3], "2"), (fnn_down, "1"), mm2);
    let fpe_down = kit.feed_down(p.pe, (104.0, 56.0));
    kit.wire_mm2((tb[4], "2"), (fpe_down, "1"), mm2);
    let q0 = kit.put(
        "iec/switches/switch_disconnector_3p",
        (40.0, 66.0),
        &format!("{cab}-Q0"),
    );
    for (i, t) in tb.iter().take(3).enumerate() {
        let pole = ["1", "3", "5"][i];
        let corners: &[(f64, f64)] = match i {
            1 => &[(56.0, 50.0), (48.0, 50.0)],
            2 => &[(72.0, 54.0), (56.0, 54.0)],
            _ => &[],
        };
        let w = kit.wire_via((*t, "2"), (q0, pole), corners);
        kit.set_mm2(w, mm2);
    }
    kit.describe(&format!("{cab}-Q0"), "Main switch");
    for (i, pot) in [p.l1, p.l2, p.l3].into_iter().enumerate() {
        let pin = ["2", "4", "6"][i];
        let f = kit.feed_down(pot, (40.0 + 8.0 * i as f64, 94.0));
        kit.wire_mm2((q0, pin), (f, "1"), mm2);
    }
    let fl = kit.feed(p.l1, (120.0, 56.0));
    let fnn = kit.feed(p.n, (128.0, 56.0));
    let q10 = kit.put(
        "iec/protection/mcb_2p",
        (120.0, 76.0),
        &format!("{cab}-Q10"),
    );
    kit.wire_mm2((fl, "1"), (q10, "1"), 1.5);
    kit.wire_mm2((fnn, "1"), (q10, "3"), 1.5);
    kit.describe(&format!("{cab}-Q10"), "Control supply breaker");
    let g1 = kit.put(
        "iec/supplies/power_supply_dc",
        (120.0, 116.0),
        &format!("{cab}-G1"),
    );
    kit.describe(&format!("{cab}-G1"), "24 V DC power supply");
    kit.props(&format!("{cab}-G1"), &[("output_voltage_v", 24.0)]);
    kit.wire_mm2((q10, "2"), (g1, "L"), 1.5);
    kit.wire_mm2((q10, "4"), (g1, "N"), 1.5);
    let fpe = kit.feed_pe(p.pe, (136.0, 92.0));
    kit.wire_mm2((fpe, "1"), (g1, "PE"), 1.5);
    let f24 = kit.feed_down(p.p24, (120.0, 148.0));
    let f0 = kit.feed_down(p.p0, (128.0, 148.0));
    kit.wire((g1, "L+"), (f24, "1"));
    kit.wire((g1, "L-"), (f0, "1"));
    kit.cable(
        &format!("{plant}-W0"),
        &["PE", "N", "L3", "L2", "L1"],
        &supply_wires.iter().rev().copied().collect::<Vec<_>>(),
        mm2,
        12.0,
        "Incoming supply cable",
    )?;
    Ok(())
}
