# Evidence: heat-up-only project saves its estimate

source at git 39991067e443ab10a721cba2c2144b4990e36291

- 2065 (new) passes at 1366x768 and 1920x1080 with check_layout: head/report.md
- 2063 (saved result is the solver run) still passes at both sizes: regress/report.md
- Guard: 2065 fails on clean main ad13d132308abf731a01abad5af5f0e1d4f48b7e (no "Saved result" after reopen): baseline/report.md
