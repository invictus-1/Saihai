// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! What keeps a file or folder from being deleted or moved. Windows itself says who uses the thing asked about. For what
//! is inside a folder, a second, hidden Saihai looks at what every program has open or loaded: asking some handles for
//! their name never returns, and whatever is stuck then goes when it does. No file is opened for more than its name.
use crate::{info::{drives, Handle}, replace, sys::{Key, Sys}, wide};
use std::{collections::{BTreeMap, HashMap}, io::{BufRead, Write}, process::*, ptr::{null, null_mut}, sync::{atomic::{AtomicUsize, Ordering::SeqCst}, mpsc, Arc, Mutex}, time::{Duration, Instant}};
use windows_sys::Win32::{Foundation::*, Storage::FileSystem::*, System::{Memory::*, ProcessStatus::*, Threading::*, IO::IO_STATUS_BLOCK}};

/// The right-click entry's argument, with a path after it, and the helper's.
pub const ASK: &str = "--locking";
pub const HELP: &str = "--locks";
/// How long the helper may take, in seconds.
const MOST: u64 = 20;

#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtQueryInformationFile(h: HANDLE, io: *mut IO_STATUS_BLOCK, b: *mut core::ffi::c_void, n: u32, class: i32) -> i32;
    fn NtQuerySystemInformation(class: i32, b: *mut core::ffi::c_void, n: u32, need: *mut u32) -> i32;
    fn NtQueryObject(h: HANDLE, class: i32, b: *mut core::ffi::c_void, n: u32, need: *mut u32) -> i32;
}

