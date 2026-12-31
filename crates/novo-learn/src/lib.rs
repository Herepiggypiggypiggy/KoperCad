//! Learning modules (docs/design/learning-modules.md): the lesson file
//! format, step text, checks, the step runner, the lesson catalog, the lint
//! and the person's progress.
//!
//! This crate is pure. It knows nothing of egui, the editor or the keymap:
//! the application feeds it [`Event`]s and [`Facts`] and reads back what the
//! card should show. Everything a person reads is data in the lesson files.

pub mod catalog;
pub mod check;
pub mod demo;
pub mod drift;
pub mod grade;
pub mod lesson;
pub mod lint;
pub mod markup;
pub mod pack;
pub mod programme;
pub mod progress;
pub mod quality;
pub mod runner;
pub mod scorecard;
pub mod ui;

pub use catalog::{Catalog, Entry, Files, LearningPath, ProjectRef, Track, TrackSummary};
pub use check::{Check, Event, Facts, SafetyRatingFact};
pub use demo::{Demo, DemoOp};
pub use grade::{GATES, Grade, GradeRecord, grade};
pub use lesson::{Kind, Lang, Lesson, LessonError, Status, Step, Target};
pub use lint::{Finding, Registry, Report, Severity, lint};
pub use markup::{Span, glue, parse_markup};
pub use pack::{Pack, PackReport};
pub use programme::{Course, Programme, ProgrammeStanding};
pub use progress::{Missed, Progress, REVIEW_DAYS, Standing};
pub use quality::{lesson_quality, quality};
pub use runner::{Phase, Run};
pub use ui::UiStrings;
