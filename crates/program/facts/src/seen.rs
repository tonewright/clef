// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the game binds in each part of a mod's character, as a test of a draw reads it: the facts a tag is held against.

use std::sync::Arc;

use super::atoms::{matches, Range};
use super::facts::Texture;
use super::looks::Looks;
use super::placed::Placed;

type Part = (u32, u32, Vec<(u32, u32)>);

/// What the game binds at each texture register of a part, by the draw's index range: the DXGI format of the view;
/// the bytes of the buffer its colour pass is bound at each pixel-stage constant buffer register; and the format of each render
/// target its colour pass draws into.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Seen {
    slots: Arc<Vec<(Part, bool)>>,
    sizes: Arc<Vec<Part>>,
    targets: Arc<Vec<Part>>,
    looks: Arc<Looks>,
    textures: Arc<Placed>,
}

impl Seen {
    /// The registers of the part drawn by `count` indices from `first`, each with its DXGI format, 0 where it holds
    /// the frame's.
    pub fn with(self, first: u32, count: u32, slots: impl IntoIterator<Item = (u32, u32)>) -> Self {
        self.slotted((first, count, slots.into_iter().collect()), false)
    }

    /// [`Seen::with`], and nothing bound at any other register of the part: a test of one reads 0, by tag and by
    /// format.
    pub fn bound(self, first: u32, count: u32, slots: impl IntoIterator<Item = (u32, u32)>) -> Self {
        self.slotted((first, count, slots.into_iter().collect()), true)
    }

    /// Whether a test of any of `registers`, in a part this holds or in none named, reads otherwise here than under
    /// `other`, where this settles it: what a read under this can change beside one under `other`.
    pub fn apart(&self, other: &Seen, registers: &[u32]) -> bool {
        let mut ranges = self.slots.iter().map(|((first, count, _), _)| (Some(*first), Some(*count))).chain([(None, None)]);
        ranges.any(|(first, count)| registers.iter().any(|register| {
            let here = self.answer(first, count, *register);
            here.is_some() && here != other.answer(first, count, *register)
        }))
    }

    /// The pixel-stage constant buffer registers of the part drawn by `count` indices from `first`, each with the
    /// bytes of the buffer every colour pipeline of the part is bound there.
    pub fn sized(self, first: u32, count: u32, sizes: impl IntoIterator<Item = (u32, u32)>) -> Self {
        let mut all = Arc::unwrap_or_clone(self.sizes);
        all.push((first, count, sizes.into_iter().collect()));
        Self { sizes: Arc::new(all), ..self }
    }

    /// The render targets of the part drawn by `count` indices from `first`, each with the DXGI format every colour
    /// pipeline of the part draws into there.
    pub fn targeted(self, first: u32, count: u32, targets: impl IntoIterator<Item = (u32, u32)>) -> Self {
        let mut all = Arc::unwrap_or_clone(self.targets);
        all.push((first, count, targets.into_iter().collect()));
        Self { targets: Arc::new(all), ..self }
    }

    /// The looks `variable` holds, by its `values`.
    pub fn looked(self, variable: &str, values: impl IntoIterator<Item = f64>) -> Self {
        Self { looks: Arc::new(Looks::of(variable, values)), ..self }
    }

    /// The dHashes of the picture each look binds at `register` of the part drawn by `count` indices from `first`, one a
    /// tier, by the order of [`Seen::looked`]'s values.
    pub fn pictured(self, first: u32, count: u32, register: u32, by_look: impl IntoIterator<Item = Vec<u64>>) -> Self {
        let mut looks = Arc::unwrap_or_clone(self.looks);
        looks.picture((first, count), register, by_look.into_iter().collect());
        Self { looks: Arc::new(looks), ..self }
    }

    /// What each look binds at `register` of the part drawn by `count` indices from `first`, by the order of
    /// [`Seen::looked`]'s values.
    pub fn looks_bind(self, first: u32, count: u32, register: u32, by_look: impl IntoIterator<Item = Option<super::looks::Bound>>) -> Self {
        let mut looks = Arc::unwrap_or_clone(self.looks);
        looks.bind((first, count), register, by_look.into_iter().collect());
        Self { looks: Arc::new(looks), ..self }
    }

    /// Whether the game binds the texture `hash` at `register` of the part drawn by `count` indices from `first`.
    pub fn textured(self, (first, count): (u32, u32), register: u32, hash: u64, bound: bool) -> Self {
        let mut textures = Arc::unwrap_or_clone(self.textures);
        textures.push((first, count), register, hash, bound);
        Self { textures: Arc::new(textures), ..self }
    }

