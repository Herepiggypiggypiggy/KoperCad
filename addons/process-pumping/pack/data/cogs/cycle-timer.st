(* Asymmetrical cycle timer. `pause_first` starts with the pause. Simulation aid. *)
PROGRAM CycleTimer
VAR
    coil        AT %IX0.0 : BOOL;
    operated    AT %QX0.0 : BOOL;
    released    AT %QX0.1 : BOOL;
    on_time     : TIME := T#10s;
    off_time    : TIME := T#50s;
    pause_first : BOOL := FALSE;
    was         : BOOL := FALSE;
    pulse       : BOOL := FALSE;
    t_on        : TON;
    t_off       : TON;
END_VAR

IF coil AND NOT was THEN
    pulse := NOT pause_first;
END_IF;
was := coil;

t_on(IN := coil AND pulse, PT := on_time);
t_off(IN := coil AND NOT pulse, PT := off_time);
IF t_on.Q THEN
    pulse := FALSE;
ELSIF t_off.Q THEN
    pulse := TRUE;
END_IF;

operated := coil AND pulse;
released := NOT operated;
END_PROGRAM
