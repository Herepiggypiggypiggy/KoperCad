# Site stand-ins and the mini-site (Factory builder lane S4)

Plan: `handoff/kits/factory-builder-plan.md` sections 6.2 and 7. Code: `crates/novo-site/src/standin/`.

## What it is
When the kit that owns a machine is not installed, a site still runs. The machine becomes a
**stand-in**: the same ports as the descriptor declares, and a small, deterministic, honestly simple
behaviour. Stand-ins are core. A kit descriptor names one in `sim.stand_in` and tunes it with
`sim.params`; the site builds it from the stored descriptor snapshot, so nothing is lost when a kit is
missing or later removed.

## The stand-ins
| id (`sim.stand_in`) | Core modules | Model | Basis |
| --- | --- | --- | --- |
| `core.motor-load` | `core.motor-load`, `core.pump` | contactor delay 80 ms, start current falling linearly from 6 x In to In over 1 s, flow = speed x rated flow | `I = P / (sqrt 3 U cos phi eta)` exact; start shape estimate |
| `core.tank` | `core.tank` | mass balance `A dh/dt = Qin - Qout`, level switches with 2 point hysteresis, overflow counted | exact balance, no sloshing or temperature |
| `core.belt` | `core.belt` | items at belt speed, pitch, queue when downstream blocks, eye at the discharge | throughput = speed / pitch |
| `core.e-stop` | `core.e-stop` | any button or trip opens the chain; closes on a reset edge after release; starts open | planning model, not a safety function |
| `core.plc` | `core.plc` | scan cycle over boolean rules (pass, not, and, or, hysteresis, on-delay); one scan latency | not the IEC 61131-3 runtime of the PLC kit |

Descriptors: `crates/novo-site/modules/core/*.module.toml` (schema 1). Port ids are the contract;
`Standin::port_map()` ties each port id to the signal it reads or writes. Power ports report the load
current (A), fluid ports flow (m3/h), product ports a 0/1 offer or pulse.

## The world
`SiteWorld` is a minimal fixed-step world: links copy a port's signal before every step, machines step
in the order added, a value crosses one link per step. It is deterministic (same run, same
`state_hash`). The full world with domains, sub-steps and record/replay is lane M1; a `Standin` moves
over to its domain trait unchanged.

## Mini-site
`crates/novo-site/templates/mini-site.site.toml`: a pump fills a tank (PLC level control, on at 30
percent, off at 70), a belt takes product only while the tank is not low, an E-stop chain stops
everything. Needs no add-on. `standin::mini::build_mini_site()` builds it; `OP.*` signals are the
operator (draw, offer, blocked, button, reset, trip, pump_reset).

## Known cases in the tests
Rated current 4.556 A for 2.2 kW; tank fill time V/Q (4 m3 at 8 m3/h in 1800 s); overflow volume;
belt throughput 1.25 items/s (0.5 m/s over 0.4 m); pump cycle 1371 s (1.6 m3 band, draw 6, net 14 m3/h);
E-stop stops pump and belt within a scan; same run, same hash.

## Not yet
Done: `SiteSpec::to_site()` turns the mini-site into an S3 `Site` of stub snapshots (kit `core`). Not yet: 3D scene ids, the UI entry (Simulate > Factory builder, lane S7), backflow demand through fluid links (lane M3).
(Simulate > Factory builder, lane S7), backflow demand through fluid links (lane M3), matcher checks of
the core descriptors (lane S1, test added when the matcher lands).
