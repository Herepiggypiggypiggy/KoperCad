(* Two-channel safety relay: discrepancy and cross-circuit lock-out, monitored manual reset,
   feedback through the reset loop, instant and delayed contacts. Simulation aid, not a
   safety function. *)
PROGRAM SafetyRelay
VAR
    supply_ok   AT %IX0.0 : BOOL;
    channel_1   AT %IX0.1 : BOOL;
    channel_2   AT %IX0.2 : BOOL;
    start_loop  AT %IX0.3 : BOOL;
    cross       AT %IX0.4 : BOOL;
    instant_on  AT %QX0.0 : BOOL;
    delayed_on  AT %QX0.1 : BOOL;
    monitor_on  AT %QX0.2 : BOOL;
    discrepancy : TIME := T#500ms;
    stop_delay  : TIME := T#0s;
    split       : BOOL;
    ready       : BOOL;
    pressed     : BOOL := FALSE;
    active      : BOOL := FALSE;
    lockout     : BOOL := FALSE;
    prev_start  : BOOL := FALSE;
    scanned     : BOOL := FALSE;
    split_timer : TON;
    stop_timer  : TOF;
END_VAR

(* One channel open and the other closed for longer than the discrepancy time: the
   relay locks out, and only both channels open together (and no cross-circuit) lets it go. *)
split := (channel_1 AND NOT channel_2) OR (NOT channel_1 AND channel_2);
split_timer(IN := split, PT := discrepancy);
IF split_timer.Q OR cross THEN
    lockout := TRUE;
END_IF;
IF lockout AND NOT channel_1 AND NOT channel_2 AND NOT cross THEN
    lockout := FALSE;
END_IF;

ready := supply_ok AND channel_1 AND channel_2 AND NOT lockout AND NOT cross;

(* Monitored manual reset: the loop must close while the relay is ready, and the relay
   starts when it opens again. A loop that was already closed (a bridged reset, or a feedback
   loop closed at power-up) never starts it. *)
IF NOT ready THEN
    active := FALSE;
    pressed := FALSE;
ELSE
    IF scanned AND start_loop AND NOT prev_start THEN
        pressed := TRUE;
    END_IF;
    IF pressed AND NOT start_loop THEN
        active := TRUE;
        pressed := FALSE;
    END_IF;
END_IF;
prev_start := start_loop;
scanned := TRUE;

stop_timer(IN := active, PT := stop_delay);

instant_on := active;
delayed_on := stop_timer.Q;
monitor_on := NOT active;
END_PROGRAM
