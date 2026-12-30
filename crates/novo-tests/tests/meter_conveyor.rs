//! The meter on the conveyor line (walk row B7-28).

use novo_core::{Document, Endpoint, Project};
use novo_sim::{network, rest_state};

/// With one pole of -K3 welded and the line stopped, the circuit solves, the welded phase
/// reads its voltage to PE and no internal text reaches the reader. The motor behind -K3 is
/// still connected: no current flows, so its windings carry that voltage to the two open
/// phases too. Only with the motor off the wires do they read nothing (PC2-179).
#[test]
fn a_welded_pole_reads_its_voltage() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let spec = novo_examples::all_examples(&root)
        .into_iter()
        .find(|s| s.id == "conveyor-line")
        .unwrap();
    let mut doc = Document::new(Project::new(""));
    (spec.build)(&mut doc).unwrap();
    let p = doc.project();
    let net = p.netlist();
    let k3 = p
        .symbols()
        .find(|s| {
            s.pass_through.len() == 3
                && s.device()
                    .and_then(|d| p.device(d))
                    .is_some_and(|d| d.tag.to_string().ends_with("-K3"))
        })
        .unwrap();
    let mut state = rest_state(p);
    state.set(k3.id, 0, true);
    let a = network::analyse(p, &net, &state);
    for n in &a.notes {
        assert!(!n.text.contains("no solution"), "{}", n.text);
        assert!(!n.text.contains('{'), "{}", n.text);
    }
    let volts = |pin: u16| {
        a.net(net.net_of(Endpoint::pin(k3.id, pin)).unwrap())
            .ac
            .abs()
    };
    assert!(volts(1) > 200.0, "welded phase reads {} V", volts(1));
    assert!(
        (volts(3) - volts(1)).abs() < 5.0,
        "open phase reads {} V, through the windings it follows the welded one",
        volts(3)
    );
    let k3 = k3.id;
    let motors: Vec<_> = p
        .symbols()
        .filter(|s| s.symbol.0.contains("/motors/"))
        .map(|s| s.id)
        .collect();
    assert!(!motors.is_empty());
    doc.transact("Disconnect the motors", |tx| {
        motors.iter().try_for_each(|&m| tx.remove(m))
    })
    .unwrap();
    let p = doc.project();
    let net = p.netlist();
    let a = network::analyse(p, &net, &state);
    let open = a.net(net.net_of(Endpoint::pin(k3, 3)).unwrap()).ac.abs();
    assert!(open < 30.0, "open phase without the motor reads {open} V");
}
