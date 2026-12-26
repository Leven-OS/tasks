// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
use crate::area::{is_launcher, base, TextLookup};
use crate::{cgroup, reading};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const PROTECTED_LIST: &[&str] = &[
    "systemd", "init", "(sd-pam)", "dbus-daemon", "dbus-broker", "dbus-broker-launch", "dbus-broker-lau", "dbus-run-session", "kwin_wayland", "kwin_wayland_wrapper", "kwin_x11", "leven-shell", "plasmashell", "plasma_session",
    "startplasma-wayland", "startplasma-x11", "ksmserver", "kded6", "kglobalacceld", "Xwayland", "Xorg", "pipewire", "pipewire-pulse", "wireplumber", "gnome-shell", "sddm", "sddm-helper",
    "plasmalogin", "gdm", "systemd-logind", "login", "kscreenlocker_greet", "xdg-desktop-portal", "xdg-desktop-portal-kde", "polkit-kde-authentication-agent-1",
];
fn protected_flag(pid: i32, exe: &str, comm: &str) -> bool {
    // comm is at most 15 chars and writable by the program, so the real file counts too
    pid == 1 || PROTECTED_LIST.iter().any(|c| *c == exe || (c.get(..15).unwrap_or(c) == comm && (exe.is_empty() || exe == comm)))
}

#[derive(Debug, Clone)]
pub struct Process {
    pub pid: i32,
    pub start: u64,
    pub owner: i32,
    pub comm: Vec<u8>,
    pub name: Arc<str>,
    pub key: Arc<str>,
    pub command: Arc<str>,
    pub uid: u32,
    pub user_time: Arc<str>,
    pub zombie: bool,
    pub kernel_thread: bool,
    pub is_protected: bool,
    pub from_group: Option<Arc<str>>,
    pub from_program: Option<Arc<str>>,
    pub app: Option<Arc<str>>,
    pub time: u64,
    pub cpu: f64,
    pub memory: u64,
    pss: Option<u64>,
    pub disk: Option<f64>,
    total_disk: Option<(u64, f64)>,
    seen: u32,
    tick: u32,
    pub sorting: [f64; 3],
}

pub struct Processes {
    proc: PathBuf,
    pub ja: u32,
    pub map: HashMap<i32, Process>,
    users: HashMap<u32, Arc<str>>,
    tick: u32,
    when: Option<f64>,
    memory: Vec<u8>,
    ticks_per_second: f64,
    page: u64,
}

impl Processes {
    pub fn newer(proc: &Path) -> Self {
        Processes {
            proc: proc.into(), ja: rustix::process::getuid().as_raw(), map: HashMap::new(), users: HashMap::new(), tick: 0, when: None, memory: vec![],
            ticks_per_second: rustix::param::clock_ticks_per_second() as f64, page: rustix::param::page_size() as u64,
        }
    }

    /// ted = seconds from any steady origin, jader = cores the load is divided by
    pub fn measure(&mut self, ted: f64, cores: usize, text_lookup: &TextLookup, is_registry_new: bool) {
        self.tick = self.tick.wrapping_add(1);
        // After a long gap (hidden window) start over, an average would mislead
        let dt = self.when.map(|k| ted - k).filter(|d| *d > 0.02 && *d < 10.0);
        self.when = Some(ted);
        let Ok(contents) = std::fs::read_dir(&self.proc) else { return };
        for p in contents.flatten() {
            let Some(pid) = p.file_name().to_str().and_then(|j| j.parse::<i32>().ok()) else { continue };
            self.one(pid, ted, dt, cores, text_lookup, is_registry_new);
        }
        let tick = self.tick;
        self.map.retain(|_, p| p.tick == tick);
        self.group_entries();
    }

    fn one(&mut self, pid: i32, ted: f64, dt: Option<f64>, cores: usize, text_lookup: &TextLookup, is_registry_new: bool) {
        let folder = self.proc.join(pid.to_string());
        let mut memory = std::mem::take(&mut self.memory);
        let read_count = reading::load(&folder.join("stat"), &mut memory).and_then(reading::stat).map(|s| (s.name.to_vec(), s.status, s.owner, s.kernel_thread, s.time, s.start));
        if let Some((comm, status, owner, kernel_thread, time, start)) = read_count {
            // The same pid with another start is another process
            let old = self.map.remove(&pid).filter(|p| p.start == start);
            let fresh = old.is_none();
            let mut p = old.unwrap_or_else(|| Process {
                pid, start, owner, comm: vec![], name: "".into(), key: "".into(), command: "".into(), uid: 0, user_time: "".into(), zombie: false, kernel_thread, is_protected: false,
                from_group: None, from_program: None, app: None, time, cpu: 0.0, memory: 0, pss: None, disk: None, total_disk: None, seen: 0, tick: 0, sorting: [0.0; 3],
            });
            p.owner = owner;
            p.zombie = matches!(status, b'Z' | b'X');
            p.tick = self.tick;
            // A new process forks, execs and joins its cgroup later, so identity is rechecked
            if p.seen < 3 || p.comm != comm || is_registry_new || (self.tick.wrapping_add(pid as u32)) % 16 == 0 {
                p.comm = comm;
                self.identity(&mut p, &folder, text_lookup, &mut memory);
            }
            p.seen = p.seen.saturating_add(1);
            let was_running = time != p.time;
            if let (Some(dt), false) = (dt, fresh) {
                let workload = (time.saturating_sub(p.time) as f64 / self.ticks_per_second / dt / cores.max(1) as f64).min(1.0);
                p.cpu = if workload == 0.0 && p.cpu < 0.0005 { 0.0 } else { (p.cpu + workload) / 2.0 };
            } else if dt.is_none() {
                p.cpu = 0.0;
            }
            p.time = time;
            // PSS walks all pages: own processes only, now and then, spread across measurements
            if !kernel_thread && p.uid == self.ja && (p.seen <= 1 || (self.tick.wrapping_add(pid as u32)) % 8 == 0) {
                p.pss = reading::load(&folder.join("smaps_rollup"), &mut memory).and_then(reading::pss);
                if let Some(x) = p.pss {
                    p.memory = x;
                }
            }
            // Idle ones read nothing; time is in hundredths so short runs are sometimes rechecked
            if !kernel_thread && (was_running || fresh || dt.is_none() || p.disk.is_some_and(|d| d > 0.0) || (self.tick.wrapping_add(pid as u32)) % 5 == 0) {
                p.memory = p.pss.unwrap_or_else(|| reading::load(&folder.join("statm"), &mut memory).and_then(|b| reading::own_memory(b, self.page)).unwrap_or(0));
                let total = if p.uid == self.ja { reading::load(&folder.join("io"), &mut memory).and_then(reading::disk) } else { None };
                p.disk = total.map(|c| match p.total_disk {
                    Some((d, k)) if ted > k && ted - k < 10.0 => c.saturating_sub(d) as f64 / (ted - k),
                    _ => 0.0,
                });
                p.total_disk = total.map(|c| (c, ted));
            }
            self.map.insert(pid, p);
        }
        self.memory = memory;
    }

