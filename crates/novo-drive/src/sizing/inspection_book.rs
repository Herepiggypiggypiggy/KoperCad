//! Maintenance and inspection book of a crane (crane kit): what is due, what is overdue.
//!
//! The person lists the parts and the interval they keep for each (from the maker's manual or the
//! inspection plan of the site) and how many days ago each was last done. This module only does the
//! date arithmetic and the sorting. It names no interval itself: a figure that comes from a
//! standard we do not hold is never filled in. A planning aid, not an inspection record.

/// One line of the book.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub part: String,
    /// Days between two inspections; 0 means the interval was not given.
    pub interval_days: f64,
    /// Days since the last one; negative or not given counts as never done.
    pub days_since: Option<f64>,
    pub note: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum State {
    Overdue,
    DueSoon,
    NoInterval,
    NeverDone,
    Ok,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub entry: Entry,
    pub state: State,
    /// Days left (negative: overdue); `None` without an interval or a last date.
    pub days_left: Option<f64>,
}

/// Sorts the entries: overdue first (most overdue on top), then due soon, then the rest.
pub fn inspection_book(entries: &[Entry], warn_days: f64) -> Vec<Line> {
    let mut lines: Vec<Line> = entries
        .iter()
        .map(|e| {
            let (state, days_left) = if e.interval_days.is_nan() || e.interval_days <= 0.0 {
                (State::NoInterval, None)
            } else {
                match e.days_since {
                    Some(d) if d >= 0.0 => {
                        let left = e.interval_days - d;
                        let s = if left < 0.0 {
                            State::Overdue
                        } else if left <= warn_days {
                            State::DueSoon
                        } else {
                            State::Ok
                        };
                        (s, Some(left))
                    }
                    _ => (State::NeverDone, None),
                }
            };
            Line {
                entry: e.clone(),
                state,
                days_left,
            }
        })
        .collect();
    lines.sort_by(|a, b| {
        a.state.cmp(&b.state).then(
            a.days_left
                .unwrap_or(0.0)
                .total_cmp(&b.days_left.unwrap_or(0.0)),
        )
    });
    lines
}

pub fn report(lines: &[Line]) -> String {
    let mut out = String::from(
        "Inspection book (a planning aid from your own intervals; not an inspection record)\n",
    );
    if lines.is_empty() {
        out.push_str("No parts listed\n");
        return out;
    }
    for l in lines {
        let what = match (l.state, l.days_left) {
            (State::Overdue, Some(d)) => format!("OVERDUE by {:.0} days", -d),
            (State::DueSoon, Some(d)) => format!("due in {d:.0} days"),
            (State::Ok, Some(d)) => format!("ok, {d:.0} days left"),
            (State::NeverDone, _) => "never done, last date not given".to_owned(),
            _ => "no interval given, not judged".to_owned(),
        };
        let note = if l.entry.note.is_empty() {
            String::new()
        } else {
            format!(" ({})", l.entry.note)
        };
        out.push_str(&format!("{}: {what}{note}\n", l.entry.part));
    }
    let count = |s: State| lines.iter().filter(|l| l.state == s).count();
    out.push_str(&format!(
        "Summary: {} overdue, {} due soon, {} never done, {} without interval\n",
        count(State::Overdue),
        count(State::DueSoon),
        count(State::NeverDone),
        count(State::NoInterval)
    ));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(part: &str, interval: f64, since: Option<f64>) -> Entry {
        Entry {
            part: part.into(),
            interval_days: interval,
            days_since: since,
            note: String::new(),
        }
    }

    #[test]
    fn overdue_comes_first_and_the_most_overdue_on_top() {
        let l = inspection_book(
            &[
                e("rope", 365.0, Some(100.0)),
                e("brake", 90.0, Some(120.0)),
                e("limit", 90.0, Some(200.0)),
                e("hook", 365.0, Some(350.0)),
            ],
            30.0,
        );
        let names: Vec<_> = l.iter().map(|x| x.entry.part.as_str()).collect();
        assert_eq!(names, ["limit", "brake", "hook", "rope"]);
        assert_eq!(l[0].state, State::Overdue);
        assert_eq!(l[2].state, State::DueSoon);
        assert_eq!(l[3].state, State::Ok);
    }

    #[test]
    fn a_missing_interval_or_date_is_said_not_guessed() {
        let l = inspection_book(&[e("a", 0.0, Some(5.0)), e("b", 30.0, None)], 14.0);
        let r = report(&l);
        assert!(r.contains("a: no interval given, not judged"), "{r}");
        assert!(r.contains("b: never done"), "{r}");
        assert!(r.contains("1 never done, 1 without interval"), "{r}");
    }

    #[test]
    fn an_empty_book_says_so() {
        assert!(report(&inspection_book(&[], 14.0)).contains("No parts listed"));
    }
}
