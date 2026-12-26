// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! Saihai: a fast, light task manager. This file is the window; ui.rs is what is in it.
#![cfg_attr(not(test), windows_subsystem = "windows")]
mod access;
mod demo;
mod gfx;
mod gpu;
mod history;
mod icons;
mod info;
mod locks;
mod net;
mod perf;
mod replace;
mod run;
mod services;
mod setup;
mod sign;
mod start;
mod startup;
mod sys;
mod ui;
mod users;
mod words;
#[cfg(test)]
mod words_list;
include!(concat!(env!("OUT_DIR"), "/themes.rs"));

use gfx::R;
use std::{cell::RefCell, path::PathBuf, ptr::{null, null_mut}, sync::atomic::{AtomicBool, Ordering::Relaxed}, time::Instant};
use ui::{Act, After, App, Col, Grid, Page, Span, Table, COLS, TABLES};
use windows_sys::{
    w,
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::{Com::*, Diagnostics::Debug::*, LibraryLoader::*, ProcessStatus::*, Threading::*, WindowsProgramming::QueryProcessCycleTime},
        UI::{Controls::WM_MOUSELEAVE, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
};

pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

const CLASS: *const u16 = w!("SaihaiWindow");
thread_local! { static APP: RefCell<Option<App>> = const { RefCell::new(None) }; }

/// Runs `f` on the app, then does whatever it asked of the window. Window calls wait until the app
/// is released, because Windows answers them by calling `proc` again.
fn with<T>(h: HWND, f: impl FnOnce(&mut App) -> T) -> Option<T> {
    let (out, after) = APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(|a| { let o = f(a); (o, std::mem::take(&mut a.after)) })))?;
    for a in after {
        unsafe {
            match a {
                After::Command(c) => { PostMessageW(h, WM_SYSCOMMAND, c as usize, 0); }
                After::Title => frame_colors(h),
                After::Properties(f) => { CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32); SHObjectProperties(h, SHOP_FILEPATH as u32, wide(&f).as_ptr(), null()); }
                After::Quit => { PostMessageW(h, WM_CLOSE, QUIT, 0); }
                After::Top(on) => { SetWindowPos(h, if on { HWND_TOPMOST } else { HWND_NOTOPMOST }, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
                After::Zoom => { sized(h); redraw(h); }
                After::Grow(wider) => grow(h, wider),
            }
        }
    }
    Some(out)
}
fn redraw(h: HWND) { unsafe { InvalidateRect(h, null(), 0); } }

/// The window border follows the theme.
fn frame_colors(h: HWND) {
    let c = APP.with(|a| a.try_borrow().ok().and_then(|a| a.as_ref().map(|a| THEMES[a.theme].line))).unwrap_or(0);
    let c = (c >> 16 & 255) | (c & 0xff00) | (c & 255) << 16;
    unsafe { DwmSetWindowAttribute(h, DWMWA_BORDER_COLOR as u32, &c as *const _ as *const _, 4); }
}

/// The part of the window's screen that the taskbar leaves free.
unsafe fn work_area(h: HWND) -> RECT {
    let mut m: MONITORINFO = std::mem::zeroed();
    m.cbSize = size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m);
    m.rcWork
}
/// A window that fits stays where it is, if most of it can be seen. Its side borders are invisible and may stick out.
fn fit(r: R, work: RECT) -> R {
    let (ww, wh) = (work.right - work.left, work.bottom - work.top);
    let edge = 16;
    if r.x >= work.left - edge && r.right() <= work.right + edge && r.y >= work.top - edge && r.bottom() <= work.bottom + edge { return r; }
    let (w, h) = (r.w.min(ww), r.h.min(wh));
    R::new(r.x.clamp(work.left, work.right - w), r.y.clamp(work.top, work.bottom - h), w, h)
}
/// The smallest window in points that everything still fits in.
const LEAST: (f32, f32) = (640.0, 312.0);
/// The largest size in percent that leaves that much room on the window's screen, and Windows' own scaling.
unsafe fn zoom_most(h: HWND) -> (u32, f32) {
    let (work, dpi) = (work_area(h), GetDpiForWindow(h) as f32 / 96.0);
    ((((work.right - work.left) as f32 / LEAST.0).min((work.bottom - work.top) as f32 / LEAST.1) / dpi * 100.0) as u32, dpi)
}
/// Draws everything at Windows' scaling times the person's own.
unsafe fn scaled(h: HWND) {
    let (most, dpi) = zoom_most(h);
    with(h, |a| { a.zoom_most = most; a.new_scale(dpi * a.zoom.min(most.max(100)) as f32 / 100.0); });
}
/// And keeps the window large enough for it.
unsafe fn sized(h: HWND) {
    scaled(h);
    if IsZoomed(h) != 0 || IsIconic(h) != 0 { return; }
    let (mut r, mut m): (RECT, MINMAXINFO) = std::mem::zeroed();
    GetWindowRect(h, &mut r);
    SendMessageW(h, WM_GETMINMAXINFO, 0, &mut m as *mut _ as LPARAM);
    let (w, t) = (r.right - r.left, r.bottom - r.top);
    let (nw, nt) = (w.max(m.ptMinTrackSize.x), t.max(m.ptMinTrackSize.y));
    if (w, t) != (nw, nt) { let r = fit(R::new(r.left, r.top, nw, nt), work_area(h)); SetWindowPos(h, null_mut(), r.x, r.y, r.w, r.h, SWP_NOZORDER | SWP_NOACTIVATE); }
}

// ---- the notification area ----

/// In a close message: really close, whatever the setting says.
pub const QUIT: usize = 1;
const WM_TRAY: u32 = WM_APP + 6;
/// The window is hidden, and the icon stands for it.
static AWAY: AtomicBool = AtomicBool::new(false);
/// The window is on its way out. A start that reached it then would be lost with it.
static CLOSING: AtomicBool = AtomicBool::new(false);
const KEYSELECT: u32 = NIN_SELECT | NINF_KEY;
/// What the taskbar says to everyone when it has been started again.
fn taskbar_made() -> u32 { static M: std::sync::OnceLock<u32> = std::sync::OnceLock::new(); *M.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) }) }
unsafe fn tray(h: HWND, on: bool) -> bool {
    let mut d: NOTIFYICONDATAW = std::mem::zeroed();
    (d.cbSize, d.hWnd, d.uID) = (size_of::<NOTIFYICONDATAW>() as u32, h, 1);
    if !on { return Shell_NotifyIconW(NIM_DELETE, &d) != 0; }
    (d.uFlags, d.uCallbackMessage) = (NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP, WM_TRAY);
    d.hIcon = LoadImageW(GetModuleHandleW(null()), 1 as *const u16, IMAGE_ICON, GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON), LR_SHARED);
    for (a, b) in d.szTip.iter_mut().zip("Saihai".encode_utf16()) { *a = b; }
    d.Anonymous.uVersion = NOTIFYICON_VERSION_4;
    Shell_NotifyIconW(NIM_ADD, &d) != 0 && { Shell_NotifyIconW(NIM_SETVERSION, &d); true }
}
/// Hidden, with no timer and no helper, so no work at all.
unsafe fn hide(h: HWND) -> bool {
    if !tray(h, true) { return false; }
    KillTimer(h, TICK);
    with(h, |a| { a.act(Act::No); a.rest(); });
    save(h);
    ShowWindow(h, SW_HIDE);
    AWAY.store(true, Relaxed);
    true
}
/// Brings the window to the front, from wherever it is. Hidden, it is brought up to date first.
unsafe fn come(h: HWND) {
    if AWAY.swap(false, Relaxed) {
        with(h, |a| if !a.paused { a.tick() });
        ShowWindow(h, SW_SHOW);
        SetTimer(h, TICK, 250, None);
        tray(h, false);
    } else if IsWindowVisible(h) == 0 && replace::is_shown() {
        // Something else hid it. Before its first showing it is only on its way.
        ShowWindow(h, SW_SHOW);
    }
    if IsIconic(h) != 0 { ShowWindow(h, SW_RESTORE); }
    SetForegroundWindow(h);
    redraw(h);
}

