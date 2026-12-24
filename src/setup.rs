// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! Installing and removing Saihai. Setup is Saihai itself: named "Saihai-Setup.exe" it opens the setup window,
//! and installing copies that same file to Program Files. Nothing is packed inside it or unpacked.
//! The window runs as the person; one administrator's start of the same file does the work and reports each step.
mod scene;
pub mod window;

use crate::{replace::{self, State}, wide, words::{key, tr}};
use std::{ffi::c_void, path::{Path, PathBuf}, ptr::{null, null_mut}};
use windows_sys::{
    core::GUID,
    Win32::{
        Foundation::HWND,
        Storage::FileSystem::*,
        System::{Com::*, Registry::*, SystemInformation::GetWindowsDirectoryW, Threading::Sleep},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Step number, from the administrator's start to the window.
pub const WM_STEP: u32 = WM_APP + 3;
pub const STEPS: usize = 4;
const ENTRY: &str = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Saihai";

const MENUS: [&str; 2] = ["SOFTWARE\\Classes\\*\\shell\\Saihai", "SOFTWARE\\Classes\\Directory\\shell\\Saihai"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode { Install, Remove }

/// Whether this start is setup's: asked for by name or by argument.
pub fn mode(args: &[String], exe: &Path) -> Option<Mode> {
    let has = |s: &str| args.iter().any(|a| a == s);
    let named = exe.file_stem().is_some_and(|s| s.to_string_lossy().to_lowercase().contains("setup"));
    if has("--uninstall") { Some(Mode::Remove) } else if has("--setup") || named { Some(Mode::Install) } else { None }
}

// ---- what is there already ----

fn folder(id: u32) -> Option<PathBuf> {
    let mut b = [0u16; 260];
    (unsafe { SHGetFolderPathW(null_mut(), id as i32, null_mut(), 0, b.as_mut_ptr()) } >= 0).then(|| PathBuf::from(text(&b)))
}
fn text(u: &[u16]) -> String { String::from_utf16_lossy(&u[..u.iter().position(|c| *c == 0).unwrap_or(u.len())]) }
/// For everyone on the PC, like the program itself.
fn links() -> [Option<PathBuf>; 2] { [CSIDL_COMMON_PROGRAMS, CSIDL_COMMON_DESKTOPDIRECTORY].map(|f| Some(folder(f)?.join("Saihai.lnk"))) }
pub fn on_desktop() -> bool { links()[1].as_ref().is_some_and(|l| l.exists()) }
pub fn is_installed() -> bool { replace::installed().is_some_and(|e| e.is_file()) }

// ---- the work, as administrator ----

pub const ENTRY_FAILED: u32 = 10;
/// Added to a code from `replace` when Saihai is installed but Task Manager's place could not be changed.
pub const PLACE: u32 = 100;
/// Removal stopped before it touched anything: a folder of Saihai's leads somewhere else or can't be read.
/// Apart from `replace`'s codes, which removal also ends with.
pub const FOLDER: u32 = 20;

fn step(h: HWND, n: usize) { if !h.is_null() { unsafe { PostMessageW(h, WM_STEP, n, 0); } } }
/// Asks an open Saihai to close, and waits a moment for it.
fn close_open() {
    unsafe {
        for i in 0..60 {
            let h = replace::open_window();
            if h.is_null() { return; }
            if i == 0 { PostMessageW(h, WM_CLOSE, crate::QUIT, 0); }
            Sleep(50);
        }
    }
}

/// `place`: whether Saihai should have Task Manager's place, or none to leave it as it is, as when the setup window
/// could not check whose it was.
pub fn install(h: HWND, place: Option<bool>, desktop: bool) -> u32 {
    let keep = place.is_none();
    let place = place == Some(true);
    let (Some(exe), Some(me)) = (replace::installed(), replace::me()) else { return replace::COPY };
    if !safe_location(&exe, true) { return replace::COPY; }
    step(h, 0);
    close_open();
    let was = replace::ours();
    let done = replace::copy_here(&me, &exe);
    if done != replace::DONE { if place || was { replace::note_tried(&exe, done, was); } return done; }
    step(h, 1);
    for (l, want) in links().into_iter().zip([true, desktop]) {
        let Some(l) = l else { continue };
        if want { link(&l, &exe); } else { let _ = std::fs::remove_file(l); }
    }
    step(h, 2);
    if !entry(HKEY_LOCAL_MACHINE, ENTRY, &exe) { return ENTRY_FAILED; }
    for k in MENUS { menu(HKEY_LOCAL_MACHINE, k, &exe); } // Saihai works without
    step(h, 3);
    let code = match replace::state() {
        _ if keep => replace::DONE,
        State::Other(_) => if place { replace::note_tried(&exe, replace::TAKEN, false); replace::TAKEN } else { replace::DONE },
        // Whoever has the place keeps it, and Saihai's safety check stays with it.
        State::Unknown => replace::DONE,
        _ if place => replace::take(&exe),
        State::Off => replace::DONE,
        _ => match replace::apply(false) { replace::WRITE => replace::STUCK, c => c },
    };
    if code != replace::DONE { return PLACE + code; }
    step(h, 4);
    0
}

/// Task Manager gets its place back before anything else goes. If that fails, nothing else is touched.
pub fn remove(h: HWND) -> u32 {
    // Nothing is touched yet: whoever has Task Manager's place keeps it.
    if !removal_settings_ok() { return FOLDER; }
    let Some(exe) = replace::installed() else { return FOLDER };
    if !safe_location(&exe, false) { return FOLDER; }
    step(h, 0);
    // Another program in Task Manager's place stays there.
    let c = replace::apply(false);
    if c != replace::DONE && c != replace::TAKEN { return c; }
    step(h, 1);
    close_open();
    for l in links().into_iter().flatten() { let _ = std::fs::remove_file(l); }
    for k in MENUS { unsafe { RegDeleteTreeW(HKEY_LOCAL_MACHINE, wide(k).as_ptr()); } }
    step(h, 2);
    if !exe.parent().is_some_and(|d| vacate(d, &windows().join("Temp"))) { return replace::COPY; }
    step(h, 3);
    unsafe { RegDeleteKeyW(HKEY_LOCAL_MACHINE, wide(ENTRY).as_ptr()); }
    step(h, 4);
    0
}
fn windows() -> PathBuf { let mut b = [0u16; 260]; unsafe { GetWindowsDirectoryW(b.as_mut_ptr(), 260); } PathBuf::from(text(&b)) }

// Only the installed program, its staging names and the files written by recovery.
fn reserved(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    if ["saihai.exe", "saihai.new.exe", "task.xml", replace::LOG, replace::FAILED, replace::REFUSED].contains(&name.as_str()) { return true; }
    name.strip_prefix("saihai.old").and_then(|s| s.strip_suffix(".exe"))
        .is_some_and(|s| s.parse::<u32>().is_ok_and(|n| n != 0 && n.to_string() == s))
}

fn plain(attrs: u32, directory: bool) -> bool {
    attrs & FILE_ATTRIBUTE_REPARSE_POINT == 0 && (attrs & FILE_ATTRIBUTE_DIRECTORY != 0) == directory
}

// Check before closing windows or changing shortcuts or registration. An unreadable
// folder isn't evidence that the installation has already gone.
fn safe_location(exe: &Path, installing: bool) -> bool {
    use std::os::windows::fs::MetadataExt;
    let Some(dir) = exe.parent().filter(|p| p.is_absolute()) else { return false };
    for p in dir.ancestors().skip(1) {
        if !std::fs::symlink_metadata(p).is_ok_and(|m| plain(m.file_attributes(), true)) { return false; }
    }
    match std::fs::symlink_metadata(dir) {
        Err(e) => return installing && e.kind() == std::io::ErrorKind::NotFound,
        Ok(m) if !plain(m.file_attributes(), true) => return false,
        _ => {}
    }
    let Ok(mut entries) = std::fs::read_dir(dir) else { return false };
    entries.all(|f| f.is_ok_and(|f| {
        !f.file_name().to_str().is_some_and(reserved) ||
            std::fs::symlink_metadata(f.path()).is_ok_and(|m| plain(m.file_attributes(), false))
    }))
}

#[test]
fn uninstall_keeps_similar_names_and_refuses_links() {
    for name in ["Saihai Notes.exe", "saihai.old.exe", "saihai.old0.exe", "saihai.old+7.exe",
                 "saihai.old07.exe", "saihai.old4294967296.exe", "Saihai-Setup.exe", "saihai.backup.exe", "saihai椿.exe"] {
        assert!(!reserved(name), "{name}");
    }
    for name in ["SAIHAI.EXE", "Saihai.old5.exe", "saihai.new.exe", replace::LOG] { assert!(reserved(name)); }
    assert!(!plain(FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT, true));
    assert!(!plain(FILE_ATTRIBUTE_REPARSE_POINT, false));
    assert!(!plain(FILE_ATTRIBUTE_DIRECTORY, false));
    assert!(plain(FILE_ATTRIBUTE_NORMAL, false));
    assert!(plain(FILE_ATTRIBUTE_DIRECTORY, true));
}

/// Removes our own files, and the folder if nothing else is in it. A file that is running, as this one may be,
/// cannot be deleted but can be moved: it goes to `aside`, where Windows removes it at the next restart.
fn vacate(dir: &Path, aside: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    if !safe_location(&dir.join("saihai.exe"), false) { return false; }
    let Ok(entries) = std::fs::read_dir(dir) else { return false };
    for f in entries {
        let Ok(f) = f else { return false };
        let name = f.file_name().to_string_lossy().to_ascii_lowercase();
        if !reserved(&name) { continue; }
        if !std::fs::symlink_metadata(f.path()).is_ok_and(|m| plain(m.file_attributes(), false)) { return false; }
        if std::fs::remove_file(f.path()).is_ok() { continue; }
        let to = aside.join(format!("saihai-{}-{name}.tmp", std::process::id()));
        // No replacement if the holding name already exists.
        use std::os::windows::ffi::OsStrExt;
        let from: Vec<_> = f.path().as_os_str().encode_wide().chain([0]).collect();
        let dest: Vec<_> = to.as_os_str().encode_wide().chain([0]).collect();
        unsafe {
            if MoveFileW(from.as_ptr(), dest.as_ptr()) != 0 {
                MoveFileExW(dest.as_ptr(), null(), MOVEFILE_DELAY_UNTIL_REBOOT);
            }
        }
    }
    let _ = std::fs::remove_dir(dir);
    matches!(dir.join("saihai.exe").try_exists(), Ok(false))
}

/// "What's locking this?" when a file or a folder is right-clicked.
fn menu(root: HKEY, key: &str, exe: &Path) -> bool {
    let put = |key: &str, name: &str, s: &str| { let v = wide(s); unsafe { RegSetKeyValueW(root, wide(key).as_ptr(), wide(name).as_ptr(), REG_SZ, v.as_ptr() as *const _, v.len() as u32 * 2) == 0 } };
    let x = exe.to_string_lossy();
    // For one thing at a time: with several chosen, Windows would start Saihai for each.
    put(key, "MUIVerb", tr("What's locking this?")) && put(key, "Icon", &format!("\"{x}\"")) && put(key, "MultiSelectModel", "Single") && put(&format!("{key}\\command"), "", &format!("\"{x}\" {} \"%1\"", crate::locks::ASK))
}

/// What Windows lists under Installed apps.
fn entry(root: HKEY, key: &str, exe: &Path) -> bool {
    let (k, x) = (wide(key), exe.to_string_lossy());
    let put = |name: &str, ty, b: &[u8]| unsafe { RegSetKeyValueW(root, k.as_ptr(), wide(name).as_ptr(), ty, b.as_ptr() as *const _, b.len() as u32) == 0 };
    let words = |name: &str, s: &str| put(name, REG_SZ, &wide(s).iter().flat_map(|c| c.to_le_bytes()).collect::<Vec<_>>());
    let number = |name: &str, n: u32| put(name, REG_DWORD, &n.to_le_bytes());
    let size = std::fs::metadata(exe).map_or(0, |m| m.len() as u32 / 1024);
    words("DisplayName", "Saihai") && words("DisplayVersion", VERSION) && words("Publisher", "invictus-1") && words("DisplayIcon", &x)
        && words("InstallLocation", &exe.parent().map_or("".into(), |d| d.to_string_lossy()))
        && words("UninstallString", &format!("\"{x}\" --uninstall")) && words("QuietUninstallString", &format!("\"{x}\" --uninstall --quiet"))
        && number("NoModify", 1) && number("NoRepair", 1) && number("EstimatedSize", size)
}

/// Makes a shortcut with the shell's own object.
fn link(at: &Path, exe: &Path) -> bool {
    const LINK: GUID = GUID::from_u128(0x00021401_0000_0000_c000_000000000046);
    const ISHELLLINK: GUID = GUID::from_u128(0x000214f9_0000_0000_c000_000000000046);
    const IPERSISTFILE: GUID = GUID::from_u128(0x0000010b_0000_0000_c000_000000000046);
    type Text = unsafe extern "system" fn(*mut c_void, *const u16) -> i32;
    /// Function `i` of a COM object.
    unsafe fn f(o: *mut c_void, i: usize) -> *const c_void { *(*(o as *const *const *const c_void)).add(i) }
    unsafe fn release(o: *mut c_void) { std::mem::transmute::<*const c_void, unsafe extern "system" fn(*mut c_void) -> u32>(f(o, 2))(o); }
    unsafe {
        let began = CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) >= 0;
        let (mut l, mut p, mut ok) = (null_mut(), null_mut(), false);
        if CoCreateInstance(&LINK, null_mut(), CLSCTX_INPROC_SERVER, &ISHELLLINK, &mut l) >= 0 {
            let set = |i, s: &str| std::mem::transmute::<*const c_void, Text>(f(l, i))(l, wide(s).as_ptr()) >= 0;
            ok = set(20, &exe.to_string_lossy()) && set(7, tr("A fast, light task manager")) && set(9, &exe.parent().map_or("".into(), |d| d.to_string_lossy()));
            let query: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> i32 = std::mem::transmute(f(l, 0));
            if ok && query(l, &IPERSISTFILE, &mut p) >= 0 {
                let save: unsafe extern "system" fn(*mut c_void, *const u16, i32) -> i32 = std::mem::transmute(f(p, 6));
                ok = save(p, wide(&at.to_string_lossy()).as_ptr(), 1) >= 0;
                release(p);
            } else { ok = false; }
            release(l);
        }
        if began { CoUninitialize(); }
        ok
    }
}

/// The administrator's start: `--install <window> <place> <desktop>` or `--remove <window>`, each choice 0 or 1,
/// and `<place>` 2 to leave Task Manager's place as it is.
pub fn from_args(a: &[String]) -> Option<u32> {
    let i = a.iter().position(|a| a == "--install" || a == "--remove")?;
    let n = |k: usize| a.get(i + k).and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
    let h = n(1) as HWND;
    Some(if a[i] == "--install" { install(h, place_arg(n(2)), n(3) == 1) } else { remove(h) })
}
pub fn place_arg(n: usize) -> Option<bool> { match n { 0 => Some(false), 1 => Some(true), _ => None } }
/// What the setup window asks for, from who has the place when it opens.
pub fn place_for(state: &State) -> Option<bool> {
    match state { State::On | State::Older => Some(true), State::Unknown => None, State::Off | State::Other(_) => Some(false) }
}
fn arg(place: Option<bool>) -> u8 { place.map_or(2, |p| p as u8) }
pub fn install_args(window: usize, place: Option<bool>, desktop: bool) -> String { format!("--install {window} {} {}", arg(place), desktop as u8) }
#[cfg(test)]
#[test]
fn setup_leaves_the_place_alone_when_it_could_not_check() {
    for s in [State::Off, State::On, State::Older, State::Other("x".into()), State::Unknown] {
        let p = place_for(&s);
        assert_eq!(place_arg(arg(p) as usize), p, "{s:?} goes through the administrator's start unchanged");
    }
    assert_eq!(place_for(&State::Unknown), None);
    assert_eq!(install_args(5, None, true), "--install 5 2 1");
}

#[cfg(test)]
#[test]
fn removal_that_stops_early_says_nothing_was_removed() {
    let said = explain(Some(FOLDER), Mode::Remove);
    assert!(said.starts_with("Nothing was removed") && !said.contains("place back") && !said.contains("Try again"));
    assert!(!fine(FOLDER) && ![replace::DONE, replace::TAKEN, replace::COPY, replace::BLOCKED, replace::LOST, replace::STUCK, replace::UNSURE, replace::WRITE, replace::DENIED, replace::WRITE_FREED, replace::DENIED_FREED, replace::HELD].contains(&FOLDER));
    assert!(explain(Some(PLACE + replace::DENIED), Mode::Install).contains("(access denied, error 5)"));
    assert!(explain(Some(PLACE + replace::DENIED_FREED), Mode::Install).contains("has it back"));
}

/// Saihai itself is in place, whatever came of taking Task Manager's. A program that was ended can leave any number.
pub fn fine(c: u32) -> bool { c == 0 || (PLACE..PLACE + 20).contains(&c) }

/// What to tell the person when it did not all work.
pub fn explain(code: Option<u32>, mode: Mode) -> &'static str {
    match (code, mode) {
        (Some(0), _) => "",
        (None, _) => key("Nothing changed: Windows did not get an administrator's OK."),
        (Some(ENTRY_FAILED), _) => key("Saihai was copied, but Windows did not add it to Installed apps. Try again."),
        (Some(c), Mode::Install) if fine(c) => match c - PLACE {
            replace::TAKEN => key("Another program already replaces Task Manager, so it still does."),
            replace::STUCK => replace::explain(Some(replace::STUCK), false),
            replace::DENIED => key("Windows refused to let it replace Task Manager (access denied, error 5). Security software is the usual reason. Ctrl+Shift+Esc still opens Windows' Task Manager. Try again in Saihai's Settings after a restart."),
            replace::DENIED_FREED => key("Windows refused to let it keep Task Manager's place (access denied, error 5), so Windows' Task Manager has it back. Security software is the usual reason. Try again in Saihai's Settings after a restart."),
            replace::HELD => key("Windows refused to change Task Manager's place, so Saihai keeps it as before. Security software is the usual reason. You can try again in Saihai's Settings after a restart."),
            replace::WRITE_FREED => key("Windows refused to let it keep Task Manager's place, so Windows' Task Manager has it back. Security software is the usual reason. Try again in Saihai's Settings after a restart."),
            _ => key("Task Manager could not be replaced. An antivirus may have stopped it. You can try again in Saihai's Settings."),
        },
        (Some(c), Mode::Install) => match c { replace::BLOCKED | replace::COPY | replace::LOST => replace::explain(code, true), _ => key("Setup stopped before it was done. An antivirus may have ended it.") },
        (Some(FOLDER), Mode::Remove) => key("Nothing was removed: one of Saihai's folders leads somewhere else or can't be read. Everything is as it was."),
        (Some(replace::UNSURE), Mode::Remove) => key("Nothing changed: Windows couldn't check who has Task Manager's place just now. Try again."),
        (Some(replace::WRITE), Mode::Remove) => key("Nothing changed: Windows or an antivirus kept Saihai in Task Manager's place."),
        (Some(_), Mode::Remove) => key("Some of Saihai could not be removed. Task Manager has its place back."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn temp(name: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("saihai {name} {}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); d }

    #[test]
    fn setup_is_known_by_name_or_argument() {
        let m = |a: &[&str], exe: &str| mode(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>(), Path::new(exe));
        assert_eq!(m(&[], "C:\\x\\Saihai-Setup (1).exe"), Some(Mode::Install));
        assert_eq!(m(&["--setup"], "C:\\x\\saihai.exe"), Some(Mode::Install));
        assert_eq!(m(&["--uninstall"], "C:\\x\\saihai.exe"), Some(Mode::Remove));
        assert_eq!(m(&[], "C:\\setup\\saihai.exe"), None, "only the file's own name counts");
    }
    #[test]
    fn makes_a_shortcut() {
        let d = temp("link");
        let exe = replace::system().join("PING.EXE");
        assert!(link(&d.join("a.lnk"), &exe));
        let (to, _) = crate::startup::shortcut(&std::fs::read(d.join("a.lnk")).unwrap()).unwrap();
        assert!(to.eq_ignore_ascii_case(&exe.to_string_lossy()), "{to}");
        std::fs::remove_dir_all(d).unwrap();
    }
    /// In a key of its own, under the current user.
    #[test]
    fn writes_the_installed_apps_entry() {
        let key = format!("Software\\SaihaiTest{}", std::process::id());
        assert!(entry(HKEY_CURRENT_USER, &key, &std::env::current_exe().unwrap()));
        let (mut b, mut n) = ([0u16; 64], 128);
        unsafe {
            RegGetValueW(HKEY_CURRENT_USER, wide(&key).as_ptr(), wide("DisplayVersion").as_ptr(), RRF_RT_REG_SZ, null_mut(), b.as_mut_ptr() as *mut _, &mut n);
            RegDeleteKeyW(HKEY_CURRENT_USER, wide(&key).as_ptr());
        }
        assert_eq!(text(&b), VERSION);
    }
    /// With a copy of ping.exe standing in for a running Saihai.
    #[test]
    fn leaves_the_folder_even_while_running() {
        let (d, aside) = (temp("dir"), temp("aside"));
        let exe = d.join("saihai.exe");
        std::fs::copy(replace::system().join("PING.EXE"), &exe).unwrap();
        std::fs::write(d.join("saihai.old5.exe"), "x").unwrap();
        let mut c = std::process::Command::new(&exe).args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        assert!(vacate(&d, &aside) && !d.exists());
        c.kill().unwrap();
        c.wait().unwrap();
        std::fs::remove_dir_all(aside).unwrap();
        // Someone else's file keeps the folder.
        let d = temp("dir");
        std::fs::write(d.join("saihai.exe"), "x").unwrap();
        std::fs::write(d.join("notes.txt"), "x").unwrap();
        assert!(vacate(&d, &d) && d.join("notes.txt").exists());
        std::fs::remove_dir_all(d).unwrap();
    }
}

/// Check before closing the app, changing registration or removing any shortcuts.
/// A missing leaf is normal. An unreadable or redirected ancestor is not.
fn removal_root(root: &std::path::Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    removal_chain(root, |p| match std::fs::symlink_metadata(p) {
        Ok(m) => m.is_dir() && m.file_attributes() & 0x400 == 0,
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
    })
}
fn removal_chain(root: &std::path::Path, check: impl FnMut(&std::path::Path) -> bool) -> bool {
    use std::path::{Component, Prefix};
    root.is_absolute() && matches!(root.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_)))
        && root.file_name().is_some()
        && !root.to_string_lossy().split(['/', '\\']).skip(1).any(|s| s.contains(':') || s.ends_with([' ', '.']))
        && root.ancestors().collect::<Vec<_>>().into_iter().rev().all(check)
}

#[test]
fn both_modes_stop_before_a_linked_root() {
    use std::path::Path;
    let root = Path::new(r"Q:\Sample\Books\Local");
    assert!(removal_chain(root, |_| true));
    for denied in root.ancestors() {
        let mut reached = false;
        assert!(!removal_chain(root, |p| {
            assert!(!reached);
            reached = p == denied;
            !reached
        }));
        assert!(reached);
    }
    for bad in [r"relative", r"Q:\Sample\..\Local", r"Q:\Sample. \Local", r"Q:\", r"\\server\share\App"] {
        assert!(!removal_chain(Path::new(bad), |_| true));
    }
}

fn removal_settings_ok() -> bool {
    crate::settings_file().as_deref().and_then(|p| p.parent()).is_some_and(removal_root)
}
