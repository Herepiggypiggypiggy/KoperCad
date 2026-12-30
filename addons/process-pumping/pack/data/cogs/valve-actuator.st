(* Motorised valve: `opened` is the time run away from closed, so a valve that is turned round halfway
   needs half the time back. Simulation aid. *)
PROGRAM ValveActuator
VAR
    open_live  AT %IX0.0 : BOOL;
    close_live AT %IX0.1 : BOOL;
    is_open    AT %QX0.0 : BOOL;
    is_closed  AT %QX0.1 : BOOL;
    travel     : TIME := T#30s;
    opened     : TIME := T#0s;
    from       : TIME := T#0s;
    way        : INT := 0;      (* 1 opening, -1 closing, 0 standing still *)
    way_was    : INT := 0;
    opening    : TON;
    closing    : TON;
END_VAR

way := 0;
IF open_live AND NOT close_live THEN
    way := 1;
ELSIF close_live AND NOT open_live THEN
    way := -1;
END_IF;
(* A new run starts from where the last one ended. *)
IF way <> way_was THEN
    from := opened;
END_IF;
way_was := way;

opening(IN := way = 1, PT := travel);
closing(IN := way = -1, PT := travel);
IF way = 1 THEN
    opened := MIN(from + opening.ET, travel);
ELSIF way = -1 THEN
    opened := MAX(from - closing.ET, T#0s);
END_IF;

is_open := opened >= travel;
is_closed := opened <= T#0s;
END_PROGRAM
