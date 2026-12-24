// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! Who is signed in to this PC, and signing out or disconnecting one of them.
use std::ptr::{null_mut, read_unaligned};
use crate::words::{key, tr};
use windows_sys::Win32::{Foundation::*, System::RemoteDesktop::*};

#[derive(Clone, Default, Debug)]
pub struct User {
    pub session: u32,
    /// Empty when only an administrator may know.
    pub name: String,
    pub domain: String,
    /// At the screen, here or from afar. Otherwise signed in with the screen given up.
    pub active: bool,
    pub locked: bool,
    /// When they signed in, as a Windows time.
    pub since: i64,
    pub remote: bool,
    /// The PC they connect from.
    pub from: String,
    pub me: bool,
}
impl User {
    pub fn status(&self) -> &'static str { if !self.active { key("Disconnected") } else if self.locked { key("Locked") } else { key("Active") } }
    pub fn called(&self) -> &str { if self.name.is_empty() { tr("Another user") } else { &self.name } }
}

fn utf(u: &[u16]) -> String { String::from_utf16_lossy(&u[..u.iter().position(|c| *c == 0).unwrap_or(u.len())]) }
/// One fact about a session, as raw bytes.
fn ask(session: u32, what: WTS_INFO_CLASS) -> Option<Vec<u8>> {
    unsafe {
        let (mut p, mut n) = (null_mut(), 0);
        if WTSQuerySessionInformationW(null_mut(), session, what, &mut p, &mut n) == 0 || p.is_null() { return None; }
        let v = std::slice::from_raw_parts(p as *const u8, n as usize).to_vec();
        WTSFreeMemory(p as *mut _);
        Some(v)
    }
}

pub fn list() -> Vec<User> {
    let (mut p, mut n, mut mine) = (null_mut(), 0, 0);
    unsafe {
        ProcessIdToSessionId(std::process::id(), &mut mine);
        if WTSEnumerateSessionsW(null_mut(), 0, 1, &mut p, &mut n) == 0 { return vec![]; }
        let all: Vec<(u32, WTS_CONNECTSTATE_CLASS)> = std::slice::from_raw_parts(p, n as usize).iter().map(|s| (s.SessionId, s.State)).collect();
        WTSFreeMemory(p as *mut _);
        // Session 0 is for services. Others without a user are sign-in screens and listeners.
        all.into_iter().filter(|s| s.0 != 0 && (s.1 == WTSActive || s.1 == WTSDisconnected)).filter_map(|(session, state)| {
            let mut u = User { session, active: state == WTSActive, me: session == mine, ..Default::default() };
            if let Some(b) = ask(session, WTSSessionInfoEx).filter(|b| b.len() >= size_of::<WTSINFOEXW>()) {
                let x = read_unaligned(b.as_ptr() as *const WTSINFOEXW).Data.WTSInfoExLevel1;
                (u.name, u.domain, u.since, u.locked) = (utf(&x.UserName), utf(&x.DomainName), x.LogonTime, x.SessionFlags == WTS_SESSIONSTATE_LOCK as i32);
                if u.name.is_empty() { return None; }
            }
            u.remote = ask(session, WTSClientProtocolType).is_some_and(|b| b.first().is_some_and(|b| *b != 0));
            if u.remote { u.from = ask(session, WTSClientName).map_or(String::new(), |b| utf(&b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>())); }
            Some(u)
        }).collect()
    }
}
/// Signs someone out, or only takes the screen from them. Returns Windows' error, or 0.
pub fn leave(session: u32, out: bool) -> u32 {
    unsafe { if (if out { WTSLogoffSession(null_mut(), session, 0) } else { WTSDisconnectSession(null_mut(), session, 0) }) == 0 { GetLastError() } else { 0 } }
}

#[cfg(test)]
mod tests {
    #[test]
    fn finds_whoever_runs_this() {
        let t = std::time::Instant::now();
        let v = super::list();
        println!("{} signed in, read in {:?}", v.len(), t.elapsed());
        let me = v.iter().find(|u| u.me).unwrap();
        assert!(me.name.eq_ignore_ascii_case(&std::env::var("USERNAME").unwrap()) && me.since > 0 && me.since < crate::sys::now());
    }
}
