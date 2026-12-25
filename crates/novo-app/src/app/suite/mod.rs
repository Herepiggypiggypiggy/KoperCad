//! Parts shared by the suite windows (factory builder, PLC, conveyor, crane) that need
//! more than the theme: the preview pane and the off-thread drawing of its picture.
//! The step bar and the preset cards are in `novo_theme::kit`.

mod preview;

pub(in crate::app) use preview::{Pane, Pictures, pane_width};
