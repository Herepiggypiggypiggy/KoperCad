# Heat model objects: handoff

Branch `claude/project-thread-sbhmf7` in kopercad. Crates touched: novo-core (heat.rs, entity, tx, command), novo-storage (schema v4), novo-app (app/heat/model_bridge.rs and the three stores).

Design: plain data in novo-core with the same serde shape as the old JSON, so the old text reads straight in (`HeatSetup::read_legacy`). A field on `Structure`, not separate records with ids: one undo step per `SetHeatSetup`, no id/record/storage-kind changes. Numbers are sanitised (NaN, shares clamped) in the Tx. Only enclosures may hold a set-up.

The panel still edits its own types and uses their text form as the change token; `model_bridge` converts through serde and a test pins that the shapes match. `stored_text` is canonical (model -> panel types -> panel text) so the sync loop does not rewrite.

Old app versions cannot open a v4 file (schema version check); the migration makes a `.v3.bak` first.

Resume: `cargo test -p novo-core -p novo-storage`, `cargo test -p novo-app --lib -- heat vents workpack`.
