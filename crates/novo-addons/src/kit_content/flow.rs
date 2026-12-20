//! The walk through a stepped wizard (`Wizard::steps`): which pages are shown for the answers so
//! far, where the person is, what Next may do, and the review page before the generator runs.
//!
//! Pure data and no UI: the app draws what [`Flow`] says (header with the pages, the fields of the
//! current page, Back, Next, Create) and the tests drive it the same way.
//!
//! Rules:
//! - A page is shown when its own condition holds and at least one of its fields is shown. A
//!   wizard without `[[step]]` is one page.
//! - **Next** is refused while a shown field of the current page has a problem; the problems are
//!   returned so the page can mark them. **Back** never validates.
//! - A person may jump to any page already passed, never ahead of the first page that still has a
//!   problem.
//! - A wizard of several pages ends with the review; a one-page wizard has none.
//! - The last page is followed by the review: one line per shown answer, each naming its page so
//!   the person can go back to change it. **Create** is allowed only from the review (from the page itself when there is one page), and only
//!   when no shown field anywhere has a problem; otherwise the flow moves to the first page that
//!   has one.
//! - When an answer hides the current page (or pages ahead), the flow stays on the nearest page
//!   that is still shown. Pages passed earlier and hidden later are not asked again, and their
//!   answers are not used (hidden fields take the generator's defaults, see [`Wizard::params`]).

use serde_json::Value;

use super::generators::GeneratorSpec;
use super::wizard::{Answers, FieldKind, NoPicks, OptionDecl, PickProvider, Problem, Wizard};

/// What the flow needs to judge answers: the generators of this program and the host's parts.
#[derive(Clone, Copy)]
pub struct Ctx<'a> {
    pub generators: &'a [GeneratorSpec],
    pub picks: &'a dyn PickProvider,
}

impl<'a> Ctx<'a> {
    /// No catalogue lookups: `pick` fields use their own options.
    pub fn new(generators: &'a [GeneratorSpec]) -> Ctx<'a> {
        Ctx {
            generators,
            picks: &NoPicks,
        }
    }
}

/// One shown page: the step it comes from and the fields on it.
#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    /// Step id; empty for the one page of a wizard without steps.
    pub step: String,
    pub title: String,
    pub help: String,
    /// Indexes into `Wizard::fields`, in order, of the shown fields.
    pub fields: Vec<usize>,
}

/// One line of the review page.
#[derive(Debug, Clone, PartialEq)]
pub struct ReviewLine {
    /// The page the answer was given on (index into [`Wizard::pages`]).
    pub page: usize,
    pub label: String,
    /// The answer as the person reads it ("2 falls", "On", "3 rows").
    pub value: String,
    pub estimate: bool,
}

/// Where the person is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Page(usize),
    Review,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Flow {
    /// Step id of the current page; `None` is the review.
    at: Option<String>,
    /// Highest page index reached (jumps ahead of it are refused).
    reached: usize,
}

impl Wizard {
    /// The pages shown for these answers, in order.
    pub fn pages(&self, answers: &Answers) -> Vec<Page> {
        let shown = |i: usize| self.is_visible(i, answers);
        if self.steps.is_empty() {
            return vec![Page {
                step: String::new(),
                title: self.title.clone(),
                help: self.help.clone(),
                fields: (0..self.fields.len()).filter(|&i| shown(i)).collect(),
            }];
        }
        self.steps
            .iter()
            .filter_map(|s| {
                let fields: Vec<usize> = self
                    .fields
                    .iter()
                    .enumerate()
                    .filter(|(i, f)| f.in_step == s.id && shown(*i))
                    .map(|(i, _)| i)
                    .collect();
                (!fields.is_empty()).then(|| Page {
                    step: s.id.clone(),
                    title: s.title.clone(),
                    help: s.help.clone(),
                    fields,
                })
            })
            .collect()
    }

