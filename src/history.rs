// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! What each app used, from the records Windows itself keeps: processor time and time in front for 7 days, network
//! for a month. Not from its record of app use, which Task Manager shows: that one charges what short-lived programs
//! did to other apps, and counts as "in front" however long something ran.
//! It covers the signed-in account and needs no administrator. The library that reads it is not documented, so a
//! second, short-lived Saihai does the reading: whatever a Windows update changes there, the window stays up.
use crate::{gfx::Icon, info::{drives, file_info, split}, startup, wide};
use std::{collections::HashMap, ffi::c_void, io::{BufRead, BufReader, Write}, ptr::null_mut, sync::Arc, time::Instant};
use windows_sys::{s, w, Win32::{Foundation::*, Storage::FileSystem::FileTimeToLocalFileTime, System::{Com::*, LibraryLoader::*, Services::*, Time::*}}};

/// Seconds of processor time and in front of you; bytes received and sent.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Use { pub cpu: f64, pub front: f64, pub down: f64, pub up: f64 }
impl Use {
    pub fn add(&mut self, o: &Use) { self.cpu += o.cpu; self.front += o.front; self.down += o.down; self.up += o.up; }
    fn all(&self) -> [f64; 4] { [self.cpu, self.front, self.down, self.up] }
}
#[derive(Clone, Default)]
pub struct Past {
    pub id: String,
    pub title: String,
    pub company: String,
    /// Empty for services and for what cannot be found.
    pub path: String,
    pub exe: String,
    pub service: bool,
    /// Its file is no longer there.
    pub gone: bool,
    pub icon: Option<Arc<Icon>>,
    /// By local hour, counted as `hour` does.
    pub uses: Vec<(i32, Use)>,
}

const HOUR: i64 = 36_000_000_000;
/// The local hour a Windows time falls in, counted from 1601.
pub fn hour(t: i64) -> i32 {
    let f = FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 };
    let mut l = f;
    unsafe { FileTimeToLocalFileTime(&f, &mut l); }
    (((l.dwHighDateTime as i64) << 32 | l.dwLowDateTime as i64) / HOUR) as i32
}

// ---- the reading process ----

#[repr(C)]
pub struct Set { n: u32, records: *const Record }
#[repr(C)]
struct Record { at: SYSTEMTIME, kind: u32, app: *const u16, sid_len: u32, sid: *const c_void, n: u32, values: *const Value }
#[repr(C)]
struct Value { id: u32, kind: u32, n: u64, p: *const c_void }
type Query = unsafe extern "system" fn(u32, *const SYSTEMTIME, *const SYSTEMTIME, u32, *mut *mut Set) -> u32;
pub type Free = unsafe extern "system" fn(*mut Set);

