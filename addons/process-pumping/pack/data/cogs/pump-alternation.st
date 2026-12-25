(* Pump alternation: every new demand starts with the next pump, a pump that is not available is
   passed over, and pumps start `stagger` seconds after each other. With `change_after` above zero the
   lead also moves on during a long run. Simulation aid. *)
PROGRAM PumpAlternation
VAR
    supply_ok    AT %IX0.0 : BOOL;
    lead_call    AT %IX0.1 : BOOL;
    lag_call     AT %IX0.2 : BOOL;
    out_1        AT %IX0.3 : BOOL;      (* tripped or not on automatic *)
    out_2        AT %IX0.4 : BOOL;
    out_3        AT %IX0.5 : BOOL;
    out_4        AT %IX0.6 : BOOL;
    call_1       AT %QX0.0 : BOOL;
    call_2       AT %QX0.1 : BOOL;
    call_3       AT %QX0.2 : BOOL;
    call_4       AT %QX0.3 : BOOL;
    pumps        : INT := 2;
    duty         : INT := 1;
    stagger      : TIME := T#3s;
    change_after : TIME := T#0s;
    lead_was     : BOOL := FALSE;
    turn         : INT := 0;            (* the pump that leads, counted from 0 *)
    started      : BOOL := FALSE;
    need         : INT := 0;
    allowed      : INT := 0;            (* pumps that may run now, after the stagger *)
    used         : INT;
    pump         : INT;
    k            : INT;
    ready        : BOOL;
    gap          : TON;
    long_run     : TON;
END_VAR

IF lead_call AND NOT lead_was THEN
    IF started THEN
        turn := (turn + 1) MOD pumps;
    END_IF;
    started := TRUE;
END_IF;
lead_was := lead_call;

long_run(IN := lead_call AND change_after > T#0s AND NOT long_run.Q, PT := change_after);
IF long_run.Q THEN
    turn := (turn + 1) MOD pumps;
END_IF;

need := 0;
IF supply_ok AND lead_call THEN
    need := 1;
END_IF;
IF supply_ok AND lag_call THEN
    need := duty;
END_IF;

IF allowed > need THEN
    allowed := need;
END_IF;
gap(IN := allowed > 0 AND allowed < need AND NOT gap.Q, PT := stagger);
IF (allowed = 0 AND need > 0) OR gap.Q THEN
    allowed := allowed + 1;
END_IF;

call_1 := FALSE;
call_2 := FALSE;
call_3 := FALSE;
call_4 := FALSE;
used := 0;
FOR k := 0 TO pumps - 1 DO
    pump := (turn + k) MOD pumps;
    ready := (pump = 0 AND NOT out_1) OR (pump = 1 AND NOT out_2)
        OR (pump = 2 AND NOT out_3) OR (pump = 3 AND NOT out_4);
    IF ready AND used < allowed THEN
        used := used + 1;
        CASE pump OF
            0: call_1 := TRUE;
            1: call_2 := TRUE;
            2: call_3 := TRUE;
            3: call_4 := TRUE;
        END_CASE;
    END_IF;
END_FOR;
END_PROGRAM
