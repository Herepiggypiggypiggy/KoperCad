# ALU-319 Documentation and standards II: course notes

Path `alu-319`, track `aluminium`, orders 3191-3196, all `status = "ready"`, Dutch twins on every title, text and how line, base `@example:pump-station`. No norm values, tables or clauses are quoted; the lessons name only the program's own checks and reports (standards rule, the owner 2026-12-15).
Claims tests: `crates/novo-app/src/app/lesson/claims_alu319_tests.rs`.

| id | teaches (real feature) |
| --- | --- |
| alu-319-document-register | The contents page as a register: document kind, page group and panel columns, add it to the drawing set, which pages are written for you |
| alu-319-marking-and-cover | Front matter, cover and marking pages, whose machine it is |
| alu-319-names-at-scale | Wire numbering scheme, check wire numbers, drawing standard and project rules at project scale |
| alu-319-revision-records | Issue A, unlock, rename, compare, change report, issue B: revisions as records |
| alu-319-standards-record | The IEC 60204-1 check from Check > Standards as a record: notice, verdict words, basis, save the PDF; a pass is a record, not a certificate |
| alu-319-technical-file | Handover package, contents first, document language, what stays yours to write (instructions for use, declaration, risk judgement are never generated) |

## Walk findings and fixes (rule in brackets)
1. technical-file: the handover package is written at once when nothing is open (pump station); steps "the question lists what is open" and "Hand over anyway" described a window that never appears. The ask step is now a reading step that says what it would do when problems are open, and the write step is gone (W6, W5).
2. standards-record: the save step needs the Electrical inputs window closed before the Save PDF button (hand-finished walk presses Escape, then the anchor).
3. Bold typed words in how lines (rules, Add as drawing page) tripped the plain-text ratchet; unbolded (W8).
4. Walk generator: reading steps with a manual reason now press Next, palette steps ("Press Ctrl+K, type X and press Enter") are walked by that input.
Walks 31901 to 31906 pass at 1366x768 and 1920x1080 (stacked panes report S4 overlaps by design).
