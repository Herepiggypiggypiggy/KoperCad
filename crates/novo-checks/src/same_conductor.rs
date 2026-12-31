//! A "Same conductor as" statement that is no longer followed: the drawing changed since it was
//! made, so the two names count as separate again and a place where they meet reads as a short.

use novo_sim::same::{Void, marks, statements};

use crate::{Context, Problem, ProblemKind};

pub(crate) fn run(cx: &Context<'_>, out: &mut Vec<Problem>) {
    let project = cx.project;
    for said in statements(project) {
        let Err(why) = said.holds else { continue };
        let at = marks(project, &said);
        // Nothing drawn gives the name any more: nothing to answer and nothing to short.
        if at.is_empty() {
            continue;
        }
        let name = |id| {
            project
                .potential(id)
                .map_or_else(|| "a removed potential".to_owned(), |p| p.name.clone())
        };
        let why = match why {
            Void::Gone => "that potential was removed",
            Void::Moved => "the drawing changed since it was stated",
            Void::Kinds => "they are different kinds of potential",
            Void::Converter => "the name is a converter's output",
            Void::Circle => "the names continue each other",
        };
        out.push(Problem::new(
            ProblemKind::SameConductor,
            at,
            format!(
                "“Same conductor as {}” of {} is not followed: {why}. Select its potential feed \
                 and state it again, or empty the field.",
                name(said.earlier),
                name(said.name),
            ),
        ));
    }
}
