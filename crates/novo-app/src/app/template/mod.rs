//! The project templates of File > Templates and examples: the overhead crane, the pump station and
//! the motor control centre. Each has the template builder (`crane`, `plants`) and its options window
//! (`crane_window`, `plants_window`).

pub(super) mod crane;
mod crane_window;
pub(super) mod plants;
mod plants_window;

#[cfg(test)]
mod tests {
    mod crane;
    mod plants;
}