    fn identity(&mut self, p: &mut Process, folder: &Path, text_lookup: &TextLookup, memory: &mut Vec<u8>) {
        let comm = String::from_utf8_lossy(&p.comm).into_owned();
        p.uid = reading::load_text(&folder.join("status")).as_deref().and_then(reading::uid).unwrap_or(u32::MAX);
        p.user_time = self.users.entry(p.uid).or_insert_with(|| reading::user_name(p.uid).into()).clone();
        if p.kernel_thread {
            p.name = comm.as_str().into();
            p.key = reading::key(&comm).into();
            return;
        }
        let text_line = reading::load(&folder.join("cmdline"), memory).map(|b| String::from_utf8_lossy(&b[..b.len().min(8192)]).into_owned()).unwrap_or_default();
        let parts: Vec<&str> = text_line.split('\0').filter(|c| !c.is_empty()).collect();
        let exe = std::fs::read_link(folder.join("exe")).ok().map(|c| base(c.to_string_lossy().trim_end_matches(" (deleted)")).to_owned()).unwrap_or_default();
        // A program may rewrite its command line, so the file name ends at the first space
        let first = base(parts.first().and_then(|c| c.split(' ').next()).unwrap_or("")).trim_start_matches('-').to_owned();
        // comm is cut to 15 chars, the full name is in the program path
        let whole = [&exe, &first].into_iter().find(|j| comm.len() >= 15 && j.starts_with(&comm)).cloned();
        p.name = whole.unwrap_or_else(|| comm.clone()).into();
        p.key = reading::key(&p.name).into();
        p.command = parts.join(" ").into();
        p.is_protected = protected_flag(p.pid, &exe, &comm);
        let known = |id: &str| text_lookup.by_id(id);
        let group = reading::load_text(&folder.join("cgroup")).map(|t| cgroup::candidates(&t)).unwrap_or_default();
        p.from_group = match group.iter().find_map(|k| known(k)) {
            // A background service is not listed among apps
            Some(z) if z.concealed => None,
            Some(z) => Some(z.id.clone()),
            None => group.first().filter(|k| !k.contains("autostart")).map(|k| k.as_str().into()),
        };
        p.from_program = None;
        if p.uid == self.ja {
            // For scripts the program is python or bash, the script file identifies the app
            let script = if is_launcher(&exe) || is_launcher(&first) { parts.iter().skip(1).find(|c| !c.starts_with('-')).map(|c| base(c).to_owned()) } else { None };
            p.from_program = [Some(exe), Some(first), script].into_iter().flatten().filter(|j| !j.is_empty() && !is_launcher(j)).find_map(|j| text_lookup.by_program(&j).cloned());
        }
    }

    /// App: systemd group, else own program, else parent's; protected ones are never in an app
    fn group_entries(&mut self) {
        let mut done: HashMap<i32, Option<Arc<str>>> = HashMap::with_capacity(self.map.len());
        let mut path = vec![];
        for &pid in self.map.keys() {
            let mut p = pid;
            let result = loop {
                if let Some(v) = done.get(&p) {
                    break v.clone();
                }
                let Some(x) = self.map.get(&p) else { break None };
                // A longer chain means a cycle from pids changing underneath
                if path.len() > 200 {
                    break None;
                }
                path.push(p);
                if x.is_protected || x.kernel_thread {
                    break None;
                }
                if let Some(a) = x.from_group.as_ref().or(x.from_program.as_ref()) {
                    break Some(a.clone());
                }
                p = x.owner;
            };
            for c in path.drain(..) {
                done.insert(c, result.clone());
            }
        }
        for (pid, p) in &mut self.map {
            p.app = if p.zombie { None } else { done.remove(pid).flatten() };
        }
    }

    pub fn align_order(&mut self) {
        for p in self.map.values_mut() {
            p.sorting = [p.cpu, p.memory as f64, p.disk.unwrap_or(-1.0)];
        }
    }
}
