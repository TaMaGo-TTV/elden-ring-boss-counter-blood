// Copyright (c) 2026 kolozmieczem
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// Modified 2027: ported from C++ (cpp/src/main.cpp) to Rust. No start window, sleeps while there is
// nothing to do, restarts itself after a crash, can start with Windows.

//! The program: waits for the game, attaches by itself, counts, draws and saves.
#![windows_subsystem = "windows"]

mod bosses;
mod export;
mod gdiplus;
mod reader;
mod storage;
mod tracker;
mod ui;
mod update;
mod win;

use bosses::Checklist;
use gdiplus::Fonts;
use reader::Reader;
use std::fs;
use std::io::{ErrorKind, Write};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tracker::{Card, Data, Snapshot, Tracker};
use ui::{Look, deaths_text, time_text};

const NAME: &str = "EldenRingBossCounter";
const VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), " (Rust)");
const GAME_VERSION: &str = "2.7.2";
const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
static FONT: &[u8] = include_bytes!("../../res/EBGaramond-Medium.ttf");
static OVERLAY: &[u8] = include_bytes!("../../res/overlay.html");

// own window messages
const TRAY: u32 = 0x8000;
const AGAIN: u32 = 0x8001; // the program was started a second time, the other versions send the same
const MENU: u32 = 0x8002;
const TASKBAR: u32 = 0x8003;
const QUIT: u32 = 0x8004;
const SAVE: u32 = 0x8005;

const KEYS: [i32; 8] = [0x76, 0x77, 0x21, 0x22, 0x24, 0x23, 0x2D, 0x2E]; // F7 F8 PgUp PgDn Home End Insert Delete

/// Balloon tips that are shown once per game start.
#[derive(Clone, Copy, PartialEq)]
enum Tip {
    Guarded,
    Administrator,
    Version,
    NotSaved,
    Fullscreen,
}

struct Game {
    handle: win::Handle,
    pid: u32,
    reader: Reader,
    located: bool,
    since: u64,
    next_scan: u64,
}

impl Drop for Game {
    fn drop(&mut self) {
        win::CloseHandle(self.handle);
    }
}

struct App {
    dir: String,
    hwnd: win::Handle,
    tray: win::TrayData,
    tip: String,
    told: Vec<Tip>,
    fonts: Fonts,
    tracker: Tracker,
    game: Option<Game>,
    next_process: u64,
    guarded: bool,
    denied: bool,
    serial: i64,
    slot_b: bool,
    failures: u32,
    saved_at: i64,
    look: Look,
    list: Checklist,
    next_list: u64,
    /// Character whose boss names are up to date.
    renamed: String,
    prefix: &'static str,
    last_js: String,
    toast_until: u64,
    down: [bool; 8],
    presses: [i64; 8],
    focused: bool,
    shown: bool,
    signature: String,
    bitmap: Option<win::Bitmap>,
    draw_failures: u32,
}

/// Runs inside Windows calls, so it only passes the interesting messages on to the main loop.
extern "system" fn on_message(h: win::Handle, m: u32, w: usize, l: isize) -> isize {
    let forward = match m {
        TRAY if l == 0x205 || l == 0x202 => MENU, // mouse button released
        0x10 => QUIT,                             // WM_CLOSE
        0x11 => SAVE,                             // Windows is about to shut down
        0xC000.. => TASKBAR,
        _ => 0,
    };
    if forward != 0 {
        win::PostMessageW(h, forward, m as usize, 0);
    }
    if m == TRAY || m == 0x10 { 0 } else { win::DefWindowProcW(h, m, w, l) }
}

/// Milliseconds since 1970.
fn wall() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

fn log(dir: &str, s: &str) {
    let path = format!("{dir}\\log.txt");
    if fs::metadata(&path).is_ok_and(|m| m.len() > 1000000) {
        let _ = fs::rename(&path, format!("{dir}\\log_old.txt"));
    }
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&path) {
        let [y, mo, _, d, h, mi, s2, _] = win::local_time();
        let _ = f.write_all(format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}:{s2:02}  {s}\r\n").as_bytes());
    }
}

