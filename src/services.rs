// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! Windows' services: what there is, and starting, stopping and restarting one.
use crate::{wide, words::key};
use std::{ptr::{null, null_mut}, time::{Duration, Instant}};
use windows_sys::Win32::{Foundation::*, System::Services::*};

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Svc {
    /// Windows' own short name, which is unique.
    pub name: String,
    pub title: String,
    pub pid: u32,
    pub state: u32,
    pub stoppable: bool,
    pub starts: &'static str,
    /// The group it shares a process with, if any.
    pub group: String,
    pub about: String,
    pub path: String,
    pub user: String,
    /// Names of the services it cannot run without.
    pub needs: Vec<String>,
    /// Whether the fields from `starts` on have been read.
    pub known: bool,
}
pub const DISABLED: &str = key("Disabled");
impl Svc {
    pub fn running(&self) -> bool { self.state != SERVICE_STOPPED }
    pub fn status(&self) -> &'static str { match self.state { SERVICE_STOPPED => key("Stopped"), SERVICE_START_PENDING | SERVICE_CONTINUE_PENDING => key("Starting"), SERVICE_STOP_PENDING => key("Stopping"), SERVICE_PAUSED | SERVICE_PAUSE_PENDING => key("Paused"), _ => key("Running") } }
}

struct Sc(SC_HANDLE);
impl Drop for Sc { fn drop(&mut self) { unsafe { CloseServiceHandle(self.0); } } }
fn manager(access: u32) -> Option<Sc> { let m = unsafe { OpenSCManagerW(null(), null(), access) }; (!m.is_null()).then_some(Sc(m)) }
fn open(m: &Sc, name: &str, access: u32) -> Option<Sc> { let s = unsafe { OpenServiceW(m.0, wide(name).as_ptr(), access) }; (!s.is_null()).then_some(Sc(s)) }

unsafe fn text(p: *const u16) -> String {
    if p.is_null() { return String::new(); }
    let mut n = 0;
    while *p.add(n) != 0 { n += 1; }
    String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
}
/// Several strings, each ended by a zero, with an empty one after the last.
unsafe fn texts(mut p: *const u16) -> Vec<String> {
    let mut out = vec![];
    while !p.is_null() && *p != 0 { let s = text(p); p = p.add(s.encode_utf16().count() + 1); out.push(s); }
    out
}

/// Every service. `old` is the last list: what rarely changes is copied from it. Reading that the first time takes
/// half a second, so `quick` leaves it out.
pub fn list(old: &[Svc], quick: bool) -> Vec<Svc> {
    let Some(m) = manager(SC_MANAGER_CONNECT | SC_MANAGER_ENUMERATE_SERVICE) else { return vec![] };
    let mut out: Vec<Svc> = vec![];
    let (mut b, mut need, mut n, mut resume) = (vec![0u64; 32 << 10], 0, 0, 0); // 256 KB, the most one call may return
    unsafe {
        loop {
            let ok = EnumServicesStatusExW(m.0, SC_ENUM_PROCESS_INFO, SERVICE_WIN32, SERVICE_STATE_ALL, b.as_mut_ptr() as *mut _, (b.len() * 8) as u32, &mut need, &mut n, &mut resume, null());
            let more = ok == 0 && GetLastError() == ERROR_MORE_DATA && n > 0;
            if ok == 0 && !more { break; }
            for s in std::slice::from_raw_parts(b.as_ptr() as *const ENUM_SERVICE_STATUS_PROCESSW, n as usize) {
                let st = &s.ServiceStatusProcess;
                out.push(Svc { name: text(s.lpServiceName), title: text(s.lpDisplayName), pid: st.dwProcessId, state: st.dwCurrentState, stoppable: st.dwControlsAccepted & SERVICE_ACCEPT_STOP != 0, ..Default::default() });
            }
            if !more { break; }
        }
    }
    let known: std::collections::HashMap<&str, &Svc> = old.iter().filter(|s| s.known).map(|s| (s.name.as_str(), s)).collect();
    for s in &mut out {
        if let Some(o) = known.get(s.name.as_str()) { *s = Svc { title: std::mem::take(&mut s.title), pid: s.pid, state: s.state, stoppable: s.stoppable, ..(*o).clone() }; } else if !quick { describe(&m, s, &mut b); }
    }
    out
}
fn describe(m: &Sc, s: &mut Svc, b: &mut [u64]) {
    s.known = true;
    let Some(h) = open(m, &s.name, SERVICE_QUERY_CONFIG) else { return };
    let mut n = 0;
    unsafe {
        let mut more = |b: &mut [u64], what| QueryServiceConfig2W(h.0, what, b.as_mut_ptr() as *mut u8, 8192, &mut n) != 0;
        let late = more(b, SERVICE_CONFIG_DELAYED_AUTO_START_INFO) && b[0] as u32 != 0;
        let called = more(b, SERVICE_CONFIG_TRIGGER_INFO) && b[0] as u32 != 0;
        if more(b, SERVICE_CONFIG_DESCRIPTION) { s.about = text((*(b.as_ptr() as *const SERVICE_DESCRIPTIONW)).lpDescription); }
        if QueryServiceConfigW(h.0, b.as_mut_ptr() as *mut _, 8192, &mut n) == 0 { return; }
        let c = &*(b.as_ptr() as *const QUERY_SERVICE_CONFIGW);
        s.starts = match c.dwStartType { SERVICE_AUTO_START if late => key("Automatic, delayed"), SERVICE_AUTO_START => key("Automatic"), SERVICE_DEMAND_START if called => key("When needed"), SERVICE_DEMAND_START => key("Manual"), SERVICE_DISABLED => DISABLED, _ => key("With Windows") };
        s.path = text(c.lpBinaryPathName);
        s.user = text(c.lpServiceStartName);
        // A name with a plus in front is a group of drivers.
        s.needs = texts(c.lpDependencies).into_iter().filter(|d| !d.starts_with('+')).collect();
        s.group = group(&s.path);
    }
}
/// "svchost.exe -k netsvcs -p" is in netsvcs.
fn group(path: &str) -> String { path.split_once(" -k ").map_or(String::new(), |(_, g)| g.split_whitespace().next().unwrap_or("").to_string()) }

