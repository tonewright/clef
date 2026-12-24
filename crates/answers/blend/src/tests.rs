// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::{Blend, Factors, Fade};

#[test]
fn one_reading_of_a_factor_pair_gives_its_blend_and_its_fade() {
    let lines = ["ADD BLEND_FACTOR INV_BLEND_FACTOR", "ADD BLEND_FACTOR ONE", "add src_alpha inv_src_alpha", "ADD ONE ONE", "ADD ONE INV_SRC_ALPHA", "ADD DEST_COLOR ZERO", "ADD ONE ZERO", "disable", "MAX INV_DEST_ALPHA DEST_ALPHA"];
    let read: Vec<(Option<Blend>, Option<Fade>)> = lines.iter().map(|v| Factors::read(v).expect("a pair")).map(|f| (Blend::of(&f), Fade::of(&f))).collect();
    let other = Blend::Other(String::from("MAX INV_DEST_ALPHA DEST_ALPHA"));
    assert_eq!(read, [
        (Some(Blend::Constant), Some(Fade::Constant(1.0))),
        (Some(Blend::Other(String::from("ADD BLEND_FACTOR ONE"))), Some(Fade::Constant(1.0))),
        (Some(Blend::Alpha), Some(Fade::SourceAlpha)),
        (Some(Blend::Add), None),
        (Some(Blend::Premultiplied), Some(Fade::Other)),
        (Some(Blend::Multiply), Some(Fade::Other)),
        (None, None),
        (None, None),
        (Some(other), Some(Fade::Other)),
    ]);
    assert_eq!(Factors::read("ADD ONE"), None);
}

#[test]
fn an_opacity_is_spelled_to_four_places() {
    assert_eq!((Fade::spelled(0.85), Fade::spelled(0.123_46), Fade::spelled(1.0)), (0.85, 0.1235, 1.0));
}
