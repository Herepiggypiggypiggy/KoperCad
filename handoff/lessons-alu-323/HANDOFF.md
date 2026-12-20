# ALU-323 handoff
Branch claude/project-thread-ss77oi (took over rf56wa drafts, merged main). Lessons in assets/lessons/alu-323-*; claims in crates/novo-app/src/app/lesson/claims_alu323_tests.rs.
App fixes made for the lessons:
- Live card: a stop button drawn twice with different symbol keys (operators/pushbutton_nc plus contacts/nc, roller-door -S3) now moves as one (live/mod.rs together()).
- Defects card: hidden pin faults (earth fault on -S1:13) are repairable by device via Defect::sits_on_device (novo-sim inject.rs). Note W38.3 says avoid pin faults in hidden-fault lessons; earth-fault plants one and works only thanks to this fix.
- QA harness: new steps click_tag NAME [dx_mm] and scroll_text "TEXT" DY [#n].
Walk traps: action steps need `wait 90` (auto-advance), reading/predict steps need Next; at 1366 collapse Inspector/Live potentials before pressing; hold_text "Hold to press" #N then release.
Gaps (Do-it-for-me in walks, not real input): intermittent drop/repair; fault-set inject-* and repair-*; nuisance-trip inertia/starts (Skip step, Inspector boxes have no scripted op). Cause: injector below the fold of the squeezed card at 1366; replay-injected defects are masked.
W38: all walks end with expect "Done"; repair text names the Faulty device drop-down.
