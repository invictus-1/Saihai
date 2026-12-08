// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! What each process sends and receives, second by second, from the feed Task Manager itself uses. It needs no
//! administrator for the programs of the signed-in account, and one for everyone else's. The feed is not documented,
//! so a second, hidden Saihai listens to it, as with app history: whatever a Windows update changes, the window stays up.
use crate::{history::{figures, Free, Set}, replace};
use std::{collections::HashMap, ffi::c_void, io::{BufRead, BufReader, Read, Write}, process::*, ptr::null_mut, sync::{atomic::{AtomicBool, Ordering::SeqCst}, mpsc, Arc}};
use windows_sys::{s, w, Win32::{Foundation::SYSTEMTIME, System::{Com::*, LibraryLoader::*, SystemInformation::GetSystemTime}}};

/// Bytes received and sent in the last second.
pub type Flow = (f64, f64);
pub enum Heard { Procs(HashMap<u32, Flow>), /** All of this PC's traffic, Windows' own too. */ Total(Flow), /** The helper is gone, though nobody asked it to leave. */ End }

type Register = unsafe extern "system" fn(u32, *const SYSTEMTIME, u32, *mut c_void, unsafe extern "system" fn(*mut c_void, *const Set), *mut *mut c_void, *mut *mut Set) -> u32;
const MINE: u32 = 1;
const EVERYONE: u32 = 2;
const TOTAL: u32 = 4;

/// `--network`: one line a second until whoever started this is gone.
pub fn write() -> Option<()> {
    unsafe {
        CoInitializeEx(null_mut(), COINIT_MULTITHREADED as u32);
        let lib = LoadLibraryExW(w!("srumapi.dll"), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if lib.is_null() { return None; }
        let register: Register = std::mem::transmute(GetProcAddress(lib, s!("SruRegisterRealTimeStats"))?);
        let free: Free = std::mem::transmute(GetProcAddress(lib, s!("SruFreeRecordSet"))?);
        let listen = |who: u32| {
            let (mut now, mut h, mut first) = (std::mem::zeroed(), null_mut(), null_mut());
            GetSystemTime(&mut now);
            let ok = register(0, &now, who, who as usize as *mut c_void, heard, &mut h, &mut first) == 0;
            if ok && !first.is_null() { free(first); } // the minute so far
            ok
        };
        if !(replace::elevated() && listen(EVERYONE)) && !listen(MINE) { return None; }
        listen(TOTAL);
        let _ = std::io::stdin().read(&mut [0]); // returns when the window is gone
        Some(())
    }
}
unsafe extern "system" fn heard(who: *mut c_void, set: *const Set) {
    let mut all: HashMap<u64, (u64, u64)> = HashMap::new();
    figures(set, &mut |n| { let e = all.entry(n(6)).or_default(); e.0 += n(4); e.1 += n(3); }); // one for each adapter
    let line: String = all.into_iter().map(|(pid, f)| format!(" {pid}:{}:{}", f.0, f.1)).collect();
    let mut out = std::io::stdout().lock();
    if writeln!(out, "{}{line}", if who as usize == TOTAL as usize { "t" } else { "p" }).and_then(|_| out.flush()).is_err() { exit(0); }
}
fn parse(l: &str) -> Option<Heard> {
    let mut p = l.split(' ');
    let total = match p.next()? { "t" => true, "p" => false, _ => return None };
    let all: HashMap<u32, Flow> = p.filter_map(|x| { let mut n = x.split(':'); Some((n.next()?.parse().ok()?, (n.next()?.parse().ok()?, n.next()?.parse().ok()?))) }).collect();
    Some(if total { Heard::Total(all.values().fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1))) } else { Heard::Procs(all) })
}

/// Listens until what it returns is dropped.
pub fn start(send: impl Fn(Heard) + Send + 'static) -> mpsc::Sender<()> {
    use std::os::windows::process::CommandExt;
    let (tx, rx) = mpsc::channel::<()>();
    let _ = std::thread::Builder::new().spawn(move || {
        let Some(exe) = crate::replace::me() else { return };
        let Ok(mut c) = Command::new(exe).arg("--network").creation_flags(0x0800_0000).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else { return };
        let (input, out) = (c.stdin.take(), c.stdout.take());
        let left = Arc::new(AtomicBool::new(false));
        let asked = left.clone();
        let _ = std::thread::Builder::new().spawn(move || { let _ = rx.recv(); asked.store(true, SeqCst); drop(input); });
        if let Some(o) = out { for l in BufReader::new(o).lines().map_while(Result::ok) { if let Some(h) = parse(&l) { send(h); } } }
        let _ = c.wait();
        if !left.load(SeqCst) { send(Heard::End); }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_what_the_helper_writes() {
        let Some(Heard::Procs(p)) = parse("p 12:300:4 7:0:1 broken 5:x:1") else { panic!() };
        assert!(p.len() == 2 && p[&12] == (300.0, 4.0) && p[&7] == (0.0, 1.0));
        assert!(matches!(parse("t 0:10:20"), Some(Heard::Total((10.0, 20.0)))) && parse("").is_none() && parse("x 1:1:1").is_none());
        assert!(matches!(parse("p"), Some(Heard::Procs(p)) if p.is_empty()));
    }
}
