// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! What just spiked: which program suddenly needed a lot, and when. Only noted while Saihai's window is open.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sort { Cpu, Mem, Io }
#[derive(Clone, Debug)]
pub struct Spike { pub key: Key, exe: String, pub title: String, pub sort: Sort, /** Percent, bytes grown, or bytes a second. */ pub most: f64, /** What memory grew from. */ base: f64, from: Instant, to: Instant }
impl Spike {
    pub fn what(&self) -> String {
        match self.sort { Sort::Cpu => fill("{percent} CPU||how much a program used", &[("percent", &percent(self.most, 0))]), Sort::Mem => fill("{size} more memory", &[("size", &size(self.most as u64))]), Sort::Io => fill("{rate} read and written", &[("rate", &rate(self.most))]) }
    }
    pub fn when(&self, now: Instant) -> String {
        let (long, past) = ((self.to - self.from).as_secs() + 1, now.saturating_duration_since(self.to).as_secs());
        let long = if long < 60 { count("{n} seconds||for how long", long as usize, &[]) } else { count("{n} minutes||for how long", long as usize / 60, &[]) };
        if past < MERGE { fill("now, for {time}", &[("time", &long)]) } else { fill("{when}, for {time}||when: like 3 minutes ago", &[("when", &ago(past as i64)), ("time", &long)]) }
    }
}
/// Spikes of one program this many seconds apart are one.
const MERGE: u64 = 5;
const GREW: u64 = 512 << 20;
const MOVED: f64 = 100.0 * 1048576.0;

/// What a program usually needs, all its processes together.
struct Usual { cpu: f64, io: f64, /** The last ten seconds. */ mem: std::collections::VecDeque<u64> }
#[derive(Default)]
pub struct Spikes { usual: HashMap<String, Usual>, pub list: Vec<Spike>, last: Option<Instant> }

impl Spikes {
    pub(super) fn look(&mut self, sys: &Sys, now: Instant) {
        if sys.samples < 2 { return; }
        // After a pause, nothing is known about what is usual.
        if self.last.is_none_or(|l| (now - l).as_secs() >= MERGE) { self.usual.clear(); }
        self.last = Some(now);
        let first = self.usual.is_empty();
        // Per program: CPU, memory and I/O, each with the process that has most of it.
        let mut all: HashMap<&str, [(f64, f64, Key); 3]> = HashMap::new();
        for p in sys.procs.values().filter(|p| p.key.0 != 0) {
            let e = all.entry(&p.exe).or_default();
            for (e, v) in e.iter_mut().zip([p.cpu as f64, p.mem as f64, p.io_rate]) { e.0 += v; if v >= e.1 { (e.1, e.2) = (v, p.key); } }
        }
        self.usual.retain(|k, _| all.contains_key(k.as_str()));
        // Two whole processors' worth is a lot on a PC with many of them.
        let busy = (200.0 / sys.ncpu.max(1.0) as f64).min(10.0);
        for (exe, [cpu, mem, io]) in all {
            if !self.usual.contains_key(exe) { self.usual.insert(exe.into(), if first { Usual { cpu: cpu.0, io: io.0, mem: [mem.0 as u64].into() } } else { Usual { cpu: 0.0, io: 0.0, mem: [0].into() } }); }
            let Some(u) = self.usual.get_mut(exe) else { continue };
            let least = u.mem.iter().min().copied().unwrap_or(0) as f64;
            let seen = [(Sort::Cpu, cpu.0 >= busy, cpu.0 >= u.cpu * 2.0, cpu.0, cpu.2, 0.0), (Sort::Mem, mem.0 - least >= GREW as f64, true, mem.0 - least, mem.2, least), (Sort::Io, io.0 >= MOVED, io.0 >= u.io * 2.0, io.0, io.2, 0.0)];
            u.cpu += (cpu.0 - u.cpu) * 0.1;
            u.io += (io.0 - u.io) * 0.1;
            if u.mem.len() >= 10 { u.mem.pop_front(); }
            u.mem.push_back(mem.0 as u64);
            for (sort, much, sudden, v, key, base) in seen {
                if !much || first { continue; }
                // One that goes on is the same spike, for as long as it lasts.
                match self.list.iter_mut().rev().find(|s| s.sort == sort && s.exe == exe && (now - s.to).as_secs() < MERGE) {
                    Some(s) => { let v = if sort == Sort::Mem { mem.0 - s.base } else { v }; s.to = now; if v > s.most { (s.most, s.key) = (v, key); } }
                    None if sudden => self.list.push(Spike { key, exe: exe.into(), title: String::new(), sort, most: v, base, from: now, to: now }),
                    None => {}
                }
            }
        }
        self.list.retain(|s| (now - s.to).as_secs() < 600);
        if self.list.len() > 100 { self.list.remove(0); }
    }
}

impl App {
    /// The names come later than the processes, and go with them.
    pub fn look_spikes(&mut self, now: Instant) {
        self.spikes.look(&self.sys, now);
        let mut v = std::mem::take(&mut self.spikes.list);
        for s in &mut v { if self.sys.procs.contains_key(&s.key) { s.title = self.title(s.key); } else if s.title.is_empty() { s.title = s.exe.clone(); } }
        self.spikes.list = v;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    #[test]
    fn only_what_is_sudden_counts() {
        let mut a = App::new(1.0);
        crate::demo::fill(&mut a);
        let (mut t, k) = (Instant::now(), a.sys.by_pid()[&2400]);
        let mut next = |a: &mut App, secs: u64| { t += Duration::from_secs(secs); a.look_spikes(t); t };
        for _ in 0..20 { next(&mut a, 1); }
        assert!(a.spikes.list.is_empty(), "the build tool was busy before anyone looked");
        a.sys.procs.get_mut(&k).unwrap().cpu = 30.0;
        for _ in 0..8 { next(&mut a, 1); }
        a.sys.procs.get_mut(&k).unwrap().cpu = 0.0;
        for _ in 0..3 { next(&mut a, 1); }
        a.sys.procs.get_mut(&k).unwrap().cpu = 50.0;
        let now = next(&mut a, 1);
        assert_eq!((a.spikes.list.len(), a.spikes.list[0].what(), a.spikes.list[0].when(now)), (1, "50% CPU".into(), "now, for 12 seconds".into()));
        // Memory, in steps too small to count one by one.
        for _ in 0..6 { a.sys.procs.get_mut(&k).unwrap().mem += 150 << 20; next(&mut a, 1); }
        let m = a.spikes.list.iter().find(|s| s.sort == Sort::Mem).unwrap();
        assert_eq!((m.title.as_str(), m.what()), ("Notes", "900 MB more memory".into()));
        // Hidden for a while: whatever happened then is not sudden now.
        let n = a.spikes.list.len();
        a.sys.procs.get_mut(&k).unwrap().mem += 4 << 30;
        next(&mut a, 60);
        next(&mut a, 1);
        assert_eq!(a.spikes.list.len(), n);
        for _ in 0..700 { a.sys.procs.get_mut(&k).unwrap().cpu = 0.0; next(&mut a, 1); }
        assert!(a.spikes.list.is_empty(), "ten minutes later");
    }
}