/// Replaces a file in one step, so there is never half a file.
fn write_file(path: &str, data: &[u8], flush: bool) -> bool {
    let temporary = format!("{path}.tmp");
    let write = || -> std::io::Result<()> {
        let mut f = fs::File::create(&temporary)?;
        f.write_all(data)?;
        if flush {
            f.sync_all()?;
        }
        drop(f);
        fs::rename(&temporary, path)
    };
    if write().is_ok() {
        return true;
    }
    // the files may be read-only
    for p in [path, &temporary] {
        if let Ok(m) = fs::metadata(p) {
            let mut rights = m.permissions();
            #[allow(clippy::permissions_set_readonly_false)]
            rights.set_readonly(false);
            let _ = fs::set_permissions(p, rights);
        }
    }
    write().is_ok()
}

fn copy_text(to: &mut [u16], s: &str) {
    let room = to.len() - 1;
    to.fill(0);
    for (a, b) in to[..room].iter_mut().zip(s.encode_utf16()) {
        *a = b;
    }
}

fn own_path() -> String {
    std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()
}

fn autostart_on() -> bool {
    win::registry_get(RUN_KEY, NAME).is_some_and(|v| v == format!("\"{}\"", own_path()))
}

/// Answers the error number, 0 when it worked.
fn set_autostart(on: bool) -> i32 {
    let value = format!("\"{}\"", own_path());
    win::registry_set(RUN_KEY, NAME, on.then_some(value.as_str()))
}

fn results_path(dir: &str, b: bool) -> String {
    format!("{dir}\\results_{}.txt", if b { 'b' } else { 'a' })
}

/// `None` when the file exists but cannot be read. Antivirus may hold it for a moment.
fn read_patiently(path: &str) -> Option<Vec<u8>> {
    for _ in 0..300 {
        match fs::read(path) {
            Ok(b) => return Some(b),
            Err(e) if e.kind() == ErrorKind::NotFound => return Some(vec![]),
            Err(_) => std::thread::sleep(Duration::from_millis(100)),
        }
    }
    None
}

fn backups(dir: &str) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(format!("{dir}\\backup"))
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.contains("_results_") && n.ends_with(".txt") && !n.contains("damaged"))
        .collect();
    v.sort();
    v
}

/// Text for the OBS page.
fn js(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('<', "\\x3c"))
}

impl App {
    fn log(&self, s: &str) {
        log(&self.dir, s);
    }

    // tray icon

    fn tray_send(&mut self, what: u32, flags: u32) {
        self.tray.flags = flags;
        win::tray(what, &self.tray);
    }

    fn set_tip(&mut self, s: &str) {
        if self.tip != s {
            self.tip = s.to_string();
            copy_text(&mut self.tray.tip, s);
            self.tray_send(1, 4);
        }
    }

    fn balloon(&mut self, s: &str) {
        copy_text(&mut self.tray.info, s);
        copy_text(&mut self.tray.title, "Elden Ring Boss Counter");
        self.tray.info_flags = 1;
        self.tray_send(1, 0x10);
    }

    fn balloon_once(&mut self, tip: Tip, s: &str) {
        if !self.told.contains(&tip) {
            self.told.push(tip);
            self.balloon(s);
        }
    }

    /// True when the user wants to quit.
    fn menu(&mut self) -> bool {
        let on = autostart_on();
        let chosen = win::show_menu(
            self.hwnd,
            &[
                (4, "Statistik exportieren", false),
                (1, "Ergebnisse öffnen", false),
                (2, "OBS-Overlay-Ordner öffnen", false),
                (0, "", false),
                (3, "Automatisch starten und auf Elden Ring warten", on),
                (0, "", false),
                (9, "Beenden", false),
            ],
        );
        match chosen {
            1 => win::open(&self.dir),
            2 => win::open(&format!("{}\\obs", self.dir)),
            3 => {
                let e = set_autostart(!on);
                self.log(&format!("autostart {}, result {e}", if on { "off" } else { "on" }));
            }
            4 => self.export(),
            _ => {}
        }
        chosen == 9
    }

