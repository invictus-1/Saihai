// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! The process list. One NtQuerySystemInformation call returns every process and thread,
//! so a refresh opens no process handles at all.
use std::{
    collections::{HashMap, HashSet, VecDeque},
    ffi::c_void,
    ptr::null_mut,
};
use crate::words::{fill, key};
use windows_sys::Win32::{Foundation::*, Graphics::Dwm::*, System::{SystemInformation::*, Threading::{GetActiveProcessorCount, ALL_PROCESSOR_GROUPS}, Time::*, WindowsProgramming::QueryUnbiasedInterruptTime}, UI::WindowsAndMessaging::*};

#[link(name = "ntdll", kind = "raw-dylib")]
extern "system" {
    pub fn NtQuerySystemInformation(class: i32, buf: *mut c_void, len: u32, ret: *mut u32) -> i32;
    pub fn NtQuerySystemInformationEx(class: i32, ask: *const c_void, ask_len: u32, buf: *mut c_void, len: u32, ret: *mut u32) -> i32;
    pub fn NtQueryInformationProcess(h: HANDLE, class: i32, buf: *mut c_void, len: u32, ret: *mut u32) -> i32;
    pub fn NtQueryInformationThread(h: HANDLE, class: i32, buf: *mut c_void, len: u32, ret: *mut u32) -> i32;
    pub fn NtQueryObject(h: HANDLE, class: i32, buf: *mut c_void, len: u32, ret: *mut u32) -> i32;
}

/// A process is its PID plus its start time, because Windows reuses PIDs.
pub type Key = (u32, i64);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub enum Group { App, Background, Windows }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status { None, Suspended, Hung }

/// What Windows says about each process that only the Details page shows. Sizes are in bytes.
#[derive(Clone, Copy, Default)]
pub struct More { pub ws: u64, pub peak: u64, pub commit: u64, pub paged: u64, pub nonpaged: u64, pub faults: u32, pub read: u64, pub written: u64, pub priority: i32, pub session: u32 }

#[derive(Clone)]
pub struct Proc {
    pub key: Key,
    pub ppid: u32,
    pub exe: String,
    pub cpu_time: i64,
    pub io: u64,
    pub cpu: f32,
    pub mem: u64,
    pub io_rate: f64,
    pub threads: u32,
    pub handles: u32,
    pub status: Status,
    pub more: More,
    pub hist: VecDeque<f32>,
}
#[derive(Clone)]
pub struct Thread { pub tid: u32, pub time: i64, pub cpu: f32, pub state: u32, pub wait: u32 }

#[derive(Default)]
pub struct Sys {
    buf: Vec<u64>,
    pub procs: HashMap<Key, Proc>,
    pub cpu: f32,
    pub mem: f32,
    /** Memory in use, in bytes. */
    pub used: u64,
    pub samples: u32,
    /// When the rates were last measured. Not the clock on the wall, which can be set, nor does it run on while the PC sleeps.
    at: u64,
    pub ncpu: f32,
    /// PIDs that own a real window, and whether that window has stopped responding.
    pub apps: HashMap<u32, bool>,
    pub threads: Vec<Thread>,
    threads_of: Option<Key>,
}

pub fn now() -> i64 {
    unsafe {
        let mut f = std::mem::zeroed();
        GetSystemTimePreciseAsFileTime(&mut f);
        (f.dwHighDateTime as i64) << 32 | f.dwLowDateTime as i64
    }
}
/// A Windows time as local date and time, as this language writes it.
pub fn clock(t: i64) -> String {
    let l = local(t);
    let day = |key| fill(key, &[("year", &l.wYear), ("month", &format!("{:02}", l.wMonth)), ("day", &format!("{:02}", l.wDay)), ("time", &format!("{:02}:{:02}", l.wHour, l.wMinute))]);
    day(key("{year}-{month}-{day} {time}"))
}
/// The same in every language, for the log.
pub fn stamp(t: i64) -> String { let l = local(t); format!("{}-{:02}-{:02} {:02}:{:02}", l.wYear, l.wMonth, l.wDay, l.wHour, l.wMinute) }
fn local(t: i64) -> SYSTEMTIME {
    unsafe {
        let f = FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 };
        let (mut u, mut l): (SYSTEMTIME, SYSTEMTIME) = std::mem::zeroed();
        FileTimeToSystemTime(&f, &mut u);
        SystemTimeToTzSpecificLocalTime(std::ptr::null(), &u, &mut l);
        l
    }
}
unsafe fn rd<T: Copy>(p: *const u8, o: usize) -> T { (p.add(o) as *const T).read_unaligned() }

