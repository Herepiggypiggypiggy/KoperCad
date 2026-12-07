//! The virtual operator controller of the live view: the card, the import wizard, the live
//! state, the machine bindings, the gamepad pad and the drawn widgets.
//! Find it in the app under Live view, Controller.

pub(in crate::app) mod card;
pub(in crate::app) mod import;
pub(in crate::app) mod live;
pub(in crate::app) mod machine;
pub(in crate::app) mod pad;
pub(in crate::app) mod widgets;

#[cfg(test)]
mod tests;