/// The running services that cannot run without `name`, directly or not.
pub fn needing<'a>(all: &'a [Svc], name: &str) -> Vec<&'a Svc> {
    let (mut out, mut i): (Vec<&Svc>, _) = (vec![], 0);
    let mut ask = name;
    loop {
        for s in all { if s.running() && s.name != name && s.needs.iter().any(|n| n.eq_ignore_ascii_case(ask)) && !out.iter().any(|o| o.name == s.name) { out.push(s); } }
        let Some(next) = out.get(i) else { return out };
        (ask, i) = (&next.name, i + 1);
    }
}

// ---- changing one, as administrator ----

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Do { Start, Stop, Restart }
const DO: [(Do, &str); 3] = [(Do::Start, "start"), (Do::Stop, "stop"), (Do::Restart, "restart")];

/// The arguments that make an administrator's Saihai do it. The name goes as hex, so nothing in it can act as an argument.
pub fn args(name: &str, what: Do) -> String {
    format!("--service {} {}", DO.iter().find(|d| d.0 == what).map_or("", |d| d.1), name.encode_utf16().map(|c| format!("{c:04x}")).collect::<String>())
}
fn read(a: &[String]) -> Option<(String, Do)> {
    let [what, hex, ..] = a else { return None };
    let what = DO.iter().find(|d| d.1 == what)?.0;
    if !hex.is_ascii() { return None; }
    let name: Option<Vec<u16>> = hex.as_bytes().chunks(4).map(|c| u16::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok()).collect();
    Some((String::from_utf16(&name?).ok().filter(|n| !n.is_empty())?, what))
}
pub fn from_args(a: &[String]) -> u32 { read(a).map_or(REFUSED, |(n, what)| run(&n, what)) }

const REFUSED: u32 = 1;
const SLOW: u32 = 2;
const NOT_STARTED: u32 = 3;
const HALF: u32 = 4;
const LEFT: u32 = 5;
pub fn explain(code: Option<u32>) -> &'static str {
    match code {
        Some(0) => "",
        None => key("Nothing changed: Windows did not get an administrator's OK."),
        Some(SLOW) => key("The service is taking longer than 30 seconds. It may still get there."),
        Some(NOT_STARTED) => key("The service did not start."),
        Some(HALF) => key("The service restarted, but not every service that needs it did."),
        Some(LEFT) => key("The service did not stop within 30 seconds, so it was not started again. Start it once it has stopped."),
        Some(_) => key("Windows refused it."),
    }
}

