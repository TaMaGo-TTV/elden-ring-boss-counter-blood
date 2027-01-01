// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The Windows functions the counter uses, declared by hand so that no other package is needed.
//! The game process is only ever opened for reading.
#![allow(clippy::too_many_arguments)]

use std::ffi::c_void;
use std::ptr::{null, null_mut};

pub type Handle = usize;
pub type WndProc = extern "system" fn(Handle, u32, usize, isize) -> isize;

#[repr(C)]
pub struct ProcessEntry {
    size: u32,
    usage: u32,
    pub pid: u32,
    heap: usize,
    module: u32,
    threads: u32,
    parent: u32,
    priority: i32,
    flags: u32,
    pub name: [u16; 260],
}

#[repr(C)]
pub struct ModuleEntry {
    size: u32,
    module: u32,
    pid: u32,
    usage: [u32; 2],
    pub base: usize,
    len: u32,
    handle: usize,
    pub name: [u16; 256],
    pub path: [u16; 260],
}

#[repr(C)]
pub struct WndClass {
    pub style: u32,
    pub proc: WndProc,
    pub extra: [i32; 2],
    pub instance: Handle,
    pub icon: Handle,
    pub cursor: Handle,
    pub brush: Handle,
    pub menu: *const u16,
    pub name: *const u16,
}

#[repr(C)]
#[derive(Default)]
pub struct Msg {
    pub hwnd: Handle,
    pub message: u32,
    pub wparam: usize,
    pub lparam: isize,
    pub time: u32,
    pub at: [i32; 2],
    pub private: u32,
}

#[repr(C)]
pub struct TrayData {
    pub size: u32,
    pub hwnd: Handle,
    pub id: u32,
    pub flags: u32,
    pub callback: u32,
    pub icon: Handle,
    pub tip: [u16; 128],
    pub state: [u32; 2],
    pub info: [u16; 256],
    pub version: u32,
    pub title: [u16; 64],
    pub info_flags: u32,
    pub guid: [u32; 4],
    pub balloon_icon: Handle,
}

