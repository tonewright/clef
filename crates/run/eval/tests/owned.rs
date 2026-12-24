// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::OnceLock;

use xxmi_eval::fixture::LOADER;
use xxmi_eval::Framework;
use xxmi_syntax::link::{File, LoadSet, Registry};
use xxmi_syntax::{Document, Origin};

fn names() -> &'static Registry {
    static NAMES: OnceLock<Registry> = OnceLock::new();
    NAMES.get_or_init(|| {
        let source = "namespace = time\n[Constants]\nglobal $deltaTime = 0\n";
        let file = File { path: String::from("deltaTime.ini"), document: Document::parse(source.as_bytes(), Origin::Included), origin: Origin::Included };
        Registry::of(&LoadSet::new(vec![file]))
    })
}

const TIMED: Framework = Framework { names, ..LOADER };

#[test]
fn a_name_the_frameworks_inis_declare_is_its_own_outside_its_namespaces_and_another_of_that_namespace_is_not() {
    let owned = [r"\time\deltatime", r"\time\other", r"\loader\anything", r"\mine\mod_enabled", r"\mine\x"].map(|name| TIMED.owns(name));
    assert_eq!(owned, [true, false, true, true, false]);
}
