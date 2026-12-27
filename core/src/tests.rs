// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
use crate::most::{BasedOn, Problem, TerminationStatus};
use crate::machine::Machine;
use crate::termination::{grab, Termination, DEADLINE};
use crate::{cgroup, reading, area, performance};
use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

struct World(PathBuf);
impl Drop for World {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[derive(Clone)]
struct P<'a> { pid: i32, owner: i32, comm: &'a str, exe: &'a str, args: &'a [&'a str], group: &'a str, time: u64, start: u64, pages: (u64, u64), io: u64, foreign: bool, flags: u64, status: char }
impl Default for P<'_> {
    fn default() -> Self {
        P { pid: 0, owner: 1, comm: "", exe: "", args: &[], group: "/init.scope", time: 0, start: 100, pages: (1000, 400), io: 0, foreign: false, flags: 0, status: 'S' }
    }
}
impl World {
    fn fresh() -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let s = World(std::env::temp_dir().join(format!("ulohy-test-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed))));
        for d in ["proc/net", "proc/pressure", "sys/block/sda/device", "sys/block/loop0", "sys/class/net/eth0/device", "sys/class/net/lo", "apps"] {
            fs::create_dir_all(s.0.join(d)).unwrap();
        }
        s.computer(0, 0, 8_000_000);
        for (id, t) in [
            ("org.kde.kate", "Name=Kate\nIcon=kate\nExec=kate -b %U"),
            ("org.kde.kwrite", "Name=KWrite\nName[cs]=Psaní\nIcon=kwrite\nExec=/usr/bin/kwrite %U"),
            ("org.kde.konsole", "Name=Konsole\nExec=konsole"),
            ("firefox_firefox", "Name=Firefox\nExec=/snap/bin/firefox %u"),
            ("org.mozilla.Thunderbird", "Name=Thunderbird\nExec=flatpak run org.mozilla.Thunderbird"),
            ("clock", "Name=Hodiny\nExec=python3 /opt/hodiny.py"),
            ("script", "Name=Skript\nExec=skript-aplikace"),
            ("na-pozadi", "Name=Pozadí\nNoDisplay=true\nExec=pozadi"),
            ("vim", "Name=Vim\nTerminal=true\nExec=vim %F"),
        ] {
            fs::write(s.0.join(format!("apps/{id}.desktop")), format!("[Desktop Entry]\nType=Application\n{t}\n[Desktop Action x]\nName=Jiné\nExec=jine\n")).unwrap();
        }
        s
    }
    fn computer(&self, work: u64, idle_time: u64, free_kb: u64) {
        let p = self.0.join("proc");
        fs::write(p.join("stat"), format!("cpu  {work} 0 0 {idle_time} 0 0 0 0 0 0\ncpu0 {work} 0 0 0 0 0 0 0 0 0\ncpu1 0 0 0 {idle_time} 0 0 0 0 0 0\nintr 5\n")).unwrap();
        fs::write(p.join("meminfo"), format!("MemTotal:       16000000 kB\nMemFree: 1 kB\nMemAvailable:   {free_kb} kB\nSwapTotal: 100 kB\nSwapFree: 40 kB\n")).unwrap();
    }
    fn process(&self, p: P) {
        let d = self.0.join("proc").join(p.pid.to_string());
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("stat"), format!("{} ({}) {} {} 1 1 0 -1 {} 0 0 0 0 {} 0 0 0 20 0 1 0 {} 1000 {} 0", p.pid, p.comm, p.status, p.owner, p.flags, p.time, p.start, p.pages.0)).unwrap();
        fs::write(d.join("statm"), format!("9999 {} {} 1 0 1 0", p.pages.0, p.pages.1)).unwrap();
        let uid = if p.foreign { 0 } else { rustix::process::getuid().as_raw() };
        // As root a "foreign" one would not be foreign
        fs::write(d.join("status"), format!("Name:\tx\nUid:\t{}\t{0}\t{0}\t{0}\n", if p.foreign && rustix::process::getuid().is_root() { 1 } else { uid })).unwrap();
        fs::write(d.join("cgroup"), format!("0::{}\n", p.group)).unwrap();
        fs::write(d.join("cmdline"), p.args.join("\0")).unwrap();
        fs::write(d.join("io"), format!("rchar: 5\nread_bytes: {}\nwrite_bytes: 10\ncancelled_write_bytes: 10\n", p.io)).unwrap();
        let _ = fs::remove_file(d.join("exe"));
        if !p.exe.is_empty() {
            symlink(p.exe, d.join("exe")).unwrap();
        }
    }
    fn vanish(&self, pid: i32) {
        fs::remove_dir_all(self.0.join("proc").join(pid.to_string())).unwrap();
    }
    fn machine(&self) -> Machine {
        Machine::fresh(&self.0.join("proc"), &self.0.join("sys"), vec![self.0.join("apps")], "cs_CZ")
    }
}
fn ids(s: &Machine) -> Vec<String> {
    s.app(BasedOn::Label, false, "").into_iter().map(|a| a.id).collect()
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} != {b}");
}

