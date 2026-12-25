// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! Facts that need a handle or a file: names, icons, and everything Deep mode shows.
//! All of it runs on worker threads, so a slow file or a stuck handle never stalls the window.
use crate::{gfx::Icon, sign, sys::*, wide, words::{fill, key, tr}};
use std::{
    collections::{BTreeMap, HashMap},
    ffi::c_void,
    ptr::{null, null_mut},
    sync::{mpsc, Arc},
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    NetworkManagement::IpHelper::*,
    Security::*,
    Storage::FileSystem::*,
    System::{ProcessStatus::*, Services::*, SystemInformation::*, Threading::*},
    UI::WindowsAndMessaging::*,
};

pub struct Handle(pub HANDLE);
// A process handle may be used from any thread.
unsafe impl Send for Handle {}
unsafe impl Sync for Handle {}
impl Drop for Handle {
    fn drop(&mut self) { unsafe { CloseHandle(self.0); } }
}
fn utf(u: &[u16]) -> String { String::from_utf16_lossy(&u[..u.iter().position(|c| *c == 0).unwrap_or(u.len())]) }

// A failed query leaves a zero-filled time behind. It proves neither identity nor exit.
fn started(h: HANDLE) -> Option<i64> {
    unsafe {
        let (mut c, mut a, mut b, mut d): (FILETIME, FILETIME, FILETIME, FILETIME) = std::mem::zeroed();
        if GetProcessTimes(h, &mut c, &mut a, &mut b, &mut d) == 0 { return None; }
        let t = (c.dwHighDateTime as i64) << 32 | c.dwLowDateTime as i64;
        (t > 0).then_some(t)
    }
}

fn same_start(expected: i64, observed: Option<i64>) -> bool {
    expected > 0 && observed == Some(expected)
}

pub fn may_end(h: HANDLE) -> Result<(), &'static str> {
    let mut critical = 0;
    let checked = unsafe { IsProcessCritical(h, &mut critical) } != 0;
    safe_status(checked, critical)
}

fn safe_status(checked: bool, critical: i32) -> Result<(), &'static str> {
    if !checked { Err(key("Windows could not confirm it was safe to end this process.")) }
    else if critical != 0 { Err(key("Windows would crash without it.")) }
    else { Ok(()) }
}

#[test]
fn unknown_is_never_permission_to_end() {
    for stamp in [None, Some(0), Some(49)] { assert!(!same_start(50, stamp)); }
    assert!(!same_start(0, Some(0)));
    assert!(same_start(50, Some(50)));
    for pair in [(false, 0), (false, 1), (true, 1), (true, -1)] {
        assert!(safe_status(pair.0, pair.1).is_err());
    }
    assert!(safe_status(true, 0).is_ok());
}

/// Opens a process only if it is still the one we mean, not a newer one with its PID.
pub fn open(k: Key, access: u32) -> Option<Handle> {
    unsafe {
        let h = OpenProcess(access | PROCESS_QUERY_LIMITED_INFORMATION, 0, k.0);
        if h.is_null() { return None; }
        let h = Handle(h);
        same_start(k.1, started(h.0)).then_some(h)
    }
}
fn image_path(k: Key) -> Option<String> {
    let Some(h) = open(k, 0) else { return closed_path(k.0) };
    let (mut b, mut n) = ([0u16; 1024], 1024);
    (unsafe { QueryFullProcessImageNameW(h.0, 0, b.as_mut_ptr(), &mut n) } != 0).then(|| utf(&b[..n as usize]))
}
/// The same for a process that may not be opened without administrator rights: Windows tells it by PID.
fn closed_path(pid: u32) -> Option<String> {
    #[repr(C)]
    struct Ask { pid: usize, len: u16, max: u16, text: *mut u16 }
    static DRIVES: std::sync::OnceLock<Vec<(String, String)>> = std::sync::OnceLock::new();
    let mut b = [0u16; 1024];
    let mut a = Ask { pid: pid as usize, len: 0, max: 2046, text: b.as_mut_ptr() };
    if pid < 8 || unsafe { NtQuerySystemInformation(88, &mut a as *mut _ as *mut _, size_of::<Ask>() as u32, null_mut()) } < 0 { return None; }
    let s = utf(&b[..(a.len as usize / 2).min(1023)]);
    DRIVES.get_or_init(drives).iter().find_map(|(dev, d)| s.strip_prefix(dev.as_str()).map(|rest| format!("{d}{rest}")))
}

#[derive(Default, Clone)]
pub struct FileInfo { pub desc: String, pub company: String, pub version: String }

pub fn file_info(path: &str) -> FileInfo {
    unsafe {
        let p = wide(path);
        let n = GetFileVersionInfoSizeW(p.as_ptr(), null_mut());
        if n == 0 { return FileInfo::default(); }
        let mut b = vec![0u64; n as usize / 8 + 1];
        if GetFileVersionInfoW(p.as_ptr(), 0, n, b.as_mut_ptr() as *mut _) == 0 { return FileInfo::default(); }
        let q = |s: &str| -> Option<(*const c_void, u32)> {
            let (mut v, mut l) = (null_mut(), 0);
            (VerQueryValueW(b.as_ptr() as *const _, wide(s).as_ptr(), &mut v, &mut l) != 0 && l > 0).then_some((v as *const _, l))
        };
        let lang = q("\\VarFileInfo\\Translation").filter(|t| t.1 >= 4).map_or(0x0409_04b0, |t| {
            let a = t.0 as *const u16;
            (a.read_unaligned() as u32) << 16 | a.add(1).read_unaligned() as u32
        });
        let get = |k: &str| q(&format!("\\StringFileInfo\\{lang:08x}\\{k}")).map_or(String::new(), |(v, l)| utf(std::slice::from_raw_parts(v as *const u16, (l as usize).min((b.as_ptr() as usize + b.len() * 8).saturating_sub(v as usize) / 2))).trim().to_string());
        FileInfo { desc: get("FileDescription"), company: get("CompanyName"), version: get("ProductVersion") }
    }
}

