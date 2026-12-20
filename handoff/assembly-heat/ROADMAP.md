# Assembly heat (IEC 61439 lane F)

Scope: bring the cabinet heat model in line with the IEC 61439-1 verification route by calculation: loss data (conductors, busbars, devices), temperature-rise limits, a verification result that lane C's assembly verification record can store.

Done
- `novo-thermal::assembly` engine: conductor loss (I2 rho(70C) L / S), busbar loss (with skin factor), device loss (maker wins, quadratic in load, breaker planning stand-in), enclosure rise by the surface-factor method, top-of-enclosure rise (assumed factor), shell surface rise vs Table 6 limits, a checks list and a verdict.
- Calculations > "Assembly heat" tab reading the project's enclosure, devices, losses, ratings and load factors.
- QA scenario 614390.

Next (in order; status 2026-12-08)
- DONE: item 1 (lane C stores the verdict as `assembly.heat`, `assembly_doc::keep_heat_result`) and item 2 (wires from the project, #2546), item 5 terminal rise via `tested_rise_k` (#2546).
- OPEN: item 3 busbars from project objects (no busbar entity exists yet), item 4 licensed-table comparison and the TR 60890 curve route (blocked: the standard is not in the Normen folder), Annex L (not read yet), single-compartment route 10.10.4.2.
1. Lane C: read `Report` / `report_text` into the verification record (item "temperature rise 10.10") once novo-assembly lands. Keep `Verdict` as the contract.
2. Conductor losses from real wires: the wire sizing lane knows length and current per wire; feed `ConductorRun` per wire instead of the typed total.
3. Busbars from project objects when they exist; check Annex K tables in the licensed copy and compare.
4. Compare the engine against Annex H/K values and IEC TR 60890 curves from a licensed copy (private, never in the repo). The 60890:2022 curve method is not built; the surface-factor method is.
5. Maker ambient limit per device (key `max_ambient_c` is read already); terminal rise limit (70 K) needs maker data.

Open questions
- Conditions were checked against the IEC 61439-1:2020 copy by the norms thread (2026-12-07, OCR): general conditions are 10.10.4.1 a to g; 10.10.4.3 is the TR 60890 route up to 1600 A; 10.10.4.2 (single compartment) has its own 630 A limit and is not built. Our copy carries a foreign licence stamp: buy KoperVonk's own.
- Not built: IEC TR 60890 curve route, single-compartment route 10.10.4.2 with the enclosure maker's loss capability, Annex H k4/kb current conversion, Annex K displacement factor and Table K.2, terminal 70 K check (needs maker data), adjusted limits above 35 C ambient (reported as open, not computed).
- The breaker fallback (0.12 V per pole) is a stand-in, not the circuit-breaker standard's table; a fallback never counts as the maker data 10.10.4.1 b asks for.

Round 2 (2026-12-07)
- Built: annex H k1 (air) and k2 (grouping) factors and `annex_h_current_a`, ambient correction of the Table 6 limits (9.2.1, shown on the surface check), 10.10.3.6 re-rating `rerate_current_a`, annex K loss law with k3, K.2 k4 table (70 C and 90 C bar), orientation factor 0.8. Numbers read by the norms thread from the copy (own wording).
- Not built: Table H.1 / K.1 rows (the I30 and k3 values are read from the licensed tables by the user; engine takes them as inputs), IEC TR 60890 route (the standard is NOT in the Normen folder: the owner needs to obtain a copy before it can be built; no curves from memory), losses from real wires (next PR).
- Round 2 review fix (Main B on #2533): the 35 to 50 C ambient check is Open, not Pass, because device and conductor re-rating at that ambient is not computed; `rerate_current_a` is an API only. The annex helpers are now used by checks: `conductor-current` (annex H k1, k2 with a typed I30) and `busbar-current` (annex K k4 and the orientation factor with a typed table current); k3 changes the bar loss. All table values (I30, k3, K.1 current) are typed by the user from their licensed copy; the UI has the fields.
- Round 2, PR D: the tab takes the cabinet's power wires from the project (`heat::wires::cabinet_wire_runs`: whole routed length, load current, section from the single-line diagram, I30 from the built-in planning ampacity tables, trunking), device re-rating above 35 C (10.10.3.6) from the device or part property `tested_rise_k` (terminal rise at the rating at 35 C), and the 35 to 50 C ambient check turns Pass when every rated device has a tested rise and every wire an I30; otherwise Open and names who lacks it. The planning tables are not the licensed ones: wire I30 is a planning value (marked in the engine notes only; the Calculations window's licensed-table loader does not reach here yet).

Round 3 (2026-12-08)
- Busbar object: `RailKind::Busbar` on the cabinet plate (Rails and ducts > Add busbar; `width` x `height` = bar section, properties `busbar.material|bars|current_a|k3|table_a|face_horizontal`, see `app/heat/busbars.rs`, card in `cabinet/busbar_card.rs`). Fed into Assembly heat as `BusbarRun`; the annex K values apply to copper only (aluminium uses its own resistivity and skin factor). Drawn on the plate as a copper strip; not in the 3D view or the layout collision checks yet (kind-filtered consumers ignore it).
- Annex L: `assembly_rated_current_a` (lower of incoming group sum and main busbar group), check `assembly-rating`; `partitions` check above 630 A (horizontal partitions at least half open, L.4.3).
- 10.10.4.2 single compartment: `Input.enclosure_capability` (maker W at K rise, scaled with exponent 1.25 below the maker's rise, never above), check `single-compartment` (InA up to 630 A, losses within capability at the permitted rise).
- Open: 3D view and layout collision for busbars, busbar clearance to devices, busbar rating from Table K.1 rows (licensed copy), TR 60890 route.
