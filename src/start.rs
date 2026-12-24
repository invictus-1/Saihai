// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! What two starts need to know of each other. Whatever fails here, a start goes on: opening twice is better than not at all.
use crate::{info::Handle, wide};
use std::ptr::null_mut;
use windows_sys::Win32::{Foundation::*, Security::{Authorization::*, *}, System::Threading::*};

/// The one start that may look for a window and open its own. The others wait for it, but not long.
pub const OPENING: &str = "Local\\Saihai opening";
/// Far less than the five seconds after which Windows' own Task Manager comes to the rescue.
pub const PATIENCE: u32 = 2000;

/// Calls `f` with rights that let an ordinary start and one as administrator share what it makes.
fn shared<T>(f: impl FnOnce(*const SECURITY_ATTRIBUTES) -> T) -> Option<T> {
    unsafe {
        let mut d = null_mut();
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(wide("D:(A;;GA;;;WD)S:(ML;;NW;;;ME)").as_ptr(), SDDL_REVISION_1, &mut d, null_mut()) == 0 { return None; }
        let out = f(&SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: d, bInheritHandle: 0 });
        LocalFree(d);
        Some(out)
    }
}

/// A lock with a name, held by this thread until it is dropped. Windows frees that of a program that ended.
pub struct Turn(Handle);
impl Turn {
    /// None when it cannot be had within `ms`, whatever the reason.
    pub fn wait(name: &str, ms: u32) -> Option<Turn> {
        let h = shared(|a| unsafe { CreateMutexW(a, 0, wide(name).as_ptr()) }).filter(|h| !h.is_null())?;
        let h = Handle(h);
        matches!(unsafe { WaitForSingleObject(h.0, ms) }, WAIT_OBJECT_0 | WAIT_ABANDONED).then_some(Turn(h))
    }
}
impl Drop for Turn { fn drop(&mut self) { unsafe { ReleaseMutex(self.0.0); } } }

/// How an open window tells a start that it is there to stay: whatever was asked of it before, such as closing, is done.
/// It is the start's own, so the answer is still there when the window has been closed since.
pub struct Reply(Handle);
fn reply(pid: u32) -> Vec<u16> { wide(&format!("Local\\Saihai is here {pid}")) }
impl Reply {
    pub fn new(pid: u32) -> Option<Reply> { shared(|a| unsafe { CreateEventW(a, 1, 0, reply(pid).as_ptr()) }).filter(|h| !h.is_null()).map(|h| Reply(Handle(h))) }
    pub fn came(&self, ms: u32) -> bool { unsafe { WaitForSingleObject(self.0.0, ms) == WAIT_OBJECT_0 } }
}
/// The window's side.
pub fn answer(pid: u32) { unsafe { let h = OpenEventW(EVENT_MODIFY_STATE, 0, reply(pid).as_ptr()); if !h.is_null() { SetEvent(Handle(h).0); } } }

/// Whether the window a start has just brought forward stays. `open`: whether there still is one.
/// Not after a while alone: this PC may be so busy that the person closed it long after it came.
pub fn stays(reply: Option<&Reply>, ms: u32, open: impl Fn() -> bool) -> bool {
    for _ in 0..ms / 50 {
        match reply { Some(r) => if r.came(50) { return true; }, None => std::thread::sleep(std::time::Duration::from_millis(50)) }
        // It may have answered between the two looks.
        if !open() { return reply.is_some_and(|r| r.came(0)); }
    }
    open()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::mpsc, time::{Duration, Instant}};
    #[test]
    fn one_start_at_a_time_and_nobody_waits_for_ever() {
        let name = format!("Local\\Saihai test {}", std::process::id());
        let (tx, rx) = mpsc::channel::<()>();
        let (up, ready) = mpsc::channel();
        let n = name.clone();
        let t = std::thread::spawn(move || { let turn = Turn::wait(&n, 0); up.send(turn.is_some()).unwrap(); let _ = rx.recv(); drop(turn); });
        assert!(ready.recv().unwrap());
        let at = Instant::now();
        assert!(Turn::wait(&name, 300).is_none(), "taken");
        assert!(at.elapsed() >= Duration::from_millis(250) && at.elapsed() < Duration::from_secs(5), "{:?}", at.elapsed());
        drop(tx);
        assert!(Turn::wait(&name, 5000).is_some(), "free once the other has its window");
        t.join().unwrap();
        // Ended without giving it back, as after a crash.
        let n = name.clone();
        std::thread::spawn(move || std::mem::forget(Turn::wait(&n, 0).unwrap())).join().unwrap();
        assert!(Turn::wait(&name, 5000).is_some(), "left behind by one that ended");
        assert!(Turn::wait("Local\\no\\such\\place", 5000).is_none(), "no lock at all");
    }
    #[test]
    fn a_window_that_answered_was_closed_by_the_person() {
        let pid = u32::MAX - std::process::id();
        let r = Reply::new(pid).unwrap();
        assert!(!stays(Some(&r), 500, || false), "it was closing when the start came: open another");
        assert!(stays(Some(&r), 100, || true), "still there, though it never answered");
        answer(pid);
        assert!(stays(Some(&r), 500, || false), "it was there to stay, and has been closed since");
        assert!(!stays(None, 200, || false) && stays(None, 100, || true), "without a way to answer, what can be seen counts");
        answer(pid - 1); // nobody waits for this one
    }
}
