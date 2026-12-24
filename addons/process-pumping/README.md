# The Process and pumping kit add-on (Factory builder lane D2)

An optional add-on (`process-pumping-<version>.kcaddon`, add-on API 3). It is **never** bundled with the
installer, the zip or latest-build: people install it from the catalogue
(`Herepiggypiggypiggy/kopercad-addons`, File > Add-ons > Available). Plan: `handoff/kits/process-pumping-plan.md`.

## What it holds today

**Pump station configurator** (`pack/data/wizards/`, `pack/data/templates/`, generator `generate.pump_station`):
2 to 4 pumps, direct-on-line or on drives, one standby or all duty, water or seed oil. It draws the supply,
the pump feeders, float-switch level control, a pump alternation controller with standby takeover, hand and
automatic control per pump and a sized cabinet, and it runs in the live view. Sizing is in
`novo_examples::pumping`; every number is labelled formula or estimate.

**Two example projects** (`pack/data/examples/`), the configurator's own output, kept in step by
`cargo test -p novo-examples --test pump_station_examples` (`UPDATE_KIT=1` rewrites them): a duplex drainage
sump (direct-on-line) and a three-pump seed oil transfer station on drives. Both pass the example gates
and carry a level-control walk-through.

Five machine modules under `pack/data/modules/` (descriptor schema 1, `docs/design/site-modules.md`). They are
what the Factory builder reads to place a machine on a site and to connect it to the others.

| Module id | Machine | Main ports |
| --- | --- | --- |
| `pump-station.duplex` | duty and standby pump skid (7.5 kW class) | 400 V supply, suction DN 80, delivery DN 50 (seed oil), run, fault, dry-run level, E-stop, Profinet slave |
| `pump-station.booster` | three-pump pressure booster on drives | 400 V supply, inlet DN 80, delivery DN 65 (water), 4-20 mA set-point and flow, E-stop, Modbus TCP slave |
| `tank.process` | buffer tank with level instruments | fill DN 50, draw-off DN 80, 4-20 mA level, high and low level switches |
| `water-treatment.unit` | filter, UV and dosing skid | 400 V supply, raw and treated water DN 65, backwash drain, flow, E-stop, Profinet slave |
| `ventilation.unit` | air handling unit | 400 V supply, outdoor and supply air DN 500, fan run and fault, fire-stop zone, heat to the room |

All five use the kit domain `pump-station` (the module schema has no separate process domain).

## Honest limits

Every rating (currents, pressures, flows, categories) is `basis = "estimate"` and its `source` line says it is a
planning value that is **not read from a maker data sheet**. Values from data sheets arrive with the parts file
and replace these, with a link, per `handoff/kits/process-pumping-plan.md`. The required safety category is a
design choice of the module and not a certification. The descriptors do not yet drive a generator: the
`generate.*` names in `[module]` are the names the configurators will expose.

## Add a module

Add `pack/data/modules/<module id>.module.toml`. Nothing else: `scripts/build-site-kit-addon.sh process-pumping`
writes the `[[contribute]]` table. Run `cargo test -p novo-site --test kit_process_pumping`: it loads every file,
runs the matcher self-test (each port against its mirror), reads the header like the add-on host and holds the
estimate rule.

## Build

```
scripts/build-site-kit-addon.sh process-pumping       # target/addons/process-pumping-0.1.0.kcaddon
kopercad-cli addons inspect target/addons/process-pumping-0.1.0.kcaddon
```
