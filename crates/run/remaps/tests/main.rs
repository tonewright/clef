// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

mod forwards;
mod remaps;

mod fixture {
    use xxmi_frameworks::WWMI;
    use xxmi_answer::draws::Draws;

    pub(crate) fn draws(source: &str) -> Draws {
        xxmi_ini::draws(&WWMI, source)
    }

    pub(crate) fn draws_of(sources: &[&str]) -> Vec<Draws> {
        xxmi_ini::draws_of(&WWMI, sources)
    }
}
