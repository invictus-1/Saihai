// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! Starting programs: Run new task, and giving the desktop back when Windows Explorer is gone.
//! When Saihai has administrator rights, what it starts does not get them unless the person asked for that.
use crate::{info::Handle, replace, sys::Sys, wide, words::{fill, key, tr}};
use std::{path::Path, ptr::{null, null_mut}};
use windows_sys::{
    w,
    Win32::{
        Foundation::*,
        Security::*,
        System::{Com::*, DataExchange::*, Memory::*, Diagnostics::Debug::SetErrorMode, RemoteDesktop::ProcessIdToSessionId, Threading::*},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};

/// Fills in names like %APPDATA%.
fn expand(s: &str) -> String {
    let (mut out, mut rest) = (String::new(), s);
    while let Some((a, b)) = rest.split_once('%') {
        out += a;
        let known = b.split_once('%').and_then(|(name, after)| Some((std::env::var(name).ok().filter(|_| !name.is_empty())?, after)));
        match known { Some((v, after)) => { out += &v; rest = after; } None => { out.push('%'); rest = b; } }
    }
    out + rest
}
/// What to open, and what to tell it. Paths with spaces need no quotes if the file is there.
fn split(s: &str, file: impl Fn(&str) -> bool) -> (String, String) {
    let s = s.trim();
    if let Some((a, b)) = s.strip_prefix('"').and_then(|r| r.split_once('"')) { return (a.into(), b.trim().into()); }
    let path = s.get(1..3) == Some(":\\") || s.starts_with("\\\\");
    if path {
        if file(s) { return (s.into(), String::new()); }
        for (i, _) in s.match_indices(' ') { if file(&s[..i]) || file(&format!("{}.exe", &s[..i])) { return (s[..i].into(), s[i..].trim().into()); } }
        return (s.into(), String::new());
    }
    s.split_once(' ').map_or((s.into(), String::new()), |(a, b)| (a.into(), b.trim().into()))
}

/// Windows' own programs by name alone: the real ones, whatever lies beside Saihai or in the person's folder.
fn known(name: &str, win: &str, file: impl Fn(&str) -> bool) -> String {
    if name.is_empty() || name.contains(['\\', '/', ':']) { return name.into(); }
    ["system32\\", ""].iter().flat_map(|d| ["", ".exe", ".msc", ".cpl"].map(|e| format!("{win}{d}{name}{e}"))).find(|f| file(f)).unwrap_or(name.into())
}

/// Opens a program, document, folder or address the way the Start menu would. Returns Windows' error, or 0.
fn open(what: &str, admin: bool) -> u32 {
    let (file, args) = split(&expand(what), |f| Path::new(f).is_file());
    let file = known(&file, &crate::info::win_dir(), |f| Path::new(f).is_file());
    let (file, args, home) = (wide(&file), wide(&args), wide(&std::env::var("USERPROFILE").unwrap_or_default()));
    unsafe {
        let began = CoInitializeEx(null(), (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32) >= 0;
        // Our own error mode would go to the program too.
        let mode = SetErrorMode(0);
        let mut s: SHELLEXECUTEINFOW = std::mem::zeroed();
        (s.cbSize, s.fMask, s.lpFile, s.lpParameters, s.lpDirectory, s.nShow) = (size_of::<SHELLEXECUTEINFOW>() as u32, SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI, file.as_ptr(), args.as_ptr(), home.as_ptr(), SW_SHOWNORMAL);
        if admin { s.lpVerb = w!("runas"); }
        let e = if ShellExecuteExW(&mut s) != 0 { 0 } else { GetLastError().max(1) };
        SetErrorMode(mode);
        if began { CoUninitialize(); }
        e
    }
}
fn explain(what: &str, e: u32) -> Result<(), String> {
    match e {
        0 => Ok(()),
        ERROR_CANCELLED => Err(tr("Nothing was started: Windows did not get an administrator's OK.").into()),
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Err(fill("Windows cannot find “{name}”.", &[("name", &what.trim())])),
        ERROR_NO_ASSOCIATION => Err(tr("No program is set to open that.").into()),
        ERROR_ACCESS_DENIED => Err(tr("Windows did not allow it.").into()),
        _ => Err(fill("Windows could not start it (error {code}).", &[("code", &e)])),
    }
}

/// Started by Windows with administrator rights that the person's other programs do not have.
fn raised() -> bool {
    unsafe {
        let mut t = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t) == 0 { return false; }
        let (t, mut kind, mut n) = (Handle(t), 0i32, 0);
        GetTokenInformation(t.0, TokenElevationType, &mut kind as *mut _ as *mut _, 4, &mut n) != 0 && kind == TokenElevationTypeFull
    }
}
/// The rights of the person at the screen, borrowed from their desktop or, if that is gone, from what Windows runs for them.
fn person() -> Option<Handle> {
    unsafe {
        let mut s = Sys::default();
        s.refresh(None);
        let (mut shell, mut here) = (0, 0);
        GetWindowThreadProcessId(GetShellWindow(), &mut shell);
        ProcessIdToSessionId(std::process::id(), &mut here);
        let named = |n: &'static str| s.procs.values().filter(move |p| p.more.session == here && p.exe.eq_ignore_ascii_case(n)).map(|p| p.key.0);
        for pid in [shell].into_iter().chain(named("sihost.exe")).chain(named("taskhostw.exe")) {
            let p = if pid == 0 { null_mut() } else { OpenProcess(PROCESS_QUERY_INFORMATION, 0, pid) };
            if p.is_null() { continue; }
            let (p, mut t) = (Handle(p), null_mut());
            if OpenProcessToken(p.0, TOKEN_QUERY | TOKEN_DUPLICATE, &mut t) == 0 { continue; }
            let (t, mut up, mut n, mut out) = (Handle(t), 1u32, 0, null_mut());
            if GetTokenInformation(t.0, TokenElevation, &mut up as *mut _ as *mut _, 4, &mut n) == 0 || up != 0 { continue; }
            if DuplicateTokenEx(t.0, TOKEN_QUERY | TOKEN_DUPLICATE | TOKEN_ASSIGN_PRIMARY | TOKEN_ADJUST_DEFAULT | TOKEN_ADJUST_SESSIONID, null(), SecurityImpersonation, TokenPrimary, &mut out) != 0 { return Some(Handle(out)); }
        }
        None
    }
}
/// Starts a program as the person at the screen.
fn as_person(cmd: &str) -> Option<Handle> {
    let t = person()?;
    unsafe {
        let mut si: STARTUPINFOW = std::mem::zeroed();
        si.cb = size_of::<STARTUPINFOW>() as u32;
        let mut pi: PROCESS_INFORMATION = std::mem::zeroed();
        if CreateProcessWithTokenW(t.0, LOGON_WITH_PROFILE, null(), wide(cmd).as_mut_ptr(), 0, null(), null(), &si, &mut pi) == 0 { return None; }
        AllowSetForegroundWindow(pi.dwProcessId);
        CloseHandle(pi.hThread);
        Some(Handle(pi.hProcess))
    }
}

const LOST: &str = key("Windows did not let Saihai start it without administrator rights. Tick the box to start it with them.");
/// Run new task. Can take a while, so never on the window's thread.
pub fn go(what: &str, admin: bool) -> Result<(), String> {
    if admin || !raised() { return explain(what, open(what, admin && !replace::elevated())); }
    // A second Saihai with the person's rights does it.
    let me = replace::me().ok_or(tr(LOST))?;
    let hex: String = what.encode_utf16().map(|c| format!("{c:04x}")).collect();
    let h = as_person(&format!("\"{}\" {RUN} {hex}", me.display())).ok_or(tr(LOST))?;
    let mut e = 0;
    unsafe { if WaitForSingleObject(h.0, 30_000) == WAIT_OBJECT_0 { GetExitCodeProcess(h.0, &mut e); } }
    explain(what, e)
}
pub const RUN: &str = "--run";
pub fn from_args(a: &[String]) -> u32 {
    let units: Option<Vec<u16>> = a.first().filter(|h| h.is_ascii() && h.len() % 4 == 0).and_then(|h| h.as_bytes().chunks(4).map(|c| u16::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok()).collect());
    match units.and_then(|u| String::from_utf16(&u).ok()).filter(|s| !s.trim().is_empty()) { Some(s) => open(&s, false), None => ERROR_INVALID_PARAMETER }
}

/// What was last copied, if it is text.
pub fn pasted() -> String {
    const TEXT: u32 = 13;
    unsafe {
        if OpenClipboard(null_mut()) == 0 { return String::new(); }
        let (h, mut out) = (GetClipboardData(TEXT), String::new());
        let p = if h.is_null() { null_mut() } else { GlobalLock(h) } as *const u16;
        if !p.is_null() {
            let all = std::slice::from_raw_parts(p, (GlobalSize(h) / 2).min(4096));
            out = String::from_utf16_lossy(&all[..all.iter().position(|c| *c == 0).unwrap_or(all.len())]);
            GlobalUnlock(h);
        }
        CloseClipboard();
        out.lines().next().unwrap_or_default().into()
    }
}

/// Ends Windows Explorer and brings it back. Windows only does the second part by itself after a crash.
pub fn restart_explorer(k: crate::sys::Key) -> Result<(), String> {
    let h = crate::info::open(k, PROCESS_TERMINATE | PROCESS_SYNCHRONIZE).ok_or(tr(crate::info::DENIED))?;
    crate::info::may_end(h.0)?;
    unsafe {
        if TerminateProcess(h.0, 1) == 0 { return Err(tr(crate::info::DENIED).into()); }
        WaitForSingleObject(h.0, 5000);
        for _ in 0..10 { if !GetShellWindow().is_null() { return Ok(()); } std::thread::sleep(std::time::Duration::from_millis(100)); }
    }
    let exe = crate::info::win_dir() + "explorer.exe";
    let cmd = format!("\"{exe}\"");
    if raised() && as_person(&cmd).is_some() { return Ok(()); }
    explain(&exe, open(&cmd, false))
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Nothing is started.
    #[test]
    fn knows_the_program_from_its_arguments() {
        let there = |f: &str| ["C:\\Program Files\\A B\\c.exe", "C:\\x.exe"].contains(&f);
        let s = |t: &str| { let (a, b) = split(t, there); format!("{a}|{b}") };
        assert_eq!(s("notepad"), "notepad|");
        assert_eq!(s(" cmd /k dir c:\\ "), "cmd|/k dir c:\\");
        assert_eq!(s("\"C:\\Program Files\\A B\\c.exe\" -x \"y z\""), "C:\\Program Files\\A B\\c.exe|-x \"y z\"");
        assert_eq!(s("C:\\Program Files\\A B\\c.exe -x"), "C:\\Program Files\\A B\\c.exe|-x");
        assert_eq!(s("C:\\Program Files\\A B\\c -x"), "C:\\Program Files\\A B\\c|-x");
        assert_eq!(s("C:\\Program Files"), "C:\\Program Files|", "a folder");
        assert_eq!(s("https://example.com/a"), "https://example.com/a|");
        assert_eq!(s("é采 x"), "é采|x");
        let real = |f: &str| ["c:\\w\\system32\\cmd.exe", "c:\\w\\regedit.exe", "c:\\w\\system32\\services.msc"].contains(&f);
        assert_eq!(["cmd", "cmd.exe", "regedit", "services", "other", "a\\cmd"].map(|n| known(n, "c:\\w\\", real)), ["c:\\w\\system32\\cmd.exe", "c:\\w\\system32\\cmd.exe", "c:\\w\\regedit.exe", "c:\\w\\system32\\services.msc", "other", "a\\cmd"]);
        std::env::set_var("SAIHAI_T", "v");
        assert_eq!(expand("%SAIHAI_T%\\a 100% %NO_SUCH% %"), "v\\a 100% %NO_SUCH% %");
    }
    #[test]
    fn the_helper_only_takes_whole_orders() { for bad in ["", "zz", "004", "0020", "é采"] { assert_eq!(from_args(&[bad.to_string()]), ERROR_INVALID_PARAMETER, "{bad}"); } }
}
