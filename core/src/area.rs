// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    pub id: Arc<str>,
    pub label: String,
    pub icon: String,
    pub program: String,
    /// Number of fixed command arguments; none means the program's main launcher
    pub parameter_count: usize,
    pub concealed: bool,
    pub terminal: bool,
}

/// Programs that only launch something else and cannot identify an app
const LAUNCHERS: &[&str] = &[
    "sh", "bash", "dash", "zsh", "fish", "env", "sudo", "pkexec", "python", "perl", "ruby", "java", "node", "electron", "gjs", "flatpak", "snap", "bwrap",
    "xdg-open", "kde-open", "gio", "kioclient", "kcmshell6", "dbus-send", "dbus-launch", "gapplication", "wine", "mono", "qdbus", "qdbus6", "systemctl", "xterm", "test", "true", "false",
];
pub fn is_launcher(program: &str) -> bool {
    LAUNCHERS.contains(&program.trim_end_matches(|z: char| z.is_ascii_digit() || z == '.')) || LAUNCHERS.contains(&program)
}
pub fn base(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

pub fn parsing(id: &str, text: &str, language: &str) -> Option<Record> {
    let short_code = language.split(['_', '.', '@']).next().unwrap_or("");
    let without_codeset = language.split('.').next().unwrap_or("");
    let (mut label, mut precision) = (String::new(), 0);
    let mut z = Record { id: id.into(), label: String::new(), icon: String::new(), program: String::new(), parameter_count: 0, concealed: false, terminal: false };
    let mut inside = false;
    for r in text.lines().map(str::trim) {
        if r.starts_with('[') {
            inside = r == "[Desktop Entry]";
            continue;
        }
        let Some((k, h)) = r.split_once('=').filter(|_| inside) else { continue };
        let (k, h) = (k.trim(), h.trim());
        match k {
            "Type" if h != "Application" => return None,
            "Hidden" if h == "true" => return None,
            "NoDisplay" => z.concealed = h == "true",
            "Terminal" => z.terminal = h == "true",
            "Icon" => z.icon = h.into(),
            "Exec" => {
                let mut parts = h.split_whitespace().map(|c| c.trim_matches('"')).skip_while(|c| *c == "env" || c.ends_with("/env") || (c.contains('=') && !c.starts_with('/')));
                z.program = base(parts.next().unwrap_or("")).into();
                z.parameter_count = parts.filter(|c| !c.starts_with('%')).count();
            }
            _ => {
                let p = if k == "Name" { 1 } else { match k.strip_prefix("Name[").and_then(|k| k.strip_suffix(']')) { Some(j) if j == without_codeset => 3, Some(j) if j == short_code => 2, _ => 0 } };
                if p > precision {
                    precision = p;
                    label = h.into();
                }
            }
        }
    }
    z.label = label;
    (!z.label.is_empty()).then_some(z)
}

pub struct TextLookup {
    folders: Vec<PathBuf>,
    changed: Vec<Option<SystemTime>>,
    language: String,
    by_id: HashMap<Arc<str>, Record>,
    by_program: HashMap<String, Arc<str>>,
}

impl TextLookup {
    pub fn fresh(folders: Vec<PathBuf>, language: &str) -> Self {
        let mut r = TextLookup { folders, changed: vec![], language: language.into(), by_id: HashMap::new(), by_program: HashMap::new() };
        r.restore();
        r
    }
    pub fn system_folders() -> Vec<PathBuf> {
        let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
        let personal_folder = std::env::var_os("XDG_DATA_HOME").filter(|s| !s.is_empty()).map(PathBuf::from).unwrap_or_else(|| home.join(".local/share"));
        let shared_reason = std::env::var("XDG_DATA_DIRS").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| "/usr/local/share:/usr/share".into());
        std::iter::once(personal_folder).chain(shared_reason.split(':').map(PathBuf::from)).map(|s| s.join("applications")).collect()
    }
    pub fn restore(&mut self) -> bool {
        let ted: Vec<_> = self.folders.iter().map(|s| std::fs::metadata(s).and_then(|m| m.modified()).ok()).collect();
        if ted == self.changed {
            return false;
        }
        self.changed = ted;
        let mut by_id = HashMap::new();
        for s in &self.folders {
            walk(s, "", 0, &self.language, &mut by_id);
        }
        self.by_program.clear();
        let mut order: Vec<&Record> = by_id.values().flatten().filter(|z| !z.concealed && !z.terminal && !z.program.is_empty() && !is_launcher(&z.program)).collect();
        order.sort_by(|a, b| (a.parameter_count, a.id.len(), &a.id).cmp(&(b.parameter_count, b.id.len(), &b.id)));
        for z in order {
            self.by_program.entry(z.program.clone()).or_insert_with(|| z.id.clone());
        }
        self.by_id = by_id.into_iter().filter_map(|(id, z)| Some((id, z?))).collect();
        true
    }
    pub fn by_id(&self, id: &str) -> Option<&Record> {
        self.by_id.get(id)
    }
    pub fn by_program(&self, program: &str) -> Option<&Arc<str>> {
        self.by_program.get(program)
    }
}

/// None in the map = hidden by a user entry, the system one is not used
fn walk(folder: &Path, prefix: &str, depth: u8, language: &str, destination: &mut HashMap<Arc<str>, Option<Record>>) {
    let Ok(contents) = std::fs::read_dir(folder) else { return };
    for p in contents.flatten() {
        let name = p.file_name().to_string_lossy().into_owned();
        let c = p.path();
        if let Some(stem) = name.strip_suffix(".desktop") {
            let id: Arc<str> = format!("{prefix}{stem}").into();
            if !destination.contains_key(&id) {
                if let Some(t) = crate::reading::load_text(&c) {
                    let z = parsing(&id, &t, language);
                    destination.insert(id, z);
                }
            }
        } else if depth < 3 && c.is_dir() {
            walk(&c, &format!("{prefix}{name}-"), depth + 1, language, destination);
        }
    }
}
