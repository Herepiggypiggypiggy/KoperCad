(* Watchdog relay: healthy while the heartbeat changes. A simulation aid, not a safety function. *)
PROGRAM WatchdogRelay
VAR
    supply  AT %IX0.0 : BOOL;
    beat    AT %IX0.1 : BOOL;
    healthy AT %QX0.0 : BOOL;
    timeout : TIME := T#2s;
    last    : BOOL;
    seen    : BOOL;
    changed : BOOL;
    still   : TON;
END_VAR

changed := beat XOR last;
last := beat;
IF NOT supply THEN
    seen := FALSE;
ELSIF changed THEN
    seen := TRUE;
END_IF;

still(IN := supply AND NOT changed, PT := timeout);
healthy := supply AND seen AND NOT still.Q;
END_PROGRAM