/// Deep mode widens the window to make room for the inspector, so the list itself does not move.
unsafe fn grow(h: HWND, wider: bool) {
    if IsZoomed(h) != 0 { return; }
    let mut r: RECT = std::mem::zeroed();
    GetWindowRect(h, &mut r);
    let work = work_area(h);
    let scale = with(h, |a| a.cv.scale).unwrap_or(GetDpiForWindow(h) as f32 / 96.0);
    let by = (ui::INSPECTOR * scale) as i32;
    let room = work.right - work.left;
    let min = ((MIN_W * scale) as i32).min(room);
    let w = (r.right - r.left + if wider { by } else { -by }).min(room).max(min);
    let x = if wider { r.left.min(work.right - w).max(work.left.min(r.left)) } else { r.left };
    SetWindowPos(h, null_mut(), x, r.top, w, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
}
const MIN_W: f32 = 688.0;
const WIDTH: f32 = 900.0 + ui::RAIL;

/// The theme alone, for setup, which keeps the rest of the file as it is.
fn saved_theme() -> usize { settings_file().and_then(|p| kept(&p).ok()).and_then(|t| THEMES.iter().position(|th| t.lines().any(|l| l.strip_prefix("theme=") == Some(th.id)))).unwrap_or(0) }
/// The language alone: it is needed before there is a window to load the rest into. None: the one of Windows.
fn saved_lang() -> Option<words::Lang> { settings_file().and_then(|p| kept(&p).ok()).and_then(|t| lang_in(&t)) }
/// Anything Saihai does not know, a damaged line for one, counts as not chosen.
fn lang_in(text: &str) -> Option<words::Lang> { text.lines().find_map(|l| l.strip_prefix("lang=")).and_then(words::Lang::from_tag) }
fn save_theme(id: &str) {
    let Some(f) = settings_file() else { return };
    theme_in(f, id);
}
fn theme_in(f: PathBuf, id: &str) {
    // One that cannot be read holds more than a theme.
    let Ok(old) = kept(&f) else { return };
    let rest: String = old.lines().filter(|l| !l.starts_with("theme=")).map(|l| format!("{l}\n")).collect();
    put(f, format!("theme={id}\n{rest}"));
}
/// What the settings file says: nothing when there is none, and an error when it cannot be read just now.
fn kept(f: &std::path::Path) -> std::io::Result<String> {
    match std::fs::read(f) {
        // A damaged one may still have good lines.
        Ok(b) => Ok(String::from_utf8_lossy(&b).into_owned()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(e),
    }
}
/// The settings could not be read when Saihai opened, so what it has now is not the person's own.
static UNREAD: AtomicBool = AtomicBool::new(false);
/// Written beside the old file and safely on the disk before it takes its place: a full disk or a PC that goes off leaves the old one.
fn put(f: PathBuf, text: String) -> bool {
    use std::{io::Write, os::windows::fs::OpenOptionsExt};
    replace::lowered(|| {
        let _ = f.parent().map(std::fs::create_dir_all);
        let new = f.with_extension("new");
        // Nobody else may write into it meanwhile.
        let done = std::fs::OpenOptions::new().write(true).create(true).truncate(true).share_mode(0).open(&new).and_then(|mut o| { o.write_all(text.as_bytes())?; o.sync_all() }).and_then(|()| std::fs::rename(&new, &f)).is_ok();
        if !done { let _ = std::fs::remove_file(&new); }
        done
    }) == Some(true)
}
fn settings_file() -> Option<PathBuf> { Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Saihai").join("settings.txt")) }
fn saved_rect(v: &str) -> Option<R> {
    let mut numbers = v.split(',').map(|s| s.parse::<i32>().ok());
    let (x, y, w, h) = (numbers.next()??, numbers.next()??, numbers.next()??, numbers.next()??);
    if numbers.next().is_some() || w <= 0 || h <= 0 { return None; }
    x.checked_add(w)?;
    y.checked_add(h)?;
    Some(R::new(x, y, w, h))
}

// A small invisible resize border may cross a screen edge. A window whose
// middle has disappeared belongs back on the primary screen.
fn restore_here(r: R, work: RECT) -> Option<R> {
    let (x, y) = (r.x + r.w / 2, r.y + r.h / 2);
    (x >= work.left && x < work.right && y >= work.top && y < work.bottom).then(|| fit(r, work))
}

/// Returns the saved window rectangle and whether it was maximized. A window quit while minimized opens normally:
/// as it was before it was minimized.
fn load(a: &mut App) -> (Option<R>, bool) {
    let (mut rect, mut max) = (None, false);
    let text = settings_file().map_or(Ok(String::new()), |p| kept(&p)).unwrap_or_else(|_| { UNREAD.store(true, Relaxed); String::new() });
    for (k, v) in text.lines().filter_map(|l| l.split_once('=')) {
        match k {
            "lang" => a.lang = words::Lang::from_tag(v),
            "theme" => a.theme = THEMES.iter().position(|t| t.id == v).unwrap_or(0),
            "deep" => a.deep = v == "1",
            // These two are from before every table had its own.
            "sort" => if let Some(c) = v.parse().ok().and_then(|i: usize| COLS[..6].get(i).copied()) { a.grids[0].sort = c; },
            "desc" => a.grids[0].desc = v == "1",
            "table0" | "table1" | "table2" | "table3" | "table4" | "table5" => { let i = (k.as_bytes()[5] - b'0') as usize; a.grids[i] = Grid::load(TABLES[i], v); }
            "table6" => a.grids[6] = Grid::load(TABLES[6], v),
            "top" => a.top = v == "1",
            "tray" => a.tray = v == "1",
            "one" => a.one = v == "1",
            "zoom" => a.zoom = v.parse().unwrap_or(100).clamp(100, 200),
            "gb" => ui::set_gb(v == "1"),
            "exact" => for (e, c) in a.exact.iter_mut().zip(v.chars()) { *e = c == '1'; },
            "gpu" => a.picks[0] = gpu::Pick::load(v),
            "gpumem" => a.picks[1] = gpu::Pick::load(v),
            "span" => a.past.span = match v { "0" => Span::Day, "2" => Span::Month, _ => Span::Week },
            "max" => max = v == "1",
            "rect" => rect = saved_rect(v),
            _ => {}
        }
    }
    // Saved before there was a Network column: it joins the others once, as it would in a new window.
    if text.contains("table0=") && !text.contains("cols=") { for i in [0, 4] { a.grids[i].put(TABLES[i], Col::Net); } }
    (rect, max)
}
unsafe fn save(h: HWND) {
    let mut p: WINDOWPLACEMENT = std::mem::zeroed();
    p.length = size_of::<WINDOWPLACEMENT>() as u32;
    if GetWindowPlacement(h, &mut p) == 0 { return; }
    let r = p.rcNormalPosition;
    // Placement is measured from the work area; the window is created in screen coordinates.
    let mut m: MONITORINFO = std::mem::zeroed();
    m.cbSize = size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST), &mut m);
    let (dx, dy) = (m.rcWork.left - m.rcMonitor.left, m.rcWork.top - m.rcMonitor.top);
    let max = (p.showCmd == SW_SHOWMAXIMIZED as u32 || p.flags & WPF_RESTORETOMAXIMIZED != 0) as u8;
    let text = with(h, |a| format!("theme={}\nlang={}\ncols=2\ndeep={}\ntop={}\ntray={}\none={}\nzoom={}\ngb={}\nexact={}\ngpu={}\ngpumem={}\nspan={}\nmax={max}\nrect={},{},{},{}\n{}", THEMES[a.theme].id, a.lang.map_or("auto", |l| l.tag()), a.deep as u8, a.top as u8, a.tray as u8, a.one as u8, a.zoom, ui::in_gb() as u8, a.exact.map(|e| if e { '1' } else { '0' }).iter().collect::<String>(), a.picks[0].save(), a.picks[1].save(), a.past.span as u8, r.left + dx, r.top + dy, r.right - r.left, r.bottom - r.top, a.grids.iter().enumerate().map(|(i, g)| format!("table{i}={}\n", g.save())).collect::<String>()));
    if let (Some(f), Some(t), false) = (settings_file(), text, UNREAD.load(Relaxed)) {
        put(f, t);
    }
}

unsafe fn frame(h: HWND) -> i32 { let d = GetDpiForWindow(h); GetSystemMetricsForDpi(SM_CYSIZEFRAME, d) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, d) }
fn xy(l: LPARAM) -> (i32, i32) { (l as i16 as i32, (l >> 16) as i16 as i32) }
unsafe fn client(h: HWND, l: LPARAM) -> (i32, i32) { let (x, y) = xy(l); let mut p = POINT { x, y }; ScreenToClient(h, &mut p); (p.x, p.y) }
const TICK: usize = 1;
/// The typing line comes or goes.
const BLINK: usize = 2;
/// Comes after everything that was asked of the window before.
const SETTLED: usize = 3;
/// The starts that wait to hear that this window stays.
static WAITING: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());
const WM_COME: u32 = WM_APP + 2;
/// The answer to `WM_COME` from a window that came. One that is closing answers 0.
const CAME: LRESULT = 0x5341_4902;
const LOCKING: usize = 0x5341_4901;
const LONGEST: usize = 32_767;
/// Opens the page a start asked for.
fn turn_to(a: &mut App, page: usize) { if let Some(p) = match page { 1 => Some(Page::Startup), 2 => Some(Page::Settings), _ => None } { a.act(Act::No); a.go_page(p); } }

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let down = |k: u16| GetKeyState(k as i32) < 0;
    match m {
        // Keep Windows' own side and bottom borders (resizing, shadow, snapping); take over the top.
        WM_NCCALCSIZE => { // either way lp starts with the window rectangle
            let r = lp as *mut RECT;
            let top = (*r).top;
            DefWindowProcW(h, m, wp, lp);
            (*r).top = top + if IsZoomed(h) != 0 { frame(h) } else { 0 };
            return 0;
        }
        WM_NCHITTEST => {
            let d = DefWindowProcW(h, m, wp, lp);
            if d != HTCLIENT as isize { return d; }
            let (x, y) = client(h, lp);
            let mut c: RECT = std::mem::zeroed();
            GetClientRect(h, &mut c);
            let f = frame(h);
            if IsZoomed(h) == 0 && y < f { return if x < f { HTTOPLEFT } else if x >= c.right - f { HTTOPRIGHT } else { HTTOP } as isize; }
            let hit = with(h, |a| (a.at(x, y), y < a.cv.px(40.0) && !a.busy()));
            return match hit { Some((Some(Act::Max), _)) => HTMAXBUTTON, Some((None, true)) => HTCAPTION, _ => HTCLIENT } as isize;
        }
        WM_NCMOUSEMOVE => {
            let (x, y) = client(h, lp);
            if with(h, |a| a.mouse_move(x, y)) == Some(true) { redraw(h); }
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: h, dwHoverTime: 0 };
            TrackMouseEvent(&mut t);
        }
        // Windows 11 shows its snap menu over the maximize button, so clicks on it arrive here.
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if wp == HTMAXBUTTON as usize => { with(h, |a| a.press = Some(Act::Max)); return 0; }
        WM_NCLBUTTONUP if wp == HTMAXBUTTON as usize => { with(h, |a| if a.press.take() == Some(Act::Max) { a.act(Act::Max) }); return 0; }
        WM_NCMOUSELEAVE | WM_MOUSELEAVE => { if with(h, |a| a.mouse_move(-1, -1)) == Some(true) { redraw(h); } return 0; }
        WM_MOUSEMOVE => {
            let (x, y) = xy(lp);
            if with(h, |a| a.mouse_move(x, y)) == Some(true) { redraw(h); }
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            TrackMouseEvent(&mut t);
            return 0;
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => { SetCapture(h); let (x, y) = xy(lp); with(h, |a| a.mouse_down(x, y, m == WM_LBUTTONDBLCLK)); redraw(h); return 0; }
        WM_LBUTTONUP => { let (x, y) = xy(lp); with(h, |a| a.mouse_up(x, y)); ReleaseCapture(); redraw(h); return 0; }
        // Something else took the mouse in the middle of a drag.
        WM_CAPTURECHANGED => { with(h, |a| a.mouse_lost()); redraw(h); return 0; }
        WM_RBUTTONUP => { let (x, y) = xy(lp); with(h, |a| a.mouse_right(x, y)); redraw(h); return 0; }
        WM_MOUSEHWHEEL => { with(h, |a| a.wheel_side((wp >> 16) as i16 as f32 / 120.0)); redraw(h); return 1; }
        WM_MOUSEWHEEL if wp & 4 != 0 => { with(h, |a| a.wheel_side((wp >> 16) as i16 as f32 / -120.0)); redraw(h); return 0; }
        WM_SETCURSOR if lp as u32 & 0xffff == HTCLIENT && with(h, |a| a.sizing()) == Some(true) => { SetCursor(LoadCursorW(null_mut(), IDC_SIZEWE)); return 1; }
        WM_SETCURSOR if lp as u32 & 0xffff == HTCLIENT && with(h, |a| a.over_text()) == Some(true) => { SetCursor(LoadCursorW(null_mut(), IDC_IBEAM)); return 1; }
        // Shift+F10 is the keyboard's right click.
        WM_SYSKEYDOWN if wp as u16 == VK_F10 && down(VK_SHIFT) => { with(h, |a| a.key(VK_APPS as u32, false, false)); redraw(h); return 0; }
        WM_SYSKEYDOWN if lp >> 30 & 1 == 0 && with(h, |a| a.alt_key(wp as u32)) == Some(true) => { redraw(h); return 0; }
        // The same keys again, as letters. Windows would beep.
        WM_SYSCHAR if matches!(wp as u8 | 0x20, b'n' | b'e' | b'v') => return 0,
        WM_MOUSEWHEEL => { with(h, |a| a.wheel((wp >> 16) as i16 as f32 / 120.0)); redraw(h); return 0; }
        WM_KEYDOWN => { with(h, |a| a.key(wp as u32, down(VK_CONTROL), down(VK_SHIFT))); redraw(h); return 0; }
        WM_CHAR => { if let Some(c) = char::from_u32(wp as u32) { with(h, |a| a.typed(c)); redraw(h); } return 0; }
        WM_ACTIVATE => { with(h, |a| a.focused = wp & 0xffff != 0); redraw(h); }
        WM_SETFOCUS => access::front(),
        WM_GETOBJECT => if let Some(r) = access::ask(h, wp, lp) { return r; },
        access::WM_ACCESS => {
            if wp != access::LOOK { with(h, |a| a.told(wp, lp as u64)); redraw(h); }
            access::looked(with(h, |a| { if wp != access::LOOK { a.render(); } a.describe() }));
            return 0;
        }
        WM_TIMER if wp == BLINK => { KillTimer(h, BLINK); redraw(h); return 0; }
        // Windows hands out timers when no message, key or click is left. Had one of them closed the window, this would never
        // come; had one hidden it, whoever started Saihai after that would still see nothing.
        WM_TIMER if wp == SETTLED => {
            KillTimer(h, SETTLED);
            if IsWindowVisible(h) == 0 || IsIconic(h) != 0 { come(h); }
            for pid in std::mem::take(&mut *WAITING.lock().unwrap_or_else(|e| e.into_inner())) { start::answer(pid); }
            return 0;
        }
        WM_TIMER if wp == TICK => {
            // The Performance page is redrawn when its figures arrive, a moment later.
            let list = with(h, |a| { if a.paused { a.hush() } else { a.tick() } a.page != Page::Performance || a.paused });
            SetCoalescableTimer(h, TICK, 1000, None, 32);
            if list != Some(false) { redraw(h); }
            return 0;
        }
        // From a second start. It may have fewer rights than this window, and then it cannot restore it itself.
        WM_COME => {
            if CLOSING.load(Relaxed) { return 0; }
            if wp != 0 { with(h, |a| turn_to(a, wp)); redraw(h); }
            come(h);
            if lp != 0 {
                WAITING.lock().unwrap_or_else(|e| e.into_inner()).push(lp as u32);
                SetTimer(h, SETTLED, USER_TIMER_MINIMUM, None);
            }
            return CAME;
        }
        // The same, with a path. Any program can send this, so it is only ever looked at.
        WM_COPYDATA if lp != 0 => {
            let d = &*(lp as *const windows_sys::Win32::System::DataExchange::COPYDATASTRUCT);
            if d.dwData != LOCKING || d.lpData.is_null() || d.cbData as usize > LONGEST * 2 { return 0; }
            let u: Vec<u16> = std::slice::from_raw_parts(d.lpData as *const u8, d.cbData as usize).chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
            with(h, |a| a.open_locks(&String::from_utf16_lossy(&u)));
            redraw(h);
            return 1;
        }
        WM_TRAY => {
            match lp as u32 & 0xffff {
                NIN_SELECT | KEYSELECT => come(h),
                WM_CONTEXTMENU => {
                    let menu = CreatePopupMenu();
                    AppendMenuW(menu, MF_STRING, 1, wide(words::tr("Open Saihai")).as_ptr());
                    AppendMenuW(menu, MF_STRING, 2, wide(words::tr("Exit")).as_ptr());
                    SetForegroundWindow(h); // or a click elsewhere would not close the menu
                    let (x, y) = xy(wp as LPARAM);
                    let what = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, x, y, 0, h, null());
                    DestroyMenu(menu);
                    match what { 1 => come(h), 2 => { PostMessageW(h, WM_CLOSE, QUIT, 0); } _ => {} }
                }
                _ => {}
            }
            return 0;
        }
        m if m == taskbar_made() => { if AWAY.load(Relaxed) { tray(h, true); } return 0; }
        WM_CLOSE if wp != QUIT && !AWAY.load(Relaxed) && with(h, |a| a.tray) == Some(true) && hide(h) => return 0,
        WM_CLOSE => CLOSING.store(true, Relaxed),
        info::WM_DATA => { if with(h, |a| a.receive()) == Some(true) { redraw(h); } return 0; }
        WM_SIZE => {
            // Minimized: no timer, so no work at all.
            if wp == SIZE_MINIMIZED as usize { KillTimer(h, TICK); return 0; }
            SetTimer(h, TICK, 250, None);
            with(h, |a| { a.maximized = wp == SIZE_MAXIMIZED as usize; a.cv.resize(lp as i32 & 0xffff, (lp >> 16) as i32 & 0xffff); });
            redraw(h);
            return 0;
        }
        WM_DPICHANGED => {
            scaled(h); // first, because it decides how small the window may be
            let r = &*(lp as *const RECT);
            SetWindowPos(h, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            sized(h);
            return 0;
        }
        WM_GETMINMAXINFO => {
            let s = with(h, |a| a.cv.scale).unwrap_or(GetDpiForWindow(h) as f32 / 96.0);
            let w = if with(h, |a| a.deep) == Some(true) { 960.0 } else { MIN_W };
            // A small screen with large scaling has less room than that.
            let work = work_area(h);
            (*(lp as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: ((w * s) as i32).min(work.right - work.left), y: ((360.0 * s) as i32).min(work.bottom - work.top) };
            return 0;
        }
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(h, &mut ps);
            with(h, |a| { a.render(); BitBlt(dc, 0, 0, a.cv.w, a.cv.h, a.cv.dc, 0, 0, SRCCOPY); });
            EndPaint(h, &ps);
            // Once for each time, so nothing runs while there is no such line or the window is out of sight.
            match with(h, |a| a.next_blink()).flatten() { Some(ms) => { SetTimer(h, BLINK, ms.max(10), None); } None => { KillTimer(h, BLINK); } }
            access::drawn(|| with(h, |a| a.describe()));
            return 0;
        }
        // Signing out or shutting down: no other message follows.
        WM_ENDSESSION => { if wp != 0 && !BENCH.load(Relaxed) { save(h); } return 0; }
        WM_DESTROY => { CLOSING.store(true, Relaxed); if AWAY.load(Relaxed) { tray(h, false); } access::close(h); if !BENCH.load(Relaxed) && !AWAY.load(Relaxed) { save(h); } PostQuitMessage(0); return 0; }
        _ => {}
    }
    DefWindowProcW(h, m, wp, lp)
}

