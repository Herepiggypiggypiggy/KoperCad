# PR 2092 evidence, round 2 (code head 62ddd9cf)

HEAD.txt: full sha. Files:
- `cross-built-gnu-zip.txt`: a real `scripts/cross-build-windows.sh zip` (GNU target, release) passes `check-windows-imports.sh`; the same zip without `WebView2Loader.dll` fails (exit 1). The zip was built from da707331, which differs from this head only in workflow files and `macro_actions.rs` (no Rust that affects imports).
- `real-zips-msvc.txt`: the live `experimental` zip and the newest release portable zip I could read (rc10, draft) both pass. NB: the experimental `kopercad.exe` is 98.6 MB, so the 100 MB git file limit has only about 1.4 MB headroom.
- `schema-and-notices.txt`: `schema-version.sh` plain (prints 3) and `--append` run twice (adds one line, idempotent); `tools/third-party-notices.py --check` exits 0. `licences.txt`: licence expressions of all 307 crates. Copyleft: `option-ext` is MPL-2.0 (file-level, unmodified), `self_cell` is `Apache-2.0 OR GPL-2.0-only` (Apache elected). No GPL-only, LGPL or AGPL crate.
- `merged-2090-*`: scenarios 310 and 223 at both sizes on a throw-away merge of this head with #2090 (`claude/import-followups-p-t-m-o`): all pass. #2090's one-toast fix wins; this PR no longer touches `macro_actions.rs`, so there is no conflict. Scenario 310 on this PR alone stays red until #2090 merges.
- `../pr2092-56e8bfdb/`: earlier pictures for scenarios 7370 and 7411 (stale-scenario fixes). No app code that those scenarios use changed since.
