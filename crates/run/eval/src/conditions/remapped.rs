// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What each run of a remapper read and wrote.

use super::*;

impl Conditions {
    /// Every run of a remapper, the framework's or a pass of the mod's binding what one binds, in line order.
    pub fn remaps(&self) -> Vec<Remapped> {
        let statements = self.index.statements.max(1);
        let mut lines: FxMap<usize, usize> = FxMap::default();
        for (line, &id) in self.index.lines.iter().enumerate() {
            if self.passes.known.get(&(id as usize)).is_some_and(|(known, _)| matches!(known, xxmi_framework_table::Known::Remapper(_))) {
                lines.entry(id as usize).or_insert(line);
            }
        }
        let forward = self.passes.forward.as_ref().map(|at| [at.table.as_str(), at.skeleton, at.palette].map(|name| self.slot(name)));
        let mut out: Vec<Remapped> = self
            .known_as(|known| matches!(known, xxmi_framework_table::Known::Remapper(_)))
            .filter_map(|(id, known, framework)| {
                let xxmi_framework_table::Known::Remapper(pass) = known else { return None };
                let taken = |kind: u32| -> Vec<&Shot> { (0..=self.index.rows).filter_map(|row| self.shots.get(&(row * statements + id, HOME, kind))).flatten().filter(|(path, _)| !path.is_never()).collect() };
                let shots = taken(HOME);
                let at = self.passes.remapper_at;
                let written = at.is_some_and(|at| shots.iter().any(|(_, bound)| bound.iter().any(|(slot, value)| *slot == WATCHED + at as u32 && value.leaves().any(|leaf| !leaf.modelled().is_unknown()))));
                let ways: Vec<[Option<Vec<f64>>; 4]> = shots.iter().map(|(_, bound)| watched(bound, at)).collect();
                let [map, count, length, weights] = std::array::from_fn(|lane| {
                    let mut values = ways.iter().map(|way| way[lane].as_deref()).collect::<Option<Vec<_>>>().unwrap_or_default().concat();
                    values.sort_by(f64::total_cmp);
                    values.dedup();
                    values
                });
                let mut palettes: Vec<Palette> = Vec::new();
                if let (Importer::BlendForward, Some(slots)) = (pass, forward) {
                    let held = Some(taken(STATE)).filter(|held| !held.is_empty());
                    let named: Vec<Shot> = held.as_ref().unwrap_or(&shots).iter().map(|(path, bound)| (path.clone(), bound.iter().filter(|(slot, _)| slots.contains(&Some(*slot))).cloned().collect())).collect();
                    let mut ways = Vec::new();
                    self.ways(&named, &mut ways);
                    for run in &ways {
                        let [table, skeleton, palette] = slots.map(|slot| run.bound.iter().find(|(had, _)| Some(*had) == slot).and_then(|(_, held)| if let Binding::Resource(name) = held { Some(name.to_string()) } else { None }));
                        palettes.extend(Some(Palette { table, skeleton, palette }).filter(|one| !palettes.contains(one)));
                    }
                }
                Some(Remapped { line: *lines.get(&id)?, run: id, pass, framework, map, count, length, weights, written, palettes })
            })
            .collect();
        out.sort_by_key(|run| run.line);
        out
    }
}
