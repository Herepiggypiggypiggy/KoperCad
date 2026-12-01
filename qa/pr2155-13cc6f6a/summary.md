# PR 2155 evidence (code 13cc6f6a16, both sizes)

- Scenario 2239 (new), 1366x768 and 1920x1080: pass, 0 findings. It answers the save dialog with /tmp/kc2239/chosen-labels.pdf and .csv and expects both files there.
- Baseline on clean main 1b28910e: scenario 2239 fails at both sizes (files missing; main writes beside the project). It is a real guard.
- Not run here: full workspace tests (do not fit on the runner; CI runs them). Bench and workshop app tests pass (23).
- Where to find it: Reports > Bench output... > Labels > Export label sheets (PDF) / P-touch CSV.
