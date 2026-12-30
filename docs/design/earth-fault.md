# Earth faults and disconnection times

Core lanes C1 (RCD model) and C2 (loop impedance and disconnection) of the building kit plan.
Code: `novo-checks/src/protection/earth_fault.rs` and `rcd.rs`.

## Where the user finds it
- Check: "Disconnection time" and "Residual current protection" problems.
- Check > Electrical inputs > Plant: supply loop impedance Ze, earth electrode RA, building use, and for IT the current of a first fault.
- Inspector > Calculation inputs on protective devices: RCD residual current, type, selective,
  circuit length. On sockets and heaters: earth leakage.

## For other code
- `earth_fault::study(project, netlist)` gives every circuit: length, Zs, fault current, limit,
  device that disconnects, verdict (pass, fail, unknown) and a sentence.
- `earth_fault::loops(project, netlist)` is the loop impedance at each pin; the live view's
  `Bench` holds it and drives an earth fault through it, so the device that trips and its time follow
  the calculation. A pin without complete data (and every pin of an IT system) uses
  `plant.earth_loop_ohm`.
- `earth_fault::rcd_findings(project, &circuits)` gives the RCD rules.
- `earth_fault::max_disconnection_time(system, u0, final_circuit)` is table 41.1.
- Cable lengths are `length_m` per wire or cable, summed along the path to the farthest point.
  `circuit_length_m` on the protective device replaces the sum.

## Rules and their basis
| Rule | Source |
| --- | --- |
| Times: TN 0.4 s, TT 0.2 s at 230 V; distribution 5 s and 1 s | NEN 1010 table 41.1, 411.3.2 (reading notes) |
| TT with RCD: RA x IΔn <= 50 V, RA <= 166 ohm | NEN 1010 411.5 |
| 30 mA on socket outlets and dwelling lighting | NEN 1010 411.3.3, 411.3.4 |
| Leakage behind an RCD at most 0.3 IΔn | NEN 1010 531.3.2 |
| Series RCDs: upstream selective, at least 3 x IΔn | NEN 1010 536.4.1.4.2 |
| Breaker trip bands | IEC 60898-1 (reading notes) and part data |
| RCD break times | estimate: IEC 61008-1 and 61009-1 are not held |

## IT systems
| Fault | Judged | Basis |
| --- | --- | --- |
| First | `RA x Id <= 50 V`, with `RA` the earth electrode and `Id` `plant.it_first_fault_ma` | NEN 1010 411.6.2 |
| Second | twice the loop (half the current) within the TN times | NEN 1010 411.6.4, exposed parts joined by one protective conductor |

Not judged: exposed parts earthed singly or in groups (TT conditions), the insulation monitor and its
alarm (named in the verdict text), neutral overcurrent protection (431.2.2), the overload omission
rules (433.3.2) and that all poles open (531.2). The second fault assumes the other circuit is like
this one. The live view does not treat a first fault differently from before.

## Worked cases
B16 on 2.5 mm² with Ze = 0.35 ohm (`novo-checks/tests/earth_fault.rs`): 20 m gives Zs 0.68 ohm and
321 A (passes); 250 m gives 4.48 ohm and 49 A, below the 80 A instantaneous trip (fails, until a
30 mA RCD is added). TT with RA 100 ohm and 30 mA: 3 V and 2.3 A (passes).

## Not done
- IT: see the list above.
- In the live view a fault anywhere on a circuit uses the loop to its farthest point, so a fault
  nearer the supply trips no faster than the far one.
- RDC-DD (EV charging) has no device data yet.
- Lighting is recognised from lamp symbols; installation symbols (C6) are not drawn yet.

## Circuits drawn over several sheets
The walk from a device carries on wherever a line potential it defines is drawn again (potential feed symbols), so
a group RCD on the supply sheet covers the breakers on the circuit sheets. It never returns to the potentials the
device itself is fed from. Neutral, earth, DC and potentials of 50 V or less are not followed, and a breaker whose
protective symbol sits on such a potential is not judged.
