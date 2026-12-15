# KOP-404 handoff

- Lessons: assets/lessons/kop404-*/lesson.toml, EN and NL, status `early` (drafts are hidden from the palette). Claims: crates/novo-tests/tests/suite/lesson_kop404_claims.rs (550.2 A vs 250 A, 36 motors, 1368 m, 6 proposed cables, 220.08 A at factor 0.4, plate 54 % and 60 %).
- W37: no norm-derived statement. The Standards step only reads names the program lists (IEC 60204-1, NFPA 79, UL 508A).
- App change: learn/mod.rs `open_lesson_project` gets a `site-plant` arm (before, only roller-door and add-on examples opened; replay passes anyway, only a real-input walk shows it).
- Track `koper` text is identical to the KOP-401 draft PR 2896.
- Gaps: no cost total (cable metres are the cost proxy); plate fill percent is not shown in the app (only "Plate needed"), so the text attributes 54 %/60 % to `kopercad-cli example build`; standards-set selector is the Standards window list.
- Traps: workspace tab clicks do not raise `clicked`, use the view.cabinet / view.3d commands; nav.show_3d needs a selected device; the generator skips `manual` steps via Skip; 1366 and 1920 need different click coordinates (4445 and 4445b); the app shows "Ib 220.08 A".
- Regenerate scenarios 4440-4444 with `kopercad-cli lesson qa <id> --number N` after any lesson edit, then `lesson baseline --update`.
