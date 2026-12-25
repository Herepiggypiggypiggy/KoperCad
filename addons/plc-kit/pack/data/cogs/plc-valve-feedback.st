(* Valve with end-position feedback. A simulation aid, not a model of a particular valve. *)
PROGRAM ValveFeedback
VAR
    coil      AT %IX0.0 : BOOL;
    is_open   AT %QX0.0 : BOOL;
    is_closed AT %QX0.1 : BOOL;
    travel    : TIME := T#3s;
    opening   : TON;
    closing   : TON;
    shut      : BOOL := TRUE;
END_VAR

opening(IN := coil, PT := travel);
closing(IN := NOT coil AND NOT shut, PT := travel);

IF coil THEN
    shut := FALSE;
ELSIF closing.Q THEN
    shut := TRUE;
END_IF;

is_open := coil AND opening.Q;
is_closed := shut;
END_PROGRAM