#[test]
fn stat_with_brackets_in_name() {
    let s = reading::stat(b"42 (a) b (c)) R 7 1 1 0 -1 2097152 0 0 0 0 30 12 9 9 20 0 1 0 555 1 2").unwrap();
    assert_eq!((s.name, s.status, s.owner, s.kernel_thread, s.time, s.start), (&b"a) b (c)"[..], b'R', 7, true, 42, 555));
    assert!(reading::stat(b"42 (utrzeno").is_none());
    assert!(reading::stat(b"").is_none());
}
#[test]
fn real_proc_reads() {
    let b = fs::read("/proc/self/stat").unwrap();
    assert!(reading::stat(&b).unwrap().start > 0);
    assert!(reading::disk(&fs::read("/proc/self/io").unwrap()).is_some());
    assert!(reading::own_memory(&fs::read("/proc/self/statm").unwrap(), 4096).unwrap() > 0);
}
#[test]
fn pss_takes_precedence() {
    assert_eq!(reading::pss(b"00400000-7ff [rollup]\nRss: 900 kB\nPss:   300 kB\nPss_Dirty: 7 kB\n"), Some(300 * 1024));
    assert_eq!(reading::pss(b""), None);
    let s = World::fresh();
    s.process(P { pid: 10, comm: "kate", exe: "/usr/bin/kate", ..P::default() });
    fs::write(s.0.join("proc/10/smaps_rollup"), "Pss: 500 kB\n").unwrap();
    let m = s.machine();
    for i in 0..12 {
        m.measure_at(i as f64);
        assert_eq!(m.app(BasedOn::Label, false, "")[0].memory, 500 * 1024);
    }
}
#[test]
fn systemd_groups() {
    let k = |s: &str| cgroup::candidates(&format!("0::/user.slice/user-1000.slice/user@1000.service/app.slice/{s}\n"));
    assert_eq!(k("app-org.kde.kate-12345.scope"), ["org.kde.kate"]);
    assert_eq!(k("app-org.kde.kate@0123abcd.service"), ["org.kde.kate"]);
    assert_eq!(k(r"app-google\x2dchrome-77.scope"), ["google-chrome"]);
    assert_eq!(k("app-gnome-org.gnome.gedit-77.scope"), ["gnome-org.gnome.gedit", "org.gnome.gedit"]);
    assert_eq!(k("app-flatpak-org.mozilla.Thunderbird-991.scope")[1], "org.mozilla.Thunderbird");
    assert_eq!(k("app-org.kde.konsole-5.scope/tab(99).scope"), ["org.kde.konsole"]);
    assert_eq!(k("snap.firefox.firefox-1b4e28ba-2fa1-11d2-883f-0016d3cca427.scope"), ["firefox_firefox"]);
    assert_eq!(k("snap.firefox.firefox.1b4e28ba-2fa1-11d2-883f-0016d3cca427.scope"), ["firefox_firefox"]);
    assert_eq!(k("app-telegram.service"), ["telegram"]);
    assert!(k("plasma-kwin_wayland.service").is_empty());
    assert!(k("app-.scope").is_empty());
    assert!(cgroup::candidates("").is_empty());
}
#[test]
fn app_record() {
    let t = "[Desktop Entry]\nName=Files\nName[cs]=Soubory\nName[cs_CZ]=Soubory CZ\nExec=env A=b /usr/bin/x --nove %U\nIcon=i\nTerminal=false\n[Desktop Action y]\nName=Jiné\n";
    let z = area::parsing("a", t, "cs_CZ").unwrap();
    assert_eq!((z.label.as_str(), z.program.as_str(), z.parameter_count), ("Soubory CZ", "x", 1));
    assert_eq!(area::parsing("a", t, "cs").unwrap().label, "Soubory");
    assert_eq!(area::parsing("a", t, "de_DE").unwrap().label, "Files");
    assert!(area::parsing("a", "[Desktop Entry]\nType=Link\nName=x", "").is_none());
    assert!(area::parsing("a", "[Desktop Entry]\nHidden=true\nName=x", "").is_none());
    assert!(area::is_launcher("python3.13") && area::is_launcher("bash") && !area::is_launcher("kate"));
}