unsafe extern "system" fn each_window(h: HWND, l: LPARAM) -> i32 {
    let out = &mut *(l as *mut HashMap<u32, bool>);
    if IsWindowVisible(h) == 0 || !GetWindow(h, GW_OWNER).is_null() || GetWindowTextLengthW(h) == 0 { return 1; }
    if GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW != 0 { return 1; }
    let mut cloaked = 0u32;
    DwmGetWindowAttribute(h, DWMWA_CLOAKED as u32, &mut cloaked as *mut _ as *mut _, 4);
    if cloaked != 0 { return 1; }
    let mut class = [0u16; 16];
    let n = GetClassNameW(h, class.as_mut_ptr(), 16) as usize;
    if String::from_utf16_lossy(&class[..n]) == "Progman" { return 1; } // the desktop itself
    // A Store app's frame belongs to ApplicationFrameHost; its content window belongs to the app.
    let core = FindWindowExW(h, null_mut(), windows_sys::w!("Windows.UI.Core.CoreWindow"), std::ptr::null());
    let owner = if core.is_null() { h } else { core };
    let mut pid = 0;
    GetWindowThreadProcessId(owner, &mut pid);
    *out.entry(pid).or_insert(false) |= IsHungAppWindow(owner) != 0;
    1
}

impl Sys {
    pub fn refresh(&mut self, watch: Option<Key>) {
        unsafe {
            if self.buf.is_empty() {
                // 3 MB: too small would mean asking twice, and unused pages are never touched.
                self.buf = vec![0; 384 << 10];
                self.ncpu = (GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) as f32).max(1.0);
            }
            loop {
                let mut need = 0;
                let st = NtQuerySystemInformation(5, self.buf.as_mut_ptr() as *mut _, (self.buf.len() * 8) as u32, &mut need);
                if st == STATUS_INFO_LENGTH_MISMATCH {
                    self.buf = vec![0; (need as usize / 8 * 5 / 4).max(self.buf.len() + 1024)];
                    continue;
                }
                if st < 0 { return; }
                break;
            }
            let mut t = 0;
            QueryUnbiasedInterruptTime(&mut t);
            self.apps.clear();
            EnumWindows(Some(each_window), &mut self.apps as *mut _ as LPARAM);
            let span = t.saturating_sub(self.at).max(1) as f32;
            let first = self.at == 0;
            // Windows counts CPU time in steps of up to 16 ms, so over a few of them it says nothing: the rates stay.
            let soon = !first && span < 2e6;
            if !soon { self.at = t; }
            let share = 100.0 / span / self.ncpu;
            let mut old = std::mem::take(&mut self.procs);
            if self.threads_of != watch {
                self.threads.clear();
                self.threads_of = watch;
            }
            // Offsets are those of SYSTEM_PROCESS_INFORMATION and SYSTEM_THREAD_INFORMATION on x64.
            let mut p = self.buf.as_ptr() as *const u8;
            loop {
                let (next, nthreads): (u32, u32) = (rd(p, 0), rd(p, 4));
                let key: Key = (rd::<usize>(p, 80) as u32, rd(p, 32));
                let cpu_time = rd::<i64>(p, 40) + rd::<i64>(p, 48);
                if key.0 == 0 && !soon {
                    if let Some(o) = old.get(&key) { self.cpu = (100.0 - (cpu_time - o.cpu_time) as f32 * share).clamp(0.0, 100.0); }
                }
                let io = rd::<u64>(p, 232).wrapping_add(rd::<u64>(p, 240));
                let threads = std::slice::from_raw_parts(p.add(256) as *const [u8; 80], nthreads as usize);
                let frozen = key.0 > 4 && nthreads > 0 && threads.iter().all(|t| rd::<u32>(t.as_ptr(), 68) == 5 && rd::<u32>(t.as_ptr(), 72) == 5);
                let status = if self.apps.get(&key.0) == Some(&true) { Status::Hung } else if frozen { Status::Suspended } else { Status::None };
                let mut e = old.remove(&key).unwrap_or_else(|| {
                    let len = rd::<u16>(p, 56) as usize / 2;
                    let s: *const u16 = rd(p, 64);
                    let exe = if key.0 == 0 { "Idle".into() } else if len == 0 || s.is_null() { "System".into() } else { String::from_utf16_lossy(std::slice::from_raw_parts(s, len)) };
                    // A process seen starting has used all its CPU time since the last sample.
                    Proc { key, ppid: rd::<usize>(p, 88) as u32, exe, cpu_time: if first { cpu_time } else { 0 }, io: if first { io } else { 0 }, cpu: 0.0, mem: 0, io_rate: 0.0, threads: 0, handles: 0, status, more: More::default(), hist: VecDeque::new() }
                });
                if !first && !soon {
                    e.cpu = ((cpu_time - e.cpu_time) as f32 * share).clamp(0.0, 100.0);
                    e.io_rate = io.saturating_sub(e.io) as f64 / (span as f64 / 1e7);
                    if e.hist.len() == 60 { e.hist.pop_front(); }
                    e.hist.push_back(e.cpu);
                }
                if !soon { (e.cpu_time, e.io) = (cpu_time, io); }
                e.mem = rd::<i64>(p, 8) as u64;
                e.threads = nthreads;
                e.handles = rd(p, 96);
                e.status = status;
                e.more = More { ws: rd(p, 144), peak: rd(p, 136), commit: rd(p, 200), paged: rd(p, 160), nonpaged: rd(p, 176), faults: rd(p, 128), read: rd(p, 232), written: rd(p, 240), priority: rd(p, 72), session: rd(p, 100) };
                if watch == Some(key) {
                    let prev: HashMap<u32, (i64, f32)> = self.threads.iter().map(|t| (t.tid, (t.time, t.cpu))).collect();
                    self.threads = threads.iter().map(|t| {
                        let t = t.as_ptr();
                        let tid = rd::<usize>(t, 48) as u32;
                        let time = rd::<i64>(t, 0) + rd::<i64>(t, 8);
                        let (time, cpu) = match prev.get(&tid) { None => (time, 0.0), Some(o) if soon => *o, Some(o) => (time, ((time - o.0) as f32 * share).max(0.0)) };
                        Thread { tid, time, cpu, state: rd(t, 68), wait: rd(t, 72) }
                    }).collect();
                }
                self.procs.insert(key, e);
                if next == 0 { break; }
                p = p.add(next as usize);
            }
            let mut m: MEMORYSTATUSEX = std::mem::zeroed();
            m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
            GlobalMemoryStatusEx(&mut m);
            self.mem = m.dwMemoryLoad as f32;
            self.used = m.ullTotalPhys - m.ullAvailPhys;
            if !soon { self.samples += 1; }
        }
    }
    pub fn by_pid(&self) -> HashMap<u32, Key> { self.procs.keys().map(|k| (k.0, *k)).collect() }
    pub fn parent(&self, p: &Proc, pids: &HashMap<u32, Key>) -> Option<Key> {
        pids.get(&p.ppid).copied().filter(|k| k.0 != 0 && k.0 != p.key.0 && k.1 <= p.key.1)
    }
}

