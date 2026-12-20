# KoperCAD latest build

This branch holds only the newest experimental Windows build of KoperCAD
(unverified: main plus the open pull requests). Every build is a normal commit on top of the
previous one, so a plain `git pull` (or Pull origin in GitHub Desktop) always fast-forwards to
the newest build. If Git ever says "unrelated histories" (only for a clone made before this
change), run once: `git fetch origin latest-build` and `git reset --hard origin/latest-build`.
Each build adds about 50 MB to the history; clone with `--depth 1` to skip it.

Get it once (no admin rights; Git for Windows installs per user):

    git clone --branch latest-build --single-branch --depth 1 https://github.com/Herepiggypiggypiggy/KoperCad.git KoperCAD-latest

Run and update: double-click `run.cmd` in that folder. It fetches the newest
build, resets to it, unpacks `kopercad-latest.zip` into `app\` and starts `app\kopercad.exe`. `BUILD_INFO.txt` lists exactly
what is inside. Your projects live under your user profile, not here.

If no window appears (a crash in the graphics driver), double-click `run-safe-graphics.cmd` (after one `run.cmd`): it starts
the software renderer, slower but needing no graphics driver. KoperCAD also notices such a start and
asks about safe graphics the next time.

## Real part data

Double-click `import-parts.cmd`. It creates `%APPDATA%\KoperCAD\inbox\<maker>\`,
reads the BMEcat, CSV and ZIP files you dropped there, checks every part and adds
them to your parts catalog, then prints a report per maker. Run it again after
each new download. See `docs/PARTS-BULK-IMPORT.md` in the source repository.

## Size limit

This branch holds one file, `kopercad-latest.zip` (the experimental zip: the exe and the command-line
tool, compressed), which `run.cmd` unpacks into `app\`. GitHub refuses a file over 100 MB; the bare
exe had reached 98.6 MB, the zip is about 46 MB. When the zip passes 100 MB the workflow stops updating
this branch (it says so in a warning) and the newest build is only on the `experimental` release.
Each build's job summary shows the zip size and the headroom, and a warning appears from 80 MB.
Use `scripts/run-latest.ps1` or the release page then.