/// A program that uses it, one of the things it uses, and how many there are.
#[derive(Clone, Debug, PartialEq)]
pub struct Use { pub key: Key, pub path: String, pub n: usize }
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Why { /** Nothing else stands in the way. */ #[default] Free, /** Only who is allowed to may delete it. */ Denied, /** In use, by something that cannot be named. */ Held, Gone, /** It could not be looked into. */ Failed }
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Found { pub uses: Vec<Use>, pub why: Why, /** Whether some programs could not be looked into. */ pub hidden: bool, pub folder: bool }

/// A path Saihai will look at: whole, on a drive of this PC. The rest of the network knows better who uses its files.
pub fn fit(p: &str) -> Option<String> {
    let b = p.as_bytes();
    let whole = b.len() > 3 && b.len() < 32_000 && b[0].is_ascii_alphabetic() && &b[1..3] == b":\\" && !p.chars().any(|c| c.is_control() || "\"<>|?*/".contains(c)) && !p[2..].contains(':');
    if !whole || unsafe { GetDriveTypeW(wide(&p[..3]).as_ptr()) } == 4 { return None; }
    Some(p.trim_end_matches('\\').to_string()).filter(|p| p.len() > 2)
}

/// Opens it for nothing but questions. A link is itself, not where it leads.
fn open(path: &str, access: u32) -> Result<Handle, u32> {
    // So written, long paths and names like "nul" or "a." work too.
    let h = unsafe { CreateFileW(wide(&format!("\\\\?\\{path}")).as_ptr(), access, 7, null(), OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT, null_mut()) };
    if h == INVALID_HANDLE_VALUE { Err(unsafe { GetLastError() }) } else { Ok(Handle(h)) }
}
/// Its full name as the kernel writes it, such as \Device\HarddiskVolume3\a.txt.
fn real(h: HANDLE) -> Option<String> {
    let mut b = vec![0u16; 33_000];
    let n = unsafe { GetFinalPathNameByHandleW(h, b.as_mut_ptr(), b.len() as u32, 2) } as usize;
    (n > 0 && n < b.len()).then(|| String::from_utf16_lossy(&b[..n]))
}
/// Who uses exactly this, by Windows' own account.
fn users(h: HANDLE) -> Vec<u32> {
    let mut b = vec![0usize; 1 << 10];
    for _ in 0..6 {
        let mut io: IO_STATUS_BLOCK = unsafe { std::mem::zeroed() };
        match unsafe { NtQueryInformationFile(h, &mut io, b.as_mut_ptr() as *mut _, (b.len() * 8) as u32, 47) } {
            STATUS_INFO_LENGTH_MISMATCH | STATUS_BUFFER_OVERFLOW | STATUS_BUFFER_TOO_SMALL => b = vec![0; b.len() * 4],
            0.. => { let n = (b[0] as u32 as usize).min(b.len() - 1); return b[1..=n].iter().map(|p| *p as u32).collect(); }
            _ => break,
        }
    }
    vec![]
}

/// Whether `name` is the thing itself or inside it. Both in small letters.
fn within(name: &str, root: &str) -> bool { name.strip_prefix(root).is_some_and(|r| r.is_empty() || r.starts_with('\\')) }

type Seen = Arc<Mutex<BTreeMap<u32, Vec<String>>>>;
fn note(seen: &Seen, pid: u32, name: String) { let mut s = seen.lock().unwrap(); let v = s.entry(pid).or_default(); if !v.contains(&name) { v.push(name); } }

/// Runs `f` for every number below `n`, on a few threads.
fn spread(n: usize, f: impl Fn(usize) + Sync) {
    let at = AtomicUsize::new(0);
    std::thread::scope(|s| for _ in 0..std::thread::available_parallelism().map_or(2, |n| n.get()).min(8) { s.spawn(|| loop { let i = at.fetch_add(1, SeqCst); if i >= n { return; } f(i) }); });
}

/// Files a program runs from or has loaded. They need no open handle.
fn loaded(h: HANDLE, pid: u32, root: &str, seen: &Seen) {
    unsafe {
        let (mut at, mut last) = (0usize, 0usize);
        let mut m: MEMORY_BASIC_INFORMATION = std::mem::zeroed();
        let mut b = [0u16; 2048];
        while VirtualQueryEx(h, at as *const _, &mut m, size_of::<MEMORY_BASIC_INFORMATION>()) != 0 {
            let base = m.AllocationBase as usize;
            if matches!(m.Type, MEM_IMAGE | MEM_MAPPED) && base != last {
                last = base;
                let n = K32GetMappedFileNameW(h, m.BaseAddress, b.as_mut_ptr(), b.len() as u32) as usize;
                if n > 0 { let s = String::from_utf16_lossy(&b[..n]); if within(&s.to_lowercase(), root) { note(seen, pid, s); } }
            }
            let next = m.BaseAddress as usize + m.RegionSize;
            if next <= at { break; }
            at = next;
        }
    }
}

/// Every handle to a file or folder on this PC, as (PID, handle). `mine` is one of ours, which tells their kind.
fn files(mine: HANDLE) -> Vec<(u32, usize)> {
    let mut b = vec![0usize; 8 << 20];
    for _ in 0..6 {
        let mut need = 0;
        let st = unsafe { NtQuerySystemInformation(64, b.as_mut_ptr() as *mut _, (b.len() * 8) as u32, &mut need) };
        if st == STATUS_INFO_LENGTH_MISMATCH { b = vec![0; (need as usize / 8 * 5 / 4).max(b.len() * 2)]; continue; }
        if st < 0 { break; }
        // Object, PID, handle, access and two small numbers, the kind, attributes.
        let all = b[2..].chunks_exact(5).take(b[0]);
        let kind = |e: &[usize]| (e[3] >> 48) as u16;
        let me = std::process::id() as usize;
        let Some(k) = all.clone().find(|e| e[1] == me && e[2] == mine as usize).map(kind) else { break };
        return all.filter(|e| kind(e) == k && e[1] != me).map(|e| (e[1] as u32, e[2])).collect();
    }
    vec![]
}

/// Looks through open files. A helper thread asks for each name; if it goes quiet, another carries on after that one.
fn opened(list: Vec<(u32, usize)>, procs: Arc<HashMap<u32, Handle>>, root: &str, seen: &Seen, until: Instant) -> bool {
    let (list, at) = (Arc::new(list), Arc::new(AtomicUsize::new(0)));
    let (tx, rx) = mpsc::channel::<()>();
    // Each thread says what it is at and since when; nothing means it is between two.
    let busy: Arc<Mutex<Vec<Option<Instant>>>> = Arc::default();
    let start = || {
        let (list, at, procs, seen, busy, tx, root) = (list.clone(), at.clone(), procs.clone(), seen.clone(), busy.clone(), tx.clone(), root.to_string());
        let me = { let mut b = busy.lock().unwrap(); b.push(None); b.len() - 1 };
        let _ = std::thread::Builder::new().stack_size(256 << 10).spawn(move || unsafe {
            let mut b = vec![0u64; 9 << 10];
            let mut steps = 0;
            loop {
                let Some(&(pid, value)) = list.get(at.fetch_add(1, SeqCst)) else { break };
                let Some(p) = procs.get(&pid) else { continue };
                let mut d = null_mut();
                if DuplicateHandle(p.0, value as HANDLE, GetCurrentProcess(), &mut d, 0, 0, 0) == 0 { continue; }
                let d = Handle(d);
                // Pipes are told apart first: this question always returns.
                if GetFileType(d.0) != FILE_TYPE_DISK { continue; }
                busy.lock().unwrap()[me] = Some(Instant::now());
                let ok = NtQueryObject(d.0, 1, b.as_mut_ptr() as *mut _, (b.len() * 8) as u32, null_mut()) >= 0;
                // Given up on: another thread has its place.
                if busy.lock().unwrap()[me].take().is_none() { return; }
                let (n, s) = (b[0] as u16 as usize / 2, b[1] as *const u16);
                if !ok || s.is_null() { continue; }
                let mut name = String::from_utf16_lossy(std::slice::from_raw_parts(s, n));
                // Opened by a short name, such as PROGRA~1.
                if name.contains('~') { name = real(d.0).unwrap_or(name); }
                if within(&name.to_lowercase(), &root) { note(&seen, pid, name); }
                steps += 1;
                if steps & 63 == 0 { std::thread::yield_now(); }
            }
            let _ = tx.send(());
        });
    };
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get()).min(8);
    for _ in 0..threads { start(); }
    let mut done = 0;
    while done < threads {
        if Instant::now() > until { return false; }
        if rx.recv_timeout(Duration::from_millis(20)).is_ok() { done += 1; continue; }
        let stuck = { let mut b = busy.lock().unwrap(); b.iter_mut().filter(|t| t.is_some_and(|t| t.elapsed().as_millis() > 150)).map(|t| *t = None).count() };
        for _ in 0..stuck { start(); }
    }
    true
}