/// `--history`: writes what is known, newest first. One line for each app and hour, and a dot after each part.
pub fn write(out: &mut dyn Write) -> Option<()> {
    unsafe {
        CoInitializeEx(null_mut(), COINIT_MULTITHREADED as u32);
        let lib = LoadLibraryExW(w!("srumapi.dll"), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if lib.is_null() { return None; }
        let query: Query = std::mem::transmute(GetProcAddress(lib, s!("SruQueryStats"))?);
        let free: Free = std::mem::transmute(GetProcAddress(lib, s!("SruFreeRecordSet"))?);
        // Processor time is kept in cycles, so their length is measured along the way.
        let (clock, cycles) = (Instant::now(), std::arch::x86_64::_rdtsc());
        let now = crate::sys::now() + HOUR / 60;
        // Where programs are, by file name: the record of processor time leaves that out.
        let (mut places, drives): (HashMap<String, Vec<String>>, _) = (HashMap::new(), drives());
        for (from, to) in [(25, 0), (31 * 24, 25)] {
            let (from, to) = (now - from * HOUR, now - to * HOUR);
            let time = |t: i64| { let mut s = std::mem::zeroed(); FileTimeToSystemTime(&FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 }, &mut s); s };
            let mut all: HashMap<(u32, String, i32), Use> = HashMap::new();
            for what in [USE, NETWORK, TIMELINE] {
                let from = if what == NETWORK { from } else { from.max(now - 8 * 24 * HOUR) };
                let mut set = null_mut();
                if query(what, &time(from), &time(to), 1, &mut set) != 0 { return None; }
                if set.is_null() { continue; }
                let records = if (*set).records.is_null() { &[][..] } else { std::slice::from_raw_parts((*set).records, (*set).n as usize) };
                for r in records {
                    let mut f: FILETIME = std::mem::zeroed();
                    if r.app.is_null() || r.values.is_null() || SystemTimeToFileTime(&r.at, &mut f) == 0 { continue; }
                    let at = (f.dwHighDateTime as i64) << 32 | f.dwLowDateTime as i64;
                    if at <= from / 10_000_000 * 10_000_000 || at > to / 10_000_000 * 10_000_000 { continue; } // each once, though parts touch
                    let mut id = text(r.app);
                    if what != TIMELINE && r.kind == 0 {
                        let all = places.entry(id.rsplit('\\').next().unwrap_or("").to_lowercase()).or_default();
                        if id.contains('\\') && !all.iter().any(|p| p.eq_ignore_ascii_case(&id)) { all.push(id.clone()); }
                    }
                    if what == USE { continue; }
                    let v = std::slice::from_raw_parts(r.values, r.n as usize);
                    let n = |id: u32| v.iter().find(|v| v.id == id).map_or(0, |v| v.n);
                    let u = if what == NETWORK { Use { up: n(3) as f64, down: n(4) as f64, ..Default::default() } } else {
                        id = owner(&id, r.kind, &places, &drives);
                        Use { cpu: n(152) as f64 * real(n(153) as u32), front: n(144) as f64, ..Default::default() }
                    };
                    // A record is dated at the end of its hour or minute.
                    all.entry((r.kind, id, hour(at - 10_000_000))).or_default().add(&u);
                }
                free(set);
            }
            let second = (std::arch::x86_64::_rdtsc() - cycles) as f64 / clock.elapsed().as_secs_f64().max(1e-6);
            let mut b = String::new();
            for ((kind, id, hour), mut u) in all {
                u.cpu /= second;
                if u.all().iter().all(|n| *n < 0.001) || id.contains(['\n', '\r']) { continue; }
                b += &format!("{kind}\t{hour}");
                for n in u.all() { b += &format!("\t{n:.3}"); }
                b += &format!("\t{id}\n");
            }
            b += ".\n";
            out.write_all(b.as_bytes()).ok()?;
            out.flush().ok()?;
        }
        Some(())
    }
}
/// Calls `each` for every record of a set, with a way to look its values up by number.
pub unsafe fn figures(set: *const Set, each: &mut dyn FnMut(&dyn Fn(u32) -> u64)) {
    if set.is_null() || (*set).records.is_null() { return; }
    for r in std::slice::from_raw_parts((*set).records, (*set).n as usize) {
        if r.values.is_null() { continue; }
        let v = std::slice::from_raw_parts(r.values, r.n as usize);
        each(&|id| v.iter().find(|v| v.id == id).map_or(0, |v| v.n));
    }
}
/// The records: what apps did (only used to find where programs are), what they sent and received, and the timeline.
const USE: u32 = 1;
const NETWORK: u32 = 0;
const TIMELINE: u32 = 9;
/// The timeline says "!!notes.exe!date!sum!" for a program and "Package!App!notes.exe!date!sum!" for a Store app.
fn owner(id: &str, kind: u32, places: &HashMap<String, Vec<String>>, drives: &[(String, String)]) -> String {
    let mut p = id.split('!');
    if kind != 0 { return p.next().unwrap_or(id).into(); }
    let exe = if id.starts_with("!!") { p.nth(2).unwrap_or(id) } else { id };
    let Some(all) = places.get(&exe.to_lowercase()) else { return exe.into() };
    all.iter().find(|p| all.len() == 1 || std::path::Path::new(&local(p, drives)).is_file()).or(all.first()).cloned().unwrap_or(exe.into())
}
/// The timeline counts work done in efficiency mode twice. Four bytes beside it split the sum: efficient and all work
/// of programs, then efficient and all work of Windows for them.
fn real(split: u32) -> f64 { let b = split.to_be_bytes().map(|b| b as f64); let all: f64 = b.iter().sum(); if all > 0.0 { (b[1] + b[3]) / all } else { 1.0 } }
/// "\Device\HarddiskVolume3\x" as "C:\x"; empty when the drive is not there.
fn local(id: &str, drives: &[(String, String)]) -> String {
    let low = id.to_lowercase();
    drives.iter().find_map(|(dev, d)| low.starts_with(&dev.to_lowercase()).then(|| format!("{d}{}", id.get(dev.len()..).unwrap_or("")))).unwrap_or_default()
}
unsafe fn text(p: *const u16) -> String {
    let mut n = 0;
    while n < 4096 && *p.add(n) != 0 { n += 1; }
    String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
}

