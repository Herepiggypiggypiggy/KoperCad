//! A library of ready-made function blocks in Structured Text, for the program editor and for
//! tests: hysteresis, scaling, a blinker, a debouncer, a first-order lag, a rate limiter, an
//! integrator, a PID controller and a motor starter with feedback monitoring.
//!
//! Each block is plain text a user can read and change; it runs on the same interpreter as the
//! program that uses it. The blocks that depend on time take the scan period as an input (`dt`,
//! in seconds), because a function block here has no clock of its own beyond the standard timers.
//! The numbers are textbook discrete formulas, an estimate of what a maker's block does, not a
//! copy of any maker's block.

/// One block of the library.
#[derive(Debug, Clone, Copy)]
pub struct LibBlock {
    pub name: &'static str,
    /// One line for a menu.
    pub summary: &'static str,
    pub source: &'static str,
}

pub const HYSTERESIS: LibBlock = LibBlock {
    name: "Hysteresis",
    summary: "On at one level, off at another (thermostat, level switch)",
    source: "\
(* Hysteresis: q goes on when x >= on_at and off when x <= off_at, and holds in between. *)
FUNCTION_BLOCK Hysteresis
VAR_INPUT x : REAL; on_at : REAL; off_at : REAL; END_VAR
VAR_OUTPUT q : BOOL; END_VAR
IF x >= on_at THEN
    q := TRUE;
ELSIF x <= off_at THEN
    q := FALSE;
END_IF;
END_FUNCTION_BLOCK
",
};

pub const SCALE: LibBlock = LibBlock {
    name: "Scale",
    summary: "Linear scaling with limits (raw counts to engineering units)",
    source: "\
(* Scale: x from [in_lo, in_hi] to [out_lo, out_hi], held at the ends. in_lo must be below in_hi. *)
FUNCTION Scale : REAL
VAR_INPUT x : REAL; in_lo : REAL; in_hi : REAL; out_lo : REAL; out_hi : REAL; END_VAR
IF in_hi <= in_lo THEN
    Scale := out_lo;
ELSE
    Scale := out_lo + (LIMIT(in_lo, x, in_hi) - in_lo) * (out_hi - out_lo) / (in_hi - in_lo);
END_IF;
END_FUNCTION
",
};

pub const BLINK: LibBlock = LibBlock {
    name: "Blink",
    summary: "Flasher with its own on and off times",
    source: "\
(* Blink: while enable is on, q is off for off_t, on for on_t, and so on. *)
FUNCTION_BLOCK Blink
VAR_INPUT enable : BOOL; on_t : TIME := T#500ms; off_t : TIME := T#500ms; END_VAR
VAR_OUTPUT q : BOOL; END_VAR
VAR t_off : TON; t_on : TON; END_VAR
t_off(IN := enable AND NOT t_on.Q, PT := off_t);
t_on(IN := t_off.Q, PT := on_t);
q := t_off.Q AND enable;
END_FUNCTION_BLOCK
",
};

pub const DEBOUNCE: LibBlock = LibBlock {
    name: "Debounce",
    summary: "Input filter: the signal must hold for a time before q follows",
    source: "\
(* Debounce: q turns on after x has been on for on_t and off after x has been off for off_t. *)
FUNCTION_BLOCK Debounce
VAR_INPUT x : BOOL; on_t : TIME := T#50ms; off_t : TIME := T#50ms; END_VAR
VAR_OUTPUT q : BOOL; END_VAR
VAR t_on : TON; t_off : TON; END_VAR
t_on(IN := x, PT := on_t);
t_off(IN := NOT x, PT := off_t);
IF t_on.Q THEN
    q := TRUE;
ELSIF t_off.Q THEN
    q := FALSE;
END_IF;
END_FUNCTION_BLOCK
",
};

