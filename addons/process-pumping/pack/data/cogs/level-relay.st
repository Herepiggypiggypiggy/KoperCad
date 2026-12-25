(* Two-electrode level relay with a hold between the levels. Emptying: operates when the high
   electrode is wet and releases when the low one is dry. Filling: operates when the low electrode is
   dry and releases when the high one is wet. A level must last `delay` seconds, so waves do not
   count. Without supply the relay is released. Simulation aid. *)
PROGRAM LevelRelay
VAR
    supply_ok AT %IX0.0 : BOOL;
    high_wet  AT %IX0.1 : BOOL;
    low_wet   AT %IX0.2 : BOOL;
    operated  AT %QX0.0 : BOOL;
    released  AT %QX0.1 : BOOL;
    fill      : BOOL := FALSE;
    delay     : TIME := T#1s;
    pumping   : BOOL := FALSE;
    is_high   : TON;
    is_low    : TON;
END_VAR

is_high(IN := supply_ok AND high_wet, PT := delay);
is_low(IN := supply_ok AND NOT low_wet, PT := delay);

IF NOT supply_ok THEN
    pumping := FALSE;
ELSIF fill THEN
    IF is_high.Q THEN
        pumping := FALSE;
    ELSIF is_low.Q THEN
        pumping := TRUE;
    END_IF;
ELSE
    IF is_low.Q THEN
        pumping := FALSE;
    ELSIF is_high.Q THEN
        pumping := TRUE;
    END_IF;
END_IF;

operated := pumping;
released := NOT pumping;
END_PROGRAM