#[link(name = "user32")]
#[link(name = "gdi32")]
#[link(name = "shell32")]
#[link(name = "advapi32")]
#[link(name = "version")]
#[link(name = "winhttp")]
#[link(name = "bcrypt")]
unsafe extern "system" {
    // processes
    safe fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> Handle;
    fn Process32FirstW(h: Handle, e: *mut ProcessEntry) -> i32;
    fn Process32NextW(h: Handle, e: *mut ProcessEntry) -> i32;
    fn Module32FirstW(h: Handle, e: *mut ModuleEntry) -> i32;
    fn Module32NextW(h: Handle, e: *mut ModuleEntry) -> i32;
    pub safe fn OpenProcess(access: u32, inherit: i32, pid: u32) -> Handle;
    fn ReadProcessMemory(h: Handle, at: usize, buf: *mut c_void, n: usize, got: *mut usize) -> i32;
    pub safe fn CloseHandle(h: Handle) -> i32;
    pub safe fn WaitForSingleObject(h: Handle, ms: u32) -> u32;
    fn CreateMutexW(attr: *const c_void, owner: i32, name: *const u16) -> Handle;
    pub safe fn GetLastError() -> u32;
    fn GetFileVersionInfoSizeW(path: *const u16, zero: *mut u32) -> u32;
    fn GetFileVersionInfoW(path: *const u16, zero: u32, n: u32, buf: *mut c_void) -> i32;
    fn GetModuleHandleW(name: *const u16) -> Handle;
    pub safe fn GetTickCount64() -> u64;
    fn GetLocalTime(t: *mut [u16; 8]);
    fn SHGetFolderPathW(h: Handle, folder: i32, token: Handle, flags: u32, path: *mut u16) -> i32;
    fn ShellExecuteW(h: Handle, verb: *const u16, file: *const u16, args: *const u16, dir: *const u16, show: i32) -> usize;

    // autostart, only touched from the menu
    fn RegGetValueW(root: usize, key: *const u16, name: *const u16, flags: u32, kind: *mut u32, buf: *mut c_void, n: *mut u32) -> i32;
    fn RegSetKeyValueW(root: usize, key: *const u16, name: *const u16, kind: u32, data: *const c_void, n: u32) -> i32;
    fn RegDeleteKeyValueW(root: usize, key: *const u16, name: *const u16) -> i32;

    // looking for updates
    fn WinHttpOpen(agent: *const u16, access: u32, proxy: *const u16, bypass: *const u16, flags: u32) -> Handle;
    safe fn WinHttpSetTimeouts(h: Handle, resolve: i32, connect: i32, send: i32, receive: i32) -> i32;
    fn WinHttpConnect(session: Handle, host: *const u16, port: u16, zero: u32) -> Handle;
    fn WinHttpOpenRequest(connection: Handle, verb: *const u16, path: *const u16, version: *const u16, referrer: *const u16, accept: *const c_void, flags: u32) -> Handle;
    fn WinHttpSendRequest(h: Handle, headers: *const u16, n: u32, data: *const c_void, len: u32, total: u32, context: usize) -> i32;
    fn WinHttpReceiveResponse(h: Handle, zero: *mut c_void) -> i32;
    fn WinHttpQueryHeaders(h: Handle, what: u32, name: *const u16, buf: *mut c_void, n: *mut u32, index: *mut u32) -> i32;
    fn WinHttpReadData(h: Handle, buf: *mut c_void, n: u32, got: *mut u32) -> i32;
    safe fn WinHttpCloseHandle(h: Handle) -> i32;
    fn BCryptHash(algorithm: usize, secret: *const c_void, secret_len: u32, data: *const u8, n: u32, out: *mut u8, out_len: u32) -> i32;
    fn MessageBoxW(h: Handle, text: *const u16, title: *const u16, kind: u32) -> i32;

    // windows
    pub safe fn SetProcessDpiAwarenessContext(context: isize) -> i32;
    fn RegisterClassW(c: *const WndClass) -> u16;
    fn RegisterWindowMessageW(name: *const u16) -> u32;
    fn CreateWindowExW(ex: u32, class: *const u16, title: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: Handle, menu: Handle, inst: Handle, param: *const c_void) -> Handle;
    pub safe fn DefWindowProcW(h: Handle, m: u32, w: usize, l: isize) -> isize;
    fn FindWindowW(class: *const u16, title: *const u16) -> Handle;
    pub safe fn PostMessageW(h: Handle, m: u32, w: usize, l: isize) -> i32;
    fn MsgWaitForMultipleObjects(n: u32, handles: *const Handle, all: i32, ms: u32, mask: u32) -> u32;
    fn PeekMessageW(m: *mut Msg, h: Handle, lo: u32, hi: u32, remove: u32) -> i32;
    fn DispatchMessageW(m: *const Msg) -> isize;
    pub safe fn ShowWindow(h: Handle, how: i32) -> i32;
    pub safe fn SetWindowPos(h: Handle, after: isize, x: i32, y: i32, w: i32, ht: i32, flags: u32) -> i32;
    pub safe fn GetForegroundWindow() -> Handle;
    pub safe fn SetForegroundWindow(h: Handle) -> i32;
    fn GetWindowThreadProcessId(h: Handle, pid: *mut u32) -> u32;
    fn GetClientRect(h: Handle, r: *mut [i32; 4]) -> i32;
    fn ClientToScreen(h: Handle, p: *mut [i32; 2]) -> i32;
    pub safe fn GetAsyncKeyState(k: i32) -> i16;
    fn GetCursorPos(p: *mut [i32; 2]) -> i32;
    fn LoadIconW(inst: Handle, id: usize) -> Handle;
    fn Shell_NotifyIconW(what: u32, d: *const TrayData) -> i32;
    safe fn CreatePopupMenu() -> Handle;
    fn AppendMenuW(menu: Handle, flags: u32, id: usize, text: *const u16) -> i32;
    fn TrackPopupMenu(menu: Handle, flags: u32, x: i32, y: i32, zero: i32, h: Handle, rect: *const c_void) -> i32;
    safe fn DestroyMenu(menu: Handle) -> i32;
    fn SHQueryUserNotificationState(s: *mut i32) -> i32;

    // the picture of the overlay
    safe fn CreateCompatibleDC(h: Handle) -> Handle;
    safe fn DeleteDC(dc: Handle) -> i32;
    fn CreateDIBSection(dc: Handle, info: *const [u32; 10], usage: u32, bits: *mut *mut u32, section: Handle, offset: u32) -> Handle;
    safe fn SelectObject(dc: Handle, o: Handle) -> Handle;
    safe fn DeleteObject(o: Handle) -> i32;
    fn UpdateLayeredWindow(h: Handle, dst: Handle, at: *const [i32; 2], size: *const [i32; 2], dc: Handle, from: *const [i32; 2], key: u32, blend: *const [u8; 4], flags: u32) -> i32;
}

