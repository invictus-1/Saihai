// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! Standing in for Task Manager, and the ways back to it.
//! Windows starts the program named in the registry value below whenever anything starts taskmgr.exe.
use crate::{info::Handle, wide, words::key};
use std::{
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    sync::{atomic::{AtomicBool, Ordering::SeqCst}, OnceLock},
    time::Duration,
};
use windows_sys::{
    core::PCWSTR,
    w,
    Win32::{
        Foundation::*,
        Security::*,
        Storage::FileSystem::*,
        System::{Diagnostics::Debug::*, Registry::*, SystemInformation::{GetSystemDirectoryW, GetTickCount64}, Threading::*},
        UI::{Shell::*, WindowsAndMessaging::{FindWindowExW, GetWindowThreadProcessId, SW_SHOWNORMAL}},
    },
};

const KEY: PCWSTR = w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Image File Execution Options\\taskmgr.exe");
const KEY_TEXT: &str = "HKLM\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Image File Execution Options\\taskmgr.exe";
const TASK: &str = "Saihai safety check";
/// With this argument Saihai tests itself and answers `YES`, which Task Manager never would.
pub const PROVE: &str = "--saihai-check";
pub const YES: u32 = 77;

/// Part of the registry value, so it always comes first when Windows starts us in Task Manager's place. What follows
/// it is whatever the caller gave Task Manager, and Windows gives that start administrator rights without asking.
const INSTEAD: &str = "--instead";
/// Whether this is such a start. If so, only what Task Manager itself would obey is left in `args`.
pub fn instead(args: &mut Vec<String>) -> bool {
    // Saihai before 1.0 had no such word in the value.
    let yes = args.get(1).is_some_and(|a| a == INSTEAD || a.to_lowercase().ends_with("taskmgr.exe"));
    if yes { let mut i = 0; args.retain(|a| { i += 1; i == 1 || a == PROVE || a.eq_ignore_ascii_case("/startup") }); }
    yes
}

#[derive(Clone, PartialEq, Debug, Default)]
pub enum State {
    #[default] Off, On, /** On, but the installed copy is not this build. */ Older,
    /** Another program has Task Manager's place. Empty when its command is too long or odd to show. */ Other(String),
    /** Windows could not say just now where Saihai belongs or who has the place: nothing may change then. */ Unknown,
}

fn text(u: &[u16]) -> String { String::from_utf16_lossy(&u[..u.iter().position(|c| *c == 0).unwrap_or(u.len())]) }
/// A registry value, and why there is none.
#[derive(Clone, PartialEq, Debug)]
enum Read { Got(String), Absent, /** There, but longer than Saihai ever writes, or not plain text: not ours. */ Foreign, /** Windows did not say. */ Failed }
fn get(key: PCWSTR, name: PCWSTR) -> Read { get_in(HKEY_LOCAL_MACHINE, key, name) }
fn get_in(root: HKEY, key: PCWSTR, name: PCWSTR) -> Read {
    let (mut b, mut n) = ([0u16; 1024], 2048);
    match unsafe { RegGetValueW(root, key, name, RRF_RT_REG_SZ, null_mut(), b.as_mut_ptr() as *mut _, &mut n) } {
        0 => Read::Got(text(&b)),
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Read::Absent,
        ERROR_MORE_DATA | ERROR_UNSUPPORTED_TYPE => Read::Foreign,
        _ => Read::Failed,
    }
}
fn read(key: PCWSTR, name: PCWSTR) -> Option<String> { if let Read::Got(v) = get(key, name) { Some(v) } else { None } }
// Both folders are asked of Windows, not of the environment, which any program of the user's can change.
pub fn system() -> PathBuf { let mut b = [0u16; 300]; unsafe { GetSystemDirectoryW(b.as_mut_ptr(), 300); } PathBuf::from(text(&b)) }
pub fn installed() -> Option<PathBuf> { Some(PathBuf::from(read(w!("SOFTWARE\\Microsoft\\Windows\\CurrentVersion"), w!("ProgramFilesDir"))?).join("Saihai").join("saihai.exe")) }

pub fn state() -> State {
    judge(get(KEY, w!("Debugger")), installed(), |exe| {
        let me = me().unwrap_or_default();
        same(&me, exe) || std::fs::read(exe).ok() == std::fs::read(&me).ok()
    })
}
/// Who has Task Manager's place, from what is in it and where Saihai is installed. `this_build`: whether the
/// installed copy is this one. Without the install folder there is no telling whether a value is ours.
fn judge(debugger: Read, exe: Option<PathBuf>, this_build: impl FnOnce(&Path) -> bool) -> State {
    let v = match debugger {
        Read::Got(v) if !v.trim().is_empty() => v,
        Read::Got(_) | Read::Absent => return State::Off,
        Read::Foreign => return State::Other(String::new()),
        Read::Failed => return State::Unknown,
    };
    let Some(exe) = exe else { return State::Unknown };
    let ours = v.eq_ignore_ascii_case(&value(&exe));
    if !ours && !v.trim_matches('"').eq_ignore_ascii_case(&exe.to_string_lossy()) { return State::Other(v); }
    if !ours { return State::Older; }
    if this_build(&exe) { State::On } else { State::Older }
}
fn value(exe: &Path) -> String { format!("\"{}\" {INSTEAD}", exe.display()) }
fn same(a: &Path, b: &Path) -> bool { a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy()) }

pub fn elevated() -> bool {
    unsafe {
        let mut t = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t) == 0 { return false; }
        let t = Handle(t);
        let (mut e, mut n) = (0u32, 0);
        GetTokenInformation(t.0, TokenElevation, &mut e as *mut _ as *mut _, 4, &mut n) != 0 && e != 0
    }
}