    /// Writes the statistics of all characters to a web page and opens it.
    fn export(&mut self) {
        let [y, mo, _, d, h, mi, ..] = win::local_time();
        let page = export::page(&self.tracker.data, &format!("{d:02}.{mo:02}.{y:04}, {h:02}:{mi:02} Uhr"));
        let folder = win::documents().unwrap_or(self.dir.clone());
        let path = format!("{folder}\\Elden Ring Statistik {y:04}-{mo:02}-{d:02}.html");
        if write_file(&path, page.as_bytes(), false) {
            self.log("statistics exported");
            self.balloon(&format!("Statistik gespeichert: {path}"));
            win::open(&path);
        } else {
            self.log("could not export the statistics");
            self.balloon(&format!("Die Statistik lässt sich nicht speichern: {path}"));
        }
    }

    // results

    /// Loads the results and keeps the last 15 starts. False when a file is locked, nothing may be
    /// overwritten then.
    fn open_results(&mut self) -> bool {
        let [y, mo, _, d, h, mi, s, _] = win::local_time();
        let stamp = format!("{y:04}{mo:02}{d:02}_{h:02}{mi:02}{s:02}");
        let _ = fs::create_dir_all(format!("{}\\backup", self.dir));
        let mut best: Option<(i64, Data)> = None;
        let mut damaged = false;
        for b in [false, true] {
            let Some(bytes) = read_patiently(&results_path(&self.dir, b)) else { return false };
            if bytes.is_empty() {
                continue;
            }
            let loaded = storage::parse(&bytes);
            let kind = if loaded.is_some() { "results" } else { "damaged_results" };
            let _ = fs::write(format!("{}\\backup\\{stamp}_{kind}_{}.txt", self.dir, if b { 'b' } else { 'a' }), &bytes);
            match loaded {
                Some(l) if best.as_ref().is_none_or(|x| l.0 > x.0) => {
                    self.slot_b = !b;
                    best = Some(l);
                }
                Some(_) => {}
                None => {
                    damaged = true;
                    self.log("damaged results file, copy kept in backup");
                }
            }
        }
        let old = backups(&self.dir);
        if best.is_none() && damaged {
            // the newest good backup, both files of one start belong together
            let good = |n: &&String| storage::parse(&fs::read(format!("{}\\backup\\{n}", self.dir)).ok()?);
            if let Some((i, newest)) = old.iter().enumerate().rev().find_map(|(i, n)| Some((i, good(&n)?))) {
                let partner = i.checked_sub(1).map(|j| &old[j]).filter(|n| n.get(..15) == old[i].get(..15));
                best = Some(partner.and_then(|n| good(&n)).filter(|p| p.0 > newest.0).unwrap_or(newest));
                self.log("results restored from backup");
            }
        }
        for n in &old[..old.len().saturating_sub(30)] {
            let _ = fs::remove_file(format!("{}\\backup\\{n}", self.dir));
        }
        if let Some((serial, data)) = best {
            self.serial = serial;
            self.tracker = Tracker::new(data);
        }
        true
    }

    fn persist(&mut self, force: bool) {
        let t = wall();
        let since = (t - self.saved_at).abs();
        if !force {
            let due = self.tracker.dirty || (self.tracker.is_fighting() && since > 5000);
            if !due || (self.failures > 0 && since < 3000) {
                return;
            }
        }
        self.saved_at = t;
        let text = storage::file(&self.tracker.data, self.serial + 1);
        if write_file(&results_path(&self.dir, self.slot_b), text.as_bytes(), true) {
            self.serial += 1;
            self.slot_b = !self.slot_b;
            self.failures = 0;
            self.tracker.dirty = false;
            return;
        }
        self.failures += 1;
        if self.failures == 1 {
            self.log("could not save results");
        }
        if self.failures == 10 {
            let s = "Die Ergebnisse können nicht gespeichert werden. Prüfe freien Speicherplatz und Ordnerrechte.";
            self.balloon_once(Tip::NotSaved, s);
        }
    }

