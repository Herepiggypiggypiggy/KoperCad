(* Phase failure relay: healthy after all phases were present for `settle` seconds. *)
PROGRAM PhaseFailureRelay
VAR
    l1     AT %IX0.0 : BOOL;
    l2     AT %IX0.1 : BOOL;
    l3     AT %IX0.2 : BOOL;
    supply AT %IX0.3 : BOOL;
    relay  AT %QX0.0 : BOOL;
    fault  AT %QX0.1 : BOOL;
    settle : TIME := T#1s;
    all_ok : BOOL;
    timer  : TON;
END_VAR

all_ok := l1 AND l2 AND l3;
timer(IN := all_ok, PT := settle);
relay := timer.Q;
fault := supply AND NOT all_ok;
END_PROGRAM
