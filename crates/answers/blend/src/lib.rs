// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! How a draw blends, as the loader reads a section's `blend =`: a leaf, so what writes a model knows a run's blend
//! without reading inis.

use serde::{Deserialize, Serialize};

/// The render targets a draw writes at most, D3D's eight, each with its own blend and channels.
pub const TARGETS: usize = 8;

// An opacity is kept to four places.
const PLACES: f32 = 10_000.0;

/// The render target a key such as `blend[2]` sets a `word` of, or every one's for the word alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Target {
    Every,
    One(usize),
}

impl Target {
    /// The target `key` sets `word` of; `None` where it sets something else.
    pub fn of(key: &str, word: &str) -> Option<Target> {
        let key = key.trim();
        let rest = key.get(..word.len()).filter(|head| head.eq_ignore_ascii_case(word)).map(|_| &key[word.len()..])?;
        if rest.is_empty() {
            return Some(Target::Every);
        }
        let (before, at) = rest.strip_suffix(']')?.split_once('[')?;
        at.parse().ok().filter(|_| before.is_empty()).map(Target::One)
    }

    /// What each target is said: its own line's, else every target's.
    pub fn each<T>(said: impl Fn(Target) -> Option<T>) -> [Option<T>; TARGETS] {
        std::array::from_fn(|n| said(Target::One(n)).or_else(|| said(Target::Every)))
    }
}

/// What a `blend =` asks of the draws moved into its section.
///
/// The statement rather than a number, because the two common spellings mean
/// different things to whatever draws them: a constant is one value for the
/// whole run, and a source alpha is per texel and lives in the sheet. Collapsed
/// into a single opacity they both read as 1.0, so "solid" and "the texture
/// decides" became the same answer.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Fade {
    /// `ADD BLEND_FACTOR INV_BLEND_FACTOR`, at the mean of `blend_factor[0..2]`.
    /// 1.0 where the section states the equation and no constant.
    Constant(f32),
    /// No blend of the section's: a list of the framework's lights it apart and lays it over the frame at this opacity.
    Sheer(f32),
    /// As [`Fade::Sheer`], each texel times the red of its part's FX sheet, which the pass laying its depth reads as how
    /// much of it is there.
    SheerByRed(f32),
    /// `ADD SRC_ALPHA INV_SRC_ALPHA` — the sheet's alpha decides, per texel.
    SourceAlpha,
    /// A blend this does not name, so that a caller can tell it from none.
    Other,
}

impl Fade {
    /// The one opacity it is drawn at, where it says one.
    pub fn opacity(self) -> Option<f32> {
        match self {
            Fade::Constant(opacity) | Fade::Sheer(opacity) | Fade::SheerByRed(opacity) => Some(opacity),
            Fade::SourceAlpha | Fade::Other => None,
        }
    }

    /// What a blend asks of the draws in its section, before any `blend_factor`; `None` where it leaves them solid.
    pub fn of(factors: &Factors) -> Option<Fade> {
        let any = |word: &str| factors.source.contains(word) || factors.destination.contains(word);
        if Blend::of(factors) == Some(Blend::Premultiplied) {
            return Some(Fade::Other);
        }
        // Tested in this order because the names overlap: `INV_DEST_ALPHA DEST_ALPHA` holds the word `DEST_ALPHA` and
        // means nothing like a fabric, while `BLEND_FACTOR` is unambiguous wherever it appears. `ADD ONE ZERO` is the
        // opaque identity written out longhand, and reading it as transparency would make a component vanish.
        if any("BLEND_FACTOR") {
            Some(Fade::Constant(1.0))
        } else if any("SRC_ALPHA") {
            Some(Fade::SourceAlpha)
        } else if any("DEST_ALPHA") || any("DEST_COLOR") {
            Some(Fade::Other)
        } else {
            None
        }
    }

