# PR 2190 evidence: table headers and heading on a narrow page

Source at git cab9104920f4e7277ff680dd6f6b5dff5d28ac6c (see HEAD.txt). PDF export, no window change.

- `before-main.jpg`: wire list on A4 portrait from clean main: headers cut.
- `after-heading.jpg`: same page with the fix: every column header whole, and the page heading on two lines ("Wire list · 19 connections between device pins" / "(supply and PE leads: see Wire production)") instead of cut.
- `after-fix.jpg`: the earlier picture (headers only, kept for comparison).
- Guards fail on main, pass here: novo-pdf `a_wire_list_on_a_narrow_page_does_not_cut_its_headers` (headers, no ellipsis, heading second line), novo-reports `headers_too_wide_for_a_narrow_page_are_set_on_two_lines`.
- novo-reports and all novo-pdf tests pass; golden content-stream tests unchanged; clippy -D warnings clean.