    /// Problems among the shown fields of one page.
    pub fn page_problems(&self, page: &Page, answers: &Answers, ctx: &Ctx) -> Vec<Problem> {
        self.problems_with(answers, ctx.generators, ctx.picks)
            .into_iter()
            .filter(|p| {
                page.fields
                    .iter()
                    .any(|&i| self.fields.get(i).is_some_and(|f| f.id == p.field))
            })
            .collect()
    }

    /// The review lines for these answers.
    pub fn review(&self, answers: &Answers, picks: &dyn PickProvider) -> Vec<ReviewLine> {
        let mut out = Vec::new();
        for (n, page) in self.pages(answers).iter().enumerate() {
            for &i in &page.fields {
                let f = &self.fields[i];
                let v = answers.get(&f.id).unwrap_or(&Value::Null);
                out.push(ReviewLine {
                    page: n,
                    label: f.label.clone(),
                    value: show_answer(f, v, &self.options_of(i, answers, picks)),
                    estimate: f.estimate,
                });
            }
        }
        out
    }
}

fn number_text(x: f64) -> String {
    if x.fract() == 0.0 && x.abs() < 1e15 {
        format!("{x:.0}")
    } else {
        let t = format!("{x:.4}");
        t.trim_end_matches('0').trim_end_matches('.').to_owned()
    }
}

fn show_answer(f: &super::wizard::FieldDecl, v: &Value, offered: &[OptionDecl]) -> String {
    match f.kind {
        FieldKind::Number => v.as_f64().map_or("-".into(), |x| {
            if f.unit.is_empty() {
                number_text(x)
            } else {
                format!("{} {}", number_text(x), f.unit)
            }
        }),
        FieldKind::Choice | FieldKind::Pick => offered
            .iter()
            .find(|o| Some(o.value.as_str()) == v.as_str())
            .map_or("-".into(), |o| o.label.clone()),
        FieldKind::Toggle => if v.as_bool() == Some(true) {
            "On"
        } else {
            "Off"
        }
        .into(),
        FieldKind::Text => match v.as_str() {
            Some("") | None => "-".into(),
            Some(t) => t.to_owned(),
        },
        FieldKind::Table => match v.as_array().map_or(0, Vec::len) {
            1 => "1 row".into(),
            n => format!("{n} rows"),
        },
    }
}

impl Default for Flow {
    fn default() -> Self {
        Flow::new()
    }
}

impl Flow {
    pub fn new() -> Flow {
        Flow {
            at: Some(String::new()),
            reached: 0,
        }
    }

    /// Where the person is, for these answers. A page that has become hidden resolves to the
    /// nearest shown page at or before it, else the first.
    pub fn place(&self, wizard: &Wizard, answers: &Answers) -> Place {
        let pages = wizard.pages(answers);
        match &self.at {
            None => Place::Review,
            Some(step) => Place::Page(self.resolve(wizard, &pages, step)),
        }
    }

    fn resolve(&self, wizard: &Wizard, pages: &[Page], step: &str) -> usize {
        if let Some(i) = pages.iter().position(|p| p.step == step) {
            return i;
        }
        // The step is hidden now (or the initial empty marker): the last shown page whose step is
        // declared before it; the first page when none is, or when the marker is the initial one.
        let want = wizard.step_index(step);
        pages
            .iter()
            .rposition(|p| match (wizard.step_index(&p.step), want) {
                (Some(a), Some(b)) => a < b,
                _ => false,
            })
            .unwrap_or(0)
    }

    fn set(&mut self, pages: &[Page], index: usize) {
        let i = index.min(pages.len().saturating_sub(1));
        self.at = Some(pages.get(i).map(|p| p.step.clone()).unwrap_or_default());
        self.reached = self.reached.max(i);
    }

    /// Number of the highest page reached, for the header.
    pub fn reached(&self) -> usize {
        self.reached
    }

