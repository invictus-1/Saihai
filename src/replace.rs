//! Standing in for Task Manager, and the ways back to it.
//! Windows starts the program named in the registry value below whenever anything starts taskmgr.exe.
use crate::{info::Handle, wide};
use std::{
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    sync::atomic::{AtomicBool, Ordering::SeqCst},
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
        UI::{Shell::*, WindowsAndMessaging::SW_SHOWNORMAL},
    },
};

const KEY: PCWSTR = w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Image File Execution Options\\taskmgr.exe");
const KEY_TEXT: &str = "HKLM\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Image File Execution Options\\taskmgr.exe";
const TASK: &str = "Saihai safety check";
/// With this argument Saihai tests itself and answers `YES`, which Task Manager never would.
pub const PROVE: &str = "--saihai-check";
pub const YES: u32 = 77;

#[derive(Clone, PartialEq, Debug, Default)]
pub enum State { #[default] Off, On, /** On, but the installed copy is not this build. */ Older, /** Another program has Task Manager's place. */ Other(String) }

fn text(u: &[u16]) -> String { String::from_utf16_lossy(&u[..u.iter().position(|c| *c == 0).unwrap_or(u.len())]) }
fn read(key: PCWSTR, name: PCWSTR) -> Option<String> {
    let (mut b, mut n) = ([0u16; 1024], 2048);
    (unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, key, name, RRF_RT_REG_SZ, null_mut(), b.as_mut_ptr() as *mut _, &mut n) } == 0).then(|| text(&b))
}
// Both folders are asked of Windows, not of the environment, which any program of the user's can change.
pub fn system() -> PathBuf { let mut b = [0u16; 300]; unsafe { GetSystemDirectoryW(b.as_mut_ptr(), 300); } PathBuf::from(text(&b)) }
pub fn installed() -> Option<PathBuf> { Some(PathBuf::from(read(w!("SOFTWARE\\Microsoft\\Windows\\CurrentVersion"), w!("ProgramFilesDir"))?).join("Saihai").join("saihai.exe")) }

pub fn state() -> State {
    let Some(v) = read(KEY, w!("Debugger")).filter(|v| !v.trim().is_empty()) else { return State::Off };
    let Some(exe) = installed().filter(|e| v.trim_matches('"').eq_ignore_ascii_case(&e.to_string_lossy())) else { return State::Other(v) };
    let me = std::env::current_exe().unwrap_or_default();
    if same(&me, &exe) || std::fs::read(&exe).ok() == std::fs::read(&me).ok() { State::On } else { State::Older }
}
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

/// What the task runs every five minutes: if Saihai is missing, damaged or broken, twice in a row, Task Manager
/// gets its place back and the task removes itself. Nothing but Windows' own programs is needed for that.
/// An antivirus may take the file away at any moment, so a check at sign-in alone is not enough.
fn safety(exe: &str, key: &str, task: &str) -> String {
    let sys = system();
    format!("/d /s /c \"\"{exe}\" --selftest || \"{exe}\" --selftest || (\"{0}\\reg.exe\" delete \"{key}\" /v Debugger /f & \"{0}\\schtasks.exe\" /delete /tn \"{task}\" /f)\"", sys.display())
}
fn task(exe: &str) -> String {
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;");
    format!("<?xml version=\"1.0\" encoding=\"UTF-16\"?>\n<Task version=\"1.2\" xmlns=\"http://schemas.microsoft.com/windows/2004/02/mit/task\">\
<RegistrationInfo><Description>Gives Ctrl+Shift+Esc back to Windows' Task Manager if Saihai is missing or broken.</Description></RegistrationInfo>\
<Triggers><TimeTrigger><Repetition><Interval>PT5M</Interval></Repetition><StartBoundary>2020-01-01T00:00:00</StartBoundary><Enabled>true</Enabled></TimeTrigger><LogonTrigger><Enabled>true</Enabled><Delay>PT30S</Delay></LogonTrigger></Triggers>\
<Principals><Principal id=\"Author\"><UserId>S-1-5-18</UserId><RunLevel>HighestAvailable</RunLevel></Principal></Principals>\
<Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><ExecutionTimeLimit>PT5M</ExecutionTimeLimit></Settings>\
<Actions Context=\"Author\"><Exec><Command>{}</Command><Arguments>{}</Arguments></Exec></Actions></Task>", esc(&system().join("cmd.exe").to_string_lossy()), esc(&safety(exe, KEY_TEXT, TASK)))
}

// ---- turning it on and off, as administrator ----

pub const DONE: u32 = 0;
pub const TAKEN: u32 = 2;
pub const COPY: u32 = 3;
const GUARD: u32 = 4;
pub const WRITE: u32 = 5;
const REDIRECT: u32 = 6;
const BACK: u32 = 7;
pub const BLOCKED: u32 = 8;
pub const LOST: u32 = 9;
/// What to tell the person, for each way `apply` can end.
pub fn explain(code: Option<u32>, on: bool) -> &'static str {
    match code {
        Some(DONE) if on => "Done. Ctrl+Shift+Esc now opens Saihai.",
        Some(DONE) => "Done. Ctrl+Shift+Esc opens Windows' Task Manager again.",
        None => "Nothing changed: Windows did not get an administrator's OK.",
        Some(TAKEN) => "Nothing changed: another program already replaces Task Manager.",
        Some(COPY) => "Nothing changed: Saihai could not be copied to Program Files.",
        Some(BLOCKED) => "Nothing changed: the copy in Program Files did not run. An antivirus may have stopped it.",
        Some(LOST) => "Saihai's copy in Program Files was lost, so Windows' Task Manager has its place back.",
        Some(GUARD) => "Nothing changed: the safety check could not be set up.",
        Some(WRITE) => "Nothing changed: Windows or an antivirus refused the change.",
        Some(REDIRECT) => "Undone: Windows did not open Saihai in Task Manager's place.",
        Some(BACK) => "Undone: the way back to Windows' Task Manager did not work.",
        Some(_) => "Something went wrong. Check the switch to see which task manager is in place.",
    }
}

