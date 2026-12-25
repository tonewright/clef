// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use serde::{Deserialize, Serialize};

use xxmi_logic::Diagram;

use crate::{Holds, Places};

const CHAINED: usize = 8;

const STEPS: usize = 4096;

type When = Diagram<bool>;

/// One way a pass ran: when, and the resource each register held.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Way {
    pub when: When,
    pub bound: Vec<(String, String)>,
}

/// A pass that writes: the run statement that runs it, `None` where a list of another ini does and nothing says when, its shader, each way it ran, the registers
/// it writes, and each run that last wrote a resource before this one wrote it, with when; none of a list of another ini's.
#[derive(Debug, Clone, PartialEq)]
pub struct Writer {
    pub run: Option<usize>,
    pub shader: String,
    pub ways: Vec<Way>,
    pub writes: Vec<String>,
    pub over: Vec<(String, usize, When)>,
}

impl Writer {
    /// A pass of the shader `shader`, each way it ran with what its registers held.
    pub fn new<'w>(run: Option<usize>, shader: &str, ways: impl Iterator<Item = (&'w When, &'w [(&'w str, &'w str)])>, writes: &[&str], over: Vec<(&str, usize, When)>) -> Writer {
        let way = |(when, bound): (&When, &[(&str, &str)])| Way { when: when.clone(), bound: bound.iter().map(|(register, held)| (register.to_string(), held.to_string())).collect() };
        let over = over.into_iter().map(|(resource, run, when)| (resource.to_string(), run, when)).collect();
        Writer { run, shader: shader.to_string(), ways: ways.map(way).collect(), writes: writes.iter().map(ToString::to_string).collect(), over }
    }
}

/// A stream as its passes leave it: a file whole, `None` one no pass filled whole, and what each pass laid over it from a
/// table, in order.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Stream<B> {
    pub whole: Option<B>,
    pub laid: Vec<(Places, B)>,
}

/// The passes that may write a stream a draw binds, and how what they name is read.
pub struct Passes<'a, B> {
    /// The passes of the draw's own part.
    pub own: &'a [Writer],
    /// Those run once a frame before any draw, whose stream a pass of the part's own writes over.
    pub present: &'a [Writer],
    /// Whether two names are one resource.
    pub same: &'a dyn Fn(&str, &str) -> bool,
    /// What a row says a pass's output holds at rest; `None` where no row does.
    pub holds: &'a dyn Fn(&Writer, &str) -> Option<Holds>,
    /// The file a resource holds.
    pub file: &'a dyn Fn(&str) -> Option<B>,
}

type Streams<B> = Vec<(Stream<B>, When)>;

struct Wrote<'w> {
    writer: &'w Writer,
    way: &'w Way,
    output: &'w str,
    when: When,
}