    /// Back one page; from the review to the last page. Never validates. False on the first page.
    pub fn back(&mut self, wizard: &Wizard, answers: &Answers) -> bool {
        let pages = wizard.pages(answers);
        match self.place(wizard, answers) {
            Place::Review => {
                let last = pages.len().saturating_sub(1);
                self.set(&pages, last);
                true
            }
            Place::Page(0) => false,
            Place::Page(i) => {
                self.set(&pages, i - 1);
                true
            }
        }
    }

    /// Next page, or the review after the last. `Err` lists the problems of the current page
    /// and the flow stays where it is. On the review `next` does nothing (`Ok`): use
    /// [`Flow::finish`].
    pub fn next(
        &mut self,
        wizard: &Wizard,
        answers: &Answers,
        ctx: &Ctx,
    ) -> Result<(), Vec<Problem>> {
        let pages = wizard.pages(answers);
        let Place::Page(i) = self.place(wizard, answers) else {
            return Ok(());
        };
        let problems = wizard.page_problems(&pages[i], answers, ctx);
        if !problems.is_empty() {
            return Err(problems);
        }
        if i + 1 < pages.len() {
            self.set(&pages, i + 1);
        } else if pages.len() > 1 {
            self.at = None;
            self.reached = self.reached.max(pages.len());
        }
        Ok(())
    }

    /// Jump to a page already reached (or any earlier one). Refused (false) when the page is
    /// ahead of the person, or ahead of the first page that still has a problem.
    pub fn goto(&mut self, wizard: &Wizard, answers: &Answers, ctx: &Ctx, page: usize) -> bool {
        let pages = wizard.pages(answers);
        if page >= pages.len() || page > self.reached {
            return false;
        }
        if let Some(bad) = first_bad(wizard, &pages, answers, ctx)
            && page > bad
        {
            return false;
        }
        self.set(&pages, page);
        true
    }

    /// Create: `Ok` only on the review with no problem anywhere. Otherwise the flow moves to the
    /// first page with a problem (or to the review when called from a page) and `Err` lists them.
    pub fn finish(
        &mut self,
        wizard: &Wizard,
        answers: &Answers,
        ctx: &Ctx,
    ) -> Result<(), Vec<Problem>> {
        let pages = wizard.pages(answers);
        let problems = wizard.problems_with(answers, ctx.generators, ctx.picks);
        if !problems.is_empty() {
            if let Some(bad) = first_bad(wizard, &pages, answers, ctx) {
                self.set(&pages, bad);
            }
            return Err(problems);
        }
        if self.at.is_some() && pages.len() > 1 {
            // Not on the review yet: show it first, so the person sees what will be made.
            self.at = None;
            self.reached = self.reached.max(pages.len());
            return Err(Vec::new());
        }
        Ok(())
    }
}

fn first_bad(wizard: &Wizard, pages: &[Page], answers: &Answers, ctx: &Ctx) -> Option<usize> {
    pages
        .iter()
        .position(|p| !wizard.page_problems(p, answers, ctx).is_empty())
}

#[cfg(test)]
mod tests {
    use super::super::generators::GENERATORS;
    use super::*;
    use serde_json::json;

    const STEPPED: &str = r#"
format = 2
[wizard]
id = "stepped"
title = "Stepped"
generator = "generate.crane_project"

[[step]]
id = "hoists"
title = "Hoists"

[[step]]
id = "drives"
title = "Drives"
help = "How the motions are driven."

[[step]]
id = "travel"
title = "Travel"
visible_if = { field = "units", at_least = 2 }

[[field]]
id = "units"
label = "Hoist units"
kind = "number"
param = "hoist_units"
in_step = "hoists"
min = 1
max = 4
default = 1

[[field]]
id = "hoist"
label = "Hoist drive"
kind = "choice"
param = "hoist_drive"
in_step = "drives"
options = [{ value = "two_speed", label = "Two-speed" }, { value = "frequency", label = "Frequency drive" }]

[[field]]
id = "travel"
label = "Travel drive"
kind = "choice"
param = "travel_drive"
in_step = "travel"
default = "frequency"
options = [{ value = "two_speed", label = "Two-speed" }, { value = "frequency", label = "Frequency drive" }]
"#;