pub fn file_icon(path: &str, size: i32) -> Option<Icon> {
    unsafe {
        let mut f = [0u16; 260];
        let w = wide(path);
        if w.len() > 260 { return None; }
        f[..w.len()].copy_from_slice(&w);
        let (mut ic, mut id) = (null_mut(), 0);
        let n = PrivateExtractIconsW(f.as_ptr(), 0, size, size, &mut ic, &mut id, 1, 0);
        if n == 0 || n == u32::MAX || ic.is_null() { return None; }
        let mut ii: ICONINFO = std::mem::zeroed();
        let ok = GetIconInfo(ic, &mut ii);
        DestroyIcon(ic);
        if ok == 0 { return None; }
        let dc = CreateCompatibleDC(null_mut());
        let grab = |b: HBITMAP| {
            let mut px = vec![0u32; (size * size) as usize];
            let mut bi: BITMAPINFO = std::mem::zeroed();
            bi.bmiHeader = BITMAPINFOHEADER { biSize: 40, biWidth: size, biHeight: -size, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
            GetDIBits(dc, b, 0, size as u32, px.as_mut_ptr() as *mut _, &mut bi, DIB_RGB_COLORS);
            px
        };
        let out = (!ii.hbmColor.is_null()).then(|| {
            let mut px = grab(ii.hbmColor);
            // Old icons have no alpha channel; their mask says what is solid.
            if px.iter().all(|p| p >> 24 == 0) { for (p, m) in px.iter_mut().zip(grab(ii.hbmMask)) { if m & 0xffffff == 0 { *p |= 0xff000000; } } }
            Icon { size, px }
        });
        DeleteDC(dc);
        DeleteObject(ii.hbmColor);
        DeleteObject(ii.hbmMask);
        out
    }
}

/// Which services live in which process.
fn services() -> HashMap<u32, Vec<String>> {
    let mut out: HashMap<u32, Vec<String>> = HashMap::new();
    unsafe {
        let m = OpenSCManagerW(null(), null(), SC_MANAGER_ENUMERATE_SERVICE);
        if m.is_null() { return out; }
        let (mut need, mut n, mut resume) = (0, 0, 0);
        let mut b = vec![0u64; 32 << 10]; // 256 KB, the most one call may return
        loop {
            let ok = EnumServicesStatusExW(m, SC_ENUM_PROCESS_INFO, SERVICE_WIN32, SERVICE_ACTIVE, b.as_mut_ptr() as *mut _, (b.len() * 8) as u32, &mut need, &mut n, &mut resume, null());
            let more = ok == 0 && GetLastError() == ERROR_MORE_DATA && n > 0;
            if ok == 0 && !more { break; }
            for s in std::slice::from_raw_parts(b.as_ptr() as *const ENUM_SERVICE_STATUS_PROCESSW, n as usize) {
                let mut l = 0;
                while *s.lpDisplayName.add(l) != 0 { l += 1; }
                out.entry(s.ServiceStatusProcess.dwProcessId).or_default().push(String::from_utf16_lossy(std::slice::from_raw_parts(s.lpDisplayName, l)));
            }
            if !more { break; }
        }
        CloseServiceHandle(m);
    }
    out
}

/// A name message with an empty title only brings an icon.
pub struct Name { pub key: Key, pub title: String, pub path: String, pub file: String, pub company: String, pub services: Vec<String>, pub icon: Option<Arc<Icon>> }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Tab { Overview, Threads, Modules, Handles, Network }
#[derive(Default, Clone)]
pub struct Facts { pub path: String, pub cmd: String, pub file: FileInfo, pub user: String, pub integrity: &'static str, pub elevated: Option<bool>, pub arch: &'static str, pub eco: bool }
/// What the Details columns show and only the process itself can tell.
#[derive(Default, Clone)]
pub struct Own { pub cmd: String, pub user: String, pub arch: &'static str, pub admin: Option<bool> }
pub fn own(k: Key) -> Own { let mut f = Facts::default(); ask_process(k, &mut f); Own { cmd: f.cmd, user: f.user, arch: f.arch, admin: f.elevated } }
pub struct Module { pub name: String, pub dir: String, pub size: u32, pub windows: bool }
pub struct Obj { pub kind: &'static str, pub name: String, pub dir: String }
pub struct Conn { pub udp: bool, pub local: String, pub remote: String, pub state: &'static str }

pub enum Msg {
    Names(Vec<Name>),
    Facts(Key, Box<Facts>),
    Signed(Key, sign::Signed),
    /// Thread ID to (its own name, the module it started in).
    Threads(Key, HashMap<u32, (String, String)>),
    Modules(Key, Option<Vec<Module>>),
    /// Named objects, and how many had no name.
    Handles(Key, Option<(Vec<Obj>, usize)>),
    Network(Key, Vec<Conn>),
    Perf(Vec<crate::perf::Dev>),
    Gpu(crate::gpu::Gpus),
    Net(crate::net::Heard),
    Own(Vec<(Key, Own)>),
    Services(Vec<crate::services::Svc>),
    Users(Vec<crate::users::User>),
    History(Vec<crate::history::Past>),
    /// Whether Windows shared its record.
    HistoryEnd(bool),
    HistoryIcons(Vec<(String, Arc<Icon>)>),
    /// What went wrong when changing a service, if anything.
    Served(&'static str),
    /// Everyone's connections, by PID.
    Links(Vec<Owned>),
    /// What Run new task was given, and what came of it.
    Ran(String, Result<(), String>),
    /// Something to tell the person.
    Did(String),
    /// A process's name, and where its dump file is.
    Dumped(String, Result<String, String>),
    /// What came of turning the Task Manager switch.
    Replaced(&'static str),
    /// Which question, and what uses the file or folder.
    Locks(u32, crate::locks::Found),
    /// Whether Saihai was started again as administrator.
    Restarted(bool),
    /// What starts at sign-in, and whether Windows' record of the last one could be read.
    Startup(Vec<crate::startup::Entry>, bool),
    StartSigned((crate::startup::Place, String), sign::Signed),
    /// What went wrong when turning a startup app on or off, if anything.
    Turned(&'static str),
}
pub enum Ask { Names(Vec<(Key, String)>, i32), Detail(Key, Tab, Vec<u32>) }
pub const WM_DATA: u32 = WM_APP + 1;

/// Four workers: names and icons, Deep details, the Performance page's hardware, and GPU use by process.
pub struct Workers { names: mpsc::Sender<Ask>, detail: mpsc::Sender<Ask>, perf: mpsc::Sender<crate::perf::Ask>, gpu: mpsc::Sender<[crate::gpu::Pick; 2]>, tx: mpsc::Sender<Msg>, hwnd: usize, pub rx: mpsc::Receiver<Msg> }
type Files = HashMap<String, (FileInfo, Option<Arc<Icon>>)>;

impl Workers {
    pub fn start(hwnd: HWND) -> Workers {
        let (tx, rx) = mpsc::channel();
        let spawn = |tx: mpsc::Sender<Msg>| {
            let (ask, inbox) = mpsc::channel::<Ask>();
            let hwnd = hwnd as usize;
            std::thread::Builder::new().spawn(move || {
                let mut files = Files::new();
                let send = |m| {
                    let _ = tx.send(m);
                    unsafe { PostMessageW(hwnd as HWND, WM_DATA, 0, 0); }
                };
                while let Ok(mut a) = inbox.recv() {
                    if let Ask::Detail(..) = a { while let Ok(n) = inbox.try_recv() { a = n; } } // only the latest question matters
                    match a {
                        Ask::Names(v, size) => names(v, size, &mut files, &send),
                        Ask::Detail(k, t, tids) => detail(k, t, &tids, &send),
                    }
                }
            }).expect("worker thread");
            ask
        };
        let (own, to) = (tx.clone(), hwnd as usize);
        let perf = crate::perf::start(move |d| { let _ = own.send(Msg::Perf(d)); unsafe { PostMessageW(to as HWND, WM_DATA, 0, 0); } });
        let own = tx.clone();
        let gpu = crate::gpu::start(move |g| { let _ = own.send(Msg::Gpu(g)); unsafe { PostMessageW(to as HWND, WM_DATA, 0, 0); } });
        Workers { names: spawn(tx.clone()), detail: spawn(tx.clone()), perf, gpu, tx, hwnd: to, rx }
    }
    /// Runs something slow once, on a thread of its own.
    pub fn later(&self, f: impl FnOnce() -> Msg + Send + 'static) {
        let (tx, hwnd) = (self.tx.clone(), self.hwnd);
        let _ = std::thread::Builder::new().spawn(move || { let _ = tx.send(f()); unsafe { PostMessageW(hwnd as HWND, WM_DATA, 0, 0); } });
    }
    /// The same for work with several answers.
    pub fn stream(&self, f: impl FnOnce(&dyn Fn(Msg)) + Send + 'static) {
        let (tx, hwnd) = (self.tx.clone(), self.hwnd);
        let _ = std::thread::Builder::new().spawn(move || f(&|m| { let _ = tx.send(m); unsafe { PostMessageW(hwnd as HWND, WM_DATA, 0, 0); } }));
    }
    /// Listens to network use until the answer is dropped.
    pub fn net(&self) -> mpsc::Sender<()> {
        let (tx, hwnd) = (self.tx.clone(), self.hwnd);
        crate::net::start(move |h| { let _ = tx.send(Msg::Net(h)); unsafe { PostMessageW(hwnd as HWND, WM_DATA, 0, 0); } })
    }
    pub fn gpu(&self, of: &[crate::gpu::Pick; 2]) { let _ = self.gpu.send(of.clone()); }
    pub fn perf(&self, a: crate::perf::Ask) { let _ = self.perf.send(a); }
    pub fn ask(&self, a: Ask) { let _ = match a { Ask::Names(..) => self.names.send(a), _ => self.detail.send(a) }; }
}

fn names(v: Vec<(Key, String)>, size: i32, files: &mut Files, send: &dyn Fn(Msg)) {
    // A network folder may not answer for a long time, so programs from one do not hold up the others.
    let (far, near): (Vec<_>, Vec<_>) = v.into_iter().map(|(k, exe)| (k, exe, image_path(k))).partition(|x| x.2.as_ref().is_some_and(|p| p.starts_with("\\\\")));
    for v in [near, far] { if !v.is_empty() { name_all(v, size, files, send); } }
}
fn name_all(v: Vec<(Key, String, Option<String>)>, size: i32, files: &mut Files, send: &dyn Fn(Msg)) {
    let mut svc = if v.iter().any(|x| x.1.eq_ignore_ascii_case("svchost.exe")) { services() } else { HashMap::new() };
    // Names first in one batch, then icons, which read far more from disk.
    let mut later = vec![];
    let batch = v.into_iter().map(|(key, exe, path)| {
        let f = path.as_ref().map(|p| files.entry(p.clone()).or_insert_with(|| (file_info(p), None)).clone());
        let services = svc.remove(&key.0).unwrap_or_default();
        let stem = if exe.to_lowercase().ends_with(".exe") { exe[..exe.len() - 4].to_string() } else { exe.clone() };
        let title = if exe.eq_ignore_ascii_case("svchost.exe") {
            match services.len() { 0 => tr("Service Host").into(), 1 => fill("Service Host: {service}", &[("service", &services[0])]), n => fill("Service Host: {service} +{n}||n: how many more services", &[("service", &services[0]), ("n", &(n - 1))]) }
        } else {
            f.as_ref().map(|f| f.0.desc.clone()).filter(|d| !d.is_empty()).unwrap_or(stem)
        };
        let company = f.as_ref().map_or(String::new(), |f| f.0.company.clone());
        let icon = f.and_then(|f| f.1).filter(|i| i.size == size);
        let low = path.as_ref().map_or(String::new(), |p| p.to_lowercase());
        let file = path.clone().unwrap_or_default();
        if let (None, Some(p)) = (&icon, path) { later.push((key, p)); }
        Name { key, title, path: low, file, company, services, icon }
    }).collect();
    send(Msg::Names(batch));
    let icons: Vec<Name> = later.into_iter().filter_map(|(key, p)| {
        let e = files.get_mut(&p)?;
        if e.1.as_ref().map_or(true, |i| i.size != size) { e.1 = file_icon(&p, size).map(Arc::new); }
        Some(Name { key, title: String::new(), path: String::new(), file: String::new(), company: String::new(), services: vec![], icon: Some(e.1.clone()?) })
    }).collect();
    if !icons.is_empty() { send(Msg::Names(icons)); }
}

fn detail(k: Key, tab: Tab, tids: &[u32], send: &dyn Fn(Msg)) {
    match tab {
        Tab::Overview => {
            let f = facts(k);
            let p = f.path.clone();
            send(Msg::Facts(k, Box::new(f)));
            send(Msg::Signed(k, sign::check(&p)));
        }
        Tab::Threads => send(Msg::Threads(k, threads(k, tids))),
        Tab::Modules => {
            let win = win_dir();
            send(Msg::Modules(k, modules(k).map(|v| {
                let mut v: Vec<Module> = v.into_iter().map(|(p, _, size)| { let (dir, name) = split(&p); Module { windows: p.to_lowercase().starts_with(&win), name, dir, size } }).collect();
                v.sort_by_key(|m| (m.windows, m.name.to_lowercase()));
                v
            })));
        }
        Tab::Handles => send(Msg::Handles(k, handles(k))),
        Tab::Network => send(Msg::Network(k, network(k))),
    }
}

/// Splits a path into (folder, file name).
pub fn split(p: &str) -> (String, String) {
    match p.trim_end_matches('\\').rfind('\\') { Some(i) => (p[..i].to_string(), p[i + 1..].to_string()), None => (String::new(), p.to_string()) }
}
pub fn win_dir() -> String {
    let mut b = [0u16; 260];
    unsafe { GetWindowsDirectoryW(b.as_mut_ptr(), 260); }
    utf(&b).to_lowercase() + "\\"
}
/// Reads a UNICODE_STRING.
unsafe fn ustr(p: *const u8) -> String {
    let n = *(p as *const u16) as usize / 2;
    let s = *(p.add(8) as *const *const u16);
    if s.is_null() || n == 0 { String::new() } else { String::from_utf16_lossy(std::slice::from_raw_parts(s, n)) }
}

fn facts(k: Key) -> Facts {
    let mut f = Facts { path: image_path(k).unwrap_or_default(), ..Default::default() };
    if !f.path.is_empty() { f.file = file_info(&f.path); }
    ask_process(k, &mut f);
    f.eco = eco(k) == Some(true);
    f
}
/// Fills in what the process itself can tell.
fn ask_process(k: Key, f: &mut Facts) {
    let Some(h) = open(k, 0) else { return };
    unsafe {
        let mut b = vec![0u64; 9 << 10];
        if NtQueryInformationProcess(h.0, 60, b.as_mut_ptr() as *mut _, (b.len() * 8) as u32, null_mut()) >= 0 { f.cmd = ustr(b.as_ptr() as *const u8); }
        let (mut pm, mut nm) = (0, 0);
        if IsWow64Process2(h.0, &mut pm, &mut nm) != 0 { f.arch = if pm == 0x14c { key("32-bit") } else { key("64-bit") }; }
        let mut t = null_mut();
        if OpenProcessToken(h.0, TOKEN_QUERY, &mut t) == 0 { return; }
        let t = Handle(t);
        let mut b = [0u64; 64];
        let q = |c, b: &mut [u64; 64]| { let mut n = 0; GetTokenInformation(t.0, c, b.as_mut_ptr() as *mut _, if c == TokenElevation { 4 } else { 512 }, &mut n) != 0 };
        if q(TokenElevation, &mut b) { f.elevated = Some(b[0] as u32 != 0); }
        if q(TokenIntegrityLevel, &mut b) {
            let sid = (*(b.as_ptr() as *const TOKEN_MANDATORY_LABEL)).Label.Sid;
            let rid = *GetSidSubAuthority(sid, (*GetSidSubAuthorityCount(sid)) as u32 - 1);
            f.integrity = match rid { 0..=0xfff => key("Untrusted"), 0x1000..=0x1fff => key("Low (sandboxed)"), 0x2000..=0x2fff => key("Medium (normal)"), 0x3000..=0x3fff => key("High (administrator)"), _ => key("System||how much Windows trusts it") };
        }
        if q(TokenUser, &mut b) {
            let (mut nm, mut dm, mut a, mut d, mut u) = ([0u16; 128], [0u16; 128], 128, 128, 0);
            if LookupAccountSidW(null(), (*(b.as_ptr() as *const TOKEN_USER)).User.Sid, nm.as_mut_ptr(), &mut a, dm.as_mut_ptr(), &mut d, &mut u) != 0 { f.user = utf(&nm); }
        }
    }
}

/// Each module's path, base address and size.
fn modules(k: Key) -> Option<Vec<(String, usize, u32)>> {
    let h = open(k, PROCESS_QUERY_INFORMATION | PROCESS_VM_READ)?;
    unsafe {
        let mut m: Vec<HMODULE> = vec![null_mut(); 4096];
        let mut n = 0;
        if K32EnumProcessModulesEx(h.0, m.as_mut_ptr(), (m.len() * 8) as u32, &mut n, LIST_MODULES_ALL) == 0 { return None; }
        m.truncate(n as usize / 8);
        Some(m.into_iter().filter_map(|m| {
            let mut b = [0u16; 1024];
            let mut i: MODULEINFO = std::mem::zeroed();
            if K32GetModuleFileNameExW(h.0, m, b.as_mut_ptr(), 1024) == 0 { return None; }
            K32GetModuleInformation(h.0, m, &mut i, size_of::<MODULEINFO>() as u32);
            Some((utf(&b), m as usize, i.SizeOfImage))
        }).collect())
    }
}

fn threads(k: Key, tids: &[u32]) -> HashMap<u32, (String, String)> {
    let mods = modules(k).unwrap_or_default();
    tids.iter().map(|&tid| unsafe {
        let (mut title, mut start) = (String::new(), String::new());
        let h = OpenThread(THREAD_QUERY_LIMITED_INFORMATION, 0, tid);
        if !h.is_null() {
            let h = Handle(h);
            let mut b = [0u64; 512]; // ThreadNameInformation
            if NtQueryInformationThread(h.0, 38, b.as_mut_ptr() as *mut _, 4096, null_mut()) >= 0 { title = ustr(b.as_ptr() as *const u8); }
        }
        let h = OpenThread(THREAD_QUERY_INFORMATION, 0, tid);
        if !h.is_null() {
            let h = Handle(h);
            let mut a = 0usize; // ThreadQuerySetWin32StartAddress
            if NtQueryInformationThread(h.0, 9, &mut a as *mut _ as *mut _, 8, null_mut()) >= 0 && a != 0 {
                if let Some(m) = mods.iter().find(|m| a >= m.1 && a < m.1 + m.2 as usize) { start = split(&m.0).1; }
            }
        }
        (tid, (title, start))
    }).collect()
}

pub fn drives() -> Vec<(String, String)> {
    (b'A'..=b'Z').filter_map(|c| {
        let d = format!("{}:", c as char);
        let mut b = [0u16; 512];
        (unsafe { QueryDosDeviceW(wide(&d).as_ptr(), b.as_mut_ptr(), 512) } != 0).then(|| (utf(&b) + "\\", d + "\\"))
    }).collect()
}

#[derive(Clone, Copy)]
struct Raw { value: usize, access: u32, ty: u32 }
unsafe fn query(h: HANDLE, class: i32) -> Option<String> {
    let mut b = vec![0u64; 1024];
    (NtQueryObject(h, class, b.as_mut_ptr() as *mut _, 8192, null_mut()) >= 0).then(|| ustr(b.as_ptr() as *const u8))
}

fn handles(k: Key) -> Option<(Vec<Obj>, usize)> {
    let h = open(k, PROCESS_QUERY_INFORMATION | PROCESS_DUP_HANDLE)?;
    let mut list = vec![];
    unsafe {
        let mut b = vec![0u64; 8 << 10];
        loop {
            let mut need = 0;
            let st = NtQueryInformationProcess(h.0, 51, b.as_mut_ptr() as *mut _, (b.len() * 8) as u32, &mut need);
            if st == STATUS_INFO_LENGTH_MISMATCH { b = vec![0; (need as usize / 8 * 5 / 4).max(b.len() * 2)]; continue; }
            if st < 0 { return None; }
            break;
        }
        for i in 0..b[0] as usize {
            let e = &b[2 + i * 5..7 + i * 5];
            list.push(Raw { value: e[0] as usize, access: e[3] as u32, ty: (e[3] >> 32) as u32 });
        }
    }
    // Asking for the name of some pipes blocks for ever. A helper thread asks; if it goes quiet
    // it is abandoned and another carries on after that handle.
    let list = Arc::new(list);
    let h = Arc::new((h.0 as usize, h));
    let (mut at, mut stuck) = (0, 0);
    let mut got: BTreeMap<usize, (String, String)> = BTreeMap::new();
    while at < list.len() && stuck < 4 {
        let (tx, rx) = mpsc::channel();
        let (l, h) = (list.clone(), h.clone());
        let _ = std::thread::Builder::new().stack_size(128 << 10).spawn(move || unsafe {
            let h = h; // keeps the process handle open for as long as this thread lives
            let mut types: HashMap<u32, String> = HashMap::new();
            for (i, r) in l.iter().enumerate().skip(at) {
                let mut d = null_mut();
                let mut out = (String::new(), String::new());
                if DuplicateHandle(h.0 as HANDLE, r.value as HANDLE, GetCurrentProcess(), &mut d, 0, 0, 0) != 0 {
                    let d = Handle(d);
                    let ty = types.entry(r.ty).or_insert_with(|| query(d.0, 2).unwrap_or_default()).clone();
                    let risky = ty == "File" && matches!(r.access, 0x0012019f | 0x001a019f | 0x00120189 | 0x00100000);
                    let name = if risky { String::new() } else { query(d.0, 1).unwrap_or_default() };
                    out = (ty, name);
                }
                if tx.send((i, out)).is_err() { return; }
            }
        });
        loop {
            match rx.recv_timeout(Duration::from_millis(250)) {
                Ok((i, o)) => { at = i + 1; got.insert(i, o); if at == list.len() { break; } }
                Err(mpsc::RecvTimeoutError::Timeout) => { at += 1; stuck += 1; break; }
                Err(_) => { at = list.len(); break; }
            }
        }
    }
    let drives = drives();
    let mut out: Vec<Obj> = got.into_values().filter(|o| !o.1.is_empty()).map(|(ty, name)| describe(&ty, name, &drives)).collect();
    let unnamed = list.len() - out.len();
    let rank = |k: &str| KINDS.iter().position(|x| *x == k).unwrap_or(9);
    out.sort_by(|a, b| rank(a.kind).cmp(&rank(b.kind)).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())).then_with(|| a.dir.cmp(&b.dir)));
    Some((out, unnamed))
}

pub const KINDS: &[&str] = &[key("Files and folders"), key("Registry keys"), key("Pipes and devices"), key("Shared objects")];
/// What a shared object is, as it is shown. A kind that has no word here keeps Windows' own name.
pub fn word(kind: &str) -> &str { match kind { LOCK => tr(LOCK), MEMORY => tr(MEMORY), OBJECTS => tr(OBJECTS), PORT => tr(PORT), k => k } }
const LOCK: &str = key("Lock (mutex)");
const MEMORY: &str = key("Shared memory");
const OBJECTS: &str = key("Object folder");
const PORT: &str = key("Message port");
fn describe(ty: &str, name: String, drives: &[(String, String)]) -> Obj {
    let cut = |kind, p: &str| { let (dir, n) = split(p); Obj { kind, name: if n.is_empty() { p.to_string() } else { n }, dir } };
    match ty {
        "File" => match drives.iter().find(|d| name.starts_with(&d.0)) {
            Some((d, l)) => cut(KINDS[0], &(l.clone() + &name[d.len()..])),
            None => cut(KINDS[2], &name),
        },
        "Key" => cut(KINDS[1], &name.replacen("\\REGISTRY\\MACHINE", "HKLM", 1).replacen("\\REGISTRY\\USER", "HKU", 1)),
        _ => {
            let word = match ty { "Mutant" => LOCK, "Section" => MEMORY, "Directory" => OBJECTS, "ALPC Port" => PORT, t => t };
            Obj { kind: KINDS[3], name: split(&name).1, dir: word.to_string() }
        }
    }
}

/// A connection, the number of the program that made it, and when it did. Windows goes on listing some of a program that
/// has ended, and by then its number may be another program's.
pub type Owned = (u32, i64, Conn);
/// Whether this program can have made a connection of that time: not one that was there before it.
pub fn made(k: Key, at: i64) -> bool { k.1 <= at }
fn network(k: Key) -> Vec<Conn> { connections().into_iter().filter(|c| c.0 == k.0 && made(k, c.1)).map(|c| c.2).collect() }
/// Every connection of every process, the live ones first.
pub fn connections() -> Vec<Owned> {
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
    let show = |a: IpAddr, p: u32| SocketAddr::new(a, (p as u16).swap_bytes()).to_string();
    let state = |s: u32| match s { 2 => key("Listening"), 5 => key("Connected"), 3 | 4 => key("Connecting"), _ => key("Closing||a connection") };
    let v4 = |a: u32| IpAddr::V4(Ipv4Addr::from(a.to_ne_bytes()));
    let v6 = |a: [u8; 16]| IpAddr::V6(Ipv6Addr::from(a));
    let table = |tcp: bool, af: u32| -> Vec<u64> {
        let mut b: Vec<u64> = vec![0; 16 << 10];
        for _ in 0..4 {
            let mut n = (b.len() * 8) as u32;
            let p = b.as_mut_ptr() as *mut _;
            let e = unsafe { if tcp { GetExtendedTcpTable(p, &mut n, 0, af, TCP_TABLE_OWNER_MODULE_ALL, 0) } else { GetExtendedUdpTable(p, &mut n, 0, af, UDP_TABLE_OWNER_MODULE, 0) } };
            if e == 0 { return b; }
            b = vec![0; n as usize / 8 + 2048];
        }
        vec![0]
    };
    /// The tables are a row count followed by the rows, which begin at the next eight bytes because each has a time in it.
    unsafe fn rows<T>(b: &[u64]) -> &[T] { const { assert!(align_of::<T>() == 8) }; std::slice::from_raw_parts(b.as_ptr().add(1) as *const T, b[0] as u32 as usize) }
    let tcp = |local, remote, s| Conn { udp: false, local, remote: if s == 2 { String::new() } else { remote }, state: state(s) };
    let udp = |local| Conn { udp: true, local, remote: String::new(), state: "Listening" };
    let mut out = vec![];
    unsafe {
        let b = table(true, 2);
        out.extend(rows::<MIB_TCPROW_OWNER_MODULE>(&b).iter().map(|r| (r.dwOwningPid, r.liCreateTimestamp, tcp(show(v4(r.dwLocalAddr), r.dwLocalPort), show(v4(r.dwRemoteAddr), r.dwRemotePort), r.dwState))));
        let b = table(true, 23);
        out.extend(rows::<MIB_TCP6ROW_OWNER_MODULE>(&b).iter().map(|r| (r.dwOwningPid, r.liCreateTimestamp, tcp(show(v6(r.ucLocalAddr), r.dwLocalPort), show(v6(r.ucRemoteAddr), r.dwRemotePort), r.dwState))));
        let b = table(false, 2);
        out.extend(rows::<MIB_UDPROW_OWNER_MODULE>(&b).iter().map(|r| (r.dwOwningPid, r.liCreateTimestamp, udp(show(v4(r.dwLocalAddr), r.dwLocalPort)))));
        let b = table(false, 23);
        out.extend(rows::<MIB_UDP6ROW_OWNER_MODULE>(&b).iter().map(|r| (r.dwOwningPid, r.liCreateTimestamp, udp(show(v6(r.ucLocalAddr), r.dwLocalPort)))));
    }
    let rank = |c: &Conn| match c.state { "Connected" => 0, "Connecting" => 1, "Closing||a connection" => 2, _ => 3 };
    out.sort_by(|(_, _, a), (_, _, b)| rank(a).cmp(&rank(b)).then_with(|| a.remote.cmp(&b.remote)).then_with(|| a.local.cmp(&b.local)));
    out
}

pub fn gone(k: Key) -> bool {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, k.0);
        if h.is_null() { return k.0 != 0 && GetLastError() == ERROR_INVALID_PARAMETER; }
        let (_h, mut c) = (Handle(h), 0);
        started(h).is_some_and(|s| k.1 > 0 && s != k.1) || GetExitCodeProcess(h, &mut c) != 0 && c != STILL_ACTIVE as u32
    }
}
pub const DENIED: &str = key("Windows did not allow it. Administrator rights may be needed.");
/// Ends the given processes. Returns how many ended, and why the first failure failed.
pub fn end(keys: &[Key]) -> (usize, Option<&'static str>) {
    let (mut n, mut why) = (0, None);
    // All of them first: some leave by themselves once their parent is gone.
    for (k, h) in keys.iter().map(|k| (k, open(*k, PROCESS_TERMINATE))).collect::<Vec<_>>() {
        let r = match h {
            None => Err(DENIED),
            Some(h) => unsafe {
                if let Err(reason) = may_end(h.0) { Err(reason) } else if TerminateProcess(h.0, 1) == 0 { Err(key("Windows did not allow it.")) } else { Ok(()) }
            },
        };
        match r { Err(_) if gone(*k) => n += 1, Ok(()) => n += 1, Err(e) => { why.get_or_insert(e); } }
    }
    (n, why)
}

pub fn set_priority(k: Key, class: u32) -> bool { open(k, PROCESS_SET_INFORMATION).is_some_and(|h| unsafe { SetPriorityClass(h.0, class) } != 0) }
/// Whether Windows has been told to run it slowly, on little power.
pub fn eco(k: Key) -> Option<bool> {
    let h = open(k, 0)?;
    unsafe {
        let mut s = PROCESS_POWER_THROTTLING_STATE { Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION, ControlMask: 0, StateMask: 0 };
        (GetProcessInformation(h.0, ProcessPowerThrottling, &mut s as *mut _ as *mut _, size_of_val(&s) as u32) != 0).then_some(s.ControlMask & s.StateMask & PROCESS_POWER_THROTTLING_EXECUTION_SPEED != 0)
    }
}
/// As Task Manager's efficiency mode: less power, and last in line for the CPU. Off leaves the choice to Windows.
pub fn set_eco(k: Key, on: bool) -> bool {
    let Some(h) = open(k, PROCESS_SET_INFORMATION) else { return false };
    let m = if on { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 };
    let s = PROCESS_POWER_THROTTLING_STATE { Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION, ControlMask: m, StateMask: m };
    unsafe { SetProcessInformation(h.0, ProcessPowerThrottling, &s as *const _ as *const _, size_of_val(&s) as u32) != 0 && SetPriorityClass(h.0, if on { IDLE_PRIORITY_CLASS } else { NORMAL_PRIORITY_CLASS }) != 0 }
}
/// The processors it may use and those there are, as bits. The first is 0 if it spans several groups of 64.
pub fn affinity(k: Key) -> Option<(usize, usize)> { let (h, mut on, mut all) = (open(k, 0)?, 0, 0); (unsafe { GetProcessAffinityMask(h.0, &mut on, &mut all) } != 0).then_some((on, all)) }
pub fn set_affinity(k: Key, on: usize) -> bool { open(k, PROCESS_SET_INFORMATION).is_some_and(|h| unsafe { SetProcessAffinityMask(h.0, on) } != 0) }
/// Writes all of a process's memory to a file in the person's temporary folder, for its makers to look into.
pub fn dump(k: Key, exe: &str) -> Result<String, String> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::System::Diagnostics::Debug::*;
    // This one holds everyone's sign-in secrets.
    if exe.eq_ignore_ascii_case("lsass.exe") { return Err(tr("Saihai does not copy this one: it holds passwords.").into()); }
    if k.0 == std::process::id() { return Err(tr("Saihai cannot copy itself.").into()); }
    let h = open(k, PROCESS_QUERY_INFORMATION | PROCESS_VM_READ | PROCESS_DUP_HANDLE).ok_or(tr(DENIED))?;
    let name: String = exe.trim_end_matches(".exe").chars().filter(|c| c.is_alphanumeric() || " -_.".contains(*c)).collect();
    // Without administrator rights, so that nobody can use Saihai's to write somewhere else.
    let made = crate::replace::lowered(|| (1..1000).find_map(|i| {
        let f = std::env::temp_dir().join(if i == 1 { format!("{name}.dmp") } else { format!("{name} ({i}).dmp") });
        match std::fs::File::create_new(&f) { Ok(o) => Some(Some((f, o))), Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => None, Err(_) => Some(None) }
    })).flatten().flatten();
    let (path, file) = made.ok_or(tr("The dump file could not be made in your temporary folder."))?;
    let kind = MiniDumpWithFullMemory | MiniDumpWithHandleData | MiniDumpWithUnloadedModules | MiniDumpWithFullMemoryInfo | MiniDumpWithThreadInfo | MiniDumpIgnoreInaccessibleMemory;
    let ok = unsafe { MiniDumpWriteDump(h.0, k.0, file.as_raw_handle() as HANDLE, kind, null(), null(), null()) } != 0;
    drop(file);
    if ok { return Ok(path.display().to_string()); }
    crate::replace::lowered(|| std::fs::remove_file(&path));
    Err(tr("The dump file could not be written. The disk may be full, or Windows or an antivirus program did not allow it.").into())
}
/// Opens the folder with the file chosen in it.
pub fn show_file(path: &str) {
    use std::os::windows::process::CommandExt;
    if path.contains('"') { return; } // no real path has one
    let _ = std::process::Command::new(win_dir() + "explorer.exe").raw_arg(format!("/select,\"{path}\"")).spawn();
}

#[cfg(test)]
mod tests {
    use super::*;
    /// With a ping of our own.
    #[test]
    fn efficiency_mode_and_processors() {
        let mut c = std::process::Command::new(crate::replace::system().join("PING.EXE")).args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        let k = find(c.id());
        assert_eq!((eco(k), set_eco(k, true), eco(k), set_eco(k, false), eco(k)), (Some(false), true, Some(true), true, Some(false)));
        let (on, all) = affinity(k).unwrap();
        assert!(on != 0 && on & all == on && set_affinity(k, on & on.wrapping_neg()));
        assert_eq!(affinity(k).unwrap().0.count_ones(), 1);
        assert!(!set_affinity(k, 0) && !set_eco((k.0, k.1 + 1), true) && dump(k, "LSASS.exe").is_err());
        c.kill().unwrap();
        c.wait().unwrap();
    }
    /// With a ping of our own.
    #[test]
    fn a_process_that_has_left_counts_as_ended() {
        let mut c = std::process::Command::new(crate::replace::system().join("PING.EXE")).args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        let mut s = crate::sys::Sys::default();
        s.refresh(None);
        let k = s.by_pid()[&c.id()];
        assert!(!gone(k) && gone((k.0, k.1 + 1)), "another process with its number is not it");
        assert_eq!(end(&[k]), (1, None));
        c.wait().unwrap();
        assert_eq!(end(&[k]), (1, None), "still known, because we hold it");
        drop(c);
        assert_eq!(end(&[k]), (1, None), "forgotten");
        assert!(!gone((0, 0)) && !gone((4, s.by_pid()[&4].1)));
    }
    fn find(pid: u32) -> Key {
        let mut s = Sys::default();
        s.refresh(None);
        s.by_pid()[&pid]
    }
    #[test]
    fn paths_of_closed_processes() {
        assert_eq!(closed_path(std::process::id()).map(|p| p.to_lowercase()), std::env::current_exe().ok().map(|p| p.to_string_lossy().to_lowercase()));
        assert_eq!(closed_path(4), None);
    }
    #[test]
    fn own_details() {
        let k = find(std::process::id());
        let f = facts(k);
        assert!(f.path.to_lowercase().ends_with(".exe") && !f.cmd.is_empty() && !f.user.is_empty() && !f.integrity.is_empty() && f.elevated.is_some());
        assert!(modules(k).unwrap().iter().any(|m| m.0.to_lowercase().ends_with("ntdll.dll")));
    }
    #[test]
    fn finds_an_open_file_and_a_listening_port() {
        let _f = std::fs::File::create(std::env::temp_dir().join("saihai-handle-test.tmp")).unwrap();
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let k = find(std::process::id());
        let (h, _) = handles(k).unwrap();
        assert!(h.iter().any(|o| o.kind == KINDS[0] && o.name == "saihai-handle-test.tmp"));
        let want = l.local_addr().unwrap().to_string();
        assert!(network(k).iter().any(|c| c.local == want && c.state == "Listening"));
        assert!(!network((k.0, now())).iter().any(|c| c.local == want), "a later program with the same number did not open it");
        let all = connections();
        let timeless = |udp: bool, state: &str| all.iter().filter(|c| c.0 != 0 && c.1 == 0 && c.2.udp == udp && c.2.state == state).count();
        println!("{} connections with an owner; without a time: {} listening, {} connected, {} closing, {} UDP", all.iter().filter(|c| c.0 != 0).count(), timeless(false, "Listening"), timeless(false, "Connected"), timeless(false, "Closing||a connection"), timeless(true, "Listening"));
    }
    #[test]
    fn a_reused_pid_is_refused() {
        let k = find(std::process::id());
        assert!(open(k, 0).is_some());
        assert!(open((k.0, k.1 + 1), 0).is_none());
    }
    #[test]
    fn ends_a_child() {
        let mut c = std::process::Command::new("ping").args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        assert!(set_priority(find(c.id()), BELOW_NORMAL_PRIORITY_CLASS));
        assert_eq!(end(&[find(c.id())]).0, 1);
        assert_eq!(c.wait().unwrap().code(), Some(1));
    }
}
