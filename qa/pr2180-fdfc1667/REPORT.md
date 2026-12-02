# #2180 evidence, source at git fdfc1667af29699bc24fe8998dd8dad53a15b09d
14 runs at 1366x768 and 1920x1080 (the ten winch/travel scenarios, 140, 8103): 0 failed (summary.md).
Baseline on clean main 1cf6582 (run earlier, same scenarios): the ten winch/travel runs were red there with "Hook load (payload and block)" not on screen. They are the guard: they fail on main and pass here. 140 and 8103 pass on both.
PLC change: unit test a_mistake_after_a_good_run_stops_the_old_program (novo-app plc_run), passes.
