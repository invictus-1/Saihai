// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! What starts when you sign in: the Run keys, the Startup folders and Store apps, as Task Manager lists them.
//! Turning one off writes the same mark Task Manager writes. Nothing is ever deleted, so it can be turned on again.
use crate::{gfx::Icon, info::*, sys::now, wide, words::tr};
use std::{ffi::c_void, path::Path, ptr::{null, null_mut}, sync::Arc};
use windows_sys::Win32::{
    Foundation::*,
    Security::{Authorization::ConvertSidToStringSidW, *},
    Storage::{FileSystem::*, Packaging::Appx::*},
    System::{Environment::ExpandEnvironmentStringsW, Registry::*, Threading::*},
    UI::Shell::*,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place { Run, RunAll, Run32, Folder, FolderAll, Store }
use Place::*;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Impact { Low, Medium, High }

#[derive(Clone)]
pub struct Entry {
    pub place: Place,
    /// The value or file Windows knows it by; for a Store app, its key.
    pub name: String,
    pub title: String,
    pub file: FileInfo,
    pub path: String,
    pub cmd: String,
    pub on: bool,
    /// Set by an administrator's policy, so not ours to change.
    pub locked: bool,
    /// When it was turned off, if Windows noted it.
    pub since: i64,
    pub gone: bool,
    pub impact: Option<Impact>,
    pub icon: Option<Arc<Icon>>,
}
impl Entry {
    pub fn same(&self, o: &Entry) -> bool { self.place == o.place && self.name == o.name }
    /// Whether it starts for everyone who uses this PC, so only an administrator may change it.
    pub fn shared(&self) -> bool { matches!(self.place, RunAll | Run32 | FolderAll) }
    pub fn source(&self) -> String {
        match self.place {
            Run => format!("HKCU\\{RUN}"),
            RunAll => format!("HKLM\\{RUN}"),
            Run32 => format!("HKLM\\{RUN32}"),
            Folder | FolderAll => folder(self.place).unwrap_or_default(),
            Store => tr("The app itself, from the Microsoft Store or an app package").into(),
        }
    }
}

const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN32: &str = "Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Run";
const APPROVED: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved";
const APPS: &str = "Software\\Classes\\Local Settings\\Software\\Microsoft\\Windows\\CurrentVersion\\AppModel\\SystemAppData";

/// Where Windows keeps the on or off mark for a place.
fn mark(p: Place) -> (HKEY, String) {
    let k = |s| format!("{APPROVED}\\{s}");
    match p {
        Run => (HKEY_CURRENT_USER, k("Run")),
        RunAll => (HKEY_LOCAL_MACHINE, k("Run")),
        Run32 => (HKEY_LOCAL_MACHINE, k("Run32")),
        Folder => (HKEY_CURRENT_USER, k("StartupFolder")),
        FolderAll => (HKEY_LOCAL_MACHINE, k("StartupFolder")),
        Store => (HKEY_CURRENT_USER, APPS.into()),
    }
}
fn utf(u: &[u16]) -> String { String::from_utf16_lossy(&u[..u.iter().position(|c| *c == 0).unwrap_or(u.len())]) }

// ---- the registry ----

struct Reg(HKEY);
impl Drop for Reg { fn drop(&mut self) { unsafe { RegCloseKey(self.0); } } }
impl Reg {
    fn open(root: HKEY, path: &str) -> Option<Reg> { let mut k = null_mut(); (unsafe { RegOpenKeyExW(root, wide(path).as_ptr(), 0, KEY_READ, &mut k) } == 0).then(|| Reg(k)) }
    /// Each value's name, type and bytes.
    fn values(&self) -> Vec<(String, u32, Vec<u8>)> {
        let mut out = vec![];
        for i in 0.. {
            let (mut nm, mut n, mut ty, mut b, mut l) = (vec![0u16; 16384], 16384, 0, vec![0u8; 65536], 65536);
            match unsafe { RegEnumValueW(self.0, i, nm.as_mut_ptr(), &mut n, null(), &mut ty, b.as_mut_ptr(), &mut l) } {
                0 => { b.truncate(l as usize); out.push((utf(&nm[..n as usize]), ty, b)); }
                ERROR_MORE_DATA => {}
                _ => break,
            }
        }
        out
    }
    fn keys(&self) -> Vec<String> {
        (0..).map_while(|i| { let (mut b, mut n) = ([0u16; 256], 256); (unsafe { RegEnumKeyExW(self.0, i, b.as_mut_ptr(), &mut n, null(), null_mut(), null_mut(), null_mut()) } == 0).then(|| utf(&b)) }).collect()
    }
    fn number(&self, name: &str) -> Option<u32> {
        let (mut v, mut n) = (0u32, 4);
        (unsafe { RegGetValueW(self.0, null(), wide(name).as_ptr(), RRF_RT_REG_DWORD, null_mut(), &mut v as *mut _ as *mut _, &mut n) } == 0).then_some(v)
    }
}
fn words(b: &[u8]) -> Vec<u16> { b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect() }

// ---- what a command starts ----

fn expand(s: &str) -> String {
    let mut b = vec![0u16; 32768];
    let n = unsafe { ExpandEnvironmentStringsW(wide(s).as_ptr(), b.as_mut_ptr(), b.len() as u32) };
    if n == 0 || n as usize > b.len() { s.into() } else { utf(&b) }
}
fn find(name: &str) -> Option<String> {
    let mut b = vec![0u16; 1024];
    let n = unsafe { SearchPathW(null(), wide(name).as_ptr(), windows_sys::w!(".exe"), 1024, b.as_mut_ptr(), null_mut()) };
    (n > 0 && n < 1024).then(|| utf(&b)).filter(|p| Path::new(p).is_file())
}
/// The program a command line starts. Without quotes, spaces may belong to the path or end it, so Windows tries each in turn.
fn program(cmd: &str) -> (String, bool) {
    let cmd = cmd.trim();
    if let Some(q) = cmd.strip_prefix('"') { let p = q.split('"').next().unwrap_or(q); return find(p).map_or((p.into(), true), |f| (f, false)); }
    for (i, _) in cmd.match_indices(' ').chain([(cmd.len(), "")]) { if let Some(f) = find(&cmd[..i]) { return (f, false); } }
    let end = cmd.to_lowercase().find(".exe").map_or(cmd.find(' ').unwrap_or(cmd.len()), |i| i + 4);
    (cmd.get(..end).unwrap_or(cmd).into(), true)
}
/// Some shortcuts only hold their target as the shell's own list of items.
fn shell_path(items: &[u8]) -> Option<String> {
    let mut i = 0;
    loop { match items.get(i..i + 2).map(|c| u16::from_le_bytes([c[0], c[1]]) as usize)? { 0 => break, 1 => return None, n => i += n } }
    let mut held = vec![0u64; items.len() / 8 + 2]; // lined up in memory, and ending in zeros
    let mut b = [0u16; 260];
    unsafe {
        std::ptr::copy_nonoverlapping(items.as_ptr(), held.as_mut_ptr() as *mut u8, items.len());
        (SHGetPathFromIDListW(held.as_ptr() as *const _, b.as_mut_ptr()) != 0).then(|| utf(&b))
    }
}
/// The target and arguments of a shortcut, read from the file itself.
pub fn shortcut(b: &[u8]) -> Option<(String, String)> {
    let u16s = |i: usize| b.get(i..i + 2).map(|c| u16::from_le_bytes([c[0], c[1]]) as usize);
    let u32s = |i: usize| b.get(i..i + 4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]) as usize);
    if u32s(0)? != 0x4c { return None; }
    let flags = u32s(0x14)?;
    let (mut i, mut target, mut args) = (0x4c, String::new(), String::new());
    let items = if flags & 1 != 0 { let n = u16s(i)?; i += 2 + n; b.get(i - n..i)? } else { &[] };
    if flags & 2 != 0 {
        let (size, head) = (u32s(i)?, u32s(i + 4)?);
        if u32s(i + 8)? & 1 != 0 {
            if head >= 0x24 { target = utf(&words(b.get(i + u32s(i + 0x1c)?..i + size)?)); }
            // The older form is in the PC's own code page, which is only certain for plain letters.
            else { let s: Vec<u8> = b.get(i + u32s(i + 0x10)?..i + size)?.iter().copied().take_while(|c| *c != 0).collect(); if s.is_ascii() { target = String::from_utf8(s).ok()?; } }
        }
        i += size;
    }
    for bit in [4, 8, 16, 32, 64] {
        if flags & bit == 0 { continue; }
        let n = u16s(i)? * if flags & 0x80 != 0 { 2 } else { 1 };
        if bit == 32 { let s = b.get(i + 2..i + 2 + n)?; args = if flags & 0x80 != 0 { String::from_utf16_lossy(&words(s)) } else { String::from_utf8_lossy(s).into() }; }
        i += 2 + n;
    }
    // Extra blocks: one holds the target with %variables% in it.
    while let Some(n) = u32s(i).filter(|n| *n >= 8) {
        if target.is_empty() && u32s(i + 4)? == 0xA000_0001 { target = utf(&words(b.get(i + 268..i + 788)?)); }
        i += n;
    }
    if target.is_empty() { target = shell_path(items).unwrap_or_default(); }
    (!target.is_empty()).then(|| (expand(&target), args))
}

