//! The project templates of File > Templates and examples: the overhead crane, the pump station and
//! the motor control centre. Each has the template builder (`crane`, `plants`) and its options window
//! (`crane_window`, `plants_window`).

pub(super) use novo_examples::gallery::template::{crane, plants};
mod crane_window;
mod plants_window;

#[cfg(test)]
mod tests {
    mod crane;
    mod plants;
}
