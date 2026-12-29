// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Work over a list side by side on the hands a caller lent it, and one item after another on a thread lent none.

use std::any::Any;
use std::cell::RefCell;
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use tacet::Limit;

// Reserved, not used: a page of it costs nothing until a job recurses there.
const STACK: usize = 64 << 20;

/// The threads a pass may keep busy at once, shared by the jobs it runs and the lists inside each, a list given a hand
/// before a job not yet begun.
pub struct Hands {
    count: usize,
    begin: fn(),
    now: Mutex<Now>,
    to_help: Condvar,
    to_begin: Condvar,
}

struct Now {
    free: isize,
    helpers: usize,
}

thread_local! {
    static LENT: RefCell<Option<Arc<Hands>>> = const { RefCell::new(None) };
}

struct Lent(Option<Arc<Hands>>);

impl Lent {
    fn now(hands: &Arc<Hands>) -> Lent {
        Lent(LENT.replace(Some(Arc::clone(hands))))
    }
}

impl Drop for Lent {
    fn drop(&mut self) {
        LENT.set(self.0.take());
    }
}

struct Hand<'a>(&'a Hands);

impl Drop for Hand<'_> {
    fn drop(&mut self) {
        self.0.give();
    }
}

struct Rested<'a>(&'a Hands);

impl Drop for Rested<'_> {
    fn drop(&mut self) {
        self.0.now().free -= 1;
    }
}

struct Over<'a>(&'a Hands, &'a AtomicUsize, usize);

impl Drop for Over<'_> {
    fn drop(&mut self) {
        self.1.store(self.2, Ordering::Relaxed);
        self.0.give();
        self.0.to_help.notify_all();
    }
}

impl Hands {
    /// `count` hands including the caller. Zero runs serially.
    pub fn of(count: usize) -> Arc<Hands> {
        Hands::beginning(count, || {})
    }

    /// `count` hands, all free, each thread started for one running `begin` first.
    pub fn beginning(count: usize, begin: fn()) -> Arc<Hands> {
        let count = count.clamp(1, isize::MAX as usize);
        Arc::new(Hands { count, begin, now: Mutex::new(Now { free: count as isize, helpers: 0 }), to_help: Condvar::new(), to_begin: Condvar::new() })
    }

    /// `job` on the calling thread, as one of these hands once one is free, the lists it works [`side_by_side`] shared
    /// with the others. A nested call on the same budget keeps its hand.
    pub fn lend<R>(self: &Arc<Hands>, job: impl FnOnce() -> R) -> R {
        if LENT.with_borrow(|lent| lent.as_ref().is_some_and(|had| Arc::ptr_eq(had, self))) {
            return job();
        }
        let now = self.to_begin.wait_while(self.now(), |now| now.free <= 0 || now.helpers > 0).unwrap_or_else(PoisonError::into_inner);
        let _hand = self.taken(now);
        let _lent = Lent::now(self);
        job()
    }

    /// `job` on the calling thread at once, no hand free or not, the lists it works shared with the free ones: for a job
    /// that no pass began. A thread already lent hands keeps those.
    pub fn share<R>(self: &Arc<Hands>, job: impl FnOnce() -> R) -> R {
        if LENT.with_borrow(Option::is_some) {
            return job();
        }
        let _hand = self.taken(self.now());
        let _lent = Lent::now(self);
        job()
    }

