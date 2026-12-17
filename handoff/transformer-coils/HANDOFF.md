# Transformer coil style: handoff
Symbols: `crates/novo-symbols/symbols/iec/transformers/transformer_1ph_coil*.toml`. Pin ids equal the circle symbols, so `novo-wiring` `sources.rs` nets keep working. Pin template `novo-symbols/src/pin_template.rs` allows M, 380, 415, 115. EPLAN import rows in `novo-interop/.../table.toml`. Circuit macros `control-transformer` and `control-supply-24v` now place the coil symbol; older projects keep the circle symbol, nothing is migrated.
Tap pins are drawing and labelling only: no potential, no simulation. A real tap editor is the follow-up.

## Follow-up (three-phase, NFPA, part text)
- `transformer_3ph_coil` (IEC and NFPA, alias `tr3coil`) and the NFPA coil set (`nfpa/transformers/transformer_1ph_coil*`, `tr1` is now the coil drawing in NFPA too, the old ones are `tr1c`, `tr1ctc`). Written by `handoff/transformer-coils/gen_coils.py` from the IEC coil files (NFPA adds the iron core lines).
- Symbols with a `part` anchor show their device's part and rating under the tag: `novo-canvas/src/model/part_text.rs` (`part_text_lines`: part type or order number with maker, then `primary V / secondary V power`; device keys `primary_voltage_v`, `secondary_voltage_v`, `power_va` or `rated_power_va` win over the part's). It is a note (`NoteAnchor::Right`), so it follows the tag, is printed in the PDF and is draggable; a cross reference note on the same symbol wins. A right-aligned tag keeps the note right-aligned.
- Circuit macros `control-transformer` and `control-supply-24v` now set `primary_voltage_v`.
- Not shown for the circle drawings (no `part` anchor).
