# Building kit: breaker let-through energy, sources

Used in `crates/novo-examples/src/board/rules.rs` (`LET_THROUGH_6KA`), put on every breaker article of the board planner as `let_through_i2t` (A2s).

Source: Hager technical information, "Appendix 3", tables "B curve circuit breaker energy let-through values" (about page 245) and "C curve circuit breaker energy let-through values" (about page 247), https://download.hager.com/hagergroup.co.uk/files_download/Technical_Information/13%20Appendix_3.pdf . Chart captions say "BS EN 60898", 400 V. The table header reads "Isc (A)" and "I2t (KA2S)"; no breaking capacity in kA is stated on the page.

How it was read (2026-12-24): our own download of the PDF returned an error page (the reviewer's link did too). The rows below come from a page reader that fetched the PDF text, asked twice, with the same answer both times; page numbers are its inference. Nothing was read by us from the original, so by the owner rule of 2026-12-16 the values are `estimated`, not `maker_datasheet`. The page has typos in other rows (for example "33.1.8" in the B 32 A row), which is why only the 6000 A column is used.

6000 A column, kA2s (the code multiplies by 1000). B and C are equal in this column for every rating:

| In (A) | B | C |
|---|---|---|
| 6 | 13 | 13 |
| 10 | 15 | 15 |
| 13 | 18 | 18 |
| 16 | 18 | 18 |
| 20 | 23 | 23 |
| 25 | 23 | 23 |
| 32 | 29 | 29 |
| 40 | 29 | 29 |
| 50 | 37 | 37 |
| 63 | 37 | 37 |

Upgrade: read the table from the original (or a screenshot of the page), then change this file's status to read, or replace the values with a maker part's data sheet.

Each breaker article carries the text property `let_through_i2t_source = "estimated"`, so the Calculations window does not claim a maker value for these figures.
