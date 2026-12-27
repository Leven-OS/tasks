// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
use crate::reading;
use crate::most::{App, BasedOn, Problem, Process, Series, Performance};
use crate::area::TextLookup;
use crate::processes::{self, Processes};
use crate::termination::Termination;
use crate::performance::Measurement;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

pub struct Machine(Mutex<InnerContent>);
struct InnerContent {
    beginning: Instant,
    measurement: Measurement,
    processes: Processes,
    text_lookup: TextLookup,
    tick: u32,
    toggled: HashSet<(i32, u64)>,
    /// Long load average in fully busy cores, "" = system
    averages: HashMap<Arc<str>, f64>,
    average_cpu: f64,
    problem: Problem,
}

pub fn new_machine(language: &str) -> Box<Machine> {
    // Tests only: a fake folder instead of /sys, e.g. with a graphics card
    let sys = std::env::var_os("TASKS_SYS").map(PathBuf::from).unwrap_or_else(|| "/sys".into());
    Box::new(Machine::fresh(Path::new("/proc"), &sys, TextLookup::system_folders(), language))
}

#[derive(Default)]
struct Sum { cpu: f64, memory: u64, disk: Option<f64>, process_count: u32, ja: bool, sorting: [f64; 3], main: Option<(u64, Arc<str>)> }

fn number(a: f64, b: f64) -> Ordering {
    // Sort by what is visible so invisible differences do not shuffle rows
    a.total_cmp(&b)
}
fn column(based_on: BasedOn) -> Option<usize> {
    match based_on { BasedOn::Processor => Some(0), BasedOn::Memory => Some(1), BasedOn::Disk => Some(2), _ => None }
}
fn coarse(sorting: [f64; 3]) -> [f64; 3] {
    [(sorting[0] * 1000.0).round(), (sorting[1] / 1_048_576.0).round(), if sorting[2] < 0.0 { -1.0 } else { (sorting[2] / 1024.0).round() }]
}

impl Machine {
    pub fn fresh(proc: &Path, sys: &Path, folders: Vec<PathBuf>, language: &str) -> Self {
        Machine(Mutex::new(InnerContent {
            beginning: Instant::now(), measurement: Measurement::newer(proc, sys), processes: Processes::newer(proc), text_lookup: TextLookup::fresh(folders, language), tick: 0,
            toggled: HashSet::new(), averages: HashMap::new(), average_cpu: 0.0, problem: Problem::NoneX,
        }))
    }
    fn v(&self) -> MutexGuard<'_, InnerContent> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn measure(&self, processes: bool, hold: bool) {
        let mut v = self.v();
        let ted = v.beginning.elapsed().as_secs_f64();
        v.measure(ted, processes, hold);
    }
    #[cfg(test)]
    pub fn measure_at(&self, ted: f64) {
        self.v().measure(ted, true, false);
    }
    pub fn release(&self) {
        self.v().processes.align_order();
    }
    pub fn performance(&self) -> Performance {
        self.v().measurement.performance.clone()
    }
    pub fn series(&self) -> Series {
        self.v().series()
    }
    pub fn toggle(&self, pid: i32, start: u64) {
        let mut v = self.v();
        if !v.toggled.remove(&(pid, start)) {
            v.toggled.insert((pid, start));
        }
    }

    pub fn app(&self, based_on: BasedOn, descending: bool, searched_text: &str) -> Vec<App> {
        let v = self.v();
        let searched_text = reading::key(searched_text.trim());
        let mut lines: Vec<(App, [f64; 3], String)> = v.sums().into_iter().map(|(id, s)| {
            let (label, icon) = v.label(&id, &s);
            let key = reading::key(&label);
            (App { id: id.to_string(), label, icon, cpu: s.cpu, memory: s.memory, disk: s.disk.unwrap_or(-1.0), process_count: s.process_count, ja: s.ja }, coarse(s.sorting), key)
        }).filter(|r| searched_text.is_empty() || (!r.0.id.is_empty() && r.2.contains(&searched_text))).collect();
        lines.sort_by(|a, b| {
            // The system is always last
            a.0.id.is_empty().cmp(&b.0.id.is_empty()).then_with(|| {
                let c = column(based_on).map_or_else(|| a.2.cmp(&b.2), |i| number(a.1[i], b.1[i]));
                (if descending { c.reverse() } else { c }).then_with(|| (&a.2, &a.0.id).cmp(&(&b.2, &b.0.id)))
            })
        });
        lines.into_iter().map(|r| r.0).collect()
    }

    pub fn processes(&self, based_on: BasedOn, descending: bool, searched_text: &str, tree: bool, only_app: &str) -> Vec<Process> {
        let v = self.v();
        let searched_text = reading::key(searched_text.trim());
        let ja = std::process::id() as i32;
        let make_one = |p: &processes::Process| Process {
            pid: p.pid, start: p.start, name: p.name.to_string(),
            icon: p.app.as_deref().and_then(|id| v.text_lookup.by_id(id)).map(|z| z.icon.clone()).unwrap_or_default(),
            user_time: p.user_time.to_string(), command: p.command.to_string(), cpu: p.cpu, memory: p.memory, disk: p.disk.unwrap_or(-1.0),
            level: 0, kids: false, collapsed: false, is_protected: p.is_protected, mine: p.uid == v.processes.ja, ja: p.pid == ja,
        };
        let sort = |a: &processes::Process, b: &processes::Process, ra: [f64; 3], rb: [f64; 3]| {
            let c = match based_on {
                BasedOn::Pid => a.pid.cmp(&b.pid),
                BasedOn::UserTime => a.user_time.cmp(&b.user_time),
                BasedOn::Command => a.command.cmp(&b.command),
                _ => column(based_on).map_or_else(|| a.key.cmp(&b.key), |i| number(coarse(ra)[i], coarse(rb)[i])),
            };
            (if descending { c.reverse() } else { c }).then_with(|| (&a.key, a.pid).cmp(&(&b.key, b.pid)))
        };
        if !tree || !searched_text.is_empty() || !only_app.is_empty() {
            let mut lines: Vec<&processes::Process> = v.processes.map.values().filter(|p| {
                (only_app.is_empty() || p.app.as_deref() == Some(only_app))
                    && (searched_text.is_empty() || p.key.contains(&searched_text) || p.pid.to_string() == searched_text || reading::key(&p.user_time) == searched_text || reading::key(&p.command).contains(&searched_text))
            }).collect();
            lines.sort_by(|a, b| sort(a, b, a.sorting, b.sorting));
            return lines.into_iter().map(make_one).collect();
        }
        v.tree(&make_one, &sort)
    }

    pub fn terminate_app(&self, id: &str) -> Box<Termination> {
        let v = self.v();
        let members: Vec<&processes::Process> = v.processes.map.values().filter(|p| !id.is_empty() && p.app.as_deref() == Some(id) && !p.is_protected).collect();
        let numbers_shown: HashSet<i32> = members.iter().map(|p| p.pid).collect();
        // Main processes first, helpers clean up after themselves; a browser can save tabs
        Box::new(Termination::newer(members.iter().map(|p| (p.pid, p.start, !numbers_shown.contains(&p.owner))).collect()))
    }
    pub fn terminate_process(&self, pid: i32, start: u64) -> Box<Termination> {
        let v = self.v();
        // Safety net, the window does not offer this
        if pid <= 1 || pid as u32 == std::process::id() || v.processes.map.get(&pid).is_some_and(|p| p.is_protected || p.kernel_thread || p.uid != v.processes.ja) {
            return Box::new(Termination::rejected_ones());
        }
        Box::new(Termination::newer(vec![(pid, start, true)]))
    }
}

