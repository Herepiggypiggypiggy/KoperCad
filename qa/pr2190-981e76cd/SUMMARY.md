# PR 2190 evidence: table headers on a narrow page

Source at git 981e76cdcc8d5379a4c0764488b0dfecd56d4c5a (see HEAD.txt). PDF export, no window change.

- `before-main.jpg`: wire list on A4 portrait from clean main: headers cut ("Wire n...", "Potenti...", "Colo...", "m...", "Locati...", "Route l...", "Length ba...", "Torq...").
- `after-fix.jpg`: the same page with the fix: every header whole ("Wire / no.", "Potential", "Colour", "mm²", "Location", "Route / length mm", "Length / basis", "Torque"); the long ones on two lines or slightly smaller. Page heading still cut (separate, listed in the PR).
- Guards fail on main, pass here: novo-pdf `a_wire_list_on_a_narrow_page_does_not_cut_its_headers`, novo-reports `headers_too_wide_for_a_narrow_page_are_set_on_two_lines`.
- novo-reports lib (81), reports and designer tests, novo-pdf generated_pages, gate1, report_pdf, designer_pdf and lib tests pass; golden content-stream tests unchanged; clippy -D warnings clean.
