# ALU-305 and ALU-308: what is missing in the app, and what waits on a norm

Status 2026-12-15. Lessons are in `assets/lessons/alu-305-*` and `alu-308-*`. Ready: analog-loop, analog-shield, io-list-spares. Draft: the other 11 (each draft is written in full; the step that needs the missing feature is a reading step with `manual = "GAP: ..."`).
Standards rule (owner, 2026-12-15): a value, rule or table that belongs to a norm appears only if we hold the norm. Nothing below is quoted from a catalogue or website.

## Missing features (for the coordinator and the build lanes)
| Lesson | Missing | Lane | Needs, exactly |
| --- | --- | --- | --- |
| alu-305-analog-loop | loop check | B1-B3 | per-channel loop budget (transmitter minimum voltage and series resistances entered by the user), fault-band limits entered by the user from the manuals, wire-break threshold shown |
| alu-305-analog-shield | anchors and solve op for the shield (end list, Add shield) | app / Cable drawer | `ui` anchors on the shield end list and Add shield, a solve op that sets a shield end, a check that reads the end (walk 4311 stops at step 6 until then) |
| alu-305-ground-loop | isolator part and symbol, loop check that reports earthing and isolation | B1-B3 | part and symbol for a signal isolator, loop check |
| alu-305-profinet-topology | fieldbus topology page with checks | B1-B3 | topology page (controller, switches, devices, port links, cable type and length), checks with limits the user enters from the guideline: copper length, line depth, ring with exactly one manager, unique and valid device name |
| alu-305-io-link | master and hub symbols, port rows in the I/O list, length and supply-drop check, parameter-server flag | B1-B3 | symbols, I/O rows per port, check against user-entered limits |
| alu-305-remote-io | `plc.to_plc` card or station choice: DONE (`to plc -A2`, this PR); Add PLC card with a station is not scriptable; no cables-saved readout; no substitute-value field per output | B1-B3 | command argument for the target, a move-section edit, readout |
| alu-308-harmonics | harmonic estimate (THDi, TDD at the PCC, ladder of fixes) | research lane E | estimate engine, labelled as an estimate |
| alu-308-power-factor | capacitor bank check (bank current, breaker setting by bank type, resonance order, flag near 5th and 7th) | lane E | bank object and check; breaker factors from the bank maker, not from us |
| alu-308-earthing-systems | (project field step DONE: `set_project_field` / `project_field`, anchors `electrical.earthing`, `electrical.zone`) IT rules (insulation monitor, first-fault current from leakage capacitance, second fault), TT electrode check | lane D | rule set from NEN 1010 411.5 and 411.6 (held) |
| alu-308-rcd-and-drives | RCD detection kind and drive leakage keys, leakage sum rule | lane D | part keys and a rule; the rule's numbers need the RCD standard (not held) |
| alu-308-redundant-24v-ups | N+1 count, OK-signal and output-protection checks, a fault kind that fails one supply in the live view | control builds, lane F | checks and the fault kind |
| alu-308-generator-supply | generator supply kind with sub-transient reactance and decrement, decrement-aware trip check, four-pole changeover rule in TN | lane F | model; the changeover rule is NEN 1010 444.4.7 (held) |
| alu-308-metering-ct | CT burden check | lane G | check; accuracy classes need IEC 61869-2 (not held) |

## Held back or trimmed because the norm is not held
| Lesson | Left out | Waits on |
| --- | --- | --- |
| analog-loop | NE43 fault and valid bands | NAMUR NE43 (the lesson tells the learner to take the limits from the manuals) |
| profinet-topology | line-depth table, load bands, name syntax, copper segment length, separation distances | PROFINET design and installation guidelines (PI) |
| io-link | cable length limit, loop resistance limits, supply currents, pin use | IO-Link specification (IEC 61131-9) |
| harmonics | TDD limit table by short-circuit ratio, voltage limits | IEEE 519 or the project's own distortion norm; NEN 1010 annex 81 has a THD scoring table already summarised, not yet used |
| power-factor | bank breaker factors, bank selection table, capacitor overload limits, motor-terminal bank limit | capacitor standard |
| rcd-and-drives | RCD type letters and which is required, 0.3 x rated residual current rule, detection bandwidths | RCD standards and the installation rules (NEN 1010 ch. 53 is summarised for placement only) |
| generator-supply | decrement figures, harmonic impedance ratio | maker data |
| metering-ct | accuracy class, rated burden | IEC 61869-2 |
Kept because they are physics or held norms: Ohm's law budgets, I = U 2 pi f C first-fault current, resonance order sqrt(S/Q), reactor tuning 1/sqrt(p), NEN 1010 411.5 (TT, R x I <= 50 V), 411.6 (IT alarm, doubled loop for a second fault), 444.4.7 (changeover switches the neutral in TN). Typical THDi bands of drive makers stay in harmonics as "typical, check your data sheet".

## Other findings
- `learn/mod.rs` `open_lesson_project`: `@example:plc-cabinet` and `@example:emc` did not open; arms added (other lanes may add the same, expect a trivial conflict).
- `novo-cli lesson` drift check built `@blank` without the page "1" the app creates; same fix as PR 2688 (identical hunk).
- Placed push button in io-list-spares gets tag `=PLC+CAB-S1`, clashing with `=PLC+OP-S1` of the example (W35 style); reworded in the lesson, app naming is open.
- QA click_device clicks the middle of pins: -B6 and -G1 cannot be selected by walk; select steps dropped.
- At 1366x768 the Inspector, Live potentials and Defects docks leave the Learn card about 150 px: predict buttons can fall off; the lessons keep predict steps short. App could give the Learn card a minimum height.
- Draft lessons are not offered by the palette, so a real-input walk can open a draft only after a temporary status flip.
