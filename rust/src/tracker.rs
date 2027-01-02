// Copyright (c) 2026 kolozmieczem
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// Modified 2027: ported from C++ (cpp/src/tracker.hpp) to Rust.

//! Fight tracking. No Windows or game code in here, it only gets snapshots.

use std::collections::HashMap;

/// `home`: map the boss belongs to.
#[derive(Clone, Default)]
pub struct BossBar {
    pub id: String,
    pub label: String,
    pub hp: Option<f64>,
    pub home: String,
}

#[derive(Clone, Copy)]
pub struct Position {
    pub x: f64,
    pub z: f64,
}

#[derive(Default)]
pub struct Snapshot {
    pub ok: bool,
    pub loading: bool,
    pub save: String,
    /// "m14_00", the whole overworld is "m60".
    pub place: String,
    /// NG+
    pub journey: i64,
    pub hp: Option<f64>,
    pub deaths: Option<i64>,
    pub runes: Option<i64>,
    pub igt: Option<i64>,
    /// Metres, comparable within one place.
    pub pos: Option<Position>,
    pub bars: Vec<BossBar>,
}

#[derive(Clone)]
pub struct PastWin {
    pub time: i64,
    pub deaths: i64,
    pub when: i64,
}

#[derive(Clone, Default)]
pub struct Entry {
    pub id: String,
    pub label: String,
    pub short: String,
    pub time: i64,
    pub deaths: i64,
    pub beaten: bool,
    pub sure: bool,
    pub first_seen: i64,
    pub when: i64,
    pub earlier: Vec<PastWin>,
}

#[derive(Clone)]
pub struct Alias {
    pub from: String,
    pub to: String,
}

/// What the game itself knows about the bosses, in the current playthrough.
#[derive(Clone, PartialEq)]
pub struct Record {
    /// NG+
    pub journey: i64,
    /// Flags of the defeated bosses.
    pub beaten: Vec<u32>,
}

#[derive(Clone, Default)]
pub struct Book {
    pub name: String,
    /// Deaths as last shown, also the ones from before the counter was used.
    pub total: Option<i64>,
    /// `None` until it has been read.
    pub record: Option<Record>,
    pub bosses: Vec<Entry>,
    pub alias: Vec<Alias>,
    pub deaths: i64,
    pub igt: i64,
    /// Deaths the game doesn't know about: manual edits, scripted defeats, places where it does not count.
    pub correction: i64,
    /// False for books of 2.2.0 and older, which forgot the deaths the game did not count.
    pub checked: bool,
}

#[derive(Clone, Default)]
pub struct LastFight {
    pub save: String,
    pub key: String,
    pub result: String,
    pub when: i64,
}

#[derive(Clone, Default)]
pub struct Data {
    pub books: Vec<Book>,
    pub last: LastFight,
    pub view_mode: i64,
}

/// What the overlay shows. Not every field is drawn, the rest is for comparing with the C++ version.
#[allow(dead_code)]
pub struct Card {
    pub state: &'static str,
    pub label: String,
    pub short: String,
    pub time: i64,
    pub attempt: i64,
    pub deaths: i64,
    pub wins: i64,
}

pub fn short_name(n: &str) -> String {
    match n.find(", ") {
        Some(p) if p >= 2 => n[..p].to_string(),
        _ => n.to_string(),
    }
}

impl Data {
    pub fn find(&self, name: &str) -> Option<usize> {
        self.books.iter().position(|b| b.name == name)
    }

    /// Index of the book, created when missing.
    pub fn at(&mut self, name: &str) -> usize {
        self.find(name).unwrap_or_else(|| {
            self.books.push(Book { name: name.to_string(), ..Default::default() });
            self.books.len() - 1
        })
    }
}

impl Book {
    pub fn find(&self, id: &str) -> Option<usize> {
        self.bosses.iter().position(|b| b.id == id)
    }

    /// Index of the boss, created when missing.
    pub fn at(&mut self, id: &str) -> usize {
        self.find(id).unwrap_or_else(|| {
            self.bosses.push(Entry { id: id.to_string(), ..Default::default() });
            self.bosses.len() - 1
        })
    }

    /// The boss an id belongs to, "" when unknown.
    fn lookup(&self, id: &str) -> String {
        if self.find(id).is_some() {
            return id.to_string();
        }
        self.alias.iter().find(|a| a.from == id).map(|a| a.to.clone()).unwrap_or_default()
    }

    /// The flag of a boss we have fought: the one from its place, by name when there are several.
    fn flag_of(&self, id: &str, label: &str, list: &[(u32, &str)]) -> Option<u32> {
        let here: Vec<_> = list.iter().filter(|b| fits(id, b.0)).collect();
        let plain = |s: &str| s.split(" (x").next().unwrap_or("").to_lowercase();
        let named: Vec<_> = here.iter().filter(|b| label.split(" & ").any(|n| plain(n) == plain(b.1))).collect();
        if let [b] = named[..] {
            return Some(b.0);
        }
        let journey = id.split('|').next();
        match here[..] {
            [b] if self.bosses.iter().filter(|e| e.id.split('|').next() == journey && fits(&e.id, b.0)).count() == 1 => {
                Some(b.0)
            }
            _ => None,
        }
    }
}

