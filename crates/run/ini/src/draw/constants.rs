// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The globals an ini declares in `[Constants]`.

pub(super) use xxmi_answer::draws::Constant;

pub(super) fn read(source: &str, document: &xxmi_syntax::Document) -> Vec<Constant> {
    xxmi_syntax::statement::declarations(document)
        .into_iter()
        .filter_map(|(name, value, persistent)| {
            Some(Constant {
                name: source[name.from as usize + 1..name.to as usize].to_ascii_lowercase(),
                value: match value {
                    Some(value) => source[value.from as usize..value.to as usize].trim().parse::<f64>().ok().filter(|value| value.fract() == 0.0 && i32::try_from(*value as i64).is_ok())? as i32,
                    None => 0,
                },
                persistent,
            })
        })
        .collect()
}
