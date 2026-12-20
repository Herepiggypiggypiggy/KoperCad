//! Fitting a row of tabs beside reserved controls (the header of a docked
//! panel). Pure arithmetic, so the guard test can run it at every width.

/// How a tab row is drawn in the room it has.
#[derive(Clone, Debug, PartialEq)]
pub struct TabFit {
    /// The current tab shows its name next to its icon.
    pub label_on_current: bool,
    /// Indices drawn in the row, in order.
    pub visible: Vec<usize>,
    /// Indices behind the overflow button (empty when everything fits).
    pub overflow: Vec<usize>,
}

/// `avail` is the width left of the reserved controls. `full[i]` is the width
/// of tab i with its icon only, `current_label` the extra width the current
/// tab needs to show its name, `more` the width of the overflow button.
/// Order of giving way: the current tab's name, then tabs into the overflow
/// menu from the last; the current tab is never moved into the menu.
pub fn tab_fit(avail: f32, icons: &[f32], current: usize, current_label: f32, more: f32) -> TabFit {
    let all: Vec<usize> = (0..icons.len()).collect();
    let total: f32 = icons.iter().sum();
    if total + current_label <= avail {
        return TabFit {
            label_on_current: true,
            visible: all,
            overflow: vec![],
        };
    }
    if total <= avail {
        return TabFit {
            label_on_current: false,
            visible: all,
            overflow: vec![],
        };
    }
    // Keep the current tab and as many others, in order, as fit beside the
    // overflow button.
    let mut room = avail - more - icons.get(current).copied().unwrap_or(0.0);
    let mut keep = vec![false; icons.len()];
    if current < keep.len() {
        keep[current] = true;
    }
    for (i, w) in icons.iter().enumerate() {
        if i != current && *w <= room {
            keep[i] = true;
            room -= w;
        }
    }
    let visible = (0..icons.len()).filter(|i| keep[*i]).collect();
    let overflow = (0..icons.len()).filter(|i| !keep[*i]).collect();
    TabFit {
        label_on_current: false,
        visible,
        overflow,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn room_for_everything_shows_the_name() {
        let f = tab_fit(300.0, &[26.0; 4], 1, 60.0, 26.0);
        assert!(f.label_on_current && f.overflow.is_empty());
    }

    #[test]
    fn tight_drops_the_name_then_overflows_from_the_end() {
        let f = tab_fit(110.0, &[26.0; 4], 1, 60.0, 26.0);
        assert!(!f.label_on_current && f.overflow.is_empty());
        let f = tab_fit(80.0, &[26.0; 4], 2, 60.0, 26.0);
        assert!(f.visible.contains(&2) && !f.overflow.is_empty());
        let used: f32 = f.visible.len() as f32 * 26.0 + 26.0;
        assert!(used <= 80.0);
    }

    #[test]
    fn never_wider_than_the_room_when_a_tab_fits() {
        for w in 30..400 {
            let w = w as f32;
            let f = tab_fit(w, &[26.0; 4], 3, 60.0, 26.0);
            let more = if f.overflow.is_empty() { 0.0 } else { 26.0 };
            let used =
                f.visible.len() as f32 * 26.0 + more + if f.label_on_current { 60.0 } else { 0.0 };
            if w >= 52.0 {
                assert!(used <= w, "width {w}: used {used}");
            }
        }
    }
}