static BENCH: AtomicBool = AtomicBool::new(false);
fn ticks(f: FILETIME) -> i64 { (f.dwHighDateTime as i64) << 32 | f.dwLowDateTime as i64 }
/// Milliseconds since Windows created this process.
fn age() -> f64 {
    unsafe {
        let (mut c, mut a, mut b, mut d): (FILETIME, FILETIME, FILETIME, FILETIME) = std::mem::zeroed();
        GetProcessTimes(GetCurrentProcess(), &mut c, &mut a, &mut b, &mut d);
        (sys::now() - ticks(c)) as f64 / 1e4
    }
}

// The UI sends fixed-size orders. A stray word or a missing choice must
// never become an instruction to change the machine.
fn well_formed(args: &[String]) -> bool {
    let window = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()) && s.parse::<usize>().is_ok();
    let text = |s: &str| {
        if s.is_empty() || s.len() % 4 != 0 || !s.bytes().all(|c| c.is_ascii_hexdigit()) { return false; }
        let units = (0..s.len()).step_by(4).map(|i| u16::from_str_radix(&s[i..i+4], 16).unwrap());
        char::decode_utf16(units).all(|c| matches!(c, Ok(ch) if ch != '\0'))
    };
    for (i, arg) in args.iter().enumerate() {
        let valid = match arg.as_str() {
            "--install" => args.len() == 4 && window(&args[1]) && matches!(args[2].as_str(), "0" | "1" | "2") && matches!(args[3].as_str(), "0" | "1"),
            "--remove" => args.len() == 2 && window(&args[1]),
            "--replace" => args.len() == 2 && matches!(args[1].as_str(), "on" | "off"),
            "--startup" => args.len() == 4 && text(&args[3]),
            "--service" => args.len() == 3 && text(&args[2]),
            run::RUN => args.len() == 2 && text(&args[1]),
            _ => continue,
        };
        if i != 0 || !valid { return false; }
    }
    true
}

