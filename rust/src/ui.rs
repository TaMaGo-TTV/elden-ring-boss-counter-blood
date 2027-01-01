// Copyright (c) 2026 kolozmieczem
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// Modified 2027: ported from C++ (cpp/src/ui.hpp) to Rust. Shapes are drawn in memory, only text uses
// GDI+. The picture is as small as its content. German texts.

//! Overlay drawing. Coordinates are for 1080p and get scaled.

use crate::bosses::Checklist;
use crate::gdiplus::{Fonts, Painter};
use crate::tracker::{Book, Card, Tracker};

const CREAM: u32 = 0xFFE9E0CB;
const MUTED: u32 = 0xFFADA38E;
const GOLD: u32 = 0xFFD6B470;
const BLOOD_RED: u32 = 0xFFB03026;
const RULE: u32 = 0xD2B09258;
const MISSING: u32 = 0xFFCD6A58;

pub fn time_text(ms: i64, long: bool) -> String {
    let s = ms / 1000;
    if s >= 3600 || long {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

pub fn deaths_text(n: i64) -> String {
    if n == 1 { "1 Tod".to_string() } else { format!("{n} Tode") }
}

#[derive(Default)]
pub struct Look {
    pub book: bool,
    /// The list shows every boss of the game instead of the own fights.
    pub all: bool,
    /// Chosen region in that list.
    pub region: usize,
    pub journey: i64,
    pub selected: String,
    pub message: String,
    pub igt: i64,
    pub in_game: bool,
    pub has_character: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Align {
    Left,
    Center,
    Right,
}

struct Run {
    text: String,
    x: f64,
    y: f64,
    size: f64,
    color: u32,
}

/// A picture with premultiplied alpha. `left`: where it sits in the game window, in pixels.
pub struct Canvas<'a> {
    pub left: usize,
    pub w: usize,
    pub h: usize,
    px: Vec<u32>,
    k: f64,
    fonts: &'a Fonts,
    runs: Vec<Run>,
}

/// `color` with the strength `a` (0 to 255) over `under`.
fn over(under: u32, color: u32, a: u32) -> u32 {
    let mix = |shift: u32| ((color >> shift & 255) * a + (under >> shift & 255) * (255 - a) + 127) / 255;
    let alpha = a + ((under >> 24) * (255 - a) + 127) / 255;
    alpha << 24 | mix(16) << 16 | mix(8) << 8 | mix(0)
}

/// Strength at `v` (0 to 1) of a gradient given as position and strength pairs.
fn gradient(stops: &[(f64, f64)], v: f64) -> f64 {
    for s in stops.windows(2) {
        let ((a, from), (b, to)) = (s[0], s[1]);
        if v <= b {
            return if b > a { from + (to - from) * (v - a) / (b - a) } else { to };
        }
    }
    stops.last().map_or(0.0, |s| s.1)
}

fn round(v: f64) -> i64 {
    (v + 0.5).floor() as i64
}

impl Canvas<'_> {
    /// Draws the picture into `bits`, which has the same size.
    pub fn render(&self, bits: &mut [u32]) {
        bits.copy_from_slice(&self.px);
        let Some(mut p) = Painter::new(self.fonts, bits, self.w) else { return };
        for r in &self.runs {
            p.text(&r.text, r.x * self.k - self.left as f64, r.y * self.k, r.size * self.k, r.color, self.k);
        }
    }

    /// Width in design units.
    fn width(&self, s: &str, size: f64) -> f64 {
        self.fonts.width(s, size * self.k) / self.k
    }

    fn ellipsize(&self, s: &str, size: f64, room: f64) -> String {
        if self.width(s, size) <= room {
            return s.to_string();
        }
        s.char_indices()
            .rev()
            .map(|(n, _)| format!("{}…", s[..n].trim()))
            .find(|t| self.width(t, size) <= room)
            .unwrap_or_else(|| "…".to_string())
    }

    /// A box whose strength is `alpha` times the gradient across times the strength of each row.
    fn glow(&mut self, x: f64, y: f64, s: f64, color: u32, alpha: f64, stops: &[(f64, f64)], rows: &[f64]) {
        let x0 = round(x * self.k) - self.left as i64;
        let y0 = round(y * self.k);
        let n = round(s * self.k).max(1);
        let across: Vec<f64> = (0..n).map(|i| gradient(stops, (i as f64 + 0.5) / n as f64) * alpha).collect();
        for (i, row) in rows.iter().enumerate() {
            let Some(py) = usize::try_from(y0 + i as i64).ok().filter(|y| *y < self.h) else { continue };
            for (j, strength) in across.iter().enumerate() {
                let Some(px) = usize::try_from(x0 + j as i64).ok().filter(|x| *x < self.w) else { continue };
                let at = &mut self.px[py * self.w + px];
                *at = over(*at, color, ((strength * row + 0.5) as u32).min(255));
            }
        }
    }

    fn shade(&mut self, x: f64, y: f64, s: f64, h: f64, alpha: f64) {
        let n = (h * self.k) as usize;
        let rows: Vec<f64> = (0..n)
            .map(|i| {
                let v = (i as f64 + 0.5) / n as f64;
                let w = (v.min(1.0 - v) * 2.7).min(1.0);
                w * w * (3.0 - 2.0 * w)
            })
            .collect();
        self.glow(x, y, s, 0x060504, alpha, &[(0.0, 0.0), (0.25, 0.55), (0.58, 1.0), (0.8, 1.0), (1.0, 0.0)], &rows);
    }

    fn rule(&mut self, x: f64, y: f64, s: f64, h: f64, color: u32, peak: f64) {
        let n = round(h * self.k).max(1) as usize;
        let stops = [(0.0, 0.0), ((peak - 0.12).max(0.02), 1.0), ((peak + 0.12).min(0.98), 1.0), (1.0, 0.0)];
        self.glow(x, y, s, color, f64::from(color >> 24), &stops, &vec![1.0; n]);
    }

    fn write(&mut self, s: &str, x: f64, y: f64, size: f64, color: u32, align: Align) {
        let x = match align {
            Align::Left => x,
            Align::Center => x - self.width(s, size) / 2.0,
            Align::Right => x - self.width(s, size),
        };
        self.runs.push(Run { text: s.to_string(), x, y, size, color });
    }

    /// Dims the game and draws a dark panel with soft edges.
    fn panel(&mut self, x: f64, y: f64, s: f64, h: f64) {
        let mut steps = vec![over(0, 0, 120)];
        for i in 0..26 {
            steps.push(over(steps[i], 0x090807, if i == 25 { 170 } else { 7 }));
        }
        let outside = |p: f64, from: f64, len: f64| (from - p).max(p - from - len).max(0.0);
        let k = self.k;
        let across: Vec<f64> = (0..self.w).map(|i| outside((i as f64 + 0.5) / k, x, s)).collect();
        for (j, line) in self.px.chunks_exact_mut(self.w).enumerate() {
            let down = outside((j as f64 + 0.5) / k, y, h) / 0.6;
            for (p, side) in line.iter_mut().zip(&across) {
                let far = side.max(down);
                *p = steps[((27.0 - far / 2.2).max(0.0) as usize).min(26)];
            }
        }
    }

    fn card(&mut self, d: &Card, small: bool, right: f64, y: f64) {
        let s = 300.0;
        let x = right - s;
        let (died, won) = (d.state == "death", d.state == "win");
        if small {
            let color = if died { 0xFFD67462 } else if won { GOLD } else { CREAM };
            self.shade(x, y - 6.0, s, 34.0, 150.0);
            let text = format!("{}   ·   {}", time_text(d.time, false), deaths_text(d.deaths));
            self.write(&text, right - 34.0, y, 17.0, color, Align::Right);
            return;
        }
        self.shade(x - 40.0, y - 20.0, s + 62.0, 118.0, 178.0);
        let mut size = 25.0;
        while size > 18.0 && self.width(&d.short, size) > s - 40.0 {
            size -= 1.0;
        }
        let name = self.ellipsize(&d.short, size, s - 40.0);
        let color = if won { GOLD } else { CREAM };
        self.write(&name, right - 34.0, y + (25.0 - size) * 0.6, size, color, Align::Right);
        let accent = if died { BLOOD_RED } else if won { GOLD } else { RULE };
        self.rule(x - 20.0, y + 35.0, s + 14.0, if died || won { 1.6 } else { 1.0 }, accent, 0.8);
        let time = time_text(d.time, false);
        self.write(&time, right - 34.0, y + 43.0, 21.0, if died { MUTED } else { CREAM }, Align::Right);
        let gap = (self.width(&time, 21.0) + 18.0).max(76.0);
        let won = if won { "besiegt,  " } else { "" };
        let deaths = format!("{won}{}", deaths_text(d.deaths));
        self.write(&deaths, right - 34.0 - gap, y + 45.5, 18.0, if died { 0xFFD65C4C } else { MUTED }, Align::Right);
    }

    /// The names of both lists, the open one is marked.
    fn tabs(&mut self, mid: f64, y: f64, all: bool) {
        for (name, at, open) in [("Meine Kämpfe", mid - 130.0, !all), ("Alle Bosse", mid + 130.0, all)] {
            self.write(name, at, y + 24.0, 29.0, if open { CREAM } else { MUTED }, Align::Center);
            if open {
                self.rule(at - 110.0, y + 70.0, 220.0, 3.0, GOLD, 0.5);
            }
        }
    }

    /// Marks the chosen line of a list.
    fn marker(&mut self, x: f64, y: f64, s: f64, h: f64) {
        self.rule(x, y, s, h, 0x3EC4A05C, 0.35);
        self.rule(x, y, s, 1.0, 0x96C4A05C, 0.35);
        self.rule(x, y + h - 1.0, s, 1.0, 0x96C4A05C, 0.35);
    }

    /// Every boss of the game: the regions on the left, the bosses of the chosen one on the right.
    fn checklist(&mut self, t: &Tracker, look: &Look, list: &Checklist, sw: f64) {
        let (s, h, y) = (1120.0, 880.0, 100.0);
        let x = (sw - s) / 2.0;
        let mid = x + s / 2.0;
        self.panel(x, y, s, h);
        self.tabs(mid, y, true);
        self.rule(x + 60.0, y + 72.0, s - 120.0, 1.2, RULE, 0.5);
        self.rule(x + 60.0, y + h - 54.0, s - 120.0, 1.0, RULE, 0.5);
        let keys = "F7 schließen     Entf anderer Reiter     Bild auf / ab Region wählen     Pos1 / Ende erste / letzte Region";
        self.write(keys, mid, y + h - 36.0, 15.0, MUTED, Align::Center);
        if !look.has_character || list.beaten.is_none() {
            let text = "Lade einen Charakter, um zu sehen, welche Bosse noch fehlen.";
            self.write(text, mid, y + 400.0, 21.0, MUTED, Align::Center);
            return;
        }
        let (base, dlc) = (list.total(false), list.total(true));
        let missing = base.1 + dlc.1 - base.0 - dlc.0;
        let round = if look.journey > 0 { format!(",  NG+{}", look.journey) } else { String::new() };
        let rest = if missing == 0 { "alle Bosse besiegt".to_string() } else { format!("{missing} Bosse fehlen noch") };
        let header = self.ellipsize(&format!("{}{round},  {rest}", t.character), 19.0, s - 80.0);
        self.write(&header, mid, y + 84.0, 19.0, MUTED, Align::Center);

        let (left, end) = (x + 44.0, x + 400.0);
        let mut top = y + 120.0;
        let score = |n: (usize, usize)| (format!("{} / {}", n.0, n.1), if n.0 == n.1 { GOLD } else { MUTED });
        for (i, r) in list.regions.iter().enumerate() {
            if i == 0 || r.dlc != list.regions[i - 1].dlc {
                let (name, n) = if r.dlc { ("Shadow of the Erdtree (DLC)", dlc) } else { ("Grundspiel", base) };
                self.write(name, left, top, 17.0, GOLD, Align::Left);
                self.write(&score(n).0, end, top, 17.0, GOLD, Align::Right);
                top += 21.0;
            }
            if i == look.region {
                self.marker(left - 24.0, top - 0.5, end - left + 48.0, 21.0);
            }
            let (text, color) = score(list.count(r));
            let name = self.ellipsize(r.name, 16.0, end - left - 90.0);
            self.write(&name, left + 14.0, top, 16.0, if color == GOLD { MUTED } else { CREAM }, Align::Left);
            self.write(&text, end, top, 16.0, color, Align::Right);
            top += 20.5;
        }

        let Some(r) = list.regions.get(look.region) else { return };
        let (left, end) = (x + 460.0, x + s - 44.0);
        let (beaten, all) = list.count(r);
        let rest = if beaten == all { "alle besiegt".to_string() } else { format!("{} von {all} fehlen", all - beaten) };
        let name = self.ellipsize(r.name, 23.0, end - left - 150.0);
        self.write(&name, left, y + 118.0, 23.0, CREAM, Align::Left);
        self.write(&rest, end, y + 123.0, 18.0, if beaten == all { GOLD } else { MISSING }, Align::Right);
        self.rule(left - 20.0, y + 150.0, end - left + 40.0, 1.0, RULE, 0.5);
        for (i, b) in r.bosses.iter().enumerate() {
            let top = y + 160.0 + i as f64 * 26.0;
            let (color, result, result_color) =
                if list.is_beaten(b) { (MUTED, "besiegt", GOLD) } else { (CREAM, "fehlt", MISSING) };
            let place = self.ellipsize(b.place, 15.0, 215.0);
            let room = end - left - 85.0 - if place.is_empty() { 0.0 } else { self.width(&place, 15.0) + 16.0 };
            let name = self.ellipsize(b.name, 18.0, room);
            self.write(&name, left, top, 18.0, color, Align::Left);
            self.write(&place, end - 75.0, top + 2.5, 15.0, MUTED, Align::Right);
            self.write(result, end, top, 18.0, result_color, Align::Right);
        }
    }

    fn book(&mut self, t: &Tracker, look: &Look, sw: f64) {
        let (s, h, y) = (760.0, 640.0, 200.0);
        let x = (sw - s) / 2.0;
        let mid = x + s / 2.0;
        self.panel(x, y, s, h);
        self.tabs(mid, y, false);
        self.rule(x + 60.0, y + 72.0, s - 120.0, 1.2, RULE, 0.5);
        let Some(i) = t.data.find(&t.character).filter(|_| look.has_character) else {
            let text = "Lade einen Charakter, um seine Kämpfe zu sehen.";
            self.write(text, mid, y + 280.0, 21.0, MUTED, Align::Center);
            return;
        };
        let b = &t.data.books[i];
        let v = sorted_bosses(b);
        let sel = v.iter().position(|i| b.bosses[*i].id == look.selected).unwrap_or(0);
        let played = time_text(look.igt, true);
        let header = format!("{},  {played} gespielt,  {}", t.character, deaths_text(t.total_deaths()));
        let header = self.ellipsize(&header, 19.0, s - 80.0);
        self.write(&header, mid, y + 84.0, 19.0, MUTED, Align::Center);
        if v.is_empty() {
            self.write("Dein erster Boss wartet noch.", mid, y + 290.0, 21.0, MUTED, Align::Center);
        }
        const ROWS: usize = 10;
        let from = sel.saturating_sub(ROWS / 2).min(v.len().saturating_sub(ROWS));
        for (row, i) in v.iter().enumerate().skip(from).take(ROWS) {
            let e = &b.bosses[*i];
            let top = y + 128.0 + (row - from) as f64 * 43.0;
            if row == sel {
                self.marker(x + 20.0, top, s - 40.0, 40.0);
            }
            let wins = if e.earlier.is_empty() { String::new() } else { format!("  ×{}", e.earlier.len() + 1) };
            let name = self.ellipsize(&e.label, 20.0, 380.0 - self.width(&wins, 17.0));
            let (name_color, result, result_color) =
                if e.beaten { (CREAM, "besiegt", GOLD) } else { (MUTED, "offen", MUTED) };
            let deaths_color = if e.deaths > 0 { MISSING } else { MUTED };
            self.write(&format!("{name}{wins}"), x + 44.0, top + 8.0, 20.0, name_color, Align::Left);
            self.write(&deaths_text(e.deaths), x + 530.0, top + 9.0, 18.0, deaths_color, Align::Right);
            self.write(&time_text(e.time, false), x + 616.0, top + 9.0, 18.0, CREAM, Align::Right);
            self.write(result, x + s - 42.0, top + 9.0, 18.0, result_color, Align::Right);
        }
        self.rule(x + 60.0, y + h - 74.0, s - 120.0, 1.0, RULE, 0.5);
        if !v.is_empty() {
            let felled = b.bosses.iter().filter(|e| e.beaten).count();
            let text = format!("{felled} von {} besiegt", v.len());
            self.write(&text, mid, y + h - 62.0, 18.0, CREAM, Align::Center);
        }
        let keys = "F7 schließen     Entf anderer Reiter     Korrigieren:  Bild auf / ab wählen,  Pos1 / Ende Tode,  Einfg besiegt";
        self.write(keys, mid, y + h - 34.0, 15.0, MUTED, Align::Center);
    }
}

/// Bosses for the list, newest first.
pub fn sorted_bosses(b: &Book) -> Vec<usize> {
    let mut v: Vec<usize> = (0..b.bosses.len()).collect();
    v.sort_by_key(|i| std::cmp::Reverse(b.bosses[*i].first_seen));
    v
}

/// The overlay for a game window of this size, `None` when there is nothing to show.
pub fn draw<'a>(
    t: &Tracker,
    look: &Look,
    list: &Checklist,
    fonts: &'a Fonts,
    w: usize,
    h: usize,
) -> Option<Canvas<'a>> {
    let k = (h as f64 / 1080.0).max(0.4);
    let sw = w as f64 / k;
    let canvas = |left: usize, h: usize| Canvas { left, w: w - left, h, px: vec![0; (w - left) * h], k, fonts, runs: vec![] };
    if look.book {
        let mut c = canvas(0, h);
        if look.all {
            c.checklist(t, look, list, sw);
        } else {
            c.book(t, look, sw);
        }
        return Some(c);
    }
    let card = t.card();
    let mode = t.data.view_mode;
    if look.message.is_empty() && (mode == 2 || !look.in_game || (mode == 1 && card.is_none())) {
        return None;
    }
    let (right, y) = (sw - 22.0, 40.0);
    let mut c = canvas(((sw - 420.0) * k).max(0.0) as usize, h.min((150.0 * k) as usize + 1));
    if !look.message.is_empty() {
        c.shade(right - 380.0, y - 8.0, 390.0, 40.0, 170.0);
        c.write(&look.message, right - 34.0, y, 18.0, CREAM, Align::Right);
    } else if let Some(d) = card {
        c.card(&d, mode == 1, right, y);
    } else {
        c.shade(right - 280.0, y - 6.0, 290.0, 34.0, 120.0);
        let text = format!("{}   ·   {}", time_text(look.igt, true), deaths_text(t.total_deaths()));
        c.write(&text, right - 34.0, y, 17.0, 0xE1CDC4AE, Align::Right);
    }
    Some(c)
}