fn folder(p: Place) -> Option<String> {
    let mut b = [0u16; 260];
    (unsafe { SHGetFolderPathW(null_mut(), if p == Folder { CSIDL_STARTUP } else { CSIDL_COMMON_STARTUP } as i32, null_mut(), 0, b.as_mut_ptr()) } >= 0).then(|| utf(&b))
}

// ---- Store apps ----

fn attr(tag: &str, name: &str) -> Option<String> {
    let i = tag.find(&format!(" {name}=\""))? + name.len() + 3;
    Some(tag[i..].split('"').next()?.replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">").replace("&apos;", "'").replace("&amp;", "&"))
}
fn tag_at(x: &str, i: usize) -> Option<&str> { let s = x[..i].rfind('<')?; Some(&x[s..s + x[s..].find('>')?]) }
/// Names in a manifest may point into the app's own translations.
fn say(s: &str, full: &str, id: &str) -> String {
    let Some(r) = s.strip_prefix("ms-resource:") else { return s.into() };
    let tries = if r.starts_with("//") { vec![format!("ms-resource:{r}")] } else if r.starts_with('/') { vec![format!("ms-resource://{id}{r}")] } else { vec![format!("ms-resource://{id}/resources/{r}"), format!("ms-resource://{id}/{r}")] };
    tries.iter().find_map(|t| {
        let mut b = [0u16; 512];
        (unsafe { SHLoadIndirectString(wide(&format!("@{{{full}?{t}}}")).as_ptr(), b.as_mut_ptr(), 512, null_mut()) } >= 0).then(|| utf(&b)).filter(|s| !s.is_empty())
    }).unwrap_or_default()
}
/// The full name and folder of an installed app.
fn package(family: &str) -> Option<(String, String)> {
    unsafe {
        let (f, mut n, mut l) = (wide(family), 0, 0);
        GetPackagesByPackageFamily(f.as_ptr(), &mut n, null_mut(), &mut l, null_mut());
        if n == 0 { return None; }
        let (mut names, mut b) = (vec![null_mut(); n as usize], vec![0u16; l as usize]);
        if GetPackagesByPackageFamily(f.as_ptr(), &mut n, names.as_mut_ptr(), &mut l, b.as_mut_ptr()) != 0 || n == 0 { return None; }
        let (mut p, mut l) = ([0u16; 1024], 1024);
        (GetPackagePathByFullName(b.as_ptr(), &mut l, p.as_mut_ptr()) == 0).then(|| (utf(&b), utf(&p)))
    }
}
/// An installed app's name, program and maker.
pub fn app(family: &str) -> Option<(String, String, String)> {
    let (full, dir) = package(family)?;
    let x = std::fs::read_to_string(format!("{dir}\\AppxManifest.xml")).ok()?;
    let id = full.split('_').next().unwrap_or(&full);
    let inner = |t: &str| Some(say(x.split(&format!("<{t}>")).nth(1)?.split('<').next()?, &full, id)).filter(|s| !s.is_empty());
    let shown = x.find("VisualElements").and_then(|i| tag_at(&x, i)).and_then(|t| attr(&t.replace(['\r', '\n', '\t'], " "), "DisplayName")).map(|s| say(&s, &full, id)).filter(|s| !s.is_empty());
    let title = shown.or_else(|| inner("DisplayName")).unwrap_or_else(|| id.into());
    // Of several programs, the one named like the app.
    let exes: Vec<String> = x.match_indices("<Application ").filter_map(|(i, _)| attr(tag_at(&x, i + 1)?, "Executable")).collect();
    let exe = exes.iter().find(|e| split(&e.replace('/', "\\")).1.to_lowercase() == format!("{}.exe", title.to_lowercase())).or(exes.first());
    Some((title, exe.map_or(String::new(), |e| format!("{dir}\\{}", e.replace('/', "\\"))), inner("PublisherDisplayName").unwrap_or_default()))
}
fn store() -> Vec<Entry> {
    let mut out = vec![];
    let Some(root) = Reg::open(HKEY_CURRENT_USER, APPS) else { return out };
    for family in root.keys() {
        let Some(app) = Reg::open(root.0, &family) else { continue };
        let tasks: Vec<(String, u32)> = app.keys().into_iter().filter_map(|t| Some((t.clone(), Reg::open(app.0, &t)?.number("State")?))).collect();
        if tasks.is_empty() { continue; }
        let Some((full, dir)) = package(&family) else { continue };
        let Ok(x) = std::fs::read_to_string(format!("{dir}\\AppxManifest.xml")) else { continue };
        for (task, state) in tasks {
            if let Some(e) = store_entry(&x, &task, &full, &dir) { out.push(Entry { name: format!("{family}\\{task}"), on: matches!(state, 2 | 4), locked: matches!(state, 3 | 4), ..e }); }
        }
    }
    out
}
fn store_entry(x: &str, task: &str, full: &str, dir: &str) -> Option<Entry> {
    let i = x.find(&format!(" TaskId=\"{task}\""))?;
    let id = full.split('_').next().unwrap_or(full);
    let before = &x[..x[..i].rfind('<')?];
    let exe = before.rfind("Extension ").and_then(|i| tag_at(x, i)).and_then(|t| attr(t, "Executable"))
        .or_else(|| before.rfind("<Application ").and_then(|i| tag_at(x, i + 1)).and_then(|t| attr(t, "Executable"))).unwrap_or_default();
    let inner = |t: &str| Some(say(x.split(&format!("<{t}>")).nth(1)?.split('<').next()?, full, id)).filter(|s| !s.is_empty());
    let title = attr(tag_at(x, i)?, "DisplayName").map(|s| say(&s, full, id)).filter(|s| !s.is_empty()).or_else(|| inner("DisplayName")).unwrap_or_else(|| id.into());
    let path = if exe.is_empty() { String::new() } else { format!("{dir}\\{}", exe.replace('/', "\\")) };
    let mut file = file_info(&path);
    if let Some(p) = inner("PublisherDisplayName") { file.company = p; }
    Some(Entry { place: Store, name: String::new(), title, file, cmd: String::new(), on: false, locked: false, since: 0, gone: false, impact: None, icon: None, path })
}

