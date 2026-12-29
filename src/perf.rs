// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! What the Performance page shows: CPU, memory, disks, network and GPUs.
//! It runs on its own thread, because any driver may take its time to answer.
#![allow(non_upper_case_globals)] // Windows' own constant names
use crate::{gpu::engine_name, info::Handle, sys::NtQuerySystemInformationEx, ui::commas, wide, words::{count, fill, key, num, percent, tr}};
use std::{
    collections::{HashMap, VecDeque},
    ffi::c_void,
    ptr::{null, null_mut},
    sync::mpsc,
    time::Instant,
};
use windows_sys::{
    w,
    Wdk::Graphics::Direct3D::*,
    Win32::{
        Foundation::*,
        NetworkManagement::{IpHelper::*, Ndis::NET_LUID_LH},
        Networking::WinSock::*,
        Storage::FileSystem::*,
        System::{Ioctl::*, Performance::*, ProcessStatus::*, Registry::*, SystemInformation::*, Threading::*, IO::DeviceIoControl},
    },
};

pub const SLOTS: usize = 60;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Cpu, Mem, Disk, Net, Gpu }
/// One graph: what it shows, the value at its top, and one or two lines of history.
/// Labels here are keys, shown with `tr`; everything that is a `String` is as it is shown.
pub struct Plot { pub label: &'static str, pub top: f32, pub top_text: String, pub lines: Vec<(&'static str, Vec<f32>)> }
/// What Deep mode adds.
pub enum More { Head(&'static str), Kv(&'static str, String), Two(String, String, String), /** How busy each is, and which are efficient ones, if not all are the same. */ Cores(Vec<f32>, Vec<bool>) }
pub struct Dev {
    pub id: String,
    pub kind: Kind,
    pub name: String,
    pub model: String,
    pub value: String,
    pub plots: Vec<Plot>,
    /// Memory only: the shares in use and cached.
    pub bar: Option<(f32, f32)>,
    pub figures: Vec<(&'static str, String)>,
    pub facts: Vec<(&'static str, String)>,
    pub more: Vec<More>,
}
/// `full` while the page is showing; `compressed` comes from the process list.
pub struct Ask { pub full: bool, pub compressed: u64 }

/// A size's number, and the text it goes into.
fn gb_parts(b: u64) -> (String, &'static str) { let g = b as f64 / (1u64 << 30) as f64; if g >= 1000.0 { (format!("{:.1}", g / 1024.0), key("{n} TB")) } else { (if g >= 99.95 { format!("{g:.0}") } else { format!("{g:.1}") }, key("{n} GB")) } }
pub fn gb(b: u64) -> String { let (n, unit) = gb_parts(b); fill(unit, &[("n", &num(&n))]) }
/// "12.3 of 32.0 GB": the unit once, if both have the same.
pub fn gb_of(a: u64, b: u64) -> String { let (n, unit) = gb_parts(a); fill("{used} of {total}", &[("used", &if unit == gb_parts(b).1 { num(&n) } else { gb(a) }), ("total", &gb(b))]) }
pub fn bits(b: f64) -> String { bits_to(b, 1) }
fn bits_to(b: f64, digits: usize) -> String { let (n, unit) = if b >= 1e9 { (format!("{:.digits$}", b / 1e9), key("{n} Gbps")) } else if b >= 1e6 { (format!("{:.digits$}", b / 1e6), key("{n} Mbps")) } else { (format!("{:.0}", b / 1e3), key("{n} Kbps")) }; fill(unit, &[("n", &num(&n))]) }
/// The same for a card, where room is short.
fn brief(b: f32) -> String { bits_to(b as f64, if (1e7..1e9).contains(&b) { 0 } else { 1 }) }
fn mbs(b: f64) -> String { fill("{n} MB/s", &[("n", &num(&format!("{:.1}", b / 1048576.0)))]) }
fn mb(n: u64) -> String { fill("{n} MB", &[("n", &commas(n))]) }
fn per_second(n: f64) -> String { fill("{n} a second", &[("n", &commas(n as u64))]) }
/// The next 1, 2 or 5 step above `v`, so a graph's scale is a round number that rarely jumps.
fn nice(v: f64, least: f64) -> f64 {
    let mut s = least;
    loop { for m in [1.0, 2.0, 5.0] { if s * m >= v { return s * m; } } s *= 10.0; }
}
fn text(u: &[u16]) -> String { String::from_utf16_lossy(&u[..u.iter().position(|c| *c == 0).unwrap_or(u.len())]).trim().to_string() }

/// Remembers counters between samples, and a minute of history for each line.
#[derive(Default)]
struct Past { last: HashMap<String, (Instant, Vec<u64>)>, lines: HashMap<String, Vec<VecDeque<f32>>>, engines: HashMap<String, Vec<Engine>> }
/// When a GPU engine was last read, its running time then, and how busy it was before that.
type Engine = (Instant, u64, f32);
impl Past {
    /// How much each counter grew since the last call, and over how many seconds.
    fn grew(&mut self, id: &str, now: &[u64]) -> Option<(Vec<f64>, f64)> {
        let t = Instant::now();
        let (at, old) = self.last.insert(id.to_string(), (t, now.to_vec()))?;
        (old.len() == now.len()).then(|| (now.iter().zip(&old).map(|(n, o)| n.saturating_sub(*o) as f64).collect(), (t - at).as_secs_f64().max(1e-3)))
    }
    /// Adds to the history. A first sample (`known` false) has nothing to compare with, so it is left out.
    fn push(&mut self, id: &str, v: &[f32], known: bool) -> Vec<Vec<f32>> {
        let l = self.lines.entry(id.to_string()).or_insert_with(|| vec![VecDeque::new(); v.len()]);
        if known { for (l, v) in l.iter_mut().zip(v) { if l.len() == SLOTS { l.pop_front(); } l.push_back(*v); } }
        l.iter().map(|l| l.iter().copied().collect()).collect()
    }
}

struct Perf { past: Past, n: u32, cpu: CpuFacts, dimms: Vec<Dimm>, speed: Option<(HANDLE, u64, u32)>, disks: Vec<Disk>, nets: Vec<Net>, gpus: Vec<Gpu> }

pub fn start(send: impl Fn(Vec<Dev>) + Send + 'static) -> mpsc::Sender<Ask> {
    let (tx, rx) = mpsc::channel::<Ask>();
    let _ = std::thread::Builder::new().spawn(move || {
        let mut p: Option<Perf> = None;
        let mut last: Option<Instant> = None;
        while let Ok(mut a) = rx.recv() {
            while let Ok(n) = rx.try_recv() { a = n; }
            // Too soon after the last sample to measure anything, and a graph slot is one second.
            if last.is_some_and(|l| l.elapsed().as_millis() < 400) { continue; }
            last = Some(Instant::now());
            send(p.get_or_insert_with(Perf::new).sample(&a));
        }
    });
    tx
}

impl Perf {
    pub fn new() -> Perf { Perf { past: Past::default(), n: 0, cpu: cpu_facts(), dimms: dimms(), speed: None, disks: vec![], nets: vec![], gpus: vec![] } }
    pub fn sample(&mut self, a: &Ask) -> Vec<Dev> {
        // Look for devices that came or went every ten samples; read their counters every time.
        if self.n % 10 == 0 { self.disks = disks(); self.nets = nets(); self.gpus = gpus(); }
        self.n += 1;
        let mut info: PERFORMANCE_INFORMATION = unsafe { std::mem::zeroed() };
        unsafe { K32GetPerformanceInfo(&mut info, size_of::<PERFORMANCE_INFORMATION>() as u32); }
        let mut out = vec![self.cpu(&info), self.mem(a.compressed, &info)];
        let Perf { past, disks, nets, gpus, n, .. } = self;
        out.extend(disks.iter().filter_map(|d| d.sample(past)));
        out.extend(nets.iter().filter_map(|d| d.sample(past)));
        out.extend(gpus.iter().enumerate().filter_map(|(i, d)| d.sample(i, past, (!a.full).then_some(*n as usize))));
        out
    }
}

// ---- CPU ----

#[derive(Default)]
struct CpuFacts { name: String, mhz: u32, cores: Vec<u8>, /** Each logical processor's place and speed class. */ each: Vec<(usize, u8)>, sockets: usize, cache: [u64; 4], virt: bool }

fn registry(key: *const u16, name: *const u16) -> Vec<u8> {
    let (mut b, mut n) = (vec![0u8; 512], 512u32);
    let e = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, key, name, RRF_RT_ANY, null_mut(), b.as_mut_ptr() as *mut _, &mut n) };
    b.truncate(if e == 0 { n as usize } else { 0 });
    b
}
fn cpu_facts() -> CpuFacts {
    let key = w!("HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0");
    let name: Vec<u16> = registry(key, w!("ProcessorNameString")).chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    let mhz = registry(key, w!("~MHz")).get(..4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let mut f = CpuFacts { name: text(&name), mhz, ..Default::default() };
    unsafe {
        let mut n = 0;
        GetLogicalProcessorInformationEx(RelationAll, null_mut(), &mut n);
        let mut b = vec![0u64; n as usize / 8 + 1];
        if GetLogicalProcessorInformationEx(RelationAll, b.as_mut_ptr() as *mut _, &mut n) != 0 {
            let b = std::slice::from_raw_parts(b.as_ptr() as *const u8, n as usize);
            let num = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
            let mut i = 0;
            while i + 20 <= b.len() && num(i + 4) > 0 {
                match num(i) as i32 {
                    RelationProcessorCore => {
                        f.cores.push(b[i + 9]);
                        if i + 42 <= b.len() && b[i + 40] == 0 { let m = num(i + 32) as u64 | (num(i + 36) as u64) << 32; f.each.extend((0..64).filter(|n| m >> n & 1 == 1).map(|n| (n, b[i + 9]))); }
                    }
                    RelationProcessorPackage => f.sockets += 1,
                    RelationCache => if let Some(c) = f.cache.get_mut(b[i + 8] as usize) { *c += num(i + 12) as u64; },
                    _ => {}
                }
                i += num(i + 4) as usize;
            }
        }
        // Under a hypervisor Windows hides the firmware flag, but then it is clearly on.
        f.virt = IsProcessorFeaturePresent(PF_VIRT_FIRMWARE_ENABLED) != 0 || std::arch::x86_64::__cpuid(1).ecx >> 31 == 1;
    }
    f
}
fn query<const N: usize>(class: i32) -> Vec<[u64; N]> {
    // Windows keeps processors in groups of up to 64 and only tells of one at a time.
    (0..unsafe { GetActiveProcessorGroupCount() }).flat_map(|group| {
        let (mut b, mut n) = (vec![[0u64; N]; 64], 0);
        let e = unsafe { NtQuerySystemInformationEx(class, &group as *const u16 as *const _, 2, b.as_mut_ptr() as *mut _, (b.len() * N * 8) as u32, &mut n) };
        b.truncate(if e >= 0 { n as usize / (N * 8) } else { 0 });
        b
    }).collect()
}
fn kb(b: u64) -> String { if b % (1 << 20) == 0 { mb(b >> 20) } else { fill("{n} KB", &[("n", &commas(b >> 10))]) } }

impl Perf {
    /// How fast the CPU ran since the last call, as a share of its base speed. Asks the counter directly:
    /// the usual library (PDH) spends 250 ms of CPU the first time it is used.
    fn boost(&mut self) -> Option<f64> {
        #[repr(C)]
        struct Id(PERF_COUNTER_IDENTIFIER, [u16; 8]);
        unsafe {
            if self.speed.is_none() {
                // "Processor Information": "% Processor Performance" and the count it is divided by.
                let id = |n| Id(PERF_COUNTER_IDENTIFIER { CounterSetGuid: windows_sys::core::GUID::from_u128(0xb4fc721a_0378_476f_89ba_a5a79f810b36), Status: 0, Size: size_of::<Id>() as u32, CounterId: n, InstanceId: !0, Index: 0, Reserved: 0 }, [95, 84, 111, 116, 97, 108, 0, 0]); // _Total
                let mut h = std::mem::zeroed();
                if PerfOpenQueryHandle(null(), &mut h) != 0 { return None; }
                let mut ids = [id(24), id(25)];
                PerfAddCounters(h, ids.as_mut_ptr() as *mut _, size_of_val(&ids) as u32);
                self.speed = Some((h, 0, 0));
            }
            let (h, sum, count) = self.speed.as_mut()?;
            // A 48-byte header, then for each counter: status, type, size, 0, data size, size, data.
            let (mut b, mut n) = ([0u64; 64], 0);
            if PerfQueryCounterData(*h, b.as_mut_ptr() as *mut _, 512, &mut n) != 0 || n != 48 + 32 + 32 || b[6] as u32 != 0 || b[10] as u32 != 0 { return None; }
            let (s, c) = (b[9], b[13] as u32);
            let (ds, dc) = (s.wrapping_sub(std::mem::replace(sum, s)), c.wrapping_sub(std::mem::replace(count, c)));
            (ds != s && dc > 0).then(|| ds as f64 / dc as f64 / 100.0).filter(|v| (0.01..10.0).contains(v))
        }
    }
    fn cpu(&mut self, info: &PERFORMANCE_INFORMATION) -> Dev {
        let boost = self.boost();
        // Idle, kernel (which includes idle), user, DPC and interrupt time, then the interrupt count.
        let t = query::<6>(8);
        let switches: u64 = query::<3>(23).iter().map(|c| c[0] & 0xffff_ffff).sum();
        let mut now: Vec<u64> = t.iter().flat_map(|c| c[..5].to_vec()).collect();
        now.push(t.iter().map(|c| c[5] & 0xffff_ffff).sum());
        now.push(switches);
        let (mut cores, mut v, mut irq, mut ctx) = (vec![], [0f32; 4], 0.0, 0.0);
        if let Some((d, secs)) = self.past.grew("cpu", &now) {
            let mut s = [0f64; 5];
            for c in d[..t.len() * 5].chunks(5) {
                for i in 0..5 { s[i] += c[i]; }
                cores.push((100.0 - c[0] * 100.0 / (c[1] + c[2]).max(1.0)).clamp(0.0, 100.0) as f32);
            }
            let all = (s[1] + s[2]).max(1.0) / 100.0;
            v = [100.0 - s[0] / all, (s[1] - s[0]) / all, s[3] / all, s[4] / all].map(|x| x.clamp(0.0, 100.0) as f32);
            (irq, ctx) = (d[t.len() * 5] / secs, d[t.len() * 5 + 1] / secs);
        }
        let mut h = self.past.push("cpu", &v[..2], !cores.is_empty());
        let f = &self.cpu;
        let ghz = |m: f64| fill("{n} GHz", &[("n", &num(&format!("{:.2}", m / 1000.0)))]);
        let speed = boost.map(|b| ghz(f.mhz as f64 * b));
        let up = unsafe { GetTickCount64() } / 1000;
        let top = f.cores.iter().max().copied().unwrap_or(0);
        let fast = f.cores.iter().filter(|c| **c == top).count();
        let kernel = h.pop().unwrap_or_default();
        let slow = if fast < f.cores.len() { (0..cores.len()).map(|i| f.each.iter().any(|e| e.0 == i && e.1 < top)).collect() } else { vec![] };
        let mut facts = vec![(key("Base speed"), ghz(f.mhz as f64)), (key("Sockets"), f.sockets.to_string()), (key("Cores"), if fast < f.cores.len() { fill("{n} ({fast} fast, {efficient} efficient)||processor cores", &[("n", &f.cores.len()), ("fast", &fast), ("efficient", &(f.cores.len() - fast))]) } else { f.cores.len().to_string() }), (key("Logical processors"), t.len().to_string()), (key("Virtualization"), if f.virt { tr("Enabled||virtualization") } else { tr("Disabled||virtualization") }.into())];
        for (i, n) in ["", key("L1 cache"), key("L2 cache"), key("L3 cache")].into_iter().enumerate() { if f.cache[i] > 0 { facts.push((n, kb(f.cache[i]))); } }
        Dev {
            id: "cpu".into(), kind: Kind::Cpu, name: tr("CPU").into(), model: f.name.clone(), bar: None,
            value: match &speed { Some(s) => format!("{}  {s}", percent(v[0] as f64, 0)), None => percent(v[0] as f64, 0) },
            plots: vec![Plot { label: key("Use||how busy a part is"), top: 100.0, top_text: percent(100.0, 0), lines: vec![(key("All work"), h.pop().unwrap_or_default()), (key("Windows itself (kernel)"), kernel)] }],
            figures: vec![(key("Use||how busy a part is"), percent(v[0] as f64, 0)), (key("Speed"), speed.unwrap_or("–".into())), (key("Processes"), commas(info.ProcessCount as u64)), (key("Threads"), commas(info.ThreadCount as u64)), (key("Handles"), commas(info.HandleCount as u64)), (key("Up time"), format!("{}:{:02}:{:02}:{:02}", up / 86400, up / 3600 % 24, up / 60 % 60, up % 60))],
            facts,
            more: vec![
                More::Head(key("Each processor")), More::Cores(cores, slow), More::Head(key("Where the time goes")),
                More::Kv(key("Programs"), percent((v[0] - v[1]).max(0.0) as f64, 1)), More::Kv(key("Windows"), percent((v[1] - v[2] - v[3]).max(0.0) as f64, 1)), More::Kv(key("Drivers"), fill("{percent} (interrupts and DPCs)", &[("percent", &percent((v[2] + v[3]) as f64, 1))])),
                More::Head(key("Every second")), More::Kv(key("Switches"), fill("{n} between threads", &[("n", &commas(ctx as u64))])), More::Kv(key("Interrupts"), fill("{n} from hardware", &[("n", &commas(irq as u64))])),
            ],
        }
    }
}

// ---- memory ----

#[derive(Debug)]
struct Dimm { slot: String, bank: String, maker: String, part: String, size: u64, mts: u16, kind: &'static str, form: &'static str }

/// Reads the memory modules from the firmware's own list (SMBIOS type 17). Empty slots have size 0.
fn dimms() -> Vec<Dimm> {
    let mut b = vec![];
    unsafe {
        let n = GetSystemFirmwareTable(RSMB, 0, null_mut(), 0);
        b.resize(n as usize, 0u8);
        GetSystemFirmwareTable(RSMB, 0, b.as_mut_ptr(), n);
    }
    parse_dimms(b.get(8..).unwrap_or(&[]))
}
fn parse_dimms(b: &[u8]) -> Vec<Dimm> {
    let (mut i, mut out) = (0, vec![]);
    while i + 4 <= b.len() && b[i + 1] >= 4 {
        let len = b[i + 1] as usize;
        let Some(s) = b.get(i..i + len) else { break };
        // The structure is followed by its strings, ended by an empty one.
        let mut e = i + len;
        while e + 1 < b.len() && (b[e], b[e + 1]) != (0, 0) { e += 1; }
        let strings: Vec<String> = b[i + len..e].split(|c| *c == 0).map(|s| String::from_utf8_lossy(s).trim().to_string()).collect();
        let at = |o: usize| s.get(o).copied().unwrap_or(0);
        let word = |o: usize| at(o) as u16 | (at(o + 1) as u16) << 8;
        let name = |o: usize| (at(o) as usize).checked_sub(1).and_then(|n| strings.get(n).cloned()).unwrap_or_default();
        if s[0] == 17 && len >= 0x15 {
            let size = match word(0x0c) { 0 | 0xffff => 0, 0x7fff => ((word(0x1c) as u64) | (word(0x1e) as u64 & 0x7fff) << 16) << 20, n if n & 0x8000 != 0 => (n as u64 & 0x7fff) << 10, n => (n as u64) << 20 };
            let kind = match at(0x12) { 0x18 => "DDR3", 0x1a => "DDR4", 0x1e => "LPDDR4", 0x22 => "DDR5", 0x23 => "LPDDR5", _ => "" };
            let form = match at(0x0e) { 9 => "DIMM", 0x0b => key("Soldered"), 0x0d => "SODIMM", _ => "" };
            out.push(Dimm { slot: name(0x10), bank: name(0x11), maker: name(0x17), part: name(0x1a), size, mts: if word(0x20) > 0 { word(0x20) } else { word(0x15) }, kind, form });
        }
        if s[0] == 127 { break; }
        i = e + 2;
    }
    // Some boards give every channel a "DIMM 0"; the bank tells them apart.
    let slots: Vec<String> = out.iter().map(|d: &Dimm| d.slot.clone()).collect();
    for d in &mut out { if !d.bank.is_empty() && slots.iter().filter(|s| **s == d.slot).count() > 1 { d.slot = format!("{}, {}", d.slot, d.bank); } }
    out
}

impl Perf {
    fn mem(&mut self, compressed: u64, i: &PERFORMANCE_INFORMATION) -> Dev {
        let pg = i.PageSize as u64;
        let (total, avail) = (i.PhysicalTotal as u64 * pg, i.PhysicalAvailable as u64 * pg);
        let used = total - avail.min(total);
        let cached = (i.SystemCache as u64 * pg).min(avail);
        let share = used as f32 * 100.0 / total.max(1) as f32;
        let mut installed = 0;
        unsafe { GetPhysicallyInstalledSystemMemory(&mut installed); }
        let installed = installed * 1024;
        let hist = self.past.push("mem", &[share], true).remove(0);
        let filled: Vec<&Dimm> = self.dimms.iter().filter(|d| d.size > 0).collect();
        let mut facts = vec![];
        if let Some(d) = filled.first() {
            if d.mts > 0 { facts.push((key("Speed"), fill("{n} MT/s", &[("n", &d.mts)]))); }
            facts.push((key("Slots used"), fill("{used} of {total}", &[("used", &filled.len()), ("total", &self.dimms.len())])));
            if !d.form.is_empty() { facts.push((key("Form factor"), tr(d.form).to_string())); }
        }
        if installed > total { facts.push((key("Kept by hardware"), mb(((installed - total) as f64 / 1048576.0).round() as u64))); }
        let kind = filled.first().map_or("", |d| d.kind);
        let mut more = vec![
            More::Head(key("Promised to programs")), More::Kv(key("Committed"), gb(i.CommitTotal as u64 * pg)), More::Kv(key("Limit"), fill("{size} with the page file", &[("size", &gb(i.CommitLimit as u64 * pg))])), More::Kv(key("Highest"), fill("{size} since Windows started", &[("size", &gb(i.CommitPeak as u64 * pg))])),
            More::Head(key("Used by Windows")), More::Kv(key("Compressed"), fill("{size} held in less space", &[("size", &gb(compressed))])), More::Kv(key("Paged pool"), gb(i.KernelPaged as u64 * pg)), More::Kv(key("Fixed pool"), fill("{size} that must stay in memory", &[("size", &gb(i.KernelNonpaged as u64 * pg))])),
        ];
        if !filled.is_empty() {
            more.push(More::Head(key("Modules")));
            more.extend(self.dimms.iter().map(|d| if d.size == 0 { More::Two(d.slot.clone(), tr("Empty||a memory slot").into(), String::new()) } else { More::Two(d.slot.clone(), [&d.maker, &d.part].into_iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" · "), fill("{n} GB", &[("n", &(d.size >> 30))])) }));
        }
        Dev {
            id: "mem".into(), kind: Kind::Mem, name: tr("Memory").into(), model: { let (n, unit) = gb_parts(installed.max(total)); format!("{} {kind}", fill(unit, &[("n", &num(n.trim_end_matches(".0")))])).trim().to_string() }, value: fill("{used} of {total}", &[("used", &gb(used)), ("total", &gb(total))]),
            plots: vec![Plot { label: key("In use"), top: 100.0, top_text: gb(total), lines: vec![("", hist)] }],
            bar: Some((share / 100.0, cached as f32 / total.max(1) as f32)),
            figures: vec![(key("In use"), gb(used)), (key("Available||memory"), gb(avail)), (key("Cached||memory"), gb(cached)), (key("Committed"), gb_of(i.CommitTotal as u64 * pg, i.CommitLimit as u64 * pg)), (key("Paged pool"), gb(i.KernelPaged as u64 * pg)), (key("Non-paged pool"), gb(i.KernelNonpaged as u64 * pg))],
            facts, more,
        }
    }
}

// ---- disks ----

struct Disk { n: u32, model: String, bus: &'static str, spin: Option<bool>, size: u64, volumes: Vec<(String, u64, u64)>, system: bool }

/// Opened without read or write access, which needs no administrator rights and does not wake a sleeping disk.
fn device(path: &str) -> Option<Handle> {
    let h = unsafe { CreateFileW(wide(path).as_ptr(), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, null(), OPEN_EXISTING, 0, null_mut()) };
    (h != INVALID_HANDLE_VALUE).then_some(Handle(h))
}
fn ioctl(h: &Handle, code: u32, input: &[u32]) -> Option<Vec<u64>> {
    let (mut b, mut n) = (vec![0u64; 256], 0);
    let ok = unsafe { DeviceIoControl(h.0, code, input.as_ptr() as *const _, (input.len() * 4) as u32, b.as_mut_ptr() as *mut _, 2048, &mut n, null_mut()) };
    (ok != 0).then_some(b)
}
fn disks() -> Vec<Disk> {
    let letters = unsafe { GetLogicalDrives() };
    let mut volumes: HashMap<u32, Vec<(String, u64, u64)>> = HashMap::new();
    for c in (0..26).filter(|i| letters >> i & 1 == 1).map(|i| (b'A' + i) as char) {
        let root = wide(&format!("{c}:\\"));
        if !matches!(unsafe { GetDriveTypeW(root.as_ptr()) }, 2 | 3) { continue; } // removable or fixed
        let Some(b) = device(&format!("\\\\.\\{c}:")).and_then(|h| ioctl(&h, IOCTL_STORAGE_GET_DEVICE_NUMBER, &[])) else { continue };
        if b[0] as u32 != FILE_DEVICE_DISK { continue; }
        let (mut free, mut all) = (0, 0);
        unsafe { GetDiskFreeSpaceExW(root.as_ptr(), null_mut(), &mut all, &mut free); }
        volumes.entry((b[0] >> 32) as u32).or_default().push((format!("{c}:"), free, all));
    }
    let home = std::env::var("SystemDrive").unwrap_or_default();
    (0..32).filter_map(|n| {
        let h = device(&format!("\\\\.\\PhysicalDrive{n}"))?;
        let d = ioctl(&h, IOCTL_STORAGE_QUERY_PROPERTY, &[StorageDeviceProperty as u32, 0, 0])?;
        let b = unsafe { std::slice::from_raw_parts(d.as_ptr() as *const u8, 2048) };
        let word = |o: usize| u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
        let name = |o: usize| { let s = word(o) as usize; if s == 0 || s >= 2047 { String::new() } else { String::from_utf8_lossy(b[s..].split(|c| *c == 0).next().unwrap_or(&[])).trim().to_string() } };
        let bus = match word(28) as i32 { BusTypeNvme => "NVMe", BusTypeSata | BusTypeAta => "SATA", BusTypeUsb => "USB", BusTypeVirtual | BusTypeFileBackedVirtual => VIRTUAL, _ => "" };
        // An answer of "no seek penalty" means there is nothing spinning.
        let spin = ioctl(&h, IOCTL_STORAGE_QUERY_PROPERTY, &[StorageDeviceSeekPenaltyProperty as u32, 0, 0]).map(|p| p[1] & 0xff != 0);
        let size = ioctl(&h, IOCTL_DISK_GET_DRIVE_GEOMETRY_EX, &[]).map_or(0, |g| g[3]);
        if size == 0 { return None; } // an empty card reader
        let volumes = volumes.remove(&n).unwrap_or_default();
        if bus == VIRTUAL && volumes.is_empty() { return None; } // a file Windows has mounted for itself
        Some(Disk { n, model: format!("{} {}", name(12), name(16)).trim().to_string(), bus, spin, size, system: volumes.iter().any(|v| v.0 == home), volumes })
    }).collect()
}
const VIRTUAL: &str = "Virtual";
impl Disk {
    /// "NVMe SSD", "USB disk".
    fn kind(&self) -> String {
        let bus: &[(&str, &dyn std::fmt::Display)] = &[("bus", &self.bus)];
        match (self.bus, self.spin) {
            (VIRTUAL, _) => tr("Virtual disk").into(),
            ("", Some(true)) => tr("hard disk").into(),
            ("", Some(false)) => tr("SSD").into(),
            ("", None) => tr("disk").into(),
            (_, Some(true)) => fill("{bus} hard disk||bus: SATA or USB", bus),
            (_, Some(false)) => fill("{bus} SSD||bus: NVMe, SATA or USB", bus),
            (_, None) => fill("{bus} disk||bus: NVMe, SATA or USB", bus),
        }
    }
    fn sample(&self, past: &mut Past) -> Option<Dev> {
        let b = ioctl(&device(&format!("\\\\.\\PhysicalDrive{}", self.n))?, IOCTL_DISK_PERFORMANCE, &[])?;
        // Read, written, read time, write time, idle time, then read and write counts, queue, splits, and the clock.
        let id = format!("disk{}", self.n);
        let now = [b[0], b[1], b[2] + b[3], b[4], b[5] & 0xffff_ffff, b[5] >> 32, b[7]];
        let (mut v, mut wait, mut ops) = ([0f32; 3], 0.0, [0.0; 2]);
        let d = past.grew(&id, &now);
        let known = d.is_some();
        if let Some((d, secs)) = d {
            v = [(100.0 - d[3] * 100.0 / d[6].max(1.0)).clamp(0.0, 100.0) as f32, (d[0] / secs) as f32, (d[1] / secs) as f32];
            if d[4] + d[5] > 0.0 { wait = d[2] / (d[4] + d[5]) / 1e4; }
            ops = [d[4] / secs, d[5] / secs];
        }
        let mut h = past.push(&id, &v, known);
        let (write, read) = (h.pop()?, h.pop()?);
        let top = nice(write.iter().chain(&read).copied().fold(0.0, f32::max) as f64 / 1048576.0, 1.0);
        let letters: Vec<&str> = self.volumes.iter().map(|v| v.0.as_str()).collect();
        let mut more = vec![More::Head(key("Requests")), More::Kv(key("Reads"), per_second(ops[0])), More::Kv(key("Writes"), per_second(ops[1])), More::Kv(key("Waiting"), fill("{n} right now", &[("n", &(b[6] & 0xffff_ffff))]))];
        if !self.volumes.is_empty() { more.push(More::Head(key("Drives on it"))); }
        more.extend(self.volumes.iter().map(|(l, free, all)| if *all == 0 { More::Two(l.clone(), tr("Locked or not readable").into(), String::new()) } else { More::Two(l.clone(), fill("{free} free of {total}", &[("free", &gb(*free)), ("total", &gb(*all))]), fill("{percent} full", &[("percent", &percent(100.0 - *free as f64 * 100.0 / *all as f64, 0))])) }));
        Some(Dev {
            id, kind: Kind::Disk, name: if letters.is_empty() { fill("Disk {n}", &[("n", &self.n)]) } else { fill("Disk {n} ({letters})", &[("n", &self.n), ("letters", &letters.join(" "))]) }, model: self.model.clone(), bar: None,
            value: format!("{}  {}", percent(v[0] as f64, 0), self.kind()),
            plots: vec![Plot { label: key("Active time"), top: 100.0, top_text: percent(100.0, 0), lines: vec![("", h.pop()?)] }, Plot { label: key("Transfer"), top: (top * 1048576.0) as f32, top_text: fill("{n} MB/s", &[("n", &commas(top as u64))]), lines: vec![(key("Read||from a disk"), read), (key("Write||to a disk"), write)] }],
            figures: vec![(key("Active time"), percent(v[0] as f64, 0)), (key("Response time"), fill("{n} ms", &[("n", &num(&format!("{wait:.1}")))])), (key("Read||from a disk"), mbs(v[1] as f64)), (key("Write||to a disk"), mbs(v[2] as f64))],
            facts: vec![(key("Capacity"), gb(self.size)), (key("Type"), self.kind()), (key("Windows is on it"), if self.system { tr("Yes") } else { tr("No") }.into())],
            more,
        })
    }
}

// ---- network ----

struct Net { luid: NET_LUID_LH, name: String, model: String, wifi: bool, v4: Vec<String>, v6: Vec<String>, gateway: Vec<String>, dns: Vec<String>, mac: String }

unsafe fn address(a: &SOCKET_ADDRESS) -> String {
    if a.lpSockaddr.is_null() { return String::new(); }
    match (*a.lpSockaddr).sa_family {
        AF_INET => std::net::Ipv4Addr::from((*(a.lpSockaddr as *const SOCKADDR_IN)).sin_addr.S_un.S_addr.to_ne_bytes()).to_string(),
        AF_INET6 => std::net::Ipv6Addr::from((*(a.lpSockaddr as *const SOCKADDR_IN6)).sin6_addr.u.Byte).to_string(),
        _ => String::new(),
    }
}
/// Real adapters that are connected. Tunnels and virtual switches would count the same traffic twice.
fn nets() -> Vec<Net> {
    let (mut b, mut out) = (vec![0u64; 8 << 10], vec![]);
    unsafe {
        let mut n = (b.len() * 8) as u32;
        let mut e = GetAdaptersAddresses(0, GAA_FLAG_INCLUDE_GATEWAYS, null(), b.as_mut_ptr() as *mut _, &mut n);
        if e == ERROR_BUFFER_OVERFLOW { b = vec![0; n as usize / 8 + 512]; n = (b.len() * 8) as u32; e = GetAdaptersAddresses(0, GAA_FLAG_INCLUDE_GATEWAYS, null(), b.as_mut_ptr() as *mut _, &mut n); }
        let mut p = if e == 0 { b.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH } else { null() };
        while !p.is_null() {
            let a = &*p;
            p = a.Next;
            let mut row: MIB_IF_ROW2 = std::mem::zeroed();
            row.InterfaceLuid = a.Luid;
            if a.OperStatus != 1 || GetIfEntry2(&mut row) != 0 || row.InterfaceAndOperStatusFlags._bitfield & 1 == 0 { continue; }
            let mut t = Net { luid: a.Luid, name: text(&row.Alias), model: text(&row.Description), wifi: row.Type == 71, v4: vec![], v6: vec![], gateway: vec![], dns: vec![], mac: a.PhysicalAddress[..(a.PhysicalAddressLength as usize).min(8)].iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join("-") };
            let mut u = a.FirstUnicastAddress;
            while !u.is_null() { let s = address(&(*u).Address); if s.contains(':') { t.v6.push(s) } else { t.v4.push(s) } u = (*u).Next; }
            let mut g = a.FirstGatewayAddress;
            while !g.is_null() { t.gateway.push(address(&(*g).Address)); g = (*g).Next; }
            let mut d = a.FirstDnsServerAddress;
            while !d.is_null() { t.dns.push(address(&(*d).Address)); d = (*d).Next; }
            out.push(t);
        }
    }
    out
}
impl Net {
    fn sample(&self, past: &mut Past) -> Option<Dev> {
        let mut r: MIB_IF_ROW2 = unsafe { std::mem::zeroed() };
        r.InterfaceLuid = self.luid;
        if unsafe { GetIfEntry2(&mut r) } != 0 { return None; }
        let id = format!("net{}", unsafe { self.luid.Value });
        let (mut v, mut pk) = ([0f32; 2], [0.0; 2]);
        let packets = [r.InUcastPkts + r.InNUcastPkts, r.OutUcastPkts + r.OutNUcastPkts];
        let d = past.grew(&id, &[r.InOctets, r.OutOctets, packets[0], packets[1]]);
        let known = d.is_some();
        if let Some((d, s)) = d { v = [(d[0] * 8.0 / s) as f32, (d[1] * 8.0 / s) as f32]; pk = [d[2] / s, d[3] / s]; }
        let mut h = past.push(&id, &v, known);
        let (up, down) = (h.pop()?, h.pop()?);
        let top = nice(up.iter().chain(&down).copied().fold(0.0, f32::max) as f64, 1e5);
        let mut more = vec![More::Head(key("Addresses"))];
        for (l, v) in [("IPv4", &self.v4), ("IPv6", &self.v6), (key("Router"), &self.gateway), ("DNS", &self.dns)] { if !v.is_empty() { more.push(More::Kv(l, v.join("  "))); } }
        if !self.mac.is_empty() { more.push(More::Kv(key("Hardware"), self.mac.clone())); }
        more.extend([
            More::Head(key("Packets")), More::Kv(key("Received"), per_second(pk[0])), More::Kv(key("Sent"), per_second(pk[1])), More::Kv(key("Problems"), match r.InErrors + r.OutErrors + r.InDiscards + r.OutDiscards { 0 => tr("None||no problems").into(), n => fill("{n} lost or damaged||packets", &[("n", &commas(n))]) }),
            More::Head(key("Since it connected")), More::Kv(key("Received"), gb(r.InOctets)), More::Kv(key("Sent"), gb(r.OutOctets)),
        ]);
        let mut facts = vec![(key("Type"), if self.wifi { tr("Wi-Fi") } else { tr("Wired") }.to_string()), (key("Link speed"), bits(r.ReceiveLinkSpeed as f64))];
        if let Some(a) = self.v4.first() { facts.push((key("IPv4 address"), a.clone())); }
        if let Some(a) = self.v6.first() { facts.push((key("IPv6 address"), a.clone())); }
        Some(Dev {
            id, kind: Kind::Net, name: self.name.clone(), model: self.model.clone(), bar: None, value: format!("↓ {} ↑ {}", brief(v[0]), brief(v[1])),
            plots: vec![Plot { label: key("Traffic"), top: top as f32, top_text: bits_to(top, 0), lines: vec![(key("Receive"), down), (key("Send"), up)] }],
            figures: vec![(key("Receive"), bits(v[0] as f64)), (key("Send"), bits(v[1] as f64))],
            facts, more,
        })
    }
}

// ---- GPUs ----

pub struct Gpu { h: u32, luid: LUID, name: String, driver: String, dedicated: u64, shared: u64, nodes: Vec<String>, segments: u32 }
impl Drop for Gpu {
    fn drop(&mut self) { unsafe { D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: self.h }); } }
}
unsafe fn adapter<T>(h: u32, kind: i32, v: &mut T) -> bool {
    D3DKMTQueryAdapterInfo(&mut D3DKMT_QUERYADAPTERINFO { hAdapter: h, Type: kind, pPrivateDriverData: v as *mut T as *mut c_void, PrivateDriverDataSize: size_of::<T>() as u32 }) >= 0
}
unsafe fn stats(luid: LUID, kind: i32, i: u32) -> Option<D3DKMT_QUERYSTATISTICS_RESULT> {
    let mut q: D3DKMT_QUERYSTATISTICS = std::mem::zeroed();
    (q.Type, q.AdapterLuid) = (kind, luid);
    q.Anonymous.QueryNode.NodeId = i; // the segment number shares this place
    let q = &mut q as *mut D3DKMT_QUERYSTATISTICS;
    (D3DKMTQueryStatistics(q) >= 0).then(|| (*q).QueryResult)
}
pub fn gpus() -> Vec<Gpu> {
    let mut out: Vec<Gpu> = vec![];
    unsafe {
        let mut list: [D3DKMT_ADAPTERINFO; 16] = std::mem::zeroed();
        let mut e = D3DKMT_ENUMADAPTERS2 { NumAdapters: 16, pAdapters: list.as_mut_ptr() };
        if D3DKMTEnumAdapters2(&mut e) < 0 { return out; }
        for a in &list[..(e.NumAdapters as usize).min(16)] {
            let mut g = Gpu { h: a.hAdapter, luid: a.AdapterLuid, name: String::new(), driver: String::new(), dedicated: 0, shared: 0, nodes: vec![], segments: 0 };
            let mut kind = 0u32;
            // It must be able to draw (bit 0) and not be a software stand-in (bit 2).
            if !adapter(g.h, KMTQAITYPE_ADAPTERTYPE, &mut kind) || kind & 5 != 1 { continue; }
            if out.iter().any(|o| (o.luid.LowPart, o.luid.HighPart) == (g.luid.LowPart, g.luid.HighPart)) { continue; }
            let mut r: D3DKMT_ADAPTERREGISTRYINFO = std::mem::zeroed();
            if adapter(g.h, KMTQAITYPE_ADAPTERREGISTRYINFO, &mut r) { g.name = text(&r.AdapterString); }
            let mut s: D3DKMT_SEGMENTSIZEINFO = std::mem::zeroed();
            if adapter(g.h, KMTQAITYPE_GETSEGMENTSIZE, &mut s) { (g.dedicated, g.shared) = (s.DedicatedVideoMemorySize, s.SharedSystemMemorySize); }
            let mut v = 0u64;
            if adapter(g.h, KMTQAITYPE_UMD_DRIVER_VERSION, &mut v) && v != 0 { g.driver = format!("{}.{}.{}.{}", v >> 48, v >> 32 & 0xffff, v >> 16 & 0xffff, v & 0xffff); }
            let Some(i) = stats(g.luid, D3DKMT_QUERYSTATISTICS_ADAPTER, 0) else { continue };
            g.segments = i.AdapterInformation.NbSegments.min(64);
            for n in 0..i.AdapterInformation.NodeCount.min(64) {
                let mut m: D3DKMT_NODEMETADATA = std::mem::zeroed();
                m.NodeOrdinalAndAdapterIndex = n;
                let ok = adapter(g.h, KMTQAITYPE_NODEMETADATA, &mut m);
                let (ty, label) = (m.NodeData.EngineType, m.NodeData.FriendlyName);
                g.nodes.push(match ty { _ if !ok => "Other".into(), DXGK_ENGINE_TYPE_3D => "3D".into(), DXGK_ENGINE_TYPE_VIDEO_DECODE => "Video decode".into(), DXGK_ENGINE_TYPE_VIDEO_ENCODE => "Video encode".into(), DXGK_ENGINE_TYPE_VIDEO_PROCESSING => "Video processing".into(), DXGK_ENGINE_TYPE_COPY => "Copy".into(), _ => match text(&label).trim_end_matches(|c: char| c.is_ascii_digit() || c == '_' || c == ' ') { "" => "Other".into(), "Video Decode" => "Video decode".into(), "Video Encode" => "Video encode".into(), "OFA" => "Optical flow".into(), s => s.replace('_', " ") } });
            }
            out.push(g);
        }
    }
    out
}
impl Gpu {
    /// Which card it is, as Windows' counters write it.
    pub fn luid(&self) -> (u32, u32) { (self.luid.HighPart as u32, self.luid.LowPart) }
    pub fn name(&self) -> &str { &self.name }
    /// What the Performance page knows it by.
    pub fn id(&self) -> String { format!("gpu{:x}.{:x}", self.luid.HighPart, self.luid.LowPart) }
    /// It has memory of its own, not only what Windows lends it.
    pub fn owns(&self) -> bool { self.dedicated > 0 }
    /// Its own memory in use and in all, or what Windows lends it if it has none.
    pub fn memory(&self) -> (u64, u64) {
        let (own, lent) = self.resident();
        if self.dedicated > 0 { (own, self.dedicated) } else { (lent, self.shared) }
    }
    /// What Windows lends it out of the PC's memory.
    pub fn lent(&self) -> u64 { self.resident().1 }
    fn resident(&self) -> (u64, u64) {
        let (mut own, mut lent) = (0, 0);
        for i in 0..self.segments { if let Some(s) = unsafe { stats(self.luid, D3DKMT_QUERYSTATISTICS_SEGMENT, i) } { let s = unsafe { s.SegmentInformation }; if s.Aperture != 0 { lent += s.BytesResident } else { own += s.BytesResident } } }
        (own, lent)
    }
    /// Reading one engine takes about 0.3 ms, and a PC may have thirty. While the page is closed (`turn`),
    /// idle engines take turns. Running time only ever adds up, so a late reading is still a true average.
    fn sample(&self, n: usize, past: &mut Past, turn: Option<usize>) -> Option<Dev> {
        let id = self.id();
        let (own, lent) = self.resident();
        let mut p: D3DKMT_ADAPTER_PERFDATA = unsafe { std::mem::zeroed() };
        unsafe { adapter(self.h, KMTQAITYPE_ADAPTERPERFDATA, &mut p); }
        let read = |i: usize| unsafe { stats(self.luid, D3DKMT_QUERYSTATISTICS_NODE, i as u32).map_or(0, |s| s.NodeInformation.GlobalInformation.RunningTime as u64) };
        let known = past.engines.contains_key(&id);
        let busy = past.engines.entry(id.clone()).or_insert_with(|| (0..self.nodes.len()).map(|i| (Instant::now(), read(i), 0.0)).collect());
        if known {
            for (i, e) in busy.iter_mut().enumerate() {
                if turn.is_some_and(|t| i > 0 && e.2 == 0.0 && i % 8 != t % 8) { continue; }
                let (now, at) = (read(i), Instant::now());
                *e = (at, now, (now.saturating_sub(e.1) as f64 / (at - e.0).as_secs_f64().max(1e-3) / 1e5).clamp(0.0, 100.0) as f32);
            }
        }
        // Engines of one kind are shown as one, by the busiest of them; so is the GPU as a whole.
        let mut engines: Vec<(&str, f32)> = vec![];
        for (name, v) in self.nodes.iter().zip(busy.iter().map(|e| e.2)) {
            match engines.iter_mut().find(|e| e.0 == name) { Some(e) => e.1 = e.1.max(v), None => engines.push((name, v)) }
        }
        let used = engines.iter().map(|e| e.1).fold(0.0, f32::max);
        let memory = if self.dedicated > 0 { (own, self.dedicated) } else { (lent, self.shared) };
        let mut h = past.push(&id, &[used, memory.0 as f32 * 100.0 / memory.1.max(1) as f32], known);
        let mem = h.pop()?;
        let heat = (p.Temperature > 0).then(|| fill("{n} °C", &[("n", &(p.Temperature as f32 / 10.0).round())]));
        let of = |name: &str| engines.iter().find(|e| e.0 == name).map(|e| percent(e.1 as f64, 0));
        let mut figures = vec![(key("Use||how busy a part is"), percent(used as f64, 0))];
        if let Some(t) = &heat { figures.push((key("Temperature"), t.clone())); }
        if self.dedicated > 0 { figures.push((key("Dedicated memory"), gb_of(own, self.dedicated))); }
        figures.push((key("Shared memory||of a graphics card"), gb_of(lent, self.shared)));
        let mut facts = vec![];
        for (l, e) in [("3D", "3D"), (key("Copy||a part of a graphics card"), "Copy"), (key("Video decode"), "Video decode"), (key("Video encode"), "Video encode")] { if let Some(v) = of(e) { facts.push((l, v)); } }
        if !self.driver.is_empty() { facts.push((key("Driver version"), self.driver.clone())); }
        let mut more = vec![More::Head(key("Engines"))];
        more.extend(engines.iter().map(|(n, v)| More::Two(engine_name(n), match self.nodes.iter().filter(|x| x == n).count() { 1 => tr("1 engine").into(), c => count("{n} engines, the busiest shown", c, &[]) }, percent(*v as f64, 1))));
        if p.Temperature > 0 || p.FanRPM > 0 || p.Power > 0 {
            more.push(More::Head(key("Card")));
            if let Some(t) = &heat { more.push(More::Kv(key("Temperature"), t.clone())); }
            if p.FanRPM > 0 { more.push(More::Kv(key("Fan"), fill("{n} turns a minute", &[("n", &commas(p.FanRPM as u64))]))); }
            if p.Power > 0 { more.push(More::Kv(key("Power"), fill("{percent} of its limit", &[("percent", &percent(p.Power as f64 / 10.0, 0))]))); }
            if p.MemoryFrequency > 0 { more.push(More::Kv(key("Memory clock"), fill("{n} MHz", &[("n", &commas((p.MemoryFrequency as f64 / 1e6).round() as u64))]))); }
        }
        Some(Dev {
            id, kind: Kind::Gpu, name: fill("GPU {n}||a graphics card and its number", &[("n", &n)]), model: self.name.clone(), bar: None, value: match heat { Some(t) => format!("{}  {t}", percent(used as f64, 0)), None => percent(used as f64, 0) },
            plots: vec![Plot { label: key("Use||how busy a part is"), top: 100.0, top_text: percent(100.0, 0), lines: vec![("", h.pop()?)] }, Plot { label: if self.dedicated > 0 { key("Dedicated memory") } else { key("Shared memory||of a graphics card") }, top: 100.0, top_text: gb(memory.1), lines: vec![("", mem)] }],
            figures, facts, more,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scales_and_units() {
        assert_eq!(gb_of(12 << 30, 32 << 30), "12.0 of 32.0 GB");
        assert_eq!((nice(0.0, 1.0), nice(3.0, 1.0), nice(51.0, 1.0)), (1.0, 5.0, 100.0));
        assert_eq!((gb(64 << 30), bits(2.5e9), bits(4e4)), ("64.0 GB".into(), "2.5 Gbps".into(), "40 Kbps".into()));
    }
    #[test]
    fn reads_a_memory_module() {
        let mut s = vec![0u8; 0x22];
        (s[0], s[1], s[0x0c], s[0x0d], s[0x0e], s[0x10], s[0x12], s[0x17], s[0x20], s[0x21]) = (17, 0x22, 0, 0x40, 9, 1, 0x22, 2, 0x70, 0x17);
        s.extend(b"DIMM_A2\0Maker\0\0");
        s.extend([127, 4, 0, 0, 0, 0]);
        let d = parse_dimms(&s);
        assert_eq!((d.len(), d[0].slot.as_str(), d[0].maker.as_str(), d[0].size, d[0].mts, d[0].kind), (1, "DIMM_A2", "Maker", 16 << 30, 6000, "DDR5"));
    }
    #[test]
    fn this_pc_makes_sense() {
        let mut p = Perf::new();
        p.sample(&Ask { full: true, compressed: 0 });
        let t = Instant::now();
        while t.elapsed().as_millis() < 300 { std::hint::black_box(t.elapsed()); }
        let d = p.sample(&Ask { full: true, compressed: 0 });
        assert!(d[0].kind == Kind::Cpu && d[0].plots[0].lines[0].1.len() == 1);
        assert!(d[0].figures[1].1.ends_with(" GHz"), "{}", d[0].figures[1].1);
        let More::Cores(c, _) = &d[0].more[1] else { panic!() };
        assert!(c.len() == std::thread::available_parallelism().unwrap().get() && c.iter().any(|v| *v > 50.0), "one processor is busy with this test");
        assert!(d.iter().any(|d| d.kind == Kind::Disk && d.facts.iter().any(|f| f.0 == "Windows is on it" && f.1 == "Yes")));
        for d in &d { for p in &d.plots { for l in &p.lines { assert!(l.1.iter().all(|v| v.is_finite() && *v >= 0.0 && *v <= p.top * 1.001), "{} {}", d.name, p.label); } } }
    }
}
