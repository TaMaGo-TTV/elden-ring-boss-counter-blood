// Copyright (c) 2026 kolozmieczem
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// Modified 2027: ported from C++ (cpp/src/game_reader.hpp) to Rust. All code patterns are searched in
// one pass.

//! Reads game state (1.17.2). The game keeps running while we read, so nothing here can be trusted
//! without a check.

use crate::tracker::{BossBar, Position, Snapshot};
use crate::win;
use std::collections::{HashMap, HashSet};

// After a game update check these first.
const BOSS_BARS: u64 = 0x5BF0; // CSFeMan
const PLAYER: u64 = 0x1E508; // WorldChrMan
const CHR_SETS: u64 = 0x1DED8; // WorldChrMan
const SCREEN: u64 = 0x730; // CSMenuMan
const FLAG_GROUP: u32 = 1000; // flags per group, each group is 125 bytes

const CHUNK: u64 = 0x100000;

#[derive(Clone, Copy)]
struct Section {
    at: u64,
    size: u64,
    code: bool,
    write: bool,
}

struct SeenBoss {
    fmg: i32,
    sel: u32,
    block: u32,
    age: i32,
}

struct BarTrack {
    place: String,
    hp: i32,
    misses: i32,
    counts: bool,
}

#[derive(Default)]
pub struct Reader {
    handle: win::Handle,
    base: u64,
    // addresses of the static pointers
    game_data: u64,
    fe_man: u64,
    world: u64,
    menu: u64,
    messages: u64,
    flags: u64,
    sections: Vec<Section>,
    scanned: bool,
    world_sure: bool,
    menu_sure: bool,
    flags_sure: bool,
    /// Virtual table and the number of its class from `CLASSES`.
    vtables: HashMap<u64, usize>,
    place: String,
    /// Map tile the player is on, 0 until it is known.
    block: u32,
    names: HashMap<i32, String>,
    seen: Vec<SeenBoss>,
    tracks: std::collections::BTreeMap<u64, BarTrack>,
    can_resolve: bool,
    last_state: String,
    screen: i32,
    pub logs: Vec<String>,
}

