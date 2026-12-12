// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! GPU use of each process, from Windows' own counters. They cover every user's processes without administrator
//! rights, and one reading takes about a millisecond. Only read while a GPU column is showing.
use std::{collections::HashMap, ptr::null, sync::mpsc, time::Instant};
use windows_sys::{core::GUID, Win32::{Foundation::{ERROR_NOT_ENOUGH_MEMORY, HANDLE}, System::Performance::*}};

#[derive(Clone, Default, Debug)]
pub struct Use { /** Of its busiest engine, in percent. */ pub busy: f32, pub engine: String, pub mem: u64 }
#[derive(Default)]
pub struct Gpus { /** The busiest engine of any GPU, in percent. */ pub busy: f32, /** Of the GPU with the most memory: in use, and in all. */ pub memory: (u64, u64), pub procs: HashMap<u32, Use> }

/// Reads whenever asked, on a thread of its own, because a driver may take its time to answer.
pub fn start(send: impl Fn(Gpus) + Send + 'static) -> mpsc::Sender<()> {
    let (tx, rx) = mpsc::channel::<()>();
    let _ = std::thread::Builder::new().spawn(move || {
        let mut r: Option<Reader> = None;
        while rx.recv().is_ok() {
            while rx.try_recv().is_ok() {}
            if let Some(g) = r.get_or_insert_with(Reader::new).read() { send(g); }
        }
    });
    tx
}

struct Reader { engines: Option<HANDLE>, memory: [Option<HANDLE>; 2], cards: Vec<crate::perf::Gpu>, buf: Vec<u64>, last: HashMap<String, u64>, at: Option<Instant> }

/// A query for one counter of every instance of a set.
fn query(set: u128, counter: u32) -> Option<HANDLE> {
    #[repr(C)]
    struct Id(PERF_COUNTER_IDENTIFIER, [u16; 4]);
    unsafe {
        let mut h = std::mem::zeroed();
        if PerfOpenQueryHandle(null(), &mut h) != 0 { return None; }
        let mut id = Id(PERF_COUNTER_IDENTIFIER { CounterSetGuid: GUID::from_u128(set), Status: 0, Size: size_of::<Id>() as u32, CounterId: counter, InstanceId: !0, Index: 0, Reserved: 0 }, [42, 0, 0, 0]); // *
        let ok = PerfAddCounters(h, &mut id as *mut _ as *mut _, size_of::<Id>() as u32) == 0 && id.0.Status == 0;
        if !ok { PerfCloseQueryHandle(h); }
        ok.then_some(h)
    }
}

