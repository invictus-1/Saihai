// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! Made-up processes, for tests and for screenshots that must not show anyone's real PC.
use crate::{info::*, sign::Signed, sys::*, ui::*, words::{self, count, key, num, percent, tr}};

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
        let title = &match title.strip_prefix("Service Host: ").map(|s| s.split_once(" +").unwrap_or((s, ""))) {
            Some((service, "")) => words::fill("Service Host: {service}", &[("service", &service)]),
            Some((service, n)) => words::fill("Service Host: {service} +{n}||n: how many more services", &[("service", &service), ("n", &n)]),
            None => title.to_string(),
        };
        let title = title.as_str();
        let key = (pid, start + pid as i64);
        let hist = (0..60).map(|i| (cpu * (0.75 + 0.2 * (i as f32 * 0.6 + pid as f32).sin() + 0.12 * (i as f32 * 1.9).cos())).max(0.0)).collect();
        let status = match pid { 2300 => Status::Hung, 2400 => Status::Suspended, _ => Status::None };
        a.sys.procs.insert(key, Proc { key, ppid, exe: exe.into(), cpu_time: 0, io: 0, cpu, mem: mem * MB, io_rate: io * MB as f64, threads, handles, status, hist, more: More { ws: mem * MB * 5 / 4, peak: mem * MB * 3 / 2, commit: mem * MB * 11 / 10, paged: MB / 3, nonpaged: MB / 20, faults: pid * 37, read: mem * MB / 2, written: mem * MB / 9, priority: if pid == 1200 { 13 } else { 8 }, session: (pid >= 1200) as u32 } });
        if window { a.sys.apps.insert(pid, status == Status::Hung); }
        a.names.insert(key, Named { title: title.into(), path: format!("c:\\program files\\{}\\{exe}", title.to_lowercase()), file: format!("C:\\Program Files\\{title}\\{exe}"), company: if pid < 2000 { "Microsoft Corporation" } else { "Example Software" }.into(), own: Some(Own { cmd: format!("\"C:\\Program Files\\{title}\\{exe}\""), user: if pid < 1300 { "SYSTEM" } else { "sample" }.into(), arch: if pid == 3100 { "32-bit" } else { "64-bit" }, admin: Some(pid < 1300) }), services: if pid == 940 { vec!["DHCP Client".into(), "Event Log".into()] } else { vec![] }, icon: None, ..Default::default() });
    }
    (a.sys.cpu, a.sys.mem, a.sys.samples) = (53.0, 41.0, 9);
    (a.sys.ncpu, a.sys.used) = (16.0, 13_430 * MB);
    net(a);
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
            file: FileInfo { desc: "Web Browser".into(), company: "Example Software".into(), version: "128.0.2".into() }, integrity: "Medium (normal)", elevated: Some(false), arch: "64-bit", eco: false,
        })),
        signed: Some(Signed::By("Example Software".into())),
        threads: Some(names.into_iter().map(|(t, n)| (t, (n.to_string(), "browser.dll".to_string()))).collect()),
        modules: Some(Some(vec![module("browser.dll", dir, 214 << 20, false), module("browser.exe", dir, 3 << 20, false), module("media.dll", dir, 9 << 20, false), module("kernel32.dll", "C:\\Windows\\System32", 800 << 10, true), module("ntdll.dll", "C:\\Windows\\System32", 2 << 20, true), module("user32.dll", "C:\\Windows\\System32", 1800 << 10, true)])),
        handles: Some(Some((vec![obj(0, "cookies.db", "C:\\ProgramData\\Web Browser"), obj(0, "history.db", "C:\\ProgramData\\Web Browser"), obj(1, "Internet Settings", "HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion"), obj(2, "browser-ipc", "\\Device\\NamedPipe"), obj(3, "BrowserSingleton", "Lock (mutex)")], 1904))),
        network: Some(vec![conn(false, "192.0.2.10:50112", "198.51.100.7:443", "Connected"), conn(false, "192.0.2.10:50140", "203.0.113.25:443", "Connected"), conn(true, "0.0.0.0:5353", "", "Listening")]),
        ..Default::default()
    };
}