pub const LAG: LibBlock = LibBlock {
    name: "Lag",
    summary: "First-order lag (PT1) filter for an analog signal",
    source: "\
(* Lag: y follows x with time constant tau (s); dt is the scan period (s). Backward Euler. *)
FUNCTION_BLOCK Lag
VAR_INPUT x : REAL; tau : REAL := 1.0; dt : REAL := 0.01; END_VAR
VAR_OUTPUT y : REAL; END_VAR
VAR started : BOOL; END_VAR
IF NOT started THEN
    y := x;
    started := TRUE;
ELSIF tau > 0.0 THEN
    y := y + (x - y) * dt / (tau + dt);
ELSE
    y := x;
END_IF;
END_FUNCTION_BLOCK
",
};

pub const RAMP: LibBlock = LibBlock {
    name: "Ramp",
    summary: "Rate limiter: a setpoint that moves at most rate units a second after the first scan",
    source: "\
(* Ramp: value moves toward target by at most rate * dt per scan. The first scan puts value on
   the target (there is no earlier value to move from); every later scan is limited. *)
FUNCTION_BLOCK Ramp
VAR_INPUT target : REAL; rate : REAL := 1.0; dt : REAL := 0.01; END_VAR
VAR_OUTPUT value : REAL; at_target : BOOL; END_VAR
VAR started : BOOL; step : REAL; END_VAR
IF NOT started THEN
    value := target;
    started := TRUE;
END_IF;
step := rate * dt;
IF target > value + step THEN
    value := value + step;
ELSIF target < value - step THEN
    value := value - step;
ELSE
    value := target;
END_IF;
at_target := (value = target);
END_FUNCTION_BLOCK
",
};

pub const INTEGRATOR: LibBlock = LibBlock {
    name: "Integrator",
    summary: "Totalizer: adds rate times the scan period (flow to volume)",
    source: "\
(* Integrator: total grows by rate * dt each scan; reset clears it. rate in units per second. *)
FUNCTION_BLOCK Integrator
VAR_INPUT rate : REAL; dt : REAL := 0.01; reset : BOOL; END_VAR
VAR_OUTPUT total : REAL; END_VAR
IF reset THEN
    total := 0.0;
ELSE
    total := total + rate * dt;
END_IF;
END_FUNCTION_BLOCK
",
};

pub const PID: LibBlock = LibBlock {
    name: "PID",
    summary: "PID controller with output limits, anti-windup and manual mode",
    source: "\
(* PID, positional form: out = kp * (err + integral(err) / ti + td * d err / dt), limited to
   [out_min, out_max]. ti = 0 turns the integral off, td = 0 the derivative. The integral stops
   while the output sits at a limit and the integral would push it further (anti-windup; the test
   is on the change of the integral, so a negative kp for cooling works the same). In manual the
   output follows man_out and the integral is set so that the change back to automatic is smooth;
   with ti = 0 that offset is kept as a fixed bias (it is not integrated further). *)
FUNCTION_BLOCK PID
VAR_INPUT
    pv : REAL; sp : REAL;
    kp : REAL := 1.0; ti : REAL := 0.0; td : REAL := 0.0;
    dt : REAL := 0.01;
    out_min : REAL := 0.0; out_max : REAL := 100.0;
    manual : BOOL; man_out : REAL;
END_VAR
VAR_OUTPUT out : REAL; err : REAL; END_VAR
VAR integ : REAL; prev_err : REAL; deriv : REAL; cand : REAL; raw : REAL; started : BOOL; END_VAR
err := sp - pv;
IF NOT started THEN
    prev_err := err;
    started := TRUE;
END_IF;
IF manual THEN
    out := LIMIT(out_min, man_out, out_max);
    integ := out - kp * err;
    prev_err := err;
ELSIF dt > 0.0 THEN
    deriv := td * (err - prev_err) / dt;
    prev_err := err;
    IF ti > 0.0 THEN
        cand := integ + kp * err * dt / ti;
    ELSE
        cand := integ;
    END_IF;
    raw := kp * err + cand + kp * deriv;
    IF raw > out_max THEN
        IF cand < integ THEN
            integ := cand;
        END_IF;
        out := out_max;
    ELSIF raw < out_min THEN
        IF cand > integ THEN
            integ := cand;
        END_IF;
        out := out_min;
    ELSE
        integ := cand;
        out := raw;
    END_IF;