/// These start other programs on someone's behalf. Nesting under them would bury half the list
/// inside Explorer and services.exe, so what they start stands on its own.
const LAUNCHERS: &[&str] = &["explorer.exe", "services.exe", "svchost.exe", "wininit.exe", "winlogon.exe", "userinit.exe", "sihost.exe", "smss.exe", "csrss.exe", "system", "taskhostw.exe", "taskmgr.exe", "saihai.exe"];
const CORE: &[&str] = &[
    "system", "registry", "secure system", "memory compression", "memcompression", "vmmem", "smss.exe", "csrss.exe", "wininit.exe", "services.exe", "lsass.exe", "lsaiso.exe", "winlogon.exe",
    "fontdrvhost.exe", "dwm.exe", "svchost.exe", "conhost.exe", "spoolsv.exe", "sihost.exe", "taskhostw.exe", "logonui.exe", "ctfmon.exe", "wudfhost.exe", "dashost.exe", "audiodg.exe", "explorer.exe",
];

fn is_one(list: &[&str], exe: &str) -> bool { list.iter().any(|n| n.eq_ignore_ascii_case(exe)) }

pub struct Tree { pub roots: Vec<(Key, Group)>, pub kids: HashMap<Key, Vec<Key>> }

pub fn tree(s: &Sys) -> Tree {
    let pids = s.by_pid();
    let (mut roots, mut kids): (Vec<_>, HashMap<Key, Vec<Key>>) = (vec![], HashMap::new());
    for p in s.procs.values().filter(|p| p.key.0 != 0) {
        let up = s.parent(p, &pids).and_then(|k| s.procs.get(&k)).filter(|q| !is_one(LAUNCHERS, &q.exe));
        match up {
            // A program with its own window is its own app, unless it is another copy of its parent.
            Some(q) if !s.apps.contains_key(&p.key.0) || q.exe == p.exe => kids.entry(q.key).or_default().push(p.key),
            _ => roots.push((p.key, if s.apps.contains_key(&p.key.0) { Group::App } else if is_one(CORE, &p.exe) { Group::Windows } else { Group::Background })),
        }
    }
    let mut t = Tree { roots, kids };
    // A starter with no window of its own is still an app when one of its children shows one.
    for i in 0..t.roots.len() {
        let (k, g) = t.roots[i];
        if g == Group::Background && t.all(k).iter().any(|c| s.apps.contains_key(&c.0)) { t.roots[i].1 = Group::App; }
    }
    t
}
impl Tree {
    /// A process and everything below it.
    pub fn all(&self, k: Key) -> Vec<Key> {
        if !self.kids.contains_key(&k) { return vec![k]; }
        let (mut out, mut seen, mut i) = (vec![k], HashSet::from([k]), 0);
        while i < out.len() {
            for c in self.kids.get(&out[i]).into_iter().flatten() { if seen.insert(*c) { out.push(*c); } }
            i += 1;
        }
        out
    }
}

