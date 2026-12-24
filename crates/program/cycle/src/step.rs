// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

/// How a cycle steps: its positions, and its `smart` and `wrap`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stepping {
    pub positions: usize,
    pub smart: bool,
    pub wrap: bool,
}

/// What a press of a cycle does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Step {
    /// Where the cycle stood once it looked at the values, before it stepped.
    pub stood: Option<usize>,
    /// The position the press applies; none where it does nothing, at an end of a cycle that does not wrap.
    pub to: Option<usize>,
}

/// A press of a cycle that stood at `at`, `stands` saying whether a position's values are the state's, forward or
/// `back`, as the loader steps it (OV `KeyOverrideCycle::UpdateCurrent`, `DownEvent`, `BackEvent`).
pub fn step(cycle: Stepping, at: Option<usize>, stands: impl Fn(usize) -> bool, back: bool) -> Step {
    let n = cycle.positions;
    let stood = stood(cycle, at, stands);
    if n == 0 {
        return Step { stood, to: None };
    }
    let to = match (stood, back) {
        (None, false) => Some(0),
        (None, true) => Some(n - 1),
        (Some(p), false) if cycle.wrap => Some((p + 1) % n),
        (Some(p), true) if cycle.wrap => Some(if p == 0 { n - 1 } else { (p - 1).min(n - 1) }),
        (Some(p), false) => (p + 1 < n).then_some(p + 1),
        (Some(p), true) => p.checked_sub(1).map(|p| p.min(n - 1)),
    };
    Step { stood, to }
}

/// Where a cycle that stood at `at` stands once it looks at the values, `stands` saying whether a position's are the
/// state's: its own place where they still are, else the first position whose are (OV `UpdateCurrent`).
pub fn stood(cycle: Stepping, at: Option<usize>, stands: impl Fn(usize) -> bool) -> Option<usize> {
    let n = cycle.positions;
    if !cycle.smart || at.is_some_and(|p| p < n && stands(p)) {
        return at;
    }
    (0..n).find(|&p| Some(p) != at && stands(p)).or(at)
}

#[cfg(test)]
mod tests {
    use super::{step, stood, Step, Stepping};

    const SMART: Stepping = Stepping { positions: 4, smart: true, wrap: true };

    #[test]
    fn a_cycle_steps_from_where_its_values_put_it_keeping_its_place_where_they_still_do() {
        let at = |current, values: &[usize], back| step(SMART, current, |p| values.contains(&p), back);
        assert_eq!(at(None, &[], false), Step { stood: None, to: Some(0) }, "nothing matched: the first position");
        assert_eq!(at(None, &[], true), Step { stood: None, to: Some(3) }, "and back to the last");
        assert_eq!(at(Some(2), &[0, 2], false).to, Some(3), "equal positions: its own place kept");
        assert_eq!(at(Some(1), &[0, 2], false).to, Some(1), "out of step: the first that matches");
        assert_eq!(at(Some(1), &[], false).to, Some(2), "nothing matches: it steps from where it was");
        assert_eq!(at(Some(3), &[3], false).to, Some(0));
        assert_eq!(at(Some(0), &[0], true).to, Some(3));
        assert_eq!(at(Some(2), &[2], true).to, Some(1));
        assert_eq!(at(Some(5), &[], true).to, Some(3), "back from past the end: the last position");
        assert_eq!(stood(SMART, Some(4), |p| p == 1 || p == 4), Some(1), "a place past the end is never its own");
        assert_eq!(at(Some(5), &[], false), Step { stood: Some(5), to: Some(2) }, "a place past a shorter cycle's end steps on from it");
    }

    #[test]
    fn a_cycle_that_does_not_wrap_stops_at_its_ends_and_one_that_is_not_smart_keeps_its_own_count() {
        let held = Stepping { positions: 3, smart: false, wrap: false };
        assert_eq!(step(held, Some(2), |_| false, false), Step { stood: Some(2), to: None });
        assert_eq!(step(held, Some(0), |_| false, true), Step { stood: Some(0), to: None });
        assert_eq!(step(held, Some(5), |_| false, true).to, Some(2));
        assert_eq!(step(held, Some(0), |p| p == 2, false).to, Some(1), "not smart: the values are not read");
    }
}