/// Network use for the invented processes, in KB a second.
fn net(a: &mut App) {
    let list = [(2000, 12, 4), (2010, 0, 0), (2020, 2350, 61), (2100, 3, 1), (2200, 41, 1), (3000, 96, 720)];
    a.net.fake(list.into_iter().map(|(pid, d, u)| (pid, (d as f64 * 1e3, u as f64 * 1e3))).collect(), &a.sys);
}

/// GPU use for the invented processes.
pub fn gpu(a: &mut App) {
    use crate::gpu::{Gpus, Held, Use};
    let list = [(1200, 4.2, 310, "3D"), (2000, 0.6, 120, "3D"), (2010, 8.4, 540, "Video decode"), (2100, 0.3, 96, "3D"), (2300, 22.7, 2300, "3D"), (2200, 0.0, 18, "")];
    a.gpu = Some(Gpus { busy: 31.0, memory: (3384 * MB, 16384 * MB), lent: 310 * MB, cards: Default::default(), all: vec![], held: vec![Held { id: "gpu1".into(), used: 6348 * MB, by: list.iter().map(|l| (l.0, if l.0 == 2300 { 4420 } else { l.2 } * MB)).map(|(p, m)| (p, (m, m))).collect() }], procs: list.into_iter().map(|(pid, busy, mem, e)| (pid, Use { busy, engine: e.into(), mem: mem * MB, lent: if pid == 2300 { 310 * MB } else { 0 } })).collect() });
    a.arrange(true);
}

/// Two invented people.
pub fn users(a: &mut App) {
    use crate::users::User;
    for p in a.sys.procs.values_mut() { if matches!(p.key.0, 2200 | 3000) { p.more.session = 2; } }
    a.got_users(vec![
        User { session: 1, name: "sample".into(), domain: "DEMO-PC".into(), active: true, since: now() - 7_300 * 10_000_000, me: true, ..Default::default() },
        User { session: 2, name: "guest".into(), domain: "DEMO-PC".into(), since: now() - 93_000 * 10_000_000, ..Default::default() },
    ]);
}

/// An invented month.
pub fn history(a: &mut App) {
    use crate::history::{hour, Past, Use};
    let h = hour(now());
    // title, program, busy seconds, seconds in front, MB received and sent in a usual hour, and every how many hours
    let list = [("Web Browser", "browser.exe", 420.0, 1900.0, 310.0, 24.0, 2), ("Code Editor", "editor.exe", 960.0, 2400.0, 12.0, 3.0, 3), ("Music Player", "player.exe", 45.0, 120.0, 58.0, 1.0, 2), ("Photo Studio", "photo.exe", 610.0, 1500.0, 1.0, 0.0, 9), ("Notes", "notes.exe", 6.0, 300.0, 0.0, 0.0, 5), ("File Sync", "sync.exe", 30.0, 0.0, 95.0, 140.0, 1), ("Video Calls", "calls.exe", 280.0, 1700.0, 420.0, 380.0, 17), ("Space Game", "game.exe", 2900.0, 3300.0, 20.0, 6.0, 19), ("Updater", "updater.exe", 9.0, 0.0, 35.0, 0.0, 24), ("Old Archiver", "archiver.exe", 70.0, 60.0, 0.0, 0.0, 130)];
    let mb = MB as f64;
    let mut v: Vec<Past> = list.into_iter().enumerate().map(|(n, (title, exe, cpu, front, down, up, every))| Past {
        id: exe.into(), title: title.into(), company: "Example Software".into(), path: if every == 130 { String::new() } else { format!("C:\\Program Files\\{title}\\{exe}") }, exe: exe.into(), gone: every == 130,
        uses: (0..720).filter(|i| (i + n as i32) % every == 0 && (i % 24 < 14 || front == 0.0)).map(|i| { let k = 0.7 + 0.5 * (i as f64 * 0.37 + n as f64).sin(); (h - i, Use { cpu: cpu * k, front: front * k, down: down * k * mb, up: up * k * mb }) }).collect(),
        ..Default::default()
    }).collect();
    v.push(Past { id: "service updates".into(), title: "Update Check".into(), service: true, uses: vec![(h - 2, Use { down: 240.0 * mb, up: mb, ..Default::default() }), (h - 90, Use { down: 900.0 * mb, up: 2.0 * mb, ..Default::default() })], ..Default::default() });
    a.got_history(v);
}

