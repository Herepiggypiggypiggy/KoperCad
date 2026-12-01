# PR 2104: head vs clean main

Clean main: a028cd72abb9b7fdfab76f7ca99bd1c48cb7afca (baseline of 2026-12-01; main has since moved to 9b9a2bb3 with PR 2086 merged, which does not touch Calculations scenarios). PR source: 47850bfcdc745acfbcdf234504ff74246f76bcc4.
Scenarios whose name or title contains: 9104 (new), calc, standard, check. Both sizes.

Scenarios run on both: 68 (scenario x size). Same result: 68. Different: 0.
Failing on both (pre-existing): 11
Only on head (new or only-on-this-branch): [('91040-calculations-help-and-tables-button', '1366x768'), ('91040-calculations-help-and-tables-button', '1920x1080'), ('91041-calculations-load-tables', '1366x768'), ('91041-calculations-load-tables', '1920x1080'), ('91042-duplicate-terminals-open-under-refuse', '1366x768'), ('91042-duplicate-terminals-open-under-refuse', '1920x1080')]
Failing on both:
  1580-controller-import-wizard 1366x768
  1580-controller-import-wizard 1920x1080
  2413-pin-names-company-templates-1920 1920x1080
  36-run-card-checks-fixture 1366x768
  36-run-card-checks-fixture 1920x1080
  37-run-card-checks-1920 1366x768
  37-run-card-checks-1920 1920x1080
  7371-project-centre 1366x768
  7371-project-centre 1920x1080
  7391-help-popups-open 1366x768
  7391b-help-popups-open-1920 1920x1080
