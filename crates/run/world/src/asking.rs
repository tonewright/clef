// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use xxmi_facts::{Facts, Foreseen, Range, Replies};
use xxmi_host::Weighs;
use xxmi_rest::Holds;

use crate::{Buffer, Laying, Question, Reply, World};

/// Every question an answer rests on with the reply it was given, in the questions' own order: the same for the same inis
/// and replies, at any number of threads.
pub type Asked = BTreeMap<Question, Reply>;

/// A world, and every question asked of it written down with its reply. Two threads may ask it one question at once, and
/// it replies the same to both.
pub struct Asking<'w> {
    world: &'w dyn World,
    over: Option<&'w Asking<'w>>,
    asked: Mutex<Asked>,
}

impl<'w> Asking<'w> {
    /// `world`, asked nothing yet.
    pub fn new(world: &'w dyn World) -> Self {
        Self { world, over: None, asked: Mutex::default() }
    }

    /// This, for a trial that may be thrown away: what it asks is its own, what this asked before
    /// it included, until [`Self::keep`] is given it.
    pub fn trial(&self) -> Asking<'_> {
        Asking { world: self.world, over: Some(self), asked: Mutex::default() }
    }

    /// Writes down what a trial asked, as the answer rests on how it came out.
    pub fn keep(&self, asked: Asked) {
        self.held().extend(asked);
    }

    /// What was asked, but what a trial still holds.
    pub fn asked(self) -> Asked {
        self.asked.into_inner().unwrap_or_else(PoisonError::into_inner)
    }

    /// The reply to `question`, asked of the world where neither this nor what it is a trial of asked it before.
    pub fn reply(&self, question: Question) -> Reply {
        if let Some(reply) = self.held().get(&question).cloned() {
            return reply;
        }
        let reply = self.over.and_then(|over| over.had(&question)).unwrap_or_else(|| self.world.reply(&question));
        self.held().insert(question, reply.clone());
        reply
    }

    fn had(&self, question: &Question) -> Option<Reply> {
        let had = self.held().get(question).cloned();
        had.or_else(|| self.over?.had(question))
    }

    fn held(&self) -> MutexGuard<'_, Asked> {
        self.asked.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The replies to `foreseen`, every one asked now.
    pub fn facts(&self, foreseen: Foreseen) -> Facts {
        let looks = if foreseen.looks.is_empty() { None } else { self.looks() };
        let mut replies = Replies { looks, ..Replies::default() };
        for &(part, register) in &foreseen.textures {
            if let Reply::Texture(texture) = self.reply(Question::Texture { part, register }) {
                replies.textures.insert((part, register), texture);
            }
        }
        replies.binds.extend(foreseen.binds.iter().filter(|&&(part, register)| self.reply(Question::Binds { part, register }) == Reply::Is(true)));
        let number = |question: Question| match self.reply(question) {
            Reply::Number(number) => Some(number),
            _ => None,
        };
        let numbers = |of: &std::collections::BTreeSet<(Range, u32)>, question: fn(Range, u32) -> Question| of.iter().filter_map(|&(part, at)| Some(((part, at), number(question(part, at))?))).collect();
        replies.buffers = numbers(&foreseen.buffers, |part, register| Question::Bytes { part, register });
        replies.targets = numbers(&foreseen.targets, |part, register| Question::Target { part, register });
        for &(part, register, hash) in &foreseen.tagged {
            if let Reply::Is(bound) = self.reply(Question::Tagged { part, register, hash }) {
                replies.tagged.insert((part, register, hash), bound);
            }
        }
        if replies.looks.is_some() {
            for &(part, register) in &foreseen.looks {
                if let Reply::Bound(by_look) = self.reply(Question::LookBinds { part, register }) {
                    replies.bound.insert((part, register), by_look);
                }
            }
            for &(part, register, dhash) in &foreseen.pictures {
                if let Reply::Distances(by_look) = self.reply(Question::Distances { part, register, dhash }) {
                    replies.pictures.insert((part, register, dhash), by_look);
                }
            }
        }
        Facts::Replied { foreseen: Arc::new(foreseen), replies: Arc::new(replies) }
    }

    fn looks(&self) -> Option<(String, Vec<f64>)> {
        match self.reply(Question::Looks) {
            Reply::Looks(variable, values) if !values.is_empty() => Some((variable, values)),
            _ => None,
        }
    }

    /// The reply to [`Question::Holds`].
    pub fn holds(&self, ini: &str, shader: &str, output: &str) -> Option<Holds> {
        match self.reply(Question::Holds { ini: ini.to_string(), shader: shader.to_string(), output: output.to_string() }) {
            Reply::Holds(holds) => Some(holds),
            _ => None,
        }
    }

    /// The reply to [`Question::Weighs`].
    pub fn weighs(&self, ini: &str, shader: &str) -> Option<Weighs> {
        match self.reply(Question::Weighs { ini: ini.to_string(), shader: shader.to_string() }) {
            Reply::Weighs(weighs) => Some(weighs),
            _ => None,
        }
    }

    /// The reply to [`Question::Loses`].
    pub fn loses(&self, ini: &str, shader: &str, map: u32) -> Option<String> {
        match self.reply(Question::Loses { ini: ini.to_string(), shader: shader.to_string(), map }) {
            Reply::Loses(lost) => Some(lost),
            _ => None,
        }
    }

    /// The reply to [`Question::Laid`].
    pub fn laid(&self, ini: &str, laying: Laying) -> Option<Buffer> {
        match self.reply(Question::Laid { ini: ini.to_string(), laying: Box::new(laying) }) {
            Reply::Buffer(buffer) => Some(buffer),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Replying;

    const ONE: Question = Question::Looks;

    #[test]
    fn a_question_is_asked_of_the_world_once_and_a_trial_s_is_written_down_only_where_it_is_kept() {
        let count = std::sync::atomic::AtomicUsize::new(0);
        let world = Replying(|_: &Question| {
            count.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            Reply::Is(true)
        });
        let two = || Question::Binds { part: (None, None), register: 1 };
        let asking = Asking::new(&world);
        asking.reply(ONE);
        asking.trial().reply(two());
        let trial = asking.trial();
        trial.reply(ONE);
        trial.reply(two());
        let kept = trial.asked();
        assert_eq!((count.load(std::sync::atomic::Ordering::Relaxed), kept.len()), (3, 2), "the first question of the outer, and the second of each trial");
        asking.keep(kept);
        assert_eq!(asking.asked().into_keys().collect::<Vec<_>>(), [two(), ONE]);
    }

    #[test]
    fn a_look_is_asked_of_only_where_the_world_tells_the_looks() {
        let foreseen = || Foreseen { looks: [((None, None), 3)].into(), pictures: [((None, None), 3, 7)].into(), ..Foreseen::default() };
        let asked = |looks: Reply| {
            let world = Replying(|question: &Question| if *question == ONE { looks.clone() } else { Reply::Unknown });
            let asking = Asking::new(&world);
            asking.facts(foreseen());
            asking.asked().len()
        };
        assert_eq!([asked(Reply::Unknown), asked(Reply::Looks(String::from("@look"), vec![0.0, 1.0]))], [1, 3]);
    }
}