/// Invented connections, at addresses kept for examples.
pub fn links(a: &mut App) {
    let c = |pid, udp, local: &str, remote: &str, state| (pid, now(), Conn { udp, local: local.into(), remote: remote.into(), state });
    a.got_links(vec![
        c(2000, false, "192.0.2.10:50112", "203.0.113.7:443", "Connected"), c(2020, false, "192.0.2.10:50140", "198.51.100.25:443", "Connected"), c(2020, false, "[2001:db8::10]:50141", "[2001:db8:5::80]:443", "Connected"), c(2020, false, "192.0.2.10:50152", "203.0.113.90:443", "Connecting"),
        c(2100, false, "192.0.2.10:50201", "203.0.113.44:443", "Connected"), c(2100, false, "127.0.0.1:50210", "127.0.0.1:9229", "Connected"), c(2200, false, "192.0.2.10:50330", "203.0.113.61:443", "Connected"), c(3000, false, "192.0.2.10:50404", "203.0.113.120:443", "Connected"), c(3000, false, "192.0.2.10:50398", "203.0.113.120:443", "Closing||a connection"),
        c(3000, false, "0.0.0.0:22000", "", "Listening"), c(3200, true, "0.0.0.0:5353", "", "Listening"), c(940, true, "0.0.0.0:68", "", "Listening"), c(900, false, "0.0.0.0:135", "", "Listening"), c(2000, true, "0.0.0.0:5353", "", "Listening"), c(4, false, "192.0.2.10:139", "", "Listening"), c(4, false, "[::]:445", "", "Listening"),
    ]);
}

/// A few invented spikes. The processes are as before afterwards.
pub fn spikes(a: &mut App) {
    use std::time::{Duration, Instant};
    let Some(begin) = Instant::now().checked_sub(Duration::from_secs(400)) else { return };
    let (was, pids) = (a.sys.procs.clone(), a.sys.by_pid());
    for s in 0..400u64 {
        let mut set = |pid: u32, cpu: f32, more: u64, io: f64| if let Some(p) = a.sys.procs.get_mut(&pids[&pid]) { (p.cpu, p.mem, p.io_rate) = (cpu, was[&p.key].mem + more * MB, io * MB as f64); };
        set(2110, if s > 385 { 41.5 } else { 0.0 }, 0, if s > 390 { 128.0 } else { 0.0 });
        set(3100, if (290..302).contains(&s) { 17.0 } else { 0.0 }, 0, 0.0);
        set(2300, 0.0, if s > 200 { 1640 } else { 0 }, 0.0);
        set(3000, 0.1, 0, if (80..119).contains(&s) { 212.0 } else { 0.0 });
        a.look_spikes(begin + Duration::from_secs(s));
    }
    a.sys.procs = was;
}

/// Invented services.
pub fn services(a: &mut App) {
    use crate::services::Svc;
    let s = |name: &str, title: &str, pid, starts, needs: &[&str], about: &str| Svc { name: name.into(), title: title.into(), pid, state: if pid == 0 { 1 } else { 4 }, stoppable: name != "BaseCalls", starts, group: if pid == 940 { "LocalServices" } else { "" }.into(), about: about.into(), path: format!("C:\\Program Files\\Example\\{name}.exe"), user: "LocalSystem".into(), needs: needs.iter().map(|n| n.to_string()).collect(), known: true };
    a.got_services(vec![
        s("BaseCalls", "Base Calls", 900, "Automatic", &[], "Lets programs on this PC call each other. Almost everything needs it."),
        s("SoundMixer", "Sound Mixer", 940, "Automatic", &["BaseCalls"], "Mixes the sound of all programs. Without it, the PC is silent."),
        s("SoundEffects", "Sound Effects", 940, "Automatic, delayed", &["SoundMixer"], "Adds effects to sound."),
        s("PrintQueue", "Print Queue", 3200, "Automatic", &["BaseCalls"], "Keeps documents in order until the printer is ready for them."),
        s("UpdateCheck", "Update Check", 0, "When needed", &["BaseCalls"], "Looks for updates and installs them."),
        s("FileSync", "File Sync Helper", 3000, "Manual", &["BaseCalls"], "Keeps files the same on all your devices."),
        s("FaxLine", "Fax Line", 0, "Manual", &["PrintQueue"], "Sends and receives faxes."),
        s("RemoteKeys", "Remote Keys", 0, "Disabled", &[], "Lets other PCs change this PC's settings."),
    ]);
}

