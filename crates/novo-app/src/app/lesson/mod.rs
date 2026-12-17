//! Lesson proofs: tests that replay every shipped lesson step by step through the
//! real window and check the lesson claims against the engines. Test code only.
//! Find the lessons in the app under Help, Learn.

// Every `*_tests.rs` file in this folder is a module (listed by build.rs), so adding a lesson's
// claims test is adding its file: this file stays as it is and two lesson PRs never conflict here.
include!(concat!(env!("OUT_DIR"), "/lesson_test_mods.rs"));
