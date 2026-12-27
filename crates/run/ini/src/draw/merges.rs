// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The skeletons of its own a mod merges each part's bones into, and which of them is the mesh's.

use xxmi_eval::{Conditions, Merged};
use xxmi_host::Host;

use super::component::{ComponentInfo, Merge};
use super::ini::Ini;
use super::walked::{self, Walked};
use super::Gather;

pub(super) fn merges(conditions: &Conditions, host: &dyn Host, name: &str) -> bool {
    let Some(writes) = host.framework().merger.as_ref().and_then(|merger| conditions.slot(merger.writes)) else { return false };
    conditions.merges(conditions.entry(name)).iter().any(|run| xxmi_eval::whole(run.count).is_some_and(|n| n > 0) && run.skeleton(writes).is_some())
}

pub(super) fn merged(Ini { conditions, host, parts, .. }: Ini, (walked, gathers): (&[Walked], &[Gather]), mut components: Vec<ComponentInfo>) -> (Vec<ComponentInfo>, Option<String>) {
    let Some(writes) = host.framework().merger.as_ref().and_then(|merger| conditions.slot(merger.writes)) else { return (components, None) };
    let runs: Vec<(u32, Merged<'_>)> = parts.iter().flat_map(|(name, &id)| conditions.merges(conditions.entry(name)).into_iter().map(move |run| (id, run))).collect();
    for (id, run) in &runs {
        let Some(c) = components.iter_mut().find(|c| c.id == *id) else { continue };
        let Some(skeleton) = run.skeleton(writes) else { continue };
        let (Some(offset), Some(count)) = (xxmi_eval::whole(run.offset), xxmi_eval::whole(run.count)) else {
            if !c.unranged.iter().any(|s| s == skeleton) {
                c.unranged.push(skeleton.to_string());
            }
            continue;
        };
        let one = Merge { skeleton: skeleton.to_string(), offset, count };
        if !c.merges.contains(&one) {
            c.merges.push(one);
        }
    }
    let Some(mesh) = skeleton_of(&components, conditions, walked, gathers) else { return (components, None) };
    for c in components.iter_mut().filter(|c| !c.merges.is_empty()) {
        (c.vg_offset, c.vg_count) = c.merges.iter().find(|m| m.skeleton == mesh).map_or((None, None), |m| (Some(m.offset), Some(m.count)));
    }
    (components, Some(mesh))
}

pub(super) fn before(Ini { conditions, host, parts, .. }: Ini, components: &[ComponentInfo], current: &str) -> Option<String> {
    let merger = host.framework().merger.as_ref()?;
    let read = conditions.skeletons(merger, parts.keys().map(|name| conditions.entry(name)));
    let ranges = |c: &ComponentInfo, skeleton: &str| c.merges.iter().filter(|m| m.skeleton == skeleton).map(|m| (m.offset, m.count)).collect::<Vec<_>>();
    let alike = |skeleton: &&str| components.iter().all(|c| ranges(c, skeleton) == ranges(c, current));
    let mut found = read.into_iter().filter(|(_, before)| *before).map(|(skeleton, _)| skeleton).filter(alike);
    let one = found.next()?;
    found.next().is_none().then(|| one.to_string())
}

fn skeleton_of(components: &[ComponentInfo], conditions: &Conditions, walked: &[Walked], gathers: &[Gather]) -> Option<String> {
    let mut counted: Vec<(&str, usize)> = Vec::new();
    for c in components {
        let mut mine: Vec<&str> = Vec::new();
        for m in c.merges.iter().filter(|m| m.count != 0) {
            if mine.contains(&m.skeleton.as_str()) {
                continue;
            }
            mine.push(&m.skeleton);
            match counted.iter_mut().find(|(had, _)| *had == m.skeleton) {
                Some((_, n)) => *n += 1,
                None => counted.push((&m.skeleton, 1)),
            }
        }
    }
    let through = |read: &str, skeleton: &str| gathers.iter().any(|g| g.name == read && g.skeleton == skeleton);
    let unnamed = walked::calls(walked).any(|call| call.skeleton == super::Skeleton::Unknown);
    let read = |skeleton: &str| unnamed && conditions.pools(skeleton) || walked::calls(walked).filter_map(|call| call.skeleton.as_deref()).any(|read| read == skeleton || through(read, skeleton));
    let most = counted.iter().map(|&(s, n)| (read(s), n)).max()?;
    counted.iter().find(|&&(s, n)| (read(s), n) == most).map(|(s, _)| s.to_string())
}

#[cfg(test)]
mod tests;
