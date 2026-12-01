# PR 2057 regressions: head against clean main

Head 3fee93ec9f97bd75bb4ef0372a911cf7085db342 (evidence-only commits on top change no code). Clean main is 53b5acb3c (#2040). Both apps built from source in the same environment.

29 scenarios that open the place palette or Ctrl+K, run on both builds at 1366x768 and 1920x1080 (31 runs per size, since some scenarios declare their own size):
04, 1140, 1141, 140, 17102, 17103, 184, 1851, 1853, 1854, 186712, 20130, 321, 360, 41, 54, 60, 740, 741, 7436, 85, 9810, 9860, 9861, 9870, 9880, 9881, 9882, 9883 (full names in the list the runner used).

| Build | Size | Runs | Failed | Findings |
|---|---|---|---|---|
| head | 1366x768 | 31 | 2 | 1141 `Check against` on screen (S3); 9860 `No project is open` not on screen (S3) |
| head | 1920x1080 | 31 | 2 | the same two |
| main | 1366x768 | 31 | 2 | the same two |
| main | 1920x1080 | 31 | 2 | the same two |

The same two scenarios fail the same way on clean main, so they are pre-existing and not caused by this PR. Nothing else fails on either build, so the place palette resize shows no regression in these scenarios.

Built-in library check: `builtin_library_loads_and_validates` (novo-symbols) runs `validate` on every built-in symbol with the new 400 mm, 100 character and 2000 graphics limits and passes locally; it runs in the workspace test job of CI as well.

## Later fix (head 95a05abd6)

CI found my own unit test `generic_motors_of_different_power_are_not_duplicates` failing at 399569661 (the Duplicates change skipped a whole type group instead of splitting it by rating, and the test's order numbers normalised to the same code). Fixed in 95a05abd6: a same-type group is split by rated power, current and voltage and each rating is judged alone; `novo-parts` tests and clippy pass. That commit touches only `crates/novo-parts/src/quality.rs` and its test. No scenario opens the Duplicates view and the place palette and Ctrl+K code is unchanged since the runs above, so those pictures and the head-versus-main table carry over.
