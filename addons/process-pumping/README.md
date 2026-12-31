# The Process and pumping kit add-on (Factory builder lane D2)

An optional add-on (`process-pumping-<version>.kcaddon`, add-on API 3). It is **never** bundled with the
installer, the zip or latest-build: people install it from the catalogue
(`Herepiggypiggypiggy/kopercad-addons`, File > Add-ons > Available). Plan: `handoff/kits/process-pumping-plan.md`.

## What it holds today

**Pump station configurator** (`pack/data/wizards/`, `pack/data/templates/`, generator `generate.pump_station`):
2 to 4 pumps, direct-on-line or on drives, one standby or all duty, water or seed oil. It draws the supply,
the pump feeders, float-switch level control or, for a booster set, pressure-switch control with the
membrane vessel volume (Boyle's law, estimate), a pump alternation controller with standby takeover, hand and
automatic control per pump and a sized cabinet, and it runs in the live view. For a station with floats,
Simulate > Site > Pump pit adds the water: the pumps empty the pit and the level works the floats. Sizing is in
`novo_examples::pumping`; every number is labelled formula or estimate.

**Ventilation unit configurator** (generator `generate.ventilation_unit`): an air handling unit with a supply and
an optional extract fan (drive or direct-on-line), outdoor and extract dampers with end switches, a fire damper
and frost release that latch until the reset, airflow proof with alarm delay, filter alarms, and a water coil or
an electric heater in 1 to 3 stages with overheat limiter and fan run-on. All control is relay logic; Simulate >
Site > Air unit adds the air that works its switches and thermostats. No cooling,
humidity or supply temperature control loop.

**Water treatment configurator** (generator `generate.water_treatment`): a pressure filter with raw water,
backwash and rinse valves, a backwash pump, up to two dosing pumps and an optional UV reactor. A sequence
controller runs lamp warm-up, service, settling, backwash and rinse, with latched faults for the lamp, a
backwash that did not clean the filter and a tripped pump; its program runs in the live view. UV dose, water
chemistry and dosing in proportion to the measured flow are not covered.

**Pump documents** (version 0.2.0; template "Pump documents", generator `generate.pump_station_documents`): from
an open pump station project it writes a pump schedule, an instrument list of the field devices and, for a
project the configurator drew, the duty point it was sized for, as an Excel workbook.

**Reset and Start.** Pumps and fans never start by themselves after an emergency stop, a tripped motor breaker
on Hand or a power failure. A safety relay with a monitored reset (S60) comes first, then a separate Start (S61),
both on the page "Emergency stop, reset and start". Releasing the emergency stop only makes a restart possible.
On Automatic the floats or pressure switches may call a pump again as soon as its tripped breaker is switched back
on; after an emergency stop or a power failure nothing runs until Reset and Start. This is a drawing and a
simulation, not a validation of the safety function.

**Six example projects** (`pack/data/examples/`), the configurator's own output, kept in step by
`cargo test -p novo-examples --test pump_station_examples` (`UPDATE_KIT=1` rewrites them): a duplex drainage
sump (direct-on-line), a three-pump seed oil transfer station on drives, a three-pump booster set, air handling
units with a water coil and with an electric heater, and a water treatment skid. All
pass the example gates apart from visual evidence (and, for the sump, a cabinet fill just under 20 %) and
carry a walk-through.

**Small controllers** (`pack/data/cogs/`, Simulate > Cogs > Add from add-ons): programs that make a drawn
device work in the live view, each with its times as parameters. Simulation aids, not certified functions.

| Cog | Device | What it does |
| --- | --- | --- |
| `pump-alternation` | pump alternation controller | up to four pumps in turn, takeover by the standby, starts one after another, lead change on a long run |
| `filter-backwash` | filter backwash controller | lamp warm-up, service, settling, backwash, rinse, latched faults |
| `level-relay` | liquid level relay | holds between a high and a low electrode, emptying or filling |
| `cycle-timer` | timer relay A1-A2, 15-18 / 15-16 | on and off in turn, for dosing or mixing |
| `valve-actuator` | motorised valve actuator | runs in `travel` seconds, end contacts, stops halfway |
| `damper-actuator` | damper actuator (24 V) with end contacts | opens on its supply, closes on its spring |

`cargo test -p novo-tests --test pumping_kit_cogs` runs each in a drawn circuit.

**Safety function set** (`pack/data/safety/`): emergency stop, dry-run cut-off and high-level call, under
Check > Safety functions > From add-on set. Starting values to confirm, not a risk assessment.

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
design choice of the module and not a certification. The pump station,
ventilation and water treatment generators are the ones the Factory builder runs for these machines.

## Add a module

Add `pack/data/modules/<module id>.module.toml`. Nothing else: `scripts/build-site-kit-addon.sh process-pumping`
writes the `[[contribute]]` table. Run `cargo test -p novo-site --test kit_process_pumping`: it loads every file,
runs the matcher self-test (each port against its mirror), reads the header like the add-on host and holds the
estimate rule.

## Build

```
scripts/build-site-kit-addon.sh process-pumping       # target/addons/process-pumping-0.2.0.kcaddon
kopercad-cli addons inspect target/addons/process-pumping-0.2.0.kcaddon
```
