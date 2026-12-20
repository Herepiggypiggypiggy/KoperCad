# KOP-410 Teach it + Koper thesis + self-check: roadmap

Scope (handoff/lessons-koper/SPLIT.md, docs/learning/CURRICULUM.md): ids `kop410-<slug>`, `koper-thesis`, `koper-selfcheck`; QA 4500-4509 (course) and 4510-4519 (thesis, self-check).

## Done (draft status, one PR)
- kop410-write-a-lesson (4500), kop410-pass-the-gates (4501), kop410-run-a-review-for-a-junior (4502)
- koper-thesis (4510, kind capstone, grade calcs/safety/cabinet/heat/checks), koper-selfcheck (4511, kind selfcheck, grade safety/heat)
- paths kop-410 and koper-thesis, programmes.toml KOP-410 path + koper capstone/selfcheck, baseline, claims tests

## Next
1. Land after PR 2896 (koper track): track + repo_lessons.rs hunk is copied from it, identical.
2. Flip `status = "ready"` (all five) when the other Koper courses land and the walk is clean at both sizes.
3. Replace the thesis cost, rationale and human-review steps when the engine gets them (GAPS below).
4. Add `needs` to KOP-401 lessons once they are merged (kop410-write-a-lesson has none today).

## GAPS reported (not hidden)
- No prices anywhere (parts list has no price column): thesis cost step is manual.
- No engine reads a written rationale or a human review: thesis steps are manual.
- Gates: calcs fails on every clean example (it needs electrical inputs on every circuit); safety needs a function. The clean motor starter meets safety and heat only (claims_kop410_tests). A blank project meets none of calcs/safety/cabinet/heat.
- Lead capstone stub already passes at once on a blank page (checks gate is true when empty).
- Design review window picker names the example "Pump station (example)" (KOP-401 text says "Motor starter"; check wording).
- A user lessons folder has no tracks.toml/registry.json: CLI gates need a checkout `assets/lessons` (taught in pass-the-gates).