#[test]
fn app_instead_of_process() {
    let s = World::fresh();
    // The systemd group wins even if the program has its own .desktop
    s.process(P { pid: 10, comm: "konsole", exe: "/usr/bin/konsole", group: "/app.slice/app-org.kde.konsole-1.scope", ..P::default() });
    s.process(P { pid: 11, owner: 10, comm: "kate", exe: "/usr/bin/kate", group: "/app.slice/app-org.kde.konsole-1.scope/tab(1).scope", ..P::default() });
    // No group: by program, child inherits, a child with its own app splits off
    s.process(P { pid: 20, comm: "kwrite", exe: "/usr/bin/kwrite", ..P::default() });
    s.process(P { pid: 21, owner: 20, comm: "kioworker", exe: "/usr/lib/kioworker", ..P::default() });
    s.process(P { pid: 22, owner: 21, comm: "kate", exe: "/usr/bin/kate", ..P::default() });
    s.process(P { pid: 30, comm: "python3", exe: "/usr/bin/python3.13", args: &["python3", "-u", "/usr/bin/skript-aplikace"], ..P::default() });
    // None is an app: bare bash, terminal program, background service, foreign user
    s.process(P { pid: 40, comm: "bash", exe: "/usr/bin/bash", ..P::default() });
    s.process(P { pid: 41, comm: "vim", exe: "/usr/bin/vim", ..P::default() });
    s.process(P { pid: 42, comm: "background_mode", exe: "/usr/bin/pozadi", group: "/app.slice/app-na\\x2dpozadi@autostart.service", ..P::default() });
    s.process(P { pid: 43, comm: "kate", exe: "/usr/bin/kate", foreign: true, ..P::default() });
    // An unknown app from a group is named after the oldest process
    s.process(P { pid: 50, comm: "neznama", start: 5, group: "/app.slice/app-cosi-1.scope", ..P::default() });
    s.process(P { pid: 51, comm: "pomocnik", start: 9, group: "/app.slice/app-cosi-1.scope", ..P::default() });
    let m = s.machine();
    m.measure_at(0.0);
    let a = m.app(BasedOn::Label, false, "");
    let v: Vec<(&str, &str, u32)> = a.iter().map(|a| (a.id.as_str(), a.label.as_str(), a.process_count)).collect();
    assert_eq!(v, [("org.kde.kate", "Kate", 1), ("org.kde.konsole", "Konsole", 2), ("cosi", "neznama", 2), ("org.kde.kwrite", "Psaní", 2), ("script", "Skript", 1), ("", "", 4)]);
    assert_eq!(a[0].icon, "kate");
    assert_eq!(m.app(BasedOn::Label, false, "PSANI").len(), 1, "search ignores diacritics");
    assert_eq!(m.processes(BasedOn::Pid, false, "", true, "org.kde.konsole").iter().map(|p| p.pid).collect::<Vec<_>>(), [10, 11]);
}
#[test]
fn desktop_parts_not_apps() {
    let s = World::fresh();
    fs::write(s.0.join("apps/kwin.desktop"), "[Desktop Entry]\nName=KWin\nExec=kwin_wayland\n").unwrap();
    for (i, j) in ["kwin_wayland", "leven-shell", "systemd", "dbus-daemon", "pipewire", "plasmashell"].iter().enumerate() {
        let exe = format!("/usr/bin/{j}");
        s.process(P { pid: 10 + i as i32, comm: j, exe: &exe, group: "/app.slice/app-org.kde.kate-1.scope", ..P::default() });
    }
    // Truncated name and unreadable program file
    s.process(P { pid: 20, comm: "xdg-desktop-por", ..P::default() });
    s.process(P { pid: 21, owner: 11, comm: "bash", exe: "/usr/bin/bash", ..P::default() });
    // Another program took the name, the desktop does not depend on it
    s.process(P { pid: 22, comm: "systemd", exe: "/usr/bin/kate", ..P::default() });
    let m = s.machine();
    m.measure_at(0.0);
    assert_eq!(ids(&m), ["org.kde.kate", ""]);
    let protected_list: Vec<i32> = m.processes(BasedOn::Pid, false, "", false, "").into_iter().filter(|p| p.is_protected).map(|p| p.pid).collect();
    assert_eq!(protected_list, [10, 11, 12, 13, 14, 15, 20]);
    assert_eq!(m.processes(BasedOn::Pid, false, "", false, "org.kde.kate").len(), 1, "ending an app does not reach desktop components");
}
#[test]
fn program_changes_after_fork() {
    // Between fork and exec a new process looks like the desktop shell
    let s = World::fresh();
    s.process(P { pid: 10, comm: "leven-shell", exe: "/usr/bin/leven-shell", ..P::default() });
    s.process(P { pid: 11, owner: 10, comm: "leven-shell", exe: "/usr/bin/leven-shell", ..P::default() });
    let m = s.machine();
    m.measure_at(0.0);
    assert_eq!(ids(&m), [""]);
    s.process(P { pid: 11, owner: 10, comm: "kate", exe: "/usr/bin/kate", ..P::default() });
    m.measure_at(1.0);
    assert_eq!(ids(&m), ["org.kde.kate", ""]);
}
#[test]
fn load_memory_and_disk() {
    let s = World::fresh();
    let kate = P { pid: 10, comm: "kate", exe: "/usr/bin/kate", time: 1000, io: 1_000_000, ..P::default() };
    s.process(kate.clone());
    s.process(P { pid: 11, owner: 10, comm: "kioworker", ..P::default() });
    s.computer(100, 100, 8_000_000);
    let m = s.machine();
    m.measure_at(0.0);
    assert_eq!(m.app(BasedOn::Label, false, "")[0].cpu, 0.0, "the first measurement does not know the load");
    let ticks = rustix::param::clock_ticks_per_second();
    s.process(P { time: 1000 + ticks, io: 3_000_000, ..kate.clone() });
    s.computer(130, 170, 8_000_000);
    m.measure_at(1.0);
    let a = &m.app(BasedOn::Label, false, "")[0];
    near(a.cpu, 0.25); // One of two cores fully busy, first half of smoothing
    near(a.disk, 2_000_000.0);
    assert_eq!(a.memory, 2 * 600 * rustix::param::page_size() as u64, "used minus shared, both processes");
    near(m.performance().cpu, 0.3);
    near(m.performance().kernels[0], 1.0);
    // After a long pause no average over the whole time is shown
    s.process(P { time: 90_000, io: 900_000_000, ..kate.clone() });
    m.measure_at(600.0);
    let a = &m.app(BasedOn::Label, false, "")[0];
    assert_eq!((a.cpu, a.disk), (0.0, 0.0));
    // Same pid, different start: no inherited usage
    s.process(P { time: 95_000, start: 777, ..kate });
    m.measure_at(601.0);
    assert_eq!(m.app(BasedOn::Label, false, "")[0].cpu, 0.0);
    s.vanish(10);
    m.measure_at(602.0);
    assert_eq!(ids(&m), [""]);
}
#[test]
fn order_holds_system_last() {
    let s = World::fresh();
    let kate = P { pid: 10, comm: "kate", exe: "/usr/bin/kate", ..P::default() };
    let kwrite = P { pid: 20, comm: "kwrite", exe: "/usr/bin/kwrite", ..P::default() };
    s.process(P { pages: (90_000, 0), ..kate.clone() });
    s.process(P { pages: (20_000, 0), ..kwrite.clone() });
    s.process(P { pid: 30, comm: "big", pages: (900_000, 0), ..P::default() });
    let m = s.machine();
    let order = || m.app(BasedOn::Memory, true, "").into_iter().map(|a| a.id).collect::<Vec<_>>();
    m.measure_at(0.0);
    assert_eq!(order(), ["org.kde.kate", "org.kde.kwrite", ""]);
    s.process(P { pages: (1_000, 0), time: 5, ..kate });
    // Order is kept, values are not
    m.measure(true, true);
    assert_eq!(order(), ["org.kde.kate", "org.kde.kwrite", ""]);
    assert_eq!(m.app(BasedOn::Memory, true, "")[0].memory, 1_000 * rustix::param::page_size() as u64);
    m.release();
    assert_eq!(order(), ["org.kde.kwrite", "org.kde.kate", ""]);
}
#[test]
fn process_tree() {
    let s = World::fresh();
    s.process(P { pid: 2, owner: 0, comm: "kthreadd", flags: 0x200000, start: 0, ..P::default() });
    s.process(P { pid: 3, owner: 2, comm: "ksoftirqd/0", flags: 0x200000, start: 0, ..P::default() });
    s.process(P { pid: 10, owner: 0, comm: "b", start: 10, ..P::default() });
    s.process(P { pid: 11, owner: 10, comm: "bb", start: 11, ..P::default() });
    s.process(P { pid: 12, owner: 11, comm: "bbb", start: 12, ..P::default() });
    s.process(P { pid: 5, owner: 0, comm: "a", start: 10, ..P::default() });
    // A parent younger than the child: the pid belongs to someone else
    s.process(P { pid: 13, owner: 14, comm: "c", start: 5, ..P::default() });
    s.process(P { pid: 14, owner: 0, comm: "d", start: 50, ..P::default() });
    let m = s.machine();
    m.measure_at(0.0);
    let v = |m: &Machine| m.processes(BasedOn::Label, false, "", true, "").into_iter().map(|p| (p.pid, p.level, p.collapsed)).collect::<Vec<_>>();
    assert_eq!(v(&m), [(5, 0, false), (10, 0, false), (11, 1, false), (12, 2, false), (13, 0, false), (14, 0, false), (2, 0, true)]);
    let single = m.processes(BasedOn::Pid, false, "12", false, "")[0].memory;
    m.toggle(10, 10);
    m.toggle(2, 0);
    assert_eq!(v(&m), [(5, 0, false), (10, 0, true), (13, 0, false), (14, 0, false), (2, 0, false), (3, 1, false)]);
    assert_eq!(m.processes(BasedOn::Label, false, "", true, "")[1].memory, 3 * single, "a collapsed row sums its branch");
    assert_eq!(m.processes(BasedOn::Label, false, "bb", true, "").len(), 2, "search flattens the tree");
}
#[test]
fn dead_process_not_app() {
    let s = World::fresh();
    s.process(P { pid: 10, comm: "kate", exe: "/usr/bin/kate", status: 'Z', ..P::default() });
    let m = s.machine();
    m.measure_at(0.0);
    assert_eq!(ids(&m), [""]);
}
#[test]
fn why_is_it_slow() {
    let s = World::fresh();
    let ticks = rustix::param::clock_ticks_per_second();
    let kate = P { pid: 10, comm: "kate", exe: "/usr/bin/kate", ..P::default() };
    let m = s.machine();
    for i in 0..30 {
        s.process(P { time: i * ticks, ..kate.clone() });
        s.computer(i * 100, i * 100, 8_000_000);
        m.measure_at(i as f64);
        if i == 5 {
            assert_eq!(m.series().problem, Problem::NoneX, "a short spike is not a problem");
        }
    }
    assert_eq!((m.series().problem, m.series().culprit.as_str()), (Problem::Core, "Kate"));
    for i in 30..60 {
        s.process(P { time: i * ticks, ..kate.clone() });
        s.computer(3000 + (i - 30) * 200, 3000, 8_000_000);
        m.measure_at(i as f64);
    }
    assert_eq!((m.series().problem, m.series().culprit.as_str()), (Problem::Processor, "Kate"));
    s.computer(9000, 3000, 600_000);
    m.measure_at(60.0);
    assert_eq!((m.series().problem, m.series().culprit.as_str()), (Problem::Memory, "Kate"));
    assert!(m.series().value > 0.95);
}
#[test]
fn disks_network_and_card() {
    let s = World::fresh();
    let write = |c: u64, p: u64, time: u64, network: u64| {
        fs::write(s.0.join("proc/diskstats"), format!("8 0 sda 1 0 {c} 0 1 0 {p} 0 0 {time} 0\n8 1 sda1 1 0 {c} 0 1 0 {p} 0 0 {time} 0\n7 0 loop0 1 0 {c} 0 1 0 {p} 0 0 {time} 0\n")).unwrap();
        fs::write(s.0.join("proc/net/dev"), format!("Inter-| x\n face |bytes\n    lo: {network} 0 0 0 0 0 0 0 {network} 0\n  eth0:{network} 0 0 0 0 0 0 0 {} 0\n", network / 2)).unwrap();
    };
    write(0, 0, 0, 0);
    let card = s.0.join("sys/class/drm/card1/device");
    fs::create_dir_all(card.join("power")).unwrap();
    fs::write(card.join("gpu_busy_percent"), "37\n").unwrap();
    fs::write(card.join("mem_info_vram_total"), "4000\n").unwrap();
    fs::write(card.join("mem_info_vram_used"), "1000\n").unwrap();
    fs::write(s.0.join("proc/pressure/io"), "some avg10=55.50 avg60=1.00 avg300=0.00 total=1\nfull avg10=0.00 avg60=0 avg300=0 total=0\n").unwrap();
    let m = s.machine();
    m.measure_at(0.0);
    write(2000, 4000, 500, 10_000);
    m.measure_at(2.0);
    let v = m.performance();
    near(v.reading, 512_000.0);
    near(v.write, 1_024_000.0);
    near(v.disk_utilization, 0.25);
    assert_eq!((v.disk.as_str(), v.network.as_str()), ("sda", "eth0"));
    near(v.receiving, 5_000.0);
    near(v.sending, 2_500.0);
    near(v.gpu, 0.37);
    assert_eq!((v.gpu_memory, v.total_gpu_memory), (1000, 4000));
    assert_eq!(m.series().problem, Problem::Disk);
    fs::write(card.join("power/runtime_status"), "suspended\n").unwrap();
    m.measure_at(3.0);
    assert_eq!(m.performance().gpu, 0.0, "a sleeping card is not woken");
}
#[test]
fn performance_details() {
    assert_eq!(performance::adjust_model("AMD Ryzen 5 8600G w/ Radeon 760M Graphics"), "AMD Ryzen 5 8600G");
    assert_eq!(performance::adjust_model("Intel(R) Core(TM) i5-8250U CPU @ 1.60GHz"), "Intel Core i5-8250U");
    assert_eq!(performance::adjust_model("AMD Ryzen 7 5800X 8-Core Processor"), "AMD Ryzen 7 5800X");
    assert_eq!(performance::pressure(""), 0.0);
}


