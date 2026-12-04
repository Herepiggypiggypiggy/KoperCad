//! The modes that take over the window: bench, build, autopilot, commissioning and the designer.

/// The modes that take over the window: bench, build, autopilot, commissioning and the designer.
#[derive(Default)]
pub(crate) struct Modes {
    /// The Bench output window (cut list, ferrules, labels), while open.
    pub(in crate::app) bench: Option<crate::app::bench::BenchState>,
    /// Build mode (guided assembly and wiring), while open.
    pub(in crate::app) build: Option<crate::app::build_mode::BuildState>,
    /// The Autopilot review list, while open.
    pub(in crate::app) autopilot: Option<crate::app::autopilot::AutopilotState>,
    /// Commissioning mode's data and panel state, once opened.
    pub(in crate::app) commissioning: Option<crate::app::commissioning::CommissioningMode>,
    /// The Report designer window, while open.
    pub(in crate::app) designer: Option<crate::app::designer::DesignerState>,
}
