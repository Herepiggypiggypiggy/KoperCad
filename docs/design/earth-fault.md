# Earth faults and disconnection times

Core lanes C1 (RCD model) and C2 (loop impedance and disconnection) of the building kit plan.
Code: `novo-checks/src/protection/earth_fault.rs` and `rcd.rs`.

## Where the user finds it
- Check: "Disconnection time" and "Residual current protection" problems.
- Check > Electrical inputs > Plant: supply loop impedance Ze, earth electrode RA, building use.
- Inspector > Calculation inputs on protective devices: RCD residual current, type, selective,
  circuit length. On sockets and heaters: earth leakage.

## For other code
- `earth_fault::study(project, netlist)` gives every circuit: length, Zs, fault current, limit,
  device that disconnects, verdict (pass, fail, unknown) and a sentence.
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

## Worked cases
B16 on 2.5 mm² with Ze = 0.35 ohm (`novo-checks/tests/earth_fault.rs`): 20 m gives Zs 0.68 ohm and
321 A (passes); 250 m gives 4.48 ohm and 49 A, below the 80 A instantaneous trip (fails, until a
30 mA RCD is added). TT with RA 100 ohm and 30 mA: 3 V and 2.3 A (passes).

## Not done
- IT first and second faults are not judged.
- The live view still uses one earth loop value per project, not the per-circuit Zs.
- RDC-DD (EV charging) has no device data yet.
- Lighting is recognised from lamp symbols; installation symbols (C6) are not drawn yet.
