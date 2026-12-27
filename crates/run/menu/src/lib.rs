// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A click on a mod's own menu, read as a `[Key*]` press is: what one program's clicks are, and
//! each button a click reaches; the icons it draws and the rows they show.

use fx_hash::FxSet;
use xxmi_program::Program;

mod form;
mod icons;
/// The icons `program` binds under a test reading what the hit tests read, a number a button keeps or a variable a
/// button writes: those the menu draws, never a character's. With no button read, those of its rows (`Icon::stands`).
pub fn icons(menu: &Menu, program: &Program) -> Vec<Icon> {
    if menu.buttons.is_empty() && menu.waits.is_empty() {
        return Vec::new();
    }
    let mut icons = icons::all(program);
    icons.retain(|icon| icon.reads.iter().any(|name| menu.reads(name)));
    if menu.buttons.is_empty() {
        let places: Vec<Vec<(String, f64)>> = rows(&icons).into_iter().map(|row| row.place).collect();
        icons.retain(|icon| !icon.stands.is_empty() || places.contains(&icon.place(None)));
    }
    icons
}

#[cfg(test)]
mod icons_tests;

pub use form::Form;
pub use icons::{Icon, Stands};
pub use xxmi_answer::menu::{Press, Button, Menu};


/// What of one program is a click's, as `xxmi-kinds` settles it over every ini of the mod: nothing here reads the
/// cursor again.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Clicks {
    /// The conditions that are hit tests, by expression: worked out from where the cursor is through no saved choice.
    pub hits: FxSet<u32>,
    /// The statements that are a click's writes, by id: an input holds through a click's frames but where one sets it.
    /// None writes a variable a click also sets from the cursor's own number: a drag's or a slider's.
    pub writes: FxSet<usize>,
    /// The `[Key*]` sections a click presses, by their place among the program's keys: one whose `condition` or list
    /// reads what the cursor is over.
    pub keys: Vec<usize>,
    /// The `[Key*]` sections that only set what a hit test reads, likewise, and set a value no button writes there:
    /// pressed where what one sets is no input, which the frame alone reads either way.
    pub latches: Vec<usize>,
    /// The atoms that are the cursor's, by their place among the program's: unknown through a click's frames.
    pub atoms: Vec<usize>,
    /// The variables a hit test reads, by slot, any ini's tests counted: one a click leaves changed is a page of the
    /// menu turned.
    pub waits: Vec<usize>,
    /// The variables a click sets from the cursor's own number, by slot, any ini's writes counted: a window a person
    /// drags, or a slider, read where `[Constants]` puts it.
    pub drags: Vec<usize>,
}

impl Clicks {
    /// Whether the program holds nothing a click reaches.
    pub fn is_empty(&self) -> bool {
        self.hits.is_empty()
    }
}

/// A row of a list a menu draws: where its icons are bound ([`Icon::place`]) and the switch its state stands for.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub place: Vec<(String, f64)>,
    pub switch: String,
}

/// The rows `icons` are bound on, each once, by the counter, the variable with the most numbers among them, within
/// each number of the rest, such as a page.
pub fn rows(icons: &[Icon]) -> Vec<Row> {
    let mut out: Vec<Row> = Vec::new();
    for (place, switch) in icons.iter().flat_map(Icon::rows) {
        if !out.iter().any(|row| row.place == place && row.switch.eq_ignore_ascii_case(switch)) {
            out.push(Row { place, switch: switch.to_string() });
        }
    }
    let mut numbers: Vec<(&str, Vec<f64>)> = Vec::new();
    for (name, at) in out.iter().flat_map(|row| &row.place) {
        match numbers.iter_mut().find(|(had, _)| had == name) {
            Some((_, each)) if !each.contains(at) => each.push(*at),
            Some(_) => {}
            None => numbers.push((name, vec![*at])),
        }
    }
    let counter = numbers.iter().max_by_key(|(_, each)| each.len()).map(|(name, _)| name.to_string()).unwrap_or_default();
    type Place = Vec<(String, f64)>;
    let split = |row: &Row| -> (Place, Place) { row.place.iter().cloned().partition(|(name, _)| *name != counter) };
    let ordered = |a: &Place, b: &Place| {
        let differs = a.iter().zip(b).map(|((a, x), (b, y))| a.cmp(b).then(x.total_cmp(y))).find(|order| order.is_ne());
        differs.unwrap_or_else(|| a.len().cmp(&b.len()))
    };
    let mut keyed: Vec<_> = out.into_iter().map(|row| (split(&row), row)).collect();
    keyed.sort_by(|((a, at), _), ((b, by), _)| ordered(a, b).then_with(|| ordered(at, by)));
    keyed.into_iter().map(|(_, row)| row).collect()
}

/// A page of a menu: the cells it is turned to by, each with its value, and the clicks that turn it there.
#[derive(Debug, Default, Clone)]
pub struct Page {
    pub held: Vec<(usize, f64)>,
    pub through: Vec<Press>,
}

/// What one page of a menu reads as: its buttons, the pages they turn to, how many the menu may have and the values given up.
#[derive(Default)]
pub struct Found {
    pub buttons: Vec<Button>,
    pub turns: Vec<Page>,
    pub places: usize,
    pub given_up: Vec<String>,
}

fn alike(had: &Button, button: &Button) -> bool {
    Button { through: button.through.clone(), slots: button.slots.clone(), ..had.clone() } == *button
}