/// All of it, in this process.
fn look(path: &str) -> Found {
    let h = match open(path, FILE_READ_ATTRIBUTES).or_else(|_| open(path, 0)) {
        Ok(h) => h,
        Err(ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND) => return Found { why: Why::Gone, ..Default::default() },
        Err(ERROR_ACCESS_DENIED) => return Found { why: Why::Denied, ..Default::default() },
        Err(_) => return Found { why: Why::Failed, ..Default::default() },
    };
    let Some(name) = real(h.0) else { return Found { why: Why::Failed, ..Default::default() } };
    let mut i: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    let folder = unsafe { GetFileInformationByHandle(h.0, &mut i) } != 0 && i.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY != 0 && i.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT == 0;
    let (root, seen, me) = (name.to_lowercase(), Seen::default(), std::process::id());
    let (mut before, mut after) = (Sys::default(), Sys::default());
    before.refresh(None);
    for pid in users(h.0) { if pid != me { note(&seen, pid, name.clone()); } }
    let mut hidden = false;
    if folder {
        let mut procs = HashMap::new();
        for k in before.procs.keys().filter(|k| k.0 > 4 && k.0 != me) {
            let p = unsafe { OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_DUP_HANDLE, 0, k.0) };
            if p.is_null() { hidden = true; } else { procs.insert(k.0, Handle(p)); }
        }
        let procs = Arc::new(procs);
        let list: Vec<_> = procs.iter().collect();
        spread(list.len(), |i| loaded(list[i].1 .0, *list[i].0, &root, &seen));
        drop(list);
        let list = files(h.0);
        hidden |= list.is_empty() || !opened(list, procs, &root, &seen, Instant::now() + Duration::from_secs(MOST / 2));
    }
    drop(h);
    after.refresh(None);
    // Only those that are still the same program, so that nobody ends another one with its number.
    let (old, new) = (before.by_pid(), after.by_pid());
    let letters = drives();
    let nice = |s: &str| letters.iter().find_map(|(dev, d)| s.strip_prefix(dev.as_str()).map(|r| format!("{d}{r}"))).unwrap_or_else(|| s.to_string());
    let uses: Vec<Use> = seen.lock().unwrap().iter().filter_map(|(pid, v)| {
        let key = *new.get(pid).filter(|k| old.get(pid) == Some(k))?;
        // The thing itself says least.
        let best = v.iter().find(|s| s.to_lowercase() != root).unwrap_or(&v[0]);
        Some(Use { key, path: nice(best), n: v.len() })
    }).collect();
    let why = match open(path, DELETE) { Err(ERROR_ACCESS_DENIED) => Why::Denied, Err(ERROR_SHARING_VIOLATION) if uses.is_empty() => Why::Held, Err(ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND) => Why::Gone, _ => Why::Free };
    Found { uses, why, hidden, folder }
}