struct Kid(Child);
impl Drop for Kid {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
impl Kid {
    fn newer(p: &str, a: &[&str]) -> Self {
        Kid(Command::new(p).args(a).stdout(Stdio::piped()).spawn().unwrap())
    }
    fn pid(&self) -> i32 {
        self.0.id() as i32
    }
    fn start(&self) -> u64 {
        reading::stat(&fs::read(format!("/proc/{}/stat", self.pid())).unwrap()).unwrap().start
    }
    fn is_alive(&mut self) -> bool {
        self.0.try_wait().unwrap().is_none()
    }
}
fn wait(u: &Termination, longest: Duration) -> TerminationStatus {
    let od = Instant::now();
    loop {
        let s = u.step();
        if s != TerminationStatus::IsRunning || od.elapsed() > longest {
            return s;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}
#[test]
fn graceful_termination() {
    let mut d = Kid::newer("sleep", &["60"]);
    let u = Termination::newer(vec![(d.pid(), d.start(), true)]);
    assert_eq!(wait(&u, Duration::from_secs(3)), TerminationStatus::Done);
    assert!(!d.is_alive());
}
#[test]
fn foreign_process_same_number_unsignaled() {
    let mut d = Kid::newer("sleep", &["60"]);
    assert!(grab(d.pid(), d.start() + 1).is_none());
    let u = Termination::newer(vec![(d.pid(), d.start() + 1, true)]);
    assert_eq!(u.step(), TerminationStatus::Done, "the original one is no longer running");
    u.by_force();
    std::thread::sleep(Duration::from_millis(100));
    assert!(d.is_alive());
    assert!(grab(1, 0).is_none() && grab(0, 0).is_none() && grab(-1, 0).is_none());
}
#[test]
fn stuck_program_only_by_force() {
    use std::io::Read;
    let mut d = Kid::newer("bash", &["-c", "trap '' TERM; echo x; while :; do read -t 60 < <(:) || sleep 0.2; done"]);
    // Wait until the program really ignores the request
    d.0.stdout.as_mut().unwrap().read_exact(&mut [0; 1]).unwrap();
    let u = Termination::newer(vec![(d.pid(), d.start(), true)]);
    assert_eq!(wait(&u, DEADLINE + Duration::from_secs(1)), TerminationStatus::NotResponding);
    assert!(d.is_alive());
    u.wait_for();
    assert_eq!(u.step(), TerminationStatus::IsRunning, "Wait gives a new grace period");
    u.by_force();
    assert_eq!(wait(&u, Duration::from_secs(2)), TerminationStatus::Done);
}
#[test]
fn helper_processes_after_main() {
    let mut main = Kid::newer("sleep", &["60"]);
    let mut helper = Kid::newer("sleep", &["60"]);
    let u = Termination::newer(vec![(main.pid(), main.start(), true), (helper.pid(), helper.start(), false)]);
    std::thread::sleep(Duration::from_millis(100));
    assert!(!main.is_alive() && helper.is_alive());
    assert_eq!(wait(&u, Duration::from_secs(3)), TerminationStatus::Done);
    assert!(!helper.is_alive());
}
#[test]
fn denied_targets() {
    // Own process, pid 1 and desktop parts are rejected, no signal is sent
    let ja = std::process::id() as i32;
    let start = reading::stat(&fs::read("/proc/self/stat").unwrap()).unwrap().start;
    assert!(grab(ja, start).is_none());
    let s = World::fresh();
    let mut d = Kid::newer("sleep", &["60"]);
    s.process(P { pid: d.pid(), comm: "kwin_wayland", exe: "/usr/bin/kwin_wayland", start: d.start(), ..P::default() });
    let m = s.machine();
    m.measure_at(0.0);
    for (pid, st) in [(1, 0), (ja, start), (d.pid(), d.start())] {
        assert_eq!(m.terminate_process(pid, st).step(), TerminationStatus::Unavailable);
    }
    std::thread::sleep(Duration::from_millis(100));
    assert!(d.is_alive());
}
#[test]
fn process_icons_and_pressure() {
    let s = World::fresh();
    fs::write(s.0.join("proc/pressure/memory"), "some avg10=12.50 avg60=5.00 avg300=1.00 total=100\n").unwrap();
    fs::write(s.0.join("proc/pressure/io"), "some avg10=7.25 avg60=2.00 avg300=1.00 total=50\n").unwrap();
    s.process(P { pid: 10, comm: "kate", exe: "/usr/bin/kate", ..P::default() });
    s.process(P { pid: 11, comm: "kwin_wayland", exe: "/usr/bin/kwin_wayland", ..P::default() });
    let m = s.machine();
    m.measure_at(0.0);
    let perf = m.performance();
    near(perf.memory_waiting, 12.5);
    near(perf.disk_waiting, 7.25);
    let procs = m.processes(BasedOn::Pid, false, "", false, "");
    let kate = procs.iter().find(|p| p.pid == 10).unwrap();
    let kwin = procs.iter().find(|p| p.pid == 11).unwrap();
    assert_eq!(kate.icon, "kate");
    assert!(kwin.is_protected);
    assert!(kwin.icon.is_empty());
}

#[test]
fn compressed_memory_adds_up_zram_devices() {
    let s = World::fresh();
    assert_eq!(performance::compressed(&s.0.join("sys")), (0, 0));
    for (name, line) in [("zram0", "4096000 900000 1024000 0 1024000 0 0 0"), ("zram1", "1000 300 500 0 0 0 0 0")] {
        std::fs::create_dir_all(s.0.join("sys/block").join(name)).unwrap();
        std::fs::write(s.0.join("sys/block").join(name).join("mm_stat"), line).unwrap();
    }
    assert_eq!(performance::compressed(&s.0.join("sys")), (4097000, 1024500));
}
