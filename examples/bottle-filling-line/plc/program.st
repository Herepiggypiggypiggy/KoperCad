(* Bottle filling line. Addresses are those of the I/O list (IEC style). Load it in Live > PLC program.
   Illustration only: not a verified safety or process program. *)
PROGRAM Filling
VAR
    start     AT %IX0.0  : BOOL;   (* S1 start, NO *)
    stop_ok   AT %IX0.1  : BOOL;   (* S2 stop, NC: TRUE while not pressed *)
    auto      AT %IX0.3  : BOOL;   (* S4 automatic, selector *)
    estop_ok  AT %IX0.5  : BOOL;   (* K9 emergency stop ok, fed from the output 24 V *)
    at_filler AT %IX0.7  : BOOL;   (* B2 bottle at the filler *)
    tank_ok   AT %IX1.1  : BOOL;   (* B4 product tank level, NC: FALSE when low *)
    air_ok    AT %IX1.2  : BOOL;   (* B5 air pressure, NC *)
    q1_ok     AT %IX10.0 : BOOL;   (* motor protection of the belts, capper, labeller and drive *)
    q2_ok     AT %IX10.1 : BOOL;
    q3_ok     AT %IX10.2 : BOOL;
    q4_ok     AT %IX10.3 : BOOL;
    q5_ok     AT %IX10.4 : BOOL;
    infeed    AT %QX0.0  : BOOL;   (* K1 *)
    outfeed   AT %QX0.1  : BOOL;   (* K2 *)
    capper    AT %QX0.2  : BOOL;   (* K3 *)
    labeller  AT %QX0.3  : BOOL;   (* K4 *)
    pump_line AT %QX0.4  : BOOL;   (* K5 line contactor of the filler pump drive *)
    pump_run  AT %QX0.5  : BOOL;   (* K10 run command to the drive *)
    valve     AT %QX0.6  : BOOL;   (* Y1 filler valve *)
    lamp      AT %QX0.7  : BOOL;   (* H1 line running *)
    run       : BOOL;
    healthy   : BOOL;
    started   : R_TRIG;
    fill      : TON;
END_VAR

healthy := stop_ok AND estop_ok AND air_ok AND q1_ok AND q2_ok AND q3_ok AND q4_ok AND q5_ok;
(* estop_ok is fed after the output breaker, so a tripped output supply drops the run bit too. *)
(* Only a new press of Start runs the line, never a button already held. *)
started(CLK := start);
run := (started.Q OR run) AND healthy AND auto;

infeed := run;
outfeed := run;
capper := run;
labeller := run;
pump_line := run AND tank_ok;

(* A bottle at the filler is filled for 4 s, then the valve closes until the next bottle. *)
fill(IN := pump_line AND at_filler, PT := T#4s);
valve := pump_line AND at_filler AND NOT fill.Q;
pump_run := valve;
lamp := run;
