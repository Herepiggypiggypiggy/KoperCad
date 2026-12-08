# Transformer coil style: handoff
Symbols: `crates/novo-symbols/symbols/iec/transformers/transformer_1ph_coil*.toml`. Pin ids equal the circle symbols, so `novo-wiring` `sources.rs` nets keep working. Pin template `novo-symbols/src/pin_template.rs` allows M, 380, 415, 115. EPLAN import rows in `novo-interop/.../table.toml`. Circuit macros `control-transformer` and `control-supply-24v` now place the coil symbol; older projects keep the circle symbol, nothing is migrated.
Tap pins are drawing and labelling only: no potential, no simulation. A real tap editor is the follow-up.