impl<B: Clone + PartialEq> Passes<'_, B> {
    /// What the resource `link`, last written by the run `by` where that is known, holds at rest, each way with when it
    /// holds it; `None` where no way is known. A way a pass of another ini's list writes too holds nothing laid, as
    /// nothing says which of them wrote last.
    pub fn at_rest(&self, link: &str, by: Option<usize>) -> Option<Vec<(Stream<B>, Diagram<bool>)>> {
        let away = any(self.writing(self.own, link).chain(self.writing(self.present, link)).filter(|one| one.writer.run.is_none()).map(|one| one.when));
        let mut known: Streams<B> = Vec::new();
        for (stream, when) in self.after(link, by, (&Diagram::always(), 0)) {
            let when = if stream.laid.is_empty() { when } else { when.and(&away.not()) };
            match known.iter_mut().find(|(had, _)| *had == stream) {
                Some((_, had)) => *had = had.or(&when),
                None => known.push((stream, when)),
            }
        }
        known.retain(|(_, when)| !when.is_never());
        (!known.is_empty()).then_some(known)
    }

    fn after(&self, link: &str, by: Option<usize>, (region, hops): (&When, usize)) -> Streams<B> {
        match by.filter(|_| self.runs(by).next().is_some()) {
            Some(run) => self.walked(link, hops, |walk| walk.back(run, &[], region.clone())),
            None => self.unsaid(link, (region, hops)),
        }
    }

    fn unsaid(&self, link: &str, (region, hops): (&When, usize)) -> Streams<B> {
        let mut out = Vec::new();
        let own: Vec<Wrote> = self.writing(self.own, link).filter(|one| !one.when.and(region).is_never()).collect();
        for one in &own {
            // With no word of which of them wrote last, one that lays only a part of it answers where it alone does.
            let others = any(own.iter().filter(|other| !self.tables(one).is_empty() && !std::ptr::eq(other.way, one.way)).map(|other| other.when.clone()));
            let found = self.walked(link, hops, |walk| self.write(one, &[], one.when.and(region).and(&others.not()), walk));
            if found.is_empty() {
                return Vec::new();
            }
            out.extend(found);
        }
        let left = region.and(&any(own.into_iter().map(|one| one.when)).not());
        let beneath: Vec<Wrote> = self.writing(self.present, link).filter(|one| one.writer.run.is_some() && !one.when.and(&left).is_never() && !self.keeps(one, link)).collect();
        for one in &beneath {
            let others = any(beneath.iter().filter(|other| other.writer.run != one.writer.run).map(|other| other.when.clone()));
            out.extend(self.walked(link, hops, |walk| self.write(one, &[], one.when.and(&left).and(&others.not()), walk)));
        }
        out
    }

    // In each state one run wrote last before each other, so a state follows one way back, and one that comes to a run it
    // has been at is in the frame before, whose vertices this frame's passes write over.
    fn walked(&self, link: &str, hops: usize, from: impl FnOnce(&mut Walk<B>)) -> Streams<B> {
        let mut walk = Walk { link, hops, todo: Vec::new(), out: Vec::new() };
        from(&mut walk);
        let mut been: Vec<Back<B>> = Vec::new();
        for _ in 0..STEPS {
            let Some(mut at) = walk.todo.pop() else { break };
            match been.iter_mut().find(|had| had.run == at.run && had.laid == at.laid) {
                Some(had) => {
                    walk.begun(&at.laid, at.when.and(&had.when));
                    at.when = at.when.and(&had.when.not());
                    had.when = had.when.or(&at.when);
                }
                None => been.push(at.clone()),
            }
            self.step(at, &mut walk);
        }
        walk.out
    }

    fn step(&self, at: Back<B>, walk: &mut Walk<B>) {
        let mut left = at.when;
        for writer in self.runs(Some(at.run)) {
            let wrote: Vec<Wrote> = self.writing(std::slice::from_ref(writer), walk.link).collect();
            for one in &wrote {
                // One statement run twice a frame, its table changed between, is two ways at once: which was last is not said.
                let twice = any(wrote.iter().filter(|other| self.tables(other) != self.tables(one)).map(|other| other.when.clone()));
                self.write(one, &at.laid, left.and(&one.when).and(&twice.not()), walk);
            }
            // A run is marked as writing each resource its registers hold anywhere the text leads there, so where it held
            // another as it ran it left the stream as it found it.
            let ran = any(writer.ways.iter().map(|way| way.when.clone()));
            let wrote = any(wrote.into_iter().map(|one| one.when));
            self.beneath(writer, &at.laid, left.and(&ran).and(&wrote.not()), walk);
            left = left.and(&ran.not());
        }
    }

    fn write(&self, one: &Wrote, laid: &[Layers<B>], when: When, walk: &mut Walk<B>) {
        if when.is_never() {
            return;
        }
        match (self.holds)(one.writer, one.output) {
            None => {}
            Some(Holds::Whole(input)) => {
                let Some(held) = one.way.held(&input) else { return };
                match (self.file)(held) {
                    Some(file) => walk.out.push((over(Stream { whole: Some(file), laid: Vec::new() }, laid), when)),
                    None if (self.same)(held, walk.link) => self.beneath(one.writer, laid, when, walk),
                    None if walk.hops == CHAINED => {}
                    None => walk.out.extend(self.after(held, None, (&when, walk.hops + 1)).into_iter().map(|(stream, when)| (over(stream, laid), when))),
                }
            }
            Some(Holds::Laid(layers)) => {
                let Some(run) = one.writer.run else { return };
                if laid.iter().any(|(had, _)| *had == run) {
                    return walk.begun(laid, when);
                }
                let tables: Option<Vec<(Places, B)>> = layers.into_iter().map(|layer| Some((layer.places, (self.file)(one.way.held(&layer.table)?)?))).collect();
                if let Some(tables) = tables.filter(|_| laid.len() < CHAINED) {
                    self.beneath(one.writer, &[laid, &[(run, tables)]].concat(), when, walk);
                }
            }
        }
    }

    fn beneath(&self, writer: &Writer, laid: &[Layers<B>], when: When, walk: &mut Walk<B>) {
        let mut bare = when.clone();
        for (_, run, wrote) in writer.over.iter().filter(|(resource, ..)| (self.same)(resource, walk.link)) {
            let when = when.and(wrote);
            walk.back(*run, laid, when);
            bare = bare.and(&wrote.not());
        }
        // A list of another ini leaves no word of having written.
        if laid.is_empty() && writer.run.is_some() {
            for one in self.writing(self.own, walk.link).filter(|one| one.writer.run.is_none()) {
                self.write(&one, laid, bare.and(&one.when), walk);
            }
        }
        walk.begun(laid, bare);
    }

    fn runs(&self, run: Option<usize>) -> impl Iterator<Item = &Writer> {
        self.own.iter().chain(self.present).filter(move |writer| writer.run == run)
    }

    fn writing<'w>(&'w self, writers: &'w [Writer], link: &'w str) -> impl Iterator<Item = Wrote<'w>> + 'w {
        let output = move |writer: &Writer, way: &'w Way| way.bound.iter().find(|(register, resource)| writer.writes.contains(register) && (self.same)(resource, link)).map(|(register, _)| register.as_str());
        writers.iter().flat_map(move |writer| writer.ways.iter().filter_map(move |way| Some(Wrote { writer, way, output: output(writer, way)?, when: way.when.clone() })))
    }

    fn tables<'w>(&self, one: &Wrote<'w>) -> Vec<Option<&'w str>> {
        match (self.holds)(one.writer, one.output) {
            Some(Holds::Laid(layers)) => layers.iter().map(|layer| one.way.held(&layer.table)).collect(),
            _ => Vec::new(),
        }
    }

    fn keeps(&self, one: &Wrote, link: &str) -> bool {
        matches!((self.holds)(one.writer, one.output), Some(Holds::Whole(input)) if one.way.held(&input).is_some_and(|held| (self.same)(held, link)))
    }
}