// ---- the window's side ----

/// Reads it all on this thread. `send` gets everything so far after each part; false when there is nothing to be had.
pub fn read(send: &dyn Fn(Vec<Past>)) -> bool {
    use std::os::windows::process::CommandExt;
    let Some(exe) = crate::replace::me() else { return false };
    let Ok(mut c) = std::process::Command::new(exe).arg("--history").creation_flags(0x0800_0000).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn() else { return false };
    if let Some(o) = c.stdout.take() { parse(BufReader::new(o), send); }
    c.wait().is_ok_and(|s| s.success())
}
fn parse(from: impl BufRead, send: &dyn Fn(Vec<Past>)) {
    let mut raw: HashMap<(u32, String), (String, HashMap<i32, Use>)> = HashMap::new();
    let (mut known, drives) = (HashMap::new(), drives());
    for l in from.lines().map_while(Result::ok) {
        if l == "." { send(gather(&raw, &mut known, &drives)); continue; }
        let p: Vec<&str> = l.splitn(7, '\t').collect();
        let [kind, hour, n @ .., id] = &p[..] else { continue };
        let (Ok(kind), Ok(hour), n) = (kind.parse(), hour.parse(), n.iter().filter_map(|n| n.parse().ok()).collect::<Vec<f64>>()) else { continue };
        let [cpu, front, down, up] = n[..] else { continue };
        let e = raw.entry((kind, id.to_lowercase())).or_default();
        if e.0.is_empty() || e.0 == e.0.to_lowercase() { e.0 = id.to_string(); } // one of the two records keeps capitals
        e.1.entry(hour).or_default().add(&Use { cpu, front, down, up });
    }
}
/// One entry for each app: its versions, and the same program in several folders, go together.
fn gather(raw: &HashMap<(u32, String), (String, HashMap<i32, Use>)>, known: &mut HashMap<(u32, String), Past>, drives: &[(String, String)]) -> Vec<Past> {
    let mut all: Vec<(Past, &HashMap<i32, Use>)> = raw.iter().map(|(k, (id, uses))| (known.entry(k.clone()).or_insert_with(|| identify(k.0, id, drives)).clone(), uses)).collect();
    all.sort_by(|a, b| (a.0.path.is_empty(), &a.0.path, &a.0.id).cmp(&(b.0.path.is_empty(), &b.0.path, &b.0.id)));
    let mut out: Vec<(Past, HashMap<i32, Use>)> = vec![];
    let (mut by_id, mut by_exe): (HashMap<String, usize>, HashMap<String, usize>) = (HashMap::new(), HashMap::new());
    for (p, uses) in all {
        let exe = p.exe.to_lowercase();
        // An old version's file is gone, so only its file name can tell what it belongs to.
        let i = *by_id.get(&p.id).or_else(|| by_exe.get(&exe).filter(|_| p.path.is_empty())).unwrap_or(&out.len());
        if i == out.len() { by_id.insert(p.id.clone(), i); if !exe.is_empty() { by_exe.entry(exe).or_insert(i); } out.push((p, HashMap::new())); }
        for (h, u) in uses { out[i].1.entry(*h).or_default().add(u); }
    }
    out.into_iter().map(|(p, uses)| Past { uses: uses.into_iter().collect(), ..p }).collect()
}
/// Programs go by their path, Store apps by their package, services by their name.
fn identify(kind: u32, id: &str, drives: &[(String, String)]) -> Past {
    match kind {
        1 => Past { id: format!("service {}", id.to_lowercase()), title: service(id).unwrap_or_else(|| id.into()), service: true, ..Default::default() },
        2 => {
            let (first, last) = (id.split('_').next().unwrap_or(id), id.rsplit('_').next().unwrap_or(""));
            let family = format!("{first}_{last}");
            let p = Past { id: family.to_lowercase(), ..Default::default() };
            match startup::app(&family) {
                Some((title, path, company)) => Past { title, exe: split(&path).1, path, company, ..p },
                None => Past { title: first.rsplit('.').next().unwrap_or(first).into(), gone: true, ..p },
            }
        }
        _ => {
            let path = local(id, drives);
            let exe = id.rsplit('\\').next().unwrap_or(id).to_string();
            let stem = if exe.to_lowercase().ends_with(".exe") { exe[..exe.len() - 4].to_string() } else { exe.clone() };
            if path.is_empty() || !std::path::Path::new(&path).is_file() { return Past { id: format!("gone {}", exe.to_lowercase()), title: stem, exe, gone: id.contains('\\'), ..Default::default() }; }
            let f = file_info(&path);
            let title = if f.desc.is_empty() { stem } else { f.desc };
            Past { id: format!("{}|{}", exe.to_lowercase(), title.to_lowercase()), title, company: f.company, path, exe, ..Default::default() }
        }
    }
}
fn service(name: &str) -> Option<String> {
    unsafe {
        let m = OpenSCManagerW(null_mut(), null_mut(), SC_MANAGER_CONNECT);
        let (mut b, mut n) = ([0u16; 256], 256);
        let ok = GetServiceDisplayNameW(m, wide(name).as_ptr(), b.as_mut_ptr(), &mut n) != 0;
        CloseServiceHandle(m);
        ok.then(|| String::from_utf16_lossy(&b[..(n as usize).min(255)]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn puts_versions_of_an_app_together() {
        let notepad = format!("{}\\System32\\notepad.exe", std::env::var("SystemRoot").unwrap());
        let d = drives().into_iter().find(|d| notepad.to_lowercase().starts_with(&d.1.to_lowercase())).unwrap();
        let real = format!("{}{}", d.0, &notepad[d.1.len()..]);
        let text = format!("0\t10\t1\t2\t0\t0\t{real}\n0\t10\t0\t0\t5\t6\t{}\nbroken\n.\n0\t9\t1\t0\t0\t0\t{}old\\notepad.exe\n0\t9\t1\t0\t0\t0\t{}old\\lost.exe\n.\n", real.to_lowercase(), d.0, d.0);
        let got = std::cell::RefCell::new(vec![]);
        parse(text.as_bytes(), &|v| got.borrow_mut().push(v));
        let got = got.into_inner();
        assert_eq!((got[0].len(), got[1].len()), (1, 2));
        assert_eq!(got[0][0].uses, [(10, Use { cpu: 1.0, front: 2.0, down: 5.0, up: 6.0 })]);
        let n = got[1].iter().find(|p| p.exe.eq_ignore_ascii_case("notepad.exe")).unwrap();
        assert!(n.uses.len() == 2 && !n.gone && n.path.eq_ignore_ascii_case(&notepad));
        assert!(got[1].iter().any(|p| p.title == "lost" && p.gone));
    }
    #[test]
    fn counts_efficient_work_once() {
        assert!((real(0x6666_1919) - 0.5).abs() < 0.01 && (real(0x00fa_0005) - 1.0).abs() < 0.01 && real(0) == 1.0);
        let places = HashMap::from([("notes.exe".to_string(), vec!["\\Device\\Disk\\Notes.exe".to_string()])]);
        assert_eq!((owner("!!Notes.exe!2026/01/01:00:00:00!0!", 0, &places, &[]), owner("!!a.exe!x!0!", 0, &places, &[]), owner("A.B_1_x64__c!App!b.exe!x!0!", 2, &places, &[])), ("\\Device\\Disk\\Notes.exe".into(), "a.exe".into(), "A.B_1_x64__c".into()));
    }
    /// A PC may have its record switched off, which is fine too.
    #[test]
    fn this_pc_makes_sense() {
        let (mut b, t) = (vec![], Instant::now());
        if write(&mut b).is_none() { return println!("no record"); }
        println!("read {} KB in {:?}", b.len() >> 10, t.elapsed());
        let (t, last) = (Instant::now(), std::cell::RefCell::new(vec![]));
        parse(&b[..], &|v| *last.borrow_mut() = v);
        let (last, now) = (last.into_inner(), hour(crate::sys::now()));
        println!("{} apps, {} gone, {} hours of use, sorted out in {:?}", last.len(), last.iter().filter(|p| p.gone).count(), last.iter().map(|p| p.uses.len()).sum::<usize>(), t.elapsed());
        let cores = std::thread::available_parallelism().unwrap().get() as f64;
        for (h, u) in last.iter().flat_map(|p| &p.uses) { assert!(*h <= now + 1 && *h >= now - 32 * 24 && u.cpu <= 2.0 * 3700.0 * cores && u.front <= 2.0 * 3700.0 && u.all().iter().all(|n| *n >= 0.0), "{h} {now} {u:?}"); }
    }
}
