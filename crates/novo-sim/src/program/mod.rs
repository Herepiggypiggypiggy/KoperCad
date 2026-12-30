//! A PLC program interpreter: IEC 61131-3 Structured Text and a ladder
//! notation, scanned against an I/O image.
//!
//! The subset is the one that drives control cabinets: BOOL, the integer
//! types, REAL and TIME; `IF`, `CASE`, `FOR`, `WHILE`, `REPEAT`; the standard
//! timers (`TON`, `TOF`, `TP`), counters (`CTU`, `CTD`, `CTUD`), edge
//! detectors (`R_TRIG`, `F_TRIG`) and bistables (`RS`, `SR`); the usual
//! numeric functions; direct addresses (`%IX0.0`, `%QX0.1`, `%QW2`, `%MX1.0`).
//! Also: `FUNCTION_BLOCK` and `FUNCTION` definitions with instances and calls, one-dimensional
//! `ARRAY [lo..hi] OF` an elementary type, `TYPE name : STRUCT ... END_STRUCT END_TYPE` with
//! elementary fields (read as `p.x`), `VAR RETAIN`, Instruction List (`IL ... END_IL`) and a
//! text netlist of Function Block Diagram (`FBD ... END_FBD`), Sequential Function Chart (`SFC ... END_SFC`). Each is documented in its parser
//! module. STRING holds up to 32 bytes (LEN, CONCAT, LEFT, RIGHT, MID, FIND, comparison). `TYPE` takes
//! enumerations and structures of elementary fields; `VAR_IN_OUT` belongs to function blocks; an IL jump back
//! makes a loop that the scan watchdog ends. Not in the subset yet: nested structures, arrays of blocks,
//! pointers and maker-specific instructions; the parser says so when it meets one.

mod address;
pub mod alarms;
mod ast;
mod bench;
mod blocks;
pub mod bus;
pub mod check;
mod controller;
mod coverage;
mod lexer;
mod model;
mod ops;
mod parser;
pub mod plcopen;
mod plcopen_write;
pub mod stdlib;
mod testbench;
mod value;
mod vm;
pub mod why;

pub use address::{Address, Size, Space};
pub use ast::{VarClass, VarDecl, VarType};
pub use bench::{Bench, ClosedLoop, IoMap, Unbound};
pub use blocks::FbKind;
pub use controller::{
    Breakpoint, Cmp, Condition, Controller, Divergence, Event, Fault, Force, IoImage, IoValue,
    Mode, Pause, Reaction, Recording, Replay, Restart, Sample, ScanConfig, ScanReport, ScanStats,
    Signal, Snapshot, Trend,
};
pub use coverage::{Branch, Coverage, CoverageReport, CoverageTargets};
pub use lexer::ParseError;
pub use model::{Element, ElementKind, Program, Rung, SfcChart, SfcStep, SfcTransition};
pub use testbench::{CaseResult, Failure, Suite, SuiteReport, TestCase};
pub use value::{DataType, Value, format_time};
pub use vm::{Adopted, Reading, Runtime, RuntimeError, Watch};
