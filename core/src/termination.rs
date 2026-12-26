// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! End an app or process politely first; pidfd and start time guard against pid reuse
use crate::reading;
use crate::most::TerminationStatus;
use rustix::event::{poll, PollFd, PollFlags, Timespec};
use rustix::io::Errno;
use rustix::process::{pidfd_open, pidfd_send_signal, Pid, PidfdFlags, Signal};
use std::os::fd::OwnedFd;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const DEADLINE: Duration = Duration::from_secs(5);

struct Goal { fd: OwnedFd, root: bool }
struct InnerContent { targets: Vec<Goal>, od: Instant, rest_asked: bool, by_force: bool, is_denied: bool }
pub struct Termination(Mutex<InnerContent>);

pub fn grab(pid: i32, start: u64) -> Option<OwnedFd> {
    // 1 is systemd, zero and negative numbers would mean a whole group
    if pid <= 1 || pid as u32 == std::process::id() {
        return None;
    }
    let fd = pidfd_open(Pid::from_raw(pid)?, PidfdFlags::empty()).ok()?;
    let b = std::fs::read(format!("/proc/{pid}/stat")).ok()?;
    let same = reading::stat(&b)?.start == start;
    // As root a signal to a foreign process would pass, so check the owner here too
    let uid = reading::uid(&std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?)?;
    (same && uid == rustix::process::getuid().as_raw()).then_some(fd)
}
fn is_alive(fd: &OwnedFd) -> bool {
    // A pidfd is readable once the process ends, even before it is reaped
    let mut p = [PollFd::new(fd, PollFlags::IN)];
    !matches!(poll(&mut p, Some(&Timespec { tv_sec: 0, tv_nsec: 0 })), Ok(n) if n > 0)
}

impl Termination {
    /// targets: pid, start and whether it is a main process
    pub fn newer(targets: Vec<(i32, u64, bool)>) -> Self {
        let mut v = InnerContent { targets: vec![], od: Instant::now(), rest_asked: false, by_force: false, is_denied: false };
        v.targets = targets.into_iter().filter_map(|(pid, start, root)| Some(Goal { fd: grab(pid, start)?, root })).collect();
        let rejected = v.targets.iter().filter(|c| c.root && ask_nicely(&c.fd) == Err(Errno::PERM)).count();
        v.is_denied = rejected > 0 && rejected == v.targets.iter().filter(|c| c.root).count();
        Termination(Mutex::new(v))
    }
    pub fn rejected_ones() -> Self {
        Termination(Mutex::new(InnerContent { targets: vec![], od: Instant::now(), rest_asked: false, by_force: false, is_denied: true }))
    }
    fn v(&self) -> std::sync::MutexGuard<'_, InnerContent> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// Call repeatedly until it returns something other than still running
    pub fn step(&self) -> TerminationStatus {
        let mut v = self.v();
        v.targets.retain(|c| is_alive(&c.fd));
        if v.is_denied {
            return TerminationStatus::Unavailable;
        }
        if v.targets.is_empty() {
            return TerminationStatus::Done;
        }
        // Main processes ended, helpers remain: ask them too
        if !v.by_force && !v.rest_asked && !v.targets.iter().any(|c| c.root) && v.od.elapsed() > Duration::from_millis(500) {
            v.rest_asked = true;
            for c in &v.targets {
                let _ = ask_nicely(&c.fd);
            }
        }
        if v.od.elapsed() >= DEADLINE { TerminationStatus::NotResponding } else { TerminationStatus::IsRunning }
    }
    pub fn wait_for(&self) {
        self.v().od = Instant::now();
    }
    pub fn by_force(&self) {
        let mut v = self.v();
        v.by_force = true;
        v.od = Instant::now();
        for c in &v.targets {
            let _ = pidfd_send_signal(&c.fd, Signal::KILL);
        }
    }
}

fn ask_nicely(fd: &OwnedFd) -> Result<(), Errno> {
    pidfd_send_signal(fd, Signal::TERM)?;
    // A stopped program would not handle the request; systemd does the same
    let _ = pidfd_send_signal(fd, Signal::CONT);
    Ok(())
}
