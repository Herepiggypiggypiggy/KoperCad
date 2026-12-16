# LEA-106 Try it live: handoff

Lessons: `assets/lessons/{first-poke,first-motor-run,first-timers}`, path `lea-106-live` in `paths.toml`
(PR 2688 defines `lea-106` with first-live and first-predict; when both are on main, move the three ids
into `lea-106` and delete `lea-106-live`; `programmes.toml` LEA-106 then names `lea-106`).
Claims: `crates/novo-app/src/app/lesson/claims_lead106_tests.rs`. QA walks: `qa/scenarios/28600..28602`
(hand-edited from `kopercad-cli lesson qa`, header says "Based on", so the stale-walk test skips them).
No norm is quoted. Nothing here rests on a standard.

Traps found:
- `pole_closed = "-Q1"` stays true after switching -Q1 off: the breaker also has a control contact that
  stays closed. Use `lit = "-M1:U1"` for "the motor has power".
- A lesson `page =` makes a "go to that page" step tick on entry (W5). Leave `page` out of a lesson that
  teaches the page jump.
- Switching -Q1 off leaves coil -K1 in and lamp -H1 lit (control contact unchanged): the lesson teaches it.
- Why? click selects the device and opens the Inspector, which squeezes the Live card at 1366x768 so the
  answer text is below the fold; the lesson tells the learner to fold the Inspector and scroll. App finding.
- Why? on a coil box below the lesson zoom frame cannot be reached: ask about the lamp.
- Timer steps need real time (`manual`, replay does not wait); keep one step spanning the whole wait, a
  per-timer step passes in seconds and the next step text is gone before it is read.
- Conveyor live card lists switches of the open page only; -S0 is "Press in" (latching e-stop), -S1 stop
  and -S2 start are "Hold to press" #1 and #2.
