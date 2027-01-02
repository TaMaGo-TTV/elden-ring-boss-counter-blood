// Copyright (c) 2026 kolozmieczem
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// Modified 2027: ported from C++ (cpp/src/storage.hpp) to Rust. Same file format.

//! Text form of the results. It goes to two files in turn, so a broken write never takes the good
//! copy with it.

use crate::tracker::{Alias, Data, LastFight, PastWin, Record};
use std::fmt::Write;

fn escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => o.push_str("\\\\"),
            '\t' => o.push_str("\\t"),
            '\n' => o.push_str("\\n"),
            c if c < ' ' => o.push(' '),
            c => o.push(c),
        }
    }
    o
}

fn unescape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            o.push(c);
            continue;
        }
        o.push(match it.next() {
            Some('t') => '\t',
            Some('n') => '\n',
            Some(other) => other,
            None => '\\',
        });
    }
    o
}

fn checksum(s: &[u8]) -> u32 {
    s.iter().fold(2166136261, |h, c| (h ^ u32::from(*c)).wrapping_mul(16777619))
}

pub fn text(d: &Data) -> String {
    let mut o = format!("U\t{}\n", d.view_mode);
    let mut books: Vec<_> = d.books.iter().collect();
    books.sort_by(|a, b| a.name.cmp(&b.name));
    for k in books {
        let _ = writeln!(o, "S\t{}\t{}\t{}\t{}", escape(&k.name), k.deaths, k.igt, k.correction);
        // the C++ version skips these two lines
        if let Some(n) = k.total {
            let _ = writeln!(o, "T\t{n}\t{}", u8::from(k.checked));
        }
        if let Some(r) = &k.record {
            let beaten: Vec<String> = r.beaten.iter().map(u32::to_string).collect();
            let _ = writeln!(o, "F\t{}\t{}", r.journey, beaten.join(","));
        }
        let mut bosses: Vec<_> = k.bosses.iter().collect();
        bosses.sort_by(|a, b| a.id.cmp(&b.id));
        for b in bosses {
            let _ = writeln!(
                o,
                "B\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                escape(&b.id),
                escape(&b.label),
                escape(&b.short),
                b.time,
                b.deaths,
                b.beaten as u8,
                b.sure as u8,
                b.first_seen,
                b.when
            );
            for w in &b.earlier {
                let _ = writeln!(o, "W\t{}\t{}\t{}", w.time, w.deaths, w.when);
            }
        }
        let mut alias: Vec<_> = k.alias.iter().collect();
        alias.sort_by(|a, b| a.from.cmp(&b.from));
        for a in alias {
            let _ = writeln!(o, "A\t{}\t{}", escape(&a.from), escape(&a.to));
        }
    }
    let l = &d.last;
    if !l.key.is_empty() {
        let _ = writeln!(o, "O\t{}\t{}\t{}\t{}", escape(&l.save), escape(&l.key), escape(&l.result), l.when);
    }
    o.push_str("END\n");
    o
}

/// The whole file: a header with a serial number and a checksum, then the text.
pub fn file(d: &Data, serial: i64) -> String {
    let t = text(d);
    format!("ERBC1 {serial} {:08x}\n{t}", checksum(t.as_bytes()))
}

fn signed(s: &str) -> i64 {
    s.parse().unwrap_or(0)
}

fn count(s: &str) -> i64 {
    signed(s).max(0)
}

/// Serial number and results, `None` when the file is cut off or damaged.
pub fn parse(file: &[u8]) -> Option<(i64, Data)> {
    let nl = file.iter().position(|c| *c == b'\n')?;
    let head = String::from_utf8_lossy(&file[..nl]);
    let head: Vec<&str> = head.split(' ').collect();
    let ["ERBC1", serial, sum] = head[..] else { return None };
    let serial: i64 = serial.parse().ok().filter(|n| *n >= 0)?;
    let body = &file[nl + 1..];
    if u32::from_str_radix(sum.trim(), 16).ok()? != checksum(body) || !body.ends_with(b"END\n") {
        return None;
    }
    let mut d = Data::default();
    let mut book = None;
    let mut boss = None;
    for line in String::from_utf8_lossy(body).split('\n') {
        let p: Vec<String> = line.split('\t').map(unescape).collect();
        let n = p.len();
        match (p[0].as_str(), book) {
            ("U", _) if n > 1 => d.view_mode = count(&p[1]),
            ("S", _) if n > 2 => {
                let i = d.at(&p[1]);
                let k = &mut d.books[i];
                k.deaths = count(&p[2]);
                if n > 3 {
                    k.igt = count(&p[3]);
                }
                if n > 4 {
                    k.correction = signed(&p[4]);
                }
                book = Some(i);
                boss = None;
            }
            ("O", _) if n > 4 => {
                d.last = LastFight { save: p[1].clone(), key: p[2].clone(), result: p[3].clone(), when: count(&p[4]) };
            }
            ("T", Some(i)) if n > 1 => {
                d.books[i].total = Some(count(&p[1]));
                d.books[i].checked = n > 2 && count(&p[2]) > 0;
            }
            ("F", Some(i)) if n > 2 => {
                let beaten = p[2].split(',').filter_map(|f| f.parse().ok()).filter(|f| *f > 0).collect();
                d.books[i].record = Some(Record { journey: count(&p[1]), beaten });
            }
            ("B", Some(i)) if n > 9 => {
                let j = d.books[i].at(&p[1]);
                let b = &mut d.books[i].bosses[j];
                b.label = p[2].clone();
                b.short = p[3].clone();
                b.time = count(&p[4]);
                b.deaths = count(&p[5]);
                b.beaten = count(&p[6]) > 0;
                b.sure = count(&p[7]) > 0;
                b.first_seen = count(&p[8]);
                b.when = count(&p[9]);
                boss = Some(j);
            }
            ("W", Some(i)) if n > 3 => {
                if let Some(j) = boss {
                    let b: &mut crate::tracker::Entry = &mut d.books[i].bosses[j];
                    b.earlier.push(PastWin { time: count(&p[1]), deaths: count(&p[2]), when: count(&p[3]) });
                }
            }
            ("A", Some(i)) if n > 2 => {
                let alias = &mut d.books[i].alias;
                match alias.iter_mut().find(|a| a.from == p[1]) {
                    Some(a) => a.to = p[2].clone(),
                    None => alias.push(Alias { from: p[1].clone(), to: p[2].clone() }),
                }
            }
            _ => {}
        }
    }
    Some((serial, d))
}
