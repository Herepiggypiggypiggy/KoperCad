//! The project templates of File > Templates and examples: the overhead crane, the pump station and
//! the motor control centre. Each has the template builder (`crane`, `plants`) and its options window
//! (`plants_window`; the crane has no window in the program: the crane kit configures it).

pub(super) use novo_examples::gallery::template::{crane, crane_parts, plants};
mod plants_window;

#[cfg(test)]
mod tests {
    mod crane;
    mod plants;
}
