# Pane stack progress

- 12-24: 3490 merged; 3562 closed into 3569; 3569 and 3584 open; 3578 scenarios open; card sweep running (results in the follow-up PR).

## 2026-12-30 17:00Z pause (coordinator: session limit)
- 4773 head 7805c13f pushed, evidence on mount, awaiting strict review.
- 4789 (branch claude/parts-docked): f5f66c13 reviewed NOT READY by strict A: the import status ("Imported ...") drawn over the pane/lesson card after "Use practice file". WIP d658a52b: docked, status goes in the flow (separator, scope) and scrolls into view once per status change (parts/mod.rs parts_ui). NOT checked yet: read /tmp-style pictures `qa.sh --only 45631` shots 09-practice-used at both sizes (earlier try showed a blank pane region at 1366 because the pane stayed scrolled to the detail), add an expect that catches the overlap, run parts tests + clippy, then evidence build (qa-evidence-build.sh 4789) and tell Main A/B + leads.
- 4781, 4557 awaiting review. Next rows: print preview strip CHW-71/B7-590/B7-975.
