# Example cabinet fit: roadmap

Scope: the shipped examples' cabinets are sized by the engine (`novo_layout::fit`), not by typed numbers; rails and ducts start at their devices.

Done
- Root cause: hand-typed plate and enclosure sizes in each example (2-5x what Size enclosure recommends); Place all rails and ducts started at the plate edge.
- `novo_layout::fit` (report, candidates, apply, size_and_place, size_and_place_where); examples use it through `example::plan_cabinet`, with the heat engine as the accept check.
- Guard test `example/tests/cabinet_fit.rs`, QA scenario 26103.

Next
- Done: cooling for hot examples through the heat sweep (crane). A cooling unit for what a fan cannot carry is not modelled in examples.
- Pipeline lane P3 (example cabinet gate) reads `fit::report`.