// ---- how much each slowed the last sign-in ----

/// Windows notes what each program did while you signed in, where only an administrator can read it.
fn record() -> Option<String> {
    let dir = format!("{}\\wdi\\LogFiles\\StartupInfo", crate::replace::system().display());
    let sid = sid()?;
    let f = std::fs::read_dir(dir).ok()?.flatten().filter(|f| f.file_name().to_string_lossy().starts_with(&format!("{sid}_"))).max_by_key(|f| f.metadata().and_then(|m| m.modified()).ok())?;
    let b = std::fs::read(f.path()).ok()?;
    Some(if b.starts_with(&[0xff, 0xfe]) { String::from_utf16_lossy(&words(&b[2..])) } else { String::from_utf8_lossy(&b).into() })
}
fn sid() -> Option<String> {
    unsafe {
        let (mut t, mut b, mut n, mut s) = (null_mut(), [0u64; 32], 0, null_mut());
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t) == 0 { return None; }
        let t = Handle(t);
        if GetTokenInformation(t.0, TokenUser, b.as_mut_ptr() as *mut _, 256, &mut n) == 0 || ConvertSidToStringSidW((*(b.as_ptr() as *const TOKEN_USER)).User.Sid, &mut s) == 0 { return None; }
        let out = (0..).map(|i| *s.add(i)).take_while(|c| *c != 0).collect::<Vec<u16>>();
        LocalFree(s as *mut c_void);
        Some(String::from_utf16_lossy(&out))
    }
}
/// Each program's path in small letters, its disk use in bytes and its processor time in microseconds.
fn used(x: &str) -> Vec<(String, u64, u64)> {
    x.split("<Process ").skip(1).filter_map(|p| {
        let num = |t: &str| p.split(&format!("<{t}")).nth(1).and_then(|s| s.split('>').nth(1)).and_then(|s| s.split('<').next()).and_then(|s| s.trim().parse().ok()).unwrap_or(0u64);
        Some((attr(&format!(" {}", p.split('>').next()?), "Name")?.to_lowercase(), num("DiskUsage"), num("CpuUsage")))
    }).collect()
}
/// Task Manager's own limits: over a second or 3 MB is high, under 0.3 seconds and 300 KB is low.
fn weigh(disk: u64, cpu: u64) -> Impact {
    if cpu > 1_000_000 || disk > 3 << 20 { Impact::High } else if cpu < 300_000 && disk < 300 << 10 { Impact::Low } else { Impact::Medium }
}

