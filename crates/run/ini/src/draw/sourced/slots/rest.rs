// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a stream a pass writes draws at rest: the file the passes' proven rows say it holds there, on the way they ran,
//! or one laid from their tables.

use std::rc::Rc;

use xxmi_eval::Run;
use xxmi_logic::Diagram;
use xxmi_rest::{Passes, Stream, Writer};

use super::super::super::{buffer_of, filling, Buffer, DrawCall, DrawSource, Slot, STREAMS};
use super::Known;

pub(in super::super) type Writers = std::cell::RefCell<std::collections::BTreeMap<Option<usize>, Rc<Vec<Writer>>>>;

pub(in super::super) type Present = std::cell::OnceCell<Rc<Vec<Writer>>>;

type Answers = Option<Rc<Vec<(Stream<Buffer>, Diagram<bool>)>>>;

pub(in super::super) type Rests = std::cell::RefCell<std::collections::BTreeMap<(Option<usize>, Option<usize>), std::collections::BTreeMap<String, Answers>>>;

impl Known<'_> {
    pub(in super::super) fn rested(&self, run: &Run<'_>, (entry, call): (Option<usize>, &DrawCall), (index, vertex): (Option<u32>, &[Option<u32>; STREAMS]), beside: &DrawSource) -> Option<Vec<(DrawSource, Diagram<bool>)>> {
        let mut ways = vec![(beside.clone(), run.when.clone().into_owned())];
        for (at, slot) in vertex.iter().enumerate() {
            let Slot::Computed(link) = self.held(run, *slot) else { continue };
            let by = run.wrote.iter().find(|(had, _)| Some(*had) == *slot).map(|&(_, by)| by);
            let shape = self.elsewhere.shape(&xxmi_program::across(self.namespace, &link));
            let dressed = |stream: &Stream<Buffer>| match &stream.whole {
                Some(buffer) if stream.laid.is_empty() => Some(shape.map_or_else(|| buffer.clone(), |shape| Buffer { file: buffer.file.clone(), format: shape.format.clone(), stride: shape.stride, kind: buffer.kind.clone() })),
                _ => self.laid(run, call, index, (stream, shape?)),
            };
            let answers: Vec<(Buffer, Diagram<bool>)> = match self.rest_of(entry, (&link, by)).as_deref() {
                Some(answers) => answers.iter().filter(|(_, way)| !self.memo.and(&run.when, way).is_never()).filter_map(|(stream, way)| Some((dressed(stream)?, way.clone()))).collect(),
                None => Vec::new(),
            };
            if answers.is_empty() {
                match at {
                    0 => return None,
                    _ => continue,
                }
            }
            let joined = ways.iter().flat_map(|(source, when)| answers.iter().map(move |(buffer, way)| (source, buffer, self.memo.and(when, way))));
            ways = joined
                .filter(|(.., when)| !when.is_never())
                .map(|(source, buffer, when)| {
                    let mut source = source.clone();
                    source.vertex[at] = Some(buffer.clone());
                    (source, when)
                })
                .collect();
        }
        (!ways.is_empty()).then_some(ways)
    }

    fn laid(&self, run: &Run<'_>, call: &DrawCall, index: Option<u32>, (stream, shape): (&Stream<Buffer>, &Buffer)) -> Option<Buffer> {
        let (_, held) = run.bound.iter().find(|(had, _)| Some(*had) == index)?;
        let xxmi_eval::Binding::Resource(index) = held else { return None };
        let drawn = match call.whole {
            true => (0, u32::MAX, 0),
            false => (call.first_index, call.count, call.base_vertex?),
        };
        let whole = self.declared.values().filter(|own| own.stride == shape.stride && own.format == shape.format).cloned().collect();
        self.elsewhere.lay(self.here, xxmi_world::Laying { stream: stream.clone(), shape: shape.clone(), whole, index: self.file_named(index)?, drawn })
    }

    fn rest_of(&self, entry: Option<usize>, (link, by): (&str, Option<usize>)) -> Answers {
        if let Some(had) = self.rests.borrow().get(&(entry, by)).and_then(|links| links.get(link)) {
            return had.clone();
        }
        let (own, present) = (self.writers_of(entry), self.writers_of_present());
        let same = |a: &str, b: &str| xxmi_program::across(self.namespace, a) == xxmi_program::across(self.namespace, b);
        let holds = |writer: &Writer, output: &str| {
            let holds = self.elsewhere.held_at_rest(self.here, &writer.shader, output);
            if holds.is_none() {
                self.waiting.borrow_mut().insert(writer.shader.clone());
            }
            holds
        };
        let answers = Passes { own: &own, present: &present, same: &same, holds: &holds, file: &|resource| self.file_named(resource) }.at_rest(link, by).map(Rc::new);
        self.rests.borrow_mut().entry((entry, by)).or_default().insert(link.to_string(), answers.clone());
        answers
    }

    pub(in crate::draw) fn file_named(&self, resource: &str) -> Option<Buffer> {
        buffer_of(resource, self.declared, self.filled, self.described).or_else(|| filling(resource, self.filled).find_map(|link| self.elsewhere.buffer(link, self.here)))
    }

    fn writers_of_present(&self) -> Rc<Vec<Writer>> {
        Rc::clone(self.present.get_or_init(|| Rc::new(self.conditions.computes_present().iter().filter_map(|pass| self.writer(pass)).chain(self.away(self.conditions.entry("present"))).collect())))
    }

    fn writer(&self, pass: &xxmi_eval::Computed<'_>) -> Option<Writer> {
        let shader = self.elsewhere.shader_here(pass.pass, self.here)?;
        Some(Writer::new(Some(pass.run), shader, pass.ways.iter().map(|(when, bound)| (when, &bound[..])), &pass.writes, self.conditions.wrote_over(pass.run)))
    }

    fn writers_of(&self, entry: Option<usize>) -> Rc<Vec<Writer>> {
        if let Some(found) = self.writers.borrow().get(&entry) {
            return Rc::clone(found);
        }
        let found = Rc::new(self.conditions.computes(entry).iter().filter_map(|pass| self.writer(pass)).chain(self.away(entry)).collect::<Vec<_>>());
        self.writers.borrow_mut().insert(entry, Rc::clone(&found));
        found
    }

    fn away(&self, entry: Option<usize>) -> Vec<Writer> {
        let written = self.conditions.computes_away(entry).into_iter().filter_map(|pass| {
            let shader = self.elsewhere.shader_away(&pass, self.here)?;
            Some(Writer::new(None, &shader, pass.when.iter().zip(pass.bound.iter().map(Vec::as_slice)), &pass.writes, Vec::new()))
        });
        written.collect()
    }
}
