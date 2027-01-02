// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What an author said each resource is for, gathered from every place a mod states one.

use std::collections::{BTreeMap, BTreeSet};

use xxmi_logic::Condition;

use super::{components_in, Role};

/// One role a mod gives a resource.
pub struct Declared {
    pub role: Role,
    /// The OR of every branch the role was named under: read as unconditional, a role inside `if $Hair == 0` put one
    /// variant's artwork on every state of the toggle.
    pub when: Condition,
    /// The lists that name it, and the parts that do or that run one of them.
    pub lists: BTreeSet<String>,
    pub components: BTreeSet<u32>,
}

/// Where a line naming a role stands.
#[derive(Clone)]
pub enum Home {
    Component(u32),
    List(String),
}

/// Every role a mod gives each of its resources, by the resource.
#[derive(Default)]
pub struct Roles {
    first: BTreeMap<String, Declared>,
    more: BTreeMap<String, Vec<Declared>>,
}

impl Roles {
    /// Takes a line that gives `target` a role.
    pub fn declare(&mut self, role: Role, target: String, when: &Condition, home: Option<Home>) {
        let fresh = || Declared { role, components: BTreeSet::new(), lists: BTreeSet::new(), when: Condition::never() };
        let first = self.first.entry(target.clone()).or_insert_with(fresh);
        let declared = if first.role == role {
            first
        } else {
            let others = self.more.entry(target).or_default();
            if !others.iter().any(|d| d.role == role) {
                others.push(fresh());
            }
            others.iter_mut().find(|d| d.role == role).expect("pushed above")
        };
        declared.when = declared.when.or(when);
        match home {
            Some(Home::Component(id)) => _ = declared.components.insert(id),
            Some(Home::List(list)) => _ = declared.lists.insert(list),
            None => {}
        }
    }

    /// Gives each role a list names to the parts that run the list.
    pub fn reach(&mut self, reaching: &BTreeMap<u32, BTreeSet<String>>) {
        for declared in self.first.values_mut().chain(self.more.values_mut().flatten()) {
            let lists = &declared.lists;
            declared.components.extend(reaching.iter().filter(|(_, reached)| !reached.is_disjoint(lists)).map(|(component, _)| *component));
        }
    }

    /// The role first given to `target`.
    pub fn get(&self, target: &str) -> Option<&Declared> {
        self.first.get(target)
    }

    /// Every role given to `target`, the first one first.
    pub fn of(&self, target: &str) -> impl Iterator<Item = &Declared> {
        self.first.get(target).into_iter().chain(self.more.get(target).into_iter().flatten())
    }

    /// Every resource given a role.
    pub fn targets(&self) -> impl Iterator<Item = &String> {
        self.first.keys()
    }
}

/// The parts `file` dresses: those its role is given to, else those its name ties it to.
///
/// The sections win over the file name: a mod may assign `Components-0-1-2-3-4-5 t=91bf0adb.dds` as component 0's
/// light map alone, and reading the name instead put it on six.
pub fn components_of(file: &str, declared: Option<&Declared>) -> Vec<u32> {
    if let Some(declared) = declared {
        if !declared.components.is_empty() {
            return declared.components.iter().copied().collect();
        }
    }
    components_in(file)
}
