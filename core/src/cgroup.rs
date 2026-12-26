// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Which app a process belongs to by systemd units; https://systemd.io/DESKTOP_ENVIRONMENTS/

/// Possible .desktop names, most likely first; empty = not in any app
pub fn candidates(cgroup: &str) -> Vec<String> {
    // "0::/..." is the unified hierarchy, older systems use "name=systemd"
    let path = cgroup.lines().find_map(|r| r.strip_prefix("0::")).or_else(|| cgroup.lines().find_map(|r| r.split_once("name=systemd:").map(|c| c.1)));
    let Some(path) = path else { return vec![] };
    // Apps may make own subgroups (Konsole per tab), the last known one decides
    path.rsplit('/').map(unit).find(|k| !k.is_empty()).unwrap_or_default()
}

fn unit(j: &str) -> Vec<String> {
    let (stem, service) = match (j.strip_suffix(".scope"), j.strip_suffix(".service")) {
        (Some(k), _) => (k, false),
        (_, Some(k)) => (k, true),
        _ => return vec![],
    };
    if let Some(s) = stem.strip_prefix("snap.") {
        // snap.firefox.firefox-<uuid> or .<uuid> maps to firefox_firefox.desktop
        let mut c = s.splitn(3, '.');
        let (Some(bundle), Some(program)) = (c.next(), c.next()) else { return vec![] };
        let program = if c.next().is_none() { without_uuid(program) } else { program };
        return vec![format!("{bundle}_{program}")];
    }
    let Some(k) = stem.strip_prefix("app-") else { return vec![] };
    let k = if service { k.rsplit_once('@').map_or(k, |c| c.0) } else { k.rsplit_once('-').map_or(k, |c| c.0) };
    if k.is_empty() {
        return vec![];
    }
    let mut v = vec![unescape(k)];
    if let Some((_, without_launcher)) = k.split_once('-') {
        v.push(unescape(without_launcher));
    }
    v
}

fn without_uuid(s: &str) -> &str {
    // The uuid itself has four dashes
    let mut k = s;
    for _ in 0..5 {
        match k.rsplit_once('-') {
            Some((z, end)) if !end.is_empty() && end.bytes().all(|b| b.is_ascii_hexdigit()) => k = z,
            _ => break,
        }
    }
    k
}

/// systemd writes special characters as \x2d
fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let (mut v, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        if b[i] == b'\\' && b.get(i + 1) == Some(&b'x') {
            if let Some(z) = s.get(i + 2..i + 4).and_then(|h| u8::from_str_radix(h, 16).ok()) {
                v.push(z);
                i += 4;
                continue;
            }
        }
        v.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&v).into_owned()
}
