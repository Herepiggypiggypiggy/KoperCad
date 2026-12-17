# Windows test automation

Scope: one per-user PowerShell entry point (`scripts/windows-test.ps1`) that downloads the newest build, runs every Windows-only check a machine can do and writes a report and zip; plus a short human checklist (`docs/testing/windows-test.md`).

Done: script (Quick, Install, Full, Soak), doc, handoff.
Next: run it for real on the owner's laptop (Remote Control thread), fix what the first real run shows (the script was written without a Windows or PowerShell available: untested); produce a `scale600.novo` asset so frame times run by default; set real frame budgets with the perf lane; add `-Scale` style runs if a per-user way to set display scale is found.
Open questions: is replacing the installed copy fine for Install mode on his laptop? Where should scale600.novo live?