#[test]
fn incomplete_orders_do_nothing() {
    let accepts = |s: &str| well_formed(&s.split_whitespace().map(String::from).collect::<Vec<_>>());
    for s in ["--install", "--install 0 2", "--install 0 x 1", "--install 0 0 9",
              "--remove", "--remove -1", "--remove 0 more", "--settings --remove 0",
              "--startup on run 004", "--service stop 00410000", "--service stop d800",
              "--run +001", "--replace off extra", "--again --replace on"] {
        assert!(!accepts(s), "{s}");
    }
    for s in ["--settings", "--again", "--remove 0", "--install 15 2 0", "--startup on run 0041",
              "--service stop 690d", "--run d83cdf19", "--replace off"] {
        assert!(accepts(s), "{s}");
    }
}

fn main() {
    // From System32 only, never beside the exe. The linker's flag for this does not cover libraries loaded later.
    unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32); }
    // An empty card reader is no reason for Windows to put up a box.
    unsafe { SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOOPENFILEERRORBOX); }
    let mut args: Vec<String> = std::env::args().collect();
    let instead = replace::instead(&mut args);
    if !well_formed(&args[1..]) { std::process::exit(ERROR_INVALID_PARAMETER as i32); }
    replace::me(); // held from here on
    // Setup speaks as Windows does. Pictures can be drawn in any language: `--lang de`.
    words::speak(args.iter().position(|a| a == "--lang").and_then(|i| args.get(i + 1)).and_then(|t| words::Lang::from_tag(t)));
    if let Some(i) = args.iter().position(|a| a == "--shot") { return shots(PathBuf::from(args.get(i + 1).map_or("shots", |s| s)), args.iter().any(|a| a == "--demo")); }
    let has = |s: &str| args.iter().any(|a| a == s);
    if has(replace::PROVE) || has("--selftest") { std::process::exit(selftest(if has("--selftest") { 0 } else { replace::YES as i32 })); }
    if let Some(i) = args.iter().position(|a| a == "--replace") { std::process::exit(match args.get(i + 1).map(String::as_str) { Some("on") => replace::apply(true), Some("off") => replace::apply(false), _ => 1 } as i32); }
    if let Some(i) = args.iter().position(|a| a == "--startup") { std::process::exit(!startup::from_args(&args[i + 1..]) as i32); }
    if let Some(i) = args.iter().position(|a| a == "--service") { std::process::exit(services::from_args(&args[i + 1..]) as i32); }
    // Helpers that read what Windows does not document: if one ever crashes, it does so quietly.
    if args.get(1).is_some_and(|a| a == "--history" || a == "--network" || a == locks::HELP) { unsafe { SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX); } }
    if args.get(1).is_some_and(|a| a == "--history") { std::process::exit(history::write(&mut std::io::stdout()).is_none() as i32); }
    if args.get(1).is_some_and(|a| a == "--network") { std::process::exit(net::write().is_none() as i32); }
    if args.get(1).is_some_and(|a| a == locks::HELP) { std::process::exit(args.get(2).and_then(|p| locks::write(p)).is_none() as i32); }
    if args.get(1).is_some_and(|a| a == run::RUN) { std::process::exit(run::from_args(&args[2..]) as i32); }
    if let Some(i) = args.iter().position(|a| a == "--shot-setup") { let dir = PathBuf::from(args.get(i + 1).map_or("shots", |s| s)); let _ = std::fs::create_dir_all(&dir); println!("{:.2} ms a frame", setup::window::shots(&dir)); return; }
    if let Some(code) = setup::from_args(&args) { std::process::exit(code as i32); }
    if let Some(m) = std::env::current_exe().ok().and_then(|e| setup::mode(&args[1..], &e)) { std::process::exit(setup::window::run(m, has("--quiet"))); }
    let bench = has("--bench");
    BENCH.store(bench, Relaxed);
    // Windows' notices ask for the Startup page, the 生活 hub for Settings.
    let page = if args.iter().any(|a| a.eq_ignore_ascii_case("/startup")) { 1 } else if has("--settings") { 2 } else { 0 };
    let locking = args.iter().position(|a| a == locks::ASK).map(|i| args.get(i + 1).cloned().unwrap_or_default());
    if has(replace::ORIGINAL) { replace::task_manager(false); return; }
    if instead { if replace::second_hop() { return; } replace::net(); }
    let fail = |s: &str| cfg!(debug_assertions) && std::env::args().collect::<Vec<_>>().windows(2).any(|a| a[0] == "--fail" && a[1] == s); // to test the net
    unsafe {
        // As Task Manager does, so that it still answers when something else has the CPU.
        SetPriorityClass(GetCurrentProcess(), HIGH_PRIORITY_CLASS);
        if fail("crash") { std::ptr::write_volatile(8 as *mut u8, 0); }
        if fail("panic") { panic!("asked to"); }
        if fail("hang") { Sleep(8000); return; }
        let mut h = replace::open_window();
        // Restarting as administrator: wait for the first window to close.
        for _ in 0..100 { if h.is_null() || !has("--again") { break; } Sleep(50); h = replace::open_window(); }
        // From here until the window is there, one start at a time: two that look at the same moment would each find none.
        let turn = if bench { None } else { start::Turn::wait(start::OPENING, start::PATIENCE) };
        if !bench { h = replace::open_window(); }
        let reply = if bench || h.is_null() { None } else { start::Reply::new(GetCurrentProcessId()) };
        // Gone within `n` × 50 ms.
        let gone = |h: HWND, n: u32| { for _ in 0..n { if IsWindow(h) == 0 { return true; } Sleep(50); } IsWindow(h) == 0 };
        // A window that is closing would take the start with it and nothing would open: then this start opens its own,
        // once that one has gone and saved where it was.
        for _ in 0..3 {
            if bench || h.is_null() { break; }
            if IsHungAppWindow(h) != 0 { replace::task_manager(false); return; }
            let mut pid = 0;
            GetWindowThreadProcessId(h, &mut pid);
            AllowSetForegroundWindow(pid);
            if let Some(p) = &locking {
                let u: Vec<u16> = p.encode_utf16().take(LONGEST).collect();
                let d = windows_sys::Win32::System::DataExchange::COPYDATASTRUCT { dwData: LOCKING, cbData: u.len() as u32 * 2, lpData: u.as_ptr() as *mut _ };
                SendMessageTimeoutW(h, WM_COPYDATA, 0, &d as *const _ as LPARAM, SMTO_ABORTIFHUNG, 3000, null_mut());
            }
            let mut said: usize = 0;
            let answered = SendMessageTimeoutW(h, WM_COME, page, if reply.is_some() { GetCurrentProcessId() as LPARAM } else { 0 }, SMTO_ABORTIFHUNG, 3000, &mut said) != 0;
            // A close asked for just before is still to come after this answer: the window must outlast it.
            if answered && said as LRESULT == CAME { if start::stays(reply.as_ref(), if reply.is_some() { 2000 } else { 300 }, || IsWindow(h) != 0) { SetForegroundWindow(h); return; } }
            else if answered { gone(h, 100); }
            // Busy, not closing: as before, it comes when it can.
            else if !gone(h, 20) { PostMessageW(h, WM_COME, page, 0); SetForegroundWindow(h); return; }
            h = replace::open_window();
        }
        replace::use_rights();
        let begun = age();
        if !bench { words::speak(saved_lang()); }
        let mut app = App::new(GetDpiForSystem() as f32 / 96.0);
        let (rect, max) = if bench { app.deep = args.iter().any(|a| a == "--deep"); (None, false) } else { load(&mut app) };
        let mut anim = 1;
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut anim as *mut _ as *mut _, 0);
        app.smooth = anim != 0;
        app.blinks = match GetCaretBlinkTime() { u32::MAX => 0, ms => ms };

        let inst = GetModuleHandleW(null());
        let icon = |w, h| LoadImageW(inst, 1 as *const u16, IMAGE_ICON, GetSystemMetrics(w), GetSystemMetrics(h), LR_SHARED);
        let wc = WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, style: CS_DBLCLKS, lpfnWndProc: Some(proc), hInstance: inst, hIcon: icon(SM_CXICON, SM_CYICON), hIconSm: icon(SM_CXSMICON, SM_CYSMICON), hCursor: LoadCursorW(null_mut(), IDC_ARROW), lpszClassName: CLASS, ..std::mem::zeroed() };
        RegisterClassExW(&wc);
        let s = app.cv.scale;
        let mut work: RECT = std::mem::zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut work as *mut _ as *mut _, 0);
        let (ww, wh) = (work.right - work.left, work.bottom - work.top);
        let (dw, dh) = ((((if app.deep { WIDTH + ui::INSPECTOR } else { WIDTH }) * s) as i32).min(ww), ((640.0 * s) as i32).min(wh));
        // Where it was, unless that screen is gone or has become smaller.
        let r = rect.and_then(|r| {
            let m = MonitorFromRect(&RECT { left: r.x, top: r.y, right: r.right(), bottom: r.bottom() }, MONITOR_DEFAULTTONULL);
            let mut i: MONITORINFO = std::mem::zeroed();
            i.cbSize = size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(m, &mut i) == 0 { return None; }
            restore_here(r, i.rcWork)
        }).unwrap_or(R::new(work.left + (ww - dw) / 2, work.top + (wh - dh) / 2, dw, dh));
        let h = CreateWindowExW(if app.top { WS_EX_TOPMOST } else { 0 }, CLASS, w!("Saihai"), WS_OVERLAPPEDWINDOW | if max { WS_MAXIMIZE } else { 0 }, r.x, r.y, r.w, r.h, null_mut(), null_mut(), inst, null());
        if h.is_null() { if instead { replace::task_manager(false); } return; }
        for m in [WM_COME, WM_TRAY, WM_COPYDATA, taskbar_made()] { ChangeWindowMessageFilterEx(h, m, MSGFLT_ALLOW, null_mut()); }
        let (most, dpi) = zoom_most(h);
        app.zoom_most = most;
        let scale = dpi * app.zoom.min(most.max(100)) as f32 / 100.0;
        if scale != app.cv.scale { app.cv.set_scale(scale); }
        let mut c: RECT = std::mem::zeroed();
        GetClientRect(h, &mut c);
        app.cv.resize(c.right, c.bottom);
        let made = age();
        app.workers = Some(info::Workers::start(h));
        app.tick();
        turn_to(&mut app, page);
        if let Some(p) = &locking { app.open_locks(p); }
        let sampled = age();
        APP.with(|a| *a.borrow_mut() = Some(app));
        // The creation-time minimum did not yet know Deep mode or the saved zoom.
        sized(h);
        frame_colors(h);
        // Windows fades new windows in; skip that so the first frame is simply there.
        let off = 1;
        DwmSetWindowAttribute(h, DWMWA_TRANSITIONS_FORCEDISABLED as u32, &off as *const _ as *const _, 4);
        // Paint before taking focus: focus loads the text input service, which takes ~40 ms.
        ShowWindow(h, SW_SHOWNA);
        UpdateWindow(h);
        replace::shown();
        drop(turn);
        if fail("later") { std::ptr::write_volatile(8 as *mut u8, 0); }
        if fail("freeze") { Sleep(20000); return; }
        if bench {
            let drawn = age();
            DwmFlush();
            println!("start of main {begun:.1} ms, window {made:.1} ms, processes read {sampled:.1} ms, drawn {drawn:.1} ms, on screen {:.1} ms", age());
        }
        SetForegroundWindow(h);
        if bench { println!("ready for typing {:.1} ms", age()); }
        let on = 0;
        DwmSetWindowAttribute(h, DWMWA_TRANSITIONS_FORCEDISABLED as u32, &on as *const _ as *const _, 4);
        let mut b = Bench::new(bench);
        let mut msg: MSG = std::mem::zeroed();
        let mut last = Instant::now();
        loop {
            // Idle: sleep until a message. Scrolling: one frame per screen refresh.
            if with(h, |a| a.moving()) == Some(true) && IsIconic(h) == 0 {
                while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    if msg.message == WM_QUIT { return; }
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                let dt = last.elapsed().as_secs_f32().min(0.05);
                last = Instant::now();
                with(h, |a| a.step(dt));
                redraw(h);
                UpdateWindow(h);
                b.frame(last.elapsed().as_secs_f64() * 1000.0);
                DwmFlush();
                continue;
            }
            if GetMessageW(&mut msg, null_mut(), 0, 0) <= 0 { return; }
            last = Instant::now() - std::time::Duration::from_millis(8);
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
            if bench { b.turn(h); }
        }
    }
}