fn release() -> bool {
    unsafe {
        let e = RegDeleteKeyValueW(HKEY_LOCAL_MACHINE, KEY, w!("Debugger"));
        // Leave no empty key behind, but keep one that holds anything else.
        let (mut k, mut subs, mut vals) = (null_mut(), 1, 1);
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, KEY, 0, KEY_READ, &mut k) == 0 {
            RegQueryInfoKeyW(k, null_mut(), null_mut(), null(), &mut subs, null_mut(), null_mut(), &mut vals, null_mut(), null_mut(), null_mut(), null_mut());
            RegCloseKey(k);
            if subs == 0 && vals == 0 { RegDeleteKeyW(HKEY_LOCAL_MACHINE, KEY); }
        }
        e == 0 || e == ERROR_FILE_NOT_FOUND
    }
}
fn schtasks(args: &str) -> bool { run(&format!("\"{}\" {args}", system().join("schtasks.exe").display()), 30) == Some(0) }

/// A scanner may hold a new file for a moment, so a refused change gets five seconds.
fn patient(mut f: impl FnMut() -> std::io::Result<()>) -> bool {
    for _ in 0..20 { if f().is_ok() { return true; } std::thread::sleep(Duration::from_millis(250)); }
    false
}
/// Puts this build in Program Files, which only an administrator can change, and proves that it runs there.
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
    if !back && had { release(); return LOST; }
    if placed { BLOCKED } else { COPY }
}

/// Turns the switch. The registry value goes in last, after everything it relies on, and comes out again if either check fails.
pub fn apply(on: bool) -> u32 {
    let now = state();
    if matches!(now, State::Other(_)) { return TAKEN; }
    if !on { let ok = release(); schtasks(&format!("/delete /tn \"{TASK}\" /f")); return if ok { DONE } else { WRITE }; }
    let Some(exe) = installed() else { return COPY };
    let Ok(me) = std::env::current_exe() else { return COPY };
    let done = copy_here(&me, &exe);
    if done != DONE { done } else { take(&exe) }
}
pub fn copy_here(me: &Path, exe: &Path) -> u32 { copy(me, exe, |p| run(&format!("\"{}\" {PROVE}", p.display()), 30) == Some(YES)) }
/// Gives the installed copy Task Manager's place.
pub fn take(exe: &Path) -> u32 {
    let (exe, xml) = (exe.to_string_lossy().to_string(), exe.with_file_name("task.xml"));
    let bytes: Vec<u8> = [0xFEFFu16].into_iter().chain(task(&exe).encode_utf16()).flat_map(|c| c.to_le_bytes()).collect();
    let made = std::fs::write(&xml, bytes).is_ok() && schtasks(&format!("/create /tn \"{TASK}\" /xml \"{}\" /f", xml.display()));
    let _ = std::fs::remove_file(&xml);
    if !made { return GUARD; }
    let undo = |code| { release(); schtasks(&format!("/delete /tn \"{TASK}\" /f")); code };
    let v = wide(&format!("\"{exe}\""));
    if unsafe { RegSetKeyValueW(HKEY_LOCAL_MACHINE, KEY, w!("Debugger"), REG_SZ, v.as_ptr() as *const _, (v.len() * 2) as u32) } != 0 { return undo(WRITE); }
    if run(&format!("\"{}\" {PROVE}", system().join("Taskmgr.exe").display()), 30) != Some(YES) { return undo(REDIRECT); }
    if !task_manager(true) { return undo(BACK); }
    DONE
}

/// Starts this program again with an administrator prompt. Blocks until the person has answered it.
pub fn as_admin(args: &str, wait: bool) -> Option<u32> {
    let exe = wide(&std::env::current_exe().ok()?.to_string_lossy());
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

    /// The safety check, aimed at a harmless key. Set SAIHAI_EXE to a built saihai.exe to test the good case too.
    #[test]
    fn a_missing_or_damaged_saihai_gives_the_place_back() {
        let key = format!("Software\\SaihaiTest{}", std::process::id());
        let k = wide(&key);
        let survives = |exe: &str| unsafe {
            let v = wide("x");
            assert_eq!(RegSetKeyValueW(HKEY_CURRENT_USER, k.as_ptr(), w!("Debugger"), REG_SZ, v.as_ptr() as *const _, 4), 0);
            run(&format!("\"{}\" {}", system().join("cmd.exe").display(), safety(exe, &format!("HKCU\\{key}"), "Saihai test, no such task")), 60);
            RegGetValueW(HKEY_CURRENT_USER, k.as_ptr(), w!("Debugger"), RRF_RT_REG_SZ, null_mut(), null_mut(), null_mut()) == 0
        };
        let bad = std::env::temp_dir().join(format!("saihai test {}.exe", std::process::id()));
        assert!(!survives(&bad.to_string_lossy()), "missing");
        std::fs::write(&bad, b"MZ this is not a program").unwrap();
        assert!(!survives(&bad.to_string_lossy()), "damaged");
        let _ = std::fs::remove_file(&bad);
        if let Ok(good) = std::env::var("SAIHAI_EXE") { assert!(survives(&good), "working"); }
        unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, k.as_ptr()); }
    }
}