type Sorting<'a> = dyn Fn(&processes::Process, &processes::Process, [f64; 3], [f64; 3]) -> Ordering + 'a;

impl InnerContent {
    fn measure(&mut self, ted: f64, processes: bool, hold: bool) {
        self.measurement.measure(ted);
        self.average_cpu += (self.measurement.performance.cpu - self.average_cpu) * 0.2;
        if !processes {
            return;
        }
        let fresh = self.tick % 10 == 9 && self.text_lookup.restore();
        self.tick = self.tick.wrapping_add(1);
        let cores = self.measurement.performance.kernels.len().max(1);
        self.processes.measure(ted, cores, &self.text_lookup, fresh);
        if !hold {
            self.processes.align_order();
        }
        if !self.toggled.is_empty() {
            let map = &self.processes.map;
            self.toggled.retain(|(pid, start)| map.get(pid).is_some_and(|p| p.start == *start));
        }
        let mut newer = HashMap::new();
        for (id, s) in self.sums() {
            let old = self.averages.get(&id).copied().unwrap_or(0.0);
            newer.insert(id, old + (s.cpu * cores as f64 - old) * 0.15);
        }
        self.averages = newer;
        self.assess(cores);
    }

    fn sums(&self) -> HashMap<Arc<str>, Sum> {
        let ja = std::process::id() as i32;
        let mut v: HashMap<Arc<str>, Sum> = HashMap::new();
        for p in self.processes.map.values() {
            let s = v.entry(p.app.clone().unwrap_or_else(|| "".into())).or_default();
            s.cpu += p.cpu;
            s.memory += p.memory;
            s.process_count += 1;
            s.ja |= p.pid == ja;
            if let Some(d) = p.disk {
                s.disk = Some(s.disk.unwrap_or(0.0) + d);
            }
            for i in 0..3 {
                s.sorting[i] += p.sorting[i].max(0.0);
            }
            // The oldest process names an app without a .desktop file
            if s.main.as_ref().is_none_or(|h| p.start < h.0) {
                s.main = Some((p.start, p.name.clone()));
            }
        }
        if let Some(s) = v.get_mut("") {
            s.disk = None;
        }
        v
    }
    fn label(&self, id: &str, s: &Sum) -> (String, String) {
        match self.text_lookup.by_id(id) {
            Some(z) => (z.label.clone(), z.icon.clone()),
            None if id.is_empty() => Default::default(),
            None => (s.main.as_ref().map(|h| h.1.to_string()).unwrap_or_else(|| id.into()), String::new()),
        }
    }