    /// This, the part `part` binding the texture the game names `hash` at no register.
    pub fn untextured(mut self, part: (u32, u32), hash: u64) -> Self {
        Arc::make_mut(&mut self.textures).nowhere(part, hash);
        self
    }

    /// This, with the part drawn by `count` indices from `first` binding `slots` alone: one of its colour pipelines, at
    /// which a test of the draw is read. Where none of `slots` holds the frame's, format
    /// 0, the draw holds nothing at any other register.
    pub fn at(&self, first: u32, count: u32, slots: impl IntoIterator<Item = (u32, u32)>) -> Self {
        let mut all: Vec<(Part, bool)> = self.slots.iter().filter(|((at, n, _), _)| (*at, *n) != (first, count)).cloned().collect();
        let slots: Vec<(u32, u32)> = slots.into_iter().collect();
        let whole = whole(&slots);
        all.push(((first, count, slots), whole));
        Self { slots: Arc::new(all), sizes: Arc::clone(&self.sizes), targets: Arc::clone(&self.targets), looks: Arc::clone(&self.looks), textures: Arc::new(self.textures.without((first, count))) }
    }

    fn slotted(self, part: Part, alone: bool) -> Self {
        let mut all = Arc::unwrap_or_clone(self.slots);
        all.push((part, alone));
        Self { slots: Arc::new(all), ..self }
    }

    /// What the parts `part` matches hold at the pixel texture register `register`.
    pub fn texture(&self, part: Range, register: u32) -> Texture {
        let of = || self.slots.iter().map(|(part, _)| part).filter(ranged(part));
        let binds = of().any(|part| part.2.iter().any(|(at, _)| *at == register));
        let shifted = of().any(|part| shifted(part.2.iter().copied(), register));
        Texture { binds, shifted, format: self.answer(part.0, part.1, register) }
    }

    /// The bytes of the buffer the colour pass of the parts `part` matches is bound at the pixel constant buffer register
    /// `register`; none where no part tells it or two tell it apart.
    pub fn size(&self, part: Range, register: u32) -> Option<u32> {
        agreed(&self.sizes, part, register)
    }

    /// The DXGI format the colour pass of the parts `part` matches draws into the render target `register`, as [`Self::size`].
    pub fn target(&self, part: Range, register: u32) -> Option<u32> {
        agreed(&self.targets, part, register)
    }

    /// Whether the parts `part` matches bind the texture the game names `hash` at `register`; none where nothing tells.
    pub fn tagged(&self, part: Range, register: u32, hash: u64) -> Option<bool> {
        let parts = self.slots.iter().map(|(part, _)| part).filter(ranged(part)).map(|part| (part.0, part.1));
        self.textures.bound(parts, register, hash)
    }

    /// The looks the game draws the parts in.
    pub fn looks(&self) -> &Looks {
        &self.looks
    }

    fn answer(&self, first: Option<u32>, count: Option<u32>, register: u32) -> Option<u32> {
        let read = |((_, _, slots), alone): &(Part, bool)| match shifted(slots.iter().copied(), register) {
            true => Some(0),
            false => slots.iter().find(|(at, _)| *at == register).map(|(_, format)| *format).or(alone.then_some(Texture::NONE)),
        };
        let mut formats = self.slots.iter().filter(|(part, _)| ranged((first, count))(&part)).map(read);
        let format = formats.next()??;
        (format != 0 && formats.all(|other| other == Some(format))).then_some(format)
    }
}


/// Whether a draw binding the format of each of `slots` at its register holds a texture at every one, none the frame's.
pub fn whole(slots: &[(u32, u32)]) -> bool {
    !slots.is_empty() && slots.iter().all(|(_, format)| *format != 0)
}

/// Whether a draw binding the format of each of `slots` at its register holds the frame's, 0, at `register` or before.
pub fn shifted(slots: impl IntoIterator<Item = (u32, u32)>, register: u32) -> bool {
    // A register holding the frame's can be one a setting adds to the game's shader and the loader's has not, so the
    // registers from it on may be numbered past the ones an ini names.
    slots.into_iter().any(|(at, format)| format == 0 && at <= register)
}

fn agreed(parts: &[Part], part: Range, register: u32) -> Option<u32> {
    let mut held = parts.iter().filter(ranged(part)).map(|part| part.2.iter().find(|(at, _)| *at == register).map(|(_, held)| *held));
    let one = held.next()??;
    held.all(|other| other == Some(one)).then_some(one)
}

fn ranged(range: Range) -> impl Fn(&&Part) -> bool {
    move |part| matches(range, (part.0, part.1))
}
