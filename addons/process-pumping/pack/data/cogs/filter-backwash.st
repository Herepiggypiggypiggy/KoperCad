(* Filter sequence: 0 off, 1 waiting for the UV lamp, 2 service, 3 settling, 4 backwash, 5 rinse.
   A fault stays until the reset. Simulation aid. *)
PROGRAM FilterBackwash
VAR
    supply_ok     AT %IX0.0 : BOOL;
    run           AT %IX0.1 : BOOL;
    filter_dirty  AT %IX0.2 : BOOL;
    manual        AT %IX0.3 : BOOL;
    uv_signal     AT %IX0.4 : BOOL;
    tank_signal   AT %IX0.5 : BOOL;
    pump_trip     AT %IX0.6 : BOOL;
    reset         AT %IX0.7 : BOOL;
    service_valve AT %QX0.0 : BOOL;
    wash_valve    AT %QX0.1 : BOOL;
    rinse_valve   AT %QX0.2 : BOOL;
    wash_pump     AT %QX0.3 : BOOL;
    dosing        AT %QX0.4 : BOOL;
    uv_lamp       AT %QX0.5 : BOOL;
    fault         AT %QX0.6 : BOOL;
    warm_up       : TIME := T#60s;
    dirty_delay   : TIME := T#10s;
    settle        : TIME := T#10s;
    wash          : TIME := T#480s;
    rinse         : TIME := T#120s;
    with_uv       : BOOL := TRUE;
    with_tank     : BOOL := TRUE;
    state         : INT := 0;
    uv_ready      : BOOL;
    tank_ok       : BOOL;
    uv_fault      : BOOL := FALSE;
    wash_fault    : BOOL := FALSE;
    pump_fault    : BOOL := FALSE;
    t_uv          : TON;
    t_dirty       : TON;
    t_settle      : TON;
    t_wash        : TON;
    t_rinse       : TON;
END_VAR

uv_ready := uv_signal OR NOT with_uv;
tank_ok := tank_signal OR NOT with_tank;
IF reset THEN
    uv_fault := FALSE;
    wash_fault := FALSE;
    pump_fault := FALSE;
END_IF;

t_uv(IN := state = 1 AND NOT uv_ready, PT := warm_up);
t_dirty(IN := state = 2 AND filter_dirty, PT := dirty_delay);
t_settle(IN := state = 3, PT := settle);
t_wash(IN := state = 4, PT := wash);
t_rinse(IN := state = 5, PT := rinse);

IF NOT supply_ok OR NOT run THEN
    state := 0;
ELSIF state = 0 THEN
    state := 1;
ELSIF state = 1 THEN
    IF t_uv.Q THEN
        uv_fault := TRUE;
    ELSIF uv_ready AND NOT uv_fault THEN
        state := 2;
    END_IF;
ELSIF state = 2 THEN
    IF NOT uv_ready THEN
        uv_fault := TRUE;
        state := 1;
    ELSIF NOT pump_fault AND (manual OR (t_dirty.Q AND NOT wash_fault)) THEN
        state := 3;
    END_IF;
ELSIF state = 3 THEN
    IF t_settle.Q THEN
        state := 4;
    END_IF;
ELSIF state = 4 THEN
    IF pump_trip THEN
        pump_fault := TRUE;
        state := 1;
    ELSIF t_wash.Q THEN
        state := 5;
    END_IF;
ELSIF t_rinse.Q THEN
    (* Still dirty with water flowing: the backwash did not clean the filter. *)
    wash_fault := filter_dirty;
    state := 1;
END_IF;

service_valve := state = 2;
wash_valve := state = 4;
rinse_valve := state = 5;
wash_pump := state = 4;
dosing := state = 2 AND tank_ok AND with_tank;
uv_lamp := state > 0 AND with_uv;
fault := uv_fault OR wash_fault OR pump_fault OR (state = 2 AND NOT tank_ok);
END_PROGRAM
