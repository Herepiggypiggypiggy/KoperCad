# Example gates and scorecard (lane P2) roadmap

Design: `docs/examples/PIPELINE.md` (PR 2582). Scope: gate runner, `kopercad-cli example ...`, goldens, QA scenario generator.

Done: Step 0 scorecard (`SCORECARD-step0.md`); `novo_examples::gates` (12 gates, 12 component groups, Report/Finding types shared with P3, `run_with` overrides); `novo_app::example_registry()` (10 examples, 3 templates); CLI `example list|build|verify|inventory|scorecard|update-golden|scenario`; goldens (summary, checks, bom, wires, io) with roller-door as proof.

Next: (1) P3's G-cabinet plugs in through `run_with` (override of `Gate::Cabinet`); (2) P1 spec builder replaces the registry's builder fns, registry stays the list; (3) DONE: baseline ratchet (`examples/baseline.txt`, test in novo-examples, `example baseline [--update]`); (4) DONE: G-sim runs `examples/<id>/walkthroughs/*.json` (novo-sim walk-through format; motor starter and roller door have one; add one per example); (5) G-visual reading evidence from the mount; (6) M-threads add goldens and READMEs per example.
Open: wiring gate counts overlaps via `novo_wiring::overlap::page_overlaps` only; unique-number check is per net.