    /// What a section's `lines`, each a key and its value, ask of the draws in it: the first render target that blends says.
    /// `None` where no line is a `blend`, so what the section is run under stands.
    pub fn stated<'s>(lines: impl Iterator<Item = (&'s str, &'s str)> + Clone) -> Option<Option<Fade>> {
        let first = |target: Target, word: &str| lines.clone().find(|(key, _)| Target::of(key, word) == Some(target)).map(|(_, value)| value);
        lines.clone().find(|(key, _)| Target::of(key, "blend").is_some())?;
        let blend = Target::each(|target| first(target, "blend").and_then(Factors::read)).into_iter().flatten().find(|factors| Blend::of(factors).is_some());
        Some(blend.as_ref().and_then(Fade::of).map(|fade| match fade {
            Fade::Constant(opacity) => {
                let tint: Vec<f32> = (0..3).filter_map(|channel| first(Target::One(channel), "blend_factor")?.trim().parse().ok()).collect();
                Fade::Constant(if tint.is_empty() { opacity } else { Fade::held(tint.iter().sum::<f32>() / tint.len() as f32) })
            }
            fade => fade,
        }))
    }

    /// An opacity held to 0 to 1 and to four places, past which the mean of three equal numbers is not one of them.
    pub fn held(opacity: f32) -> f32 {
        ((opacity * PLACES).round() / PLACES).clamp(0.0, 1.0)
    }

    /// An opacity as a description writes it: to the four places a `blend_factor` mean is read at.
    pub fn spelled(opacity: f32) -> f64 {
        let places = f64::from(PLACES);
        (f64::from(opacity) * places).round() / places
    }
}

/// A `blend` or `blend[n]` line as the loader reads it: an operation and the factors of the source and of what is
/// drawn already, uppercased; `DISABLE` reads as `ADD ONE ZERO`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Factors {
    pub operation: String,
    pub source: String,
    pub destination: String,
}

impl Factors {
    /// The factors a line's value spells; `None` where it spells no operation and pair.
    pub fn read(value: &str) -> Option<Factors> {
        let words: Vec<String> = value.split_whitespace().map(str::to_ascii_uppercase).collect();
        match &words[..] {
            [one] if one == "DISABLE" => Some(Factors { operation: String::from("ADD"), source: String::from("ONE"), destination: String::from("ZERO") }),
            [operation, source, destination] => Some(Factors { operation: operation.clone(), source: source.clone(), destination: destination.clone() }),
            _ => None,
        }
    }

    /// Whether they leave what is drawn already as it was: `ADD ZERO ONE`.
    pub fn keeps(&self) -> bool {
        (self.operation.as_str(), self.source.as_str(), self.destination.as_str()) == ("ADD", "ZERO", "ONE")
    }

    /// As the ini spells it.
    pub fn words(&self) -> String {
        format!("{} {} {}", self.operation, self.source, self.destination)
    }
}

/// A blend state by its factor pair, as an ini's blend line reads.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Blend {
    /// Over what is drawn by the source's alpha: `SRC_ALPHA INV_SRC_ALPHA`.
    Alpha,
    /// Added to it: `ONE ONE`.
    Add,
    /// Multiplying it: `DEST_COLOR ZERO`.
    Multiply,
    /// Added to it, kept by one minus the source's alpha: `ONE INV_SRC_ALPHA`.
    Premultiplied,
    /// Over what is drawn at one strength for the whole draw: `BLEND_FACTOR INV_BLEND_FACTOR`, which the draw's
    /// opacity says ([`Fade::Constant`]).
    Constant,
    /// Any other, as the ini spells it.
    Other(String),
}

impl Blend {
    /// The blend `factors` ask for; `None` where they replace what is drawn.
    pub fn of(factors: &Factors) -> Option<Blend> {
        let Factors { operation, source, destination } = factors;
        Some(match (operation.as_str(), source.as_str(), destination.as_str()) {
            ("ADD", "ONE", "ZERO") => return None,
            ("ADD", "SRC_ALPHA", "INV_SRC_ALPHA") => Blend::Alpha,
            ("ADD", "ONE" | "SRC_ALPHA", "ONE") => Blend::Add,
            ("ADD", "ONE", "INV_SRC_ALPHA") => Blend::Premultiplied,
            ("ADD", "DEST_COLOR", "ZERO") | ("ADD", "ZERO", "SRC_COLOR") => Blend::Multiply,
            ("ADD", "BLEND_FACTOR", "INV_BLEND_FACTOR") => Blend::Constant,
            _ => Blend::Other(factors.words()),
        })
    }
}

#[cfg(test)]
mod tests;
