// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A mod's own menu: its buttons, what a press of one writes, and the pictures it draws.

use serde::{Deserialize, Serialize};
use xxmi_logic::Diagram;

/// Where a press is pressed at, and the values it writes there.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Piece {
    pub when: Diagram<bool>,
    pub sets: Vec<(String, f64)>,
}

/// One click: the key it presses and its position, where a key's own `condition` or list reads the cursor (`None`
/// where the frame alone makes the click), and where the cursor rests, as `cursor_x` and `cursor_y` read.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Press {
    pub key: Option<(String, usize)>,
    pub at: (f64, f64),
}

/// One button of a menu: a place of the cursor, and the function a click there applies to the mod's inputs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Button {
    /// The click: the first of the places that click alike.
    pub press: Press,
    /// The inputs the place was worked out from, each with the value it was held at: elsewhere the button is.
    pub held: Vec<(String, f64)>,
    /// Where the press is taken, over the inputs: always for a click no key's `condition` guards.
    pub guard: Diagram<bool>,
    /// What the click writes, as a key's position's `groups`.
    pub groups: Vec<Vec<Piece>>,
    /// What it writes that no piece can say.
    pub unsaid: Vec<String>,
    /// The clicks that turn the menu to the page the button is on, in order: none on the page it opens at.
    pub through: Vec<Press>,
    /// What the click leaves in the variables that are no input, by name, where the place decides it: the number a
    /// menu keeps of the button clicked.
    pub slots: Vec<(String, f64)>,
}

/// One ini's menu as read: its buttons, or none and `over` where it is past what a menu of buttons is and was
/// given up whole.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Menu {
    pub buttons: Vec<Button>,
    pub over: bool,
    /// The variables its hit tests read, as the ini spells them, such as where it is open and the page it is on.
    pub waits: Vec<String>,
    /// The values its reading gave up, past the budget or never at rest, as the ini spells them.
    pub given_up: Vec<String>,
}

impl Menu {
    /// The resources of `icons` bound where `button` leaves a number it keeps, what is tested beside it and any arm
    /// passed over by a variable that is not the menu's place at the number the ini `starts` it at: those drawn for
    /// that button, each once.
    pub fn drawn<'a>(&self, button: &Button, icons: &'a [Icon], starts: &dyn Fn(&str) -> Option<f64>) -> Vec<&'a str> {
        let left = |names: &[String]| button.slots.iter().find(|(slot, _)| names.iter().any(|name| name.eq_ignore_ascii_case(slot))).map(|(_, at)| *at);
        let starts = |names: &[String]| starts(&names[0]);
        let counted = |icon: &Icon| icon.equal.iter().any(|(names, value)| left(names) == Some(*value));
        let beside = |icon: &Icon| icon.beside.iter().all(|(names, value)| left(names).or_else(|| starts(names)).is_none_or(|at| at == *value));
        let passed = |icon: &Icon| icon.apart.iter().all(|(names, value)| left(names).is_some() || self.places(&names[0], icons) || starts(names) != Some(*value));
        let mut out: Vec<&str> = icons.iter().filter(|icon| counted(icon) && beside(icon) && passed(icon)).map(|icon| icon.resource.as_str()).collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Whether a press of it writes the variable `name`, or a button of it counts by it or waits for it.
    pub fn reads(&self, name: &str) -> bool {
        let writes = || self.buttons.iter().flat_map(|b| b.groups.iter().flatten()).flat_map(|piece| &piece.sets).any(|(set, _)| set.eq_ignore_ascii_case(name));
        self.waits.iter().any(|wait| wait.eq_ignore_ascii_case(name)) || self.counts(name) || writes()
    }

    /// Whether `name` holds where the menu is, as a page or its being open: one its hit tests read that no button
    /// keeps a number in, and none of `icons` tests beside another.
    pub fn places(&self, name: &str, icons: &[Icon]) -> bool {
        let beside = icons.iter().flat_map(|icon| &icon.beside).any(|(names, _)| names[0].eq_ignore_ascii_case(name));
        self.waits.iter().any(|wait| wait.eq_ignore_ascii_case(name)) && !self.counts(name) && !beside
    }

    fn counts(&self, name: &str) -> bool {
        self.buttons.iter().flat_map(|b| &b.slots).any(|(slot, _)| slot.eq_ignore_ascii_case(name))
    }
}

/// A resource bound to a texture slot under one test or more, with the whole of what it is bound under.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Icon {
    /// The resource's section name without its kind, as the ini writes it.
    pub resource: String,
    /// The slot it is bound to, lowercased, as `ps-t100`.
    pub slot: String,
    /// Each variable a test it is bound under holds at one number: its name first, then each variable set from it
    /// alone, as `$current = $counter` sets one.
    pub equal: Vec<(Vec<String>, f64)>,
    /// Those of `equal` held in one test with another, as `$over == 1 && $pressed == 1` holds both.
    pub beside: Vec<(Vec<String>, f64)>,
    /// Each variable an arm passed over before its own tests at one number alone, named likewise: it is bound where
    /// that variable is not at that number.
    pub apart: Vec<(Vec<String>, f64)>,
    /// Every variable the tests it is bound under read, those of the arms passed over before its own included.
    pub reads: Vec<String>,
    /// Each variable of `equal` the program sets from one other alone, and nowhere else, where the rest of `equal`
    /// holds: its name, that other's and the number, as `$state = $skirt` under `$row == 3` makes `$state == 1` the
    /// skirt at 1 on row 3.
    pub stands: Vec<Stands>,
}

/// A state an icon is bound under that stands for a switch at a number.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stands {
    pub state: String,
    pub switch: String,
    pub at: f64,
}

impl Icon {
    /// Where it is bound among a list's rows: each variable of `equal` but `tested` with its number, by name.
    pub fn place(&self, tested: Option<&str>) -> Vec<(String, f64)> {
        let mut out: Vec<(String, f64)> = self.equal.iter().filter(|(names, _)| tested.is_none_or(|tested| !names[0].eq_ignore_ascii_case(tested))).map(|(names, at)| (names[0].to_ascii_lowercase(), *at)).collect();
        out.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        out
    }

    /// Each row it is bound on: the place its state leaves and the switch that state stands for.
    pub fn rows(&self) -> impl Iterator<Item = (Vec<(String, f64)>, &str)> {
        self.stands.iter().map(|stands| (self.place(Some(&stands.state)), stands.switch.as_str())).filter(|(place, _)| !place.is_empty())
    }
}