/// UTF-16 with the closing zero Windows wants.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// Text up to the closing zero. Control characters become spaces, spaces at the ends go.
pub fn narrow(w: &[u16]) -> String {
    let end = w.iter().position(|u| *u == 0).unwrap_or(w.len());
    let s: String = char::decode_utf16(w[..end].iter().copied())
        .map(|c| c.unwrap_or('\u{FFFD}'))
        .map(|c| if c < ' ' { ' ' } else { c })
        .collect();
    s.trim_matches(' ').to_string()
}

const NO_HANDLE: Handle = usize::MAX;

/// Every running process.
pub fn processes() -> Option<Vec<ProcessEntry>> {
    let h = CreateToolhelp32Snapshot(2, 0);
    if h == NO_HANDLE {
        return None;
    }
    let mut out = vec![];
    // SAFETY: plain data, `size` tells Windows how much room there is
    unsafe {
        let mut e: ProcessEntry = std::mem::zeroed();
        e.size = size_of::<ProcessEntry>() as u32;
        let mut more = Process32FirstW(h, &mut e);
        while more != 0 {
            out.push(std::ptr::read(&e));
            more = Process32NextW(h, &mut e);
        }
    }
    CloseHandle(h);
    Some(out)
}

/// Every module of a process.
pub fn modules(pid: u32) -> Vec<ModuleEntry> {
    let mut out = vec![];
    let h = CreateToolhelp32Snapshot(8, pid);
    if h == NO_HANDLE {
        return out;
    }
    // SAFETY: plain data, `size` tells Windows how much room there is
    unsafe {
        let mut e: ModuleEntry = std::mem::zeroed();
        e.size = size_of::<ModuleEntry>() as u32;
        let mut more = Module32FirstW(h, &mut e);
        while more != 0 {
            out.push(std::ptr::read(&e));
            more = Module32NextW(h, &mut e);
        }
    }
    CloseHandle(h);
    out
}

/// Copies memory of another process. False when not all of it could be read.
pub fn read_memory(h: Handle, at: u64, buf: &mut [u8]) -> bool {
    let mut got = 0;
    // SAFETY: Windows writes at most `buf.len()` bytes into our buffer and checks the other side itself
    unsafe { ReadProcessMemory(h, at as usize, buf.as_mut_ptr().cast(), buf.len(), &mut got) != 0 && got == buf.len() }
}

pub fn create_mutex(name: &str) -> Handle {
    // SAFETY: the name is zero-terminated
    unsafe { CreateMutexW(null(), 0, wide(name).as_ptr()) }
}

/// "2.7.2" from the version resource of a program.
pub fn file_version(path: &str) -> Option<String> {
    let name = wide(path);
    let mut zero = 0;
    // SAFETY: the buffer has the size Windows asked for
    let b = unsafe {
        let n = GetFileVersionInfoSizeW(name.as_ptr(), &mut zero);
        let mut b = vec![0u8; n as usize];
        if n == 0 || GetFileVersionInfoW(name.as_ptr(), 0, n, b.as_mut_ptr().cast()) == 0 {
            return None;
        }
        b
    };
    let at = b.chunks_exact(4).position(|c| c == 0xFEEF04BDu32.to_le_bytes())? * 4;
    let part = |i: usize| b.get(at + i..at + i + 2).map(|x| u16::from_le_bytes([x[0], x[1]]));
    Some(format!("{}.{}.{}", part(10)?, part(8)?, part(14)?))
}

