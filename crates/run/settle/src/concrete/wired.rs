// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use fx_hash::FxMap;

use xxmi_host::Host;
use xxmi_program::Program;
use xxmi_logic::expr::Value;

pub(crate) struct Wired {
    pub(crate) elsewhere: Vec<xxmi_program::Reach>,
    pub(super) lines: Vec<Vec<usize>>,
    pub(super) together: bool,
    pub(super) map: Vec<Vec<usize>>,
    pub(super) count: usize,
    pub(super) word: Vec<usize>,
    pub(super) words: usize,
    pub(super) unbound: Vec<Value>,
    pub(super) cells: Vec<Vec<usize>>,
    pub(super) own: Vec<FxMap<usize, u32>>,
    pub(super) engine: Vec<Vec<(u32, usize)>>,
    pub(super) pictured: xxmi_program::PictureCells,
    pub(super) record: bool,
    pub(super) parameters: Vec<Vec<Option<usize>>>,
}

pub(crate) type Column = Vec<Vec<Vec<Value>>>;

pub(crate) fn column(programs: &[&Program], program: &Program, host: &dyn Host) -> Column {
    programs.iter().map(|home| xxmi_host::filters::entry_sets_in(program, host, home)).collect()
}

pub(super) fn atoms_of<'a>(columns: &[&'a Column], programs: usize) -> Vec<Vec<&'a [Vec<Value>]>> {
    (0..programs).map(|home| columns.iter().map(|column| column[home].as_slice()).collect()).collect()
}

pub(crate) fn clicking(programs: &[&Program]) -> Wired {
    Wired { parameters: programs.iter().map(|program| program.index.parameters()).collect(), ..wired(programs, false) }
}

pub(crate) fn replaying(programs: &[&Program], reach: &[xxmi_program::Reach]) -> Wired {
    let elsewhere = if programs.len() > 1 { reach.to_vec() } else { Vec::new() };
    Wired { parameters: programs.iter().map(|program| program.index.parameters()).collect(), ..reached(programs, true, elsewhere) }
}

pub(crate) fn wired(programs: &[&Program], record: bool) -> Wired {
    reached(programs, record, if programs.len() > 1 { xxmi_program::reaching(programs) } else { Vec::new() })
}

fn reached(programs: &[&Program], record: bool, elsewhere: Vec<xxmi_program::Reach>) -> Wired {
    let together = programs.len() > 1;
    let mut shared: FxMap<&str, usize> = FxMap::default();
    let mut count = 0;
    let mut map = Vec::with_capacity(programs.len());
    for program in programs {
        let mut slots = Vec::with_capacity(program.index.names.len());
        for slot in 0..program.index.names.len() {
            let fresh = count;
            let gid = match xxmi_program::shared_variable(program, slot).filter(|_| together) {
                Some(name) => *shared.entry(name).or_insert(fresh),
                None => fresh,
            };
            count += usize::from(gid == fresh);
            slots.push(gid);
        }
        map.push(slots);
    }
    let mut word = Vec::with_capacity(programs.len() + 1);
    let mut words = 0;
    for program in programs {
        word.push(words);
        words += (program.index.rows * program.index.statements).div_ceil(64);
    }
    word.push(words);
    let (mut named, mut unbound) = (FxMap::default(), Vec::new());
    let mut cell = |program: &Program, at: usize| {
        let fresh = unbound.len();
        let cell = if together { *named.entry(xxmi_program::shared_binding(program, at)).or_insert(fresh) } else { fresh };
        if cell == fresh {
            unbound.push(Value::Num(xxmi_bound::unbound(&program.index.bindings[at], fresh)));
        }
        cell
    };
    let cells: Vec<Vec<usize>> = programs.iter().map(|program| (0..program.index.bindings.len()).map(|at| cell(program, at)).collect()).collect();
    let engine: Vec<Vec<(u32, usize)>> = programs.iter().zip(&cells).map(|(program, cells)| {
        let slots = program.index.bindings.iter().enumerate().filter(|(_, name)| record && xxmi_program::reset_on_entry(name));
        slots.map(|(at, _)| (at as u32, cells[at])).collect()
    }).collect();
    let pictured = match programs.iter().any(|program| program.binds_pictures()) {
        true => {
            let shared: Vec<(usize, String)> = programs.iter().zip(&cells).flat_map(|(program, cells)| cells.iter().enumerate().map(|(at, &cell)| (cell, xxmi_program::shared_binding(program, at)))).collect();
            xxmi_program::PictureCells::of(shared.iter().map(|(cell, name)| (*cell, name.as_str())))
        }
        false => xxmi_program::PictureCells::default(),
    };
    let own: Vec<FxMap<usize, u32>> = cells.iter().map(|cells| cells.iter().enumerate().map(|(at, &cell)| (cell, at as u32)).collect()).collect();
    Wired {
        parameters: Vec::new(),
        elsewhere,
        lines: match together {
            true => programs.iter().map(|program| xxmi_program::lines_of(program)).collect(),
            false => Vec::new(),
        },
        together,
        map,
        count,
        word,
        words,
        unbound,
        cells,
        own,
        engine,
        pictured,
        record,
    }
}
