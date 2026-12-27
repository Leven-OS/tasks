// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
use crate::reading::{load, load_text};
use crate::most::Performance;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub struct Measurement {
    proc: PathBuf,
    sys: PathBuf,
    when: Option<f64>,
    kernels: Vec<(u64, u64)>,
    drives: HashMap<String, [u64; 3]>,
    network: Option<(u64, u64)>,
    model: String,
    physical: HashMap<String, bool>,
    gpu: Option<PathBuf>,
    tick: u32,
    memory: Vec<u8>,
    pub performance: Performance,
    /// Percent of the last ten seconds someone waited for memory and disk
    pub memory_waiting: f64,
    pub disk_waiting: f64,
}

/// (busy, total) pairs for all then each core; guest time is already in user
pub fn kernels(text: &str) -> Vec<(u64, u64)> {
    text.lines().take_while(|r| r.starts_with("cpu")).map(|r| {
        let c: Vec<u64> = r.split_ascii_whitespace().skip(1).take(8).map(|c| c.parse().unwrap_or(0)).collect();
        let total: u64 = c.iter().sum();
        (total - c.get(3).unwrap_or(&0) - c.get(4).unwrap_or(&0), total)
    }).collect()
}
pub fn detail(text: &str, key: &str) -> u64 {
    text.lines().find_map(|r| r.strip_prefix(key)?.strip_prefix(':')?.split_ascii_whitespace().next()?.parse::<u64>().ok()).unwrap_or(0) * 1024
}
pub fn compressed(sys: &Path) -> (u64, u64) {
    let Ok(devices) = std::fs::read_dir(sys.join("block")) else { return (0, 0) };
    devices.flatten().filter(|d| d.file_name().to_string_lossy().starts_with("zram")).fold((0, 0), |(data, size), d| {
        let text = std::fs::read_to_string(d.path().join("mm_stat")).unwrap_or_default();
        let mut c = text.split_ascii_whitespace().map(|c| c.parse::<u64>().unwrap_or(0));
        (data + c.next().unwrap_or(0), size + c.nth(1).unwrap_or(0))
    })
}
/// some avg10 from /proc/pressure
pub fn pressure(text: &str) -> f64 {
    text.lines().find_map(|r| r.strip_prefix("some ")?.split_ascii_whitespace().find_map(|c| c.strip_prefix("avg10="))?.parse().ok()).unwrap_or(0.0)
}

impl Measurement {
    pub fn newer(proc: &Path, sys: &Path) -> Self {
        let model = load_text(&proc.join("cpuinfo")).and_then(|t| t.lines().find_map(|r| r.strip_prefix("model name")?.split_once(':').map(|c| c.1.trim().to_owned()))).unwrap_or_default();
        let mut tabs: Vec<PathBuf> = std::fs::read_dir(sys.join("class/drm")).into_iter().flatten().flatten().map(|k| k.path()).filter(|k| k.join("device/gpu_busy_percent").exists()).collect();
        // Of several cards the one with more own memory
        tabs.sort_by_key(|k| (std::cmp::Reverse(number(&k.join("device/mem_info_vram_total"))), k.clone()));
        Measurement {
            proc: proc.into(), sys: sys.into(), when: None, kernels: vec![], drives: HashMap::new(), network: None, model: adjust_model(&model), physical: HashMap::new(), gpu: tabs.into_iter().next(), tick: 0, memory: vec![],
            performance: Performance { gpu: -1.0, ..Default::default() }, memory_waiting: 0.0, disk_waiting: 0.0,
        }
    }
    fn text(&mut self, file: &str) -> String {
        load(&self.proc.join(file), &mut self.memory).map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default()
    }
    fn is_physical(&mut self, class_name: &str, name: &str) -> bool {
        // A real device has a device link; loops, bridges and partitions do not
        if let Some(f) = self.physical.get(name) {
            return *f;
        }
        let f = self.sys.join(class_name).join(name).join("device").exists();
        self.physical.insert(name.into(), f);
        f
    }