    fn ctx() -> Ctx<'static> {
        Ctx::new(GENERATORS)
    }

    fn wiz() -> Wizard {
        Wizard::parse(STEPPED, GENERATORS).unwrap()
    }

    fn ids(w: &Wizard, a: &Answers) -> Vec<String> {
        w.pages(a).into_iter().map(|p| p.step).collect()
    }

    #[test]
    fn a_page_with_a_false_condition_is_not_shown() {
        let w = wiz();
        let mut a = w.defaults(GENERATORS);
        assert_eq!(ids(&w, &a), ["hoists", "drives"]);
        a.insert("units".into(), json!(2));
        assert_eq!(ids(&w, &a), ["hoists", "drives", "travel"]);
    }

    #[test]
    fn next_walks_to_the_review_and_back_never_checks() {
        let w = wiz();
        let a = w.defaults(GENERATORS);
        let mut f = Flow::new();
        assert_eq!(f.place(&w, &a), Place::Page(0));
        assert!(!f.back(&w, &a), "no page before the first");
        f.next(&w, &a, &ctx()).unwrap();
        assert_eq!(f.place(&w, &a), Place::Page(1));
        f.next(&w, &a, &ctx()).unwrap();
        assert_eq!(f.place(&w, &a), Place::Review);
        assert!(f.back(&w, &a));
        assert_eq!(f.place(&w, &a), Place::Page(1));
    }

    #[test]
    fn next_is_refused_while_the_page_has_a_problem_and_names_it() {
        let w = wiz();
        let mut a = w.defaults(GENERATORS);
        a.insert("units".into(), json!(9));
        let mut f = Flow::new();
        let bad = f.next(&w, &a, &ctx()).unwrap_err();
        assert_eq!(bad.len(), 1);
        assert_eq!(bad[0].field, "units");
        assert_eq!(f.place(&w, &a), Place::Page(0), "stays");
        a.insert("units".into(), json!(3));
        f.next(&w, &a, &ctx()).unwrap();
        assert_eq!(f.place(&w, &a), Place::Page(1));
    }

    #[test]
    fn a_problem_on_a_later_page_is_not_looked_at_yet() {
        let w = wiz();
        let mut a = w.defaults(GENERATORS);
        a.insert("hoist".into(), json!("rubbish"));
        let mut f = Flow::new();
        f.next(&w, &a, &ctx()).unwrap();
        assert!(f.next(&w, &a, &ctx()).is_err());
    }

    #[test]
    fn jumping_is_limited_to_pages_reached_and_not_past_a_problem() {
        let w = wiz();
        let mut a = w.defaults(GENERATORS);
        a.insert("units".into(), json!(2));
        let mut f = Flow::new();
        assert!(!f.goto(&w, &a, &ctx(), 2), "never reached");
        f.next(&w, &a, &ctx()).unwrap();
        f.next(&w, &a, &ctx()).unwrap();
        assert_eq!(f.place(&w, &a), Place::Page(2));
        assert!(f.goto(&w, &a, &ctx(), 0));
        // The person changes an early answer to something wrong: later pages are closed.
        a.insert("units".into(), json!(0));
        assert!(!f.goto(&w, &a, &ctx(), 1));
        assert!(f.goto(&w, &a, &ctx(), 0));
    }

    #[test]
    fn create_needs_the_review_and_no_problem_anywhere() {
        let w = wiz();
        let mut a = w.defaults(GENERATORS);
        let mut f = Flow::new();
        // From a page: moves to the review first, nothing is made.
        assert_eq!(f.finish(&w, &a, &ctx()), Err(Vec::new()));
        assert_eq!(f.place(&w, &a), Place::Review);
        f.finish(&w, &a, &ctx()).unwrap();
        // A problem found late sends the person to its page.
        a.insert("hoist".into(), json!("rubbish"));
        let bad = f.finish(&w, &a, &ctx()).unwrap_err();
        assert_eq!(bad[0].field, "hoist");
        assert_eq!(f.place(&w, &a), Place::Page(1));
    }

    #[test]
    fn an_answer_that_hides_the_current_page_moves_the_person_to_the_nearest_shown_one() {
        let w = wiz();
        let mut a = w.defaults(GENERATORS);
        a.insert("units".into(), json!(2));
        let mut f = Flow::new();
        f.next(&w, &a, &ctx()).unwrap();
        f.next(&w, &a, &ctx()).unwrap();
        assert_eq!(f.place(&w, &a), Place::Page(2));
        a.insert("units".into(), json!(1));
        assert_eq!(f.place(&w, &a), Place::Page(1), "the travel page is gone");
    }

    #[test]
    fn the_review_lists_shown_answers_with_their_page_and_text() {
        let w = wiz();
        let mut a = w.defaults(GENERATORS);
        a.insert("hoist".into(), json!("frequency"));
        let r = w.review(&a, &NoPicks);
        assert_eq!(r.len(), 2);
        assert_eq!(
            (r[0].label.as_str(), r[0].value.as_str()),
            ("Hoist units", "1")
        );
        assert_eq!(r[1].value, "Frequency drive");
        assert_eq!(r[1].page, 1);
        a.insert("units".into(), json!(2));
        assert_eq!(w.review(&a, &NoPicks).len(), 3);
    }

    #[test]
    fn a_wizard_without_steps_is_one_page_and_has_no_review() {
        let one = STEPPED
            .replace("format = 2", "format = 1")
            .split("[[step]]")
            .next()
            .unwrap()
            .to_owned()
            + &STEPPED[STEPPED.find("[[field]]").unwrap()..]
                .replace("in_step = \"hoists\"\n", "")
                .replace("in_step = \"drives\"\n", "")
                .replace("in_step = \"travel\"\n", "");
        let w = Wizard::parse(&one, GENERATORS).unwrap();
        let a = w.defaults(GENERATORS);
        assert_eq!(w.pages(&a).len(), 1);
        let mut f = Flow::new();
        f.next(&w, &a, &ctx()).unwrap();
        assert_eq!(f.place(&w, &a), Place::Page(0));
        f.finish(&w, &a, &ctx()).unwrap();
    }

    #[test]
    fn step_declarations_are_checked_when_the_file_is_read() {
        let bad = |from: &str, to: &str, why: &str| {
            let e = Wizard::parse(&STEPPED.replace(from, to), GENERATORS).unwrap_err();
            assert!(e.contains(why), "{e}");
        };
        bad(
            "in_step = \"drives\"",
            "in_step = \"nowhere\"",
            "not declared",
        );
        bad("format = 2", "format = 1", "format 2");
        bad(
            "[[step]]\nid = \"drives\"",
            "[[step]]\nid = \"hoists\"\ntitle = \"Again\"\n\n[[step]]\nid = \"drives\"",
            "used twice",
        );
        bad(
            "visible_if = { field = \"units\", at_least = 2 }",
            "visible_if = { field = \"travel\", equals = \"x\" }",
            "earlier field",
        );
        // Fields out of step order.
        let swapped = STEPPED
            .replace("in_step = \"hoists\"", "in_step = \"X\"")
            .replace("in_step = \"drives\"", "in_step = \"hoists\"")
            .replace("in_step = \"X\"", "in_step = \"drives\"");
        assert!(
            Wizard::parse(&swapped, GENERATORS)
                .unwrap_err()
                .contains("order of the steps")
        );
    }
}
