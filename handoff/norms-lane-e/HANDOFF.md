# Handoff: norms lane E (documents and designations)

State 2026-12-12: all planned slices merged. Nothing is open.
- #2554 DuplicatePin (IEC 61666 4.1), rules iec60204.installation-data and iec60204.main-document (17.2).
- #2583 16.4 marking fields (supplier, type, serial number, main document) in Project information and the cover sheet; the nameplate rule asks for the supplier.
- #2808 16.5 Enclosures label kind (Reports > Bench output > Labels); test pins label text to the documentation tags.
- #2811 contents page "Document kind" column (Annex I words, `novo_reports::document_kind`).
- #2815 ProblemKind::EntryPointName (61666 Annex A: `11` next to `11.1`/`11.2`, or number and letter suffixes mixed); fixture qa/fixtures/terminal-entry-points.kopercad.
- #2820 rule iec60204.document-list (17.3: a drawn page without a title is not listed with number and title).

Parked: checks that need IEC 60445, 81346, 61082-1, 62023 or 62027 (none is on file; no check may claim them). Start them only when private summaries exist in handoff/norms/. Not judged anywhere: the form of documents, designation syntax, parts list class B.

Traps:
- A new ProblemKind needs the lib.rs table, ALL count, severity, label (28 characters at most: the app flag title test), key, a design.rs family and a motor_starter.rs needs_more entry.
- Standards list pictures: the list is an inner scroll area; scroll at the panel x (1100 at 1366, 1700 at 1920) until the row shows.
- Evidence: qa/pr<N>-<sha8>/ on the mount only, with HEAD.txt, MAIN.txt, golden.txt, compare.txt, README, new scenario on head and clean main at both sizes, gate on both sides; no logs, results.json or app.log. Golden changes need the PR body line "Golden outputs changed: <files>, reason: <why>" and the label golden-outputs-change. PR bodies start with the attribution lines the reviewer gives.
- Background evidence chains die when the turn ends: poll with sleep inside the turn. Disk: scripts/free-disk.sh.
- Run tests with CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0.
