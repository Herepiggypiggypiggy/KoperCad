(* Simplified dual-channel, monitored-start relay for simulation. *)
PROGRAM PnozX3pPrototype
VAR
    supply_ok        AT %IX0.0 : BOOL;
    channel_1_ok     AT %IX0.1 : BOOL;
    channel_2_ok     AT %IX0.2 : BOOL;
    start_loop       AT %IX0.3 : BOOL;
    status_supply_ok AT %IX0.4 : BOOL;

    safety_closed    AT %QX0.0 : BOOL;
    auxiliary_closed AT %QX0.1 : BOOL;
    status_high      AT %QX0.2 : BOOL;

    ready       : BOOL;
    start_armed : BOOL := FALSE;
    active      : BOOL := FALSE;
END_VAR

ready := supply_ok AND channel_1_ok AND channel_2_ok;

IF NOT ready THEN
    active := FALSE;
ELSIF start_armed AND start_loop THEN
    active := TRUE;
END_IF;

(* A healthy scan with the start loop open must precede a start. *)
start_armed := ready AND NOT start_loop;

safety_closed := active;
auxiliary_closed := NOT active;
status_high := active AND status_supply_ok;
