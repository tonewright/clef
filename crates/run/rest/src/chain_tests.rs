// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use crate::Layer;

fn writer(run: usize, shader: &str, over: &[usize]) -> Writer {
    let bound = [("cs-u0", "moved"), ("cs-t1", "table"), ("cs-t2", "empty")].map(|(register, resource)| (register.to_string(), resource.to_string())).to_vec();
    Writer { run: Some(run), shader: shader.to_string(), ways: vec![Way { when: When::always(), bound }], writes: vec![String::from("cs-u0")], over: over.iter().map(|&by| (String::from("moved"), by, When::always())).collect() }
}

fn lays(table: &str) -> Holds {
    Holds::Laid(vec![Layer { table: table.to_string(), places: Places::Spans(Vec::new()) }])
}

fn tables(present: &[Writer], by: usize) -> Option<Vec<usize>> {
    asked(&[], present, Some(by))
}

fn asked(own: &[Writer], present: &[Writer], by: Option<usize>) -> Option<Vec<usize>> {
    let holds = |writer: &Writer, _: &str| match writer.shader.as_str() {
        "lays" => Some(lays("cs-t1")),
        "lays from no file" => Some(lays("cs-t2")),
        "whole" => Some(Holds::Whole(String::from("cs-t1"))),
        "keeps" => Some(Holds::Whole(String::from("cs-u0"))),
        _ => None,
    };
    let file = |resource: &str| resource.ends_with("table").then_some(());
    let found = Passes { own, present, same: &|a, b| a == b, holds: &holds, file: &file }.at_rest("moved", by)?;
    Some(found.iter().map(|(stream, _)| stream.laid.len()).collect())
}

#[test]
fn a_pass_lays_over_what_the_runs_before_it_left_until_a_run_comes_round_again() {
    assert_eq!(tables(&[writer(1, "lays", &[3]), writer(2, "lays", &[1]), writer(3, "keeps", &[2])], 3), Some(vec![2]));
    assert_eq!(tables(&[writer(1, "keeps", &[1])], 1), None, "nothing ever filled it");
}

#[test]
fn a_stream_holds_nothing_known_where_a_run_beneath_has_no_row_or_its_table_no_file() {
    assert_eq!(tables(&[writer(1, "unproven", &[2]), writer(2, "lays", &[1])], 2), None);
    assert_eq!(tables(&[writer(1, "lays from no file", &[1])], 1), None);
}

#[test]
fn a_pass_laying_a_part_answers_only_where_what_it_laid_over_is_known() {
    let two = [writer(1, "lays", &[]), writer(2, "lays", &[1])];
    assert_eq!(asked(&two, &[], None), None, "either may be the last");
    assert_eq!((asked(&two, &[], Some(2)), asked(&two[..1], &[], None)), (Some(vec![2]), Some(vec![1])));
}

#[test]
fn a_stream_another_ini_s_list_lays_too_is_left_out_on_the_ways_it_does() {
    let theirs = Writer { run: None, ..writer(9, "lays", &[]) };
    assert_eq!(asked(&[writer(1, "lays", &[]), theirs.clone()], &[], Some(1)), None);
    assert_eq!(asked(&[writer(1, "lays", &[])], std::slice::from_ref(&theirs), Some(1)), None, "run from its present");
    assert_eq!(asked(&[writer(1, "whole", &[]), theirs], &[], Some(1)), Some(vec![0]), "a file whole is read as it ever was");
}

#[test]
fn a_run_reached_twice_answers_where_both_lay_the_same_table_and_not_where_they_lay_two() {
    let twice = |tables: [&str; 2]| {
        let ways = tables.map(|table| Way { bound: writer(1, "", &[]).ways.remove(0).bound.into_iter().map(|(register, held)| if register == "cs-t1" { (register, table.to_string()) } else { (register, held) }).collect(), when: When::always() });
        asked(&[Writer { ways: ways.to_vec(), ..writer(1, "lays", &[]) }], &[], Some(1))
    };
    assert_eq!((twice(["table", "table"]), twice(["table", "other table"])), (Some(vec![1]), None));
}

#[test]
fn a_run_marked_as_the_last_to_write_that_held_another_resource_as_it_ran_left_what_the_runs_before_it_laid() {
    let elsewhere = |run: usize| Writer { ways: vec![Way { when: When::always(), bound: vec![(String::from("cs-u0"), String::from("state"))] }], ..writer(run, "unproven", &[run - 1]) };
    let many: Vec<Writer> = [writer(1, "lays", &[])].into_iter().chain((2..40).map(elsewhere)).collect();
    assert_eq!(asked(&many, &[], Some(39)), Some(vec![1]));
    let theirs = Writer { run: None, ..writer(9, "whole", &[]) };
    let mine = Writer { over: Vec::new(), ..elsewhere(2) };
    assert_eq!(asked(&[theirs, mine], &[], Some(2)), Some(vec![0]), "a list of another ini leaves no mark of having written");
}

#[test]
fn a_draw_s_own_pass_lays_over_what_one_run_from_present_left() {
    assert_eq!(asked(&[writer(2, "lays", &[1])], &[writer(1, "lays", &[])], Some(2)), Some(vec![2]));
}