    fn tree(&self, make_one: &dyn Fn(&processes::Process) -> Process, sort: &Sorting) -> Vec<Process> {
        let map = &self.processes.map;
        let mut kids: HashMap<i32, Vec<i32>> = HashMap::new();
        let mut roots = vec![];
        for p in map.values() {
            // A parent must be older, else the pid was reused
            match map.get(&p.owner).filter(|r| r.pid != p.pid && r.start <= p.start) {
                Some(_) => kids.entry(p.owner).or_default().push(p.pid),
                None => roots.push(p.pid),
            }
        }
        // Branch totals: a collapsed row shows and sorts by what is under it
        let mut order = roots.clone();
        let mut i = 0;
        while i < order.len() {
            if let Some(d) = kids.get(&order[i]) {
                order.extend(d);
            }
            i += 1;
        }
        let mut branches: HashMap<i32, ([f64; 3], f64, u64, Option<f64>)> = HashMap::with_capacity(map.len());
        for pid in order.iter().rev() {
            let p = &map[pid];
            let mut s = (p.sorting, p.cpu, p.memory, p.disk);
            for d in kids.get(pid).into_iter().flatten().filter_map(|d| branches.get(d)) {
                for (goal, add_button) in s.0.iter_mut().zip(d.0) {
                    *goal = if *goal < 0.0 { add_button } else { *goal + add_button.max(0.0) };
                }
                s.1 += d.1;
                s.2 += d.2;
                s.3 = match (s.3, d.3) { (Some(a), Some(b)) => Some(a + b), (a, b) => a.or(b) };
            }
            branches.insert(*pid, s);
        }
        let align = |v: &mut Vec<i32>| v.sort_by(|a, b| sort(&map[a], &map[b], branches[a].0, branches[b].0));
        align(&mut roots);
        for d in kids.values_mut() {
            align(d);
        }
        let mut result = Vec::with_capacity(map.len());
        let mut pending_stack: Vec<(i32, u32)> = roots.into_iter().rev().map(|p| (p, 0)).collect();
        while let Some((pid, level)) = pending_stack.pop() {
            let p = &map[&pid];
            let mut r = make_one(p);
            let descendants = kids.get(&pid);
            r.level = level;
            r.kids = descendants.is_some();
            // The kernel thread branch starts collapsed
            r.collapsed = r.kids && (self.toggled.contains(&(pid, p.start)) != p.kernel_thread);
            if r.collapsed {
                let s = &branches[&pid];
                (r.cpu, r.memory, r.disk) = (s.1, s.2, s.3.unwrap_or(-1.0));
            } else if let Some(d) = descendants {
                pending_stack.extend(d.iter().rev().map(|d| (*d, level + 1)));
            }
            result.push(r);
        }
        result
    }

    /// Easier to enter a problem state than leave it, so the message does not flicker
    fn assess(&mut self, cores: usize) {
        let v = &self.measurement.performance;
        let is_vacant = v.free_memory as f64 / v.total_memory.max(1) as f64;
        let uz = |p: Problem| self.problem == p;
        let most = self.averages.iter().filter(|(id, _)| !id.is_empty()).map(|(_, j)| *j).fold(0.0, f64::max);
        self.problem = if v.total_memory > 0 && (is_vacant < if uz(Problem::Memory) { 0.10 } else { 0.07 } || self.measurement.memory_waiting > if uz(Problem::Memory) { 5.0 } else { 15.0 }) {
            Problem::Memory
        } else if self.average_cpu > if uz(Problem::Processor) { 0.75 } else { 0.88 } {
            Problem::Processor
        } else if self.measurement.disk_waiting > if uz(Problem::Disk) { 20.0 } else { 40.0 } {
            Problem::Disk
        } else if cores > 1 && most > if uz(Problem::Core) { 0.75 } else { 0.88 } {
            Problem::Core
        } else {
            Problem::NoneX
        };
    }

    fn series(&self) -> Series {
        let v = &self.measurement.performance;
        let sums = self.sums();
        let best = |value: &dyn Fn(&str, &Sum) -> f64, include_system: bool| sums.iter().filter(|(id, _)| include_system || !id.is_empty()).map(|(id, s)| (value(id, s), id, s)).max_by(|a, b| a.0.total_cmp(&b.0));
        let average = |id: &str, _: &Sum| self.averages.get(id).copied().unwrap_or(0.0);
        let cores = v.kernels.len().max(1) as f64;
        let (culprit, value) = match self.problem {
            Problem::Processor => (best(&average, true).filter(|n| n.0 > cores * 0.2), v.cpu),
            Problem::Core => (best(&average, false), 0.0),
            Problem::Memory => (best(&|_, s| s.memory as f64, false), 1.0 - v.free_memory as f64 / v.total_memory.max(1) as f64),
            Problem::Disk => (best(&|_, s| s.disk.unwrap_or(0.0), false).filter(|n| n.0 > 1_000_000.0), v.disk_utilization),
            _ => (None, 0.0),
        };
        Series { problem: self.problem, system: culprit.is_some_and(|n| n.1.is_empty()), culprit: culprit.map(|n| self.label(n.1, n.2).0).unwrap_or_default(), value }
    }
}
