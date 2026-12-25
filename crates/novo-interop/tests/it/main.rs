//! All integration tests of this crate, built as one test program (linking one is much faster
//! than linking one per file). Add a new test file here as a module.

mod aml;
mod aml_drawing;
mod aml_kinds;
mod aml_roundtrip;
mod bridge;
mod compare;
mod crane;
mod crane_real;
mod dxf;
mod dxf_limits;
mod eplan;
mod eplan_nets;
mod eplan_symbols;
mod graphics;
mod part3d;
mod part3d_colours;
mod part3d_generated;
mod part3d_surfaces;
mod pins;
mod plate;
mod pxf;
mod pxf_boxes;
mod pxf_write;
mod roundtrips;
mod sheets;
mod sheets_cores;
mod sheets_create;
mod sheets_messy;
mod sheets_new_rows;
mod step;
mod underlay;
mod wiring;