END_IF;
END_FUNCTION_BLOCK
",
};

pub const MOTOR_STARTER: LibBlock = LibBlock {
    name: "MotorStarter",
    summary: "Direct-on-line starter with contactor feedback monitoring and a latched fault",
    source: "\
(* MotorStarter: start seals in; stop_ok is the NC stop chain (TRUE = healthy), overload_ok the
   thermal relay (TRUE = healthy), feedback the contactor auxiliary contact. The fault latches when
   the contactor is commanded and the feedback does not come within fb_time, when the feedback is
   on without a command (welded contactor), or when the overload trips. ack clears it once the
   cause is gone. A start held down through a fault, a stop or an ack does not restart the motor:
   start must be released and pressed again. A start that is already on at the first scan
   starts the motor. *)
FUNCTION_BLOCK MotorStarter
VAR_INPUT
    start : BOOL; stop_ok : BOOL; overload_ok : BOOL; feedback : BOOL; ack : BOOL;
    fb_time : TIME := T#2s;
END_VAR
VAR_OUTPUT contactor : BOOL; running : BOOL; fault : BOOL; END_VAR
VAR t_cmd : TON; t_weld : TON; blocked : BOOL; END_VAR
t_cmd(IN := contactor AND NOT feedback, PT := fb_time);
t_weld(IN := feedback AND NOT contactor, PT := fb_time);
IF t_cmd.Q OR t_weld.Q OR NOT overload_ok THEN
    fault := TRUE;
END_IF;
IF ack AND overload_ok AND NOT t_cmd.Q AND NOT t_weld.Q THEN
    fault := FALSE;
END_IF;
IF NOT stop_ok OR fault THEN
    blocked := start;
ELSIF NOT start THEN
    blocked := FALSE;
END_IF;
IF NOT stop_ok OR fault THEN
    contactor := FALSE;
ELSIF (start AND NOT blocked) OR contactor THEN
    contactor := TRUE;
END_IF;
running := contactor AND feedback;
END_FUNCTION_BLOCK
",
};

/// Every block, in the order a menu lists them.
pub const ALL: [LibBlock; 9] = [
    HYSTERESIS,
    SCALE,
    BLINK,
    DEBOUNCE,
    LAG,
    RAMP,
    INTEGRATOR,
    PID,
    MOTOR_STARTER,
];

/// The block called `name` (case-insensitive).
pub fn find(name: &str) -> Option<LibBlock> {
    ALL.iter()
        .copied()
        .find(|b| b.name.eq_ignore_ascii_case(name))
}

/// The text of `names` one after the other, ready to put in front of a `PROGRAM`.
pub fn source_of(names: &[&str]) -> Result<String, String> {
    let mut out = String::new();
    for n in names {
        let b = find(n).ok_or_else(|| format!("the library has no block `{n}`"))?;
        out.push_str(b.source);
        out.push('\n');
    }
    Ok(out)
}

/// True when the program text defines a function block or function called `name`: comments do
/// not count, blanks and tabs between the words do not matter, and `PID2` is not `PID`.
pub fn defines(program_text: &str, name: &str) -> bool {
    let clean = super::plcopen_write::strip_comments(program_text);
    let mut words = clean
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter(|w| !w.is_empty());
    while let Some(w) = words.next() {
        if (w.eq_ignore_ascii_case("function_block") || w.eq_ignore_ascii_case("function"))
            && words.next().is_some_and(|n| n.eq_ignore_ascii_case(name))
        {
            return true;
        }
    }
    false
}

/// Puts the block in front of the program text unless the text already defines it (as
/// `FUNCTION_BLOCK name` or `FUNCTION name`, see [`defines`]). Returns the new text.
pub fn add_to(program_text: &str, block: LibBlock) -> String {
    if defines(program_text, block.name) {
        return program_text.to_owned();
    }
    format!("{}\n{}", block.source, program_text)
}