/// Invented startup apps. Some of them are the invented processes above.
pub fn startup(a: &mut App) {
    use crate::startup::{Entry, Impact::{self, *}, Place::{self, *}};
    let e = |place: Place, title: &str, exe: &str, company: &str, on, impact: Option<Impact>| {
        let path = format!("C:\\Program Files\\{title}\\{exe}");
        Entry { place, name: title.replace(' ', ""), title: title.into(), file: FileInfo { desc: title.into(), company: company.into(), version: "3.2.1".into() }, cmd: format!("\"{path}\" --background"), path, on, locked: false, since: 0, gone: false, impact, icon: None }
    };
    let list = vec![
        e(Run, "Chat", "chat.exe", "Example Software", true, Some(High)), e(Run, "Cloud Drive", "drive.exe", "Sample Cloud", false, None), e(RunAll, "File Sync", "sync.exe", "Sample Cloud", true, Some(Medium)),
        Entry { since: now() - 12 * 86_400 * 10_000_000, ..e(Run, "Game Launcher", "launcher.exe", "Example Games", false, None) },
        e(Run, "Music Player", "player.exe", "Example Audio", true, Some(Low)), Entry { gone: true, ..e(Folder, "Old Scanner", "scan.exe", "", true, None) },
        e(RunAll, "Printer Helper", "printhelper.exe", "Example Printers", true, Some(Low)), e(Store, "Phone Link Helper", "phone.exe", "Example Software", false, None), e(Run32, "Updater", "updater.exe", "Example Software", true, Some(Low)), e(Run, "Web Browser", "browser.exe", "Example Software", true, Some(High)),
    ];
    a.starts.signed = Some(((Run, "WebBrowser".into()), Signed::By("Example Software".into())));
    a.got_startup(list, true);
}

