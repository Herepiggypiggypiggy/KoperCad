# Unreleased

Nothing yet after v0.1.0-rc6. Add a line here for each change a tester will notice, then move the
lines into `v0.1.0-<next>.md` when the next release candidate is cut.

(Earlier contents of this file, wire-rule, I/O import and cable-length items, shipped in the
rc3 builds and are in `v0.1.0-rc3.md` or the history of this file.)

## Install, update and launcher fixes (not tested on real Windows)

- **Uninstalling with "remove data" no longer deletes whole folders.** It removes only the files KoperCAD made. It removes settings and key bindings, installed add-ons, the saved AI and TraceParts keys, supplier sign-ins, logs and caches. It keeps your projects, recovery copies and unsaved projects, everything you made (parts, macros, custom devices, report designs, controller profiles, crane configurations, enclosure and cooling lists, placing rules, pin templates, the ETIM model, lesson progress and drawings, fonts, lessons and cogs), your signing keys, parts library, the publishers, suppliers and cogs you trust, unknown files and the old `%LOCALAPPDATA%\NovoElectric` folder. To delete what is kept, open `%APPDATA%\KoperCAD` and `%LOCALAPPDATA%\KoperCAD`. The same is available as `kopercad-cli remove-user-data` (`--dry-run` only lists).
- **Builds made on your own PC** (`build-local.ps1`) and the zip cross-built on Linux now include `WebView2Loader.dll`; without it the program could not start. The released installer and zip were not affected.
- **The "latest" launchers never leave a half-emptied folder.** If KoperCAD is running during an update, the old build stays whole and the update is retried at the next start.
- **Installer:** when PowerShell is blocked and KoperCAD is still running, the installer says so and asks you to close it (Retry or Cancel) instead of a generic locked-file message.
- Opening a folder as a project says it is a folder. `kopercad-cli ask-claude-eval --help` works. THIRD_PARTY_NOTICES.txt lists all 307 crates (it listed 222).
- Every release now names the **project file schema** it writes (currently 3).
- The guide covers the Unblock tick, AppLocker and Smart App Control PCs (use the portable zip), Controlled folder access, OneDrive and network shares (keep projects local), moving settings to another PC and updating the portable zip.

## Start-up and experimental builds (PR #1580)

- **Windows: DirectX 12 is tried before Vulkan** for the same graphics adapter. This changes the graphics path of every Windows user and is **not tested on real Windows hardware yet**. It follows a hardware report: on an Intel UHD laptop (driver 31.0.101.2125) the Vulkan path crashed the whole program with no window and no message, while DirectX 12 and safe graphics started fine. Help > About and Copy problem report show the adapter and backend in use.
- **A start that never draws its window is noticed.** KoperCAD leaves a marker while it starts; if the last start died (or was ended in Task Manager), the next start asks "Start with safe graphics now?" and tries the adapter that was in use last from then on. An adapter that later reaches the first frames is trusted again. Help > About lists adapters tried last. A crash inside the graphics driver itself still cannot be caught; the log shows which adapter step was running.
- Experimental zip: now with `run.cmd`, `run-safe-graphics.cmd` and readmes; the duplicate `novoelectric.exe` and the 74 MB canvas demo are gone (the demo is a separate file on the release page). `run-latest.ps1`, `setup-new-pc.ps1` and `build-local.ps1` need no GitHub sign-in any more.

## Installer closes a running KoperCAD (not tested on real Windows)

Installing an update or uninstalling now closes a running KoperCAD of the install folder
(`%LOCALAPPDATA%\Programs\KoperCAD`) first. If you have unsaved changes KoperCAD asks first: answer
within a minute (ten seconds in a silent install) or the installer ends it, and your recovery copy is
offered at the next start. **Save your project first.** A portable copy in another folder is not touched.
If company policy blocks PowerShell, the installer falls back to the old behaviour (a locked
`kopercad.exe`: close KoperCAD by hand). The script was built by CI but has not run on real Windows
hardware: report problems with Help > Copy problem report.

## Startup loading screen

- KoperCAD opens with a loading screen: the logo, an animated cabinet and a loading bar that follows the steps of the start. It closes when the main window is drawn. `KOPERCAD_SPLASH=0` turns it off.
- **Windows: the flicker while starting a maximized window is fixed in code, not yet tried on Windows.** The window was maximized while still hidden, which Windows shows and hides again; it is now maximized once it is on screen.