/// This program's file. With administrator rights in a folder that others can write to, the file is held first, so that
/// nobody can put another in its place before we copy it or start it again; none if somebody already has.
pub fn me() -> Option<PathBuf> {
    static ME: OnceLock<Option<(PathBuf, Option<Handle>)>> = OnceLock::new();
    ME.get_or_init(|| {
        let exe = std::env::current_exe().ok()?;
        if !elevated() || installed().is_some_and(|i| same(&i, &exe)) { return Some((exe, None)); }
        let (path, h) = hold(&exe)?;
        Some((path, Some(h)))
    }).as_ref().map(|m| m.0.clone())
}
/// Keeps a file from being changed, renamed or removed, if it is the one that is running. Returns its real path.
fn hold(exe: &Path) -> Option<(PathBuf, Handle)> {
    unsafe {
        let h = CreateFileW(wide(&exe.to_string_lossy()).as_ptr(), GENERIC_READ | GENERIC_EXECUTE, FILE_SHARE_READ, null(), OPEN_EXISTING, 0, null_mut());
        if h == INVALID_HANDLE_VALUE { return None; }
        let h = Handle(h);
        const IMAGE_FILE_MAPPING: i32 = 44;
        if crate::sys::NtQueryInformationProcess(GetCurrentProcess(), IMAGE_FILE_MAPPING, &h.0 as *const _ as *mut _, size_of::<HANDLE>() as u32, null_mut()) != 0 { return None; }
        let mut b = [0u16; 1024];
        let n = GetFinalPathNameByHandleW(h.0, b.as_mut_ptr(), 1024, 0) as usize;
        if n == 0 || n >= 1024 { return None; }
        let p = text(&b);
        Some((PathBuf::from(p.strip_prefix(r"\\?\").filter(|p| !p.starts_with("UNC")).unwrap_or(&p)), h))
    }
}

/// An administrator may open other people's and Windows' own programs only after saying so, as Task Manager does.
pub fn use_rights() {
    if !elevated() { return; }
    unsafe {
        let (mut t, mut p): (HANDLE, TOKEN_PRIVILEGES) = (null_mut(), std::mem::zeroed());
        if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut t) == 0 { return; }
        let t = Handle(t);
        (p.PrivilegeCount, p.Privileges[0].Attributes) = (1, SE_PRIVILEGE_ENABLED);
        if LookupPrivilegeValueW(null(), w!("SeDebugPrivilege"), &mut p.Privileges[0].Luid) != 0 { AdjustTokenPrivileges(t.0, 0, &p, 0, null_mut(), null_mut()); }
    }
}

/// Does something with the person's own files without our administrator rights, so that a folder which secretly
/// leads elsewhere cannot make us change what only an administrator may.
pub fn lowered<T>(f: impl FnOnce() -> T) -> Option<T> { if elevated() { lower(f) } else { Some(f()) } }
fn lower<T>(f: impl FnOnce() -> T) -> Option<T> {
    unsafe {
        let (mut t, mut low) = (null_mut(), null_mut());
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY | TOKEN_DUPLICATE | TOKEN_ASSIGN_PRIMARY | TOKEN_ADJUST_DEFAULT, &mut t) == 0 { return None; }
        let t = Handle(t);
        if CreateRestrictedToken(t.0, LUA_TOKEN, 0, null(), 0, null(), 0, null(), &mut low) == 0 { return None; }
        let low = Handle(low);
        // New files belong to the person, not to the administrators.
        let (mut user, mut n) = ([0u64; 32], 0);
        if GetTokenInformation(low.0, TokenUser, user.as_mut_ptr() as *mut _, 256, &mut n) == 0 { return None; }
        let owner = TOKEN_OWNER { Owner: (*(user.as_ptr() as *const TOKEN_USER)).User.Sid };
        SetTokenInformation(low.0, TokenOwner, &owner as *const _ as *const _, size_of::<TOKEN_OWNER>() as u32);
        if ImpersonateLoggedOnUser(low.0) == 0 { return None; }
        let out = f();
        RevertToSelf();
        Some(out)
    }
}

/// The window of a Saihai that is already open. Any program can make a window that calls itself ours, and one that
/// did would keep the task manager from opening, so it has to be this file or the installed one.
pub fn open_window() -> HWND {
    let ours: Vec<PathBuf> = [std::env::current_exe().ok(), installed()].into_iter().flatten().collect();
    unsafe {
        let mut h = null_mut();
        // It may have been closed while we looked, which would start the search again: not for ever.
        for _ in 0..100 {
            h = FindWindowExW(null_mut(), h, crate::CLASS, null());
            if h.is_null() { break; }
            let (mut pid, mut b, mut n) = (0, [0u16; 1024], 1024);
            GetWindowThreadProcessId(h, &mut pid);
            let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if p.is_null() { continue; }
            let p = Handle(p);
            if QueryFullProcessImageNameW(p.0, 0, b.as_mut_ptr(), &mut n) != 0 && ours.iter().any(|o| same(o, Path::new(&text(&b)))) { return h; }
        }
        null_mut()
    }
}

// ---- the ways back ----

/// Starts a program and gives back its process. `env` is an environment block, or null for our own.
unsafe fn start(cmd: &str, flags: u32, env: *const u16) -> Option<(Handle, u32)> {
    let mut si: STARTUPINFOW = std::mem::zeroed();
    si.cb = size_of::<STARTUPINFOW>() as u32;
    let mut pi: PROCESS_INFORMATION = std::mem::zeroed();
    if CreateProcessW(null(), wide(cmd).as_mut_ptr(), null(), null(), 0, flags | CREATE_UNICODE_ENVIRONMENT, env as *const _, null(), &si, &mut pi) == 0 { return None; }
    CloseHandle(pi.hThread);
    Some((Handle(pi.hProcess), pi.dwProcessId))
}
/// Runs a program to its end and returns its exit code; ends it if it takes too long.
fn run(cmd: &str, secs: u32) -> Option<u32> {
    unsafe {
        let (h, _) = start(cmd, CREATE_NO_WINDOW, null())?;
        if WaitForSingleObject(h.0, secs * 1000) != WAIT_OBJECT_0 { TerminateProcess(h.0, 1); return None; }
        let mut c = 0;
        (GetExitCodeProcess(h.0, &mut c) != 0).then_some(c)
    }
}

/// Opens Windows' own Task Manager even while Saihai has its place: Windows ignores the replacement for a
/// program started under a debugger, so we are its debugger for a moment and then let go.
/// Without administrator rights it first runs as we do, then starts itself again to get them. That second start
/// comes back to Saihai, so we leave a note for `second_hop`. No note, no start: it could go round for ever.
/// `test` starts it frozen, checks that it is the real one, and ends it unseen.
pub fn task_manager(test: bool) -> bool {
    if !test && !elevated() && !leave_note() { return as_admin(ORIGINAL, false).is_some(); }
    let exe = system().join("Taskmgr.exe");
    let mut env: Vec<u16> = vec![];
    for (k, v) in std::env::vars_os().filter(|(k, _)| !k.eq_ignore_ascii_case("__COMPAT_LAYER")) { env.extend(wide(&format!("{}={}", k.to_string_lossy(), v.to_string_lossy()))); }
    if !elevated() { env.extend(wide("__COMPAT_LAYER=RunAsInvoker")); }
    env.push(0);
    unsafe {
        let Some((h, pid)) = start(&format!("\"{}\"", exe.display()), DEBUG_ONLY_THIS_PROCESS | if test { CREATE_SUSPENDED } else { 0 }, env.as_ptr()) else { return false };
        let (mut b, mut n) = ([0u16; 1024], 1024);
        let real = QueryFullProcessImageNameW(h.0, 0, b.as_mut_ptr(), &mut n) != 0 && same(Path::new(&text(&b)), &exe);
        if test || !real { TerminateProcess(h.0, 1); }
        DebugSetProcessKillOnExit(0);
        DebugActiveProcessStop(pid);
        real
    }
}

/// Started with this and administrator rights, Saihai only opens the original and leaves.
pub const ORIGINAL: &str = "--original";
const NOTE: PCWSTR = w!("Software\\Saihai");
fn leave_note() -> bool {
    let t = unsafe { GetTickCount64() };
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, NOTE, w!("Original"), REG_QWORD, &t as *const _ as *const _, 8) == 0 }
}
/// Takes the note away, so that it counts once, and says whether it was fresh.
fn take_note() -> bool {
    let (mut t, mut n) = (0u64, 8);
    unsafe {
        let had = RegGetValueW(HKEY_CURRENT_USER, NOTE, w!("Original"), RRF_RT_REG_QWORD, null_mut(), &mut t as *mut _ as *mut _, &mut n) == 0;
        let gone = RegDeleteKeyValueW(HKEY_CURRENT_USER, NOTE, w!("Original")) == 0;
        had && gone && GetTickCount64().checked_sub(t).is_some_and(|age| age < 10_000)
    }
}
/// Whether this start is the original Task Manager asking for its rights, and if so, hands over to it.
/// Without rights here either, the only way left is to ask the person.
pub fn second_hop() -> bool {
    if !take_note() { return false; }
    if elevated() { task_manager(false) } else { as_admin(ORIGINAL, false).is_some() }
}