    fn now(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn taken(&self, mut now: MutexGuard<'_, Now>) -> Hand<'_> {
        now.free -= 1;
        self.wake(&now);
        Hand(self)
    }

    fn help(&self, over: impl Fn() -> bool) -> Option<Hand<'_>> {
        let mut now = self.now();
        now.helpers += 1;
        let mut now = self.to_help.wait_while(now, |now| now.free <= 0 && !over()).unwrap_or_else(PoisonError::into_inner);
        now.helpers -= 1;
        if over() {
            self.wake(&now);
            return None;
        }
        Some(self.taken(now))
    }

    fn give(&self) {
        let mut now = self.now();
        now.free += 1;
        self.wake(&now);
    }

    fn wake(&self, now: &Now) {
        match now.helpers {
            _ if now.free <= 0 => {}
            0 => self.to_begin.notify_one(),
            _ => self.to_help.notify_one(),
        }
    }
}

/// `work` over each of `items`, answers in item order: shared with the hands the caller was lent, and one after another on
/// a thread lent none. No hand waits on an item of another list than its own.
pub fn side_by_side<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let lent = LENT.with_borrow(Option::clone).filter(|hands| hands.count > 1 && items.len() > 1);
    let Some(hands) = lent else { return items.iter().map(work).collect() };
    let next = AtomicUsize::new(0);
    let claimed = || Some(next.fetch_add(1, Ordering::Relaxed)).filter(|at| *at < items.len());
    let done: Mutex<Vec<(usize, R)>> = Mutex::new(Vec::with_capacity(items.len()));
    let panicked: Mutex<Option<Box<dyn Any + Send>>> = Mutex::new(None);
    let works = |at: usize| {
        let answer = work(&items[at]);
        done.lock().expect("no answer is added by a thread that panics").push((at, answer));
    };
    let limit = Limit::here();
    let helps = || limit.over(|| {
        let Some(_hand) = hands.help(|| next.load(Ordering::Relaxed) >= items.len()) else { return };
        (hands.begin)();
        let _lent = Lent::now(&hands);
        while let Some(at) = claimed() {
            if let Err(why) = catch_unwind(AssertUnwindSafe(|| works(at))) {
                next.store(items.len(), Ordering::Relaxed);
                *panicked.lock().expect("no panic is kept by a thread that panics") = Some(why);
            }
        }
    });
    let rested = Rested(&hands);
    std::thread::scope(|scope| {
        let _over = Over(&hands, &next, items.len());
        for _ in 1..items.len().min(hands.count) {
            std::thread::Builder::new().stack_size(STACK).spawn_scoped(scope, helps).expect("a thread to help on");
        }
        while let Some(at) = claimed() {
            works(at);
        }
    });
    drop(rested);
    if let Some(why) = panicked.into_inner().expect("no panic is kept by a thread that panics") {
        resume_unwind(why);
    }
    let mut done = done.into_inner().expect("no answer is added by a thread that panics");
    done.sort_unstable_by_key(|(at, _)| *at);
    done.into_iter().map(|(_, answer)| answer).collect()
}

/// What `one` and `other` give, worked as a list of the two is.
pub fn both<A: Send, B: Send>(one: impl Fn() -> A + Sync, other: impl Fn() -> B + Sync) -> (A, B) {
    let mut made = side_by_side(&[true, false], |&first| if first { (Some(one()), None) } else { (None, Some(other())) }).into_iter();
    let (one, other) = (made.next().and_then(|made| made.0), made.next().and_then(|made| made.1));
    one.zip(other).expect("an answer from each")
}

/// `job` on a thread of its own with room to recurse however little the caller's has, sharing the hands and the limit the
/// caller works under. The thread is set up as the hands' threads are, and as nothing else the caller's was.
pub fn deep<R: Send>(job: impl FnOnce() -> R + Send) -> R {
    let (hands, limit) = (LENT.with_borrow(Option::clone), Limit::here());
    let job = || {
        if let Some(hands) = &hands {
            (hands.begin)();
        }
        let _lent = hands.as_ref().map(Lent::now);
        limit.over(job)
    };
    std::thread::scope(|scope| {
        let run = std::thread::Builder::new().stack_size(STACK).spawn_scoped(scope, job).expect("a thread to work on");
        run.join().unwrap_or_else(|why| resume_unwind(why))
    })
}

/// This thread's hand, given to whoever waits for one until this is dropped: held while waiting on another thread's work.
pub struct Resting(Option<Arc<Hands>>);

/// Gives back the hand this thread was lent, if any, until what this answers is dropped.
pub fn resting() -> Resting {
    let hands = LENT.with_borrow(Option::clone);
    if let Some(hands) = &hands {
        hands.give();
    }
    Resting(hands)
}

impl Drop for Resting {
    fn drop(&mut self) {
        if let Some(hands) = &self.0 {
            hands.now().free -= 1;
        }
    }
}

/// How many items [`side_by_side`] works at once at most on this thread: the hands it was lent, or one.
pub fn width() -> usize {
    LENT.with_borrow(|lent| lent.as_ref().map_or(1, |hands| hands.count))
}

#[cfg(test)]
mod tests;