// milliseconds
const MIN_FIGHT: i64 = 1200;
const LOST_BAR: i64 = 60000;
const SURE_WIN: i64 = 60000;
const AFTER_RUNES: i64 = 4000;
const PHASE_GAP: i64 = 90000;
const LEFT_ARENA: i64 = 8000;
const DEATH_HOLD: i64 = 250;
const LATE_DEATH: i64 = 10000;
const LATE_REWARD: i64 = 15000;
const MAX_STEP: i64 = 1000;
const SHOW_DEATH: i64 = 15000;
const IDLE_RUNBACK: i64 = 90000;
const SHOW_WIN: i64 = 14000;
const LOST_AGGRO: i64 = 10000;
const REMATCH_GAP: i64 = 25000;
const MIN_REWARD: i64 = 300;

struct Fight {
    save: String,
    pre: String,
    here: String,
    key: String,
    result: &'static str,
    ids: Vec<String>,
    names: Vec<String>,
    ms: i64,
    at: i64,
    hp: f64,
    saw_loading: bool,
    runes: bool,
    sure: bool,
    gone_at: Option<i64>,
    left_at: Option<i64>,
    vanished_at: Option<i64>,
}

impl Default for Fight {
    fn default() -> Self {
        Fight {
            save: String::new(),
            pre: String::new(),
            here: String::new(),
            key: String::new(),
            result: "",
            ids: vec![],
            names: vec![],
            ms: 0,
            at: 0,
            hp: 1.0,
            saw_loading: false,
            runes: false,
            sure: false,
            gone_at: None,
            left_at: None,
            vanished_at: None,
        }
    }
}

#[derive(Default)]
pub struct Tracker {
    pub data: Data,
    pub dirty: bool,
    pub character: String,
    /// Messages for the log file, the caller drains them.
    pub logs: Vec<String>,
    game_deaths: Option<i64>,
    owed_deaths: i64,
    extra_deaths: i64,
    extra_at: i64,
    loaded_since_death: bool,
    /// Bars of a boss the game has marked as defeated, they stay on screen for a moment.
    done: Vec<String>,
    /// The character whose defeated bosses have been read since it was loaded.
    record_of: String,
    fight: Option<Fight>,
    prev: Option<Fight>,
    last_wall: Option<i64>,
    igt: Option<i64>,
    zero_since: Option<i64>,
    missing_since: Option<i64>,
    low_since: Option<i64>,
    book_igt: Option<i64>,
    pre_now: String,
    low_place: String,
    name_now: String,
    runes: Option<i64>,
    clock: i64,
    idle_for: i64,
    low_ticks: i64,
    zero_ticks: i64,
    ticks_without_bars: i64,
    last_hp: HashMap<String, f64>,
    won_on_restart: bool,
    dead: bool,
    saw_any_loading: bool,
    last_pos: Option<Position>,
    death_pos: Option<Position>,
    death_place: String,
    pos_place: String,
    respawned_away: Option<f64>,
    closest: Option<f64>,
    closer_at: Option<i64>,
    last_away: f64,
    gave_up: bool,
}

/// "win" when the boss had no health left, else "left".
fn outcome(hp: f64) -> &'static str {
    if hp == 0.0 { "win" } else { "left" }
}

impl Tracker {
    pub fn new(mut data: Data) -> Tracker {
        let mut won_on_restart = false;
        if !(0..=2).contains(&data.view_mode) {
            data.view_mode = 0;
        }
        for b in &mut data.books {
            let kept = b.alias.iter().filter(|a| b.find(&a.to).is_some()).cloned().collect();
            b.alias = kept;
        }
        let at = data.find(&data.last.save).and_then(|i| data.books[i].find(&data.last.key).map(|j| (i, j)));
        match at {
            // closed while the bar was empty: treat as a win, a second phase will revert it
            Some((i, j)) if data.last.result == "zero" => {
                data.books[i].bosses[j].beaten = true;
                data.books[i].bosses[j].when = data.last.when;
                data.last.result = "win".to_string();
                won_on_restart = true;
            }
            Some(_) => {}
            None => data.last = LastFight::default(),
        }
        Tracker { data, won_on_restart, ..Default::default() }
    }

    fn log(&mut self, s: String) {
        self.logs.push(s);
    }

    pub fn total_deaths(&self) -> i64 {
        match self.data.find(&self.character) {
            Some(i) => {
                let b = &self.data.books[i];
                let counted = self.game_deaths.map_or(b.deaths, |n| n + self.owed_deaths);
                (counted + b.correction).max(0)
            }
            None => self.game_deaths.unwrap_or(0),
        }
    }

    pub fn is_fighting(&self) -> bool {
        self.fight.is_some()
    }

    /// A boss may be marked as defeated any moment.
    pub fn is_deciding(&self) -> bool {
        self.fight.is_some() || self.prev.as_ref().is_some_and(|p| self.clock - p.at < SURE_WIN)
    }

    /// The entry a fight belongs to.
    fn entry(&mut self, save: &str, key: &str) -> &mut Entry {
        let i = self.data.at(save);
        let j = self.data.books[i].at(key);
        &mut self.data.books[i].bosses[j]
    }

