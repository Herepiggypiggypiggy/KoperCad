# Crane option matrix and privacy screen (lane L8 and L9)

The crane project wizard (`addons/crane-kit/pack/data/wizards/configure-crane-std.wizard.toml`) is the option
space. `crates/novo-tests/tests/crane_matrix.rs` reads its fields (every choice and toggle, plus a few counts),
runs the real generator (`novo_examples::crane_profile::run::run`, the call the app makes), draws each project
with `build_spec` and runs the gate on it.

| Test | What it runs |
| --- | --- |
| `exhaustive_pairs_part_1..4_...` | per project kind a covering array: every pair of answers of two fields appears in one combination. A pull request runs one kind (rotating with `CRANE_MATRIX_SEED`), the nightly run all eight. The set is dealt over four tests so that none runs long. |
| `random_combinations_...` | seeded random combinations over the whole space (12 on a pull request, 300 nightly). |
| `golden_design_reports_...` | five named combinations, design report and page list compared with `tests/crane_golden/*.md`. `UPDATE_GOLDEN=1` rewrites them; the diff is the review. |
| `the_pair_set_covers_...`, `the_option_space_...` | the enumeration itself: it must keep covering the wizard. |

Knobs: `CRANE_MATRIX_FULL=1` (nightly size), `CRANE_MATRIX_RANDOM`, `CRANE_MATRIX_SEED`,
`CRANE_MATRIX_REPORT=<file>` (one line per combination, worst combination per finding kind).

## What fails

* **Hard** (always a failure): the wizard refuses what it offered, the generator errors or panics, a tag is
  unresolved, the spec does not parse or draw. A generator refusal is shrunk to the smallest answer change that
  still causes it (printed as `smallest failing change`). Refusals already known are listed in
  `tests/crane_golden/known-refusals.txt` and count as findings.
* **Gate findings** per combination, by kind (`UnconnectedPin/Warning`, `WireOverlap/Warning`, `Undrawn/Error` ...)
  must not exceed `tests/crane_golden/gate-ratchet.toml`. The ratchet only goes down: fix, rerun the full run,
  write the new worst values. The gate is `gate()` in the test: lane P's generated-project gate
  (`gate/<code>/<level>`: open pins, unfed circuits, overlaps, diagonals, page order) plus the design checks of `novo_checks::check`.

## Nightly

`.github/workflows/crane-matrix.yml`, nightly (started at 21:05 UTC, fallback schedule 22:20), also by hand (Actions > Crane option matrix > Run workflow, any
branch, optional seed). A red night opens "Nightly crane matrix red <date>".

## Privacy screen (`crane_privacy.rs`)

Scans the crane kit, the generator's profile data, the crane checks, the golden files and the text a generated
project consists of (spec texts, design report, lists, names).

1. Shape rules in the repository: e-mail addresses, telephone numbers, drive and share paths, user folders.
2. A term list for customers, sites and people that exists ONLY on the private project mount
   (`KOPERCAD_PRIVACY_TERMS`, no default; the path is set in the configuration of the machine that runs it). One term per line, or
   `sha256:<hex>` of the term with everything but letters and digits removed and lower-cased. A hit fails with the file
   name and "contains a listed term", never the term. Without the list the screen says it skipped; the nightly
   run on the project mount (cloud thread, before every push of crane work) sets `KOPERCAD_PRIVACY_REQUIRED=1`.
   Hosted CI never sees the list.

Not scanned yet: metadata of PDF, spreadsheet, GLB and image files (author, creator, title, node names, text chunks).
The repository holds none for the crane work; add the scan when the first such file is committed. A failure prints the
file and line and the kind of hit, never the term, and the test writes no hit or term into a file or artifact.

The list files are never copied into a runner workspace or uploaded as an artifact. `KOPERCAD_PRIVACY_REQUIRED=1` is set only on the machine that holds the list, never on a hosted runner.
