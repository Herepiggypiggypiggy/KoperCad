(* Automatic transfer switch, mains preferred. Break before make. *)
PROGRAM Ats3p
VAR
    mains_ok      AT %IX0.0 : BOOL;
    gen_ok        AT %IX0.1 : BOOL;
    control_ok    AT %IX0.2 : BOOL;
    on_mains      AT %QX0.0 : BOOL;
    on_generator  AT %QX0.1 : BOOL;
    transfer_delay : TIME := T#2s;
    return_delay   : TIME := T#5s;
    lost   : TON;
    back   : TON;
    gap    : TON;
    target : INT := 1;      (* 1 = mains, 2 = generator *)
    state  : INT := 1;      (* 0 = open between sources *)
END_VAR

lost(IN := NOT mains_ok, PT := transfer_delay);
back(IN := mains_ok, PT := return_delay);

IF NOT control_ok THEN
    (* No control supply: the switch stays where it is. *)
    ;
ELSE
    IF state = 1 AND lost.Q AND gen_ok THEN
        target := 2;
    END_IF;
    IF state = 2 AND (back.Q OR NOT gen_ok) AND mains_ok THEN
        target := 1;
    END_IF;
    gap(IN := state <> target, PT := T#500ms);
    IF state <> target THEN
        state := 0;
        IF gap.Q THEN
            state := target;
        END_IF;
    END_IF;
END_IF;

on_mains := state = 1;
on_generator := state = 2;
END_PROGRAM