static SHOWN: AtomicBool = AtomicBool::new(false);
static RESCUED: AtomicBool = AtomicBool::new(false);
pub fn shown() { SHOWN.store(true, SeqCst); }
pub fn is_shown() -> bool { SHOWN.load(SeqCst) }
/// On a thread of its own, because the one that failed may have no stack left.
fn rescue() {
    unsafe extern "system" fn go(_: *mut std::ffi::c_void) -> u32 { task_manager(false) as u32 }
    if RESCUED.swap(true, SeqCst) { return; }
    unsafe {
        let h = CreateThread(null(), 0, Some(go), null(), 0, null_mut());
        if !h.is_null() { WaitForSingleObject(h, 5000); }
    }
}
/// For when Windows started us in Task Manager's place: if we crash, or have no window after five seconds,
/// the person still gets a task manager.
pub fn net() {
    unsafe extern "system" fn crashed(_: *const EXCEPTION_POINTERS) -> i32 { rescue(); 1 }
    unsafe {
        let mut room = 64 << 10;
        SetThreadStackGuarantee(&mut room);
        SetUnhandledExceptionFilter(Some(crashed));
    }
    std::panic::set_hook(Box::new(|_| rescue()));
    let _ = std::thread::Builder::new().spawn(|| { std::thread::sleep(Duration::from_secs(5)); if !SHOWN.load(SeqCst) { rescue(); } });
}

/// Beside the installed copy, where only an administrator can write. A check that failed leaves this behind for the next.
pub const FAILED: &str = "safety-check-failed";
/// Left behind when a check was refused the change, so that the log says it once and not every five minutes.
pub const REFUSED: &str = "safety-check-refused";
/// When Task Manager's place was taken or given back, and why: a line each.
pub const LOG: &str = "safety.log";
const GAVE: &str = "Gave Windows' Task Manager its place back: ";
const KEPT: &str = "Could not give Windows' Task Manager its place back: ";

/// What the task runs every five minutes. If Saihai's file is gone, Task Manager gets its place back at once. If it is
/// there but fails its test twice in a row, the next check, five minutes later, decides: failing again, Task Manager
/// gets its place back and the task removes itself. Right after a start or waking from sleep a program can be slow
/// for a while, while Windows and the antivirus catch up, and one bad moment is no reason to give up.
/// Nothing but Windows' own programs is needed for that. An antivirus may take the file away at any moment, so a
/// check at sign-in alone is not enough. The task goes only once the place is really free: while the change is refused,
/// it stays and tries again every five minutes. reg answers 1 for any failure, so "the value is gone" counts only
/// when the key itself can be read, or when it is not there at all in a parent that can be read: a read that was
/// refused must not look like a place that is free.
/// Words in the log must not hold `( ) ! & | < > ^ %`: cmd would take them.
fn safety(exe: &Path, key: &str, task: &str) -> String {
    let sys = system();
    let dir = exe.parent().unwrap_or(Path::new("."));
    let (x, m, l) = (exe.display(), dir.join(FAILED), dir.join(LOG));
    let (m, l, r) = (m.display(), l.display(), dir.join(REFUSED));
    let r = r.display();
    let note = |s: &str| format!("(echo !date! !time! - {s}>>\"{l}\") 2>nul");
    let gone = |why: &str| format!("{} & (if exist \"{m}\" del \"{m}\") & (if exist \"{r}\" del \"{r}\") & \"{}\\schtasks.exe\" /delete /tn \"{task}\" /f", note(&format!("{GAVE}{why}")), sys.display());
    let kept = format!("if not exist \"{r}\" ({} & type nul>\"{r}\")", note(&format!("{KEPT}Windows or an antivirus refused the change. Trying again every five minutes.")));
    let (parent, name) = key.rsplit_once('\\').unwrap_or(("", key));
    let reg = format!("\"{}\\reg.exe\"", sys.display());
    // An `if` without `else` takes the rest of the line with it, so each stands in brackets of its own.
    let free = format!("set g=& {reg} query \"{key}\" /v Debugger >nul 2>nul & (if !errorlevel! equ 1 ({reg} query \"{key}\" >nul 2>nul && set g=1& (if not defined g ({reg} query \"{parent}\" /ve >nul 2>nul && ({reg} query \"{parent}\" /k /f \"{name}\" /e >nul 2>nul || set g=1)))))");
    let give = |why: &str| format!("{reg} delete \"{key}\" /v Debugger /f & {free}& if defined g ({}) else ({kept})", gone(why));
    let missing = give("Saihai's file was missing.");
    let twice = format!("set c=!errorlevel!& {}", give("Saihai failed its test on two checks five minutes apart, the last with code !c!."));
    let first = note("Saihai failed its test twice, with code !errorlevel!. Looking again in five minutes.");
    format!("/d /v:on /s /c \"if not exist \"{x}\" ({missing}) else ((\"{x}\" --selftest || \"{x}\" --selftest) && ((if exist \"{m}\" del \"{m}\") & (if exist \"{r}\" del \"{r}\")) || (if exist \"{m}\" ({twice}) else ({first} & type nul>\"{m}\")))\"")
}
/// Adds a line to the log, kept short. Only as administrator: the folder is Program Files.
fn log(exe: &Path, s: &str) {
    use std::io::Write;
    let Some(dir) = exe.parent() else { return };
    let f = dir.join(LOG);
    if std::fs::metadata(&f).is_ok_and(|m| m.len() > 32 << 10) {
        let old = std::fs::read_to_string(&f).unwrap_or_default();
        let _ = std::fs::write(&f, old.lines().rev().take(100).collect::<Vec<_>>().into_iter().rev().map(|l| format!("{l}\r\n")).collect::<String>());
    }
    let t = crate::sys::now();
    let _ = std::fs::OpenOptions::new().create(true).append(true).open(&f).and_then(|mut o| write!(o, "{} - {s}\r\n", crate::sys::stamp(t)));
}
/// When and why the safety check last gave Task Manager its place back, if that is the last thing that happened.
pub fn given_back() -> Option<(String, String)> { given_back_in(&std::fs::read_to_string(installed()?.with_file_name(LOG)).ok()?) }
fn given_back_in(log: &str) -> Option<(String, String)> {
    // A try that failed changed nothing while it was off, so it does not hide why it is.
    let (when, what) = log.lines().rev().filter_map(|l| l.split_once(" - ")).find(|(_, w)| !w.starts_with(TRIED))?;
    let why = what.strip_prefix(GAVE)?;
    // cmd writes the time with hundredths: 5:30:01.23
    let when = when.split_whitespace().collect::<Vec<_>>().join(" ");
    let when = when.rsplit_once('.').filter(|(_, f)| f.len() == 2 && f.bytes().all(|b| b.is_ascii_digit())).map_or(when.as_str(), |(w, _)| w);
    Some((when.to_string(), why.trim().to_string()))
}
const TRIED: &str = "Could not take Windows' Task Manager's place: ";
/// What the log says about a try to turn the switch on that failed. `n` is the only thing not written here: Windows'
/// own error number, or the code the check ended with. `was`: the switch was on before, and `off`: it is off now.
fn tried(code: u32, n: Option<u32>, was: bool, off: bool) -> String {
    let why = match (code, n) {
        (TAKEN, _) => "another program already has it.".into(),
        (COPY, _) => "Saihai could not be copied to Program Files.".into(),
        (BLOCKED, _) => "the copy in Program Files did not run.".into(),
        (LOST, _) => "the copy in Program Files was lost.".into(),
        (GUARD, _) => "the safety check could not be set up.".into(),
        (WRITE, Some(n)) => format!("Windows or an antivirus refused the change, error {n}."),
        (REDIRECT, Some(n)) => format!("Windows did not open Saihai there, code {n}."),
        (REDIRECT, None) => "Windows did not open Saihai there, or it did not answer.".to_string(),
        (BACK, _) => "the way back to Task Manager did not work.".into(),
        _ => format!("code {code}."),
    };
    let then = match (was, off) { (true, true) => " It was on before and is off now.", (true, false) => " It was on before and still is.", (false, true) => "", (false, false) => " It could not be undone." };
    format!("{TRIED}{why}{then}")
}
/// Whether Task Manager's place is ours, also with another build.
pub fn ours() -> bool { matches!(state(), State::On | State::Older) }
/// Notes a try that ended before `take`. Not where Saihai never was: the log would be all there is in the folder.
pub fn note_tried(exe: &Path, code: u32, was: bool) { if code == LOST || exe.is_file() { log(exe, &tried(code, None, was, !ours())); } }
fn task(exe: &str) -> String {
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;");
    format!("<?xml version=\"1.0\" encoding=\"UTF-16\"?>\n<Task version=\"1.2\" xmlns=\"http://schemas.microsoft.com/windows/2004/02/mit/task\">\
<RegistrationInfo><Description>Gives Ctrl+Shift+Esc back to Windows' Task Manager if Saihai is missing or broken.</Description></RegistrationInfo>\
<Triggers><TimeTrigger><Repetition><Interval>PT5M</Interval></Repetition><StartBoundary>2020-01-01T00:00:00</StartBoundary><Enabled>true</Enabled></TimeTrigger><LogonTrigger><Enabled>true</Enabled><Delay>PT30S</Delay></LogonTrigger></Triggers>\
<Principals><Principal id=\"Author\"><UserId>S-1-5-18</UserId><RunLevel>HighestAvailable</RunLevel></Principal></Principals>\
<Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><ExecutionTimeLimit>PT5M</ExecutionTimeLimit></Settings>\
<Actions Context=\"Author\"><Exec><Command>{}</Command><Arguments>{}</Arguments></Exec></Actions></Task>", esc(&system().join("cmd.exe").to_string_lossy()), esc(&safety(Path::new(exe), KEY_TEXT, TASK)))
}

