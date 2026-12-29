// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use fx_hash::FxMap;
use xxmi_syntax::{pool_slot, statement::{self, Phase, Statement}, Document, Fate, SectionKind};

use super::Lower;
use crate::{Source, Stmt};

#[derive(Default)]
pub(super) struct Ranges {
    sizes: Option<FxMap<String, Pool>>,
    expanded: u64,
}

struct Pool {
    size: i64,
    keyed: bool,
}

fn sizes(document: &Document) -> FxMap<String, Pool> {
    let text = |span| std::str::from_utf8(document.text(span)).ok().map(str::trim);
    document.sections().iter().enumerate().filter_map(|(at, section)| {
        if section.kind != SectionKind::Pool || section.fate != Fate::Kept {
            return None;
        }
        let size = match document.setting(at as u32, "pool_size") {
            Some(span) => text(span)?.parse::<u32>().ok()?,
            None => 1,
        };
        let name = text(section.name)?;
        let keyed = document.setting(at as u32, "pool_index_type").and_then(text).is_some_and(|kind| {
            kind.eq_ignore_ascii_case("fifo") || kind.eq_ignore_ascii_case("spatial")
        });
        (size > 0).then(|| (name.to_ascii_lowercase(), Pool { size: size.into(), keyed }))
    }).collect()
}

struct Range {
    name: String,
    keyed: bool,
    first: i64,
    count: i64,
    size: i64,
}

impl Range {
    fn read((name, bounds): (&str, &str), sizes: &FxMap<String, Pool>) -> Option<Self> {
        let (first, last) = bounds.split_once(':')?;
        let first = first.trim().parse::<i64>().ok()?;
        let last = last.trim().parse::<i64>().ok()?;
        let count = last.checked_sub(first)?.checked_add(1)?;
        let name = name.to_ascii_lowercase();
        let Pool { size, keyed } = *sizes.get(&name)?;
        (1..=size).contains(&count).then(|| Self { name, keyed, first: first.rem_euclid(size), count, size })
    }

    fn element(&self, offset: i64) -> String {
        let physical = if self.keyed { "#" } else { "" };
        format!("{}[{physical}{}]", self.name, (self.first + offset) % self.size)
    }
}

impl Lower<'_, '_> {
    pub(super) fn slot_binding(&mut self, value: &str) -> u32 {
        if let Some((pool, index)) = pool_slot(value) {
            if let Ok(index) = index.parse::<i64>() {
                let pools = self.ranges.sizes.get_or_insert_with(|| sizes(self.document));
                if let Some(known) = pools.get(&pool.to_ascii_lowercase()).filter(|p| !p.keyed) {
                    return self.namer.binding(&format!("{pool}[{}]", index.rem_euclid(known.size)));
                }
            }
        }
        self.namer.binding(value)
    }

    pub(super) fn pool_copy(&mut self, at: u32, body: &mut Vec<Stmt>) -> bool {
        let line = self.list.lines[at as usize];
        let Statement::Copy { destination, source, options } = line.statement else { return false };
        let Some(to) = pool_slot(self.text(destination)).filter(|(_, index)| index.contains(':')) else { return false };
        let Some(from) = pool_slot(self.text(source)) else { return false };
        if statement::hands(options) == statement::Hands::Description {
            return true;
        }
        let sizes = self.ranges.sizes.get_or_insert_with(|| sizes(self.document));
        let (Some(to), Some(from)) = (Range::read(to, sizes), Range::read(from, sizes)) else { return true };
        // Charge both names and a fixed allowance per binding to bound expansion independently of pointer width.
        const FILE_BUDGET: u64 = 1 << 20;
        const BINDING_COST: u64 = 64;
        let cost = (to.count as u64).saturating_mul(to.name.len() as u64 + from.name.len() as u64 + 2 * BINDING_COST);
        if to.count != from.count || cost > FILE_BUDGET - self.ranges.expanded {
            return true;
        }
        let same = to.name == from.name;
        let reverse = same && (to.first - from.first).rem_euclid(to.size) < to.count;
        if reverse && (from.first - to.first).rem_euclid(to.size) < to.count {
            return true;
        }
        self.ranges.expanded += cost;
        let post = line.phase == Phase::Post;
        let unless_null = options & statement::UNLESS_NULL != 0;
        for i in 0..to.count {
            let offset = if reverse { to.count - i - 1 } else { i };
            let target = self.namer.binding(&to.element(offset));
            let source = self.namer.binding(&from.element(offset));
            body.push(Stmt::Bind { to: target, from: Source::Binding(source), unless_null, post });
        }
        true
    }
}