fn u16_le(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

fn u32_le(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn i32_le(b: &[u8], at: usize) -> i32 {
    u32_le(b, at) as i32
}

fn u64_le(b: &[u8], at: usize) -> u64 {
    u64::from(u32_le(b, at)) | u64::from(u32_le(b, at + 4)) << 32
}

fn utf16(b: &[u8]) -> String {
    let w: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    win::narrow(&w)
}

fn is_pointer(p: u64) -> bool {
    (0x10000..0x7FFF_FFFF_0000).contains(&p) && p & 7 == 0
}

fn valid_block(b: u32) -> bool {
    (10..100).contains(&(b >> 24)) && (b >> 16 & 255) < 100
}

fn home_of(block: u32) -> String {
    let (a, b) = (block >> 24, block >> 16 & 255);
    match a {
        _ if !valid_block(block) => String::new(),
        50..90 => format!("m{a}"),
        _ => format!("m{a:02}_{b:02}"),
    }
}

fn area_of(block: u32) -> String {
    format!("m{:02}", block >> 24)
}

fn overworld(block: u32) -> bool {
    matches!(block >> 24, 60 | 61)
}

/// On the same map, in the overworld at most three tiles away.
fn close_by(a: u32, b: u32) -> bool {
    if !overworld(a) || !overworld(b) {
        return home_of(a) == home_of(b);
    }
    // big tiles are 2 or 4 small ones wide
    let small = |block: u32| {
        let size = ((block & 255) % 10).min(2);
        [block >> 16 & 255, block >> 8 & 255].map(|n| (n << size) + (1 << size) / 2)
    };
    let (p, q) = (small(a), small(b));
    a >> 24 == b >> 24 && p[0].abs_diff(q[0]) <= 3 && p[1].abs_diff(q[1]) <= 3
}

/// Overworld bosses repeat, so the map tile is part of the id.
fn ident(fmg: i32, block: u32) -> String {
    if overworld(block) { format!("{fmg}@{block:08x}") } else { fmg.to_string() }
}

/// Code that loads a static pointer: `head`, the distance to the pointer in 4 bytes, `after`.
struct Pattern {
    head: &'static [u8],
    after: &'static [u8],
}

const PATTERNS: [Pattern; 6] = [
    Pattern { head: b"\x48\x8B\x05", after: b"\x48\x85\xC0\x74\x05\x48\x8B\x40\x58\xC3\xC3" }, // GameDataMan
    Pattern { head: b"\x48\x8B\x05", after: b"\x48\x8D\x4D\xC0\x41\xB8\x10\x00\x00\x00\x48\x8B\x10\x48\x83\xC2\x1C" }, // also GameDataMan
    Pattern { head: b"\x48\x8B\x05", after: b"\x48\x85\xC0\x74\x0F\x48\x39\x88" }, // WorldChrMan
    Pattern { head: b"\x48\x8B\x3D", after: b"\x44\x0F\xB6\x30\x48\x85\xFF\x75" }, // MsgRepository
    Pattern { head: b"\x48\x8B\x0D", after: b"\x48\x8B\x53\x08\x48\x8B\x92\xD8\x00\x00\x00\x48\x83\xC4\x20\x5B" }, // CSMenuMan
    Pattern { head: b"\x44\x89\x7C\x24\x28\x4C\x8B\x25", after: b"\x4D\x85\xE4" }, // CSEventFlagMan
];

/// Run-time type names and our number for them. The flag manager starts with its flag memory.
const CLASSES: [(&[u8], usize); 6] = [
    (b".?AVCSFeManImp@CS@@\0", 0),
    (b".?AVWorldChrManImp@CS@@\0", 1),
    (b".?AVCSMenuManImp@CS@@\0", 2),
    (b".?AVGameDataMan@CS@@\0", 3),
    (b".?AVCSFD4VirtualMemoryFlag@CS@@\0", 4),
    (b".?AVCSEventFlagMan@CS@@\0", 4),
];

impl Reader {
    pub fn new(handle: win::Handle, base: u64) -> Reader {
        Reader { handle, base, ..Default::default() }
    }

    pub fn ready(&self) -> bool {
        self.game_data != 0 && self.fe_man != 0
    }

    /// Every address is confirmed, there is no need to search again.
    pub fn settled(&self) -> bool {
        self.ready() && self.world_sure && self.menu_sure && self.flags_sure
    }

    pub fn report(&self) -> String {
        format!(
            "GameDataMan {:x}, CSFeMan {:x}, WorldChrMan {:x}, CSMenuMan {:x}, MsgRepository {:x}, CSEventFlagMan {:x}",
            self.game_data, self.fe_man, self.world, self.menu, self.messages, self.flags
        )
    }

    // plain reads

    fn fill(&self, at: u64, buf: &mut [u8]) -> bool {
        at != 0 && win::read_memory(self.handle, at, buf)
    }

    fn get<const N: usize>(&self, at: u64) -> Option<[u8; N]> {
        let mut b = [0; N];
        self.fill(at, &mut b).then_some(b)
    }

    fn u32(&self, at: u64) -> Option<u32> {
        self.get(at).map(u32::from_le_bytes)
    }

    fn i32(&self, at: u64) -> Option<i32> {
        self.get(at).map(i32::from_le_bytes)
    }

    fn u64(&self, at: u64) -> Option<u64> {
        self.get(at).map(u64::from_le_bytes)
    }

    /// The pointer stored at `at`.
    fn ptr(&self, at: u64) -> Option<u64> {
        self.u64(at).filter(|p| is_pointer(*p))
    }

    // finding the addresses

    fn read_headers(&mut self) -> bool {
        let Some(h) = self.get::<0x1000>(self.base) else { return false };
        let pe = u32_le(&h, 0x3C) as usize;
        if !h.starts_with(b"MZ") || pe > 0x800 || !h[pe..].starts_with(b"PE\0\0") {
            return false;
        }
        let first = pe + 24 + u16_le(&h, pe + 20) as usize;
        for s in h.get(first..).unwrap_or(&[]).chunks_exact(40).take(u16_le(&h, pe + 6) as usize) {
            let (size, at, flags) = (u32_le(s, 8), u32_le(s, 12), u32_le(s, 36));
            if size > 0 && size < 0x2000_0000 {
                self.sections.push(Section {
                    at: self.base + u64::from(at),
                    size: u64::from(size),
                    code: flags & 0x2000_0000 != 0,
                    write: flags & 0x8000_0000 != 0,
                });
            }
        }
        !self.sections.is_empty()
    }

    /// Calls `f` with the address and the bytes of each part of the chosen sections. The parts overlap
    /// by `extra` bytes. Pages that cannot be read are zero.
    fn each_part(&self, which: fn(&Section) -> bool, extra: u64, mut f: impl FnMut(u64, &[u8])) {
        let mut b = vec![];
        for s in self.sections.iter().filter(|s| which(s)) {
            for from in (0..s.size).step_by(CHUNK as usize) {
                let at = s.at + from;
                b.resize((CHUNK + extra).min(s.size - from) as usize, 0);
                if !self.fill(at, &mut b) {
                    for (i, page) in b.chunks_mut(4096).enumerate() {
                        if !self.fill(at + 4096 * i as u64, page) {
                            page.fill(0);
                        }
                    }
                }
                f(at, &b);
            }
        }
    }

    fn scan_code(&mut self) {
        // every match is a vote for an address
        let mut votes: [HashMap<u64, u32>; 6] = Default::default();
        self.each_part(|s| s.code, 32, |at, b| {
            for i in 0..b.len().min(CHUNK as usize) {
                if b[i] != 0x48 && b[i] != 0x44 {
                    continue;
                }
                for (p, votes) in PATTERNS.iter().zip(&mut votes) {
                    let end = i + p.head.len() + 4;
                    if b[i..].starts_with(p.head) && b.get(end..).is_some_and(|b| b.starts_with(p.after)) {
                        let target = (at + end as u64).wrapping_add_signed(i64::from(i32_le(b, end - 4)));
                        if self.sections.iter().any(|q| !q.code && (q.at..q.at + q.size).contains(&target)) {
                            *votes.entry(target).or_default() += 1;
                        }
                    }
                }
            }
        });
        // most votes, the lowest address on a tie
        let [data, data2, world, messages, menu, flags] =
            votes.map(|v| v.into_iter().max_by_key(|(at, n)| (*n, std::cmp::Reverse(*at))).map_or(0, |x| x.0));
        self.game_data = if data != 0 { data } else { data2 };
        self.world = world;
        self.messages = messages;
        self.menu = menu;
        self.flags = flags;
    }

    /// Finds the virtual tables of the classes by their run-time type names.
    fn find_vtables(&mut self) {
        let base = self.base;
        let mut types = HashMap::new();
        self.each_part(|s| !s.code, 64, |at, b| {
            for i in 0..b.len().min(CHUNK as usize) {
                if b[i] == b'.' && b[i..].starts_with(b".?AV") {
                    if let Some(c) = CLASSES.iter().find(|c| b[i..].starts_with(c.0)) {
                        types.insert((at + i as u64).wrapping_sub(base + 16) as u32, c.1);
                    }
                }
            }
        });
        if types.is_empty() {
            return;
        }
        let mut locators = HashMap::new();
        self.each_part(|s| !s.code, 64, |at, b| {
            for (i, q) in b.windows(24).step_by(4).enumerate().take(CHUNK as usize / 4) {
                let here = at + 4 * i as u64;
                if q[0] == 1 && u64_le(q, 0) == 1 && u32_le(q, 20) == here.wrapping_sub(base) as u32 {
                    if let Some(c) = types.get(&u32_le(q, 12)) {
                        locators.insert(here, *c);
                    }
                }
            }
        });
        let mut found = HashMap::new();
        self.each_part(|s| !s.code, 0, |at, b| {
            for (i, q) in b.chunks_exact(8).enumerate() {
                if let Some(c) = locators.get(&u64_le(q, 0)) {
                    found.insert(at + 8 * i as u64 + 8, *c);
                }
            }
        });
        self.vtables = found;
    }

    /// Looks for pointers to the objects themselves, works once they exist.
    fn scan_objects(&mut self) {
        if self.vtables.is_empty() {
            self.find_vtables();
        }
        if self.vtables.is_empty() {
            return;
        }
        let class_of = |object: u64| self.u64(object).and_then(|v| self.vtables.get(&v)).copied();
        let confirmed = |at: u64, class| self.ptr(at).and_then(class_of) == Some(class);
        let mut sure = [
            self.fe_man != 0,
            self.world_sure || confirmed(self.world, 1),
            self.menu_sure || confirmed(self.menu, 2),
            self.game_data != 0,
            self.flags_sure || confirmed(self.flags, 4),
        ];
        let mut at = [self.fe_man, self.world, self.menu, self.game_data, self.flags];
        self.each_part(|s| s.write && !s.code, 0, |from, b| {
            if sure == [true; 5] {
                return;
            }
            for (i, q) in b.chunks_exact(8).enumerate() {
                let q = u64_le(q, 0);
                if !is_pointer(q) || (self.base..self.base + 0x1000_0000).contains(&q) {
                    continue;
                }
                if let Some(c) = class_of(q).filter(|c| !sure[*c]) {
                    at[c] = from + 8 * i as u64;
                    sure[c] = true;
                }
            }
        });
        [self.fe_man, self.world, self.menu, self.game_data, self.flags] = at;
        self.world_sure = sure[1];
        self.menu_sure = sure[2];
        self.flags_sure = sure[4];
    }

    pub fn locate(&mut self) -> bool {
        if self.sections.is_empty() && !self.read_headers() {
            return false;
        }
        if !self.scanned {
            self.scanned = true;
            self.scan_code();
        }
        if self.fe_man == 0 || !self.world_sure || !self.menu_sure || !self.flags_sure {
            self.scan_objects();
        }
        self.ready()
    }

    // reading the state

    /// Current and full health.
    fn health(&self, chr: u64) -> Option<(i32, i32)> {
        let d = self.ptr(self.ptr(chr + 0x190)?)?;
        let b = self.get::<8>(d + 0x138)?;
        let (hp, max) = (i32_le(&b, 0), i32_le(&b, 4));
        (max > 0 && max < 100000000 && hp >= 0 && i64::from(hp) <= i64::from(max) * 2).then_some((hp, max))
    }

    fn chr_in(&self, world: u64, k: u32, sel: u32, block: u32) -> Option<u64> {
        if k >= 196 {
            return None;
        }
        let set = self.ptr(world + CHR_SETS + 8 * u64::from(k))?;
        let i = sel & 0xFFFFF;
        let capacity = self.u32(set + 0x10)?;
        if i >= capacity || capacity > 100000 {
            return None;
        }
        let c = self.ptr(self.ptr(set + 0x18)? + 0x10 * u64::from(i))?;
        (self.u64(c + 8)? == handle_of(sel, block)).then_some(c)
    }

    fn find_chr(&self, sel: u32, block: u32) -> Option<u64> {
        let world = self.ptr(self.world)?;
        self.chr_in(world, sel >> 20 & 0xFF, sel, block)
            .or_else(|| (0..196).find_map(|k| self.chr_in(world, k, sel, block)))
    }

    /// What is in the place where a character should be, for the log.
    fn slot(&self, sel: u32) -> String {
        let (k, i) = (sel >> 20 & 0xFF, u64::from(sel & 0xFFFFF));
        let found = || {
            let set = self.ptr(self.ptr(self.world)? + CHR_SETS + 8 * u64::from(k))?;
            let capacity = self.u32(set + 0x10)?;
            let c = self.ptr(self.ptr(set + 0x18)? + 0x10 * i).and_then(|c| self.u64(c + 8));
            Some(format!("set {k} of {capacity}, there {:016x}", c.unwrap_or(0)))
        };
        found().unwrap_or_else(|| format!("no set {k}"))
    }

    /// The bytes of a group of flags. A group the game does not have yet is all zero, `None` when reading
    /// failed.
    fn flag_group(&self, blocks: u64, tree: u64, group: u32) -> Option<[u8; 125]> {
        let mut at = self.ptr(tree + 8)?;
        for _ in 0..64 {
            let node = self.get::<0x38>(at)?;
            if node[0x19] != 0 {
                return Some([0; 125]);
            }
            let next = match u32_le(&node, 0x20).cmp(&group) {
                std::cmp::Ordering::Less => u64_le(&node, 0x10),
                std::cmp::Ordering::Greater => u64_le(&node, 0),
                std::cmp::Ordering::Equal => {
                    return match u32_le(&node, 0x28) {
                        1 => self.get(blocks + 125 * u64::from(u32_le(&node, 0x30))),
                        2 => self.get(u64_le(&node, 0x30)),
                        _ => Some([0; 125]),
                    };
                }
            };
            at = Some(next).filter(|p| is_pointer(*p))?;
        }
        None
    }

    /// Which of these event flags are set, `None` while that cannot be read.
    pub fn flags_set(&self, flags: &[u32]) -> Option<HashSet<u32>> {
        let m = self.get::<0x40>(self.ptr(self.flags)?)?;
        if (u32_le(&m, 0x1C), u32_le(&m, 0x20)) != (FLAG_GROUP, FLAG_GROUP / 8) {
            return None;
        }
        let (blocks, tree) = (u64_le(&m, 0x28), u64_le(&m, 0x38));
        let mut groups = HashMap::new();
        let mut set = HashSet::new();
        for f in flags {
            let (group, bit) = (f / FLAG_GROUP, f % FLAG_GROUP);
            if !groups.contains_key(&group) {
                groups.insert(group, self.flag_group(blocks, tree, group)?);
            }
            if groups[&group][bit as usize / 8] >> (7 - bit % 8) & 1 == 1 {
                set.insert(*f);
            }
        }
        Some(set)
    }

    /// Looks an id up in one of the game's text tables.
    fn text(&self, f: u64, id: i32) -> Option<String> {
        let n = self.i32(f + 0xC).filter(|n| (1..=200000).contains(n))?;
        let offsets = self.ptr(f + 0x18)?;
        let (mut lo, mut hi) = (0, n - 1);
        while lo <= hi {
            let mid = (lo + hi) / 2;
            let g = self.get::<16>(f + 0x28 + 16 * mid as u64)?;
            let (index, first, last) = (i32_le(&g, 0), i32_le(&g, 4), i32_le(&g, 8));
            if id < first {
                hi = mid - 1;
                continue;
            }
            if id > last {
                lo = mid + 1;
                continue;
            }
            if index < 0 {
                return None;
            }
            let slot = (i64::from(index) + i64::from(id) - i64::from(first)) as u64;
            let o = self.u64(offsets + 8 * slot).filter(|o| *o != 0 && *o <= 0x1000_0000)?;
            if let Some(t) = self.get::<254>(f + o) {
                return Some(utf16(&t));
            }
            // close to the end of the readable memory
            let mut t = vec![];
            for i in 0..127 {
                let c = self.get::<2>(f + o + 2 * i)?;
                if c == [0, 0] {
                    break;
                }
                t.extend(c);
            }
            return Some(utf16(&t));
        }
        None
    }

    /// "Boss <id>" when the game has no text for it.
    pub fn name_of(&mut self, id: i32) -> String {
        if let Some(n) = self.names.get(&id) {
            return n.clone();
        }
        let find = || {
            let table = self.ptr(self.ptr(self.ptr(self.messages)? + 8)?)?;
            [428, 328, 119, 18].iter().find_map(|i| self.text(self.ptr(table + 8 * i)?, id).filter(|w| !w.is_empty()))
        };
        match find() {
            Some(w) if !w.starts_with('?') && w != "[ERROR]" => {
                if self.names.len() > 5000 {
                    self.names.clear();
                }
                self.names.insert(id, w.clone());
                w
            }
            _ => format!("Boss {id}"),
        }
    }

    fn bars(&mut self, o: &mut Snapshot) {
        let Some(b) = self.ptr(self.fe_man).and_then(|f| self.get::<0x60>(f + BOSS_BARS)) else { return };
        let bars: Vec<(i32, u32, u32)> =
            b.chunks_exact(32).map(|x| (i32_le(x, 0), u32_le(x, 8), u32_le(x, 12))).filter(|x| x.0 > 0).collect();
        self.tracks.retain(|id, _| bars.iter().any(|x| handle_of(x.1, x.2) == *id));
        let here: String = self.place.chars().take(3).collect();
        for (fmg, sel, block) in bars {
            if sel == u32::MAX || sel == 0 {
                continue;
            }
            let id = ident(fmg, block);
            let label = self.name_of(fmg);
            let health = self.find_chr(sel, block).and_then(|c| self.health(c));
            let hp = health.map(|(hp, max)| (f64::from(hp) / f64::from(max)).min(1.0));
            self.can_resolve |= health.is_some();
            if health.is_none() && label.starts_with("Boss ") {
                continue;
            }
            // the game can leave a bar behind after moving you elsewhere (Grafted Scion), ignore it until
            // that boss takes damage
            let own = here.is_empty() || area_of(block) == here;
            let key = handle_of(sel, block);
            let fresh = !self.tracks.contains_key(&key);
            let mut lost = None;
            let t = self.tracks.entry(key).or_insert(BarTrack { place: here.clone(), hp: -1, misses: 0, counts: false });
            if fresh || t.place != here {
                t.place = here.clone();
                t.counts = own || (fresh && !self.can_resolve);
                t.hp = -1;
            }
            if let Some((hp, _)) = health {
                t.misses = 0;
                t.counts |= own || (t.hp >= 0 && hp < t.hp);
                t.hp = hp;
            } else if self.can_resolve {
                t.misses += 1;
                // in the overworld the character of a bar can't always be found, the fight goes on anyway
                let fighting = own && t.hp != 0 && (self.block == 0 || close_by(block, self.block));
                t.counts = fighting || (t.counts && t.misses <= 15);
                if t.misses == 16 {
                    lost = Some((id.clone(), sel, block));
                }
            }
            let counts = t.counts;
            if let Some((id, sel, block)) = lost {
                let s = format!("no character for bar {id}: {sel:08x} {block:08x}, player on {:08x}, {}", self.block, self.slot(sel));
                self.logs.push(s);
            }
            if !counts {
                continue;
            }
            match o.bars.iter_mut().find(|q| q.id == id) {
                // two of a kind: one that is defeated says nothing about the other
                Some(q) => {
                    q.hp = match (q.hp, hp) {
                        (Some(a), Some(b)) => Some(a.max(b)),
                        (a, b) => a.or(b).filter(|v| *v > 0.0),
                    };
                }
                None => o.bars.push(BossBar { id, label, hp, home: home_of(block) }),
            }
            let room = self.seen.len() < 16;
            match self.seen.iter_mut().find(|w| w.sel == sel && w.block == block) {
                Some(w) => {
                    w.fmg = fmg;
                    w.age = 0;
                }
                None if room => self.seen.push(SeenBoss { fmg, sel, block, age: 0 }),
                None => {}
            }
        }
        // the bar may vanish on the killing blow, so keep an eye on the character for 3 s
        for i in 0..self.seen.len() {
            let SeenBoss { fmg, sel, block, .. } = self.seen[i];
            let id = ident(fmg, block);
            if !o.bars.iter().any(|q| q.id == id) {
                let health = self.find_chr(sel, block).and_then(|c| self.health(c));
                if health.is_some_and(|h| h.0 == 0) {
                    let label = self.name_of(fmg);
                    o.bars.push(BossBar { id, label, hp: Some(0.0), home: home_of(block) });
                }
            }
            self.seen[i].age += 1;
        }
        self.seen.retain(|w| w.age <= 30);
    }

    fn poll_raw(&mut self) -> Snapshot {
        let mut o = Snapshot::default();
        let Some(g) = self.ptr(self.game_data) else { return o };
        let me = self.ptr(g + 8);
        let player = self.ptr(self.world).and_then(|w| self.ptr(w + PLAYER));
        let menu = if self.menu != 0 { self.ptr(self.menu) } else { None };
        self.screen = menu.and_then(|m| self.i32(m + SCREEN)).filter(|s| (0..=0xFFFF).contains(s)).unwrap_or(-1);
        o.loading = self.screen == 1;
        let in_menu = self.screen >= 0 && self.screen & 256 != 0;
        o.igt = self.u32(g + 0xA0).filter(|t| *t > 0).map(i64::from);
        let Some(me) = me else { return o };
        o.ok = !in_menu && if self.world != 0 { player.is_some() } else { o.igt.is_some() };
        if !o.ok || o.loading {
            self.seen.clear();
        }
        if !o.ok {
            o.loading |= self.screen < 0 && self.world != 0;
            return o;
        }
        o.deaths = self.u32(g + 0x94).filter(|n| *n < 1000000).map(i64::from);
        o.journey = self.i32(g + 0x120).filter(|n| (0..1000).contains(n)).map_or(0, i64::from);
        o.runes = self.u32(me + 0x70).map(i64::from);
        o.save = self.get::<32>(me + 0x9C).map(|b| utf16(&b)).unwrap_or_default();
        let part = |hp: i32, max: i32| f64::from(hp) / f64::from(max);
        o.hp = player.and_then(|p| self.health(p)).map(|(hp, max)| part(hp, max)).or_else(|| {
            let (hp, max) = (self.i32(me + 0x10)?, self.i32(me + 0x14)?);
            (max > 0 && hp >= 0 && i64::from(hp) <= i64::from(max) * 4).then(|| part(hp, max))
        });
        let block = player.and_then(|p| {
            let block = |at| self.u32(at).filter(|b| valid_block(*b));
            Some((p, block(p + 0x6D0).or_else(|| block(p + 0x30))?))
        });
        if let Some((_, b)) = block {
            self.block = b;
            self.place = home_of(b);
        }
        o.place = self.place.clone();
        if let Some((b, p)) = block.and_then(|(p, b)| Some((b, self.get::<12>(p + 0x6D4)?))) {
            let mut x = f64::from(f32::from_bits(u32_le(&p, 0)));
            let mut z = f64::from(f32::from_bits(u32_le(&p, 8)));
            if (x + z).is_finite() && x.abs() + z.abs() < 20000.0 {
                // overworld tiles are 256 m wide
                if overworld(b) {
                    x += 256.0 * f64::from(b >> 16 & 255);
                    z += 256.0 * f64::from(b >> 8 & 255);
                }
                o.pos = Some(Position { x, z });
            }
        }
        self.bars(&mut o);
        o
    }

    pub fn poll(&mut self) -> Snapshot {
        let o = self.poll_raw();
        let hp = match o.hp {
            None => "?",
            Some(v) if v <= 0.0 => "0",
            Some(v) if v < 0.01 => "low",
            Some(_) => "ok",
        };
        let who = if o.ok { "" } else { " no character" };
        let mut s = format!("screen {}{who} {}, hp {hp}, deaths {}", self.screen, o.place, o.deaths.unwrap_or(-1));
        for p in &o.bars {
            s += &format!(", bar {}", p.id);
            s += match p.hp {
                None => " ?",
                Some(v) if v <= 0.0 => " zero",
                Some(_) => "",
            };
        }
        for (id, _) in self.tracks.iter().filter(|t| !t.1.counts) {
            s += &format!(", stale bar from {}", area_of((id >> 32) as u32));
        }
        if s != self.last_state {
            self.logs.push(format!("state: {s}"));
            self.last_state = s;
        }
        o
    }
}

fn handle_of(sel: u32, block: u32) -> u64 {
    u64::from(sel) | u64::from(block) << 32
}
