# PR 2177 evidence

Code head 92782244a5f8d6486e31d78856c7801775eb6563 (HEAD.txt); sizes 1366x768 and 1920x1080; check_layout in every run.

- 2062-heat-preview-follows-enclosure-size: pass at both sizes, source at git 92782244a5 (report-2062-head.md), picture in shots/.
- 530-learn-heat-claims (regression, preview summary): pass at both sizes (report-530-head.md).
- Timing that motivated the change (debug build, `novo_thermal::simulate_steady` on the fixtures' enclosures): 4.1 to 4.3 s on most cabinet fixtures (cabinet-cooling-advice 4.2 s), 10.0 s on cabinet-vents-big-flow and cabinet-heat-scale-hot, 11.6 s on cabinet-heat-spec-large; under 0.1 s on small ones.
- No failing-on-main guard: clean main passes 2062 (merged in #2174); this PR changes only where the solve runs, covered by the unit test `the_preview_air_rise_is_solved_off_the_ui_thread_and_older_answers_stand_in`.
