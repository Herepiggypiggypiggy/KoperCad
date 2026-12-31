# Files, formats and backups

## Where things are

Everything is in your own user profile and nothing needs administrator rights.

| What | Where |
| --- | --- |
| Projects | `Documents\KoperCAD` (or `Documents\NovoElectric` if you used an earlier build) |
| Settings, parts catalogue, key map, templates | `%APPDATA%\KoperCAD` |
| Recovery copies (autosave) | `%LOCALAPPDATA%\KoperCAD\recovery` |
| Log and crash reports | `%LOCALAPPDATA%\KoperCAD\logs` (Help > Open log folder) |
| This manual, written when you open it | `%LOCALAPPDATA%\KoperCAD\manual` |

## Backups of a project

Each save keeps a whole copy of the project file, at most one every two minutes: the newest 30, then one a day for 30 days. They are in your own profile, on Windows under `%LOCALAPPDATA%\KoperCAD\backups`, one folder for each project file, named after it. Open the list with Ctrl+K, "Backups". When a file is too damaged to open, the message names its folder: each copy in it is an ordinary project file.

## File types

| Extension | What it is |
| --- | --- |
| `.kopercad` | A project: one SQLite file with pages, devices, wires, parts, revisions and commissioning data. Copy it, mail it, back it up like any file. |
| `.novo` | A project from before the rename. Still opens. |
| `.kcfield` | A field file: commissioning results and Build mode ticks, exchanged between desk and tablet. It holds no drawing. |
| `.pdf`, `.xlsx`, `.csv` | Exports: drawings, reports, label and bench data |
| `.aml` | AutomationML: exported from and imported into a project (an import only adds). A CAEX file saved as `.xml` is read the same way. |
| `.epj`, `.emp` | EPLAN: a PXF project file (`.epj`) written for EPLAN to import, and read back; `.emp` (an EPLAN page macro) and `.xml` are read by the same import. The written PXF has not been opened in a real EPLAN yet. |
| `.kcmacro`, `.kcmacropack` | One macro, or a pack of macros with their folders. |
| `.kcpl` | A parts library bundle: parts, their data and models, to move between computers. |
| `.kcaddon` | An add-on package, signed or unsigned. |
| `.json` | A language file for the interface. |
| `.dwg` | Read through a free converter on your computer (LibreDWG's `dwg2dxf` or the ODA File Converter) that turns it into DXF; KoperCAD never bundles one. |
| `.dxf`, `.step` | DXF: imported as a background and exported per page or as a wiring plan. STEP: imported for part shapes and exported for the cabinet. |

## Compatibility promises

- A newer build opens older files. Before the first write the old file is copied to `<file>.v<old>.bak`.
- An older build **refuses** a file from a newer build, in words, without touching it.
- A save is designed not to leave half a file: after a crash or power cut you get the previous save or the new one. A test that kills the program at staggered moments while it saves checks this (`compat_v0_1`); it has been run on Linux only.
- A write-protected file opens read-only (title says so, Save is disabled; use Save as).
- A damaged file is never edited. The program salvages what it can into `<name>.recovered.kopercad` beside it, opens that, and shows "Recovered copy: check every page" until you confirm.

The full text is in `docs/FILE-COMPATIBILITY.md`.

## Import and export

File > Import… (the Import centre, which lists what it brings in by purpose): DXF and DWG backgrounds, EPLAN and crane projects, AutomationML, controller profiles, parts tables, folders and CAD parts exports, spreadsheets, PLC tags. File > Export… (the Export centre, which lists every format by purpose): PDF (whole set, one page, variant), DXF, STEP of the cabinet, reports, handover package, PLC lists, print preview.

A parts table may give conductor sizes in American units (`14 AWG`, `#14`, `4/0 AWG`, `22-10 AWG`, `250 kcmil`, or plain numbers under a header `[AWG]`). They are converted to mm² with the standard AWG formula and the preview names the converted value on each row; a size that is not an AWG size is left unknown with a warning.

## Command line and Python

`kopercad-cli` reads a project without opening the app (it never writes to the project): checks, reports, PDF export, comparison of revisions. Run `kopercad-cli --help`. `kopercad-cli manual <folder>` writes this manual to a folder. The Python module `kopercad` scripts the same functions.
