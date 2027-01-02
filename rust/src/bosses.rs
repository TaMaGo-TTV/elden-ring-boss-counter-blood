// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Every boss of the game, and which of them the current character has defeated.

use std::collections::HashSet;

pub static LIST: &str = include_str!("../../res/bosses.txt");

pub struct Boss {
    /// The event flag the game sets for the win.
    pub flag: u32,
    pub name: &'static str,
    pub place: &'static str,
}

pub struct Region {
    pub name: &'static str,
    pub dlc: bool,
    pub bosses: Vec<Boss>,
}

pub struct Checklist {
    pub regions: Vec<Region>,
    /// Flags of the defeated bosses, `None` until they have been read.
    pub beaten: Option<HashSet<u32>>,
}

impl Checklist {
    pub fn load() -> Checklist {
        let mut regions: Vec<Region> = vec![];
        for line in LIST.lines() {
            let p: Vec<&str> = line.split('\t').collect();
            match (p[..].as_ref(), regions.last_mut()) {
                (["R" | "D", name], _) => regions.push(Region { name, dlc: p[0] == "D", bosses: vec![] }),
                (["B", flag, name, place], Some(r)) => {
                    r.bosses.push(Boss { flag: flag.parse().unwrap_or(0), name, place });
                }
                _ => {}
            }
        }
        Checklist { regions, beaten: None }
    }

    pub fn flags(&self) -> Vec<u32> {
        self.regions.iter().flat_map(|r| &r.bosses).map(|b| b.flag).collect()
    }

    /// Flag and name of every boss.
    pub fn named(&self) -> Vec<(u32, &'static str)> {
        self.regions.iter().flat_map(|r| &r.bosses).map(|b| (b.flag, b.name)).collect()
    }

    pub fn is_beaten(&self, b: &Boss) -> bool {
        self.beaten.as_ref().is_some_and(|s| s.contains(&b.flag))
    }

    /// Defeated bosses and all bosses of a region.
    pub fn count(&self, r: &Region) -> (usize, usize) {
        (r.bosses.iter().filter(|b| self.is_beaten(b)).count(), r.bosses.len())
    }

    /// The same for the base game or the DLC.
    pub fn total(&self, dlc: bool) -> (usize, usize) {
        let all = self.regions.iter().filter(|r| r.dlc == dlc).map(|r| self.count(r));
        all.fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1))
    }
}