    pub fn step(&mut self, o: &Snapshot, now: i64) {
        let mut dt = 0;
        if let Some(last) = self.last_wall {
            dt = (now - last).clamp(0, MAX_STEP);
            // in-game time stands still
            match (o.igt, self.igt) {
                (Some(a), Some(b)) if o.ok && b < 3599000000 => {
                    self.idle_for = if a == b { self.idle_for + dt } else { 0 };
                    if self.idle_for > 600 {
                        dt = 0;
                    }
                }
                _ => self.idle_for = 0,
            }
        }
        self.last_wall = Some(now);
        if o.igt.is_some() {
            self.igt = o.igt;
        }
        self.clock += dt;
        let at = self.clock;
        if !o.ok || o.loading {
            self.on_missing(o, at, dt);
            return;
        }
        self.choose_character(o);
        self.missing_since = None;
        self.track_runback(o, at);
        let pre = format!("{}|{}|", o.journey, o.place);
        self.pre_now = pre.clone();
        if self.fight.as_ref().is_some_and(|f| f.saw_loading) {
            self.finish("win", "loading screen", true);
        }
        if o.bars.is_empty() {
            self.ticks_without_bars += 1;
            if self.ticks_without_bars > 30 {
                self.last_hp.clear();
                self.done.clear();
            }
        } else {
            self.ticks_without_bars = 0;
        }
        self.resume(o);
        self.check_deaths(o, at);
        let mut reward = false;
        if let Some(r) = o.runes {
            reward = self.runes.is_some_and(|before| (MIN_REWARD..500000000).contains(&(r - before)));
            self.runes = Some(r);
        }

        let mut bars = vec![];
        if self.zero_since.is_none() {
            for p in o.bars.iter().filter(|p| !p.id.is_empty()) {
                let id = if p.home.is_empty() {
                    format!("{pre}{}", p.id)
                } else {
                    format!("{}|{}|{}", o.journey, p.home, p.id)
                };
                if self.done.contains(&id) {
                    continue;
                }
                let mut hp = p.hp.filter(|v| v.is_finite()).map(|v| v.clamp(0.0, 1.0));
                match hp {
                    Some(v) => {
                        self.last_hp.insert(id.clone(), v);
                    }
                    None => hp = self.last_hp.get(&id).copied(),
                }
                let label = if p.label.is_empty() { p.id.clone() } else { p.label.clone() };
                bars.push(BossBar { id, label, hp, home: p.home.clone() });
            }
        }
        if bars.iter().any(|p| p.hp.unwrap_or(1.0) > 0.0) {
            self.step_alive(&bars, &pre, at, dt, now);
        } else if self.fight.is_some() {
            self.step_gone(&bars, &pre, reward, at);
        } else {
            self.step_after(&pre, reward, at, now);
        }
    }

    fn choose_character(&mut self, o: &Snapshot) {
        let name = if o.save.is_empty() { self.name_now.clone() } else { o.save.clone() };
        let jumped = match (o.igt, self.book_igt) {
            (Some(a), Some(b)) => (a - b).abs() > 60000 && self.missing_since.is_some(),
            _ => false,
        };
        let mut z = self.character.clone();
        if z.is_empty() || name != self.name_now || jumped {
            z = if name.is_empty() { "?".to_string() } else { self.pick_book(&name, o) };
            self.name_now = name;
        }
        let igt = o.igt.unwrap_or(0);
        if igt > 0 {
            self.book_igt = Some(igt);
        }
        if !self.character.is_empty() && z != self.character {
            if let Some(f) = &self.fight {
                self.finish(outcome(f.hp), "character changed", false);
            }
            self.prev = None;
            self.zero_since = None;
            self.dead = false;
            self.game_deaths = None;
            self.owed_deaths = 0;
            self.extra_deaths = 0;
            self.runes = None;
        }
        if igt > 0 {
            let i = self.data.at(&z);
            self.data.books[i].igt = igt;
        }
        self.character = z;
    }

    /// At least one boss bar with health left is on screen.
    fn step_alive(&mut self, bars: &[BossBar], pre: &str, at: i64, dt: i64, now: i64) {
        if let Some(f) = &self.fight {
            if f.gone_at.is_some() && !self.continues(f, bars, pre, at) {
                self.finish(outcome(f.hp), "another fight started", true);
                self.prev = None;
            }
        }
        let back = self.fight.is_none()
            && self.prev.as_ref().is_some_and(|p| p.result != "death" && self.continues(p, bars, pre, at));
        if back {
            let f = self.prev.take().unwrap_or_default();
            let e = self.entry(&f.save, &f.key);
            e.beaten = false;
            e.sure = false;
            e.when = 0;
            let label = e.label.clone();
            self.fight = Some(f);
            self.dirty = true;
            self.log(format!("fight continues: {label}"));
        }
        let save = self.character.clone();
        let f = self.fight.get_or_insert_with(|| Fight { save, pre: pre.to_string(), ..Default::default() });
        f.gone_at = None;
        f.saw_loading = false;
        f.runes = false;
        f.hp = 0.0;
        f.here = pre.to_string();
        let mut joined = vec![];
        for p in bars {
            if !f.ids.contains(&p.id) {
                f.ids.push(p.id.clone());
                if f.key.is_empty() {
                    f.names.push(p.label.clone());
                } else {
                    joined.push(p.label.clone());
                }
            }
            f.hp = f.hp.max(p.hp.unwrap_or(1.0));
        }
        f.ms += dt;
        let (save, key, ms) = (f.save.clone(), f.key.clone(), f.ms);
        for label in joined {
            self.log(format!("next phase or partner: {label}"));
            self.add_aliases();
        }
        if !key.is_empty() {
            if self.data.last.result != "fight" {
                self.remember("fight");
                self.dirty = true;
            }
            self.entry(&save, &key).time += dt;
            self.data.last.when = now;
        } else if ms >= MIN_FIGHT {
            self.open_entry();
        }
    }

