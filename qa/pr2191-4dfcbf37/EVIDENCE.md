# PR 2191 evidence

Source at git 4dfcbf3736dae63d0198a47705ebf8a46148c9d0 (HEAD.txt); the reports below say "source at git 697473b24", the parent commit, because the 604 run was built from the working tree before the commit (only the scenario file differs). Baseline: clean main 697473b24.
- 604: baseline fails at both sizes (`3D is enabled`, `baseline-main-697473b/`); on this head it passes at 1366x768 and 1920x1080 (`report-604.md`, pictures in `shots/`, the 3D picture shows "Set a mounting plate in the Cabinet to see it in 3D" and the Set up the cabinet button).
- 08-autopilot and 1809-crane-sim-example pass on clean main (`main-passes/`: the five 08 scenarios at both sizes, and 1809 in two further runs); no scenario change needed. No results.json or logs committed.
