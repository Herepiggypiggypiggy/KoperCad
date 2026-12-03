//! Cables in the app: the cable editing controls in the Cables drawer (`controls`) and the core
//! table with the cable proposals (`cores`).

pub(in crate::app) mod controls;
pub(in crate::app) mod cores;

#[cfg(test)]
mod tests {
    mod cores;
    mod proposals_fixture;
}