    /// In a fight, but every bar is empty or missing.
    fn step_gone(&mut self, bars: &[BossBar], pre: &str, reward: bool, at: i64) {
        let Some(f) = &mut self.fight else { return };
        if !bars.is_empty() {
            f.hp = 0.0;
        }
        if f.gone_at.is_none() {
            f.gone_at = Some(at);
            if f.hp <= 0.02 {
                f.hp = 0.0;
            }
        }
        let dead = f.hp == 0.0;
        if reward && dead {
            f.runes = true;
        }
        let elapsed = at - f.gone_at.unwrap_or(at);
        if pre == f.here {
            f.left_at = None;
        } else if f.left_at.is_none() {
            f.left_at = Some(at);
        }
        let left_arena = f.left_at.is_some_and(|since| at - since > LEFT_ARENA);
        let (runes, stayed, named) = (f.runes, f.left_at.is_none(), !f.key.is_empty());
        if dead && named && self.data.last.result == "fight" {
            self.remember("zero");
            self.dirty = true;
        }
        if dead {
            if left_arena {
                self.finish("win", "left the arena", true);
            } else if runes && elapsed > AFTER_RUNES && bars.is_empty() {
                self.finish("win", "runes awarded", false);
            } else if elapsed > SURE_WIN {
                self.finish("win", "boss did not return", false);
            }
        } else if left_arena || (stayed && elapsed > LOST_BAR) {
            self.abandon();
        }
    }

    /// No fight, but the last one may still change.
    fn step_after(&mut self, pre: &str, reward: bool, at: i64, now: i64) {
        let Some(p) = &mut self.prev else { return };
        let (save, key) = (p.save.clone(), p.key.clone());
        let traded = reward && p.result == "death" && p.hp <= 0.02 && at - p.at < LATE_REWARD;
        if traded {
            p.sure = true;
        }
        let mut certain = false;
        if pre != p.here || p.saw_loading {
            let since = *p.left_at.get_or_insert(at);
            if p.result == "win" && !p.sure && at - since > LEFT_ARENA {
                p.sure = true;
                certain = true;
            }
        }
        if traded {
            let e = self.entry(&save, &key);
            e.beaten = true;
            e.sure = true;
            e.when = now;
            let label = e.label.clone();
            self.log(format!("traded kills, win counted: {label}"));
        }
        if certain {
            self.entry(&save, &key).sure = true;
        }
        self.dirty |= traded || certain;
    }

    /// Shown during a fight and after a death, for as long as you are on your way back.
    pub fn card(&self) -> Option<Card> {
        let of = |f: &Fight, state, attempt| {
            let b = &self.data.books[self.data.find(&f.save)?];
            let e = &b.bosses[b.find(&f.key)?];
            Some(Card {
                state,
                label: e.label.clone(),
                short: e.short.clone(),
                time: e.time,
                attempt,
                deaths: e.deaths,
                wins: e.earlier.len() as i64 + e.beaten as i64,
            })
        };
        if let Some(f) = &self.fight {
            let gone = f.gone_at.map_or(0, |since| self.clock - since);
            if f.key.is_empty() || (f.hp > 0.0 && gone > LOST_AGGRO) {
                return None;
            }
            return of(f, if gone > 2500 { "transition" } else { "fight" }, f.ms);
        }
        let p = self.prev.as_ref()?;
        let elapsed = self.clock - p.at;
        let win = of(p, "win", 0)?;
        let b = &self.data.books[self.data.find(&p.save)?];
        if b.bosses[b.find(&p.key)?].beaten {
            return (elapsed < SHOW_WIN).then_some(win);
        }
        if p.result != "death" || self.gave_up || (!p.saw_loading && elapsed > SHOW_DEATH) {
            return None;
        }
        of(p, "death", 0)
    }

    /// Keeps the number of deaths on screen for the export.
    pub fn keep_total(&mut self) {
        let n = Some(self.total_deaths());
        let Some(i) = self.data.find(&self.character) else { return };
        if self.data.books[i].total != n {
            self.data.books[i].total = n;
            self.dirty = true;
        }
    }

    /// Keeps what the game says about the bosses of this character, and corrects the fights with it.
    /// `list` has the flag and the name of every boss.
    pub fn keep_record(&mut self, journey: i64, beaten: Vec<u32>, list: &[(u32, &str)]) {
        let Some(i) = self.data.find(&self.character) else { return };
        let first = self.record_of != self.character;
        self.record_of = self.character.clone();
        let old = self.data.books[i].record.as_ref().filter(|r| r.journey == journey);
        let new: Vec<u32> = match old {
            Some(r) => beaten.iter().filter(|f| !r.beaten.contains(f)).copied().collect(),
            None => vec![],
        };
        for flag in &new {
            self.marked(*flag, first);
        }
        // won while the counter was off, or before it used the flags
        let fighting = self.fight.as_ref().map(|f| f.key.clone()).unwrap_or_default();
        let wall = self.last_wall.unwrap_or(0);
        for j in 0..self.data.books[i].bosses.len() {
            let b = &self.data.books[i];
            let e = &b.bosses[j];
            if e.beaten || e.id == fighting || !e.id.starts_with(&format!("{journey}|")) {
                continue;
            }
            if !b.flag_of(&e.id, &e.label, list).is_some_and(|f| if first { beaten.contains(&f) } else { new.contains(&f) }) {
                continue;
            }
            let e = &mut self.data.books[i].bosses[j];
            e.beaten = true;
            e.sure = true;
            e.when = wall;
            self.dirty = true;
            let line = format!("win (marked by the game, no fight on): {}", e.label);
            self.log(line);
        }
        let r = Some(Record { journey, beaten });
        if self.data.books[i].record != r {
            self.data.books[i].record = r;
            self.dirty = true;
        }
    }