unsafe fn state(s: &Sc) -> u32 {
    let (mut p, mut n): (SERVICE_STATUS_PROCESS, u32) = (std::mem::zeroed(), 0);
    if QueryServiceStatusEx(s.0, SC_STATUS_PROCESS_INFO, &mut p as *mut _ as *mut u8, size_of::<SERVICE_STATUS_PROCESS>() as u32, &mut n) != 0 { p.dwCurrentState } else { 0 }
}
/// Waits for a service to be `want`. Stops waiting early if it settles on anything else.
unsafe fn wait(s: &Sc, want: u32, end: Instant) -> u32 {
    loop {
        let now = state(s);
        if now == want { return 0; }
        if want == SERVICE_RUNNING && now == SERVICE_STOPPED { return NOT_STARTED; }
        if Instant::now() > end { return SLOW; }
        std::thread::sleep(Duration::from_millis(100));
    }
}
unsafe fn stop(m: &Sc, name: &str, end: Instant) -> u32 {
    let Some(s) = open(m, name, SERVICE_STOP | SERVICE_QUERY_STATUS) else { return REFUSED };
    let mut st = std::mem::zeroed();
    if ControlService(s.0, SERVICE_CONTROL_STOP, &mut st) == 0 && !matches!(GetLastError(), ERROR_SERVICE_NOT_ACTIVE) && state(&s) != SERVICE_STOP_PENDING { return REFUSED; }
    wait(&s, SERVICE_STOPPED, end)
}
unsafe fn start(m: &Sc, name: &str, end: Instant) -> u32 {
    let Some(s) = open(m, name, SERVICE_START | SERVICE_QUERY_STATUS) else { return REFUSED };
    if StartServiceW(s.0, 0, null()) == 0 { match GetLastError() { ERROR_SERVICE_ALREADY_RUNNING => return 0, ERROR_ACCESS_DENIED => return REFUSED, _ => return NOT_STARTED } }
    wait(&s, SERVICE_RUNNING, end)
}
/// The running services that need this one, in the order they must stop.
unsafe fn above(m: &Sc, name: &str) -> Vec<String> {
    let Some(s) = open(m, name, SERVICE_ENUMERATE_DEPENDENTS) else { return vec![] };
    let (mut need, mut n) = (0, 0);
    EnumDependentServicesW(s.0, SERVICE_ACTIVE, null_mut(), 0, &mut need, &mut n);
    let mut b = vec![0u64; need as usize / 8 + 1];
    if need == 0 || EnumDependentServicesW(s.0, SERVICE_ACTIVE, b.as_mut_ptr() as *mut _, need, &mut need, &mut n) == 0 { return vec![]; }
    std::slice::from_raw_parts(b.as_ptr() as *const ENUM_SERVICE_STATUSW, n as usize).iter().map(|s| text(s.lpServiceName)).collect()
}
pub fn run(name: &str, what: Do) -> u32 {
    let Some(m) = manager(SC_MANAGER_CONNECT) else { return REFUSED };
    let end = Instant::now() + Duration::from_secs(30);
    unsafe {
        let above = if what == Do::Start { vec![] } else { above(&m, name) };
        if what != Do::Start {
            for (i, n) in above.iter().map(String::as_str).chain([name]).enumerate() {
                let e = stop(&m, n, end);
                if e == 0 { continue; }
                // A restart that cannot go on puts back what it stopped, as far as that goes.
                let end = Instant::now() + Duration::from_secs(10);
                if what == Do::Restart { for n in above[..i].iter().rev() { start(&m, n, end); } }
                return if what == Do::Restart && e == SLOW { LEFT } else { e };
            }
        }
        if what == Do::Stop { return 0; }
        let e = start(&m, name, end);
        if e != 0 { return e; }
        let failed = above.iter().rev().filter(|n| start(&m, n, end) != 0).count();
        if failed > 0 { HALF } else { 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lists_this_pc() {
        let t = Instant::now();
        let all = list(&[], false);
        let full = t.elapsed();
        let again = list(&all, false);
        println!("{} services in {full:?}, then {:?}", all.len(), t.elapsed() - full);
        let s = all.iter().find(|s| s.name.eq_ignore_ascii_case("RpcSs")).expect("every Windows has it");
        assert!(s.running() && s.pid != 0 && s.starts == "Automatic" && !s.group.is_empty() && !s.about.is_empty() && !s.stoppable);
        assert!(!needing(&all, "RpcSs").is_empty());
        assert!(again.iter().any(|a| a.name == s.name && a.about == s.about));
    }
    #[test]
    fn an_administrator_start_only_takes_whole_orders() {
        let a = |s: &str| s.split(' ').skip(1).map(String::from).collect::<Vec<_>>();
        assert_eq!(read(&a(&args("A b\"c", Do::Restart))), Some(("A b\"c".into(), Do::Restart)));
        for bad in ["--service", "--service stop", "--service delete 0041", "--service stop zz", "--service stop é"] { assert_eq!(read(&a(bad)), None, "{bad}"); }
        assert_eq!(group("C:\\Windows\\system32\\svchost.exe -k netsvcs -p"), "netsvcs");
    }
    #[test]
    fn finds_everything_that_needs_a_service() {
        let s = |name: &str, needs: &[&str], state| Svc { name: name.into(), needs: needs.iter().map(|n| n.to_string()).collect(), state, ..Default::default() };
        let all = [s("a", &["c"], SERVICE_RUNNING), s("b", &["A"], SERVICE_RUNNING), s("c", &["b"], SERVICE_RUNNING), s("d", &["a"], SERVICE_STOPPED)];
        assert_eq!(needing(&all, "a").iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["b", "c"], "even in a circle");
    }
}
