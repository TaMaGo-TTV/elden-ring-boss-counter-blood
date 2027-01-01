// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Questions when the program starts: about starting on its own, and about a new version if there is
//! one. They run as a process of their own, so the counter never waits for them. Nothing is downloaded
//! or changed before the user says yes.

use crate::{NAME, autostart_on, set_autostart, win};
use std::fs;
use std::io::Write;
use std::time::Duration;

/// The repository by its number. Names can be given up and then belong to someone else.
const RELEASE: &str = "https://api.github.com/repositories/1520936415/releases/latest";
const DOWNLOADS: &str = "https://github.com/";
const FILE: &str = "EldenRingBossCounter-Rust.exe";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const TITLE: &str = "Elden Ring Boss Counter";

enum Json {
    Text(String),
    List(Vec<Json>),
    Object(Vec<(String, Json)>),
    Other,
}

impl Json {
    fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(v) => v.iter().find(|x| x.0 == key).map(|x| &x.1),
            _ => None,
        }
    }

    fn text(&self, key: &str) -> Option<&str> {
        match self.get(key) {
            Some(Json::Text(s)) => Some(s),
            _ => None,
        }
    }
}

/// Reads JSON. Numbers and the like are skipped, nobody needs them here.
struct Parser<'a> {
    b: &'a [u8],
    at: usize,
}

impl Parser<'_> {
    fn next(&mut self) -> Option<u8> {
        while self.b.get(self.at)?.is_ascii_whitespace() {
            self.at += 1;
        }
        self.b.get(self.at).copied()
    }

    fn take(&mut self, c: u8) -> bool {
        let yes = self.next() == Some(c);
        self.at += usize::from(yes);
        yes
    }

    fn string(&mut self) -> Option<String> {
        if !self.take(b'"') {
            return None;
        }
        let mut units: Vec<u8> = vec![];
        loop {
            let c = *self.b.get(self.at)?;
            self.at += 1;
            match c {
                b'"' => return String::from_utf8(units).ok(),
                b'\\' => {
                    let e = *self.b.get(self.at)?;
                    self.at += 1;
                    match e {
                        b'n' => units.push(b'\n'),
                        b'r' | b't' | b'b' | b'f' => units.push(b' '),
                        b'u' => {
                            let hex = std::str::from_utf8(self.b.get(self.at..self.at + 4)?).ok()?;
                            let c = char::from_u32(u32::from_str_radix(hex, 16).ok()?).unwrap_or('?');
                            units.extend(c.to_string().bytes());
                            self.at += 4;
                        }
                        other => units.push(other),
                    }
                }
                c => units.push(c),
            }
        }
    }

    fn value(&mut self, depth: u32) -> Option<Json> {
        if depth > 20 {
            return None;
        }
        match self.next()? {
            b'"' => self.string().map(Json::Text),
            b'[' => {
                self.at += 1;
                let mut v = vec![];
                while !self.take(b']') {
                    v.push(self.value(depth + 1)?);
                    if !self.take(b',') && self.next()? != b']' {
                        return None;
                    }
                }
                Some(Json::List(v))
            }
            b'{' => {
                self.at += 1;
                let mut v = vec![];
                while !self.take(b'}') {
                    let key = self.string()?;
                    if !self.take(b':') {
                        return None;
                    }
                    v.push((key, self.value(depth + 1)?));
                    if !self.take(b',') && self.next()? != b'}' {
                        return None;
                    }
                }
                Some(Json::Object(v))
            }
            _ => {
                let from = self.at;
                while self.b.get(self.at).is_some_and(|c| c.is_ascii_alphanumeric() || b"+-.".contains(c)) {
                    self.at += 1;
                }
                (self.at > from).then_some(Json::Other)
            }
        }
    }
}

struct Release {
    version: String,
    url: String,
    /// SHA-256 as GitHub calculated it at the upload.
    hash: String,
}

