# ROADMAP: ALU-309 Drives and motors

Course path `alu-309` (assets/lessons/paths.toml), programme entry ALU-309 (programmes.toml), lessons `alu309-*`, track machines, orders 440-444. QA block 4350-4359 (generated walks 4350-4354, real-input walks 4355-4359 with a `b` twin at 1920x1080).

Built (all on the pump-station example, a 2.2 kW motor behind a drive):
1. alu309-starting-methods: Check > Calculations > Motor starters, the Starting (estimate) table, set the method in the Inspector.
2. alu309-torque-by-frequency: Simulate > Motor at variable frequency, constant flux and field weakening.
3. alu309-pump-curve: V/f squared for a pump or fan.
4. alu309-slow-speed: low frequency and the voltage boost.
5. alu309-current-limit: 100, 150 and 200 percent drive limit.

Not built (needs the engine or a solve op first):
- Braking resistor and DC bus energy (engine exists in novo-drive, UI in Simulate > Drive run for a hoist; no lesson yet, needs a hoist example with a braking resistor and a Drive run check kind).
- Shared DC bus between drives: no engine or UI.
- Drive with bypass: the starter macro exists (Draw > Macros, "Drive with bypass") and the SourceInterlock check; a lesson needs a solve op that places a built-in macro by name (today only `macro.save` and the browser are scripted).
- Motor start window (Simulate > Motor start): a lesson on the start curve and the heating of repeated starts.