    fn write_obs(&mut self, card: Option<&Card>, playing: bool) {
        let time = js(&time_text(self.look.igt, true));
        let deaths = js(&deaths_text(self.tracker.total_deaths()));
        let mut s = format!("update({{game:{},time:{time},deaths:{deaths}", playing as u8);
        if let Some(c) = card {
            let (time, deaths) = (js(&time_text(c.time, false)), js(&deaths_text(c.deaths)));
            s += &format!(",boss:{},state:{},btime:{time},bdeaths:{deaths}", js(&c.short), js(c.state));
        }
        s += "})\n";
        if s != self.last_js && write_file(&format!("{}\\obs\\state.js", self.dir), s.as_bytes(), false) {
            self.last_js = s;
        }
    }

    // the game process

    fn detach(&mut self, why: &str) {
        self.log(&format!("detached: {why}"));
        self.game = None;
        self.look.book = false;
        self.look.has_character = false;
        self.renamed.clear();
        self.told.clear();
        self.tracker.step(&Snapshot { loading: true, ..Default::default() }, wall());
        self.persist(true);
    }

    fn find_game(&mut self) {
        let Some(all) = win::processes() else { return };
        let (mut pid, mut guarded) = (0, false);
        for e in &all {
            // most programs are ruled out by their first letter
            if matches!(e.name[0] | 32, 0x65 | 0x73) {
                let name = win::narrow(&e.name).to_lowercase();
                if name == "eldenring.exe" {
                    pid = e.pid;
                }
                guarded |= name.starts_with("easyanticheat") || name == "start_protected_game.exe";
            }
        }
        if guarded != self.guarded {
            self.log(if guarded { "Easy Anti-Cheat is running, not attaching" } else { "Easy Anti-Cheat is gone" });
        }
        self.guarded = guarded;
        if guarded {
            if self.game.is_some() {
                self.detach("Easy Anti-Cheat");
            }
            self.set_tip("Boss Counter: pausiert, Easy Anti-Cheat läuft");
            if pid != 0 {
                let s = "Pausiert: Das Spiel läuft mit Easy Anti-Cheat. Der Counter zählt nur offline ohne Anti-Cheat.";
                self.balloon_once(Tip::Guarded, s);
            }
            return;
        }
        if pid == 0 {
            self.denied = false;
            self.set_tip("Boss Counter: wartet auf Elden Ring");
            return;
        }
        if self.game.is_none() {
            self.attach(pid);
        }
    }