/// "2.10.0" as numbers, so that it is newer than "2.9.0".
fn numbers(version: &str) -> Option<[u32; 3]> {
    let v: Vec<u32> = version.split('.').map(|n| n.parse().ok()).collect::<Option<_>>()?;
    v.try_into().ok()
}

/// The release in GitHub's answer if it is newer than `mine` and has our file.
fn newer_release(answer: &[u8], mine: &str) -> Option<Release> {
    let r = Parser { b: answer, at: 0 }.value(0)?;
    let version = r.text("tag_name")?.trim_start_matches('v').to_string();
    if numbers(&version)? <= numbers(mine)? {
        return None;
    }
    let Some(Json::List(assets)) = r.get("assets") else { return None };
    let a = assets.iter().find(|a| a.text("name") == Some(FILE))?;
    let url = a.text("browser_download_url").filter(|u| u.starts_with(DOWNLOADS))?.to_string();
    let hash = a.text("digest")?.strip_prefix("sha256:").filter(|h| h.len() == 64)?.to_lowercase();
    Some(Release { version, url, hash })
}

/// Puts the new program in place of the running one, which Windows allows to be renamed.
fn replace(exe: &str, data: &[u8]) -> std::io::Result<()> {
    let (new, old) = (format!("{exe}.new"), format!("{exe}.old"));
    let swap = || {
        let mut f = fs::File::create(&new)?;
        f.write_all(data)?;
        f.sync_all()?;
        drop(f);
        if fs::exists(&old)? {
            fs::remove_file(&old)?;
        }
        fs::rename(exe, &old)?;
        fs::rename(&new, exe).inspect_err(|_| {
            let _ = fs::rename(&old, exe);
        })
    };
    swap().inspect_err(|_| {
        let _ = fs::remove_file(&new);
    })
}

/// Asks the counter to save and quit, and waits until it has.
fn stop_counter() {
    let window = win::find_window(NAME);
    if window != 0 {
        let process = win::OpenProcess(0x100000, 0, win::window_process(window));
        win::PostMessageW(window, 0x10, 0, 0);
        win::WaitForSingleObject(process, 15000);
        win::CloseHandle(process);
    }
}

fn game_runs() -> bool {
    let is_game = |e: &win::ProcessEntry| win::narrow(&e.name).eq_ignore_ascii_case("eldenring.exe");
    win::processes().is_some_and(|all| all.iter().any(is_game))
}

fn install(exe: &str, r: &Release) -> Result<(), String> {
    let data = win::download(&r.url, 50_000_000)?;
    if win::sha256(&data) != r.hash {
        return Err("Die geladene Datei ist beschädigt.".to_string());
    }
    replace(exe, &data).map_err(|e| format!("Die Datei {exe} lässt sich nicht ersetzen ({e})."))?;
    stop_counter();
    std::process::Command::new(exe).spawn().map_err(|e| {
        // does not start at all: back to the old one
        let _ = fs::remove_file(exe).and_then(|()| fs::rename(format!("{exe}.old"), exe));
        let _ = std::process::Command::new(exe).spawn();
        format!("Die neue Version startet nicht ({e}).")
    })?;
    Ok(())
}

/// Waits for a good moment to ask something: never in the middle of a game. False when the counter is
/// gone by then.
fn can_ask() -> bool {
    while game_runs() {
        std::thread::sleep(Duration::from_secs(10));
    }
    win::find_window(NAME) != 0
}

/// Asks once whether the counter shall start on its own.
pub fn offer_autostart(dir: &str, log: impl Fn(&str)) {
    let asked = format!("{dir}\\autostart_asked.txt");
    if autostart_on() || fs::exists(&asked).unwrap_or(true) || !can_ask() {
        return;
    }
    let question = "Soll der Counter künftig von selbst da sein, wenn du Elden Ring spielst?\n\nEr startet dann mit Windows, wartet unsichtbar neben der Uhr und zählt los, sobald das Spiel läuft. Ändern kannst du das jederzeit mit Rechtsklick auf sein Symbol.";
    let yes = win::ask(TITLE, question);
    let _ = fs::write(&asked, "Diese Datei merkt sich, dass die Frage nach dem automatischen Start beantwortet ist.\r\n");
    if yes {
        log(&format!("autostart on, result {}", set_autostart(true)));
    }
}

