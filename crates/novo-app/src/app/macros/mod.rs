//! Macros: the Place window and Save as macro (`actions`), the Macros browser (`browser`), the
//! parameter editor (`editor`), the mounting suggestion card (`mounting`) and the thumbnails
//! (`thumb`).

pub(in crate::app) mod actions;
pub(in crate::app) mod browser;
pub(in crate::app) mod editor;
pub(in crate::app) mod mounting;
pub(in crate::app) mod thumb;

#[cfg(test)]
mod tests {
    mod actions;
    mod browser;
    mod company;
    mod editor;
}
