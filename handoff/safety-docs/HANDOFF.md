# Safety documentation pack: handoff
Branch claude/project-thread-owgmzk (kopercad), PR 2672.
Code: novo-checks `safety_doc/{pack,exchange}.rs`; novo-reports `safety_doc.rs` + Dutch entries (`i18n/apply.rs`, `nl.json`); novo-app `app/safety/doc.rs` (PDF export, CSV export/import), buttons in `safety/mod.rs`, handover file 12 in `handover/mod.rs`.
Extend: add sections in `safety_doc_report` from the other lanes' data; every fixed text needs FIXED_CELL_TEXTS/PATTERNS plus nl.json (test `every_fixed_text_of_the_sheet_has_a_dutch_entry` guards it); data goes in cells, not in fixed text.
Exchange CSV is KoperCAD's own layout, not SISTEMA's.
Resume: `cargo test -p novo-checks --lib safety_doc`, `cargo test -p novo-reports`, `cargo test -p novo-app --lib handover`. Disk fills: delete target/debug/incremental, use -j2.
