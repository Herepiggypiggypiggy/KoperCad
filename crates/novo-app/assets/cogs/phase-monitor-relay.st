(* Phase monitoring relay: healthy after all phases were present for `settle` seconds. *)
PROGRAM PhaseMonitorRelay
VAR
    l1_l2   AT %IX0.0 : BOOL;
    l2_l3   AT %IX0.1 : BOOL;
    healthy AT %QX0.0 : BOOL;
    fault   AT %QX0.1 : BOOL;
    settle  : TIME := T#1s;
    all_ok  : BOOL;
    timer   : TON;
END_VAR

all_ok := l1_l2 AND l2_l3;
timer(IN := all_ok, PT := settle);
healthy := timer.Q;
fault := NOT timer.Q;
END_PROGRAM
