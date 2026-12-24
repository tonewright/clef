// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

fn bytes(floats: &[f32]) -> Vec<u8> {
    floats.iter().flat_map(|x| x.to_le_bytes()).collect()
}

fn laid(places: Places, table: &[f32], vertices: u32) -> Vec<Option<[f32; 3]>> {
    let mut out = Positions::default();
    lay(&places, &bytes(table), vertices, &mut out);
    let floats: Vec<f32> = out.bytes.as_chunks::<4>().0.iter().map(|&b| f32::from_le_bytes(b)).collect();
    assert_eq!(floats.len(), out.given.len() * 3);
    floats.as_chunks::<3>().0.iter().zip(out.given).map(|(&position, given)| given.then_some(position)).collect()
}

#[test]
fn a_row_lays_its_position_at_the_vertex_its_w_names_and_what_no_row_names_is_given_none() {
    let table = [[9.0; 4], [1.0, 2.0, 3.0, 2.0], [9.0; 4], [4.0, 5.0, 6.0, 0.0], [9.0; 4]].concat();
    let rows = |rows| Places::Rows { first: 1, rows, step: 2, ids: None };
    assert_eq!(laid(rows(2), &table, 8), [Some([4.0, 5.0, 6.0]), None, Some([1.0, 2.0, 3.0])]);
    assert_eq!(laid(rows(9), &table, 8), laid(rows(2), &table, 8), "rows past the table's end");
    assert_eq!(laid(rows(2), &table, 2), [Some([4.0, 5.0, 6.0])], "a vertex past the stream's last");
}

#[test]
fn a_row_listing_its_vertices_lays_its_position_at_each_it_has_room_for() {
    let table = [[1.0, 2.0, 3.0, 5.0], [9.0; 4], [0.0, 2.0, 3.0, 4.0], [6.0, 1.0, 1.0, 1.0]].concat();
    let one = Some([1.0, 2.0, 3.0]);
    let row = |step| Places::Rows { first: 0, rows: 1, step, ids: Some(2) };
    assert_eq!((laid(row(4), &table, 8), laid(row(3), &table, 8)), (vec![one, None, one, one, one, None, one], vec![one, None, one, one, one]));
}

#[test]
fn a_span_lays_the_positions_its_table_holds_for_its_vertices_over_what_was_there() {
    let table = [[1.0; 3], [2.0; 3], [3.0; 3], [4.0; 3]].concat();
    let mut out = Positions::whole(bytes(&[7.0; 6]));
    lay(&Places::Spans(vec![[1, 1], [3, 9]]), &bytes(&table), 8, &mut out);
    assert_eq!(out, Positions { bytes: bytes(&[[7.0; 3], [2.0; 3], [0.0; 3], [4.0; 3]].concat()), given: vec![true, true, false, true] });
}