impl Reader {
    fn new() -> Reader {
        // "GPU Engine": Running Time. "GPU Process Memory": Local Usage and Non Local Usage. Task Manager
        // shows Dedicated Usage, which keeps counting memory some programs gave back: gigabytes the card does not have in use.
        const MEMORY: u128 = 0xf802502b_77b4_4713_81b3_3be05759da5d;
        Reader { engines: query(0x978c167d_4764_4d9c_9824_14747351dc81, 1), memory: [query(MEMORY, 2), query(MEMORY, 3)], cards: crate::perf::gpus(), buf: vec![0; 64 << 10], last: HashMap::new(), at: None }
    }
    /// Each instance's name and value.
    fn values(&mut self, h: HANDLE) -> Vec<(String, u64)> {
        let mut n = 0;
        loop {
            let e = unsafe { PerfQueryCounterData(h, self.buf.as_mut_ptr() as *mut _, (self.buf.len() * 8) as u32, &mut n) };
            if e == ERROR_NOT_ENOUGH_MEMORY && n as usize > self.buf.len() * 8 { self.buf = vec![0; n as usize / 8 * 5 / 4]; continue; }
            if e != 0 { return vec![]; }
            break;
        }
        parse(unsafe { std::slice::from_raw_parts(self.buf.as_ptr() as *const u8, (n as usize).min(self.buf.len() * 8)) })
    }
    fn read(&mut self) -> Option<Gpus> {
        let mut out = Gpus::default();
        let now = self.values(self.engines?);
        let t = Instant::now();
        let span = self.at.replace(t).map(|a| (t - a).as_secs_f64().max(1e-3) * 1e7);
        let old = std::mem::take(&mut self.last);
        let mut engines: HashMap<&str, f32> = HashMap::new();
        for (name, v) in &now {
            let (Some((pid, rest)), Some(span)) = (owner(name), span) else { continue };
            // A new name has no earlier reading to compare with, so it counts from the next one.
            let busy = old.get(name).map_or(0.0, |o| (v.saturating_sub(*o) as f64 * 100.0 / span) as f32).min(100.0);
            let (engine, kind) = rest.split_once("_engtype_").unwrap_or((rest, ""));
            *engines.entry(engine).or_default() += busy;
            let u = out.procs.entry(pid).or_default();
            if busy > u.busy { (u.busy, u.engine) = (busy, kind_name(kind)); }
        }
        out.busy = engines.values().copied().fold(0.0, f32::max).min(100.0);
        self.last = now.into_iter().collect();
        for h in self.memory.into_iter().flatten() { for (name, v) in self.values(h) { if let Some((pid, _)) = owner(&name) { out.procs.entry(pid).or_default().mem += v; } } }
        out.memory = self.cards.iter().map(|g| g.memory()).max_by_key(|m| m.1).unwrap_or_default();
        Some(out)
    }
}
/// "pid_12_luid_0x0_0x1_phys_0_eng_3_engtype_3D" belongs to 12.
fn owner(name: &str) -> Option<(u32, &str)> { let (p, rest) = name.strip_prefix("pid_")?.split_once('_')?; Some((p.parse().ok()?, rest)) }
fn kind_name(k: &str) -> String {
    match k.trim_end_matches(|c: char| c.is_ascii_digit() || c == '_' || c == ' ') {
        _ if k == "3D" => "3D".into(),
        "VideoDecode" => "Video decode".into(),
        "VideoEncode" => "Video encode".into(),
        "VideoProcessing" => "Video processing".into(),
        "" => "Other".into(),
        s => s.replace('_', " "),
    }
}
/// A 48-byte header and a 16-byte one for the counter, the size and number of instances, then for each
/// instance: size, ID and name, then data size, whole size and the data.
fn parse(b: &[u8]) -> Vec<(String, u64)> {
    let u = |o: usize| b.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let (mut at, mut out) = (72, vec![]);
    if u(48) != Some(0) || u(52) != Some(4) { return out; }
    for _ in 0..u(68).unwrap_or(0) {
        let Some(head) = u(at).filter(|h| *h >= 8) else { break };
        let (Some(name), Some(size), Some(data)) = (b.get(at + 8..at + head), u(at + head + 4).filter(|s| *s >= 8), b.get(at + head + 8..at + head + 16)) else { break };
        let name: Vec<u16> = name.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
        out.push((String::from_utf16_lossy(&name), u64::from_le_bytes(data.try_into().unwrap())));
        at += head + size;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_names_and_kinds() {
        assert_eq!(owner("pid_12_luid_0x0_0x1_phys_0"), Some((12, "luid_0x0_0x1_phys_0")));
        assert_eq!((kind_name("3D"), kind_name("Compute_1"), kind_name("VideoDecode"), kind_name("")), ("3D".into(), "Compute".into(), "Video decode".into(), "Other".into()));
        assert!(parse(&[0; 60]).is_empty() && parse(&[1; 200]).is_empty());
    }
    /// A PC without a GPU has nothing to read, which is fine too.
    #[test]
    fn this_pc_makes_sense() {
        let mut r = Reader::new();
        let Some(g) = r.read() else { return };
        assert!(g.procs.values().all(|u| u.busy == 0.0), "the first reading has nothing to compare with");
        std::thread::sleep(std::time::Duration::from_millis(300));
        let t = Instant::now();
        let g = r.read().unwrap();
        println!("{} processes in {:?}, busiest engine {:.1}%", g.procs.len(), t.elapsed(), g.busy);
        // The numbers this asks for are the ones it means: what is in use fits the GPUs, shared memory included.
        if let Some(g) = g.procs.values().map(|u| u.mem).max() { println!("most memory of one process: {} MB", g >> 20); }
        assert!(g.procs.values().all(|u| (0.0..=100.0).contains(&u.busy) && u.mem < 1 << 40));
    }
}
