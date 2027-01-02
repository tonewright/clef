// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_blend::Fade;
use xxmi_logic::Condition;

/// What a section's lines assign, in order: a variable by its name, lowercased and without its `$`, and the sheet named for
/// a library's role by that role's.
#[derive(Default)]
pub struct Handed {
    values: Vec<(String, String, usize)>,
}

impl Handed {
    /// Keeps the line at `at` where it assigns a variable.
    pub fn line(&mut self, assign: Option<(&str, &str)>, at: usize) {
        let Some((key, value)) = assign else { return };
        let key = xxmi_syntax::statement::unphased(key).trim();
        let Some(name) = key.strip_prefix('$').map(str::to_ascii_lowercase) else { return };
        self.says(name, value.trim(), at);
    }

    /// Keeps `name` as holding `value` from line `at` on.
    pub fn says(&mut self, name: String, value: &str, at: usize) {
        self.values.push((name, value.to_string(), at));
    }

    /// What `name` holds at `at`, each value with where it does: the last line before to run, none where no line ran.
    pub fn held(&self, name: &str, at: &Condition, within: impl Fn(usize) -> Condition) -> Vec<(Option<&str>, Condition)> {
        let mut left = at.clone();
        let mut out: Vec<(Option<&str>, Condition)> = Vec::new();
        for (_, value, line) in self.values.iter().rev().filter(|(had, ..)| had == name) {
            let when = within(*line);
            let here = left.and(&when);
            left = left.and(&when.not());
            if !here.is_never() {
                either(&mut out, Some(value.as_str()), here);
            }
            if left.is_never() {
                break;
            }
        }
        if !left.is_never() {
            either(&mut out, None, left);
        }
        out
    }

    /// How sheer `name` leaves a draw at `at`, each with where it does; none where it holds no opacity above 0.
    pub fn opacities(&self, name: &str, at: &Condition, within: impl Fn(usize) -> Condition) -> Vec<(Option<Fade>, Condition)> {
        let mut out: Vec<(Option<Fade>, Condition)> = Vec::new();
        for (value, when) in self.held(name, at, within) {
            either(&mut out, value.and_then(|value| value.parse().ok()).and_then(fade), when);
        }
        out
    }
}

fn fade(opacity: f64) -> Option<Fade> {
    (opacity > 0.0).then(|| Fade::Sheer(Fade::held(opacity as f32)))
}

fn either<T: PartialEq>(out: &mut Vec<(T, Condition)>, value: T, when: Condition) {
    match out.iter_mut().find(|(had, _)| *had == value) {
        Some((_, had)) => *had = had.or(&when),
        None => out.push((value, when)),
    }
}
