// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A mod's inis read together as the loader loads them, each named by its path.

use std::collections::BTreeSet;

use xxmi_eval::load_set::Worked;
use xxmi_eval::{Framework, Program, Seen};

use super::{finish_together, kept, linked, together, Draws, Inis, Loaded, Proven, Together};

/// [`super::read_together_beside`] with each variable an ini says called what `named` gives, by the ini's path and the
/// variable's name in it: the class of a mod's variables it is one of. What another of the
/// mod's load sets worked out is taken from `worked`, and a stream a pass writes draws what `rest` says it holds at rest.
/// A variable of a namespace of `theirs`, lowercased, is another mod's, whatever an ini read beside does with it.
pub fn read_together_named(
    framework: &Framework,
    registries: &[&xxmi_syntax::link::Registry],
    (inis, beside): (Inis, Inis),
    (seen, drawn): (&Seen, &BTreeSet<String>),
    named: &dyn Fn(&str, &str) -> Option<String>,
    (worked, rest): (&Worked, Option<&Proven>),
    theirs: &BTreeSet<String>,
) -> Together {
    let own = inis.len();
    loaded(registries, (inis, beside), seen, named, |sources, documents, paths, programs| finish_together(framework, sources, documents, paths, programs, (own, drawn), (worked, rest, theirs)))
}

/// The draws [`read_together_named`] gives, with none of the work its keys and menus take.
pub fn draws_together_named(
    framework: &Framework,
    registries: &[&xxmi_syntax::link::Registry],
    (inis, beside): (Inis, Inis),
    (seen, drawn): (&Seen, &BTreeSet<String>),
    named: &dyn Fn(&str, &str) -> Option<String>,
    (worked, rest): (&Worked, Option<&Proven>),
    theirs: &BTreeSet<String>,
) -> Vec<Draws> {
    let own = inis.len();
    loaded(registries, (inis, beside), seen, named, |sources, documents, paths, programs| together(framework, sources, documents, paths, programs, false, (own, drawn), (worked, rest, theirs)).0 .0)
}

fn loaded<T>(registries: &[&xxmi_syntax::link::Registry], (inis, beside): (Inis, Inis), seen: &Seen, named: &dyn Fn(&str, &str) -> Option<String>, finish: impl FnOnce(&[&str], Loaded, &[&str], Vec<Program>) -> T) -> T {
    let inis: Vec<(&str, &str)> = inis.iter().chain(beside).copied().collect();
    let sources: Vec<&str> = inis.iter().map(|(_, text)| text.strip_prefix('\u{feff}').unwrap_or(text)).collect();
    let mut walk: Vec<usize> = (0..inis.len()).collect();
    walk.sort_by_cached_key(|&at| xxmi_syntax::link::walked(inis[at].0));
    let set = linked(walk.iter().map(|&at| (inis[at].0.to_string(), sources[at])));
    let mut place = vec![0u32; walk.len()];
    walk.iter().enumerate().for_each(|(file, &at)| place[at] = file as u32);
    let read = |at: usize| {
        let names = xxmi_syntax::link::Beside { own: set.resolver(place[at]), registries };
        let path = inis[at].0;
        xxmi_eval::read_document(sources[at], &set.files()[place[at] as usize].document, &names).renamed(&|v| named(path, v)).seeing(seen.clone())
    };
    let programs = xxmi_eval::derived::shader_derived((0..sources.len()).map(read).collect());
    let documents: Vec<&xxmi_syntax::Document> = place.iter().map(|&file| &set.files()[file as usize].document).collect();
    let registered: Vec<kept::Registered> = place.iter().map(|&file| kept::registered(&set, file)).collect();
    let paths: Vec<&str> = inis.iter().map(|(path, _)| *path).collect();
    finish(&sources, (&documents, &registered), &paths, programs)
}