// ---- turning it on and off, as administrator ----

pub const DONE: u32 = 0;
pub const TAKEN: u32 = 2;
pub const COPY: u32 = 3;
const GUARD: u32 = 4;
const REDIRECT: u32 = 6;
const BACK: u32 = 7;
pub const BLOCKED: u32 = 8;
pub const LOST: u32 = 9;
/// Saihai has the place although it should not: giving it back was refused.
pub const STUCK: u32 = 11;
/// Windows could not say who has the place, so nothing was changed.
pub const UNSURE: u32 = 12;
// Windows refused to write or remove the value. Not 5, which is Windows' own "access denied".
pub const WRITE: u32 = 13;
/// Windows refused to write the value with "access denied" (its error 5): nothing changed.
pub const DENIED: u32 = 14;
/// As `WRITE` and `DENIED`, where Saihai had the place from before: it is given back.
pub const WRITE_FREED: u32 = 15;
pub const DENIED_FREED: u32 = 16;
/// Where Saihai had the place from before and Windows refused to free it too: it keeps the place, as before.
pub const HELD: u32 = 17;
/// Windows' own error number for "access denied".
const ACCESS_DENIED: u32 = 5;
/// What to tell the person, for each way `apply` can end.
pub fn explain(code: Option<u32>, on: bool) -> &'static str {
    match code {
        Some(DONE) if on => key("Done. Ctrl+Shift+Esc now opens Saihai."),
        Some(DONE) => key("Done. Ctrl+Shift+Esc opens Windows' Task Manager again."),
        None => key("Nothing changed: Windows did not get an administrator's OK."),
        Some(TAKEN) => key("Nothing changed: another program already replaces Task Manager."),
        Some(COPY) => key("Nothing changed: Saihai could not be copied to Program Files."),
        Some(BLOCKED) => key("Nothing changed: the copy in Program Files did not run. An antivirus may have stopped it."),
        Some(LOST) => key("Saihai's copy in Program Files was lost. Windows' Task Manager gets its place back."),
        Some(GUARD) => key("Nothing changed: the safety check could not be set up."),
        Some(WRITE) if !on => key("Nothing changed, also not the safety check: Windows or an antivirus refused the change."),
        Some(UNSURE) => key("Nothing changed: Windows couldn't check just now. Try again."),
        Some(STUCK) => key("Saihai still has Task Manager's place: Windows or an antivirus refused to give it back."),
        Some(WRITE) => key("Nothing changed: Windows refused the change. Security software is the usual reason. Windows' Task Manager still opens with Ctrl+Shift+Esc. Try again after a restart."),
        Some(DENIED) => key("Nothing changed: Windows refused the change (access denied, error 5). Security software is the usual reason. Windows' Task Manager still opens with Ctrl+Shift+Esc. Try again after a restart."),
        Some(WRITE_FREED) => key("Undone: Windows refused the change, so Windows' Task Manager has its place back. Security software is the usual reason. Try again after a restart."),
        Some(HELD) => key("Nothing changed: Windows refused the change, so Saihai keeps Task Manager's place as before. Security software is the usual reason. Try again after a restart."),
        Some(DENIED_FREED) => key("Undone: Windows refused the change (access denied, error 5), so Windows' Task Manager has its place back. Security software is the usual reason. Try again after a restart."),
        Some(REDIRECT) => key("Undone: Windows did not open Saihai in Task Manager's place."),
        Some(BACK) => key("Undone: the way back to Windows' Task Manager did not work."),
        Some(_) => key("Something went wrong. Check the switch to see which task manager is in place."),
    }
}

/// Frees Task Manager's place. What counts is what is there afterwards, not Windows' answer: a change may be refused
/// although there was nothing to free, or be put back at once. If it is not free: Windows' error number, 0 if it named none.
fn release() -> Result<(), u32> { release_in(HKEY_LOCAL_MACHINE, KEY) }
fn release_in(root: HKEY, key: PCWSTR) -> Result<(), u32> {
    unsafe {
        let e = RegDeleteKeyValueW(root, key, w!("Debugger"));
        // Leave no empty key behind, but keep one that holds anything else.
        let (mut k, mut subs, mut vals) = (null_mut(), 1, 1);
        if RegOpenKeyExW(root, key, 0, KEY_READ, &mut k) == 0 {
            RegQueryInfoKeyW(k, null_mut(), null_mut(), null(), &mut subs, null_mut(), null_mut(), &mut vals, null_mut(), null_mut(), null_mut(), null_mut());
            RegCloseKey(k);
            if subs == 0 && vals == 0 { RegDeleteKeyW(root, key); }
        }
        match RegGetValueW(root, key, w!("Debugger"), RRF_RT_ANY, null_mut(), null_mut(), null_mut()) {
            ERROR_FILE_NOT_FOUND => Ok(()),
            left => Err(if e != 0 { e } else { left }),
        }
    }
}
/// Frees the place and then removes the safety check. While the place is still ours the check stays: it is what gives
/// Task Manager its place back if Saihai goes missing or breaks.
fn give_back() -> Result<(), u32> { release()?; unguard(); Ok(()) }
fn kept(e: u32) -> String {
    let why = if e == 0 { "something put Saihai back at once.".into() } else { format!("Windows or an antivirus refused the change, error {e}.") };
    format!("{KEPT}{why} The safety check stays.")
}
fn schtasks(args: &str) -> bool { run(&format!("\"{}\" {args}", system().join("schtasks.exe").display()), 30) == Some(0) }

