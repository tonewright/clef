// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A mod's inis read together as the loader loads them, each named by its path.

use std::collections::BTreeSet;

use xxmi_eval::load_set::Worked;
use xxmi_framework_table::Framework;
use xxmi_program::Program;
use xxmi_world::Asking;

use super::loaded::Loaded;
use super::{kept, linked, Draws, Inis, Together};

/// [`super::read_together_beside`] with each variable an ini says called what `named` gives, by the ini's path and the
/// variable's name in it: the class of a mod's variables it is one of. What another of the
/// mod's load sets worked out is taken from `worked`, and what the inis cannot say is asked through `asking`.
/// A variable of a namespace of `theirs`, lowercased, is another mod's, whatever an ini read beside does with it.
pub fn read_together_named(
    framework: &Framework,
    registries: &[&xxmi_syntax::link::Registry],
    (inis, beside): (Inis, Inis),
    (asking, drawn): (&Asking<'_>, &BTreeSet<String>),
    named: &dyn Fn(&str, &str) -> Option<String>,
    worked: &Worked,
    theirs: &BTreeSet<String>,
) -> Together {
    loaded(framework, registries, (inis, beside), (asking, drawn), named, (worked, theirs), |loaded, programs| loaded.together(programs))
}

/// The draws [`read_together_named`] gives, with none of the work its keys and menus take.
pub fn draws_together_named(
    framework: &Framework,
    registries: &[&xxmi_syntax::link::Registry],
    (inis, beside): (Inis, Inis),
    (asking, drawn): (&Asking<'_>, &BTreeSet<String>),
    named: &dyn Fn(&str, &str) -> Option<String>,
    worked: &Worked,
    theirs: &BTreeSet<String>,
) -> Vec<Draws> {
    loaded(framework, registries, (inis, beside), (asking, drawn), named, (worked, theirs), |loaded, programs| loaded.draws(programs))
}

/// The programs of `inis`, linked with those `beside` and told what the game replies, with no draw worked out.
pub fn programs_named(
    framework: &Framework,
    registries: &[&xxmi_syntax::link::Registry],
    (inis, beside): (Inis, Inis),
    asking: &Asking<'_>,
    named: &dyn Fn(&str, &str) -> Option<String>,
) -> Vec<Program> {
    let none = BTreeSet::new();
    loaded(framework, registries, (inis, beside), (asking, &none), named, (&Worked::default(), &none), |loaded, mut programs| {
        programs.truncate(loaded.own);
        programs
    })
}

fn loaded<T>(
    framework: &Framework,
    registries: &[&xxmi_syntax::link::Registry],
    (inis, beside): (Inis, Inis),
    (asking, drawn): (&Asking<'_>, &BTreeSet<String>),
    named: &dyn Fn(&str, &str) -> Option<String>,
    (worked, theirs): (&Worked, &BTreeSet<String>),
    finish: impl FnOnce(Loaded, Vec<Program>) -> T,
) -> T {
    let own = inis.len();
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
        xxmi_program::read_document(sources[at], &set.files()[place[at] as usize].document, &names).renamed(&|v| named(path, v))
    };
    let programs = xxmi_program::derived::shader_derived((0..sources.len()).map(read).collect());
    let facts = asking.facts(xxmi_program::foreseen(&programs, framework.tags()));
    let programs = programs.into_iter().map(|program| program.seeing(facts.clone())).collect();
    let documents: Vec<&xxmi_syntax::Document> = place.iter().map(|&file| &set.files()[file as usize].document).collect();
    let registered: Vec<kept::Registered> = place.iter().map(|&file| kept::registered(&set, file)).collect();
    let paths: Vec<&str> = inis.iter().map(|(path, _)| *path).collect();
    finish(Loaded { framework, sources: &sources, documents: &documents, registered: &registered, paths: &paths, own, drawn, worked, asking, theirs }, programs)
}
