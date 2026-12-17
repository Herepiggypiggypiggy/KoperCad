(* On-delay relay: operates `delay` seconds after the coil is energised, releases at once. *)
PROGRAM OnDelayRelay
VAR
    coil     AT %IX0.0 : BOOL;
    operated AT %QX0.0 : BOOL;
    released AT %QX0.1 : BOOL;
    delay    : TIME := T#3s;
    timer    : TON;
END_VAR

timer(IN := coil, PT := delay);
operated := timer.Q;
released := NOT timer.Q;
END_PROGRAM
