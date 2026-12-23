# Siemens PLC library: handoff

Branch `claude/project-thread-h2gzxm`. Data: `addons/plc-kit/pack/data/parts/plc-siemens-*.parts.toml`, rules in
`crates/novo-tests/tests/plc_kit_parts.rs` and `docs/parts/plc-modules.md`. UI: `crates/novo-app/src/app/plc/card.rs`.

How the values were read: Siemens' own data sheet service,
`https://mall.industry.siemens.com/teddatasheet/?format=PDF&mlfbs=<order number>&language=en` (PDF, no sign-in; a
wrong number answers with an error), then `pdftotext -layout` and a parser over the label/value lines. To add a part,
fetch its sheet and write the row by hand in the same shape.

Traps: several sheets state only a maximum current (then rated and maximum are equal); 6GK sheets have another
layout; the fixture `qa/fixtures/addons/plc-kit-0.3.0.kcaddon` must be rebuilt after data changes
(`PLC_KIT_DIST=/tmp/d scripts/build-plc-kit-addon.sh && cp /tmp/d/plc-kit-*.kcaddon qa/fixtures/addons/`).

State: draft PR 3288, paused. To finish: build the evidence folder (`scripts/qa-evidence-build.sh 3288` on the
head), mark ready, send to the even/second reviewer per coordination/review-routing.md (3288 ends in 8: Main A).
The full test run's only failure (`no_shipped_lesson_gains_a_quality_finding`, alu309 lessons) is not from this PR.