pub fn local_time() -> [u16; 8] {
    let mut t = [0; 8];
    // SAFETY: SYSTEMTIME is eight 16-bit numbers
    unsafe { GetLocalTime(&mut t) };
    t
}

/// Opens a folder or a file with the program the user has chosen for it.
pub fn open(path: &str) {
    // SAFETY: both strings are zero-terminated
    unsafe { ShellExecuteW(0, wide("open").as_ptr(), wide(path).as_ptr(), null(), null(), 5) };
}

/// The user's folder for documents.
pub fn documents() -> Option<String> {
    let mut b = [0u16; 260];
    // SAFETY: the buffer has the size the function asks for
    let ok = unsafe { SHGetFolderPathW(0, 5, 0, 0, b.as_mut_ptr()) } == 0;
    ok.then(|| narrow(&b))
}

const HKCU: usize = 0xFFFF_FFFF_8000_0001;

/// Text value of the current user's registry.
pub fn registry_get(key: &str, name: &str) -> Option<String> {
    let mut b = vec![0u16; 1100];
    let mut n = (b.len() * 2) as u32;
    // SAFETY: `n` is the size of the buffer in bytes, 2 allows text only
    let e = unsafe { RegGetValueW(HKCU, wide(key).as_ptr(), wide(name).as_ptr(), 2, null_mut(), b.as_mut_ptr().cast(), &mut n) };
    (e == 0).then(|| narrow(&b))
}

/// Sets a text value, `None` removes it. Answers the Windows error code.
pub fn registry_set(key: &str, name: &str, value: Option<&str>) -> i32 {
    let (key, name) = (wide(key), wide(name));
    // SAFETY: zero-terminated strings, the size is given in bytes
    unsafe {
        match value.map(wide) {
            Some(v) => RegSetKeyValueW(HKCU, key.as_ptr(), name.as_ptr(), 1, v.as_ptr().cast(), (v.len() * 2) as u32),
            None => RegDeleteKeyValueW(HKCU, key.as_ptr(), name.as_ptr()),
        }
    }
}

struct Web(Handle);

impl Web {
    fn new(h: Handle) -> Result<Web, String> {
        if h == 0 { Err(format!("network error {}", GetLastError())) } else { Ok(Web(h)) }
    }
}

impl Drop for Web {
    fn drop(&mut self) {
        WinHttpCloseHandle(self.0);
    }
}

/// Loads an address with at most `limit` bytes. Windows checks the certificate and follows redirects,
/// but never from https to http.
pub fn download(url: &str, limit: usize) -> Result<Vec<u8>, String> {
    let (secure, rest) = match url.strip_prefix("https://") {
        Some(rest) => (true, rest),
        None => (false, url.strip_prefix("http://").ok_or("unknown kind of address")?),
    };
    let (host, path) = rest.split_once('/').ok_or("address without a path")?;
    let (host, port) = match host.split_once(':') {
        Some((host, port)) => (host, port.parse().map_err(|_| "bad port")?),
        None => (host, if secure { 443 } else { 80 }),
    };
    let check = |ok: i32| if ok == 0 { Err(format!("network error {}", GetLastError())) } else { Ok(()) };
    let agent = wide(concat!("EldenRingBossCounter/", env!("CARGO_PKG_VERSION")));
    let mut out = vec![];
    // SAFETY: all strings are zero-terminated and outlive the calls, sizes match the buffers
    unsafe {
        let session = Web::new(WinHttpOpen(agent.as_ptr(), 4, null(), null(), 0))?;
        WinHttpSetTimeouts(session.0, 10000, 10000, 10000, 30000);
        let connection = Web::new(WinHttpConnect(session.0, wide(host).as_ptr(), port, 0))?;
        let (verb, path) = (wide("GET"), wide(&format!("/{path}")));
        let flags = if secure { 0x0080_0000 } else { 0 };
        let request =
            Web::new(WinHttpOpenRequest(connection.0, verb.as_ptr(), path.as_ptr(), null(), null(), null(), flags))?;
        check(WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0))?;
        check(WinHttpReceiveResponse(request.0, null_mut()))?;
        let (mut status, mut n) = (0u32, 4);
        check(WinHttpQueryHeaders(request.0, 0x2000_0013, null(), (&raw mut status).cast(), &mut n, null_mut()))?;
        if status != 200 {
            return Err(format!("the server answers {status}"));
        }
        let mut part = vec![0u8; 65536];
        loop {
            let mut got = 0;
            check(WinHttpReadData(request.0, part.as_mut_ptr().cast(), part.len() as u32, &mut got))?;
            if got == 0 {
                return Ok(out);
            }
            out.extend(&part[..got as usize]);
            if out.len() > limit {
                return Err("the file is too large".to_string());
            }
        }
    }
}