    pub fn measure(&mut self, ted: f64) {
        self.tick = self.tick.wrapping_add(1);
        let dt = self.when.map(|k| ted - k).filter(|d| *d > 0.02 && *d < 10.0);
        self.when = Some(ted);
        // An unplugged disk or new network card
        if self.tick % 30 == 0 {
            self.physical.clear();
        }
        let mut v = Performance { model: self.model.clone(), gpu: -1.0, ..Default::default() };

        let fresh_one = kernels(&self.text("stat"));
        let ratio = |i: usize| match (fresh_one.get(i), self.kernels.get(i)) {
            (Some(n), Some(s)) if dt.is_some() && n.1 > s.1 => (n.0.saturating_sub(s.0) as f64 / (n.1 - s.1) as f64).clamp(0.0, 1.0),
            _ => 0.0,
        };
        v.cpu = ratio(0);
        v.kernels = (1..fresh_one.len()).map(ratio).collect();
        self.kernels = fresh_one;
        v.mhz = (0..v.kernels.len()).map(|i| number(&self.sys.join(format!("devices/system/cpu/cpu{i}/cpufreq/scaling_cur_freq")))).take_while(|f| *f > 0).max().unwrap_or(0) as u32 / 1000;

        let m = self.text("meminfo");
        v.total_memory = detail(&m, "MemTotal");
        v.free_memory = detail(&m, "MemAvailable").min(v.total_memory);
        v.total_swap = detail(&m, "SwapTotal");
        v.free_swap = detail(&m, "SwapFree");
        (v.compressed_data, v.compressed_size) = compressed(&self.sys);

        let d = self.text("diskstats");
        let mut drives = HashMap::new();
        for r in d.lines() {
            let c: Vec<&str> = r.split_ascii_whitespace().collect();
            let (Some(name), Some(read_amount), Some(written_amount), Some(time)) = (c.get(2), c.get(5), c.get(9), c.get(12)) else { continue };
            if !self.is_physical("block", name) {
                continue;
            }
            // A sector in this file is always 512 bytes
            let n = [read_amount.parse().unwrap_or(0u64) * 512, written_amount.parse().unwrap_or(0u64) * 512, time.parse().unwrap_or(0u64)];
            if let (Some(dt), Some(s)) = (dt, self.drives.get(*name)) {
                let per_second = |i: usize| n[i].saturating_sub(s[i]) as f64 / dt;
                v.reading += per_second(0);
                v.write += per_second(1);
                let utilization = (per_second(2) / 1000.0).min(1.0);
                if v.disk.is_empty() || utilization > v.disk_utilization {
                    v.disk = (*name).into();
                    v.disk_utilization = utilization;
                }
            }
            drives.insert((*name).to_owned(), n);
        }
        self.drives = drives;

        let s = self.text("net/dev");
        let (mut p, mut o, mut main) = (0, 0, 0);
        for r in s.lines() {
            let Some((name, numbers_shown)) = r.split_once(':') else { continue };
            let name = name.trim();
            // VPN or container traffic also crosses a real card, it would count twice
            if !self.is_physical("class/net", name) {
                continue;
            }
            let c: Vec<u64> = numbers_shown.split_ascii_whitespace().map(|c| c.parse().unwrap_or(0)).collect();
            let (a, b) = (*c.first().unwrap_or(&0), *c.get(8).unwrap_or(&0));
            p += a;
            o += b;
            if v.network.is_empty() || a + b > main {
                main = a + b;
                v.network = name.into();
            }
        }
        if let (Some(dt), Some((sp, so))) = (dt, self.network) {
            v.receiving = p.saturating_sub(sp) as f64 / dt;
            v.sending = o.saturating_sub(so) as f64 / dt;
        }
        self.network = Some((p, o));

        if let Some(g) = self.gpu.as_ref().map(|k| k.join("device")) {
            // Reading would wake a suspended card and drain the battery
            let spi = load_text(&g.join("power/runtime_status")).is_some_and(|t| t.trim() == "suspended");
            v.gpu = if spi { 0.0 } else { load_text(&g.join("gpu_busy_percent")).and_then(|t| t.trim().parse::<f64>().ok()).map_or(-1.0, |p| (p / 100.0).clamp(0.0, 1.0)) };
            if !spi {
                v.gpu_memory = number(&g.join("mem_info_vram_used"));
                v.total_gpu_memory = number(&g.join("mem_info_vram_total"));
            }
        }
        self.memory_waiting = pressure(&self.text("pressure/memory"));
        self.disk_waiting = pressure(&self.text("pressure/io"));
        v.memory_waiting = self.memory_waiting;
        v.disk_waiting = self.disk_waiting;
        self.performance = v;
    }
}

fn number(c: &Path) -> u64 {
    std::fs::read_to_string(c).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0)
}
/// Shorten CPU model names, e.g. "Intel(R) Core(TM) i5-8250U CPU" to "Intel Core i5-8250U"
pub fn adjust_model(m: &str) -> String {
    let m = m.replace("(R)", "").replace("(TM)", "").replace("(tm)", "");
    let m = m.split(" w/ ").next().unwrap_or("").split(" @ ").next().unwrap_or("").split(" with ").next().unwrap_or("");
    m.split_whitespace().filter(|s| *s != "CPU" && *s != "Processor" && !s.ends_with("-Core")).collect::<Vec<_>>().join(" ")
}
