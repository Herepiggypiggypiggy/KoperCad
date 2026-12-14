# Windows test run

One script runs everything on Windows that a machine can check: `scripts/windows-test.ps1`. It is per
user and needs no admin rights (it warns if PowerShell is elevated, because then a "no admin needed"
result means nothing). Nothing is written outside `%LOCALAPPDATA%\KoperCAD-tests` (scratch, deleted at
the end) and the results folder.

```
powershell -ExecutionPolicy Bypass -File scripts\windows-test.ps1                     # Quick
powershell -ExecutionPolicy Bypass -File scripts\windows-test.ps1 -Mode Install       # installer, update, uninstall
powershell -ExecutionPolicy Bypass -File scripts\windows-test.ps1 -Mode Full -Slow    # every scenario, hours
powershell -ExecutionPolicy Bypass -File scripts\windows-test.ps1 -Mode Soak -SoakHours 20
```

The script can be fetched without git: `Invoke-WebRequest https://raw.githubusercontent.com/Herepiggypiggypiggy/kopercad/main/scripts/windows-test.ps1 -OutFile windows-test.ps1`.

Results go to `Documents\KoperCAD-tests\results\<time>\` (`summary.md`, `results.json`, per-run QA
reports with screenshots, `windows-test.log`) and one zip next to that folder. Exit code 0 when nothing
failed, 1 otherwise. Skipped checks say why in the table.

## What runs by itself

| Mode | Checks | Time |
|---|---|---|
| all | Machine facts (Windows build, GPU and driver, screen, display scale), runs as standard user, real GPU present | seconds |
| Quick | Newest build (`latest-build` branch) and the source of its commit; `kopercad-cli` runs; app starts, names a hardware graphics adapter, closes on request; examples built and exported to PDF/xlsx/CSV on a path with spaces; real Excel opens the CSV and xlsx (when Excel is installed); font pack installs per user; curated QA scenarios at 1366x768 and 1920x1080 (workspaces, menus, command search, Escape paths, heat, 3D, grid dots); frame times and a frame budget when `-ScaleProject target\scale600.novo` is given | 20 to 40 min |
| Install | Installer checksum; silent per-user install with no UAC (a hang is reported); file association in HKCU only; Start menu entries; installed and safe-graphics start; update over a running copy; uninstall cleans up | 5 min |
| Full | Every non-slow scenario at both sizes (`-Slow` adds the sweeps) | hours, run overnight |
| Soak | One GUI session of mixed work for `-SoakHours`, memory and handles of `kopercad.exe` sampled every minute, fails on over 25 % growth after minute 10 | the hours given |

Install mode needs the installer: `-Installer <path to setup.exe>`, or the public copy
`releases/download/experimental/KoperCAD-setup.exe`, which the "Windows installer" workflow publishes when it is
started by hand on main; the asset is labelled "unsigned, unverified" and the experimental rebuild keeps it (release candidate installers are drafts and cannot be downloaded without signing in).
Without an installer every INS check is reported as skipped, never as passed.

Install mode refuses when KoperCAD is already installed for the account (the installer shares one
uninstall entry, so the test would replace your install). Use a fresh Windows account, or `-IAcceptReplace`.

## What stays manual, and why

1. **Look and feel.** The scenarios check layout rules and blank pictures, not taste.
2. **One real job end to end** (readiness plan exit criterion 1).
3. **Other display scales.** Windows changes scale only through Settings and a sign-out; the script records
   the scale it ran at. Run Quick again at 125, 150 and 200 %.
4. **Physical keyboard** for F10, Escape and Alt: the scenarios send keys inside the process.
5. **Browser-downloaded files:** SmartScreen and antivirus on a file marked from the internet.
6. **Installer wizard pages and the uninstall data question:** the silent run skips both.
7. **Third-party material that needs your accounts or licences:** supplier browser, PARTcommunity,
   RiTherm, openEMS.
8. **The 600-page project for frame times** is not shipped; it needs to be produced once
   (`scripts/qa-generate.sh` on a machine with Rust, or a CI asset) and passed with `-ScaleProject`.

## Human checklist (target under an hour, after the script)

1. Open the zip's `summary.md`; read the failures first (2 min).
2. Double-click the desktop shortcut, then double-click a `.kopercad` file in Explorer (2 min).
3. Press F10 and Escape on the real keyboard in a menu, a floating window and a dialog (3 min).
4. Switch Windows display scale to 150 %, sign out and in, run Quick again, look at the Schematic,
   Cabinet and 3D workspaces (15 min including the run in the background).
5. Do one real job: a page of your own work, wire it, assign parts, print a PDF, look at it (30 min).
6. Note everything that looks wrong in the thread; screenshots are in the zip for the automatic part.

## Running it unattended

A session with Remote Control on the PC can run `windows-test.ps1 -Mode Quick` then
`-Mode Install -IAcceptReplace` (if replacing the install is fine), read `summary.md` from the results
folder and report. Soak and Full are best started in the evening.

Note: scenario 21504 (grid dots at scale 1.25) forces its scale with a Linux-only variable, so Quick runs it only on a 125 % screen and skips it otherwise.
