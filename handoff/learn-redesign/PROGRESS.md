# Learn redesign: progress
- 2026-12-10: design approved by the owner (draft7 level, draft4 home, draft6 all lessons, draft5 s3 course). Built home, level, course pages, Learn chip, start card. QA 27360 passes at 1366x768 and 1920x1080.

## 2026-12-14 follow-up: All lessons restyle
- All lessons page now `space_all` (space_pages.rs): search, level chips with metal dots, rows grouped by topic with level dot and tag, footer buttons kept. Old suite list, rail and Programme page removed; the capstone "gates met n/m" list moved to the level page details panel (`gate_list`).
- Scenario 27362 guards it (27360 now returns with the back button "Learn"). Tests nav_tests adjusted; two old list tests removed.
