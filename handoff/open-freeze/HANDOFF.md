# Open freeze: handoff

## State
- `NovoApp::open_built_example_in_background` (app/example/mod.rs) builds an example on a worker
  and `poll_example_job` swaps the project in; `example_job_overlay` draws the Building box.
  Tests (`cfg!(test)`) and the QA harness (`KOPERCAD_CONTROL_SHOTS` set) build on the calling
  thread; scenario 27560 sets `KOPERCAD_EXAMPLE_BACKGROUND=1` to use the worker.
- `gallery::cooling_for` memoises the sweep per scenario with device ids left out of the key.

## Follow-up: a faster heat sweep (not started)
Release build, whole example build: process site about 37 s, production hall about 40 s, almost all of it
`sweep_with(Settings::quick())` in `novo-thermal` for each cabinet that misses its margin.
Ideas, cheapest first:
1. Run the candidates of one sweep in parallel (they are independent; scoped threads or rayon).
2. Stop a candidate early when its first coarse pass is clearly worse than the best found.
3. Start from the best pair of a similar scenario (same enclosure and loss within 10 percent) before sweeping.
4. Store the found pair in the example spec (cabinet.toml) so opening needs no sweep; the gate then re-checks it.

## Done: faster sweep, exact version (PR from claude/sweep-faster)
Release build of `kopercad-cli example build`: process site 46 s to 35.5 s, production hall 43 s to 38.7 s.
Results are identical (process site project dumps equal except file id and time; thermal, examples,
cfd and layout tests green):
- `gallery::cooling_for` looks in its cache before the 3.6 s bare-box solve and caches "no cooling needed".
- `sweep_with` runs the fine-grid baseline on a thread beside stages 1 and 2.
- `Csr::mul` sums the same way without bounds checks; columns are u32.
Still open (these change numbers, so they need a golden refresh and a stated tolerance):
- Inner BiCGSTAB tolerance is 1e-10 inside an outer loop that stops at 0.01 K: a looser inner tolerance saves a lot.
- Skip the 20 mm re-check of a candidate whose 25 mm reading is more than 10 K below the margin.
- Matrix assembly (`Builder` as Vec of Vec, rebuilt every outer iteration) could be a flat pattern built once.