    fn attach(&mut self, pid: u32) {
        // read memory, query limited information, wait
        let handle = win::OpenProcess(0x101010, 0, pid);
        if handle == 0 {
            let code = win::GetLastError();
            if !self.denied {
                self.log(&format!("cannot open the game process, error {code}"));
            }
            self.denied = true;
            self.set_tip("Boss Counter: Spiel läuft als Administrator");
            let s = "Das Spiel läuft als Administrator. Beende den Counter und starte ihn auch als Administrator.";
            self.balloon_once(Tip::Administrator, s);
            return;
        }
        let since = win::GetTickCount64();
        let mut game = Game { handle, pid, reader: Reader::default(), located: false, since, next_scan: since + 500 };
        let (mut names, mut path, mut base) = (String::new(), String::new(), 0);
        for m in win::modules(pid) {
            let (name, file) = (win::narrow(&m.name), win::narrow(&m.path));
            if name.eq_ignore_ascii_case("eldenring.exe") {
                base = m.base as u64;
                path = file.clone();
            }
            if !file.to_lowercase().contains("\\windows\\") && names.len() < 1500 {
                names += &name;
                names.push(' ');
            }
        }
        if base == 0 {
            return;
        }
        game.reader = Reader::new(handle, base);
        self.game = Some(game);
        self.prefix = mod_prefix(pid);
        let version = win::file_version(&path).unwrap_or("?".to_string());
        let known = version == GAME_VERSION;
        let note = if known { String::new() } else { format!(" (untested, expected {GAME_VERSION})") };
        self.log(&format!("game {version}{note}, modules: {names}"));
        if known {
            self.set_tip("Boss Counter: läuft und zählt automatisch");
        } else {
            self.set_tip("Boss Counter: andere Spielversion, Werte evtl. falsch");
            let s = "Diese Spielversion ist nicht 1.17.2. Der Counter zeigt vielleicht falsche Werte, bis er angepasst ist.";
            self.balloon_once(Tip::Version, s);
        }
    }

    // keys and drawing

    fn poll_keys(&mut self) {
        for (i, key) in KEYS.iter().enumerate() {
            let down = self.focused && win::GetAsyncKeyState(*key) < 0;
            self.presses[i] += i64::from(down && !self.down[i]);
            self.down[i] = down;
        }
    }

    fn handle_keys(&mut self, t: u64) {
        let [f7, f8, up, down, home, end, insert, delete] = std::mem::take(&mut self.presses);
        if f8 > 0 {
            let mode = (self.tracker.data.view_mode + f8) % 3;
            self.tracker.data.view_mode = mode;
            self.tracker.dirty = true;
            self.look.message = ["Großer Counter", "Kleiner Counter", "Counter ausgeblendet"][mode as usize].to_string();
            self.toast_until = t + 1500;
        }
        self.look.book ^= f7 % 2 == 1;
        if f7 > 0 || delete > 0 {
            self.next_list = 0;
        }
        if !self.look.book {
            return;
        }
        if delete % 2 == 1 {
            self.look.all ^= true;
            return;
        }
        if self.look.all {
            let last = self.list.regions.len() as i64 - 1;
            let at = if home > 0 { 0 } else if end > 0 { last } else { self.look.region as i64 + down - up };
            self.look.region = at.clamp(0, last) as usize;
            return;
        }
        let Some(i) = self.tracker.data.find(&self.tracker.character) else { return };
        let b = &self.tracker.data.books[i];
        let v = ui::sorted_bosses(b);
        if v.is_empty() {
            return;
        }
        let at = v.iter().position(|i| b.bosses[*i].id == self.look.selected).unwrap_or(0) as i64;
        let key = b.bosses[v[(at + down - up).clamp(0, v.len() as i64 - 1) as usize]].id.clone();
        if end != home {
            self.tracker.adjust(&key, end - home, false);
        }
        if insert % 2 == 1 {
            self.tracker.adjust(&key, 0, true);
        }
        self.look.selected = key;
    }

    fn hide(&mut self) {
        if self.shown {
            win::ShowWindow(self.hwnd, 0);
        }
        self.shown = false;
        self.signature.clear();
    }

    /// Everything the picture depends on.
    fn signature(&self, area: [i32; 4], card: Option<&Card>) -> String {
        let (l, t) = (&self.look, &self.tracker);
        let mut s = format!(
            "{area:?}|{}|{}|{}|{}|{}|{}|",
            t.data.view_mode,
            l.in_game,
            l.book,
            l.message,
            l.selected,
            t.total_deaths()
        );
        if l.book && l.all {
            let beaten = self.list.beaten.as_ref().map(|b| b.iter().map(|f| u64::from(*f)).sum::<u64>());
            return s + &format!("{}|{}|{}|{beaten:?}", t.character, l.region, l.journey);
        }
        if l.book || card.is_none() {
            s += &(l.igt / 1000).to_string();
        }
        if let Some(c) = card {
            s += &format!("{}{}{}z{}", c.state, c.short, c.time / 1000, c.deaths);
        }
        if let Some(i) = t.data.find(&t.character).filter(|_| l.book) {
            for b in &t.data.books[i].bosses {
                s += &format!("{}{}", b.deaths, b.beaten);
            }
        }
        s
    }

