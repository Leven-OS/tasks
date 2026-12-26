// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
use std::fs::File;
use std::io::Read;
use std::path::Path;

/// Read a small file into a reused buffer; /proc files report no size
pub fn load<'a>(path: &Path, memory: &'a mut Vec<u8>) -> Option<&'a [u8]> {
    let mut f = File::open(path).ok()?;
    if memory.len() < 4096 {
        memory.resize(4096, 0);
    }
    let mut n = 0;
    loop {
        match f.read(&mut memory[n..]) {
            Ok(0) => return Some(&memory[..n]),
            Ok(k) => n += k,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return None,
        }
        if n == memory.len() {
            memory.resize(n * 2, 0);
        }
    }
}
pub fn load_text(path: &Path) -> Option<String> {
    Some(String::from_utf8_lossy(&std::fs::read(path).ok()?).into_owned())
}

#[derive(Debug, PartialEq)]
pub struct Stat<'a> {
    pub name: &'a [u8],
    pub status: u8,
    pub owner: i32,
    pub kernel_thread: bool,
    pub time: u64,
    pub start: u64,
}

/// The process name may contain spaces and parentheses, so find the last one
pub fn stat(b: &[u8]) -> Option<Stat<'_>> {
    let od = b.iter().position(|&z| z == b'(')?;
    let to_ = b.iter().rposition(|&z| z == b')')?;
    let remainder = std::str::from_utf8(b.get(to_ + 2..)?).ok()?;
    let mut p = remainder.split_ascii_whitespace();
    let status = p.next()?.bytes().next()?;
    let owner = p.next()?.parse().ok()?;
    let flags: u64 = p.nth(4)?.parse().ok()?;
    let user_time: u64 = p.nth(4)?.parse().ok()?;
    let system: u64 = p.next()?.parse().ok()?;
    let start = p.nth(6)?.parse().ok()?;
    const PF_KTHREAD: u64 = 0x0020_0000;
    Some(Stat { name: b.get(od + 1..to_)?, status, owner, kernel_thread: flags & PF_KTHREAD != 0, time: user_time + system, start })
}

/// Proportional memory (PSS) in bytes from smaps_rollup
pub fn pss(b: &[u8]) -> Option<u64> {
    std::str::from_utf8(b).ok()?.lines().find_map(|r| r.strip_prefix("Pss:")?.split_ascii_whitespace().next()?.parse::<u64>().ok()).map(|k| k * 1024)
}

/// Fallback without PSS access: resident minus shared from statm
pub fn own_memory(b: &[u8], page: u64) -> Option<u64> {
    let mut p = std::str::from_utf8(b).ok()?.split_ascii_whitespace();
    let resident: u64 = p.nth(1)?.parse().ok()?;
    let shared_pages: u64 = p.next()?.parse().ok()?;
    Some(resident.saturating_sub(shared_pages) * page)
}

/// Bytes really read and written to disk, minus cancelled writes
pub fn disk(b: &[u8]) -> Option<u64> {
    let t = std::str::from_utf8(b).ok()?;
    let h = |key: &str| t.lines().find_map(|r| r.strip_prefix(key)?.trim().parse::<u64>().ok());
    Some(h("read_bytes:")? + h("write_bytes:")?.saturating_sub(h("cancelled_write_bytes:").unwrap_or(0)))
}

pub fn uid(status: &str) -> Option<u32> {
    status.lines().find_map(|r| r.strip_prefix("Uid:"))?.split_ascii_whitespace().next()?.parse().ok()
}

pub fn user_name(uid: u32) -> String {
    let mut p: libc::passwd = unsafe { std::mem::zeroed() };
    let mut memory = vec![0; 4096];
    let mut found_length = std::ptr::null_mut();
    // SAFETY: all pointers refer to live variables, the buffer length matches
    let error = unsafe { libc::getpwuid_r(uid, &mut p, memory.as_mut_ptr(), memory.len(), &mut found_length) };
    if error != 0 || found_length.is_null() {
        return uid.to_string();
    }
    // SAFETY: pw_name points into pamet, which is still alive
    unsafe { std::ffi::CStr::from_ptr(p.pw_name) }.to_string_lossy().into_owned()
}

pub fn key(s: &str) -> String {
    use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};
    s.nfd().filter(|z| !is_combining_mark(*z)).flat_map(char::to_lowercase).collect()
}