fn unguard() { schtasks(&format!("/delete /tn \"{TASK}\" /f")); }

/// A scanner may hold a new file for a moment, so a refused change gets five seconds.
fn patient(mut f: impl FnMut() -> std::io::Result<()>) -> bool {
    for _ in 0..20 { if f().is_ok() { return true; } std::thread::sleep(Duration::from_millis(250)); }
    false
}
/// Puts this build in Program Files, which only an administrator can change, and proves that it is good there.
/// It only ever runs under its final name, the one a person can allow in their antivirus.
/// If it does not run, the copy that was there before comes back.
fn copy(me: &Path, to: &Path, runs: impl Fn(&Path) -> bool) -> u32 {
    if same(me, to) { return DONE; }
    let (new, old) = (to.with_file_name("saihai.new.exe"), to.with_file_name(format!("saihai.old{}.exe", std::process::id())));
    if to.parent().is_none_or(|d| std::fs::create_dir_all(d).is_err()) || !patient(|| std::fs::copy(me, &new).map(|_| ())) { return COPY; }
    // A running copy cannot be overwritten, but it can be renamed; Windows removes it at the next restart.
    let had = to.exists();
    let moved = !had || patient(|| std::fs::rename(to, &old));
    let placed = moved && patient(|| std::fs::rename(&new, to));
    if placed && runs(to) {
        if had && std::fs::remove_file(&old).is_err() { unsafe { MoveFileExW(wide(&old.to_string_lossy()).as_ptr(), null(), MOVEFILE_DELAY_UNTIL_REBOOT); } }
        return DONE;
    }
    let cleared = !placed || !to.exists() || patient(|| std::fs::rename(to, &new));
    let back = cleared && (!had || !moved || patient(|| std::fs::rename(&old, to)));
    let _ = std::fs::remove_file(&new);
    if !back && had { let _ = release(); return LOST; } // the safety check stays, and sees the missing file
    if placed { BLOCKED } else { COPY }
}

/// Turns the switch. The registry value goes in last, after everything it relies on, and comes out again if either check fails.
pub fn apply(on: bool) -> u32 { apply_to(state(), on) }
fn apply_to(now: State, on: bool) -> u32 {
    // Not knowing whose the place is, the safety check and the value both stay as they are.
    if now == State::Unknown { return UNSURE; }
    // Another program's value is deleted by the safety check without asking whose it is, so the check goes.
    if matches!(now, State::Other(_)) {
        if !on { unguard(); } else if let Some(exe) = installed() { note_tried(&exe, TAKEN, false); }
        return TAKEN;
    }
    if !on {
        let freed = give_back();
        // The log comes last, when Task Manager already has its place back.
        if let Some(exe) = installed() { match freed { Ok(()) if now != State::Off => log(&exe, "Turned off."), Ok(()) => {} Err(e) => log(&exe, &kept(e)) } }
        return if freed.is_ok() { DONE } else { WRITE };
    }
    let Some(exe) = installed() else { return COPY };
    let Some(me) = me() else { return COPY };
    let done = copy_here(&me, &exe);
    if done != DONE { note_tried(&exe, done, now != State::Off); done } else { take(&exe) }
}
pub fn copy_here(me: &Path, exe: &Path) -> u32 { let now = state(); copy(me, exe, |p| proven(&now, me, p, |p| run(&format!("\"{}\" {PROVE}", p.display()), 30) == Some(YES))) }
/// Whether the copy is good. While Saihai may have Task Manager's place, it has to run: an antivirus that lets the file lie there
/// but not start would leave the person with neither at Ctrl+Shift+Esc. Otherwise the same bytes are enough, and nothing
/// starts unseen in the middle of a setup, which an antivirus may take for something bad.
fn proven(now: &State, me: &Path, copy: &Path, runs: impl Fn(&Path) -> bool) -> bool {
    match now {
        State::Off | State::Other(_) => {
            // An antivirus may hold a new file for a moment. One that is gone or different stays so.
            let mut good = false;
            patient(|| { good = match std::fs::read(copy) { Ok(b) => b == std::fs::read(me)?, Err(e) if e.kind() == std::io::ErrorKind::NotFound => false, Err(e) => return Err(e) }; Ok(()) }) && good
        }
        State::On | State::Older | State::Unknown => runs(copy),
    }
}
/// Gives the installed copy Task Manager's place.
pub fn take(exe: &Path) -> u32 {
    let was = ours();
    let failed = |code, n| { log(exe, &tried(code, n, was, !ours())); code };
    let (exe, xml) = (exe.to_string_lossy().to_string(), exe.with_file_name("task.xml"));
    let bytes: Vec<u8> = [0xFEFFu16].into_iter().chain(task(&exe).encode_utf16()).flat_map(|c| c.to_le_bytes()).collect();
    let made = std::fs::write(&xml, bytes).is_ok() && schtasks(&format!("/create /tn \"{TASK}\" /xml \"{}\" /f", xml.display()));
    let _ = std::fs::remove_file(&xml);
    if !made { return failed(GUARD, None); }
    // The log comes last, when Task Manager already has its place back.
    let undo = |code, n| { let freed = give_back(); failed(code, n); if freed.is_ok() { code } else { STUCK } };
    let v = wide(&value(Path::new(&exe)));
    let e = unsafe { RegSetKeyValueW(HKEY_LOCAL_MACHINE, KEY, w!("Debugger"), REG_SZ, v.as_ptr() as *const _, (v.len() * 2) as u32) };
    if e != 0 { let freed = give_back(); failed(WRITE, Some(e)); return refused(e, was, freed.is_ok()); }
    let said = run(&format!("\"{}\" {PROVE}", system().join("Taskmgr.exe").display()), 30);
    if said != Some(YES) { return undo(REDIRECT, said); }
    if !task_manager(true) { return undo(BACK, None); }
    let exe = Path::new(&exe);
    let _ = std::fs::remove_file(exe.with_file_name(FAILED));
    let _ = std::fs::remove_file(exe.with_file_name(REFUSED));
    log(exe, "Took Windows' Task Manager's place.");
    DONE
}

/// How a refused write ends. `was`: Saihai had the place before, and `freed`: Task Manager has it now.
fn refused(e: u32, was: bool, freed: bool) -> u32 {
    let denied = e == ACCESS_DENIED;
    match (was, freed) {
        (false, true) => if denied { DENIED } else { WRITE },
        (true, true) => if denied { DENIED_FREED } else { WRITE_FREED },
        // Giving it back was refused too: the value from before is still there, and the safety check with it.
        (true, false) => HELD,
        (false, false) => STUCK,
    }
}