    fn paint(&mut self, area: [i32; 4], card: Option<&Card>) {
        let s = self.signature(area, card);
        if s == self.signature {
            return;
        }
        let Some(c) = ui::draw(&self.tracker, &self.look, &self.list, &self.fonts, area[2] as usize, area[3] as usize) else {
            self.hide();
            self.signature = s;
            return;
        };
        if self.bitmap.as_ref().is_none_or(|b| b.w != c.w || b.h != c.h) {
            self.bitmap = None;
            self.bitmap = win::Bitmap::new(c.w, c.h);
        }
        let Some(b) = &mut self.bitmap else { return };
        c.render(b.pixels());
        if !b.show(self.hwnd, [area[0] + c.left as i32, area[1]]) {
            let code = win::GetLastError();
            self.draw_failures += 1;
            if self.draw_failures == 50 {
                self.log(&format!("overlay update failed, error {code}"));
            }
            return;
        }
        self.draw_failures = 0;
        self.signature = s;
        self.shown = true;
        if win::exclusive_fullscreen() {
            let s = "Das Spiel läuft im Vollbild und verdeckt den Counter. Stelle den Bildschirmmodus auf randloses Fenster.";
            self.balloon_once(Tip::Fullscreen, s);
        }
        // topmost, without moving, sizing or activating
        win::SetWindowPos(self.hwnd, -1, 0, 0, 0, 0, 0x53);
    }

    /// Reads the game and counts.
    fn follow(&mut self, t: u64) {
        let Some(g) = &mut self.game else { return };
        if t >= g.next_scan && (!g.located || (!g.reader.settled() && t - g.since < 180000)) {
            let ready = g.reader.locate();
            let now = win::GetTickCount64();
            if ready && !g.located {
                log(&self.dir, &format!("located in {} ms: {}", now - t, g.reader.report()));
            }
            g.located = ready;
            g.next_scan = now + if ready { 30000 } else { 3000 };
        }
        if !g.located {
            return;
        }
        let mut o = g.reader.poll();
        if o.ok && !self.look.has_character {
            // mod dlls may load late
            self.prefix = mod_prefix(g.pid);
            self.look.has_character = true;
        }
        if !o.save.is_empty() {
            o.save.insert_str(0, self.prefix);
        }
        self.look.igt = o.igt.unwrap_or(self.look.igt);
        self.look.in_game = o.ok && !o.loading;
        self.look.journey = o.journey;
        let before = self.tracker.is_fighting();
        self.tracker.step(&o, wall());
        if self.look.in_game && self.renamed != self.tracker.character {
            // the bosses of this character get the names the game uses now
            self.renamed = self.tracker.character.clone();
            self.list.beaten = None;
            self.next_list = 0;
            let book = self.tracker.data.find(&self.renamed).map(|i| &self.tracker.data.books[i]);
            let keys: Vec<String> = book.map(|b| b.bosses.iter().map(|b| b.id.clone()).collect()).unwrap_or_default();
            for key in keys {
                let id = tracker::boss_number(&key);
                if id > 0 {
                    self.tracker.set_name(&key, &g.reader.name_of(id));
                }
            }
        }
        if !before && self.tracker.is_fighting() {
            self.look.book = false;
            self.next_list = self.next_list.min(t + 1000);
        }
        if self.look.in_game {
            self.tracker.keep_total();
        }
        // which bosses are defeated, more often during a fight and while someone looks at the list
        if self.look.in_game && t >= self.next_list {
            let flags = self.list.flags();
            let beaten = g.reader.flags_set(&flags);
            let often = beaten.is_none() || self.tracker.is_deciding() || (self.look.book && self.look.all);
            self.next_list = t + if often { 1000 } else { 10000 };
            if let Some(b) = beaten {
                let set = flags.into_iter().filter(|f| b.contains(f)).collect();
                self.tracker.keep_record(o.journey, set, &self.list.named());
                self.list.beaten = Some(b);
            }
        }
        for line in g.reader.logs.drain(..).chain(self.tracker.logs.drain(..)) {
            log(&self.dir, &line);
        }
    }

