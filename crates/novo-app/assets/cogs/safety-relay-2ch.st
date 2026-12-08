(* Two-channel safety relay with monitored start on S34. Simulation aid, not a safety function. *)
PROGRAM SafetyRelay2ch
VAR
    supply_ok   AT %IX0.0 : BOOL;
    channel_1   AT %IX0.1 : BOOL;
    channel_2   AT %IX0.2 : BOOL;
    start_input AT %IX0.3 : BOOL;
    safety_on   AT %QX0.0 : BOOL;
    monitor_on  AT %QX0.1 : BOOL;
    ready       : BOOL;
    armed       : BOOL := FALSE;
    active      : BOOL := FALSE;
END_VAR

ready := supply_ok AND channel_1 AND channel_2;

IF NOT ready THEN
    active := FALSE;
ELSIF armed AND start_input THEN
    active := TRUE;
END_IF;

armed := ready AND NOT start_input;

safety_on := active;
monitor_on := NOT active;
END_PROGRAM
