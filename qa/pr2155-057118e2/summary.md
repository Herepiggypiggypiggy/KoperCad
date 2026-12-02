# PR 2155 evidence (code 057118e259, both sizes)

- Scenario 2239 (new), 1366x768 and 1920x1080: pass, 0 findings. It answers the save dialog with ~/kc2239-chosen-labels.pdf and .csv and expects both files there.
- Baseline on clean main 1b28910e (scenario copied in): fails at both sizes, the files are missing because main writes beside the project. It is a real guard.
- The shipped-scenario parse test (novo-cli) passes. Bench and workshop app tests pass (23). Full workspace tests run in CI.
- Where to find it: Reports > Bench output... > Labels > Export label sheets (PDF) / P-touch CSV.
