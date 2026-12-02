# Evidence: ParaView export of a not-converged run, failed-write test

source at git 31b739894fd477c35b96f1f741d2fbc314cb52aa

- 2067 (new) passes at 1366x768 and 1920x1080 with check_layout: head/report.md. It cancels a Quick run part way, clicks ParaView and expects "exported temperatures are not final".
- Guard: 2067 fails on clean main 2e61ee4193eb603af1f40862f3412098c69a7e86 (no warning): baseline/report.md.
- Unit tests in heat_export.rs: a directory where "<stem> heat.vtr" goes is an error that names the path and writes no script; the export line says "(not converged)".
- The warning text itself is checked by the scenario; wording of the first line is checked by a unit test.
