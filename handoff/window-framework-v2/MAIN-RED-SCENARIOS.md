# QA scenarios that fail on main (found 2026-12-05 during PR 2480)

Seen failing identically on clean main (merge base 00d7fab) and on the PR 2480 head, same number of failed runs and findings. Nobody has looked into why; some may be environment-related (cloud Linux, lavapipe, timing). Run one with `scripts/qa.sh --only <name>`.

- 2047-heat-panel-with-line-plot-dock (expects `Along` after a 200 s simulate)
- 20914-parts-toolbar-wraps-when-narrow (expects typed `zq7` in the docked Parts window)
- 20915-parts-toolbar-wraps-when-narrow-1920
- 20918-parts-docked-detail-below-the-table
- 20919-parts-docked-detail-below-the-table-1920
- 23-learn-challenge-solved-1920
- 2495-drawer-resize
- 335-outline-wire-hover-preview
- 5620-controllers-addon
- 59-acceptance-multipage
- 637-3d-move-off-by-default
- 75-3d-heat-vents
- 84-learn-early-note-pages
- 87-centre-rails-on-devices
- 9532-commissioning-failed-import-job-flag
- 98-thin-fan-warning

Reports from that sweep were in /tmp (lost with the container); rerun to get findings.