// ---- the list ----

/// Programs that only run something else: their own name says nothing about what starts.
const HOSTS: &[&str] = &["rundll32", "cmd", "powershell", "pwsh", "wscript", "cscript", "mshta", "conhost", "update", "java", "javaw", "python", "pythonw"];

pub fn host(path: &str) -> bool { HOSTS.contains(&split(path).1.to_lowercase().trim_end_matches(".exe")) }

/// Everything that can start at sign-in, and whether Windows' record of their impact could be read.
pub fn list(icon: i32) -> (Vec<Entry>, bool) {
    let mut out = vec![];
    let add = |out: &mut Vec<Entry>, place, name: String, label: &str, cmd: String, path: String, gone: bool| {
        let file = file_info(&path);
        let title = if file.desc.is_empty() || host(&path) { label.to_string() } else { file.desc.clone() };
        out.push(Entry { place, name, title, file, path, cmd, on: true, locked: false, since: 0, gone, impact: None, icon: None });
    };
    for (place, root, path) in [(Run, HKEY_CURRENT_USER, RUN), (RunAll, HKEY_LOCAL_MACHINE, RUN), (Run32, HKEY_LOCAL_MACHINE, RUN32)] {
        for (name, ty, b) in Reg::open(root, path).map_or(vec![], |k| k.values()) {
            if name.is_empty() || !matches!(ty, REG_SZ | REG_EXPAND_SZ) { continue; }
            let cmd = expand(&utf(&words(&b)));
            if cmd.trim().is_empty() { continue; }
            let (path, gone) = program(&cmd);
            add(&mut out, place, name.clone(), &name, cmd, path, gone);
        }
    }
    for place in [Folder, FolderAll] {
        let Some(dir) = folder(place).filter(|d| !d.is_empty()) else { continue };
        for f in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let (name, full) = (f.file_name().to_string_lossy().to_string(), f.path().to_string_lossy().to_string());
            if name.eq_ignore_ascii_case("desktop.ini") || !f.path().is_file() { continue; }
            let label = f.path().file_stem().map_or(name.clone(), |s| s.to_string_lossy().into());
            let link = name.to_lowercase().ends_with(".lnk");
            let (path, args) = if link { std::fs::read(f.path()).ok().and_then(|b| shortcut(&b)).unwrap_or_default() } else { (full, String::new()) };
            let gone = !path.is_empty() && !Path::new(&path).exists();
            add(&mut out, place, name, &label, format!("\"{path}\" {args}").trim().replace("\"\"", ""), path, gone);
        }
    }
    for e in &mut out {
        let (root, key) = mark(e.place);
        if let Some(b) = Reg::open(root, &key).and_then(|k| raw(&k, &e.name)) { (e.on, e.since) = read_mark(&b); }
    }
    out.extend(store());
    let notes = record().map(|x| used(&x));
    for e in &mut out {
        if !e.path.is_empty() { e.icon = file_icon(&e.path, icon).map(Arc::new); }
        let p = e.path.to_lowercase();
        let mine: Vec<_> = notes.iter().flatten().filter(|n| n.0 == p).collect();
        if !mine.is_empty() { e.impact = Some(weigh(mine.iter().map(|n| n.1).sum(), mine.iter().map(|n| n.2).sum())); }
    }
    (out, notes.is_some())
}

