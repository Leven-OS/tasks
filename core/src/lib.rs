// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Task manager core without Qt or root: apps from /proc and /sys, safe ending

mod cgroup;
mod reading;
mod area;
mod processes;
mod machine;
#[cfg(test)]
mod tests;
mod termination;
mod performance;

use machine::{new_machine, Machine};
use termination::Termination;

#[cxx::bridge(namespace = "core")]
pub(crate) mod most {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum BasedOn { Label, Processor, Memory, Disk, Pid, UserTime, Command }
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum TerminationStatus { IsRunning, Done, NotResponding, Unavailable }
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Problem { NoneX, Processor, Core, Memory, Disk }

    #[derive(Debug, Clone, PartialEq)]
    struct App {
        /// .desktop file name, empty = system and everything outside any app
        id: String,
        label: String,
        icon: String,
        cpu: f64,
        memory: u64,
        /// Bytes per second, negative = cannot tell
        disk: f64,
        process_count: u32,
        ja: bool,
    }
    #[derive(Debug, Clone, PartialEq)]
    struct Process {
        pid: i32,
        start: u64,
        name: String,
        icon: String,
        user_time: String,
        command: String,
        cpu: f64,
        memory: u64,
        disk: f64,
        level: u32,
        kids: bool,
        collapsed: bool,
        is_protected: bool,
        mine: bool,
        ja: bool,
    }
    #[derive(Debug, Clone, Default)]
    struct Performance {
        cpu: f64,
        kernels: Vec<f64>,
        model: String,
        /// 0 = cannot tell
        mhz: u32,
        total_memory: u64,
        free_memory: u64,
        total_swap: u64,
        free_swap: u64,
        /// Bytes stored in zram and the memory they really take
        compressed_data: u64,
        compressed_size: u64,
        reading: f64,
        write: f64,
        disk: String,
        disk_utilization: f64,
        receiving: f64,
        sending: f64,
        network: String,
        /// Negative = needs admin rights to find out
        gpu: f64,
        gpu_memory: u64,
        total_gpu_memory: u64,
        memory_waiting: f64,
        disk_waiting: f64,
    }
    struct Series { problem: Problem, culprit: String, system: bool, value: f64 }

    extern "Rust" {
        type Machine;
        fn new_machine(language: &str) -> Box<Machine>;
        fn measure(self: &Machine, processes: bool, hold: bool);
        fn release(self: &Machine);
        fn performance(self: &Machine) -> Performance;
        fn series(self: &Machine) -> Series;
        fn app(self: &Machine, based_on: BasedOn, descending: bool, searched_text: &str) -> Vec<App>;
        fn processes(self: &Machine, based_on: BasedOn, descending: bool, searched_text: &str, tree: bool, only_app: &str) -> Vec<Process>;
        fn toggle(self: &Machine, pid: i32, start: u64);
        fn terminate_app(self: &Machine, id: &str) -> Box<Termination>;
        fn terminate_process(self: &Machine, pid: i32, start: u64) -> Box<Termination>;

        type Termination;
        fn step(self: &Termination) -> TerminationStatus;
        fn wait_for(self: &Termination);
        fn by_force(self: &Termination);
    }
}
