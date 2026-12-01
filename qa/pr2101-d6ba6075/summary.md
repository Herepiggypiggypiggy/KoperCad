# PR 2101 evidence

Head code d6ba6075024d848996058f7a41d7c012a443d497 (HEAD.txt), source at git d6ba6075, 1366x768 and 1920x1080.

- Sweeps on code d6ba6075 (before this evidence commit): `--only reports` 38 of 38 pass (head 25a3d82d, code-identical), bench 30 of 30, clean main 399d31b 38 of 38.
- Scenarios 2178, 2179, 2180 at both sizes: 6 of 6 pass on head (report.md).
- Guards: 2179 (last table rows, scroll) and 2178 (deleting the generated page "60 Wire production" from the Pages list by Delete page) fail on main; 2178 also fails with only the `outline.rs` delete-page check reverted (`main-2178-...` shot shows the refusal). 2180 is shown by before/after pictures of the bench pane: `main-2180-...` has two question marks, head has one.
- `cargo test -p novo-reports -p novo-app`: all pass (2544 in novo-app). A full `--workspace` run could not link novo-interop on this runner (disk), CI runs it.
- Where to find: Reports > Labels (all tables under one scroll bar); Pages list, right-click or Ctrl+K "Delete page" on a generated page; Reports > bench output pane (one "?", Size/fill-in counts agree, 24 mm tape in the stock list).
