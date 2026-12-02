# Evidence for PR #2268 (Connect from here on a pin; a tall right-click menu scrolls)

Code head: 3630cc885892c878b143f9530c4a830b161db514. Pictures: /mnt/project-files/qa/pr2268-3630cc88/, not committed.

- Where the user finds it: Schematic, right click on a part's pin; the first row is Connect from here and starts a wire there (SCH-301). A right-click menu taller than the window scrolls (SCH-303, the wire menu at 1080 px).
- report.md ("source at git 3630cc88"): 21611 (1366x768) and 21612 (1920x1080) pass with check_layout.
- Guard: both fail on clean main (baseline-main-3d238bae/report-new-scenarios.md): "Connect from here" is not on screen.
- The scrolling has no scenario of its own: the harness cannot make a menu taller than the window reliably. The code only adds a ScrollArea with a maximum height of the window; the menu in the picture is unchanged otherwise.
- Tests: novo-editor suite and the app's context-menu tests pass; clippy -D warnings clean on novo-editor and novo-app.