    /// The game has just marked a boss as defeated. That is certain, unlike health and runes.
    fn marked(&mut self, flag: u32, first: bool) {
        let Some(f) = &mut self.fight else { return };
        if !f.ids.iter().any(|id| fits(id, flag)) && (first || f.gone_at.is_some()) {
            return;
        }
        f.hp = 0.0;
        self.done = f.ids.clone();
        self.finish("win", "marked by the game", true);
    }

    /// A boss got its name from the game, which may run in another language than before.
    pub fn set_name(&mut self, key: &str, label: &str) {
        let Some(i) = self.data.find(&self.character) else { return };
        let Some(j) = self.data.books[i].find(key) else { return };
        let e = &mut self.data.books[i].bosses[j];
        if label.is_empty() || label == e.label || label.starts_with("Boss ") || e.label.contains(" & ") {
            return;
        }
        e.short = short_name(label);
        e.label = label.to_string();
        self.dirty = true;
    }

    /// Edits from the book (F7).
    pub fn adjust(&mut self, key: &str, died: i64, toggle: bool) {
        let Some(i) = self.data.find(&self.character) else { return };
        let Some(j) = self.data.books[i].find(key) else { return };
        let wall = self.last_wall.unwrap_or(0);
        let fighting_it = self.fight.as_ref().is_some_and(|f| f.key == key);
        let e = &mut self.data.books[i].bosses[j];
        let before = e.deaths;
        e.deaths = (before + died).max(0);
        let (after, label) = (e.deaths, e.label.clone());
        if toggle && !fighting_it {
            e.beaten = !e.beaten;
            e.sure = e.beaten;
            e.when = if e.beaten { wall } else { 0 };
            if self.prev.as_ref().is_some_and(|p| p.key == key) {
                self.prev = None;
            }
        }
        self.data.books[i].correction += after - before;
        let what = if toggle { " result".to_string() } else { format!(" deaths {after}") };
        self.log(format!("manual edit: {label}{what}"));
        self.dirty = true;
    }

    /// Once you turn away from the boss the card is gone until it attacks again.
    fn track_runback(&mut self, o: &Snapshot, at: i64) {
        let running_back =
            self.fight.is_none() && self.prev.as_ref().is_some_and(|p| p.result == "death" && p.saw_loading);
        if !running_back {
            self.gave_up = false;
            self.respawned_away = None;
            self.closest = None;
            self.closer_at = None;
            if o.pos.is_some() {
                self.last_pos = o.pos;
                self.pos_place = o.place.clone();
            }
            return;
        }
        if self.gave_up {
            return;
        }
        let mut closer_at = *self.closer_at.get_or_insert(at);
        let mut why = String::new();
        if let (Some(p), Some(d)) = (o.pos, self.death_pos) {
            if o.place == self.death_place {
                let away = (p.x - d.x).hypot(p.z - d.z);
                // the first readings after a respawn can still be the old position
                if self.respawned_away.is_none() || (away - self.last_away).abs() > 15.0 {
                    self.respawned_away = Some(away);
                    self.closest = Some(away);
                }
                self.last_away = away;
                if away < self.closest.unwrap_or(away) - 2.0 {
                    self.closest = Some(away);
                    self.closer_at = Some(at);
                    closer_at = at;
                }
                let best = self.closest.unwrap_or(away);
                if away > best + 25f64.max(self.respawned_away.unwrap_or(away) * 0.3) {
                    why = format!("walked away, {} m, closest was {} m", away as i64, best as i64);
                }
            }
        }
        if why.is_empty() && at - closer_at > IDLE_RUNBACK {
            why = "not going back".to_string();
        }
        if !why.is_empty() {
            self.gave_up = true;
            self.log(format!("card hidden: {why}"));
        }
    }

    fn remember(&mut self, result: &str) {
        let (save, key) = match self.fight.as_ref().or(self.prev.as_ref()) {
            Some(f) => (f.save.clone(), f.key.clone()),
            None => Default::default(),
        };
        self.data.last = LastFight { save, key, result: result.to_string(), when: self.last_wall.unwrap_or(0) };
    }

    /// Does this bar belong to the previous fight? (next phase, bar flicker, boss came back)
    fn continues(&self, w: &Fight, bars: &[BossBar], pre: &str, at: i64) -> bool {
        if w.save != self.character {
            return false;
        }
        let elapsed = at - w.gone_at.or(w.vanished_at).unwrap_or(w.at);
        let mut familiar = false;
        let mut foreign = false;
        let book = self.data.find(&w.save).map(|i| &self.data.books[i]);
        for q in bars {
            familiar |= w.ids.contains(&q.id);
            if let Some(b) = book.filter(|_| !w.key.is_empty()) {
                let a = b.lookup(&q.id);
                foreign |= !a.is_empty() && a != w.key;
                familiar |= a == w.key && q.id != w.key && w.hp == 0.0;
            }
        }
        if (foreign && !familiar) || w.saw_loading || w.left_at.is_some() {
            return false;
        }
        if pre != w.here && (map_part(pre) != map_part(&w.here) || elapsed > 30000) {
            return false;
        }
        if w.hp > 0.0 {
            return elapsed < LOST_BAR;
        }
        if w.sure || elapsed > PHASE_GAP || (w.runes && elapsed > REMATCH_GAP) {
            return false;
        }
        let full = bars.iter().all(|q| q.hp.unwrap_or(1.0) >= 0.97);
        let first = bars.iter().any(|q| w.ids.first() == Some(&q.id));
        !(first && full && (w.runes || elapsed > REMATCH_GAP))
    }

