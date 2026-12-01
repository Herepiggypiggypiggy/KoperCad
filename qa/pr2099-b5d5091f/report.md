# PR 2099 evidence (source at git b5d5091fde36a605b7e933529be23c03f14ab0d9)

Program built from this head. 2 scenarios at 1366x768 and 1920x1080, 0 failed, 0 findings, check_layout in each:
- table-100000-rows.qa (ad hoc, CSV of 100,000 rows generated in /tmp, not committed; same steps as scenario 21): the Rows tab shows "100000 rows: 100000 new, 0 changed" and the dialog stays inside the window.
- 16175-enclosure-csv-over-5000: the import notice sits above the enclosure list.

Found by this run: before the last commit, at 1366x768 the "What the file tells" line (all fields recognised, 100000/100000) ran off the dialog and cut 6 controls off (S3). Fixed with a wrapping line; the same run now has 0 findings.

Baseline: scenario 16175 passes the same on main; the 100,000-row run did not exist before.
Pictures: /mnt/project-files/qa/pr2099-b5d5091f/
