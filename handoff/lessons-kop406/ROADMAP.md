# KOP-406 Honest numbers: roadmap

Course KOP-406 (docs/learning/CURRICULUM.md): which results are exact, which are estimates, what error to expect,
how to validate a model against a known case and how to write the limits into the documentation. Split:
handoff/lessons-koper/SPLIT.md (ids `kop406-<slug>`, QA numbers 4460-4469, path `kop-406`, track `koper`).

Lessons (four, status `ready`):
- kop406-exact-or-estimate: exact, estimate or model; Help > About the numbers (labels from `app/model_labels.rs`)
- kop406-validate-against-a-known-case: what a benchmark covers, why two models agreeing proves little, the register that
  lists the measured cabinet as planned, a heat run on the sample cabinet that stays "not validated"
- kop406-heat-and-cfd-limits: grid independence, 3D against the 2D engine, input errors no solver fixes
- kop406-write-the-limits-down: an honest answer to a customer, the safety and EMC limits on screen, a revision that
  carries the limits

Next, in order:
1. Heat balance line ("Heat balance N % off") and the Accuracy "?" text are on screen only for a converged 3D run; a step that
   asks the learner to read them needs a stable spot in the heat pane before it is more than a reading step.
2. Add a step to lesson 4 for the standards report's "Basis of the numbers" section once the report text is final.
3. When a measured cabinet reference passes in `crates/novo-cfd/validation/references.txt`, lessons 2 to 4 and their claims
   test change together (the test asserts `planned`).