    /// Counter restarted in the middle of a fight.
    fn resume(&mut self, o: &Snapshot) {
        let last = &self.data.last;
        if self.fight.is_some()
            || self.prev.is_some()
            || self.saw_any_loading
            || (last.result != "fight" && last.result != "left")
            || last.save != self.character
            || (self.last_wall.unwrap_or(0) - last.when).abs() > PHASE_GAP
        {
            return;
        }
        let pre = format!("{}|{}|", o.journey, o.place);
        let (save, key) = (last.save.clone(), last.key.clone());
        let i = self.data.at(&save);
        let b = &self.data.books[i];
        let ids: Vec<String> = o
            .bars
            .iter()
            .filter(|p| !p.id.is_empty())
            .map(|p| format!("{pre}{}", p.id))
            .filter(|id| b.lookup(id) == key)
            .collect();
        if ids.is_empty() {
            return;
        }
        let e = self.entry(&save, &key);
        if e.beaten {
            return;
        }
        let label = e.label.clone();
        self.fight = Some(Fight { save, here: pre.clone(), pre, key, ids, ..Default::default() });
        self.remember("fight");
        self.log(format!("resuming fight: {label}"));
    }

    /// New character with an already used name: keep the old book as "name (n)".
    fn split_old_book(&mut self, z: &str, o: &Snapshot) {
        let Some(i) = self.data.find(z) else { return };
        let igt = o.igt.unwrap_or(-1);
        if !(0..=180000).contains(&igt) || self.data.books[i].igt < 600000 {
            return;
        }
        if let Some(free) = (1..1000).map(|n| format!("{z} ({n})")).find(|x| self.data.find(x).is_none()) {
            self.data.books[i].name = free;
        }
        if self.data.last.save == z {
            self.data.last = LastFight::default();
        }
        self.prev = None;
        self.dirty = true;
        self.log(format!("new character: {z}"));
    }

    /// Characters sharing a name are told apart by play time.
    fn pick_book(&mut self, name: &str, o: &Snapshot) -> String {
        let igt = o.igt.unwrap_or(0);
        if igt <= 0 {
            return name.to_string();
        }
        self.split_old_book(name, o);
        let mut best = name.to_string();
        let mut r = i64::MAX;
        if let Some(i) = self.data.find(name) {
            let known = self.data.books[i].igt;
            r = if known == 0 && igt > 600000 { 0 } else { (known - igt).abs() };
        }
        for n in 1..100 {
            let other = format!("{name} ({n})");
            let Some(k) = self.data.find(&other) else { break };
            let d = (self.data.books[k].igt - igt).abs();
            if d < r && d < 600000 {
                r = d;
                best = other;
            }
        }
        if best != name {
            self.log(format!("same name, different character: {best}"));
        }
        best
    }

    fn add_aliases(&mut self) {
        let Some(f) = &self.fight else { return };
        let i = self.data.at(&f.save);
        let b = &mut self.data.books[i];
        for id in &f.ids {
            if b.lookup(id).is_empty() {
                b.alias.push(Alias { from: id.clone(), to: f.key.clone() });
                self.dirty = true;
            }
        }
    }

    fn open_entry(&mut self) {
        let Some(f) = &self.fight else { return };
        if !f.key.is_empty() {
            return;
        }
        let (save, pre, ids, ms) = (f.save.clone(), f.pre.clone(), f.ids.clone(), f.ms);
        let (label, short) = join_sorted(&f.names);
        let wall = self.last_wall.unwrap_or(0);
        let i = self.data.at(&save);
        let b = &mut self.data.books[i];
        let last = &mut self.data.last;
        // saved before map tiles were part of the id
        for id in &ids {
            let Some(cut) = id.find('@') else { continue };
            if !b.lookup(id).is_empty() {
                continue;
            }
            let Some(j) = b.find(&id[..cut]) else { continue };
            b.bosses[j].id = id.clone();
            if last.key == id[..cut] {
                last.key = id.clone();
            }
        }
        let mut key = ids.iter().map(|id| b.lookup(id)).find(|k| !k.is_empty()).unwrap_or_default();
        // restarted during a phase transition
        if key.is_empty()
            && self.prev.is_none()
            && !self.saw_any_loading
            && last.save == save
            && (last.result == "fight" || (self.won_on_restart && last.result == "win"))
            && !last.key.is_empty()
            && (wall - last.when).abs() < PHASE_GAP
            && last.key.starts_with(&pre)
        {
            let j = b.at(&last.key);
            if !b.bosses[j].sure {
                key = last.key.clone();
            }
        }
        if key.is_empty() {
            key = ids[0].clone();
            b.bosses.push(Entry {
                id: key.clone(),
                label: label.clone(),
                short: short.clone(),
                first_seen: wall,
                ..Default::default()
            });
        }
        let j = b.at(&key);
        let e = &mut b.bosses[j];
        let partners = |s: &str| s.split(" & ").count();
        // game language changed
        if ids.contains(&key) && label != e.label && !label.starts_with("Boss ") && partners(&label) == partners(&e.label) {
            self.logs.push(format!("name: {} -> {label}", e.label));
            e.label = label;
            e.short = short;
        }
        if e.beaten {
            if !self.saw_any_loading
                && !e.sure
                && last.key == key
                && self.prev.is_none()
                && (wall - e.when).abs() < PHASE_GAP
            {
                self.logs.push(format!("boss is still alive, win reverted: {}", e.label));
            } else {
                e.earlier.push(PastWin { time: e.time, deaths: e.deaths, when: e.when });
                if e.earlier.len() > 500 {
                    e.earlier.remove(0);
                }
                e.time = 0;
                e.deaths = 0;
                self.logs.push(format!("rematch: {}", e.label));
            }
            e.beaten = false;
            e.sure = false;
            e.when = 0;
        }
        e.time += ms;
        let started = format!("fight: {} (attempt {})", e.label, e.deaths + 1);
        if let Some(f) = &mut self.fight {
            f.key = key;
        }
        self.add_aliases();
        self.dirty = true;
        self.remember("fight");
        self.log(started);
    }

