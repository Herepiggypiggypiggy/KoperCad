# Parts docked PR evidence, source at git 4d334648f4782db4923f960a3a511e878fb7155d

Head: 11 runs, 0 failed, check_layout in each. 20918 (1366x768) and 20919 (1920x1080) dock Parts to the right, expect no empty detail pane
("No part picked" must be gone), pick a row and expect the detail ("Use for selected device"). Pictures: shots-head/*docked-table, *docked-picked
show the table keeping its four columns and the detail below it. Regression: 20914/20915 (toolbar), 186724, 1584, 1862, 186710 pass.
Clean main: program built from the crates/ sources of origin/main at merge-base 697473b245618fa97429e6c5e5b95c66c52e0d68 (head's crates/ replaced by main's, scenarios kept; the report's
"source at git" line therefore shows the work tree HEAD). Both new scenarios FAIL there (report-main.md, shots-main/): the empty detail pane takes
the width and the table is squeezed.
