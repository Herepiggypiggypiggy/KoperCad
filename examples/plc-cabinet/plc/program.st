(* PLC cabinet example: conveyor and mixer line.
   Addresses are those of the I/O list (IEC style). Load it in Live > PLC program.
   Illustration only: not a verified safety or process program. *)
PROGRAM Mixing
VAR
    start     AT %IX0.0 : BOOL;   (* S1 start, NO *)
    stop_ok   AT %IX0.1 : BOOL;   (* S2 stop, NC: TRUE while not pressed *)
    reset     AT %IX0.2 : BOOL;   (* S3 reset, NO *)
    maint     AT %IX0.4 : BOOL;   (* S5 maintenance, NO *)
    estop_ok  AT %IX0.5 : BOOL;   (* K1 emergency stop ok, fed from the output 24 V *)
    flow      AT %IX1.0 : BOOL;   (* B3 water flow *)
    level_ok  AT %IX1.1 : BOOL;   (* B4 float, NC: FALSE when the tank level is low *)
    air_ok    AT %IX1.2 : BOOL;   (* B5 air pressure, NC *)
    therm_ok  AT %IX1.3 : BOOL;   (* B8 mixer thermistor, NC *)
    conveyor  AT %QX0.0 : BOOL;   (* K21 *)
    mixer     AT %QX0.1 : BOOL;   (* K22 *)
    inlet     AT %QX0.2 : BOOL;   (* Y1 water inlet valve *)
    drain     AT %QX0.3 : BOOL;   (* Y2 drain valve *)
    running   AT %QX0.4 : BOOL;   (* H1 *)
    fault_lamp AT %QX0.5 : BOOL;  (* H2 *)
    run       : BOOL;
    fault     : BOOL;
    started   : R_TRIG;
    no_flow   : TON;
END_VAR

(* K1's contact is fed after the output breaker, so a tripped output supply latches too: with the
   run bit kept, the line would come back by itself the moment the breaker is closed. *)
IF NOT estop_ok OR NOT therm_ok OR NOT air_ok THEN
    fault := TRUE;
END_IF;
IF reset AND estop_ok AND therm_ok AND air_ok THEN
    fault := FALSE;
END_IF;

(* Only a new press of Start runs the line, never a button already held. *)
started(CLK := start);
run := (started.Q OR run) AND stop_ok AND NOT fault;

(* The inlet valve fills the tank while the line runs and the level is low; no flow for
   5 s while it is open is a fault. *)
inlet := run AND NOT level_ok;
no_flow(IN := inlet AND NOT flow, PT := T#5s);
IF no_flow.Q THEN
    fault := TRUE;
END_IF;

conveyor := run;
mixer := run;
drain := maint AND NOT run;
running := run;
fault_lamp := fault;