    fn finish(&mut self, result: &'static str, reason: &str, sure: bool) {
        let Some(f) = &self.fight else { return };
        if f.key.is_empty() {
            if result == "left" && f.ms < MIN_FIGHT {
                self.fight = None;
                return;
            }
            self.open_entry();
        }
        self.remember(result);
        let Some(mut f) = self.fight.take() else { return };
        let wall = self.last_wall.unwrap_or(0);
        let e = self.entry(&f.save, &f.key);
        if result == "win" {
            e.beaten = true;
            e.when = wall;
            e.sure = sure;
            f.sure = sure;
        } else if result == "death" {
            e.deaths += 1;
        }
        let why = if reason.is_empty() { String::new() } else { format!(" ({reason})") };
        let hp = (f.hp * 100.0 + 0.5).floor() as i64;
        let line = format!("{result}{why}: {}, deaths {}, time {} s, boss hp {hp}%", e.label, e.deaths, e.time / 1000);
        f.result = result;
        f.at = self.clock;
        f.vanished_at = f.gone_at;
        self.prev = Some(f);
        self.dirty = true;
        self.log(line);
    }

    /// Some defeats are scripted: the game moves you on and never counts a death.
    fn abandon(&mut self) {
        let Some(f) = &mut self.fight else { return };
        // Grafted Scion
        let tutorial = f.here.contains("|m10_01|") && self.pre_now.contains("|m18_00|");
        let low = self
            .low_since
            .is_some_and(|since| self.clock - since < 30000 && f.gone_at.unwrap_or(self.clock) - since < 20000);
        if !tutorial && !low {
            self.finish("left", "", false);
            return;
        }
        f.gone_at = None;
        let loaded = f.saw_loading;
        self.low_since = None;
        self.log("scripted defeat".to_string());
        self.die();
        if let Some(p) = &mut self.prev {
            p.saw_loading = loaded;
        }
        self.dead = false;
        if self.game_deaths.is_some() {
            let i = self.data.at(&self.character);
            self.data.books[i].correction += 1;
        }
    }

    /// Books of older versions: the total can't be lower than the deaths that were seen.
    fn check_book(&mut self, game: i64) {
        let i = self.data.at(&self.character);
        let b = &mut self.data.books[i];
        if b.checked {
            return;
        }
        b.checked = true;
        self.dirty = true;
        let lost = b.deaths + b.correction.min(0) - (game + b.correction);
        if lost > 0 {
            b.correction += lost;
            self.log(format!("{lost} deaths restored that the game did not count"));
        }
    }

    fn die(&mut self) {
        self.death_pos = self.last_pos;
        self.death_place = self.pos_place.clone();
        let i = self.data.at(&self.character);
        self.data.books[i].deaths += 1;
        self.dirty = true;
        let at = self.clock;
        if let Some(f) = &self.fight {
            if f.gone_at.is_some_and(|gone| (f.hp > 0.0 || f.runes) && at - gone > LATE_DEATH) {
                self.finish(outcome(f.hp), "", true);
                self.prev = None;
            }
        }
        if self.fight.is_some() {
            self.finish("death", "", false);
            return;
        }
        let late = self.prev.as_mut().filter(|p| {
            p.save == self.character
                && p.result != "death"
                && !p.saw_loading
                && p.left_at.is_none()
                && at - p.vanished_at.unwrap_or(p.at) < LATE_DEATH
        });
        let Some(p) = late else {
            self.log("death outside a boss fight".to_string());
            return;
        };
        let (save, key, won) = (p.save.clone(), p.key.clone(), p.result == "win");
        if !won {
            p.result = "death";
            p.at = at;
        }
        let e = self.entry(&save, &key);
        e.deaths += 1;
        let label = e.label.clone();
        if !won {
            self.remember("death");
        }
        self.log(format!("death right after the fight: {label}"));
    }