/// A made-up figure, written in English here, as this language writes it: "4.71 GHz", "3,180", "53%".
fn figure(s: &str) -> String {
    if let Some(n) = s.strip_suffix('%') { return percent(n.parse().unwrap_or(0.0), n.split_once('.').map_or(0, |d| d.1.len())); }
    let Some((n, unit)) = s.rsplit_once(' ') else { return if s.contains(',') || s.parse::<f64>().is_ok() { num(s) } else { s.into() } };
    // Already in the language: "19,4 von 36,7 GB".
    if n.replace(',', "").parse::<f64>().is_err() { return s.into(); }
    let k = match unit { "GB" => key("{n} GB"), "MB" => key("{n} MB"), "KB" => key("{n} KB"), "GHz" => key("{n} GHz"), "MB/s" => key("{n} MB/s"), "MT/s" => key("{n} MT/s"), "Mbps" => key("{n} Mbps"), "Gbps" => key("{n} Gbps"), "ms" => key("{n} ms"), "°C" => key("{n} °C"), _ => return s.into() };
    words::fill(k, &[("n", &num(n))])
}
/// An invented PC for the Performance page.
pub fn perf(a: &mut App) {
    use crate::perf::{Dev, Kind, More::{self, *}, Plot};
    let wave = |mid: f32, by: f32, n: f32| -> Vec<f32> { (0..60).map(|i| { let i = i as f32; (mid + by * (0.6 * (i * 0.21 + n).sin() + 0.3 * (i * 0.83 + n * 2.0).cos() + 0.25 * (i * 2.1 + n).sin())).max(0.0) }).collect() };
    let plot = |label, top: f32, top_text: &str, lines| Plot { label, top, top_text: figure(top_text), lines };
    let kv = |v: &[(&'static str, &str)]| -> Vec<(&'static str, String)> { v.iter().map(|(l, s)| (*l, figure(s))).collect() };
    let two = |a: &str, b: &str, c: &str| -> More { Two(a.into(), b.into(), figure(c)) };
    let of = |a: &str, b: &str| words::fill("{used} of {total}", &[("used", &figure(a)), ("total", &figure(b))]);
    let n = |k: &'static str, n: &str| words::fill(k, &[("n", &num(n))]);
    let size = |k: &'static str, n: &str| words::fill(k, &[("size", &figure(n))]);
    let part = |k: &'static str, n: &str| words::fill(k, &[("percent", &figure(n))]);
    let engines = |n: usize| if n == 1 { tr("1 engine").to_string() } else { count("{n} engines, the busiest shown", n, &[]) };
    let ssd = || words::fill("{bus} SSD||bus: NVMe, SATA or USB", &[("bus", &"NVMe")]);
    let slow = (0..16).map(|i| i >= 8).collect();
    let cores = (0..16).map(|i| (53.0 + 45.0 * (i as f32 * 1.7).sin()).clamp(0.0, 100.0)).collect();
    a.devs = vec![
        Dev { id: "cpu".into(), kind: Kind::Cpu, name: tr("CPU").into(), model: "Example 12-Core Processor".into(), value: format!("{}  {}", figure("53%"), figure("4.71 GHz")), bar: None,
            plots: vec![plot("Use||how busy a part is", 100.0, "100%", vec![("All work", wave(50.0, 26.0, 1.0)), ("Windows itself (kernel)", wave(9.0, 5.0, 2.0))])],
            figures: kv(&[("Use||how busy a part is", "53%"), ("Speed", "4.71 GHz"), ("Processes", "214"), ("Threads", "3,180"), ("Handles", "98,412"), ("Up time", "2:06:41:09")]),
            facts: kv(&[("Base speed", "3.80 GHz"), ("Sockets", "1"), ("Cores", &words::fill("{n} ({fast} fast, {efficient} efficient)||processor cores", &[("n", &12), ("fast", &4), ("efficient", &8)])), ("Logical processors", "16"), ("Virtualization", tr("Enabled||virtualization")), ("L1 cache", "512 KB"), ("L2 cache", "8 MB"), ("L3 cache", "32 MB")]),
            more: vec![Head("Each processor"), Cores(cores, slow), Head("Where the time goes"), Kv("Programs", figure("44.6%")), Kv("Windows", figure("8.4%")), Kv("Drivers", part(key("{percent} (interrupts and DPCs)"), "0.3%")), Head("Every second"), Kv("Switches", n(key("{n} between threads"), "41,208")), Kv("Interrupts", n(key("{n} from hardware"), "18,655"))] },
        Dev { id: "mem".into(), kind: Kind::Mem, name: tr("Memory").into(), model: "32 GB DDR5".into(), value: of("13.0 GB", "31.7 GB"), bar: Some((0.41, 0.33)),
            plots: vec![plot("In use", 100.0, "31.7 GB", vec![("", wave(40.0, 2.5, 3.0))])],
            figures: kv(&[("In use", "13.0 GB"), ("Available||memory", "18.7 GB"), ("Cached||memory", "10.5 GB"), ("Committed", &of("19.4", "36.7 GB")), ("Paged pool", "0.6 GB"), ("Non-paged pool", "0.5 GB")]),
            facts: kv(&[("Speed", "6000 MT/s"), ("Slots used", &of("2", "4")), ("Form factor", "DIMM"), ("Kept by hardware", "312 MB")]),
            more: vec![Head("Promised to programs"), Kv("Committed", figure("19.4 GB")), Kv("Limit", size(key("{size} with the page file"), "36.7 GB")), Kv("Highest", size(key("{size} since Windows started"), "24.1 GB")), Head("Used by Windows"), Kv("Compressed", size(key("{size} held in less space"), "0.4 GB")), Kv("Paged pool", figure("0.6 GB")), Kv("Fixed pool", size(key("{size} that must stay in memory"), "0.5 GB")), Head("Modules"), two("Slot 1", tr("Empty||a memory slot"), ""), two("Slot 2", "Example Memory", "16 GB"), two("Slot 3", tr("Empty||a memory slot"), ""), two("Slot 4", "Example Memory", "16 GB")] },
        Dev { id: "disk0".into(), kind: Kind::Disk, name: words::fill("Disk {n} ({letters})", &[("n", &0), ("letters", &"C:")]), model: "Example SSD 1TB".into(), value: format!("{}  {}", figure("22%"), ssd()), bar: None,
            plots: vec![plot("Active time", 100.0, "100%", vec![("", wave(18.0, 22.0, 4.0))]), plot("Transfer", 200.0, "200 MB/s", vec![("Read||from a disk", wave(90.0, 70.0, 5.0)), ("Write||to a disk", wave(30.0, 26.0, 6.0))])],
            figures: kv(&[("Active time", "22%"), ("Response time", "0.2 ms"), ("Read||from a disk", "104.2 MB/s"), ("Write||to a disk", "25.8 MB/s")]),
            facts: kv(&[("Capacity", "932 GB"), ("Type", &ssd()), ("Windows is on it", tr("Yes"))]),
            more: vec![Head("Requests"), Kv("Reads", n(key("{n} a second"), "1,840")), Kv("Writes", n(key("{n} a second"), "312")), Kv("Waiting", n(key("{n} right now"), "2")), Head("Drives on it"), Two("C:".into(), words::fill("{free} free of {total}", &[("free", &figure("412 GB")), ("total", &figure("931 GB"))]), part(key("{percent} full"), "56%"))] },
        Dev { id: "net1".into(), kind: Kind::Net, name: "Ethernet".into(), model: "Example 2.5GbE Controller".into(), value: format!("↓ {} ↑ {}", figure("43 Mbps"), figure("3.1 Mbps")), bar: None,
            plots: vec![plot("Traffic", 100.0, "100 Mbps", vec![("Receive", wave(44.0, 34.0, 7.0)), ("Send", wave(5.0, 4.0, 8.0))])],
            figures: kv(&[("Receive", "42.6 Mbps"), ("Send", "3.1 Mbps")]),
            facts: kv(&[("Type", tr("Wired")), ("Link speed", "2.5 Gbps"), ("IPv4 address", "192.0.2.10"), ("IPv6 address", "2001:db8::10")]),
            more: vec![Head("Addresses"), Kv("IPv4", "192.0.2.10".into()), Kv("IPv6", "2001:db8::10".into()), Kv("Router", "192.0.2.1".into()), Kv("DNS", "192.0.2.1".into()), Kv("Hardware", "00-00-5E-00-53-01".into()), Head("Packets"), Kv("Received", n(key("{n} a second"), "3,980")), Kv("Sent", n(key("{n} a second"), "1,104")), Kv("Problems", tr("None||no problems").into()), Head("Since it connected"), Kv("Received", figure("18.2 GB")), Kv("Sent", figure("2.4 GB"))] },
        Dev { id: "gpu1".into(), kind: Kind::Gpu, name: words::fill("GPU {n}||a graphics card and its number", &[("n", &0)]), model: "Example Graphics 16GB".into(), value: format!("{}  {}", figure("31%"), figure("52 °C")), bar: None,
            plots: vec![plot("Use||how busy a part is", 100.0, "100%", vec![("", wave(30.0, 20.0, 9.0))]), plot("Dedicated memory", 100.0, "16.0 GB", vec![("", wave(38.0, 3.0, 10.0))])],
            figures: kv(&[("Use||how busy a part is", "31%"), ("Temperature", "52 °C"), ("Dedicated memory", &of("6.2", "16.0 GB")), ("Shared memory||of a graphics card", &of("0.3", "15.8 GB"))]),
            facts: kv(&[("3D", "31%"), ("Copy||a part of a graphics card", "2%"), ("Video decode", "8%"), ("Video encode", "0%"), ("Driver version", "1.2.3.4")]),
            more: vec![Head("Engines"), two("3D", &engines(1), "31.2%"), two(tr("Video decode"), &engines(2), "8.0%"), two(tr("Copy||a part of a graphics card"), &engines(4), "2.1%"), two(tr("Video encode"), &engines(1), "0.0%"), Head("Card"), Kv("Temperature", figure("52 °C")), Kv("Fan", n(key("{n} turns a minute"), "1,140")), Kv("Power", part(key("{percent} of its limit"), "38%"))] },
    ];
}
/// A folder that three programs are in the way of.
pub fn locks(a: &mut App) {
    let (p, dir) = (a.sys.by_pid(), "D:\\Work\\Holiday video");
    let u = |pid: u32, rest: &str, n| crate::locks::Use { key: p[&pid], path: format!("{dir}{rest}"), n };
    a.fake_locks(dir, crate::locks::Found { uses: vec![u(2110, "\\clips\\beach.mp4", 4), u(2400, "\\notes.txt", 1), u(3000, "", 1)], why: crate::locks::Why::Free, hidden: true, folder: true });
}
