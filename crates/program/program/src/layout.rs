// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_syntax::statement::Statement;
use xxmi_syntax::Span;

use super::program::{LayoutChange, LayoutOverride, Program, Stmt};

pub(super) fn read(statement: &Statement, text: &dyn Fn(Span) -> String) -> Option<LayoutOverride> {
    let Statement::Layout { destination, slot, semantic, index, offset, value } = *statement else { return None };
    let whole = |span: Span| text(span).trim().parse::<f64>().ok().filter(|n| n.fract() == 0.0 && *n >= 0.0 && *n <= f64::from(u32::MAX));
    let change = match offset {
        true => LayoutChange::Offset(whole(value).map(|n| n as u32)),
        false => LayoutChange::Format(xxmi_syntax::expr::dxgi_format(text(value).trim().as_bytes())?),
    };
    Some(LayoutOverride {
        slot,
        semantic: text(semantic).trim().to_ascii_lowercase(),
        index: whole(index).map(|n| n as u32),
        change,
        line: format!("{} = {}", text(destination).trim(), text(value).trim()),
    })
}

impl Program {
    /// Every input-layout override made by a list the loader runs for a section it matches, that section's own or one
    /// it runs, in the order the lists are read.
    pub fn layouts(&self) -> Vec<&LayoutOverride> {
        if self.layouts.is_empty() {
            return Vec::new();
        }
        let mut reached = vec![false; self.sections.len()];
        let mut next: Vec<usize> = (0..self.sections.len()).filter(|&at| self.sections[at].kind.is_override()).collect();
        while let Some(at) = next.pop() {
            if !std::mem::replace(&mut reached[at], true) {
                runs(&self.sections[at].body, &mut next);
            }
        }
        self.layouts.iter().filter(|(at, _)| reached[*at]).map(|(_, layout)| layout).collect()
    }
}

fn runs(body: &[Stmt], out: &mut Vec<usize>) {
    for stmt in body {
        match stmt {
            Stmt::If(arms) => arms.iter().for_each(|(_, inner)| runs(inner, out)),
            Stmt::Run { to: Some(to), .. } => out.push(*to),
            _ => {}
        }
    }
}