// ---- on and off ----

fn raw(k: &Reg, name: &str) -> Option<Vec<u8>> {
    let (mut b, mut n) = (vec![0u8; 64], 64);
    (unsafe { RegGetValueW(k.0, null(), wide(name).as_ptr(), RRF_RT_REG_BINARY, null_mut(), b.as_mut_ptr() as *mut _, &mut n) } == 0).then(|| { b.truncate(n as usize); b })
}
/// An odd first byte means off; the time it was turned off follows.
fn read_mark(b: &[u8]) -> (bool, i64) {
    let off = b.first().is_some_and(|f| f & 1 == 1);
    (!off, if off { b.get(4..12).map_or(0, |t| i64::from_le_bytes(t.try_into().unwrap())) } else { 0 })
}
fn write_mark(old: Option<u8>, on: bool, at: i64) -> [u8; 12] {
    let mut b = [0u8; 12];
    b[0] = if matches!(old, Some(6 | 7)) { 6 } else { 2 } + !on as u8;
    if !on { b[4..].copy_from_slice(&at.to_le_bytes()); }
    b
}
fn put(root: HKEY, key: &str, name: &str, ty: u32, b: &[u8]) -> bool { unsafe { RegSetKeyValueW(root, wide(key).as_ptr(), wide(name).as_ptr(), ty, b.as_ptr() as *const _, b.len() as u32) == 0 } }

