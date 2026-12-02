# PR 2257 evidence: golden outputs and public items scripts

source at git 4e6adf18594b48ada90fa3645ffd3c4459c9dc99

Scripts, one tester example and docs only; no app change, so no QA scenario run (QA gate is PR 2254).
- golden-outputs.sh --update then --check on this head: 14 hashes match; two runs identical
- public-items.sh before/after on this head: identical (39 crates); a probe pub fn shows as a diff
- cargo fmt --all --check: clean; cargo clippy -p novo-tests --examples -D warnings: clean
