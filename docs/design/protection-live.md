# Protective devices in the live view

Where the user finds it: Simulate > Protective devices (command `sim.protection`, also in the command palette as "overload", "RCD", "trip"). The card opens over the live view and lists every breaker, fuse, motor protection breaker, overload relay, RCD and RCBO of the drawing that has a rating.

## What each device does

| Device | Model | Basis |
| --- | --- | --- |
| Miniature breaker, fuse | cumulative damage (Miner) over the time-current band, cools with 600 s when the current is low | IEC 60898-1 Table 7 (held): 1.13 In holds one hour, 1.45 In trips within it, 2.55 In between 1 s and 60 s (120 s above 32 A), magnetic ranges B 3-5, C 5-10, D 10-20 In |
| Overload relay | first-order bimetal strip calibrated so a cold relay trips at the class time at 7.2 times the setting; cools 2.5 times slower than it heats; reset only below 75 % heat | physics plus estimates; IEC 60947-4-1 not held, so the 1.05 / 1.2 / 1.5 times band is not checked against the norm |
| Motor protection breaker | the relay above plus the magnetic range of its curve | same |
| RCD, RCBO | trips on the vector sum of the currents in its poles, between 50 % and 100 % of IΔn (tolerance band), break time shortens with the residual current; type A and AC do not see smooth direct residual current, type B does; the test button leaks IΔn while the line side is live | typical data-sheet values, estimates; IEC 61008-1 and 61009-1 not held. 30 mA as additional protection: NEN 1010 415.1 (held) |

Everything marked estimate is shown as such in the card under "What this rests on", together with what the drawing did not say (trip class, curve letter, rated residual current).

## Currents

The analog analysis (`novo_sim::network`) gives each load's line current at its rated point. A device carries the sum of the loads downstream of each pole, through closed poles, never across a shared neutral or earth bar; the highest pole counts. Defects change it:

- `overload` (Simulate > Defects): a motor draws a percentage of its rated current.
- `earth_leak`: a pin leaks to protective earth through a resistance. The leak current is the pin's voltage over the resistance plus the earth loop; the net keeps its potential. The earth loop is `plant.earth_loop_ohm` or, per `plant.earthing`, TN 0.5 ohm, TT 40 ohm, IT 2000 ohm (estimates).
- `earth_fault`: the existing bolted fault, now also a current through the loop (a stiff loop trips the magnetic part, a TT loop does not).

## Time

Real relays need minutes. The card runs the protection clock at x1, x10, x60 or x600 and in a tolerance band (fast edge, typical, slow edge). A trip opens the device's poles in the live circuit: it is a `Tripped` defect until reset. Reset refuses while a relay's strip is hot, and a device whose fault is still there trips again.

## Lessons

Fault kinds `earth_leak` (`at`, `ohms`) and `overload` (`device`, `percent`); check `tripped = "-F2"` (`"*"` for any) and `{ not = { tripped = "-F2" } }`; anchors `live.protection`, `live.protection.speed`, `.reset`, `.test`, `.cool`.

## Validation

`crates/novo-checks/src/protection/live.rs` unit tests: class time at 7.2 x exactly (10, 20, 30 s), hold at 1.05 and trip at 1.06 times, a warm relay trips sooner, cooling constant, reset rule, RCD pickup and break times at 1, 2 and 5 IΔn, selective type minimum, direct current by type, C16 against Table 7. `crates/novo-checks/tests/it/live_protection.rs`: on a drawn circuit, motor current through breaker and relay, residual current of a 1 kohm leak equals 230.9 V / 1000.5 ohm, relay opens before a C16 on 1.4 times overload, a TN earth fault opens the breaker magnetically in under 20 ms while the same fault in TT leaves it closed.