/// `--bench [--deep] [--perf] [--gpu]`: how long opening took, then scrolling cost, then six idle seconds.
struct Bench { on: bool, t: Instant, stage: u8, frames: Vec<f64>, cycles: u64, tsc: u64 }
impl Bench {
    fn new(on: bool) -> Bench { Bench { on, t: Instant::now(), stage: 0, frames: vec![], cycles: 0, tsc: 0 } }
    fn frame(&mut self, ms: f64) { if self.on { self.frames.push(ms); } }
    unsafe fn turn(&mut self, h: HWND) {
        let used = || { let mut c = 0; QueryProcessCycleTime(GetCurrentProcess(), &mut c); c };
        let tsc = || std::arch::x86_64::_rdtsc();
        match (self.stage, self.t.elapsed().as_millis()) {
            (0, 0..) if with(h, |a| a.names.values().all(|n| !n.title.is_empty())) == Some(true) => {
                println!("every name known {:.1} ms", age());
                self.stage = 1;
            }
            (1, 1500..) => {
                if std::env::args().any(|a| a == "--perf") {
                    with(h, |a| { a.act(Act::Page(Page::Performance)); a.render(); let t = Instant::now(); for _ in 0..50 { a.render(); } println!("Performance page: {:.2} ms to draw", t.elapsed().as_secs_f64() * 20.0); });
                } else { with(h, |a| { if std::env::args().any(|a| a == "--gpu") { for c in [Col::Gpu, Col::GpuMem, Col::Engine] { a.act(Act::Toggle(Table::Procs, c)); } } if a.deep { a.key(VK_DOWN as u32, false, false); } a.wheel(-12.0) }); }
                self.stage = 2;
            }
            (2, 2500..) => {
                let worst = self.frames.iter().copied().fold(0.0, f64::max);
                println!("scrolling: {} frames, average {:.2} ms, worst {worst:.2} ms", self.frames.len(), self.frames.iter().sum::<f64>() / self.frames.len().max(1) as f64);
                (self.cycles, self.tsc, self.stage) = (used(), tsc(), 3);
            }
            (3, 8500..) => {
                let mut m: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
                K32GetProcessMemoryInfo(GetCurrentProcess(), &mut m as *mut _ as *mut _, size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32);
                println!("idle: {:.2}% of one core, private memory {:.1} MB, working set {:.1} MB", (used() - self.cycles) as f64 * 100.0 / (tsc() - self.tsc) as f64, m.PrivateUsage as f64 / 1048576.0, m.WorkingSetSize as f64 / 1048576.0);
                self.stage = 4;
                DestroyWindow(h);
            }
            _ => {}
        }
    }
}

