(* Output enable that drops on bus loss and needs a reset. A simulation aid, not a safety function. *)
PROGRAM BusLossRelay
VAR
    supply : BOOL;
    link   : BOOL;
    reset  : BOOL;
    enable AT %QX0.0 : BOOL;
    v_supply AT %IX0.0 : BOOL;
    v_link   AT %IX0.1 : BOOL;
    v_reset  AT %IX0.2 : BOOL;
    was_reset : BOOL;
    on : BOOL;
END_VAR

supply := v_supply;
link := v_link;
reset := v_reset;

IF NOT (supply AND link) THEN
    on := FALSE;
ELSIF reset AND NOT was_reset THEN
    on := TRUE;
END_IF;
was_reset := reset;
enable := on;
END_PROGRAM