/// The whole update: look, ask, load, check, swap, restart.
pub fn run(exe: &str, log: impl Fn(&str)) {
    // the network may need a moment after Windows has started
    let answer = (0..5).find_map(|n| {
        if n > 0 {
            std::thread::sleep(Duration::from_secs(30));
        }
        win::download(RELEASE, 2_000_000).map_err(|e| log(&format!("update check: {e}"))).ok()
    });
    let Some(r) = answer.and_then(|a| newer_release(&a, VERSION)) else { return };
    log(&format!("update: version {} is available", r.version));
    if !can_ask() {
        return;
    }
    let question = format!(
        "Version {} ist da, du hast {VERSION}.\n\nJetzt laden und installieren? Der Counter startet danach von selbst neu. Deine Ergebnisse bleiben erhalten.",
        r.version
    );
    if !win::ask(TITLE, &question) {
        log("update: declined");
        return;
    }
    match install(exe, &r) {
        Ok(()) => log(&format!("update: {VERSION} replaced by {}", r.version)),
        Err(e) => {
            log(&format!("update failed: {e}"));
            win::tell(TITLE, &format!("Das Update hat nicht geklappt, es bleibt bei Version {VERSION}.\n\n{e}"));
        }
    }
}

/// Removes the previous version after an update. True if there was one.
pub fn clean_up(exe: &str) -> bool {
    let old = format!("{exe}.old");
    if !fs::exists(&old).unwrap_or(false) {
        return false;
    }
    // it may still be busy ending
    (0..30).any(|_| {
        let gone = fs::remove_file(&old).is_ok();
        if !gone {
            std::thread::sleep(Duration::from_millis(100));
        }
        gone
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(tag: &str, name: &str, url: &str, digest: &str) -> String {
        format!(
            r#"{{"id":1,"author":{{"login":"x","site_admin":false}},"tag_name":"{tag}","body":"a \"b\" \u00fc\n[1]","assets":[{{"name":"other.exe","size":5,"browser_download_url":"https://github.com/o","digest":null}},{{"name":"{name}","uploader":{{"id":2}},"digest":"{digest}","browser_download_url":"{url}"}}]}}"#
        )
    }

    #[test]
    fn only_newer_and_complete_releases_count() {
        let (url, hash) = ("https://github.com/a/b.exe", format!("sha256:{}", "aB".repeat(32)));
        let found = |tag, name, url, digest: &str| newer_release(answer(tag, name, url, digest).as_bytes(), "2.9.0");
        let r = found("v2.10.0", FILE, url, &hash).unwrap();
        assert_eq!((r.version.as_str(), r.url.as_str(), r.hash), ("2.10.0", url, "ab".repeat(32)));
        assert!(found("v2.9.0", FILE, url, &hash).is_none());
        assert!(found("v2.8.9", FILE, url, &hash).is_none());
        assert!(found("v3", FILE, url, &hash).is_none());
        assert!(found("v3.0.0", "EldenRingBossCounter-Blood.exe", url, &hash).is_none());
        assert!(found("v3.0.0", FILE, "https://github.com.evil.example/b.exe", &hash).is_none());
        assert!(found("v3.0.0", FILE, url, "").is_none());
    }

    #[test]
    fn broken_answers_are_ignored() {
        let whole = answer("v3.0.0", FILE, "https://github.com/a", &format!("sha256:{}", "a".repeat(64)));
        for n in 0..whole.len() {
            assert!(newer_release(&whole.as_bytes()[..n], "2.0.0").is_none());
        }
        assert!(newer_release("[".repeat(100_000).as_bytes(), "2.0.0").is_none());
    }
}
