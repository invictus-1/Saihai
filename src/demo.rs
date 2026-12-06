//! Made-up processes, for tests and for screenshots that must not show anyone's real PC.
use crate::{info::*, sign::Signed, sys::*, ui::*};

const MB: u64 = 1 << 20;

pub fn fill(a: &mut App) {
    let start = now() - 7_300 * 10_000_000;
    // pid, parent, exe, title, has a window, CPU %, memory MB, I/O MB/s, threads, handles
    let list: &[(u32, u32, &str, &str, bool, f32, u64, f64, u32, u32)] = &[
        (0, 0, "Idle", "", false, 0.0, 0, 0.0, 32, 0),
        (4, 0, "System", "", false, 0.3, 1, 0.2, 260, 6100),
        (900, 800, "svchost.exe", "Service Host: Windows Update", false, 0.0, 22, 0.0, 14, 420),
        (940, 800, "svchost.exe", "Service Host: DHCP Client +1", false, 0.0, 9, 0.0, 8, 310),
        (1200, 700, "dwm.exe", "Desktop Window Manager", false, 1.2, 96, 0.0, 21, 1900),
        (1300, 700, "explorer.exe", "Windows Explorer", false, 0.1, 142, 0.0, 70, 3100),
        (2000, 1300, "browser.exe", "Web Browser", true, 2.4, 412, 0.4, 48, 2210),
        (2010, 2000, "browser.exe", "Web Browser", false, 6.1, 655, 0.0, 26, 840),
        (2020, 2000, "browser.exe", "Web Browser", false, 0.2, 188, 0.0, 19, 510),
        (2030, 2000, "browser.exe", "Web Browser", false, 0.0, 74, 0.0, 12, 330),
        (2100, 1300, "editor.exe", "Code Editor", true, 0.8, 534, 0.1, 37, 1490),
        (2110, 2100, "buildtool.exe", "Build Tool", false, 41.5, 2240, 128.0, 33, 260),
        (2200, 1300, "player.exe", "Music Player", true, 0.4, 46, 0.1, 15, 390),
        (2300, 1300, "photo.exe", "Photo Studio", true, 0.0, 1210, 0.0, 52, 980),
        (2400, 1300, "notes.exe", "Notes", true, 0.0, 38, 0.0, 9, 280),
        (3000, 1300, "sync.exe", "File Sync", false, 0.1, 88, 1.6, 24, 720),
        (3100, 1300, "updater.exe", "Updater", false, 0.0, 12, 0.0, 5, 150),
        (3200, 1300, "printhelper.exe", "Printer Helper", false, 0.0, 7, 0.0, 3, 120),
    ];
    for &(pid, ppid, exe, title, window, cpu, mem, io, threads, handles) in list {
        let key = (pid, start + pid as i64);
        let hist = (0..60).map(|i| (cpu * (0.75 + 0.2 * (i as f32 * 0.6 + pid as f32).sin() + 0.12 * (i as f32 * 1.9).cos())).max(0.0)).collect();
        let status = match pid { 2300 => Status::Hung, 2400 => Status::Suspended, _ => Status::None };
        a.sys.procs.insert(key, Proc { key, ppid, exe: exe.into(), cpu_time: 0, io: 0, cpu, mem: mem * MB, io_rate: io * MB as f64, threads, handles, status, hist });
        if window { a.sys.apps.insert(pid, status == Status::Hung); }
        a.names.insert(key, Named { title: title.into(), services: if pid == 940 { vec!["DHCP Client".into(), "Event Log".into()] } else { vec![] }, icon: None });
    }
    (a.sys.cpu, a.sys.mem, a.sys.samples) = (53.0, 41.0, 9);
    a.arrange(true);
}

/// Selects the demo browser and fills every tab.
pub fn inspect(a: &mut App) {
    let k = a.sys.by_pid()[&2000];
    a.select(k);
    let dir = "C:\\Program Files\\Web Browser";
    let thread = |tid, cpu, wait| Thread { tid, time: 0, cpu, state: if wait == 0 { 2 } else { 5 }, wait };
    a.sys.threads = vec![thread(2004, 1.31, 0), thread(2008, 0.72, 15), thread(2052, 0.08, 6), thread(2060, 0.0, 15), thread(2064, 0.0, 15), thread(2072, 0.0, 6), thread(2080, 0.0, 4)];
    let names = [(2004, "Main"), (2008, "Compositor"), (2052, "Network"), (2060, "Worker 1"), (2064, "Worker 2"), (2072, ""), (2080, "Watchdog")];
    let module = |name: &str, dir: &str, size, windows| Module { name: name.into(), dir: dir.into(), size, windows };
    let obj = |i: usize, name: &str, dir: &str| Obj { kind: KINDS[i], name: name.into(), dir: dir.into() };
    let conn = |udp, local: &str, remote: &str, state| Conn { udp, local: local.into(), remote: remote.into(), state };
    a.det = Det {
        key: k,
        facts: Some(Box::new(Facts {
            path: format!("{dir}\\browser.exe"), cmd: format!("\"{dir}\\browser.exe\" --restore-last-session"), user: std::env::var("USERNAME").unwrap_or_default(),
            file: FileInfo { desc: "Web Browser".into(), company: "Example Software".into(), version: "128.0.2".into() }, integrity: "Medium (normal)", elevated: Some(false), arch: "64-bit",
        })),
        signed: Some(Signed::By("Example Software".into())),
        threads: Some(names.into_iter().map(|(t, n)| (t, (n.to_string(), "browser.dll".to_string()))).collect()),
        modules: Some(Some(vec![module("browser.dll", dir, 214 << 20, false), module("browser.exe", dir, 3 << 20, false), module("media.dll", dir, 9 << 20, false), module("kernel32.dll", "C:\\Windows\\System32", 800 << 10, true), module("ntdll.dll", "C:\\Windows\\System32", 2 << 20, true), module("user32.dll", "C:\\Windows\\System32", 1800 << 10, true)])),
        handles: Some(Some((vec![obj(0, "cookies.db", "C:\\ProgramData\\Web Browser"), obj(0, "history.db", "C:\\ProgramData\\Web Browser"), obj(1, "Internet Settings", "HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion"), obj(2, "browser-ipc", "\\Device\\NamedPipe"), obj(3, "BrowserSingleton", "Lock (mutex)")], 1904))),
        network: Some(vec![conn(false, "192.0.2.10:50112", "198.51.100.7:443", "Connected"), conn(false, "192.0.2.10:50140", "203.0.113.25:443", "Connected"), conn(true, "0.0.0.0:5353", "", "Listening")]),
        ..Default::default()
    };
}
