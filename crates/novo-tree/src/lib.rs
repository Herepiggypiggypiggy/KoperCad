//! The unified project tree (readiness plan, phase 1; `handoff/project-tree`).
//!
//! One tree that knows both worlds: the project's locations (IEC 81346
//! `+location`) with their function groups and schematic pages, and under an
//! enclosure its cabinet, surfaces, rails and ducts. Pure: no egui, built from
//! a [`novo_core::Project`] and tested on a plain document.
//!
//! The model still lives in `novo-app` (`app/project_tree`); this crate is the
//! registered home it moves to in a follow-up pull request.