/// SHA-256 as lowercase hex, empty if Windows refuses.
pub fn sha256(data: &[u8]) -> String {
    let mut out = [0u8; 32];
    // SAFETY: 0x41 stands for SHA-256, the sizes match the buffers
    let e = unsafe { BCryptHash(0x41, null(), 0, data.as_ptr(), data.len() as u32, out.as_mut_ptr(), 32) };
    if e == 0 { out.iter().map(|b| format!("{b:02x}")).collect() } else { String::new() }
}

/// A question with yes and no, in front of the other windows.
pub fn ask(title: &str, text: &str) -> bool {
    // SAFETY: zero-terminated strings; yes/no, question mark, to the front, topmost
    unsafe { MessageBoxW(0, wide(text).as_ptr(), wide(title).as_ptr(), 0x50024) == 6 }
}

pub fn tell(title: &str, text: &str) {
    // SAFETY: zero-terminated strings; OK, exclamation mark, to the front, topmost
    unsafe { MessageBoxW(0, wide(text).as_ptr(), wide(title).as_ptr(), 0x50030) };
}

/// An invisible window for the overlay: layered, click-through, topmost, no taskbar button, never active.
pub fn create_overlay(class: &str, title: &str, proc: WndProc) -> Handle {
    let (class, title) = (wide(class), wide(title));
    // SAFETY: the strings outlive the calls, Windows copies the class
    unsafe {
        let instance = GetModuleHandleW(null());
        let c = WndClass { style: 0, proc, extra: [0; 2], instance, icon: 0, cursor: 0, brush: 0, menu: null(), name: class.as_ptr() };
        RegisterClassW(&c);
        CreateWindowExW(0x080800A8, class.as_ptr(), title.as_ptr(), 0x80000000, 0, 0, 10, 10, 0, 0, instance, null())
    }
}

pub fn find_window(class: &str) -> Handle {
    // SAFETY: the name is zero-terminated
    unsafe { FindWindowW(wide(class).as_ptr(), null()) }
}

pub fn register_message(name: &str) -> u32 {
    // SAFETY: the name is zero-terminated
    unsafe { RegisterWindowMessageW(wide(name).as_ptr()) }
}

/// Icon 1 of this program.
pub fn own_icon() -> Handle {
    // SAFETY: a small number instead of a name is allowed here
    unsafe { LoadIconW(GetModuleHandleW(null()), 1) }
}

/// Sleeps until a message arrives or the time is up.
pub fn wait_for_message(ms: u32) {
    // SAFETY: no handles are passed
    unsafe { MsgWaitForMultipleObjects(0, null(), 0, ms, 0x4FF) };
}

pub fn next_message() -> Option<Msg> {
    let mut m = Msg::default();
    // SAFETY: Windows fills the structure
    (unsafe { PeekMessageW(&mut m, 0, 0, 0, 1) } != 0).then_some(m)
}

