// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The statistics of all characters as one web page. The page does all the work itself, it only gets
//! the results the way they are saved.

use crate::{FONT, bosses, storage, tracker::Data};

static PAGE: &str = include_str!("../../res/export.html");

fn base64(data: &[u8]) -> String {
    let digits = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = c.iter().fold(0, |n, b| n << 8 | u32::from(*b)) << (8 * (3 - c.len()));
        for i in 0..4 {
            o.push(if i > c.len() { '=' } else { digits[(n >> (18 - 6 * i) & 63) as usize] as char });
        }
    }
    o
}

pub fn page(data: &Data, when: &str) -> String {
    PAGE.replace("%FONT%", &base64(FONT))
        .replace("%WHEN%", when)
        .replace("%VERSION%", env!("CARGO_PKG_VERSION"))
        .replace("%LIST%", bosses::LIST)
        // last, so that no name is taken for one of the places above
        .replace("%DATA%", &storage::text(data).replace('<', "\\l"))
}

#[cfg(test)]
#[test]
fn known_base64() {
    for (plain, coded) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foobar", "Zm9vYmFy")] {
        assert_eq!(base64(plain.as_bytes()), coded);
    }
}
