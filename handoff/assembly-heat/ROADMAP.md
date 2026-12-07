# Assembly heat (IEC 61439 lane F)

Scope: bring the cabinet heat model in line with the IEC 61439-1 verification route by calculation: loss data (conductors, busbars, devices), temperature-rise limits, a verification result that lane C's assembly verification record can store.

Done
- `novo-thermal::assembly` engine: conductor loss (I2 rho(70C) L / S), busbar loss (with skin factor), device loss (maker wins, quadratic in load, breaker planning stand-in), enclosure rise by the surface-factor method, top-of-enclosure rise (assumed factor), shell surface rise vs Table 6 limits, a checks list and a verdict.
- Calculations > "Assembly heat" tab reading the project's enclosure, devices, losses, ratings and load factors.
- QA scenario 614390.

Next (in order)
1. Lane C: read `Report` / `report_text` into the verification record (item "temperature rise 10.10") once novo-assembly lands. Keep `Verdict` as the contract.
2. Conductor losses from real wires: the wire sizing lane knows length and current per wire; feed `ConductorRun` per wire instead of the typed total.
3. Busbars from project objects when they exist; check Annex K tables in the licensed copy and compare.
4. Compare the engine against Annex H/K values and IEC TR 60890 curves from a licensed copy (private, never in the repo). The 60890:2022 curve method is not built; the surface-factor method is.
5. Maker ambient limit per device (key `max_ambient_c` is read already); terminal rise limit (70 K) needs maker data.

Open questions
- The conditions list (rating up to 1600 A, 80 % load share, even heat, free air, sized conductors, above 200 A layout) is from memory of the calculation route, not a read of the clause (our copy is a scan with a foreign licence stamp). Confirm each in a licensed copy.
- The breaker fallback (0.12 V per pole) is a stand-in, not the circuit-breaker standard's table.
