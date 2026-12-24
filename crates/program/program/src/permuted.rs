// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A branch that only moves the sheets already bound between pixel registers: another shader's layout.

use fx_hash::FxMap;

use xxmi_syntax::pixel_texture;
use super::program::{Source, Stmt};

#[derive(Clone, Copy, PartialEq)]
enum Held {
    Was(u32),
    Nothing,
}

pub(super) fn unmoved(body: &mut Vec<Stmt>, names: &[String]) {
    let sheet = |at: u32| names.get(at as usize).is_some_and(|name| pixel_texture(name).is_some());
    if moves(body, &sheet) {
        body.retain(|stmt| !matches!(stmt, Stmt::Bind { to, .. } if sheet(*to)));
    }
}

fn moves(body: &[Stmt], sheet: &dyn Fn(u32) -> bool) -> bool {
    let mut held: FxMap<u32, Held> = FxMap::default();
    for stmt in body {
        match stmt {
            Stmt::Bind { to, from, unless_null: false, post: false } => {
                let value = match from {
                    Source::Null => Held::Nothing,
                    Source::Binding(at) => held.get(at).copied().unwrap_or(Held::Was(*at)),
                    Source::Own | Source::Written { .. } | Source::Pool(_) => Held::Was(*to),
                };
                held.insert(*to, value);
            }
            Stmt::Line { draws: false, .. } => {}
            _ => return false,
        }
    }
    let written: Vec<(u32, Held)> = held.into_iter().filter(|(at, _)| sheet(*at)).collect();
    let mut from: Vec<u32> = written.iter().filter_map(|(_, held)| match held {
        Held::Was(at) => Some(*at),
        Held::Nothing => None,
    }).collect();
    let mut kept: Vec<u32> = written.iter().filter(|(_, held)| *held != Held::Nothing).map(|(at, _)| *at).collect();
    from.sort_unstable();
    kept.sort_unstable();
    let moved = written.iter().any(|(at, held)| matches!(held, Held::Was(was) if was != at));
    moved && from == kept && from.windows(2).all(|pair| pair[0] != pair[1])
}