/// What a thread is doing, in words.
pub fn thread_state(state: u32, wait: u32) -> &'static str {
    match (state, wait) {
        (2, _) => key("Running"),
        (1 | 3 | 7, _) => key("Ready to run"),
        (4, _) => key("Ended"),
        (5, 5 | 12) => key("Suspended"),
        (5, 4 | 11) => key("Sleeping"),
        (5, 6 | 13) => key("Waiting for an event"),
        (5, 15) => key("Waiting for work"),
        (5, 16 | 17) => key("Waiting for a reply"),
        _ => key("Waiting"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore]
    fn where_a_refresh_goes() {
        let mut s = Sys::default();
        s.refresh(None);
        let mut t = [0.0f64; 3];
        for _ in 0..60 {
            let l = std::time::Instant::now();
            unsafe { let mut n = 0; NtQuerySystemInformation(5, s.buf.as_mut_ptr() as *mut _, (s.buf.len() * 8) as u32, &mut n); }
            t[0] += l.elapsed().as_secs_f64() * 1000.0 / 60.0;
            let l = std::time::Instant::now();
            unsafe { let mut m: HashMap<u32, bool> = HashMap::new(); EnumWindows(Some(each_window), &mut m as *mut _ as LPARAM); }
            t[1] += l.elapsed().as_secs_f64() * 1000.0 / 60.0;
            let l = std::time::Instant::now();
            s.refresh(None);
            t[2] += l.elapsed().as_secs_f64() * 1000.0 / 60.0;
        }
        println!("{} processes. Windows' list {:.2}, windows {:.2}, all of it {:.2} ms", s.procs.len(), t[0], t[1], t[2]);
    }
    #[test]
    fn finds_itself_with_sane_numbers() {
        let mut s = Sys::default();
        s.refresh(None);
        let me = s.by_pid()[&std::process::id()];
        s.refresh(Some(me));
        let t = std::time::Instant::now();
        assert!(s.samples == 1 && s.procs[&me].hist.is_empty(), "too soon to measure");
        while t.elapsed().as_millis() < 300 { std::hint::black_box(t.elapsed()); }
        s.refresh(Some(me));
        let p = &s.procs[&me];
        assert!(p.mem > 200_000 && p.mem < 1 << 30, "memory {}", p.mem);
        assert!(p.more.ws >= p.mem / 2 && p.more.peak >= p.more.ws && p.more.commit > 200_000 && (1..=15).contains(&p.more.priority), "the same process, seen another way");
        assert!(p.cpu * s.ncpu > 30.0, "a busy loop should show, got {}", p.cpu);
        assert!(p.threads > 0 && p.threads as usize == s.threads.len());
        assert!(s.threads.iter().map(|t| t.cpu).sum::<f32>() * s.ncpu > 30.0);
        let tr = tree(&s);
        let shown: usize = tr.roots.iter().map(|r| tr.all(r.0).len()).sum();
        assert_eq!(shown, s.procs.len() - 1, "every process but Idle appears exactly once");
    }
}