/// Writes the mark and reads it back. Needs an administrator for entries shared by everyone on the PC.
pub fn set(place: Place, name: &str, on: bool) -> bool {
    let (root, key) = mark(place);
    if place == Store {
        // 1 is "turned off by the person": the app cannot turn itself on again. 3 and 4 are an administrator's policy.
        let key = format!("{key}\\{name}");
        let state = || Reg::open(root, &key).and_then(|k| k.number("State"));
        if !matches!(state(), Some(0..=2)) { return false; }
        let want = if on { 2u32 } else { 1 };
        return put(root, &key, "State", REG_DWORD, &want.to_le_bytes()) && (!on || put(root, &key, "UserEnabledStartupOnce", REG_DWORD, &1u32.to_le_bytes())) && state() == Some(want);
    }
    let old = || Reg::open(root, &key).and_then(|k| raw(&k, name));
    put(root, &key, name, REG_BINARY, &write_mark(old().and_then(|b| b.first().copied()), on, now())) && old().is_some_and(|b| read_mark(&b).0 == on)
}

const SHARED: [(Place, &str); 3] = [(RunAll, "run"), (Run32, "run32"), (FolderAll, "folder")];
/// The arguments that make an administrator's Saihai change one shared entry. The name goes as hex, so nothing in it can act as an argument.
pub fn args(e: &Entry, on: bool) -> Option<String> {
    let p = SHARED.iter().find(|s| s.0 == e.place)?.1;
    Some(format!("--startup {} {p} {}", if on { "on" } else { "off" }, e.name.encode_utf16().map(|c| format!("{c:04x}")).collect::<String>()))
}
/// Carries out `args`. Only touches entries that exist, and only their mark.
pub fn from_args(a: &[String]) -> bool {
    let [on, place, hex, ..] = a else { return false };
    let Some(&(place, _)) = SHARED.iter().find(|s| s.1 == place) else { return false };
    let Some(on) = (match on.as_str() { "on" => Some(true), "off" => Some(false), _ => None }) else { return false };
    if !hex.is_ascii() { return false; }
    let name: Option<Vec<u16>> = hex.as_bytes().chunks(4).map(|c| u16::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok()).collect();
    let Some(name) = name.and_then(|n| String::from_utf16(&n).ok()).filter(|n| !n.is_empty()) else { return false };
    let real = match place {
        FolderAll => !name.contains(['\\', '/']) && folder(place).is_some_and(|d| Path::new(&d).join(&name).is_file()),
        p => Reg::open(HKEY_LOCAL_MACHINE, if p == Run32 { RUN32 } else { RUN }).is_some_and(|k| k.values().iter().any(|v| v.0 == name)),
    };
    real && set(place, &name, on)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn marks_read_and_write_as_task_manager_does() {
        assert_eq!(read_mark(&[2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]), (true, 0));
        assert!(read_mark(&[]).0 && !read_mark(&[1]).0 && !read_mark(&[9, 0, 0]).0);
        for old in [None, Some(1), Some(2), Some(3), Some(6), Some(7)] {
            assert_eq!(read_mark(&write_mark(old, false, 77)), (false, 77));
            assert_eq!(read_mark(&write_mark(old, true, 77)), (true, 0));
        }
        assert_eq!((write_mark(Some(6), false, 1)[0], write_mark(Some(1), true, 1)[0]), (7, 2));
    }
    #[test]
    fn finds_the_program_in_a_command() {
        let sys = crate::replace::system().display().to_string();
        assert!(program("rundll32.exe shell32.dll,Something").0.to_lowercase().ends_with("\\rundll32.exe"));
        assert_eq!(program(&format!("\"{sys}\\ping.exe\" -n 1")), (format!("{sys}\\ping.exe"), false));
        assert_eq!(program("C:\\No Such Folder\\a b.exe --tray"), ("C:\\No Such Folder\\a b.exe".into(), true));
    }
    /// A shortcut made by Windows itself.
    #[test]
    fn reads_a_shortcut() {
        let f = std::env::temp_dir().join(format!("saihai {}.lnk", std::process::id()));
        let ps = format!("$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{}');$s.TargetPath=\"$env:windir\\System32\\PING.EXE\";$s.Arguments='-n 1 localhost';$s.Save()", f.display());
        assert!(std::process::Command::new("powershell").args(["-NoProfile", "-Command", &ps]).status().unwrap().success());
        let got = shortcut(&std::fs::read(&f).unwrap());
        let _ = std::fs::remove_file(&f);
        let (t, a) = got.unwrap();
        assert!(t.to_lowercase().ends_with("\\system32\\ping.exe"), "{t}");
        assert_eq!(a, "-n 1 localhost");
        assert!(shortcut(&[0x4c, 0, 0, 0, 1]).is_none(), "cut short");
    }
    #[test]
    fn reads_a_store_manifest() {
        let x = "<Package><Properties><DisplayName>Pack</DisplayName><PublisherDisplayName>Example &amp; Co</PublisherDisplayName></Properties><Application Id=\"A\" Executable=\"app\\main.exe\"><Extensions><desktop:Extension Category=\"windows.startupTask\" Executable=\"app/tray.exe\" EntryPoint=\"x\"><desktop:StartupTask TaskId=\"T1\" Enabled=\"true\" DisplayName=\"Tray\"/></desktop:Extension></Extensions></Application></Package>";
        let e = store_entry(x, "T1", "Pack_1.0_x64__abc", "C:\\P").unwrap();
        assert_eq!((e.title.as_str(), e.path.as_str()), ("Tray", "C:\\P\\app\\tray.exe"));
        assert!(store_entry(x, "T2", "Pack_1.0_x64__abc", "C:\\P").is_none());
    }
    #[test]
    fn weighs_the_last_sign_in() {
        let x = "<StartupData><Process Name=\"C:\\A\\One.exe\" PID=\"5\" StartedInTraceSec=\"8.5\"><StartTime>x</StartTime><DiskUsage Units=\"bytes\">4194304</DiskUsage><CpuUsage Units=\"us\">200000</CpuUsage></Process><Process Name=\"C:\\two.exe\"><DiskUsage Units=\"bytes\">1000</DiskUsage><CpuUsage Units=\"us\">500000</CpuUsage></Process></StartupData>";
        let u = used(x);
        assert_eq!(u[0], ("c:\\a\\one.exe".into(), 4194304, 200000));
        assert_eq!((weigh(u[0].1, u[0].2), weigh(u[1].1, u[1].2), weigh(10, 10)), (Impact::High, Impact::Medium, Impact::Low));
    }
    /// A mark for an app that does not exist, gone again at the end. No test adds anything that would start.
    #[test]
    fn turns_a_mark_off_and_on() {
        let name = format!("SaihaiTest{}", std::process::id());
        let (root, key) = mark(Run);
        let on = || Reg::open(root, &key).and_then(|k| raw(&k, &name)).map(|b| read_mark(&b).0);
        let got = (on(), set(Run, &name, false), on(), set(Run, &name, true), on());
        unsafe { RegDeleteKeyValueW(root, wide(&key).as_ptr(), wide(&name).as_ptr()); }
        assert_eq!(got, (None, true, Some(false), true, Some(true)));
        assert_eq!(on(), None);
    }
    #[test]
    fn lists_this_pc() {
        let t = std::time::Instant::now();
        let (v, known) = list(24);
        println!("{} entries in {:?}, record {known}", v.len(), t.elapsed());
        for p in [Run, RunAll, Run32, Folder, FolderAll, Store] { let of: Vec<_> = v.iter().filter(|e| e.place == p).collect(); println!("{p:?}: {} entries, {} on, {} gone, {} without a program, {} with an icon, {} with a maker", of.len(), of.iter().filter(|e| e.on).count(), of.iter().filter(|e| e.gone).count(), of.iter().filter(|e| e.path.is_empty()).count(), of.iter().filter(|e| e.icon.is_some()).count(), of.iter().filter(|e| !e.file.company.is_empty()).count()); }
        assert!(v.iter().all(|e| !e.title.is_empty() && !e.title.starts_with("ms-resource")));
    }
    #[test]
    fn an_administrator_start_only_takes_real_entries() {
        let a = |s: &str| from_args(&s.split(' ').map(String::from).collect::<Vec<_>>());
        assert!(!a("on run") && !a("maybe run 0041") && !a("on user 0041") && !a("off run zz") && !a("off run"));
        assert!(!a("off run 004e006f0053007500630068"), "no such entry");
    }
}
