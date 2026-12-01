# PR 2154 evidence, source at git f8ff5caf53

Code head f8ff5caf5364f44559a28bbf8ceca633e30eba7c (HEAD.txt). Binary rebuilt. Scenarios at 1366x768 and 1920x1080 with check_layout.

| Scenario | This head | Main origin/main (01d2af6a) |
| --- | --- | --- |
| 2059 tiny STEP refused in words (new guard) | pass at both sizes | fails at both sizes (Create closes, no message) |
| 196* (includes 1960, 1961, 1962 STEP cards) | 12 of 12 pass | not needed: same steps pass |
| 16175 CSV over 5000 mm | pass at both sizes | passes |
| 1962 STEP alone | pass at both sizes | passes |

The two S4 findings in the 196* run come from scenario 19691 (3D heat shell result): a possible-overlap notice from check_layout, not a failed step, and not near this change.
Unit tests: a_solid_too_small_or_too_big_for_an_enclosure_is_refused_with_its_size and the_makers_real_solid_still_reads; clippy -D warnings clean. The list editor changes (minimum 1 mm, plate warning) have no scenario: they need typing in drag fields, which the harness cannot do.
Reports: report-*.md; picture: the *.jpg.