/// Everything opening needs, short of the window: read the processes, draw a frame. Gives up after a minute, with 3.
fn selftest(ok: i32) -> i32 {
    let _ = std::thread::Builder::new().spawn(|| { std::thread::sleep(std::time::Duration::from_secs(60)); std::process::exit(3) });
    let mut a = App::new(1.0);
    a.cv.resize(948, 640);
    a.tick();
    a.render();
    if a.lines.is_empty() || a.cv.pixels().iter().all(|p| *p == 0) { 1 } else { ok }
}

/// `--shot <folder> [--demo]`: draws the main views to PNG files without opening a window.
fn shots(dir: PathBuf, fake: bool) {
    let _ = std::fs::create_dir_all(&dir);
    let mut a = App::new(1.5);
    a.cv.resize(1422, 960);
    let settle = |a: &mut App| for _ in 0..12 { std::thread::sleep(std::time::Duration::from_millis(100)); a.receive(); };
    if fake { demo::fill(&mut a); } else {
        a.workers = Some(info::Workers::start(null_mut()));
        a.tick();
        settle(&mut a);
        a.tick();
        settle(&mut a);
        a.tick();
    }
    let snap = |a: &mut App, name: &str| { a.render(); a.render(); a.cv.png(&dir.join(format!("{name}.png"))); };
    snap(&mut a, "standard");
    a.act(Act::Filter);
    snap(&mut a, "filter");
    for c in "cla".chars() { a.typed(c); }
    snap(&mut a, "filter-typed");
    for i in 1..THEMES.len() { a.theme = i; snap(&mut a, &format!("filter-{}", THEMES[i].id)); }
    a.theme = 0;
    for _ in 0..2 { a.key(VK_ESCAPE as u32, false, false); }
    a.act(Act::Set(ui::Set::One));
    snap(&mut a, "one-list");
    a.act(Act::Set(ui::Set::One));
    a.deep = true;
    a.cv.resize(1422 + 588, 960);
    snap(&mut a, "deep-empty");
    if fake { demo::inspect(&mut a); } else {
        let first = a.lines.iter().find_map(|l| match l { ui::Line::Proc(r) => Some(r.key), _ => None });
        if let Some(k) = first { a.select(k); }
        settle(&mut a);
    }
    for (t, n) in [(info::Tab::Overview, "overview"), (info::Tab::Threads, "threads"), (info::Tab::Modules, "modules"), (info::Tab::Handles, "handles"), (info::Tab::Network, "network")] {
        a.act(Act::Tab(t));
        if !fake { settle(&mut a); a.tick(); }
        snap(&mut a, &format!("deep-{n}"));
    }
    a.act(Act::Tab(info::Tab::Overview));
    for i in 1..THEMES.len() { a.theme = i; snap(&mut a, &format!("theme-{}", THEMES[i].id)); }
    a.theme = 0;
    a.act(Act::Page(Page::Settings));
    snap(&mut a, "settings");
    if fake {
        // Windows could not say who has Task Manager's place: one line, and a way to look again.
        a.set.state = replace::State::Unknown;
        for i in 0..THEMES.len() { a.theme = i; snap(&mut a, &format!("settings-unknown-{}", THEMES[i].id)); }
        // Windows refused to write the value: the longest thing Settings says, on lines of its own.
        (a.set.state, a.set.said) = (replace::State::Off, replace::explain(Some(replace::DENIED), true));
        for i in 0..THEMES.len() { a.theme = i; snap(&mut a, &format!("settings-denied-{}", THEMES[i].id)); }
        (a.set.state, a.set.said, a.theme) = (replace::State::Off, "", 0);
    }
    a.act(Act::Page(Page::Processes));
    a.menu = true;
    snap(&mut a, "menu");
    a.menu = false;
    if fake {
        let k = a.sys.by_pid()[&2100];
        a.select(k);
        a.act(Act::End);
        snap(&mut a, "confirm");
        a.act(Act::No);
        for i in 0..THEMES.len() { a.theme = i; a.fake_end(); snap(&mut a, &format!("end-list-{}", THEMES[i].id)); a.act(Act::No); }
        a.theme = 0;
        demo::perf(&mut a);
        demo::gpu(&mut a);
    } else { for _ in 0..3 { a.tick(); settle(&mut a); } }
    a.act(Act::Page(Page::Performance));
    if !fake { a.tick(); settle(&mut a); }
    for deep in [true, false] {
        a.deep = deep;
        a.cv.resize(if deep { 1422 + 588 } else { 1422 }, 960);
        for i in 0..a.devs.len() { a.act(Act::Dev(i)); snap(&mut a, &format!("perf-{i}{}", if deep { "-deep" } else { "" })); }
    }
    a.act(Act::Page(Page::Startup));
    if fake { demo::startup(&mut a); } else { settle(&mut a); settle(&mut a); }
    snap(&mut a, "startup");
    a.act(Act::Filter);
    for c in "web".chars() { a.typed(c); }
    snap(&mut a, "startup-filter");
    for _ in 0..2 { a.key(VK_ESCAPE as u32, false, false); }
    a.deep = true;
    a.cv.resize(1422 + 588, 960);
    for _ in 0..if fake { a.starts.list.len() } else { 1 } { a.key(0x28, false, false); }
    if !fake { settle(&mut a); }
    snap(&mut a, "startup-deep");
    for i in 1..THEMES.len() { a.theme = i; snap(&mut a, &format!("startup-{}", THEMES[i].id)); }
    a.theme = 0;
    a.deep = false;
    a.cv.resize(1422, 960);
    a.act(Act::Page(Page::Processes));
    for c in [Col::Gpu, Col::GpuMem] { a.act(Act::Toggle(Table::Procs, c)); }
    if fake { demo::gpu(&mut a); } else { for _ in 0..3 { a.tick(); settle(&mut a); } }
    snap(&mut a, "columns");
    a.mouse_right(1000, 170);
    snap(&mut a, "columns-menu");
    a.act(Act::Set(ui::Set::Gb));
    for i in 0..3 { a.act(Act::Set(ui::Set::Exact(i))); }
    a.pop = None;
    snap(&mut a, "columns-gb");
    a.act(Act::Set(ui::Set::Gb));
    for i in 0..3 { a.act(Act::Set(ui::Set::Exact(i))); }
    for i in 1..THEMES.len() { a.theme = i; snap(&mut a, &format!("columns-{}", THEMES[i].id)); }
    a.theme = 0;
    a.act(Act::No);
    a.key(0x24, false, false);
    a.key(0x28, false, false);
    a.key(0x5D, false, false);
    snap(&mut a, "row-menu");
    a.act(Act::No);
    a.act(Act::Page(Page::Details));
    if !fake { settle(&mut a); }
    snap(&mut a, "details");
    for c in [Col::Path, Col::Cmd, Col::Threads, Col::Started] { a.act(Act::Toggle(Table::Details, c)); }
    if !fake { a.tick(); settle(&mut a); }
    a.wheel_side(1.0);
    snap(&mut a, "details-wide");
    a.mouse_right(900, 170);
    snap(&mut a, "details-menu");
    a.act(Act::No);
    if fake { demo::users(&mut a); demo::history(&mut a); }
    for (page, name) in [(Page::Users, "users"), (Page::History, "history")] {
        a.act(Act::Page(page));
        if !fake { for _ in 0..if page == Page::History { 9 } else { 2 } { settle(&mut a); } }
        snap(&mut a, name);
        a.deep = true;
        a.cv.resize(1422 + 588, 960);
        a.key(if page == Page::Users { 0x24 } else { 0x28 }, false, false);
        snap(&mut a, &format!("{name}-deep"));
        for i in 1..THEMES.len() { a.theme = i; snap(&mut a, &format!("{name}-{}", THEMES[i].id)); }
        a.theme = 0;
        if page == Page::Users { a.key(0x5D, false, false); snap(&mut a, "users-menu"); a.act(Act::No); a.act(Act::Leave(true)); snap(&mut a, "users-out"); a.act(Act::No); }
        else { for s in [Span::Day, Span::Month] { a.act(Act::Span(s)); snap(&mut a, &format!("history-{s:?}").to_lowercase()); } }
        a.deep = false;
        a.cv.resize(1422, 960);
    }
    a.act(Act::Page(Page::Details));
    a.key(0x28, false, false);
    a.deep = true;
    a.cv.resize(1422 + 588, 960);
    snap(&mut a, "details-deep");
    a.act(Act::Page(Page::Services));
    if fake { demo::services(&mut a); } else { settle(&mut a); }
    for _ in 0..2 { a.key(0x28, false, false); }
    snap(&mut a, "services-deep");
    a.deep = false;
    a.cv.resize(1422, 960);
    snap(&mut a, "services");
    a.key(0x5D, false, false);
    snap(&mut a, "services-menu");
    a.act(Act::No);
    for i in 1..THEMES.len() { a.theme = i; snap(&mut a, &format!("services-{}", THEMES[i].id)); }
    a.theme = 0;
    for _ in 0..5 { a.key(0x28, false, false); }
    if fake { a.act(Act::Serve(services::Do::Stop)); snap(&mut a, "services-stop"); a.act(Act::No); }
    if fake { demo::links(&mut a); demo::spikes(&mut a); }
    a.mouse_move(-1, -1);
    a.act(Act::Page(Page::Links));
    if !fake { settle(&mut a); }
    snap(&mut a, "links");
    a.act(Act::Page(Page::Processes));
    if fake {
        a.act(Act::Spikes);
        snap(&mut a, "spikes");
        a.fake_run("notepad");
        snap(&mut a, "run");
        a.fake_cores(16);
        snap(&mut a, "cores");
        a.act(Act::No);
        demo::locks(&mut a);
        snap(&mut a, "locks");
        a.act(Act::No);
        for i in 1..THEMES.len() { a.theme = i; a.act(Act::Page(Page::Links)); snap(&mut a, &format!("links-{}", THEMES[i].id)); a.act(Act::Spikes); snap(&mut a, &format!("spikes-{}", THEMES[i].id)); demo::locks(&mut a); snap(&mut a, &format!("locks-{}", THEMES[i].id)); a.act(Act::No); }
        a.theme = 0;
    }
    a.act(Act::Page(Page::Performance));
    a.act(Act::Dev(0));
    a.cv.resize(1440, 960);
    snap(&mut a, "perf-narrow");
    for i in 1..THEMES.len() { a.theme = i; snap(&mut a, &format!("perf-theme-{}", THEMES[i].id)); }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The language is kept, and anything Saihai does not know counts as none.
    #[test]
    fn the_language_is_kept() {
        use words::Lang;
        for l in Lang::ALL { assert_eq!(lang_in(&format!("theme=jin\nlang={}\ntray=1\n", l.tag())), Some(l)); }
        for bad in ["", "theme=jin\n", "lang=auto\n", "lang=\n", "lang=\u{fffd}\u{fffd}\n", "lang=pt-BR\n", "language=de\n"] { assert_eq!(lang_in(bad), None, "{bad:?}"); }
        assert_eq!(lang_in("lang=de-AT"), Some(Lang::De));
        // Setup writes the theme and leaves the language alone.
        let f = std::env::temp_dir().join(format!("saihai language {}", std::process::id())).join("settings.txt");
        assert!(put(f.clone(), "theme=sumi\nlang=ko\ntray=1\n".into()));
        theme_in(f.clone(), "jin");
        assert_eq!(kept(&f).unwrap(), "theme=jin\nlang=ko\ntray=1\n");
        std::fs::remove_dir_all(f.parent().unwrap()).unwrap();
    }
    #[test]
    fn restore_ignores_broken_positions_and_always_shows_rescue() {
        for bad in ["1,2,a,3,4", "0,0,10", "0,0,0,9", "-1,3,4,-1", "2147483647,0,2,8", "0,1,2,2147483647"] {
            assert!(saved_rect(bad).is_none());
        }
        let left = RECT { left: -1920, top: 0, right: 0, bottom: 1040 };
        assert_eq!(restore_here(saved_rect("-1700,100,960,600").unwrap(), left).unwrap().x, -1700);
        assert!(restore_here(saved_rect("-15,100,960,600").unwrap(), left).is_none());
    }

    #[test]
    fn settings_are_never_half_written_or_taken_for_empty() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = std::env::temp_dir().join(format!("saihai settings {}", std::process::id()));
        let f = dir.join("in").join("settings.txt");
        let read = || std::fs::read_to_string(&f).unwrap();
        let alone = || std::fs::read_dir(dir.join("in")).unwrap().count() == 1;
        theme_in(f.clone(), "jin");
        assert_eq!(read(), "theme=jin\n", "there was none");
        assert!(put(f.clone(), "theme=jin\ntray=1\n".into()) && alone());
        theme_in(f.clone(), "sumi");
        assert!(read() == "theme=sumi\ntray=1\n" && alone(), "the rest stays");
        // Another program lets nobody read it for a moment.
        let held = std::fs::OpenOptions::new().read(true).write(true).share_mode(0).open(&f).unwrap();
        assert!(kept(&f).is_err());
        theme_in(f.clone(), "jin");
        drop(held);
        assert_eq!(read(), "theme=sumi\ntray=1\n");
        // It may be read but not replaced: the old one stays whole, and nothing is left beside it.
        let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(&f).unwrap();
        assert!(!put(f.clone(), "x".into()));
        drop(held);
        assert!(read() == "theme=sumi\ntray=1\n" && alone());
        // No room to write: here something else already has the name beside it.
        std::fs::create_dir(f.with_extension("new")).unwrap();
        assert!(!put(f.clone(), "x".into()));
        assert_eq!(read(), "theme=sumi\ntray=1\n", "the old one is untouched until the new one is whole");
        std::fs::write(&f, b"theme=sumi\nrect=\xff\xfe\ntray=1\n").unwrap();
        assert!(kept(&f).unwrap().lines().any(|l| l == "tray=1"), "damaged in one place");
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn a_window_from_a_larger_screen_fits() {
        let work = RECT { left: 0, top: 0, right: 1920, bottom: 1032 };
        let same = |a: R, b: R| assert_eq!((a.x, a.y, a.w, a.h), (b.x, b.y, b.w, b.h));
        same(fit(R::new(-8, 0, 968, 1040), work), R::new(-8, 0, 968, 1040)); // snapped to the left half
        same(fit(R::new(300, 200, 3000, 1800), work), R::new(0, 0, 1920, 1032));
        same(fit(R::new(1900, 900, 900, 640), work), R::new(1020, 392, 900, 640));
    }
}
