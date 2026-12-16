//! Lesson proofs: tests that replay every shipped lesson step by step through the
//! real window and check the lesson claims against the engines. Test code only.
//! Find the lessons in the app under Help, Learn.

#[cfg(test)]
mod claims_alu305a_tests;
#[cfg(test)]
mod claims_alu305b_tests;
#[cfg(test)]
mod claims_alu308c_tests;
#[cfg(test)]
mod claims_alu308d_tests;
#[cfg(test)]
mod claims_alu309_tests;
mod claims_alu313_tests;
mod claims_alu319_tests;
mod claims_alu322_tests;
mod claims_alu_302_tests;
mod claims_alu_310_311_tests;
mod claims_alu_tests;
mod claims_bench_tests;
mod claims_cost_tests;
mod claims_kop402_tests;
mod claims_kop403_tests;
mod claims_kop405_tests;
mod claims_kop406_tests;
mod claims_kop407_tests;
mod claims_kop408_tests;
mod claims_kop409_tests;
mod claims_lea102_tests;
mod claims_lea105_tests;
mod claims_lead106_tests;
mod claims_safety_tests;
mod claims_tests;
mod claims_tin201_tests;
mod claims_tin207_tests;
mod claims_tin213_tests;
mod claims_tin_graded_tests;
mod claims_tin_tests;
#[cfg(test)]
mod placing_parts_walk_tests;
pub(in crate::app) mod verify_cables_tests;
mod verify_outputs_tests;
mod verify_terminals_tests;
