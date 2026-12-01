# QA PR 2016 at 6f1e217c

Pictures: `/mnt/project-files/qa/pr2016-6f1e217c/`.

- 20160-pages-and-coil-click at 1366x768 and 20161-pages-1920 at 1920x1080: pass, 0 findings, check_layout clean. Shows: "Contents and reports 8 pages" over 8 rows, New page after "1 Main circuit" becomes `1a` between 1 and 2, Page Properties refuses `3.4` ("a dot is reserved for page.column references", form stays open), filter `+CAB` lists the drawn pages of that cabinet.
- Not covered by a scenario (unit tests only): Delete on a focused page row asks (the Pages flyout closes when a row is clicked, so the key never reaches the tree in the 1366 flyout), paste in place, R on free text, delete corner, coil centre click, drawer shift, row wheel, 3p in Place from a list, NFPA symbols.
- Workspace: `cargo clippy --workspace --all-targets -D warnings` clean; `cargo test --workspace --no-fail-fast` all ok at this head.
- Baseline on clean main: not run; both scenarios check new behaviour, so on main they fail by design (page 3 listed between 1 and 2, no `1a`).
