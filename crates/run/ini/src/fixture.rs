// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

pub(crate) use xxmi_frameworks::WWMI;

use crate::Draws;

pub(crate) fn draws(source: &str) -> Draws {
    crate::draws(&WWMI, source)
}

pub(crate) fn draws_of(sources: &[&str]) -> Vec<Draws> {
    crate::draws_of(&WWMI, sources)
}