/// Starts this program again with an administrator prompt. Blocks until the person has answered it.
pub fn as_admin(args: &str, wait: bool) -> Option<u32> {
    let exe = wide(&me()?.to_string_lossy());
    let args = wide(args);
    unsafe {
        let mut s: SHELLEXECUTEINFOW = std::mem::zeroed();
        (s.cbSize, s.fMask, s.lpVerb, s.lpFile, s.lpParameters, s.nShow) = (size_of::<SHELLEXECUTEINFOW>() as u32, SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC, w!("runas"), exe.as_ptr(), args.as_ptr(), SW_SHOWNORMAL);
        if ShellExecuteExW(&mut s) == 0 || s.hProcess.is_null() { return None; }
        let h = Handle(s.hProcess);
        if !wait { return Some(0); }
        let mut c = 0;
        WaitForSingleObject(h.0, INFINITE);
        (GetExitCodeProcess(h.0, &mut c) != 0).then_some(c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_real_task_manager_can_always_be_started() { assert!(task_manager(true)); }

    #[test]
    fn the_note_counts_once() {
        assert!(leave_note());
        assert!(take_note());
        assert!(!take_note(), "a second start in a row is an ordinary one");
    }

    /// Windows gives administrator rights to anything that starts Task Manager, so its arguments must not reach our own.
    #[test]
    fn a_start_as_task_manager_obeys_nothing_else() {
        let left = |a: &str| { let mut v: Vec<String> = a.split(' ').map(String::from).collect(); (instead(&mut v), v[1..].join(" ")) };
        for first in ["--instead", "C:\\Windows\\System32\\Taskmgr.exe", "taskmgr.exe"] {
            for bad in ["--shot C:\\x", "--replace off", "--startup off 00", "--service stop 00", "--install 0 1 1", "--remove 0", "--uninstall --quiet", "--setup", "--original", "--bench", "--again", "--history", "--network", "--settings", "--locks C:\\x", "--locking C:\\x", "--selftest", "/4"] {
                assert_eq!(left(&format!("saihai.exe {first} {bad}")), (true, String::new()));
            }
        }
        assert_eq!(left("saihai.exe --instead --service --saihai-check"), (true, PROVE.into()));
        assert_eq!(left("saihai.exe --instead taskmgr.exe /7 /Startup"), (true, "/Startup".into()));
        assert_eq!(left("saihai.exe --replace off"), (false, "--replace off".into()));
    }
    #[test]
    fn holds_only_the_file_that_runs() {
        let exe = std::env::current_exe().unwrap();
        let (p, h) = hold(&exe).expect("it is running");
        assert!(same(&p, &exe), "{p:?}");
        assert!(std::fs::rename(&exe, exe.with_extension("moved")).is_err(), "held");
        assert!(std::fs::read(&p).is_ok(), "but it can be copied");
        drop(h);
        assert!(hold(&system().join("PING.EXE")).is_none(), "another file");
    }
    #[test]
    fn files_can_be_written_without_rights() {
        let f = std::env::temp_dir().join(format!("saihai low {}", std::process::id()));
        assert!(lower(|| std::fs::write(&f, "x").and_then(|_| std::fs::write(&f, "yy"))).unwrap().is_ok());
        assert_eq!(std::fs::read(&f).unwrap(), b"yy");
        std::fs::remove_file(f).unwrap();
    }

    /// With plain files; nothing is started.
    #[test]
    fn a_copy_that_does_not_run_gives_way_to_the_old_one() {
        let dir = std::env::temp_dir().join(format!("saihai copy {}", std::process::id()));
        let (me, to) = (dir.join("build.txt"), dir.join("in").join("saihai.exe"));
        std::fs::create_dir_all(&dir).unwrap();
        let is = |s: &str| std::fs::read_to_string(&to).ok().as_deref() == Some(s);
        let alone = || std::fs::read_dir(dir.join("in")).unwrap().count();
        std::fs::write(&me, "one").unwrap();
        assert_eq!(copy(&me, &to, |_| false), BLOCKED);
        assert_eq!(alone(), 0, "nothing left behind");
        assert_eq!(copy(&me, &to, |p| p == to), DONE);
        assert!(is("one"));
        std::fs::write(&me, "two").unwrap();
        assert_eq!(copy(&me, &to, |_| false), BLOCKED);
        assert!(is("one") && alone() == 1, "the old copy is back");
        assert_eq!(copy(&me, &to, |p| { let _ = std::fs::remove_file(p); false }), BLOCKED);
        assert!(is("one") && alone() == 1, "also when the new one was taken away");
        assert_eq!(copy(&me, &to, |_| true), DONE);
        assert!(is("two") && alone() == 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// With plain files; nothing is started.
    #[test]
    fn a_new_copy_has_to_run_only_where_task_manager_was() {
        let dir = std::env::temp_dir().join(format!("saihai proof {}", std::process::id()));
        let (me, to) = (dir.join("build.txt"), dir.join("saihai.exe"));
        std::fs::create_dir_all(&dir).unwrap();
        let is = |s: &str| std::fs::read_to_string(&to).ok().as_deref() == Some(s);
        let starts = std::cell::Cell::new(0);
        // An antivirus lets the file lie there, but not run.
        let blocked = |_: &Path| { starts.set(starts.get() + 1); false };
        for now in [State::On, State::Older, State::Unknown] {
            std::fs::write(&me, "new").unwrap();
            std::fs::write(&to, "old").unwrap();
            starts.set(0);
            assert_eq!(copy(&me, &to, |p| proven(&now, &me, p, blocked)), BLOCKED, "{now:?}");
            assert!(is("old") && starts.get() == 1, "{now:?}: the old one, which runs, is back");
            assert_eq!(copy(&me, &to, |p| proven(&now, &me, p, |_| true)), DONE);
            assert!(is("new"));
        }
        for now in [State::Off, State::Other("x".into())] {
            std::fs::write(&to, "old").unwrap();
            starts.set(0);
            assert_eq!(copy(&me, &to, |p| proven(&now, &me, p, blocked)), DONE, "{now:?}");
            assert!(is("new") && starts.get() == 0, "{now:?}: nothing is started");
            // Changed or taken away between copying and looking.
            std::fs::write(&to, "old").unwrap();
            assert_eq!(copy(&me, &to, |p| { std::fs::write(p, "half").unwrap(); proven(&now, &me, p, blocked) }), BLOCKED);
            assert!(is("old"));
            assert_eq!(copy(&me, &to, |p| { std::fs::remove_file(p).unwrap(); proven(&now, &me, p, blocked) }), BLOCKED);
            assert!(is("old") && starts.get() == 0);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The safety check, aimed at a harmless key, with a stand-in that fails or passes as told. Set SAIHAI_EXE to a
    /// built saihai.exe to test the real one too.
    #[test]
    fn the_safety_check_gives_the_place_back_only_when_saihai_is_really_broken() {
        let key = format!("Software\\SaihaiSafetyTest{}", std::process::id()); // not the setup test's key, which it deletes
        let k = wide(&key);
        let dir = std::env::temp_dir().join(format!("saihai safety {}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let set = || unsafe { let v = wide("x"); assert_eq!(RegSetKeyValueW(HKEY_CURRENT_USER, k.as_ptr(), w!("Debugger"), REG_SZ, v.as_ptr() as *const _, 4), 0); };
        let held = || unsafe { RegGetValueW(HKEY_CURRENT_USER, k.as_ptr(), w!("Debugger"), RRF_RT_REG_SZ, null_mut(), null_mut(), null_mut()) == 0 };
        let check = |exe: &Path| { run(&format!("\"{}\" {}", system().join("cmd.exe").display(), safety(exe, &format!("HKCU\\{key}"), "Saihai test, no such task")), 90); held() };
        let log = || std::fs::read_to_string(dir.join(LOG)).unwrap_or_default();
        let marked = || dir.join(FAILED).exists();

        // A stand-in that answers with the code in code.txt.
        let exe = dir.join("saihai.cmd");
        std::fs::write(&exe, "@set /p c=<\"%~dp0code.txt\"\r\n@exit /b %c%\r\n").unwrap();
        let answer = |c: u32| std::fs::write(dir.join("code.txt"), c.to_string()).unwrap();
        set();
        answer(0);
        assert!(check(&exe), "working: nothing happens");
        assert!(!marked() && log().is_empty(), "{}", log());
        answer(3);
        assert!(check(&exe), "one failed check is not enough, after a start or waking from sleep");
        assert!(marked() && log().contains("code 3. Looking again in five minutes."), "{}", log());
        answer(0);
        assert!(check(&exe) && !marked(), "passing again forgets it");
        answer(1);
        assert!(check(&exe) && marked());
        assert!(!check(&exe), "failing on the next check too gives the place back");
        assert!(!marked());
        let (when, why) = given_back_in(&log()).expect("and says so");
        assert!(!when.is_empty() && why.contains("two checks five minutes apart, the last with code 1."), "{when} {why}");

        set();
        assert!(!check(&dir.join("gone.exe")), "a missing file gives the place back at once");
        assert_eq!(given_back_in(&log()).unwrap().1, "Saihai's file was missing.");

        set();
        let bad = dir.join("damaged.exe");
        std::fs::write(&bad, b"MZ this is not a program").unwrap();
        assert!(check(&bad) && !check(&bad), "a damaged file, on the second check");

        // Refused: the place is still taken, so the marks stay for the next check, and the log says it once.
        set();
        refuse(HKEY_CURRENT_USER, k.as_ptr(), true);
        let gave = || log().matches(GAVE).count();
        let (before, gone) = (gave(), dir.join("gone.exe"));
        assert!(check(&gone) && check(&gone), "still taken");
        assert_eq!((gave(), log().matches(KEPT).count()), (before, 1), "{}", log());
        answer(1);
        assert!(check(&exe) && check(&exe) && check(&exe) && marked(), "a broken one too");
        assert_eq!((gave(), log().matches(KEPT).count()), (before, 1), "{}", log());
        refuse(HKEY_CURRENT_USER, k.as_ptr(), false);
        assert!(!check(&exe) && !marked() && !dir.join(REFUSED).exists(), "given back as soon as it is allowed");
        assert_eq!(given_back_in(&log()).unwrap().1, "Saihai failed its test on two checks five minutes apart, the last with code 1.");
        if let Ok(good) = std::env::var("SAIHAI_EXE") {
            let real = dir.join("saihai.exe");
            std::fs::copy(good, &real).unwrap();
            set();
            assert!(check(&real) && check(&real) && !marked(), "the real one passes");
        }
        unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, k.as_ptr()); }
        std::fs::remove_dir_all(&dir).unwrap();
    }
    /// Refused the change and the read too: reg's answer 1 then says nothing, so the check stays. A key that is
    /// not there at all is a free place.
    #[test]
    fn a_refused_read_is_not_a_free_place() {
        let key = format!("Software\\SaihaiReadTest{}", std::process::id());
        let k = wide(&key);
        let dir = std::env::temp_dir().join(format!("saihai read {}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let set = || unsafe { let v = wide("x"); assert_eq!(RegSetKeyValueW(HKEY_CURRENT_USER, k.as_ptr(), w!("Debugger"), REG_SZ, v.as_ptr() as *const _, 4), 0); };
        let held = || unsafe { RegGetValueW(HKEY_CURRENT_USER, k.as_ptr(), w!("Debugger"), RRF_RT_REG_SZ, null_mut(), null_mut(), null_mut()) == 0 };
        let gone = dir.join("gone.exe");
        let check = || run(&format!("\"{}\" {}", system().join("cmd.exe").display(), safety(&gone, &format!("HKCU\\{key}"), "Saihai test, no such task")), 90);
        let log = || std::fs::read_to_string(dir.join(LOG)).unwrap_or_default();

        set();
        deny(HKEY_CURRENT_USER, k.as_ptr(), 0xB); // no reading, no changing, no listing
        check();
        check();
        deny(HKEY_CURRENT_USER, k.as_ptr(), 0);
        assert!(held(), "still taken");
        assert_eq!((log().matches(GAVE).count(), log().matches(KEPT).count()), (0, 1), "{}", log());
        assert!(dir.join(REFUSED).exists());

        unsafe { assert_eq!(RegDeleteKeyW(HKEY_CURRENT_USER, k.as_ptr()), 0); }
        check();
        assert_eq!(given_back_in(&log()).map(|g| g.1).as_deref(), Some("Saihai's file was missing."), "{}", log());
        assert!(!dir.join(REFUSED).exists());

        set();
        check();
        assert!(!held(), "and an ordinary one, of course");
        unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, k.as_ptr()); }
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn the_check_reads_the_key_before_it_believes_the_value_gone() {
        let c = safety(Path::new("C:\\Program Files\\Saihai\\saihai.exe"), KEY_TEXT, TASK);
        let reg = format!("\"{}\\reg.exe\" query ", system().display());
        let ifeo = "HKLM\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Image File Execution Options";
        for part in [format!("{reg}\"{KEY_TEXT}\" >nul 2>nul && set g=1"), format!("{reg}\"{ifeo}\" /ve"), format!("{reg}\"{ifeo}\" /k /f \"taskmgr.exe\" /e")] {
            assert!(c.contains(&part), "{part}\n{c}");
        }
        assert_eq!(c.matches("if defined g (").count(), 2, "both ways of giving it back ask");
    }

    #[test]
    fn who_has_the_place() {
        let exe = PathBuf::from("C:\\Program Files\\Saihai\\saihai.exe");
        let ours = value(&exe);
        let j = |d: Read, e: Option<&PathBuf>| judge(d, e.cloned(), |_| true);
        assert_eq!(j(Read::Absent, Some(&exe)), State::Off);
        assert_eq!(j(Read::Absent, None), State::Off, "nobody has it, wherever Saihai is");
        assert_eq!(j(Read::Got("  ".into()), Some(&exe)), State::Off);
        assert_eq!(j(Read::Got(ours.clone()), Some(&exe)), State::On);
        assert_eq!(judge(Read::Got(ours.clone()), Some(exe.clone()), |_| false), State::Older);
        assert_eq!(j(Read::Got(format!("\"{}\"", exe.display())), Some(&exe)), State::Older, "as before 1.0");
        assert_eq!(j(Read::Got(ours.clone()), None), State::Unknown, "no install folder: no telling whether it is ours");
        assert_eq!(j(Read::Failed, Some(&exe)), State::Unknown);
        assert_eq!(j(Read::Got("C:\\Tools\\other.exe".into()), Some(&exe)), State::Other("C:\\Tools\\other.exe".into()));
        assert_eq!(j(Read::Foreign, Some(&exe)), State::Other(String::new()), "too long to be ours");
        assert_eq!(j(Read::Foreign, None), State::Other(String::new()));
    }
    #[test]
    fn a_value_too_long_or_odd_is_not_ours_and_not_nothing() {
        let k = wide(&format!("Software\\SaihaiValueTest{}", std::process::id()));
        let (root, kp) = (HKEY_CURRENT_USER, k.as_ptr());
        assert_eq!(get_in(root, kp, w!("Debugger")), Read::Absent, "no key");
        let put = |s: &str| unsafe { let v = wide(s); assert_eq!(RegSetKeyValueW(root, kp, w!("Debugger"), REG_SZ, v.as_ptr() as *const _, (v.len() * 2) as u32), 0) };
        put("C:\\Tools\\other.exe");
        assert_eq!(get_in(root, kp, w!("Debugger")), Read::Got("C:\\Tools\\other.exe".into()));
        assert_eq!(get_in(root, kp, w!("Nothing")), Read::Absent);
        put(&format!("C:\\Tools\\other.exe {}", "x".repeat(1500)));
        assert_eq!(get_in(root, kp, w!("Debugger")), Read::Foreign);
        let n = 7u32;
        unsafe { assert_eq!(RegSetKeyValueW(root, kp, w!("Debugger"), REG_DWORD, &n as *const _ as *const _, 4), 0) };
        assert_eq!(get_in(root, kp, w!("Debugger")), Read::Foreign);
        unsafe { assert_eq!(RegDeleteKeyW(root, kp), 0); }
    }
    /// Without administrator rights, so that nothing could change even if it tried.
    #[test]
    fn not_knowing_changes_nothing() {
        assert!(!elevated(), "run the tests without administrator rights");
        for on in [true, false] { assert_eq!(apply_to(State::Unknown, on), UNSURE); }
        assert_eq!(explain(Some(UNSURE), false), "Nothing changed: Windows couldn't check just now. Try again.");
    }

    #[test]
    fn a_refused_write_says_what_happened() {
        assert_eq!(refused(5, false, true), DENIED);
        assert_eq!(refused(5, false, false), STUCK);
        assert_eq!(refused(1018, false, true), WRITE);
        // Saihai had the place from an older build: it is given back, and that is what it says.
        assert_eq!(refused(5, true, true), DENIED_FREED);
        assert_eq!(refused(1018, true, true), WRITE_FREED);
        // Giving it back was refused too: the value from before is still there, so Saihai keeps the place.
        assert_eq!(refused(5, true, false), HELD);
        assert_eq!(refused(1018, true, false), HELD);
        assert!(!explain(Some(HELD), true).contains("Ctrl+Shift+Esc") && explain(Some(HELD), true).contains("keeps"));
        assert!(explain(Some(DENIED), true).contains("(access denied, error 5)") && explain(Some(DENIED), true).starts_with("Nothing changed"));
        assert!(explain(Some(DENIED_FREED), true).starts_with("Undone") && explain(Some(DENIED_FREED), true).contains("has its place back"));
        for c in [WRITE, WRITE_FREED] { assert!(!explain(Some(c), true).contains("error 5")); }
        for c in [DENIED, DENIED_FREED] { assert!(explain(Some(c), true).contains("Ctrl+Shift+Esc") || explain(Some(c), true).contains("its place back")); }
        // Saihai's own codes never read as one of Windows' error numbers in a log or a report, and stay below 20 for setup.
        let all = [DONE, TAKEN, COPY, GUARD, REDIRECT, BACK, BLOCKED, LOST, STUCK, UNSURE, WRITE, DENIED, WRITE_FREED, DENIED_FREED, HELD];
        assert!(!all.contains(&ACCESS_DENIED) && all.iter().all(|&c| c < 20));
        assert!(all.iter().enumerate().all(|(i, a)| all[i + 1..].iter().all(|b| a != b)));
        // The log keeps Windows' number in a fixed sentence, whatever Settings says.
        assert_eq!(tried(WRITE, Some(5), true, true), "Could not take Windows' Task Manager's place: Windows or an antivirus refused the change, error 5. It was on before and is off now.");
    }

    /// Forbids changing the values of a harmless key, or allows it again.
    fn refuse(root: HKEY, key: PCWSTR, on: bool) { deny(root, key, if on { 0x2 } else { 0 }); }
    /// Denies everyone these rights to a harmless key, or with 0 allows them all again.
    fn deny(root: HKEY, key: PCWSTR, rights: u32) {
        #[link(name = "advapi32")]
        unsafe extern "system" { fn ConvertStringSecurityDescriptorToSecurityDescriptorW(s: PCWSTR, v: u32, out: *mut PSECURITY_DESCRIPTOR, n: *mut u32) -> i32; }
        let (mut k, mut sd) = (null_mut(), null_mut());
        unsafe {
            assert_eq!(RegOpenKeyExW(root, key, 0, WRITE_DAC, &mut k), 0);
            let sddl = wide(&if rights == 0 { "D:(A;;KA;;;WD)".into() } else { format!("D:(D;;{rights:#x};;;WD)(A;;KA;;;WD)") });
            assert!(ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl.as_ptr(), 1, &mut sd, null_mut()) != 0);
            assert_eq!(RegSetKeySecurity(k, DACL_SECURITY_INFORMATION, sd), 0);
            RegCloseKey(k);
            LocalFree(sd);
        }
    }
    /// The safety check is removed only after this says that the place is free.
    #[test]
    fn the_place_is_free_only_when_it_really_is() {
        let key = wide(&format!("Software\\SaihaiReleaseTest{}", std::process::id()));
        let (root, k) = (HKEY_CURRENT_USER, key.as_ptr());
        let set = |name: PCWSTR| unsafe { assert_eq!(RegSetKeyValueW(root, k, name, REG_SZ, w!("x") as *const _, 4), 0) };
        assert_eq!(release_in(root, k), Ok(()), "nothing there");
        set(w!("Debugger"));
        refuse(root, k, true);
        assert_eq!(release_in(root, k), Err(ERROR_ACCESS_DENIED));
        refuse(root, k, false);
        set(w!("Other"));
        assert_eq!(release_in(root, k), Ok(()));
        refuse(root, k, true);
        assert_eq!(release_in(root, k), Ok(()), "refused, but there was nothing to free");
        refuse(root, k, false);
        unsafe { assert_eq!(RegDeleteKeyW(root, k), 0, "a key that holds something else stays"); }
    }
    #[test]
    fn the_log_says_why_only_until_something_else_happened() {
        let cmd = "Fri 12/11/2026  5:30:01.23 - Gave Windows' Task Manager its place back: Saihai's file was missing.\r\n";
        assert_eq!(given_back_in(cmd), Some(("Fri 12/11/2026 5:30:01".into(), "Saihai's file was missing.".into())));
        assert_eq!(given_back_in(&format!("{cmd}2026-12-11 12:00 - Took Windows' Task Manager's place.\r\n")), None);
        assert_eq!(given_back_in("Fri 12/11/2026  5:25:01.23 - Saihai failed its test twice, with code 3. Looking again in five minutes.\r\n"), None);
        assert_eq!(given_back_in(""), None);
        let after = |s: String| format!("{cmd}2026-12-11 12:00 - {s}\r\n");
        assert!(given_back_in(&after(tried(WRITE, Some(5), false, true))).is_some(), "a try that failed does not hide why it is off");
        assert_eq!(given_back_in(&after("Turned off.".into())), None);
    }
    #[test]
    fn a_failed_try_says_why_and_what_is_true_now() {
        assert_eq!(tried(WRITE, Some(5), false, true), "Could not take Windows' Task Manager's place: Windows or an antivirus refused the change, error 5.");
        assert_eq!(tried(REDIRECT, None, true, true), "Could not take Windows' Task Manager's place: Windows did not open Saihai there, or it did not answer. It was on before and is off now.");
        assert!(tried(GUARD, None, true, false).ends_with("set up. It was on before and still is."));
        assert!(tried(BACK, None, false, false).ends_with("did not work. It could not be undone."));
        assert_eq!(kept(5), "Could not give Windows' Task Manager its place back: Windows or an antivirus refused the change, error 5. The safety check stays.");
        for c in [TAKEN, COPY, GUARD, REDIRECT, BACK, BLOCKED, LOST] { assert!(!tried(c, None, false, true).contains("code "), "{c} has words of its own"); }
    }
}
