//! The wires area: the wire panel in the inspector (`panel`), the wire-it list export (`it_export`)
//! and the wire production sheet and page (`production`).

pub(in crate::app) mod it_export;
pub(in crate::app) mod panel;
pub(in crate::app) mod production;

#[cfg(test)]
mod tests {
    mod panel;
    mod set;
}
