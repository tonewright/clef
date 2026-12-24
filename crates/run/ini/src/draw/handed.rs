// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::{blending, Condition, Fade};

#[derive(Default)]
pub(super) struct Handed {
    values: Vec<(String, Option<f64>, usize)>,
}

impl Handed {
    pub(super) fn line(&mut self, assign: Option<(&str, &str)>, at: usize) {
        let Some((key, value)) = assign else { return };
        let key = xxmi_syntax::statement::unphased(key).trim();
        let Some(name) = key.strip_prefix('$').map(str::to_ascii_lowercase) else { return };
        self.values.push((name, value.trim().parse::<f64>().ok(), at));
    }

    pub(super) fn opacities(&self, name: &str, at: &Condition, within: impl Fn(usize) -> Condition) -> Vec<(Option<Fade>, Condition)> {
        let mut left = at.clone();
        let mut out: Vec<(Option<Fade>, Condition)> = Vec::new();
        for (_, value, line) in self.values.iter().rev().filter(|(had, ..)| had == name) {
            let when = within(*line);
            let here = left.and(&when);
            left = left.and(&when.not());
            if !here.is_never() {
                shaded(&mut out, value.and_then(fade), here);
            }
            if left.is_never() {
                break;
            }
        }
        if !left.is_never() {
            shaded(&mut out, None, left);
        }
        out
    }
}

fn fade(opacity: f64) -> Option<Fade> {
    (opacity > 0.0).then(|| Fade::Sheer(blending::stated(opacity as f32)))
}

fn shaded(out: &mut Vec<(Option<Fade>, Condition)>, fade: Option<Fade>, when: Condition) {
    match out.iter_mut().find(|(had, _)| *had == fade) {
        Some((_, had)) => *had = had.or(&when),
        None => out.push((fade, when)),
    }
}
