2026-12-01 05:16 UTC thread started; read handoff, 3D and STEP code paths
2026-12-01 06:00 UTC STEP colours reach the mesh (soup per triangle, per colour simplification, cache v4)
2026-12-01 06:40 UTC vertex colours in the renderer and the app; PE stripe on generated terminal strips
2026-12-01 07:30 UTC PR 2063 CI green at 34b55bdc; QA evidence and head-vs-main comparison committed

## 2026-12-01 3D-541 big crane STEP: progress and Stop
- Simulate > Hoist in 3D, model row: while a crane STEP is read the row shows a progress bar, the step ("Solid 12 of 128", seconds) and a Stop button; Stop drops the reading and goes back to the generic crane. Bar shares: shapes 0-10 %, solids 10-70 %, simplify 70-100 % (a render of progress, not a time estimate).
- Real file (81 MB maker crane model, private, not in the repo): 128 parts, 192 224 triangles, 27.8 s in a release build.
- #2074 evidence: qa/pr2074-*/ (scenarios 2074, 2074b with the QA-only `KOPERCAD_STEP_PACE_MS` pause; baseline of 11 crane-model and Hoist in 3D scenarios on head and clean main).
