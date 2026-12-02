# restructure-lane1: Handoff

Branches: `restructure-lane1-docs-index` (#2212), `restructure-lane1-handoff-archive`, `restructure-lane1-architecture`. Never stack; never push after READY.

Resume: `git fetch origin main`, branch from main, check `/tmp`-free: archive candidates are listed by the latest `YYYY-MM-DD` found inside each `handoff/<thread>/` (repo copy and the mount copy), archived when older than 14 days and not linked from outside `handoff/`.

Traps: the repository's git dates for `handoff/` are all the bulk import day, so use dates inside the files. The mount `handoff/` is a separate copy; do not edit it from here. `CLAUDE.md` is coordinator-owned.
