//! The unified project tree model lives in the `novo-tree` crate; the
//! Navigator draws it. The tests here need the outline's edit helpers, so
//! they stay in the app.

pub(in crate::app) use novo_tree::*;

#[cfg(test)]
mod tests;