/// The menu whose pages `read` reads, from the one it opens at through each its buttons turn to, a button alike on two
/// said once; `over` where a page is none or they are more than the first says there may be.
pub fn paged(read: &(dyn Fn(&Page) -> Option<Found> + Sync)) -> Menu {
    let over = Menu { over: true, ..Menu::default() };
    let mut pages: Vec<(Page, Option<usize>)> = vec![(Page::default(), None)];
    let mut said: Vec<Vec<Button>> = Vec::new();
    let mut out: Vec<Button> = Vec::new();
    let mut given_up: Vec<String> = Vec::new();
    let mut most = usize::MAX;
    while said.len() < pages.len() {
        let unread: Vec<&Page> = pages[said.len()..].iter().take(side_by_side::width()).map(|(page, _)| page).collect();
        let founds = side_by_side::side_by_side(&unread, |page| read(page));
        for found in founds {
            let (page, from) = pages[said.len()].clone();
            let Some(found) = found else { return over };
            if said.is_empty() {
                most = found.places;
            }
            given_up.extend(found.given_up.iter().cloned());
            let same = from.is_some_and(|from| said[from].len() == found.buttons.len() && said[from].iter().zip(&found.buttons).all(|(had, button)| alike(had, button)));
            for mut button in found.buttons.iter().filter(|_| !same).cloned() {
                if !out.iter().any(|had| alike(had, &button)) {
                    button.through.clone_from(&page.through);
                    out.push(button);
                }
            }
            for turn in found.turns.into_iter().filter(|_| !same) {
                if !pages.iter().any(|(had, _)| had.held == turn.held) {
                    pages.push((turn, Some(said.len())));
                }
            }
            if pages.len() > most.max(1) {
                return over;
            }
            said.push(found.buttons);
        }
    }
    given_up.sort_unstable();
    given_up.dedup();
    Menu { buttons: out, over: false, waits: Vec::new(), given_up }
}

#[cfg(test)]
mod tests {
    use super::{paged, Button, Found, Menu, Page, Press};
    use xxmi_logic::Diagram;

    fn button(name: &str) -> Button {
        Button { press: Press { key: None, at: (0.0, 0.0) }, held: Vec::new(), guard: Diagram::always(), groups: Vec::new(), unsaid: vec![name.to_string()], through: Vec::new(), slots: Vec::new() }
    }

    fn turn(cell: usize, to: f64) -> Page {
        Page { held: vec![(cell, to)], through: vec![Press { key: None, at: (to, 0.0) }] }
    }

    fn found(buttons: &[&str], turns: Vec<Page>) -> Option<Found> {
        Some(Found { buttons: buttons.iter().map(|name| button(name)).collect(), turns, places: 4, given_up: Vec::new() })
    }

    fn giving_up(found: Option<Found>, names: &[&str]) -> Option<Found> {
        found.map(|found| Found { given_up: names.iter().map(|name| name.to_string()).collect(), ..found })
    }

    fn said(menu: &Menu) -> Vec<(&str, usize)> {
        menu.buttons.iter().map(|button| (button.unsaid[0].as_str(), button.through.len())).collect()
    }

    #[test]
    fn a_page_s_buttons_are_read_through_its_turn_and_one_on_two_pages_is_said_once() {
        let menu = paged(&|page| match page.held.first() {
            Some((_, to)) if *to == 1.0 => giving_up(found(&["b", "both"], vec![turn(7, 2.0)]), &["ps-t100", "$m"]),
            Some(_) => found(&["b", "c"], Vec::new()),
            None => giving_up(found(&["a", "both"], vec![turn(7, 1.0)]), &["ps-t100"]),
        });
        assert_eq!(said(&menu), [("a", 0), ("both", 0), ("b", 1), ("c", 1)]);
        assert_eq!(menu.given_up, ["$m", "ps-t100"]);
        assert_eq!(menu.buttons[2].through, turn(7, 1.0).through);
        assert!(!menu.over);
    }

    #[test]
    fn a_page_that_reads_as_the_one_it_was_turned_from_is_none_and_its_turns_are_not_followed() {
        let read = std::sync::Mutex::new(Vec::new());
        let menu = paged(&|page| {
            read.lock().unwrap().push(page.held.clone());
            match page.held.first() {
                None => found(&["a"], vec![turn(3, 1.0), turn(5, 1.0)]),
                Some((3, _)) => found(&["a"], vec![turn(9, 1.0)]),
                Some((5, _)) => found(&["b"], Vec::new()),
                _ => found(&["c"], Vec::new()),
            }
        });
        assert_eq!(said(&menu), [("a", 0), ("b", 1)]);
        assert_eq!(read.into_inner().unwrap(), [vec![], vec![(3, 1.0)], vec![(5, 1.0)]]);
    }

    #[test]
    fn a_menu_is_given_up_whole_by_a_page_past_the_bound_or_more_pages_than_its_first_has_places() {
        let over = Menu { over: true, ..Menu::default() };
        let past = paged(&|page| if page.held.is_empty() { found(&["a"], vec![turn(1, 1.0)]) } else { None });
        assert_eq!(past, over);
        let many = paged(&|page| {
            let at = page.held.first().map_or(0.0, |(_, at)| *at);
            Some(Found { buttons: vec![button(&at.to_string())], turns: vec![turn(1, at + 1.0)], places: 3, given_up: Vec::new() })
        });
        assert_eq!(many, over);
        let turning = |to: &'static [f64]| {
            paged(&move |page| {
                let at = page.held.first().map_or(0.0, |(_, at)| *at);
                let turns = if at == 0.0 { to } else { &[][..] };
                Some(Found { buttons: vec![button(&at.to_string())], turns: turns.iter().map(|to| turn(1, *to)).collect(), places: 3, given_up: Vec::new() })
            })
        };
        assert_eq!(said(&turning(&[1.0, 2.0])).len(), 3, "as many pages as places are read");
        assert_eq!(turning(&[1.0, 2.0, 3.0, 4.0]), over);
    }
}
