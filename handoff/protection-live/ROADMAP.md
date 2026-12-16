# Protective devices in Live: roadmap

Scope (coordinator brief 2026-12-16): real protective-device behaviour in the live simulation instead of "Tripped just opens a relay": thermal overload relay (inverse time, class, cooling, reset), RCD/RCBO (residual current from earth-fault paths, trip at IΔn, test button), MCB thermal and magnetic trips; a Live UI entry; lessons can inject faults and anchor to the card.

## Done (PR from branch claude/project-thread-jesnv2)
- Engine `novo-checks/src/protection/live.rs`: ThermalRelay, Rcd, curve guards (Miner), Bench (read from project, step with first-trip stop, reset rules, test button), `flows()` (line current per pole, residual current from earth paths).
- Defects: `earth_leak` (pin to earth through a resistance, net keeps its potential) and `overload` (percent of rated current); `Faults.earth_paths`, `Faults.load_factor`.
- Live card (Simulate > Protective devices, `sim.protection`), speed x1/x10/x60/x600, tolerance band, trips become `Tripped` defects, Reset and hold-to-test buttons.
- Lessons: fault kinds `earth_leak` and `overload`, check `tripped = "-F2"` (and `{ not = { tripped } }`), anchors `live.protection*`.
- Tests: 14 engine unit tests, 8 circuit tests (`crates/novo-checks/tests/live_protection.rs`), app tests (`protect_live/tests.rs`), shared plant `novo_tests::protection_plant`.

## Next (in order)
1. Click on a tripped device's pole in Live resets it (like flipping a real breaker).
2. Phase-loss sensitive relay (class 10A differential trip), unbalance.
3. Motor start current in the relay input (today the analysis is the rated point; a start is not a trip by itself).
4. Selectivity rehearsal: a button that injects a fault at a chosen pin and reports which device opened first (reuses `Bench`).
5. Lessons that use the card (fault finding: "why does the RCD trip", relay class choice).
6. Replace the estimates below with norm values once the norms are held.

## Norms needed (not held)
- IEC 61008-1 (RCCB) and IEC 61009-1 (RCBO): trip band 0.5 to 1.0 IΔn, maximum break times at IΔn, 2 IΔn, 5 IΔn, selective (S) non-actuating time, test button circuit, types AC/A/F/B (IEC 60755).
- IEC 60947-4-1: overload relay tripping band at 1.05, 1.2, 1.5 and 7.2 times the setting, phase-loss sensitivity. The curve library in `curves.rs` already carries its numbers but they were not checked against the norm text.
- IEC 60947-2 Annex B (held, not read in detail): circuit breakers with residual current protection (CBR).
