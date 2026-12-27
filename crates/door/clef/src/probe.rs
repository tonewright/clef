// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Testing a declared component with a constant changed in one member of a load set.

use xxmi_host::Scene;
use xxmi_program::Program;
use crate::{ranges::Ranges, Framework, Mod, Refused};

/// A declaration probe retains the original load-set names without offering instruction access.
pub struct Probe {
    program: Program,
    framework: &'static Framework,
    ranges: Ranges,
}

impl Mod {
    /// Resolve declaration probes together, in request order. Unknown paths or excessive work fail the selection.
    pub fn with_probes<T: Send>(&self, paths: &[&str], run: impl FnOnce(&[Probe]) -> T + Send) -> Result<T, Refused> {
        let places = self.places(paths)?;
        let framework = self.gathered.framework();
        xxmi_gathered::bounded(|| {
            let probe = |(program, at): (Program, usize)| Probe { program, framework, ranges: Ranges::of(framework, &self.gathered.inis()[at].text) };
            let probes: Vec<_> = self.gathered.programs(&places).into_iter().zip(places).map(probe).collect();
            run(&probes)
        }).ok_or(Refused::TooLarge)
    }
}

impl Probe {
    /// Whether this ini declares any component calls, including a zero count.
    pub fn has_calls(&self) -> bool {
        !self.ranges.is_empty()
    }

    /// The initial number declared for a variable.
    pub fn declared(&self, name: &str) -> Option<f64> {
        self.program.declared(name)
    }

    /// Whether a part draws a call of more than nothing, with one variable held where one is given.
    pub fn draws(&self, held: Option<(&str, i32)>) -> bool {
        let pinned = held.map(|(name, value)| (name.to_owned(), f64::from(value))).into_iter().collect();
        self.ranges.draws_any(&xxmi_settle::settle(&self.program, &Scene::drawing(self.framework, &self.program), &pinned))
    }
}