type Layers<B> = (usize, Vec<(Places, B)>);

#[derive(Clone)]
struct Back<B> {
    run: usize,
    laid: Vec<Layers<B>>,
    when: When,
}

struct Walk<'w, B> {
    link: &'w str,
    hops: usize,
    todo: Vec<Back<B>>,
    out: Streams<B>,
}

impl<B: Clone + PartialEq> Walk<'_, B> {
    fn back(&mut self, run: usize, laid: &[Layers<B>], when: When) {
        match self.todo.iter_mut().find(|had| had.run == run && had.laid == laid) {
            _ if when.is_never() => {}
            Some(had) => had.when = had.when.or(&when),
            None => self.todo.push(Back { run, laid: laid.to_vec(), when }),
        }
    }

    fn begun(&mut self, laid: &[Layers<B>], when: When) {
        if !laid.is_empty() && !when.is_never() {
            self.out.push((over(Stream { whole: None, laid: Vec::new() }, laid), when));
        }
    }
}

fn over<B: Clone>(stream: Stream<B>, laid: &[Layers<B>]) -> Stream<B> {
    let above = laid.iter().rev().flat_map(|(_, tables)| tables.iter().cloned());
    Stream { laid: stream.laid.into_iter().chain(above).collect(), ..stream }
}

fn any(whens: impl IntoIterator<Item = When>) -> When {
    whens.into_iter().fold(Diagram::never(), |all, when| all.or(&when))
}

impl Way {
    fn held(&self, register: &str) -> Option<&str> {
        self.bound.iter().find(|(had, _)| had == register).map(|(_, resource)| resource.as_str())
    }
}

#[cfg(test)]
#[path = "chain_tests.rs"]
mod tests;
