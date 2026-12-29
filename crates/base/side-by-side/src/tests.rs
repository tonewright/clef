// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Barrier;

use tacet::{give_up, limited, Limit};

use super::{both, deep, resting, side_by_side, width, Hands};

#[test]
fn a_thread_lent_no_hands_works_every_item_itself_in_order() {
    let caller = std::thread::current().id();
    let worked = side_by_side(&[3, 1, 2], |&n| (n, std::thread::current().id() == caller));
    assert_eq!(worked, [(3, true), (1, true), (2, true)]);
}

#[test]
fn two_works_of_a_job_are_worked_at_once_and_each_answer_is_its_own() {
    let met = Barrier::new(2);
    let answers = Hands::of(2).lend(|| both(|| met.wait().is_leader(), || u8::from(met.wait().is_leader())));
    assert_eq!(u8::from(answers.0) + answers.1, 1);
}

#[test]
fn a_list_is_given_a_hand_before_a_job_not_yet_begun() {
    let hands = Hands::of(2);
    let (begun, met, worked) = (Barrier::new(2), Barrier::new(2), AtomicBool::new(false));
    std::thread::scope(|scope| {
        scope.spawn(|| {
            hands.lend(|| {
                begun.wait();
                side_by_side(&[0, 1], |_| {
                    met.wait();
                    worked.store(true, Ordering::SeqCst);
                })
            })
        });
        hands.lend(|| {
            begun.wait();
            while hands.now().helpers == 0 {
                std::thread::yield_now();
            }
            scope.spawn(|| hands.lend(|| assert!(worked.load(Ordering::SeqCst))));
        });
    });
}

#[test]
fn a_job_begins_once_a_hand_is_given_back() {
    let hands = Hands::of(1);
    let running = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                hands.lend(|| {
                    assert_eq!(running.fetch_add(1, Ordering::SeqCst), 0);
                    (0..200).for_each(|_| std::thread::yield_now());
                    running.fetch_sub(1, Ordering::SeqCst);
                })
            });
        }
    });
}

#[test]
fn a_thread_that_rests_lets_a_job_begin_on_its_hand_and_has_it_back_after() {
    let hands = Hands::of(1);
    std::thread::scope(|scope| {
        hands.lend(|| {
            let rest = resting();
            scope.spawn(|| hands.lend(|| assert_eq!(hands.now().free, 0))).join().unwrap();
            drop(rest);
            assert_eq!(hands.now().free, 0);
        });
    });
    assert_eq!(hands.now().free, 1);
}

#[test]
fn a_job_ends_while_another_on_the_same_hands_still_runs() {
    let hands = Hands::of(2);
    let ended = Barrier::new(2);
    let waits = |&n: &usize| {
        if n == 0 {
            ended.wait();
        }
    };
    std::thread::scope(|scope| {
        scope.spawn(|| hands.lend(|| side_by_side(&[0, 1], waits)));
        hands.lend(|| side_by_side(&[0, 1], |_| ()));
        ended.wait();
    });
}

#[test]
fn a_panic_at_an_item_of_the_caller_or_of_a_hand_helping_ends_the_list_and_leaves_every_hand_free() {
    for helper in [false, true] {
        let hands = Hands::of(2);
        let (met, caller) = (Barrier::new(2), std::thread::current().id());
        let ended = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            hands.lend(|| {
                side_by_side(&[0, 1], |_| {
                    met.wait();
                    assert_ne!(std::thread::current().id() == caller, !helper);
                })
            })
        }));
        assert!(ended.is_err());
        let now = hands.now();
        assert_eq!((now.free, now.helpers), (2, 0));
    }
}

#[test]
fn a_job_shared_the_hands_begins_with_none_free_its_lists_worked_by_those_given_back_and_on_a_lent_thread_keeps_that_lending() {
    let (hands, other) = (Hands::of(1), Hands::of(3));
    let met = Barrier::new(2);
    std::thread::scope(|scope| {
        scope.spawn(|| hands.lend(|| (met.wait(), met.wait())));
        met.wait();
        assert_eq!(hands.share(|| (super::width(), hands.now().free)), (1, -1));
        met.wait();
    });
    static BEGUN: AtomicUsize = AtomicUsize::new(0);
    let two = Hands::beginning(2, || { BEGUN.fetch_add(1, Ordering::Relaxed); });
    let both = Barrier::new(2);
    two.share(|| side_by_side(&[0, 1], |_| both.wait()));
    assert_eq!(BEGUN.load(Ordering::Relaxed), 1);
    assert_eq!(other.lend(|| two.share(super::width)), 3);
    assert_eq!((hands.now().free, two.now().free, other.now().free), (1, 2, 3));
}

#[test]
fn a_deep_job_runs_on_a_thread_set_up_as_the_hands_are_with_the_hands_and_the_limit_of_its_caller() {
    static BEGUN: AtomicUsize = AtomicUsize::new(0);
    let hands = Hands::beginning(3, || { BEGUN.fetch_add(1, Ordering::Relaxed); });
    let here = || limited(7, || (deep(|| (width(), Limit::here())), Limit::here()));
    let (own, limit) = hands.lend(here).unwrap();
    assert_eq!((own, BEGUN.load(Ordering::Relaxed)), ((3, limit), 1));
    assert_eq!((deep(width), BEGUN.load(Ordering::Relaxed)), (1, 1));
    assert_eq!(limited(7, || deep(|| give_up())), None::<()>);
    assert_eq!(limited(7, || hands.lend(|| side_by_side(&[0, 1], |_| give_up()))), None::<Vec<()>>);
}

#[test]
fn nested_jobs_share_the_callers_hand_even_without_helpers() {
    for count in [0, 1, 2] {
        let hands = Hands::of(count);
        let width = hands.lend(|| hands.lend(width));
        assert_eq!(width, count.max(1));
        assert_eq!(hands.now().free, width as isize);
    }
}