    fn tick(&mut self) {
        let t = win::GetTickCount64();
        if self.game.as_ref().is_some_and(|g| win::WaitForSingleObject(g.handle, 0) == 0) {
            self.detach("game closed");
        }
        if t >= self.next_process {
            self.next_process = t + 5000;
            self.find_game();
        }
        self.look.in_game = false;
        self.follow(t);

        let front = win::GetForegroundWindow();
        let located = self.game.as_ref().is_some_and(|g| g.located);
        self.focused = front != 0 && self.game.as_ref().is_some_and(|g| g.pid == win::window_process(front));
        if self.focused {
            self.handle_keys(t);
        }
        if t >= self.toast_until {
            self.look.message.clear();
        }
        self.persist(false);
        let card = self.tracker.card();
        self.write_obs(card.as_ref(), self.game.is_some() && self.look.has_character);
        match win::client_area(front).filter(|a| self.focused && located && a[2] >= 300 && a[3] >= 200) {
            Some(area) => self.paint(area, card.as_ref()),
            None => self.hide(),
        }
    }

    fn run(&mut self, taskbar: u32) {
        let mut next = 0;
        loop {
            let t = win::GetTickCount64();
            if t >= next {
                self.tick();
                next = t + if self.game.is_some() { 100 } else { 5000 };
            }
            let rest = next.saturating_sub(win::GetTickCount64());
            win::wait_for_message(if self.focused { rest.min(15) } else { rest } as u32);
            self.poll_keys();
            while let Some(m) = win::next_message() {
                match m.message {
                    MENU => {
                        if self.menu() {
                            return;
                        }
                    }
                    QUIT => return,
                    SAVE => self.persist(true),
                    AGAIN => self.balloon(match self.game {
                        Some(_) => "Läuft schon und zählt mit.",
                        None => "Läuft schon und wartet auf Elden Ring.",
                    }),
                    TASKBAR if m.wparam == taskbar as usize => self.tray_send(0, 7),
                    _ => win::dispatch(&m),
                }
            }
        }
    }
}

fn mod_prefix(pid: u32) -> &'static str {
    let found = win::modules(pid).iter().any(|m| win::narrow(&m.path).to_lowercase().contains("battleworld"));
    if found { "Battleworld, " } else { "" }
}

