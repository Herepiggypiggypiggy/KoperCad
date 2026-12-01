# Progress

- 2026-10-22: PR 1 pushed (see HANDOFF.md). Linux QA at 1366x768 and 1920x1080 (scenario 76) passes.

## Only real Windows can prove
1. Installer: no UAC prompt; per-user install; Start menu has KoperCAD and "KoperCAD (safe graphics)"; uninstall asks about settings and leaves projects.
2. Upgrade over a running copy closes it (CloseApplications) and leaves one shortcut.
3. Portable zip: `kopercad.portable` makes settings and logs land in `data\` next to the exe, nothing in %LOCALAPPDATA%.
4. `--safe-graphics` picks the Basic Render Driver (WARP) on a real Windows PC and the app is usable.
5. Double-click a .kopercad / .novo file opens it after choosing the association task.
6. HiDPI 150% and 200% laptop screens; no console flash on start (windows subsystem).
6b. Updating over a running copy with unsaved work: CloseApplications asks the app to close; confirm the unsaved-project prompt or recovery offer still appears.
- 2026-10-23: PR 2 (update check, installer script tests, scenarios 210/211). 12 unit tests pass, clippy clean, QA 4 runs 0 failed. Windows-only list above still stands, plus: Check for updates against real GitHub from a Windows PC behind a proxy.

- 2026-10-26: clean-profile pass, PR #1515 (installer CI extended, two uninstall fixes). Installer job green on 9c01d91.

## latest-build branch holds a zip (2026-12-01)
The live experimental `kopercad.exe` was 98.6 MB, 1.4 MB under GitHub's 100 MB file limit, so the `latest-build` branch would have frozen within a few builds. The branch now commits `kopercad-latest.zip` (about 46 MB, exe + cli compressed); `run.cmd` unpacks it into `app\` with tar.exe (PowerShell Expand-Archive fallback), `run-safe-graphics.cmd` and `import-parts.cmd` read `app\`. Job summary shows the headroom; warning from 80 MB. Chosen over a release-asset-only flow because git clones keep working and nothing needs admin rights. Not run on Windows: run.cmd unpack, run-safe-graphics.cmd, import-parts.cmd from a fresh clone and from an old clone that still tracked kopercad.exe.
## INS fixes from the role-A feature tests (2026-12-01)
Branch claude/project-thread-821aow. Done: GNU builds ship `WebView2Loader.dll` (`scripts/cross-build-windows.sh zip`, `build-local.ps1`) and `scripts/check-windows-imports.sh` fails a zip whose exe imports a DLL that is neither a Windows system DLL nor beside it (run in the experimental publish job and the release job); `run-latest.ps1` and `build-local.ps1` use `Swap-Build` (rename `current` first, roll back on failure; INS-068); release notes get a "Project file schema N" line from `scripts/schema-version.sh` (release job and Set release notes, INS-093); installer reports a blocked PowerShell close step and asks for a manual close when the exe is locked (INS-030); a folder given as project says "is a folder" (INS-148); `ask-claude-eval --help` exits 0; THIRD_PARTY_NOTICES.txt regenerated (307 crates) and CI lint runs `tools/third-party-notices.py --check`; README/manual: Unblock, AppLocker/Smart App Control, Controlled folder access, OneDrive and shares, moving settings, portable update; size-guard headroom in the experimental job summary. Start QA: 7370 and 7411 were stale (hint now behind the "?"); 310 was a real bug (the parts offer replaced the "now wire its outputs" status line), fixed in macro_actions.rs.
## Windows-only list (nothing below was run on Windows)
1. `scripts\build-local.ps1 -NoLaunch`, then `dir %LOCALAPPDATA%\NovoElectric\experimental\current` shows kopercad.exe + WebView2Loader.dll, and the app starts and opens the supplier browser.
2. Start KoperCAD from the latest shortcut, make a newer release available (or edit build-info.json `built` back), start the shortcut again: `current` stays whole, no `current.previous` left, update happens after closing.
3. Run the installer with PowerShell blocked (AppLocker script rule or `powershell.exe` renamed) over a running KoperCAD: the Retry/Cancel box appears; Retry after closing proceeds. Silent run exits with the message.
4. Unblock tick, AppLocker/Smart App Control, OneDrive documents: wording in README matches what Windows shows.
5. Trigger "Windows installer" workflow (Actions > Windows installer > Run workflow, last run 2026-11-06) to refresh INS-085..090 proofs; needs a maintainer with Actions rights.

## INS Test B findings (2026-12-01, branch claude/ins-b-fixes)
Fixed by reading, Linux checks where possible: B1 quoted paths in `latest-build/run.cmd` and `portable/run.cmd`; B2 the installer always checks the lock after the close step (also `kopercad-cli.exe`) and offers Retry; B3 and B13 `check-windows-imports.sh` fails when it inspected no exe, reports a non-zip with exit 2, and no longer allows `vcruntime140`/`msvcp140`; B4 `third-party-notices.py` rejects unknown flags (no rewrite); B5 `schema-version.sh` usage and missing-file errors; B6 CLI errors start with `kopercad-cli:`; B7 `run-latest.ps1` shows a message when %LOCALAPPDATA% is unusable and when an old copy is 14 days or more stale; B8 launcher lock (mutex) and no garbage stamp; B9 `install-desktop-shortcut.ps1` says to close a running launcher; B10 packaging test deny list covers `{commonpf*}`, `{auto*}`, `HKA`, `{cf*}` and more; B11 the old ProgID is removed only with the file-type task; B12 update check names a web page answer, and the proxy limit (env proxy only).
Not done: B12 reading the Windows system proxy or PAC (needs a Windows proxy to test; the message now says what to do).
Windows-only checks to add to the list: (a) a folder name with `&` (e.g. `R&D`) for `run.cmd` of the portable zip and the latest-build clone, start and failure paths; (b) installer update with PowerShell running but an 8.3 short profile path, and with `kopercad-cli.exe` running: Retry box appears; (c) `run-latest.ps1` with `%LOCALAPPDATA%` unset or pointing to an unreachable share: message box; two double-clicks at once: no wiped download, one update; an HTML answer for build-info.json: no stamp written; (d) upgrade from an old install with the file-type task unticked: `.novo` keeps its icon; (e) `install-desktop-shortcut.ps1` while a launcher runs: readable message.