/// `--locks <path>`: one line about it, and one for each program.
pub fn write(path: &str) -> Option<()> {
    let _ = std::thread::Builder::new().spawn(|| { std::thread::sleep(Duration::from_secs(MOST)); exit(1) });
    let f = look(&fit(path)?);
    let mut s = format!("{}\t{}\t{}\n", f.why as u8, f.hidden as u8, f.folder as u8);
    for u in &f.uses { s += &format!("{}\t{}\t{}\t{}\n", u.key.0, u.key.1, u.n, u.path); }
    s += ".\n"; // so that nobody has to wait for this process to be gone: something stuck may hold it up
    let mut out = std::io::stdout();
    out.write_all(s.as_bytes()).and_then(|_| out.flush()).ok()
}
fn parse(s: &str) -> Option<Found> {
    let mut l = s.lines();
    let mut h = l.next()?.split('\t');
    let why = match h.next()? { "0" => Why::Free, "1" => Why::Denied, "2" => Why::Held, "3" => Why::Gone, _ => Why::Failed };
    let (hidden, folder) = (h.next()? == "1", h.next()? == "1");
    let uses = l.filter_map(|l| { let mut p = l.splitn(4, '\t'); Some(Use { key: (p.next()?.parse().ok()?, p.next()?.parse().ok()?), n: p.next()?.parse().ok()?, path: p.next()?.into() }) }).collect();
    Some(Found { uses, why, hidden, folder })
}
/// Asks the helper, and waits for it.
pub fn find(path: &str) -> Found {
    use std::os::windows::process::CommandExt;
    let ask = || {
        let mut c = Command::new(replace::me()?).args([HELP, path]).creation_flags(0x0800_0000).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
        let (mut all, mut whole) = (String::new(), false);
        for l in std::io::BufReader::new(c.stdout.take()?).lines().map_while(Result::ok) { if l == "." { whole = true; break; } all += &l; all.push('\n'); }
        let _ = c.kill();
        if whole { parse(&all) } else { None }
    };
    ask().unwrap_or(Found { why: Why::Failed, ..Default::default() })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ping(exe: &std::path::Path, dir: &std::path::Path) -> Child { let c = Command::new(exe).args(["-n", "60", "127.0.0.1"]).current_dir(dir).stdout(Stdio::null()).spawn().unwrap(); std::thread::sleep(Duration::from_millis(300)); c }
    #[test]
    fn only_whole_paths_on_this_pc() {
        assert_eq!(fit("C:\\Windows\\"), Some("C:\\Windows".into()));
        for p in ["", "C:", "C:\\", "C:x\\y", "a.txt", "\\\\server\\share\\a", "\\\\.\\PhysicalDrive0", "\\\\?\\C:\\a", "C:\\a\"b", "C:\\a:b", "C:\\a\nb", "--shot"] { assert_eq!(fit(p), None, "{p}"); }
    }
    #[test]
    fn names_inside() { assert!(within("\\d\\a", "\\d\\a") && within("\\d\\a\\b", "\\d\\a") && !within("\\d\\ab", "\\d\\a")); }
    #[test]
    fn survives_the_trip() {
        let f = Found { uses: vec![Use { key: (7, 99), path: "C:\\a b\\ō.txt".into(), n: 3 }], why: Why::Held, hidden: true, folder: true };
        assert_eq!(parse("2\t1\t1\n7\t99\t3\tC:\\a b\\ō.txt\n"), Some(f));
        assert_eq!(parse(""), None);
    }
    /// With copies of ping: one runs from the folder, the other sits in it.
    #[test]
    fn finds_who_is_in_the_way() {
        let d = std::env::temp_dir().join(format!("saihai locks {}", std::process::id()));
        let (sub, real) = (d.join("sub"), replace::system().join("PING.EXE"));
        std::fs::create_dir_all(&sub).unwrap();
        let exe = d.join("run.exe");
        std::fs::copy(&real, &exe).unwrap();
        let (mut a, mut b) = (ping(&exe, &std::env::temp_dir()), ping(&real, &sub));
        let ask = |p: &std::path::Path| { let f = look(&fit(&p.to_string_lossy()).unwrap()); (f.uses.iter().map(|u| (u.key.0, u.path.rsplit('\\').next().unwrap().to_string())).collect::<Vec<_>>(), f.why, f.folder) };
        let (all, _, folder) = ask(&d);
        assert!(folder && all.len() == 2 && all.contains(&(a.id(), "run.exe".into())) && all.contains(&(b.id(), "sub".into())), "{all:?}");
        assert_eq!(ask(&exe), (vec![(a.id(), "run.exe".into())], Why::Free, false));
        for c in [&mut a, &mut b] { c.kill().unwrap(); c.wait().unwrap(); }
        assert_eq!(ask(&d), (vec![], Why::Free, true));
        std::fs::remove_dir_all(&d).unwrap();
        assert_eq!(ask(&d).1, Why::Gone);
    }
}