/// Counts until the user quits.
fn work(restarted: bool) -> Option<()> {
    let dir = format!("{}\\{NAME}", std::env::var("APPDATA").ok().filter(|d| !d.is_empty())?);
    let mutex = win::create_mutex(NAME);
    if !matches!(win::WaitForSingleObject(mutex, if restarted { 8000 } else { 0 }), 0 | 0x80) {
        let other = win::find_window(NAME);
        if other != 0 && !restarted {
            win::PostMessageW(other, AGAIN, 1, 0);
        }
        return Some(());
    }
    win::SetProcessDpiAwarenessContext(-4);
    let first = !fs::exists(format!("{dir}\\log.txt")).unwrap_or(true);
    let _ = fs::create_dir_all(format!("{dir}\\obs"));
    log(&dir, &format!("started {VERSION}{}", if restarted { " after a crash" } else { "" }));
    let crash_dir = dir.clone();
    std::panic::set_hook(Box::new(move |info| log(&crash_dir, &format!("crash: {info}"))));
    for (name, data) in [("overlay.html", OVERLAY), ("font.ttf", FONT)] {
        let path = format!("{dir}\\obs\\{name}");
        if fs::read(&path).ok().as_deref() != Some(data) {
            write_file(&path, data, false);
        }
    }

    let hwnd = win::create_overlay(NAME, "Boss Counter", on_message);
    if hwnd == 0 {
        return None;
    }
    let tray = win::TrayData {
        size: size_of::<win::TrayData>() as u32,
        hwnd,
        id: 1,
        flags: 0,
        callback: TRAY,
        icon: win::own_icon(),
        tip: [0; 128],
        state: [0; 2],
        info: [0; 256],
        version: 0,
        title: [0; 64],
        info_flags: 0,
        guid: [0; 4],
        balloon_icon: 0,
    };
    let updated = update::clean_up(&own_path());
    let mut a = App {
        dir,
        hwnd,
        tray,
        tip: String::new(),
        told: vec![],
        fonts: Fonts::load(FONT),
        tracker: Tracker::default(),
        game: None,
        next_process: 0,
        guarded: false,
        denied: false,
        serial: 0,
        slot_b: false,
        failures: 0,
        saved_at: 0,
        look: Look::default(),
        list: Checklist::load(),
        next_list: 0,
        renamed: String::new(),
        prefix: "",
        last_js: String::new(),
        toast_until: 0,
        down: [false; 8],
        presses: [0; 8],
        focused: false,
        shown: false,
        signature: String::new(),
        bitmap: None,
        draw_failures: 0,
    };
    a.tray_send(0, 7);
    a.set_tip("Boss Counter: wartet auf Elden Ring");
    if !a.open_results() {
        a.log("results are locked by another program");
        a.balloon("Die Ergebnisdatei ist durch ein anderes Programm gesperrt. Es wurde nichts verändert. Starte den Counter später noch einmal.");
        std::thread::sleep(Duration::from_secs(8));
        a.tray_send(2, 0);
        return Some(());
    }
    if first {
        a.balloon("Läuft im Hintergrund. Starte Elden Ring wie gewohnt, gezählt wird automatisch.");
    }
    if updated {
        a.log("updated");
        a.balloon(&format!("Aktualisiert auf Version {}.", env!("CARGO_PKG_VERSION")));
    }
    if !restarted {
        let _ = std::process::Command::new(own_path()).arg("-update").spawn();
    }
    a.run(win::register_message("TaskbarCreated"));
    a.persist(true);
    a.tray_send(2, 0);
    a.log("exit");
    Some(())
}

/// Waits for the real program without using any CPU and starts it again if it crashes.
fn supervise() -> Option<()> {
    let mut crashes = 0;
    let mut args = vec!["-worker"];
    loop {
        let started = win::GetTickCount64();
        let status = std::process::Command::new(std::env::current_exe().ok()?).args(&args).status().ok()?;
        // 101: the program stopped itself, 0xC...: Windows stopped it
        let code = status.code().unwrap_or(0) as u32;
        if code != 101 && code < 0xC000_0000 {
            return Some(());
        }
        if win::GetTickCount64() - started > 600000 {
            crashes = 0;
        }
        crashes += 1;
        if crashes > 5 {
            return None;
        }
        args = vec!["-worker", "-restart"];
        std::thread::sleep(Duration::from_secs(1));
    }
}

fn main() -> std::process::ExitCode {
    let has = |x: &str| std::env::args().any(|a| a == x);
    if has("-update") {
        let dir = format!("{}\\{NAME}", std::env::var("APPDATA").unwrap_or_default());
        let log = |s: &str| log(&dir, s);
        win::SetProcessDpiAwarenessContext(-4);
        update::offer_autostart(&dir, log);
        update::run(&own_path(), log);
        return 0.into();
    }
    let done = if has("-worker") { work(has("-restart")) } else { supervise() };
    if done.is_some() { 0 } else { 1 }.into()
}