pub fn dispatch(m: &Msg) {
    // SAFETY: the message comes from `next_message`
    unsafe { DispatchMessageW(m) };
}

pub fn window_process(h: Handle) -> u32 {
    let mut pid = 0;
    // SAFETY: Windows writes one number
    unsafe { GetWindowThreadProcessId(h, &mut pid) };
    pid
}

/// Left, top, width and height of the inside of a window on the screen.
pub fn client_area(h: Handle) -> Option<[i32; 4]> {
    let (mut r, mut p) = ([0; 4], [0; 2]);
    // SAFETY: RECT is four numbers, POINT is two
    let ok = unsafe { GetClientRect(h, &mut r) != 0 && ClientToScreen(h, &mut p) != 0 };
    ok.then_some([p[0], p[1], r[2], r[3]])
}

pub fn tray(what: u32, d: &TrayData) {
    // SAFETY: `size` is set to the size of the structure
    unsafe { Shell_NotifyIconW(what, d) };
}

/// One line of a menu: number, text, tick. An empty text is a separator.
pub type Item<'a> = (usize, &'a str, bool);

/// Shows a menu at the mouse and answers the chosen number, 0 for none.
pub fn show_menu(h: Handle, items: &[Item]) -> usize {
    let m = CreatePopupMenu();
    let mut p = [0; 2];
    // SAFETY: the texts are zero-terminated and copied by Windows
    let chosen = unsafe {
        for (id, text, tick) in items {
            let flags = if text.is_empty() { 0x800 } else { 8 * u32::from(*tick) };
            AppendMenuW(m, flags, *id, wide(text).as_ptr());
        }
        GetCursorPos(&mut p);
        SetForegroundWindow(h);
        TrackPopupMenu(m, 0x180, p[0], p[1], 0, h, null())
    };
    DestroyMenu(m);
    chosen as usize
}

/// Something draws in exclusive fullscreen.
pub fn exclusive_fullscreen() -> bool {
    let mut s = 0;
    // SAFETY: Windows writes one number
    unsafe { SHQueryUserNotificationState(&mut s) == 0 && s == 3 }
}

/// A picture Windows can put on the screen: 32 bits, premultiplied alpha.
pub struct Bitmap {
    dc: Handle,
    handle: Handle,
    empty: Handle,
    bits: *mut u32,
    pub w: usize,
    pub h: usize,
}

impl Bitmap {
    pub fn new(w: usize, h: usize) -> Option<Bitmap> {
        let dc = CreateCompatibleDC(0);
        // top-down, one plane, 32 bits
        let info = [40, w as u32, (h as i32).wrapping_neg() as u32, 0x0020_0001, 0, 0, 0, 0, 0, 0];
        let mut bits = null_mut();
        // SAFETY: BITMAPINFOHEADER is forty bytes, `bits` receives w * h pixels that live as long as the bitmap
        let handle = unsafe { CreateDIBSection(dc, &info, 0, &mut bits, 0, 0) };
        if handle == 0 || bits.is_null() {
            DeleteDC(dc);
            return None;
        }
        let empty = SelectObject(dc, handle);
        Some(Bitmap { dc, handle, empty, bits, w, h })
    }

    pub fn pixels(&mut self) -> &mut [u32] {
        // SAFETY: the bitmap owns w * h pixels at `bits`
        unsafe { std::slice::from_raw_parts_mut(self.bits, self.w * self.h) }
    }

    /// Shows the picture in the window `h` with its corner at `at`.
    pub fn show(&self, h: Handle, at: [i32; 2]) -> bool {
        let size = [self.w as i32, self.h as i32];
        // SAFETY: all pointers are to local values
        unsafe { UpdateLayeredWindow(h, 0, &at, &size, self.dc, &[0, 0], 0, &[0, 0, 255, 1], 2) != 0 }
    }
}

impl Drop for Bitmap {
    fn drop(&mut self) {
        SelectObject(self.dc, self.empty);
        DeleteObject(self.handle);
        DeleteDC(self.dc);
    }
}
