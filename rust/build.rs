// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Packs the icon and the version details into the program, without a resource compiler.

use std::{env, fs, path::Path};

fn pad(b: &mut Vec<u8>) {
    while b.len() % 4 != 0 {
        b.push(0);
    }
}

fn utf16(s: &str) -> Vec<u8> {
    s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}

/// One resource: kind and name are numbers.
fn resource(out: &mut Vec<u8>, kind: u16, name: u16, flags: u16, language: u16, data: &[u8]) {
    for n in [data.len() as u32, 32, 0xFFFF | u32::from(kind) << 16, 0xFFFF | u32::from(name) << 16, 0] {
        out.extend(n.to_le_bytes());
    }
    out.extend(flags.to_le_bytes());
    out.extend(language.to_le_bytes());
    out.extend([0; 8]);
    out.extend(data);
    pad(out);
}

/// One block of the version details. `units`: length of the value, text is counted in characters.
fn block(key: &str, text: bool, units: usize, value: &[u8], children: &[Vec<u8>]) -> Vec<u8> {
    let mut b = vec![0, 0];
    b.extend((units as u16).to_le_bytes());
    b.extend(u16::from(text).to_le_bytes());
    b.extend(utf16(key));
    pad(&mut b);
    b.extend(value);
    for c in children {
        pad(&mut b);
        b.extend(c);
    }
    let n = (b.len() as u16).to_le_bytes();
    b[..2].copy_from_slice(&n);
    b
}

fn version_info() -> Vec<u8> {
    let version = env::var("CARGO_PKG_VERSION").unwrap();
    let n: Vec<u32> = version.split('.').map(|x| x.parse().unwrap()).collect();
    let (high, low) = (n[0] << 16 | n[1], n[2] << 16);
    // VS_FIXEDFILEINFO: a Windows program
    let fixed: Vec<u8> =
        [0xFEEF04BD, 0x10000, high, low, high, low, 0x3F, 0, 0x40004, 1, 0, 0, 0].into_iter().flat_map(u32::to_le_bytes).collect();
    let strings: Vec<Vec<u8>> = [
        ("FileDescription", "Boss Counter for Elden Ring (Rust)"),
        ("FileVersion", &version),
        ("LegalCopyright", "Copyright (c) 2026 kolozmieczem, MPL-2.0"),
        ("ProductName", "Elden Ring Boss Counter"),
        ("ProductVersion", &version),
    ]
    .iter()
    .map(|(k, v)| block(k, true, v.encode_utf16().count() + 1, &utf16(v), &[]))
    .collect();
    let table = block("040904B0", true, 0, &[], &strings);
    let translation = block("Translation", false, 4, &[0x09, 0x04, 0xB0, 0x04], &[]);
    block(
        "VS_VERSION_INFO",
        false,
        fixed.len(),
        &fixed,
        &[block("StringFileInfo", true, 0, &[], &[table]), block("VarFileInfo", true, 0, &[], &[translation])],
    )
}

fn main() {
    let icon_path = "../res/icon.ico";
    println!("cargo:rerun-if-changed={icon_path}");
    println!("cargo:rerun-if-changed=build.rs");
    let icon = fs::read(icon_path).expect("res/icon.ico");
    let mut out = vec![];
    resource(&mut out, 0, 0, 0, 0, &[]);
    let count = u16::from_le_bytes([icon[4], icon[5]]);
    let mut group = icon[..6].to_vec();
    for i in 0..count {
        let e = &icon[6 + 16 * i as usize..][..16];
        let number = |at: usize| u32::from_le_bytes(e[at..at + 4].try_into().unwrap()) as usize;
        resource(&mut out, 3, i + 1, 0x1010, 0x409, &icon[number(12)..][..number(8)]);
        group.extend(&e[..12]);
        group.extend((i + 1).to_le_bytes());
    }
    resource(&mut out, 14, 1, 0x1030, 0x409, &group);
    resource(&mut out, 16, 1, 0x30, 0x409, &version_info());
    let file = Path::new(&env::var("OUT_DIR").unwrap()).join("app.res");
    fs::write(&file, out).unwrap();
    println!("cargo:rustc-link-arg-bins={}", file.display());
}