    fn check_deaths(&mut self, o: &Snapshot, at: i64) {
        if let Some(z) = o.deaths.filter(|z| *z >= 0) {
            let known = self.game_deaths.unwrap_or(-1);
            if known < 0 || z < known || z - known > 5 {
                self.owed_deaths = 0;
                self.extra_deaths = 0;
                self.check_book(z);
            } else if z > known {
                let n = z - known;
                let c = n.min(self.owed_deaths);
                self.owed_deaths -= c;
                for _ in 0..n - c {
                    self.die();
                    self.extra_deaths += 1;
                    self.extra_at = at;
                }
            }
            self.game_deaths = Some(z);
        }
        let Some(hp) = o.hp.filter(|v| v.is_finite()) else { return };
        self.low_ticks = if hp < 0.005 { self.low_ticks + 1 } else { 0 };
        if self.low_ticks > 1 && self.fight.is_some() {
            self.low_since = Some(at);
            self.low_place = self.pre_now.clone();
        } else if hp > 0.02 && self.low_place == self.pre_now {
            self.low_since = None;
        }
        if hp > 0.0 {
            self.zero_since = None;
            self.dead = false;
            // back alive and the game did not count it, as in the Roundtable Hold
            if self.owed_deaths > 0 && self.loaded_since_death {
                let i = self.data.at(&self.character);
                self.data.books[i].correction += self.owed_deaths;
                self.dirty = true;
                self.log(format!("not counted by the game: {} deaths", self.owed_deaths));
                self.owed_deaths = 0;
            }
            return;
        }
        if self.zero_since.is_none() {
            self.zero_ticks = 0;
        }
        let since = *self.zero_since.get_or_insert(at);
        self.zero_ticks += 1;
        if self.zero_ticks < 3 || self.dead || at - since < DEATH_HOLD {
            return;
        }
        self.dead = true;
        let counted = self.extra_deaths > 0 && at - self.extra_at < LATE_DEATH;
        self.extra_deaths = 0;
        if counted {
            return;
        }
        self.die();
        if self.game_deaths.is_some() {
            self.owed_deaths += 1;
            self.loaded_since_death = false;
        }
    }

    fn on_missing(&mut self, o: &Snapshot, at: i64, dt: i64) {
        self.zero_since = None;
        let missing = *self.missing_since.get_or_insert(at);
        self.saw_any_loading |= o.loading;
        if let Some(f) = &mut self.fight {
            if f.gone_at.is_none() && f.hp <= 0.02 {
                f.hp = 0.0;
            }
            // loading does not count towards the limits
            f.gone_at = Some(f.gone_at.unwrap_or(at) + dt);
            let hp = f.hp;
            if o.loading {
                f.saw_loading = true;
                if hp > 0.0 {
                    self.finish("left", "loading", false);
                }
            } else if at - missing > 600000 {
                self.finish(outcome(hp), "no character", true);
            }
        }
        if o.loading {
            self.loaded_since_death = true;
            self.done.clear();
            // travelled somewhere else
            self.gave_up |= self.closer_at.is_some();
            if let Some(p) = &mut self.prev {
                p.saw_loading = true;
            }
        }
    }
}

/// Is this flag from the place in the key? 1043360800 is tile 43, 36 of the overworld, 30040800 is m30_04.
fn fits(key: &str, flag: u32) -> bool {
    let mut p = key.split('|').skip(1);
    let (Some(home), Some(id)) = (p.next(), p.next()) else { return false };
    if let Some((_, tile)) = id.split_once('@') {
        let b = u32::from_str_radix(tile, 16).unwrap_or(0);
        // big tiles are 2 or 4 small ones wide
        let (area, x, y, size) = (b >> 24, b >> 16 & 255, b >> 8 & 255, ((b & 255) % 10).min(2));
        let (fx, fy) = (flag / 1000000 % 100, flag / 10000 % 100);
        return flag / 1000000000 + 59 == area && ((fx, fy) == (x, y) || (fx >> size, fy >> size) == (x, y));
    }
    format!("m{:02}_{:02}", flag / 1000000, flag / 10000 % 100) == home
}

/// The number the game knows a boss by, 0 when the key has none.
pub fn boss_number(key: &str) -> i32 {
    let tail = key.rsplit('|').next().unwrap_or("");
    let digits = tail.find(|c: char| !c.is_ascii_digit()).unwrap_or(tail.len());
    tail[..digits].parse().unwrap_or(0)
}

/// The map part of "0|m11_00|", without the block number.
fn map_part(pre: &str) -> &str {
    &pre[..pre.find('_').unwrap_or(pre.len())]
}

fn join_sorted(names: &[String]) -> (String, String) {
    let mut all = names.to_vec();
    all.sort();
    all.dedup();
    let mut shorts: Vec<String> = vec![];
    for x in &all {
        let y = short_name(x);
        if !shorts.contains(&y) {
            shorts.push(y);
        }
    }
    (all.join(" & "), shorts.join(" & "))
}

#[cfg(test)]
#[test]
fn flags_belong_to_places() {
    for (key, flag, yes) in [
        ("0|m60|904500600@3c2b2400", 1043360800, true),
        ("0|m60|904500600@3c2b2400", 1042360800, false),
        ("0|m60|1@3c0d0902", 1252380800, true),
        ("0|m61|1@3d302c00", 2048440800, true),
        ("0|m61|1@3c302c00", 2048440800, false),
        ("0|m30_04|903400300", 30040800, true),
        ("0|m10_00|902130000", 10000850, true),
        ("0|m10_01|904690000", 10000850, false),
        ("?", 10000850, false),
    ] {
        assert_eq!(fits(key, flag), yes, "{key} {flag}");
    }
}
