(* Damper with spring return. `share` is how far it is open, 0 to 1; a damper that loses its supply
   halfway closes from there. Simulation aid. *)
PROGRAM DamperActuator
VAR
    live        AT %IX0.0 : BOOL;
    is_shut     AT %QX0.0 : BOOL;
    is_open     AT %QX0.1 : BOOL;
    open_time   : TIME := T#90s;
    spring_time : TIME := T#20s;
    share       : REAL := 0.0;
    from        : REAL := 0.0;
    was         : BOOL := FALSE;
    opening     : TON;
    closing     : TON;
END_VAR

opening(IN := live, PT := open_time);
closing(IN := NOT live, PT := spring_time);
IF live <> was THEN
    from := share;
END_IF;
was := live;
IF live THEN
    share := MIN(from + DINT_TO_REAL(TIME_TO_DINT(opening.ET)) / DINT_TO_REAL(TIME_TO_DINT(open_time)), 1.0);
ELSE
    share := MAX(from - DINT_TO_REAL(TIME_TO_DINT(closing.ET)) / DINT_TO_REAL(TIME_TO_DINT(spring_time)), 0.0);
END_IF;

is_shut := share <= 0.05;
is_open := share >= 0.95;
END_PROGRAM
