// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! Everything on screen: the list, the Deep inspector, and what clicks and keys do to them.
//! Drawn in one pass per change; each thing that can be clicked records its rectangle as it is drawn.
mod dress;
mod history_page;
#[cfg(test)]
mod language_tests;
mod links_page;
mod end_sheet;
mod locks_sheet;
mod net_use;
mod perf_page;
mod services_page;
mod settings_page;
mod sheet;
mod speak;
mod spikes;
mod startup_page;
mod table;
mod users_page;
pub use history_page::{History, Span};
pub use links_page::Links;
pub use net_use::Net;
use net_use::mbps;
pub use perf_page::Page;
pub use settings_page::{Set, Settings};
pub use services_page::Svcs;
pub use startup_page::Starts;
pub use table::{Col, Grid, Pop, Pull, Table, COLS, TABLES};
pub use users_page::Users;

use crate::{gfx::*, words::{self, count, fill, key, num, percent, sentences, tr}, gpu::Gpus, icons as ic, info::*, services::Do, sign::Signed, sys::*, Theme, THEMES};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
    time::Instant,
};

const TITLE: f32 = 40.0;
const BAR: f32 = 44.0;
const HEAD: f32 = 44.0;
const ROW: f32 = 28.0;
const GROUP: f32 = 34.0;
const STATUS: f32 = 28.0;
pub const INSPECTOR: f32 = 392.0;
pub const RAIL: f32 = 48.0;
const TABS: [(Tab, &str); 5] = [(Tab::Overview, key("Overview")), (Tab::Threads, key("Threads")), (Tab::Modules, key("Modules")), (Tab::Handles, key("Handles")), (Tab::Network, key("Network"))];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act { Min, Max, Close, Deep, Pause, End, Themes, Theme(usize), Filter, /** Empties the filter. */ Wipe, Sort(Table, Col), Edge(Table, Col), Slide(Table), Columns(Table), Toggle(Table, Col), Reset(Table), Pick(usize), EndAll, Priority(u32), Go(Page), Folder, Properties, Svc(usize), Serve(Do), User(u32), UserTwist(u32), Leave(bool), Past(usize), Span(Span), Group(Group), Row(Key), Twist(Key), Tab(Tab), Yes, No, Bar(usize), Shade, Page(Page), Dev(usize), Set(Set), Start(usize), StartTurn(Option<usize>), Run, Spikes, /** Something in a sheet. */ Item(usize), Link(u64), Eco(bool), Cores, Dump, /** What belongs to no program in the list. */ Rest, /** Which graphics card a column is about: by its place, or `AUTO`, or `ALL`. */ Card(Col, usize), /** What Saihai speaks. Nothing: as Windows. */ Lang(Option<words::Lang>) }

pub enum After { Quit, Grow(bool), Command(u32), Title, Properties(String), Top(bool), /** The size of everything changed. */ Zoom }
/// Stands for the inside of a dialog, where the other numbers are scroll bars.
const DIALOG: usize = 99;

#[derive(Clone)]
pub struct Row { pub key: Key, depth: i32, kids: usize, open: bool, group: Group, cpu: f32, mem: u64, io: f64, down: f64, up: f64, gpu: f32, gmem: u64, glent: u64, engine: String, threads: u32, handles: u32, status: Status }
pub enum Line { /** With what all of the group uses. */ Head(Group, usize, Row), /** What the totals have and no program in the list does. */ Rest(Row), /** A person, by place, with what all of theirs uses. */ User(usize, Row), Proc(Row) }

#[derive(Default)]
pub struct Named { pub title: String, /** In small letters. */ pub path: String, /** The same as Windows writes it. */ pub file: String, pub company: String, /** Only read for columns that show it. */ pub own: Option<Own>, pub asked: bool, pub services: Vec<String>, pub icon: Option<Arc<Icon>> }

/// What the inspector knows about the selected process.
#[derive(Default)]
pub struct Det {
    pub key: Key,
    pub facts: Option<Box<Facts>>,
    pub signed: Option<Signed>,
    pub threads: Option<HashMap<u32, (String, String)>>,
    pub modules: Option<Option<Vec<Module>>>,
    pub handles: Option<Option<(Vec<Obj>, usize)>>,
    pub network: Option<Vec<Conn>>,
    pub pending: bool,
}
pub struct Confirm { title: String, body: String, /** What the button says. */ verb: &'static str, what: What, yes: bool }
const ENDED: &str = key("That program has already ended.");
pub enum What { End(Vec<Key>, String), Admin, Serve(String, Do), /** A session: sign out, or only disconnect. */ Leave(u32, bool), /** Programs in the way of this file, as in End. */ EndLocks(Vec<Key>, String, String), /** Restart Windows Explorer. */ Explorer(Key), /** Open the folder a file is in. */ Show(String) }

/// One entry in the inspector. What `Bars` begins with is a key, the rest is as it is shown.
enum It { Head(String), Say(Option<(&'static str, u32)>, String), Note(String), Figures, Graph, Kv(&'static str, String, bool), Two(String, String, String), Cores(Vec<f32>, Vec<bool>), Bars(Vec<f32>, u32, &'static str, String) }

pub struct App {
    pub page: Page,
    pub set: Settings,
    pub starts: Starts,
    /// The Performance page's devices, and the id of the chosen one.
    pub devs: Vec<crate::perf::Dev>,
    dev: String,
    cards: R,
    body: R,
    pub cv: Canvas,
    pub sys: Sys,
    pub names: HashMap<Key, Named>,
    pub workers: Option<Workers>,
    pub theme: usize,
    /// The language that was chosen. Nothing: the one of Windows.
    pub lang: Option<words::Lang>,
    pub deep: bool,
    pub paused: bool,
    pub grids: [Grid; 7],
    /// How wide columns must be at least in a language, once measured.
    broads: std::cell::RefCell<HashMap<(u8, u8, u8, u32), f32>>,
    /// How wide the page is, without the rail and the side panel.
    wide: i32,
    pull: Option<Pull>,
    pub pop: Option<Pop>,
    pub svcs: Svcs,
    pub users: Users,
    pub past: History,
    pub links: Links,
    pub spikes: spikes::Spikes,
    sheet: Option<sheet::Sheet>,
    /// The name of the button under the pointer, if it shows only its icon.
    tip: Option<(R, String)>,
    /// How much larger than Windows' scaling everything is, in percent, and the most that fits this screen.
    pub zoom: u32,
    pub zoom_most: u32,
    pub top: bool,
    /// Closing the window leaves Saihai in the notification area.
    pub tray: bool,
    /// All processes in one list, instead of apps, background and Windows apart.
    pub one: bool,
    /// Where the line for everything else was.
    rest_at: usize,
    dress: dress::Dress,
    /// GPU use by process, while a column shows it.
    pub gpu: Option<Gpus>,
    /// Every graphics card, once one was read, and which one the GPU column and the GPU memory column are about.
    pub cards_all: Vec<crate::gpu::Card>,
    pub picks: [crate::gpu::Pick; 2],
    pub net: Net,
    /// Whether the totals for CPU, memory and GPU memory are amounts. Otherwise they are percentages.
    pub exact: [bool; 3],
    pub sel: Option<Key>,
    pub filter: String,
    /// Where typing goes in the filter once it was clicked, in letters. Past its end means there.
    caret: usize,
    /// Where the filter's text starts on screen.
    filter_x: i32,
    /// How long the typing line is there and then not, in milliseconds. Zero: it does not blink.
    pub blinks: u32,
    /// The last key or click: from then on the line is there first.
    used: Instant,
    pub tab: Tab,
    pub det: Det,
    pub open: HashSet<Key>,
    shut: HashSet<Group>,
    pub lines: Vec<Line>,
    tree: Tree,
    order: HashMap<Key, usize>,
    hits: Vec<(R, Act)>,
    /// What Tab has moved the keyboard to. Nothing while the list or page has it.
    ring: Option<Act>,
    /// For screen readers: what the last description can do, and words that are otherwise only drawn.
    spoken: Vec<speak::Spoken>,
    totals: Vec<(Col, String)>,
    side_items: Vec<It>,
    line: String,
    empty: String,
    pub mouse: (i32, i32),
    hot: Option<Act>,
    pub press: Option<Act>,
    moved: Option<Instant>,
    table: R,
    /// The list was out of sight when a row in it was chosen: scroll to it at the next drawing.
    follow: bool,
    side: R,
    /// Scroll position, where it is heading, and the content height: list, side panel, device cards, device, startup apps, services, app history, settings, connections.
    scroll: [(f32, f32, i32); 9],
    drag: Option<(usize, i32, f32)>,
    pub smooth: bool,
    pub confirm: Option<Confirm>,
    pub menu: bool,
    toast: Option<(String, Instant)>,
    pub after: Vec<After>,
    pub maximized: bool,
    pub focused: bool,
    pub me: u32,
}

pub fn commas(n: u64) -> String { words::whole(n) }
/// How much larger than usual everything can be, in percent.
const ZOOMS: [u32; 6] = [100, 110, 125, 150, 175, 200];
thread_local! { /** Whether a gigabyte and more is written as GB. Only the window's thread writes sizes. */ static GB: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
pub fn in_gb() -> bool { GB.get() }
pub fn set_gb(on: bool) { GB.set(on); }
pub fn size(b: u64) -> String {
    let m = b as f64 / 1048576.0;
    if m >= 1024.0 && GB.get() { let g = m / 1024.0; return fill("{n} GB", &[("n", &if g < 99.95 { num(&format!("{g:.1}")) } else { commas(g.round() as u64) })]); }
    fill("{n} MB", &[("n", &if m >= 99.95 { commas(m.round() as u64) } else { num(&format!("{m:.1}")) })])
}
fn pct(c: f32) -> String { percent(c as f64, (c >= 0.05) as usize) }
fn rate(b: f64) -> String { let m = b / 1048576.0; fill("{n} MB/s", &[("n", &if m < 0.05 { "0".into() } else { num(&format!("{m:.1}")) })]) }
pub fn ago(secs: i64) -> String {
    let n = |per: i64| (secs / per) as usize;
    match secs { i64::MIN..=9 => tr("just now").into(), 10..=59 => count("{n} seconds ago", n(1), &[]), 60..=3599 => count("{n} minutes ago", n(60), &[]), 3600..=86399 => count("{n} hours ago", n(3600), &[]), _ => count("{n} days ago", n(86400), &[]) }
}
/// As Task Manager calls the parts of its list.
fn group_name(g: Group) -> &'static str { match g { Group::App => tr("Apps"), Group::Background => tr("Background||processes that have no window, a part of the list"), Group::Windows => tr("Windows||Windows' own processes, a part of the list") } }
fn heat(v: f64, steps: [f64; 4]) -> usize { steps.iter().take_while(|s| v >= **s).count() }

impl App {
    pub fn new(scale: f32) -> App {
        App {
            page: Page::Processes, set: Settings::default(), starts: Starts::default(), devs: vec![], dev: String::new(), cards: R::default(), body: R::default(),
            cv: Canvas::new(scale), sys: Sys::default(), names: HashMap::new(), workers: None, theme: 0, lang: None, deep: false, paused: false, grids: TABLES.map(Grid::new), broads: Default::default(), wide: 0, pull: None, pop: None, svcs: Svcs::default(), users: Users::default(), past: History::default(), links: Links::default(), spikes: Default::default(), sheet: None, tip: None, zoom: 100, zoom_most: 200, top: false, tray: false, one: false, rest_at: 0, dress: Default::default(), gpu: None, net: Net::default(), exact: [false; 3], sel: None, filter: String::new(), caret: usize::MAX, filter_x: 0, blinks: 0, used: Instant::now(),
            tab: Tab::Overview, det: Det::default(), cards_all: vec![], picks: Default::default(), open: HashSet::new(), shut: HashSet::new(), lines: vec![], tree: Tree { roots: vec![], kids: HashMap::new() }, order: HashMap::new(), hits: vec![], ring: None, spoken: vec![], totals: vec![], side_items: vec![], line: String::new(), empty: String::new(),
            mouse: (-1, -1), hot: None, press: None, moved: None, table: R::default(), follow: false, side: R::default(), scroll: [(0.0, 0.0, 0); 9], drag: None, smooth: true, confirm: None, menu: false, toast: None,
            after: vec![], maximized: false, focused: true, me: std::process::id(),
        }
    }
    fn th(&self) -> &'static Theme { &THEMES[self.theme] }
    fn rad(&self, r: f32) -> i32 { if matches!(self.th().id, "netrunner" | "phosphor" | "beige" | "blueprint") { 0 } else { self.cv.px(r) } }
    fn rail(&self) -> i32 { self.cv.px(RAIL) }
    /// Whether the page is one of those that list processes.
    fn listing(&self) -> bool { matches!(self.page, Page::Processes | Page::Details | Page::Users) }
    /// Whether the side panel is about a process.
    fn inspects(&self) -> bool { self.listing() || self.page == Page::Links }
    fn list_table(&self) -> Table { match self.page { Page::Details => Table::Details, Page::Users => Table::Users, _ => Table::Procs } }
    /// Whether typing filters what the page shows.
    fn finds(&self) -> bool { self.listing() || matches!(self.page, Page::Startup | Page::Services | Page::History | Page::Links) }
    /// The filter changed: the pages with lists of their own look again.
    fn refind(&mut self) { self.sort_services(); self.sort_history(); self.sort_links(true); }
    /// Whether the filter was clicked, or reached with Tab.
    fn filtering(&self) -> bool { self.ring == Some(Act::Filter) && !self.busy() }
    fn filter_len(&self) -> usize { self.filter.chars().count() }
    /// Where typing goes. From the list it goes to the end.
    fn filter_at(&self) -> usize { if self.filtering() { self.caret.min(self.filter_len()) } else { self.filter_len() } }
    /// Whether the line that shows where typing goes is there at this moment.
    fn blink(&self) -> bool { self.focused && (self.blinks == 0 || (self.used.elapsed().as_millis() / self.blinks as u128).is_multiple_of(2)) }
    /// In how many milliseconds that line comes or goes, if there is one.
    pub fn next_blink(&self) -> Option<u32> {
        let line = self.filtering() || !self.busy() && !self.filter.is_empty() || self.sheet.as_ref().is_some_and(|s| s.writes());
        (line && self.focused && self.blinks > 0).then(|| self.blinks - (self.used.elapsed().as_millis() % self.blinks as u128) as u32)
    }
    /// Replaces this part of the filter, and what it finds.
    fn refill(&mut self, from: usize, to: usize, with: &str) {
        let mut v: Vec<char> = self.filter.chars().collect();
        let new: Vec<char> = with.chars().filter(|c| !c.is_control()).take(200usize.saturating_sub(v.len() - (to - from))).collect();
        self.caret = from + new.len();
        if from == to && new.is_empty() { return; }
        v.splice(from..to, new);
        self.filter = v.into_iter().collect();
        if !self.listing() { for i in [4, 5, 6, 8] { self.scroll[i].0 = 0.0; self.scroll[i].1 = 0.0; } return self.refind(); }
        self.scroll[0] = (0.0, 0.0, self.scroll[0].2);
        self.arrange(true);
    }
    /// Keys in the filter. Returns whether that was all: up, down and the like go on to the list.
    fn filter_key(&mut self, vk: u32, ctrl: bool, shift: bool) -> bool {
        let (at, n) = (self.filter_at(), self.filter_len());
        match vk {
            0x25 => self.caret = at.saturating_sub(1),
            0x27 => self.caret = (at + 1).min(n),
            0x24 => self.caret = 0,
            0x23 => self.caret = n,
            0x2D if shift => self.refill(at, at, &crate::run::pasted()),
            0x56 if ctrl => self.refill(at, at, &crate::run::pasted()),
            0x2E => if at < n { self.refill(at, at + 1, "") },
            0x0D => self.ring = None,
            0x20 => {} // it comes again as a letter
            _ => return false,
        }
        true
    }
    /// A click in the filter: typing goes on at the nearest letter.
    fn click_filter(&mut self, x: i32) {
        self.act(Act::Filter);
        let (mut near, mut s) = ((self.filter_x - x).abs(), String::new());
        self.caret = 0;
        for (i, c) in self.filter.chars().enumerate() {
            s.push(c);
            let d = (self.filter_x + self.cv.width(F::Body, &s) - x).abs();
            if d > near { break; }
            (near, self.caret) = (d, i + 1);
        }
    }
    /// Whether the pointer is over text that can be typed in.
    pub fn over_text(&self) -> bool { self.at(self.mouse.0, self.mouse.1) == Some(Act::Filter) && !self.busy() }
    /// Whether something is open over the page.
    pub fn busy(&self) -> bool { self.confirm.is_some() || self.menu || self.pop.is_some() || self.sheet.is_some() }
    fn icon_px(&self) -> i32 { self.cv.px(16.0) }

    // ---- data ----

    pub fn tick(&mut self) {
        let list = self.inspects();
        self.sys.refresh(self.sel.filter(|_| list && self.deep && self.tab == Tab::Threads));
        if self.sys.samples > 1 { self.ask_perf(); } // not on the first: opening must not wait for it
        self.names.retain(|k, _| self.sys.procs.contains_key(k));
        let new: Vec<(Key, String)> = self.sys.procs.values().filter(|p| p.key.0 != 0 && !self.names.contains_key(&p.key)).map(|p| (p.key, p.exe.clone())).collect();
        for (k, _) in &new { self.names.insert(*k, Named::default()); }
        if let (Some(w), false) = (&self.workers, new.is_empty()) { w.ask(Ask::Names(new, self.icon_px())); }
        if let Some(k) = self.sel {
            if !self.sys.procs.contains_key(&k) { self.sel = None; if list { self.say(tr("The selected process has ended.").into()); } }
        }
        if self.page == Page::Services { self.load_services(); }
        if self.page == Page::Users { self.load_users(); }
        if self.page == Page::Links { self.load_links(); }
        self.look_spikes(Instant::now());
        self.need();
        self.hush();
        let fresh = match self.tab {
            Tab::Network => true,
            Tab::Threads => self.det.threads.as_ref().is_some_and(|n| self.sys.threads.iter().any(|t| !n.contains_key(&t.tid))),
            _ => false,
        };
        if list && fresh && !self.det.pending { self.ask(); }
        self.arrange(false);
    }
    /// The window is hidden: nothing may go on behind it.
    pub fn rest(&mut self) { self.net.stop(); }
    /// A message has been there long enough.
    pub fn hush(&mut self) { if self.toast.as_ref().is_some_and(|t| t.1.elapsed().as_secs() >= 5) { self.toast = None; } }
    /// The rows of a page are known by their place, and a new list is here: until it is drawn, a click on an old place does nothing.
    fn moved_rows(&mut self, p: Page) -> bool { if self.page == p { self.hits.clear(); self.spoken.clear(); } self.page == p }
    /// Asks for what only some columns show.
    fn need(&mut self) {
        let Some(w) = &self.workers else { return };
        if !self.inspects() { return; }
        if self.shows(&[Col::Gpu, Col::GpuMem, Col::GpuLent, Col::Engine]) { if self.sys.samples > 1 { w.gpu(&self.picks); } } else { self.gpu = None; }
        let net = self.shows(&[Col::Net, Col::Down, Col::Up]) || self.deep && self.tab == Tab::Network && self.sel.is_some();
        if !net { self.net.stop(); } else if self.sys.samples > 1 { self.net.start(w); }
        if !self.shows(&[Col::Cmd, Col::User, Col::Arch, Col::Admin]) { return; }
        let keys: Vec<Key> = self.names.iter_mut().filter_map(|(k, n)| (!std::mem::replace(&mut n.asked, true)).then_some(*k)).collect();
        if !keys.is_empty() { w.later(move || Msg::Own(keys.into_iter().map(|k| (k, own(k))).collect())); }
    }
    pub fn new_scale(&mut self, s: f32) {
        if s == self.cv.scale { return; }
        self.cv.set_scale(s);
        self.ask_names();
    }
    fn ask_names(&mut self) {
        let all = self.sys.procs.values().filter(|p| p.key.0 != 0).map(|p| (p.key, p.exe.clone())).collect();
        if let Some(w) = &self.workers { w.ask(Ask::Names(all, self.icon_px())); }
    }
    /// Asks the worker for whatever the open tab shows.
    fn ask(&mut self) {
        let (true, Some(k)) = (self.deep, self.sel) else { return };
        if self.det.key != k { self.det = Det { key: k, ..Default::default() }; self.scroll[1] = (0.0, 0.0, 0); }
        if let Some(w) = &self.workers {
            self.det.pending = true;
            w.ask(Ask::Detail(k, self.tab, self.sys.threads.iter().map(|t| t.tid).collect()));
        }
    }
    /// The Threads tab needs a sample that includes this process's threads before it can ask for names.
    fn inspect(&mut self) {
        if self.deep && self.tab == Tab::Threads && self.workers.is_some() { self.sys.refresh(self.sel); }
        self.ask();
    }
    /// Takes in what the workers have found. Returns whether any of it is on screen.
    pub fn receive(&mut self) -> bool {
        let Some(w) = &self.workers else { return false };
        let got: Vec<Msg> = w.rx.try_iter().collect();
        let (mut list, mut perf) = (false, false);
        for m in got {
            match m {
                Msg::Perf(d) => { self.devs = d; perf = true; continue; }
                Msg::Replaced(s) => { self.set.waiting = false; self.set.said = s; self.set.state = crate::replace::state(); self.look_back(); list = true; continue; }
                Msg::Restarted(ok) => { self.set.waiting = false; if ok { self.after.push(After::Quit) } list = true; continue; }
                Msg::Startup(v, known) => { self.got_startup(v, known); list |= self.moved_rows(Page::Startup); continue; }
                Msg::Net(h) => { list |= self.net.heard(h, &self.sys); continue; }
                // Once there is something to show, it is drawn with everything else, a moment later.
                Msg::Gpu(g) => { self.cards_all = g.all.clone(); list |= self.gpu.replace(g).is_none(); perf |= self.page == Page::Performance; continue; }
                Msg::Services(v) => { self.got_services(v); list |= self.moved_rows(Page::Services); continue; }
                Msg::Users(v) => { self.got_users(v); list = true; continue; }
                Msg::History(v) => { self.got_history(v); list |= self.moved_rows(Page::History); continue; }
                Msg::HistoryEnd(ok) => { self.history_end(ok); list |= self.page == Page::History; continue; }
                Msg::HistoryIcons(v) => { self.got_icons(v); list |= self.page == Page::History; continue; }
                Msg::Links(v) => { self.got_links(v); list |= self.page == Page::Links; continue; }
                Msg::Locks(n, f) => { self.got_locks(n, f); list = true; continue; }
                Msg::Ran(what, r) => { self.ran(what, r); list = true; continue; }
                Msg::Did(s) => { self.say(s); list = true; continue; }
                Msg::Dumped(name, r) => { self.dumped(name, r); list = true; continue; }
                Msg::Served(why) => { self.done_serving(why); list = true; continue; }
                Msg::Own(v) => { for (k, o) in v { if let Some(n) = self.names.get_mut(&k) { n.own = Some(o); } } list = true; continue; }
                Msg::StartSigned(id, s) => { self.starts.signed = Some((id, s)); list = true; continue; }
                Msg::Turned(why) => { self.turned(why); list = true; continue; }
                _ => {}
            }
            list = true;
            let here = |k: Key| k == self.det.key;
            match m {
                Msg::Names(v) => for n in v {
                    let Some(e) = self.names.get_mut(&n.key) else { continue };
                    if !n.title.is_empty() { e.title = n.title; e.path = n.path; e.file = n.file; e.company = n.company; e.services = n.services; }
                    if n.icon.is_some() { e.icon = n.icon; }
                },
                Msg::Facts(k, f) => if here(k) { self.det.facts = Some(f); },
                Msg::Signed(k, s) => if here(k) { self.det.signed = Some(s); self.det.pending = false; },
                Msg::Threads(k, t) => if here(k) { self.det.threads = Some(t); self.det.pending = false; },
                Msg::Modules(k, t) => if here(k) { self.det.modules = Some(t); self.det.pending = false; },
                Msg::Handles(k, t) => if here(k) { self.det.handles = Some(t); self.det.pending = false; },
                Msg::Network(k, t) => if here(k) { self.det.network = Some(t); self.det.pending = false; },
                _ => {}
            }
        }
        if list { self.arrange(false); }
        list || perf && self.page == Page::Performance
    }
    fn title(&self, k: Key) -> String {
        match self.names.get(&k) {
            Some(n) if !n.title.is_empty() => n.title.clone(),
            _ => self.sys.procs.get(&k).map_or(String::new(), |p| p.exe.trim_end_matches(".exe").to_string()),
        }
    }
    /// Its name in the list: Details goes by the program file.
    fn called(&self, k: Key) -> String { match self.sys.procs.get(&k) { Some(p) if self.page == Page::Details => p.exe.clone(), _ => self.title(k) } }
    /// Rebuilds the visible rows. While the pointer is busy over the list the order holds still,
    /// so a row never slides away from under a click.
    pub fn arrange(&mut self, force: bool) {
        self.tree = tree(&self.sys);
        let hold = !force && self.table.has(self.mouse.0, self.mouse.1) && self.moved.is_some_and(|m| m.elapsed().as_secs() < 3);
        let want = self.filter.to_lowercase();
        let hit = |k: Key| want.is_empty() || self.title(k).to_lowercase().contains(&want) || self.sys.procs[&k].exe.to_lowercase().contains(&want) || k.0.to_string() == want;
        let total = |k: Key, group: Group, depth: i32| {
            let all = self.tree.all(k);
            let open = self.open.contains(&k) || (!want.is_empty() && !hit(k));
            let mut r = self.sum(k, &all, group);
            (r.depth, r.kids, r.open) = (depth, all.len() - 1, open);
            r
        };
        let (sort, desc) = { let g = self.grid(self.list_table()); (g.sort, g.desc) };
        let sorted = |v: Vec<Row>| -> Vec<Row> {
            let mut v: Vec<(table::Rank, Row)> = v.into_iter().map(|r| (self.by(&r, sort), r)).collect();
            v.sort_by(|(x, a), (y, b)| {
                if hold { if let (Some(x), Some(y)) = (self.order.get(&a.key), self.order.get(&b.key)) { return x.cmp(y); } return self.order.contains_key(&b.key).cmp(&self.order.contains_key(&a.key)).then(a.key.cmp(&b.key)); }
                let o = x.cmp(y);
                (if desc { o.reverse() } else { o }).then(b.mem.cmp(&a.mem)).then(a.key.cmp(&b.key))
            });
            v.into_iter().map(|r| r.1).collect()
        };
        let any = |k: Key| want.is_empty() || self.tree.all(k).into_iter().any(&hit);
        let (mut lines, mut rest_at) = (vec![], 0);
        // Rows with whatever is open below them.
        let walk = |roots: Vec<Row>, lines: &mut Vec<Line>| {
            let mut stack: Vec<Row> = roots.into_iter().rev().collect();
            while let Some(mut r) = stack.pop() {
                if r.kids > 0 && r.open {
                    let own = hit(r.key);
                    let kids = self.tree.kids.get(&r.key).into_iter().flatten().filter(|k| own || any(**k)).map(|k| total(*k, r.group, r.depth + 1)).collect();
                    stack.extend(sorted(kids).into_iter().rev());
                    r = Row { depth: r.depth, kids: r.kids, open: true, ..self.sum(r.key, &[r.key], r.group) };
                }
                lines.push(Line::Proc(r));
            }
        };
        if self.page == Page::Users {
            let groups: HashMap<Key, Group> = self.tree.roots.iter().flat_map(|r| self.tree.all(r.0).into_iter().map(|k| (k, r.1))).collect();
            let group = |k: Key| groups.get(&k).copied().unwrap_or(Group::Background);
            for (i, u) in self.users.all.iter().enumerate() {
                let (all, top) = self.session(u.session);
                let Some(first) = all.first() else { continue };
                let top: Vec<Key> = top.into_iter().filter(|k| any(*k)).collect();
                if top.is_empty() { continue; }
                let open = !self.users.shut.contains(&u.session) || !want.is_empty();
                lines.push(Line::User(i, Row { kids: all.len(), open, ..self.sum(*first, &all, Group::Background) }));
                if open { walk(sorted(top.into_iter().map(|k| total(k, group(k), 1)).collect()), &mut lines); }
            }
        } else if self.page == Page::Details {
            let all = self.tree.roots.iter().flat_map(|r| self.tree.all(r.0).into_iter().map(|k| (k, r.1)));
            lines.extend(sorted(all.filter(|k| hit(k.0)).map(|(k, g)| self.sum(k, &[k], g)).collect()).into_iter().map(Line::Proc));
        } else if self.one {
            walk(sorted(self.tree.roots.iter().filter(|r| any(r.0)).map(|r| total(r.0, r.1, 0)).collect()), &mut lines);
            if let Some(r) = self.remains() {
                // Among the others by size, and like them still while the pointer is busy over the list.
                let of = |r: &Row| match sort { Col::Cpu => r.cpu as f64, Col::Mem => r.mem as f64, Col::Net => r.down + r.up, Col::Down => r.down, Col::Up => r.up, _ => -1.0 };
                let end = lines.len();
                rest_at = if hold { self.rest_at.min(end) } else if !desc { end } else { lines.iter().position(|l| matches!(l, Line::Proc(p) if p.depth == 0 && of(p) < of(&r))).unwrap_or(end) };
                lines.insert(rest_at, Line::Rest(r));
            }
        } else {
            for g in [Group::App, Group::Background, Group::Windows] {
            let roots = sorted(self.tree.roots.iter().filter(|r| r.1 == g && any(r.0)).map(|r| total(r.0, g, 0)).collect());
            if roots.is_empty() { continue; }
            let all: Vec<Key> = roots.iter().flat_map(|r| self.tree.all(r.key)).collect();
            lines.push(Line::Head(g, roots.len(), self.sum(all[0], &all, g)));
            if self.shut.contains(&g) && want.is_empty() { continue; }
            walk(roots, &mut lines);
            }
            lines.extend(self.remains().map(Line::Rest));
        }
        self.rest_at = rest_at;
        self.order = lines.iter().enumerate().filter_map(|(i, l)| match l { Line::Proc(r) => Some((r.key, i)), _ => None }).collect();
        self.lines = lines;
        self.scroll[0].2 = self.lines.iter().map(|l| self.line_h(l)).sum::<i32>() + self.cv.px(8.0);
        self.bound();
    }
    /// What the PC uses and no process in the list accounts for, so that everything adds up: interrupts, programs that
    /// came and went between two looks, and memory that is shared or Windows' own.
    fn remains(&self) -> Option<Row> {
        let all: Vec<Key> = self.sys.procs.keys().filter(|k| k.0 != 0).copied().collect();
        let k = *all.first().filter(|_| self.filter.is_empty() && self.sys.samples > 1)?;
        let (s, n) = (self.sum(k, &all, Group::Windows), self.net.total.unwrap_or_default());
        Some(Row { cpu: (self.sys.cpu - s.cpu).max(0.0), mem: self.sys.used.saturating_sub(s.mem), down: (n.0 - s.down).max(0.0), up: (n.1 - s.up).max(0.0), ..s })
    }
    /// A row for `k` that adds up everything in `all`.
    fn sum(&self, k: Key, all: &[Key], group: Group) -> Row {
        let mut r = Row { key: k, depth: 0, kids: 0, open: false, group, cpu: 0.0, mem: 0, io: 0.0, down: 0.0, up: 0.0, gpu: 0.0, gmem: 0, glent: 0, engine: String::new(), threads: 0, handles: 0, status: self.sys.procs[&k].status };
        let mut top = 0.0;
        for p in all.iter().filter_map(|k| self.sys.procs.get(k)) {
            r.cpu += p.cpu; r.mem += p.mem; r.io += p.io_rate; r.threads += p.threads; r.handles += p.handles;
            if p.status == Status::Hung { r.status = Status::Hung; }
            if let Some(f) = self.net.procs.as_ref().and_then(|n| n.get(&p.key.0)) { r.down += f.0; r.up += f.1; }
            let Some(g) = self.gpu.as_ref().and_then(|g| g.procs.get(&p.key.0)) else { continue };
            r.gpu = (r.gpu + g.busy).min(100.0);
            r.gmem += g.mem;
            r.glent += g.lent;
            if g.busy > top { top = g.busy; r.engine = g.engine.clone(); }
        }
        r
    }
    fn line_h(&self, l: &Line) -> i32 { self.cv.px(if matches!(l, Line::Head(..) | Line::Rest(_)) { GROUP } else { ROW }) }

    // ---- scrolling ----

    fn view(&self, i: usize) -> R { [self.table, self.side, self.cards, self.body, self.starts.view, self.svcs.view, self.past.view, self.set.view, self.links.view][i] }
    fn bound(&mut self) {
        for i in 0..self.scroll.len() {
            let max = (self.scroll[i].2 - self.view(i).h).max(0) as f32;
            let s = &mut self.scroll[i];
            s.0 = s.0.clamp(0.0, max);
            s.1 = s.1.clamp(0.0, max);
        }
    }
    pub fn wheel(&mut self, notches: f32) {
        if let Some(s) = &mut self.sheet { return s.wheel(-(notches * 2.0).round() as i32); }
        if self.busy() { return; }
        let i = if self.side.w > 0 && self.mouse.0 >= self.side.x { 1 } else if self.listing() { 0 } else if self.page == Page::Startup { 4 } else if self.page == Page::Services { 5 } else if self.page == Page::History { 6 } else if self.page == Page::Settings { 7 } else if self.page == Page::Links { 8 } else if self.mouse.0 < self.cards.right() { 2 } else { 3 };
        self.scroll[i].1 -= notches * self.cv.px(ROW * 3.0) as f32;
        if !self.smooth { self.scroll[i].0 = self.scroll[i].1; }
        self.bound();
    }
    /// Sideways, for tables wider than the window.
    pub fn wheel_side(&mut self, notches: f32) { if !self.busy() { self.slide((notches * self.cv.px(ROW * 3.0) as f32) as i32); } }
    pub fn moving(&self) -> bool { self.scroll.iter().any(|s| s.0 != s.1) }
    pub fn step(&mut self, dt: f32) {
        for s in &mut self.scroll {
            s.0 += (s.1 - s.0) * (1.0 - (-dt * 20.0).exp());
            if (s.1 - s.0).abs() < 0.5 { s.0 = s.1; }
        }
    }
    fn reveal(&mut self) {
        if self.table.h <= 0 { self.follow = true; return; }
        let mut y = 0;
        for l in &self.lines {
            let h = self.line_h(l);
            if match l { Line::Proc(r) => Some(r.key) == self.sel, Line::User(i, _) => self.users.sel == Some(self.users.all[*i].session), _ => false } {
                let s = &mut self.scroll[0];
                if (y as f32) < s.1 { s.1 = (y - h) as f32 } else if (y + h) as f32 > s.1 + self.table.h as f32 { s.1 = (y + h - self.table.h) as f32 }
                if !self.smooth { s.0 = s.1; }
                break;
            }
            y += h;
        }
        self.bound();
    }

    // ---- actions ----

    fn say(&mut self, s: String) { self.toast = Some((s, Instant::now())); }
    pub fn select(&mut self, k: Key) { self.users.sel = None; if self.sel != Some(k) { self.sel = Some(k); self.inspect(); } }
    fn row(&self) -> Option<&Row> { if !self.listing() { return None; } self.lines.iter().find_map(|l| match l { Line::Proc(r) if Some(r.key) == self.sel => Some(r), _ => None }) }
    fn go(&mut self, by: i32) {
        let rows: Vec<Act> = self.lines.iter().filter_map(|l| match l { Line::Proc(r) => Some(Act::Row(r.key)), Line::User(i, _) => Some(Act::User(self.users.all[*i].session)), _ => None }).collect();
        if rows.is_empty() { return; }
        let on = self.users.sel.map(Act::User).or(self.sel.map(Act::Row));
        let at = rows.iter().position(|r| Some(*r) == on);
        let to = match at { Some(i) => (i as i32).saturating_add(by).clamp(0, rows.len() as i32 - 1) as usize, None if by > 1000 => rows.len() - 1, None => 0 };
        self.act(rows[to]);
        self.reveal();
    }
    fn twist(&mut self, k: Key) { if !self.open.remove(&k) { self.open.insert(k); } self.arrange(true); }
    /// What End task and its like would reach: the chosen row, or the one process behind a connection.
    fn target(&self) -> Option<Row> {
        if self.page != Page::Links { return self.row().cloned(); }
        let k = self.link_key()?;
        Some(self.sum(k, &[k], self.group_of(k)))
    }
    fn group_of(&self, k: Key) -> Group {
        let mut up = k;
        for _ in 0..64 { match self.tree.kids.iter().find(|t| t.1.contains(&up)) { Some(t) => up = *t.0, None => break } }
        self.tree.roots.iter().find(|r| r.0 == up).map_or(Group::Windows, |r| r.1)
    }
    /// A closed row stands for everything inside it.
    fn reach(&self, r: &Row) -> Vec<Key> { if !r.open && !matches!(self.page, Page::Details | Page::Links) { self.tree.all(r.key) } else { vec![r.key] } }
    /// Ends the selected row. A closed row stands for everything inside it, as in Task Manager.
    /// Asks first when that reaches beyond one program, or into Windows itself.
    fn end_task(&mut self, whole: bool) {
        let Some(r) = self.target() else {
            if self.page == Page::Links && self.link_at().is_some() { self.say(tr(ENDED).into()); }
            return;
        };
        if self.page == Page::Links && self.workers.is_some() && gone(r.key) { return self.say(tr(ENDED).into()); }
        // The desktop and taskbar are part of it, so it comes straight back.
        if !whole && self.page != Page::Details && self.is_explorer(r.key) {
            self.confirm = Some(Confirm { title: tr("Restart Windows Explorer?").into(), body: tr("The desktop and taskbar vanish and come back. Open folder windows close.").into(), verb: tr("Restart"), what: What::Explorer(r.key), yes: false });
            return;
        }
        let keys = if whole { self.tree.all(r.key) } else { self.reach(&r) };
        let mut exes: Vec<String> = keys.iter().filter_map(|k| self.sys.procs.get(k)).map(|p| p.exe.clone()).collect();
        exes.sort();
        exes.dedup();
        let title = self.called(r.key);
        if r.group != Group::Windows && exes.len() == 1 && !(whole && keys.len() > 1) { return self.finish(&keys, title); }
        if keys.len() > 1 { return self.ask_end(keys, title, r.group == Group::Windows, None); }
        let body = tr("Windows uses this. Ending it can make the PC unstable or sign you out.").to_string();
        self.confirm = Some(Confirm { title: fill("End {name}?||a program or process, as in End task", &[("name", &title)]), body, verb: tr("End task"), what: What::End(keys, title), yes: false });
    }
    fn finish(&mut self, keys: &[Key], title: String) {
        let (n, why) = end(keys);
        if n == 0 && why == Some(DENIED) && !crate::replace::elevated() {
            self.confirm = Some(Confirm { title: tr("Restart as administrator?").into(), body: fill("{name} runs with more rights than Saihai, so only an administrator can end it. Windows will ask you.", &[("name", &title)]), verb: tr("Restart"), what: What::Admin, yes: false });
            return;
        }
        self.say(match why { None => fill("Ended {name}.", &[("name", &title)]), Some(w) => sentences(&[&if n == 0 { fill("Could not end {name}.", &[("name", &title)]) } else { fill("Ended {n} of {all}.||processes", &[("n", &n), ("all", &keys.len())]) }, tr(w)]) });
        self.sel = None;
        self.tick();
    }
    fn is_explorer(&self, k: Key) -> bool { self.sys.procs.get(&k).is_some_and(|p| p.exe.eq_ignore_ascii_case("explorer.exe")) }
    /// Efficiency mode for the chosen row. Never for Windows' own.
    fn set_eco(&mut self, on: bool) {
        let (Some(r), true) = (self.target().filter(|r| r.group != Group::Windows), self.workers.is_some()) else { return };
        let (name, keys) = (self.called(r.key), self.reach(&r));
        let n = keys.iter().filter(|k| set_eco(**k, on)).count();
        let name: [(&str, &dyn std::fmt::Display); 1] = [("name", &name)];
        self.say(if n == 0 { sentences(&[&fill("{name} stays as it was.", &name), tr(DENIED)]) } else if on { fill("{name} is in efficiency mode: it saves power and lets others go first.", &name) } else { fill("{name} is out of efficiency mode.", &name) });
        self.ask();
    }
    fn dump_it(&mut self) {
        let (Some(r), Some(w)) = (self.target(), &self.workers) else { return };
        let (k, name) = (r.key, self.called(r.key));
        let Some(exe) = self.sys.procs.get(&k).map(|p| p.exe.clone()) else { return };
        let title = name.clone();
        w.later(move || Msg::Dumped(title, dump(k, &exe)));
        self.say(fill("Writing a dump file of {name}…", &[("name", &name)]));
    }
    fn dumped(&mut self, name: String, r: Result<String, String>) {
        match r {
            Err(e) => self.say(e),
            Ok(path) if self.busy() => self.say(fill("The dump file of {name} is ready: {path}", &[("name", &name), ("path", &path)])),
            Ok(path) => { self.toast = None; self.confirm = Some(Confirm { title: fill("Dump file of {name}", &[("name", &name)]), body: fill("It is in {path}. It holds everything the program had in memory, which can include passwords, so only give it to someone you trust.", &[("path", &path)]), verb: tr("Show it"), what: What::Show(path), yes: false }); }
        }
    }
    /// Larger or smaller text and buttons, from the steps that fit this screen. Nothing means back to normal.
    fn set_zoom(&mut self, by: Option<i32>, round: bool) {
        let fits: Vec<u32> = ZOOMS.into_iter().filter(|z| *z <= self.zoom_most.max(100)).collect();
        let at = fits.iter().rposition(|z| *z <= self.zoom).unwrap_or(0) as i32;
        let to = match by { None => 0, Some(b) if round => (at + b) % fits.len() as i32, Some(b) => (at + b).clamp(0, fits.len() as i32 - 1) };
        self.zoom = fits[to as usize];
        self.after.push(After::Zoom);
    }
    /// The file behind the chosen row.
    fn file(&self) -> Option<String> {
        if self.page == Page::Startup { return self.start_path(); }
        if self.page == Page::History { return self.past_path(); }
        self.sel.and_then(|k| self.names.get(&k)).map(|n| n.file.clone()).filter(|f| !f.is_empty())
    }
    /// From one page's chosen row to the same thing on another.
    fn go_to(&mut self, p: Page) {
        match (self.page, p) {
            (_, Page::Services) => return self.go_services(),
            (Page::Services, _) => {
                let Some(k) = self.svc().and_then(|s| self.sys.by_pid().get(&s.pid).copied()) else { return };
                self.go_page(p);
                self.select(k);
            }
            _ => self.go_page(p),
        }
        // Opens whatever the row is folded into.
        let Some(mut k) = self.sel.filter(|_| p == Page::Processes) else { return self.reveal() };
        while let Some(up) = self.tree.kids.iter().find(|t| t.1.contains(&k)).map(|t| *t.0) { if !self.open.insert(up) && up == k { break; } k = up; }
        if let Some(g) = self.tree.roots.iter().find(|r| r.0 == k).map(|r| r.1) { self.shut.remove(&g); }
        self.arrange(true);
        self.reveal();
    }
    pub fn act(&mut self, a: Act) {
        match a {
            Act::Min => self.after.push(After::Command(0xF020)),
            Act::Max => self.after.push(After::Command(if self.maximized { 0xF120 } else { 0xF030 })),
            Act::Close => self.after.push(After::Command(0xF060)),
            Act::Deep => if self.page != Page::Settings { self.deep = !self.deep; self.after.push(After::Grow(self.deep)); match self.page { Page::Processes | Page::Details | Page::Users | Page::Links => self.inspect(), Page::Startup => self.look_startup(), _ => {} } }
            Act::Pause => self.paused = !self.paused,
            Act::End => self.end_task(false),
            Act::Themes => self.menu = !self.menu,
            Act::Theme(i) => { self.theme = i; self.menu = false; self.after.push(After::Title); }
            Act::Page(p) => self.go_page(p),
            Act::Dev(i) => self.pick_dev(i),
            Act::Set(s) => self.change(s),
            Act::Start(i) => self.pick_startup(i),
            Act::StartTurn(i) => self.turn_startup(i),
            Act::Filter => { if !self.finds() { self.go_page(Page::Processes); } (self.ring, self.caret) = (Some(Act::Filter), usize::MAX); }
            Act::Wipe => { if !self.filter.is_empty() { self.filter.clear(); self.arrange(true); self.refind(); } }
            Act::Sort(t, c) => if c == Col::Name { self.sort_by(t, c) } else { self.pull = Some(Pull::Col(t, c, self.mouse.0, false)) },
            Act::Edge(t, c) => self.grab_edge(t, c),
            Act::Slide(t) => self.grab_bar(t),
            Act::Columns(t) => self.columns(t),
            Act::Toggle(t, c) => self.toggle(t, c),
            Act::Reset(t) => self.reset(t),
            Act::Card(c, i) => self.pick_card(c, i),
            Act::Pick(i) => self.pick(i),
            Act::EndAll => self.end_task(true),
            Act::Priority(c) => if let Some(k) = self.sel { let s = if set_priority(k, c) { fill(table::now_has(c), &[("name", &self.called(k))]) } else { sentences(&[tr("Could not change its priority."), tr(DENIED)]) }; self.say(s); self.tick(); },
            Act::Go(p) => self.go_to(p),
            Act::Folder => if let Some(f) = self.file() { show_file(&f) },
            Act::Properties => if let Some(f) = self.file() { self.after.push(After::Properties(f)) },
            Act::Svc(i) => self.pick_service(i),
            Act::Serve(d) => self.serve(d),
            Act::User(s) => self.pick_user(s),
            Act::UserTwist(s) => self.twist_user(s),
            Act::Leave(out) => self.leave(out),
            Act::Past(i) => self.pick_past(i),
            Act::Span(s) => self.set_span(s),
            Act::Group(g) => { if !self.shut.remove(&g) { self.shut.insert(g); } self.arrange(true); }
            Act::Row(k) => self.select(k),
            Act::Twist(k) => self.twist(k),
            Act::Tab(t) => if self.tab != t { self.tab = t; self.scroll[1] = (0.0, 0.0, 0); self.inspect(); },
            Act::Yes => if let Some(c) = self.confirm.take() { match c.what { What::Admin => self.restart_as_admin(), What::End(keys, name) => self.finish(&keys, name), What::EndLocks(keys, name, path) => { self.finish(&keys, name); if self.confirm.is_none() { self.open_locks(&path); } } What::Serve(name, what) => self.served(name, what), What::Leave(s, out) => self.left(s, out), What::Show(f) => show_file(&f), What::Explorer(k) => if let Some(w) = &self.workers { w.later(move || Msg::Did(crate::run::restart_explorer(k).map_or_else(|e| e, |_| tr("Windows Explorer was restarted.").into()))); } } },
            Act::Run => self.open_run(),
            Act::Spikes => self.open_spikes(),
            Act::Item(i) => self.press_item(i),
            Act::Link(l) => self.pick_link(l),
            Act::Eco(on) => self.set_eco(on),
            Act::Lang(l) => self.set_lang(l),
            Act::Cores => self.open_cores(),
            Act::Dump => self.dump_it(),
            Act::Rest => self.say(tr("Interrupts, programs that came and went within a second, and memory Windows uses or programs share.").into()),
            Act::No | Act::Shade => { self.confirm = None; self.menu = false; self.pop = None; self.sheet = None; }
            Act::Bar(i) => if let Some(s) = self.scroll.get(i) { self.drag = Some((i, self.mouse.1, s.0)); },
        }
    }
    pub fn at(&self, x: i32, y: i32) -> Option<Act> { self.hits.iter().rev().find(|h| h.0.has(x, y)).map(|h| h.1) }
    /// Returns whether anything on screen changed.
    pub fn mouse_move(&mut self, x: i32, y: i32) -> bool {
        if (x, y) == self.mouse { return false; }
        self.mouse = (x, y);
        if self.table.has(x, y) || self.links.view.has(x, y) { self.moved = Some(Instant::now()); }
        // "The pointer left" is not a place to drag to.
        if (x, y) == (-1, -1) && (self.pull.is_some() || self.drag.is_some()) { return false; }
        if self.pull.is_some() { return self.pulling(x); }
        if let Some((i, y0, s0)) = self.drag {
            let v = self.view(i).h.max(1) as f32;
            let s = s0 + (y - y0) as f32 * self.scroll[i].2 as f32 / v;
            self.scroll[i].0 = s;
            self.scroll[i].1 = s;
            self.bound();
            return true;
        }
        let hot = self.at(x, y);
        std::mem::replace(&mut self.hot, hot) != hot
    }
    pub fn mouse_down(&mut self, x: i32, y: i32, double: bool) {
        self.mouse = (x, y);
        (self.ring, self.used) = (None, Instant::now());
        match self.at(x, y) {
            Some(Act::Edge(t, c)) if double => self.fit(t, c),
            Some(Act::Filter) => self.click_filter(x),
            Some(Act::Wipe) => { self.act(Act::Wipe); self.act(Act::Filter); }
            Some(a @ (Act::Set(_) | Act::StartTurn(_) | Act::Serve(_) | Act::Leave(_) | Act::Pick(_) | Act::Item(_) | Act::Run | Act::Spikes | Act::End | Act::Yes | Act::No | Act::Min | Act::Max | Act::Close)) => self.press = Some(a),
            Some(Act::User(s)) if double => self.twist_user(s),
            Some(Act::Row(k)) if double => if self.row().is_some_and(|r| r.kids > 0) { self.twist(k) },
            Some(a) => self.act(a),
            None => {}
        }
    }
    pub fn mouse_up(&mut self, x: i32, y: i32) {
        self.drag = None;
        self.let_go();
        if let Some(a) = self.press.take() { if self.at(x, y) == Some(a) { self.act(a); } }
    }
    pub fn typed(&mut self, c: char) {
        self.used = Instant::now();
        if self.sheet.is_some() { return self.sheet_typed(c); }
        if self.busy() { return; }
        // Space presses whatever Tab is on.
        if self.ring.is_some_and(|r| r != Act::Filter) { if c == ' ' || c.is_control() { return; } self.ring = None; }
        let (list, finds) = (self.listing(), self.finds());
        let at = self.filter_at();
        match c {
            ' ' if self.filtering() && self.filter.is_empty() => {}
            ' ' if self.page == Page::Settings || finds && !list && self.filter.is_empty() => return,
            '\u{8}' if finds => if at > 0 { self.refill(at - 1, at, "") },
            // Ctrl+Backspace.
            '\u{7f}' if finds => self.refill(0, at, ""),
            ' ' if list && self.filter.is_empty() || !finds => self.paused = !self.paused,
            c if c.is_control() => return,
            // Typing finds a process from any page without a filter of its own, starting afresh.
            c => { if !finds { self.filter.clear(); self.go_page(Page::Processes); } let at = self.filter_at(); self.refill(at, at, c.encode_utf8(&mut [0; 4])); }
        }
    }
    pub fn key(&mut self, vk: u32, ctrl: bool, shift: bool) {
        self.used = Instant::now();
        if self.sheet.is_some() { return self.sheet_key(vk, ctrl, shift); }
        if let Some(c) = &mut self.confirm {
            match vk {
                0x25 | 0x27 | 0x09 => c.yes = !c.yes,
                0x0D => { let a = if c.yes { Act::Yes } else { Act::No }; self.act(a); }
                0x1B => self.act(Act::No),
                _ => {}
            }
            return;
        }
        if self.menu {
            match vk {
                0x26 => { self.theme = (self.theme + THEMES.len() - 1) % THEMES.len(); self.after.push(After::Title); }
                0x28 => { self.theme = (self.theme + 1) % THEMES.len(); self.after.push(After::Title); }
                // To the other column.
                0x25 | 0x27 => { let n = THEMES.len(); self.theme = (self.theme + n.div_ceil(2)) % n; self.after.push(After::Title); }
                0x0D | 0x1B | 0x20 => self.menu = false,
                _ => {}
            }
            return;
        }
        if self.pop.is_some() { return self.pop_key(vk); }
        if self.ring_key(vk, ctrl, shift) { return; }
        let page = (self.table.h / self.cv.px(ROW).max(1) - 1).max(1);
        match vk {
            0x5D => self.menu_key(),
            0x44 if ctrl => self.act(Act::Deep),
            0x54 if ctrl => self.act(Act::Themes),
            0x48 if ctrl => self.act(Act::Spikes),
            0xBB | 0x6B if ctrl => self.set_zoom(Some(1), false),
            0xBD | 0x6D if ctrl => self.set_zoom(Some(-1), false),
            0x30 | 0x60 if ctrl => self.set_zoom(None, false),
            0x09 if ctrl => self.next_page(shift),
            0xBC if ctrl => self.go_page(Page::Settings),
            0x74 if !self.listing() => { self.tick(); if self.page == Page::Startup { self.load_startup(); } if self.page == Page::History { self.load_history(true); } }
            _ if self.page == Page::Settings => self.settings_key(vk),
            _ if self.page == Page::Startup => self.startup_key(vk),
            _ if self.page == Page::Services => self.services_key(vk),
            _ if self.page == Page::Links => self.links_key(vk, ctrl),
            _ if self.page == Page::History => self.history_key(vk, ctrl),
            // Nothing below may reach the list while it is out of sight, End task least of all.
            _ if !self.listing() => self.perf_key(vk),
            0x31..=0x35 if ctrl && self.deep => self.act(Act::Tab(TABS[vk as usize - 0x31].0)),
            0x1B => self.act(Act::Wipe),
            0x74 => { self.tick(); self.arrange(true); self.inspect(); }
            0x26 => self.go(-1),
            0x28 => self.go(1),
            0x21 => self.go(-page),
            0x22 => self.go(page),
            0x24 => self.go(-100_000),
            0x23 => self.go(100_000),
            0x27 | 0x25 if self.user().is_some() => { let s = self.users.sel.unwrap_or(0); if self.users.shut.contains(&s) == (vk == 0x27) { self.twist_user(s) } else if vk == 0x27 { self.go(1) } }
            0x27 | 0x25 => if let Some((k, kids, open)) = self.row().map(|r| (r.key, r.kids, r.open)) {
                if kids > 0 && open == (vk == 0x25) { self.twist(k) } else if vk == 0x27 && open { self.go(1) } else if kids == 0 { self.slide(if vk == 0x27 { page } else { -page } * 4); }
            },
            0x2E => self.end_task(shift),
            _ => {}
        }
    }

    /// Alt and a letter, as in Task Manager. Returns whether it means something.
    pub fn alt_key(&mut self, vk: u32) -> bool {
        match vk {
            _ if self.busy() => return matches!(vk, 0x4E | 0x45 | 0x56),
            0x4E => self.act(Act::Run),
            // Never from another part of the window, as Delete.
            0x45 => if self.inspects() && self.ring.is_none() { self.end_task(false) },
            0x56 => if let Some(k) = self.target().filter(|_| self.ring.is_none()).map(|r| r.key) { self.set_eco(eco(k) != Some(true)); },
            _ => return false,
        }
        true
    }

    // ---- drawing ----

    fn hit(&mut self, r: R, a: Act) -> bool { self.hits.push((r, a)); self.hot == Some(a) }

    pub fn render(&mut self) {
        let (t, full) = (self.th(), self.cv.full());
        let k1 = self.cv.scale;
        let p = move |v: f32| (v * k1).round() as i32;
        let (title, bar, head, status) = (p(TITLE), p(BAR), p(HEAD), p(STATUS));
        let insp = if self.deep && self.page != Page::Settings { p(INSPECTOR).min(full.w / 2) } else { 0 };
        let (rail, left, list) = (p(RAIL), full.w - insp, self.listing());
        let wide = left - rail;
        self.wide = wide;
        self.hits.clear();
        self.side_items.clear();
        self.empty.clear();
        self.tip = None;
        (self.cards, self.body, self.starts.view, self.svcs.view, self.past.view, self.set.view, self.links.view) = Default::default();
        self.table = if list { R::new(rail, title + bar + head, wide, full.h - title - bar - head - status) } else { R::default() };
        let tabs = title + p(if self.inspects() && self.user().is_none() { 96.0 } else { 54.0 });
        self.side = R::new(left + 1, tabs, (insp - 1).max(0), full.h - tabs - status);
        if list && std::mem::take(&mut self.follow) { self.reveal(); self.scroll[0].0 = self.scroll[0].1; }
        self.bound();
        self.cv.fill(full, t.bg);
        self.cv.fill(R::new(rail, title, wide, full.h - title - status), t.surface);
        if list {
            self.draw_list();
            self.draw_header(R::new(rail, title + bar, wide, head));
        } else {
            let r = R::new(rail, title + bar, wide, full.h - title - bar - status);
            match self.page { Page::Settings => self.draw_settings(r), Page::Startup => self.draw_startup(r), Page::Services => self.draw_services(r), Page::History => self.draw_history(r), Page::Links => self.draw_links(r), _ => self.draw_perf(r) }
        }
        self.draw_bar(R::new(rail, title, wide, bar));
        let rails = R::new(0, title, rail, full.h - title - status);
        self.draw_rail(rails);
        let panel = R::new(left, title, insp, full.h - title - status);
        if insp > 0 { match self.page { Page::Users if self.user().is_some() => self.draw_person(panel), Page::Processes | Page::Details | Page::Users | Page::Links => self.draw_inspector(panel), Page::History => self.draw_past(panel), Page::Startup => self.draw_started(panel), Page::Services => self.draw_served(panel), _ => self.draw_more(panel) } }
        self.draw_status(R::new(0, full.h - status, full.w, status));
        self.draw_title(R::new(0, 0, full.w, title));
        self.draw_rail_label(rails);
        self.draw_tip();
        self.draw_ring();
        if self.menu { self.draw_menu(); }
        if self.pop.is_some() { self.draw_pop(); }
        if self.sheet.is_some() { self.draw_sheet(); }
        if self.confirm.is_some() { self.draw_confirm(); }
        self.hot = self.at(self.mouse.0, self.mouse.1);
    }

    fn draw_title(&mut self, r: R) {
        let t = self.th();
        let k1 = self.cv.scale;
        let p = move |v: f32| (v * k1).round() as i32;
        let (p14, p16, p46) = (p(14.0), p(16.0), p(46.0));
        let rail = p(RAIL);
        let (ground, ink, logo) = self.title_colors();
        if ground != t.bg { self.cv.fill(r, ground); }
        self.cv.text_c(F::Logo, R::new(0, 0, rail, r.h), logo, "采配");
        let caps = r.right() - 3 * p46;
        let f = R::new(rail + p16, p(6.0), p(280.0).min(caps - rail - p16 - p(24.0)), r.h - p(12.0));
        self.draw_motif(R::new(f.right() + p16, 0, caps - f.right() - p16, r.h));
        // Pages with nothing to filter have no box. Typing there still goes to the processes.
        if self.finds() { self.draw_filter(f); } else if self.ring == Some(Act::Filter) { self.ring = None; }
        for (i, (a, s)) in [(Act::Min, ic::MIN), (Act::Max, ic::MAX), (Act::Close, ic::CLOSE)].into_iter().enumerate() {
            let b = R::new(caps + i as i32 * p46, 0, p46, r.h);
            let hot = self.hit(b, a);
            if hot { self.cv.fill(b, if a == Act::Close { t.danger_fill } else { t.surface_raised }); }
            self.cv.icon(s, b.x + (b.w - p14) / 2, (b.h - p14) / 2, p14, if hot && a == Act::Close { t.on_danger } else if hot { t.ink } else { ink });
        }
    }

    fn draw_filter(&mut self, f: R) {
        let t = self.th();
        let k1 = self.cv.scale;
        let p = move |v: f32| (v * k1).round() as i32;
        let (p8, p14) = (p(8.0), p(14.0));
        let (hot, on) = (self.hit(f, Act::Filter), self.filtering());
        let rad = self.rad(6.0);
        self.cv.boxed(f, rad, t.surface_sunken, if on || !self.filter.is_empty() { t.accent } else if hot { t.line_strong } else { t.line });
        if on {
            let d = p(2.0);
            // On a title bar of the same color the outline needs one of its own.
            let edges: &[u32] = if self.title_colors().0 == t.accent { &[t.on_accent, t.accent, t.surface_sunken] } else { &[t.accent, t.surface_sunken] };
            for (i, c) in edges.iter().enumerate() { let d = d * i as i32; self.cv.round(f.inset(d), (rad - d).max(0), *c); }
        }
        self.cv.icon(ic::SEARCH, f.x + p8, f.y + (f.h - p14) / 2, p14, if on { t.ink } else { t.ink_muted });
        let cell = R::new(f.x + p8 + p14 + p8, f.y, f.w - p14 * 2 - p8 * 4, f.h);
        let (all, left) = (self.filter.clone(), self.filter.chars().take(self.filter_at()).collect::<String>());
        let at = self.cv.width(F::Body, &left);
        // Text wider than the box moves along with the line.
        let off = (at + p(3.0) - cell.w).max(0);
        self.filter_x = cell.x - off;
        if all.is_empty() && !on { self.cv.text(F::Body, cell, t.ink_faint, tr("Type to filter")); } else {
            let whole = self.cv.width(F::Body, &all) + p8;
            let old = self.cv.clip(cell);
            self.cv.text(F::Body, R::new(cell.x - off, cell.y, whole, cell.h), t.ink, &all);
            if self.blink() { self.cv.fill(R::new(cell.x - off + at + 1, f.y + p(7.0), p(1.5).max(1), f.h - p(14.0)), t.accent); }
            self.cv.unclip(old);
        }
        if !all.is_empty() {
            let x = R::new(f.right() - p14 - p8 * 2, f.y, p14 + p8 * 2, f.h);
            let hot = self.hit(x, Act::Wipe);
            self.cv.icon(ic::CLOSE, x.x + p8, f.y + (f.h - p14) / 2, p14, if hot { t.ink } else { t.ink_muted });
        }
    }

    /// How much more room the words of the list's own bar take than in English.
    fn stretch(&self) -> f32 {
        if words::lang() == words::Lang::En { return 1.0; }
        // The rest of the bar: icons, gaps, the keys and the switch.
        let rest = 240.0 * self.cv.scale;
        let all = |f: fn(&'static str) -> &'static str| [key("Deep"), key("Pause"), key("End task"), key("Spikes"), key("Run")].into_iter().map(|s| self.cv.width(F::Body, f(s))).sum::<i32>() as f32 + rest;
        (all(tr) / all(|s| s)).max(1.0)
    }
    /// A button; returns the x where it starts, so the next can sit to its left.
    fn button(&mut self, right: i32, y: i32, icon: &'static str, label: &str, key: &str, a: Act, on: bool) -> i32 {
        let t = self.th();
        let (p6, p10, p16, h) = (self.cv.px(6.0), self.cv.px(10.0), self.cv.px(16.0), self.cv.px(30.0));
        let whole = label;
        // A narrow list leaves room for the icons only.
        let (key, more) = (words::keys(key), self.stretch());
        let (label, key) = if self.wide < self.cv.px(450.0 * more) { ("", "") } else if self.wide < self.cv.px(560.0 * more) { (label, "") } else { (label, &*key) };
        let (lw, kw) = (if label.is_empty() { 0 } else { p6 + self.cv.width(F::Body, label) }, if key.is_empty() { 0 } else { self.cv.width(F::Small, key) + p10 });
        let b = R::new(right - (p10 * 2 + p16 + lw + kw), y, p10 * 2 + p16 + lw + kw, h);
        let hot = on && self.hit(b, a);
        let rad = self.rad(6.0);
        if hot { self.cv.round(b, rad, t.surface_raised); }
        if hot && lw == 0 { self.tip = Some((b, if whole.is_empty() { self.name_of(a).map_or(String::new(), |n| n.1) } else { whole.into() })); }
        let ink = if on { t.ink } else { t.line_strong };
        self.cv.icon(icon, b.x + p10, b.y + (h - p16) / 2, p16, ink);
        if lw > 0 { self.cv.text(F::Body, R::new(b.x + p10 + p16 + p6, b.y, lw - p6 + 2, h), ink, label); }
        if kw > 0 { self.cv.text_r(F::Small, R::new(b.x, b.y, b.w - p10, h), if on { t.ink_muted } else { t.line_strong }, key); }
        b.x
    }
    fn draw_tip(&mut self) {
        let Some((b, s)) = self.tip.take().filter(|_| !self.busy()) else { return };
        let t = self.th();
        let w = self.cv.width(F::Body, &s) + self.cv.px(20.0);
        let r = R::new((b.x + (b.w - w) / 2).min(self.cv.w - w), b.bottom() + self.cv.px(4.0), w, self.cv.px(28.0));
        let rad = self.rad(6.0);
        self.cv.boxed(r, rad, t.surface_raised, t.line_strong);
        self.cv.text_c(F::Body, r, t.ink, &s);
    }
    fn draw_switch(&mut self, s: R, on: bool) {
        let t = self.th();
        let (p4, rad, k) = (self.cv.px(4.0), self.rad(9.0), s.h - self.cv.px(8.0));
        self.cv.boxed(s, rad, if on { t.accent } else { t.surface_sunken }, if on { t.accent } else { t.line_strong });
        self.cv.round(R::new(if on { s.right() - k - p4 } else { s.x + p4 }, s.y + p4, k, k), rad, if on { t.on_accent } else { t.ink_muted });
    }
    fn draw_bar(&mut self, r: R) {
        let t = self.th();
        let k1 = self.cv.scale;
        let p = move |v: f32| (v * k1).round() as i32;
        let (p4, p16) = (p(4.0), p(16.0));
        let left = if self.page == Page::Settings { r.right() } else { self.draw_commands(r) };
        let name = perf_page::PAGES.iter().find(|p| p.0 == self.page).map_or("", |p| tr(p.1));
        // Whole or not at all: the rail says it too.
        let room = left - r.x - p16 - p4;
        if self.cv.width(F::Title, name) <= room { self.cv.text(F::Title, R::new(r.x + p16, r.y, room, r.h), t.ink, name); }
    }
    /// The page's buttons, from the right. Returns where they begin.
    fn draw_commands(&mut self, r: R) -> i32 {
        let k1 = self.cv.scale;
        let p = move |v: f32| (v * k1).round() as i32;
        let (p4, sw, sh, more) = (p(4.0), p(34.0), p(18.0), self.stretch());
        let y = r.y + (r.h - p(30.0)) / 2;
        // The Deep switch sits at the end of the list's own bar, so it stays under the pointer when the window grows.
        let s = R::new(r.right() - p(12.0) - sw, r.y + (r.h - sh) / 2, sw, sh);
        let x = self.button(s.x + p4, y, ic::DEEP, tr("Deep"), "Ctrl+D", Act::Deep, true);
        self.hit(s, Act::Deep);
        self.draw_switch(s, self.deep);
        if self.page == Page::Startup {
            let on = self.turn_label();
            return self.button(x - p4, y, ic::STARTUP, if on == Some(false) { tr("Turn on") } else { tr("Turn off") }, "Enter", Act::StartTurn(None), on.is_some());
        }
        if self.page == Page::History { return self.draw_spans(x - p4, y); }
        if self.user().is_some() {
            let x = self.button(x - p4, y, ic::LEAVE, tr("Sign out"), "", Act::Leave(true), true);
            return self.button(x - p4, y, ic::SCREEN, tr("Disconnect||a person's session"), "", Act::Leave(false), true);
        }
        if self.page == Page::Services {
            let up = self.svc().is_some_and(|s| s.running());
            let x = self.button(x - p4, y, ic::RESTART, tr("Restart"), "", Act::Serve(Do::Restart), self.can_serve(Do::Restart));
            let what = if up { Do::Stop } else { Do::Start };
            return self.button(x - p4, y, if up { ic::END } else { ic::PLAY }, if up { tr("Stop||a service") } else { tr("Start||a service") }, "", Act::Serve(what), self.can_serve(what));
        }
        let x = self.button(x - p4, y, if self.paused { ic::PLAY } else { ic::PAUSE }, if self.paused { tr("Resume") } else { tr("Pause") }, if r.w > p(700.0 * more) { "Space" } else { "" }, Act::Pause, true);
        let on = self.target().is_some();
        let x = if self.inspects() { self.button(x - p4, y, ic::END, tr("End task"), if r.w > p(700.0 * more) { "Del" } else { "" }, Act::End, on) } else { x };
        let room = r.w > p(840.0 * more);
        let x = self.button(x - p4, y, ic::SPIKE, if room { tr("Spikes") } else { "" }, "", Act::Spikes, true);
        self.button(x - p4, y, ic::RUN, if room { tr("Run") } else { "" }, if room { "Alt+N" } else { "" }, Act::Run, true)
    }

    /// CPU, memory or GPU memory of the whole PC, as an amount or a percentage.
    fn total(&self, i: usize, exact: bool) -> String {
        let (s, g) = (&self.sys, self.gpu.as_ref().map(|g| g.memory).filter(|m| m.1 > 0));
        match i {
            0 if exact => { let n = s.cpu * s.ncpu / 100.0; num(&if s.ncpu < 100.0 { format!("{n:.1}/{}", s.ncpu) } else { format!("{n:.0}/{}", s.ncpu) }) }
            0 => percent(s.cpu as f64, 0),
            1 if exact => size(s.used),
            1 => percent(s.mem as f64, 0),
            _ => g.map_or("–".into(), |m| if exact { size(m.0) } else { percent(m.0 as f64 * 100.0 / m.1 as f64, 0) }),
        }
    }
    fn draw_header(&mut self, r: R) {
        let (known, io): (_, f64) = (self.sys.samples > 1, self.sys.procs.values().map(|p| p.io_rate).sum());
        let (gpu, totals) = (self.gpu.as_ref().map(|g| g.busy), [0, 1, 2].map(|i| self.total(i, self.exact[i])));
        let (net, lent) = (self.net.total, self.gpu.as_ref().map(|g| g.lent));
        self.draw_head(self.list_table(), r, |c| match c {
            Col::Cpu | Col::Io if !known => "–".into(),
            Col::Cpu => totals[0].clone(),
            Col::Mem => totals[1].clone(),
            Col::Io => rate(io),
            Col::Net | Col::Down | Col::Up => net.map_or("–".into(), |n| mbps(match c { Col::Down => n.0, Col::Up => n.1, _ => n.0 + n.1 })),
            Col::Gpu => gpu.map_or("–".into(), |g| percent(g as f64, 0)),
            Col::GpuMem => totals[2].clone(),
            Col::GpuLent => lent.map_or("–".into(), size),
            _ => String::new(),
        });
    }

    fn draw_list(&mut self) {
        let v = self.table;
        let old = self.cv.clip(v);
        let lines = std::mem::take(&mut self.lines);
        let mut y = v.y - self.scroll[0].0 as i32;
        for l in &lines {
            let h = self.line_h(l);
            if y + h > v.y && y < v.bottom() {
                let r = R::new(v.x, y, v.w, h);
                match l { Line::Head(g, n, sum) => { self.draw_group(r, *g, *n); self.draw_sums(r, sum, false); } Line::Rest(sum) => { self.draw_rest(r); self.draw_sums(r, sum, true); } Line::User(i, row) => self.draw_user(r, *i, row), Line::Proc(row) => self.draw_row(r, row) }
            }
            y += h;
        }
        if lines.is_empty() && self.sys.samples > 0 {
            let s = if self.page == Page::Users && !self.users.loaded { tr("Looking…").into() } else { fill("No process matches “{filter}”. Esc clears the filter.", &[("filter", &self.filter)]) };
            self.draw_empty(v, s);
        }
        self.lines = lines;
        self.cv.unclip(old);
        self.draw_scroll(0);
        self.draw_slide(self.list_table(), v);
    }
    /// What a list with nothing in it says.
    fn draw_empty(&mut self, v: R, s: String) {
        self.cv.text_c(F::Body, R::new(v.x, v.y, v.w, self.cv.px(120.0)), self.th().ink_muted, &s);
        self.empty = s;
    }
    fn draw_group(&mut self, r: R, g: Group, n: usize) {
        let t = self.th();
        let (p12, p16) = (self.cv.px(12.0), self.cv.px(16.0));
        let clipped = r.and(self.table);
        let hot = self.hit(clipped, Act::Group(g));
        let shut = self.shut.contains(&g) && self.filter.is_empty();
        let name = group_name(g);
        let cell = R::new(r.x + p16, r.y + self.cv.px(4.0), r.w - p16 * 2, r.h - self.cv.px(4.0));
        let w = self.cv.text(F::Bold, cell, t.accent_ink, name) + cell.x + self.cv.px(8.0);
        let w = w + self.cv.text(F::Body, R::new(w, cell.y, p16 * 4, cell.h), t.ink_muted, &commas(n as u64));
        if hot || shut { self.cv.icon(if shut { ic::RIGHT } else { ic::DOWN }, w + self.cv.px(6.0), cell.y + (cell.h - p12) / 2, p12, t.ink_muted); }
    }
    fn draw_rest(&mut self, r: R) {
        let (t, p16, p4) = (self.th(), self.cv.px(16.0), self.cv.px(4.0));
        let hot = self.hit(r.and(self.table), Act::Rest);
        self.cv.text(F::Bold, R::new(r.x + p16, r.y + p4, r.w - p16 * 2, r.h - p4), if hot { t.ink } else { t.ink_muted }, tr("Everything else"));
    }
    /// The figures of a whole group, in the columns where adding up means something.
    fn draw_sums(&mut self, r: R, row: &Row, rest: bool) {
        let (t, tb, p8, p4) = (self.th(), self.list_table(), self.cv.px(8.0), self.cv.px(4.0));
        let side = self.beside(tb, r);
        let old = self.cv.clip(side);
        for (c, cr) in self.cols(tb, r) {
            let s = self.sum_of(row, c, rest);
            if !s.is_empty() { self.cv.fill(cr, t.surface); self.cv.text_r(F::Num, R::new(cr.x + p8, cr.y + p4, cr.w - p8 * 2, cr.h - p4), t.ink_muted, &s); }
        }
        self.cv.unclip(old);
    }
    fn sum_of(&self, r: &Row, c: Col, rest: bool) -> String {
        match c {
            Col::Cpu if self.sys.samples > 1 => pct(r.cpu),
            Col::Mem => size(r.mem),
            Col::Net | Col::Down | Col::Up if self.net.procs.is_some() && self.net.total.is_some() => mbps(match c { Col::Down => r.down, Col::Up => r.up, _ => r.down + r.up }),
            Col::Io if !rest && self.sys.samples > 1 => rate(r.io),
            // Programs may use different parts of the GPU, and the total is for the busiest one.
            Col::Gpu if !rest => self.gpu.as_ref().map_or(String::new(), |g| pct(r.gpu.min(g.busy))),
            Col::GpuMem if !rest && self.gpu.is_some() => size(r.gmem),
            Col::GpuLent if !rest && self.gpu.is_some() => size(r.glent),
            _ => String::new(),
        }
    }
    fn draw_row(&mut self, r: R, row: &Row) {
        let t = self.th();
        let k = row.key;
        let (p3, p6, p8, p12) = (self.cv.px(3.0), self.cv.px(6.0), self.cv.px(8.0), self.cv.px(12.0));
        let (clip, sel) = (r.and(self.table), self.sel == Some(k));
        let hot = self.hit(clip, Act::Row(k));
        let back = if sel { t.accent_soft } else if hot { t.surface_raised } else { t.surface };
        self.cv.fill(r, back);
        let flat = self.page == Page::Details;
        let tb = self.list_table();
        let side = self.beside(tb, r);
        for (c, cr) in self.cols(tb, r) {
            match c {
                Col::Name => {
                    let x = r.x + if flat { -self.cv.px(4.0) } else { self.cv.px(10.0) + row.depth.min(8) * self.cv.px(18.0) };
                    if row.kids > 0 {
                        let tw = R::new(x, r.y, self.cv.px(18.0), r.h);
                        let hot = self.hit(tw.and(self.table), Act::Twist(k));
                        self.cv.icon(if row.open { ic::DOWN } else { ic::RIGHT }, x + p3, r.y + (r.h - p12) / 2, p12, if hot { t.ink } else { t.ink_muted });
                    }
                    let s = self.icon_px();
                    let x = x + self.cv.px(20.0);
                    self.draw_icon(k, x, r.y + (r.h - s) / 2, s);
                    let x = x + s + p8;
                    let title = self.called(k);
                    let mut w = self.cv.text(F::Body, R::new(x, r.y, cr.right() - x - p6, r.h), t.ink, &title);
                    if row.kids > 0 && !row.open { w += p6 + self.cv.text(F::Body, R::new(x + w + p6, r.y, cr.right() - x - w - p6 * 2, r.h), t.ink_muted, &format!("({})", row.kids + 1)); }
                    let rest = cr.right() - x - w - p12 - p6;
                    if self.deep && !flat && rest > self.cv.px(48.0) {
                        let exe = self.sys.procs.get(&k).map_or(String::new(), |p| p.exe.clone());
                        self.cv.text(F::Small, R::new(x + w + p12, r.y, rest, r.h), t.ink_muted, &exe);
                    }
                }
                _ => { let old = self.cv.clip(side); self.draw_cell(row, c, cr); self.cv.unclip(old); }
            }
        }
        if sel { self.cv.fill(R::new(r.x, r.y, p3, r.h), t.accent); }
    }
    /// The program's own icon, or its initial on a tile when it has none.
    fn draw_icon(&mut self, k: Key, x: i32, y: i32, s: i32) {
        self.draw_tile(self.names.get(&k).and_then(|n| n.icon.clone()), &self.title(k), x, y, s);
    }
    fn draw_tile(&mut self, icon: Option<Arc<Icon>>, title: &str, x: i32, y: i32, s: i32) {
        let t = self.th();
        if let Some(i) = icon { return self.cv.image(&i, x + (s - i.size) / 2, y + (s - i.size) / 2); }
        let host = fill("Service Host: {service}", &[("service", &"")]);
        let c = title.trim_start_matches(&*host).chars().next().unwrap_or(' ').to_uppercase().to_string();
        let rad = self.rad(4.0);
        self.cv.boxed(R::new(x, y, s, s), rad, t.surface_raised, t.line);
        self.cv.text_c(F::Over, R::new(x, y, s, s), t.ink_muted, &c);
    }
    fn draw_scroll(&mut self, i: usize) {
        let (v, all) = (self.view(i), self.scroll[i].2);
        if all <= v.h || v.h <= 0 { return; }
        let t = self.th();
        let (w, h) = (self.cv.px(4.0), (v.h as i64 * v.h as i64 / all as i64) as i32);
        let h = h.max(self.cv.px(28.0));
        let y = v.y + (self.scroll[i].0 / (all - v.h) as f32 * (v.h - h) as f32) as i32;
        let hot = self.hit(R::new(v.right() - self.cv.px(10.0), y, self.cv.px(10.0), h), Act::Bar(i)) || self.drag.is_some_and(|d| d.0 == i);
        let w = if hot { w * 3 / 2 } else { w };
        self.cv.round(R::new(v.right() - w - self.cv.px(2.0), y, w, h), w / 2, if hot { t.ink_muted } else { t.line_strong });
    }

    fn draw_status(&mut self, r: R) {
        let t = self.th();
        let p16 = self.cv.px(16.0);
        self.cv.fill(R::new(r.x, r.y, r.w, 1), t.line);
        // With its helper, if one is running.
        let mine = self.sys.procs.values().filter(|p| p.key.0 == self.me || p.ppid == self.me && p.exe.eq_ignore_ascii_case("saihai.exe")).fold(None, |a: Option<(f32, u64)>, p| { let a = a.unwrap_or_default(); Some((a.0 + p.cpu, a.1 + p.mem)) });
        let own = mine.map_or(String::new(), |m| fill("Saihai itself: {cpu}, {memory}", &[("cpu", &pct(m.0)), ("memory", &size(m.1))]));
        let name = fill("Theme: {name}", &[("name", &t.name)]);
        let w = self.cv.width(F::Small, &name);
        let b = R::new(r.right() - w - p16 * 2, r.y + 1, w + p16 * 2, r.h - 1);
        let hot = self.hit(b, Act::Themes);
        if hot { self.cv.fill(b, t.surface_raised); }
        self.cv.text_c(F::Small, b, t.ink, &name);
        let ow = self.cv.text_r(F::Small, R::new(b.x - self.cv.px(348.0), r.y, self.cv.px(340.0), r.h), t.ink_muted, &own);
        let l = R::new(p16, r.y, b.x - ow - p16 * 3, r.h);
        match &self.toast {
            Some((s, _)) => { let s = s.clone(); self.cv.text(F::Small, l, t.accent_ink, &s); }
            None => {
                let threads: u32 = self.sys.procs.values().filter(|p| p.key.0 != 0).map(|p| p.threads).sum();
                let n = self.sys.procs.len().saturating_sub(1);
                let mut s = count("{n} processes", n, &[]);
                if self.deep { s = words::list(&[s, count("{n} threads", threads as usize, &[])]); }
                if self.page == Page::Services { s = self.services_line(); }
                if self.page == Page::Users { s = words::list(&[self.users_line(), s]); }
                if self.page == Page::History { s = self.history_line(); }
                if self.page == Page::Links { s = self.links_line(); }
                if self.page == Page::Startup && self.starts.blind() { s = tr("Impact is only shown to an administrator. Settings can restart Saihai as one.").into(); }
                if self.paused { s = fill("{all}. Paused: Space resumes.||all: what the line says otherwise, like 210 processes", &[("all", &s.trim_end_matches(['.', '。']))]); }
                self.cv.text(F::Small, l, t.ink_muted, &s);
                self.line = s;
            }
        }
    }

    fn draw_menu(&mut self) {
        let t = self.th();
        let f = self.cv.full();
        self.hits.clear();
        self.hit(f, Act::Shade);
        let (p6, p10, h, w) = (self.cv.px(6.0), self.cv.px(10.0), self.cv.px(32.0), self.cv.px(190.0));
        // Two columns, so that all of it fits the smallest window.
        let down = THEMES.len().div_ceil(2);
        let b = R::new(f.right() - w * 2 - p6 * 2 - p10, f.bottom() - self.cv.px(STATUS) - p6 - h * down as i32 - p6 * 2, w * 2 + p6 * 2, h * down as i32 + p6 * 2);
        let (rad, small) = (self.rad(8.0), self.rad(4.0));
        self.cv.boxed(b, rad, t.surface_raised, t.line_strong);
        for (i, th) in THEMES.iter().enumerate() {
            let r = R::new(b.x + p6 + (i / down) as i32 * w, b.y + p6 + (i % down) as i32 * h, w, h);
            let hot = self.hit(r, Act::Theme(i));
            if i == self.theme { self.cv.round(r, small, t.accent_soft); } else if hot { self.cv.round(r, small, t.surface); }
            let s = self.cv.px(16.0);
            let y = r.y + (h - s) / 2;
            self.cv.boxed(R::new(r.x + p10, y, s * 2, s), small, th.bg, t.line_strong);
            self.cv.fill(R::new(r.x + p10 + s + p6 / 2, y + s / 4, s / 2, s / 2), th.accent);
            self.cv.text(F::Body, R::new(r.x + p10 * 2 + s * 2, r.y, r.w, h), t.ink, th.name);
        }
    }
    fn draw_confirm(&mut self) {
        let t = self.th();
        let f = self.cv.full();
        let Some(c) = &self.confirm else { return };
        let (title, body, yes, verb, mild) = (c.title.clone(), c.body.clone(), c.yes, c.verb, !matches!(c.what, What::End(..) | What::EndLocks(..) | What::Serve(_, Do::Stop) | What::Leave(_, true)));
        self.hits.clear();
        self.hit(f, Act::Shade);
        self.cv.dim(0, 140);
        let (p20, p8, lh, bh) = (self.cv.px(20.0), self.cv.px(8.0), self.cv.px(19.0), self.cv.px(32.0));
        let w = self.cv.px(420.0).min(f.w - p20 * 2);
        let text = self.cv.wrap(F::Body, &body, w - p20 * 2, 14);
        // A long name takes a second line rather than lose its end: it says what goes.
        let (title, tl) = (self.cv.wrap(F::Title, &title, w - p20 * 2, 2), self.cv.px(24.0));
        let more = tl * (title.len() as i32 - 1).max(0);
        let h = p20 * 2 + self.cv.px(28.0) + more + lh * text.len() as i32 + p20 + bh;
        let b = R::new((f.w - w) / 2, (f.h - h) / 2, w, h);
        let (rad, small) = (self.rad(10.0), self.rad(6.0));
        self.hit(b, Act::Bar(DIALOG)); // a click inside the dialog does not close it
        self.cv.boxed(b, rad, t.surface, t.line_strong);
        for (i, l) in title.iter().enumerate() { self.cv.text(F::Title, R::new(b.x + p20, b.y + p20 + i as i32 * tl, w - p20 * 2, self.cv.px(22.0)), t.ink, l); }
        for (i, l) in text.iter().enumerate() { self.cv.text(F::Body, R::new(b.x + p20, b.y + p20 + self.cv.px(30.0) + more + i as i32 * lh, w - p20 * 2, lh), t.ink_muted, l); }
        let mut x = b.right() - p20;
        for (a, s, fill, ink, on) in [if mild { (Act::Yes, verb, t.accent, t.on_accent, yes) } else { (Act::Yes, verb, t.danger_fill, t.on_danger, yes) }, (Act::No, tr("Cancel"), t.surface_raised, t.ink, !yes)] {
            let bw = self.cv.width(F::Bold, s) + p20 * 2;
            x -= bw;
            let r = R::new(x, b.bottom() - p20 - bh, bw, bh);
            let hot = self.hit(r, a);
            if on { let d = self.cv.px(3.0); self.cv.boxed(R::new(r.x - d, r.y - d, r.w + d * 2, r.h + d * 2), small + d, t.surface, t.focus); }
            self.cv.round(r, small, if hot { blend(t.ink, fill, 24) } else { fill });
            self.bevel(r);
            self.cv.text_c(F::Bold, r, ink, s);
            x -= p8 + self.cv.px(4.0);
        }
    }

    // ---- the inspector ----

    /// What an empty side panel says.
    fn draw_hint(&mut self, r: R, what: &str, why: &str) {
        let t = self.th();
        let (p16, p20, p22) = (self.cv.px(16.0), self.cv.px(20.0), self.cv.px(22.0));
        let mut y = r.y + r.h / 3;
        for (f, c, s) in [(F::Bold, t.ink, what), (F::Body, t.ink_muted, why)] {
            for l in self.cv.wrap(f, s, r.w - p16 * 2, 4) { self.cv.text_c(f, R::new(r.x + p16, y, r.w - p16 * 2, p20), c, &l); y += p22; }
        }
        self.side_items = vec![It::Say(None, sentences(&[what, why]))];
    }
    fn say_signed(&self, s: Option<&Signed>) -> It {
        let t = self.th();
        match s {
            None => It::Say(Some((ic::SHIELD_CHECK, t.ink_faint)), tr("Checking the signature…").into()),
            Some(Signed::By(n)) => It::Say(Some((ic::SHIELD_CHECK, t.ok)), fill("Signed by {name}.", &[("name", &n.trim_end_matches('.'))])),
            Some(Signed::Bad(n)) => It::Say(Some((ic::WARN, t.danger)), fill("Claims to be signed by {name}, but the signature does not check out.", &[("name", n)])),
            Some(Signed::No) => It::Say(Some((ic::WARN, t.warn)), tr("Not signed, so nothing proves who made it.").into()),
            Some(Signed::Unknown) => It::Say(Some((ic::SHIELD_CHECK, t.ink_faint)), tr("The signature could not be checked.").into()),
        }
    }
    fn draw_inspector(&mut self, r: R) {
        let t = self.th();
        let k1 = self.cv.scale;
        let p = move |v: f32| (v * k1).round() as i32;
        let (p16, p20) = (p(16.0), p(20.0));
        self.cv.fill(r, t.bg);
        self.cv.fill(R::new(r.x, r.y, 1, r.h), t.line);
        let Some(k) = self.sel else { return self.draw_hint(r, tr("Pick a process on the left"), tr("to see what it is, who made it and what it is using.||goes on from Pick a process on the left, or is a sentence of its own")) };
        let tile = p(32.0);
        let rad = self.rad(8.0);
        self.cv.boxed(R::new(r.x + p16, r.y + p(10.0), tile, tile), rad, t.surface_raised, t.line);
        let s = self.icon_px();
        self.draw_icon(k, r.x + p16 + (tile - s) / 2, r.y + p(10.0) + (tile - s) / 2, s);
        let x = r.x + p16 + tile + p(12.0);
        let (title, exe) = (self.title(k), self.sys.procs.get(&k).map_or(String::new(), |p| p.exe.clone()));
        self.cv.text(F::Title, R::new(x, r.y + p(6.0), r.right() - x - p16, p(22.0)), t.ink, &title);
        self.cv.text(F::Small, R::new(x, r.y + p(28.0), r.right() - x - p16, p(18.0)), t.ink_muted, &fill("{exe} · PID {id}", &[("exe", &exe), ("id", &k.0)]));
        let (mut x, y, h) = (r.x + p16, r.y + p(60.0), p(34.0));
        // A narrow panel brings them closer together, then makes them smaller.
        let (room, all) = (r.w - p16 * 2, TABS.iter().map(|t| self.cv.width(F::Bold, tr(t.1))).sum::<i32>());
        let (bold, body) = if all + p(10.0) * 4 > room { (F::Small, F::Small) } else { (F::Bold, F::Body) };
        let all = if bold == F::Small { TABS.iter().map(|t| self.cv.width(F::Small, tr(t.1))).sum::<i32>() } else { all };
        let gap = ((room - all) / 4).clamp(p(4.0), p20);
        for (tab, name) in TABS {
            let (name, on) = (tr(name), self.tab == tab);
            let w = self.cv.width(if on { bold } else { body }, name);
            let hot = self.hit(R::new(x - (gap - 1) / 2, y, w + (gap - 1) / 2 * 2, h), Act::Tab(tab));
            self.cv.text(if on { bold } else { body }, R::new(x, y, w + 2, h), if on || hot { t.ink } else { t.ink_muted }, name);
            if on { self.cv.fill(R::new(x, y + h - p(2.0), w, p(2.0)), t.accent); }
            x += w + gap;
        }
        self.cv.fill(R::new(r.x, y + h, r.w, 1), t.line);
        self.draw_items(self.items(k), Some(k));
        self.draw_scroll(1);
    }

    fn draw_items(&mut self, items: Vec<It>, k: Option<Key>) {
        let k = k.unwrap_or_default();
        let t = self.th();
        let v = self.side;
        let k1 = self.cv.scale;
        let p = move |v: f32| (v * k1).round() as i32;
        let (p8, p16, lh) = (p(8.0), p(16.0), p(19.0));
        let (x, w) = (v.x + p16, v.w - p16 * 2);
        // As wide as the longest name in it.
        let kv = items.iter().filter_map(|i| match i { It::Kv(l, ..) => Some(self.cv.width(F::Body, l) + p(10.0)), _ => None }).max().unwrap_or(0).min(w * 45 / 100).max(p(96.0));
        let top = v.y - self.scroll[1].0 as i32;
        let mut y = top + p8;
        let old = self.cv.clip(v);
        for it in &items {
            match it {
                It::Head(s) => { self.cv.text(F::Bold, R::new(x, y + p(10.0), w, lh), t.accent_ink, s); y += p(34.0); }
                It::Say(icon, s) => {
                    let pad = if icon.is_some() { p(24.0) } else { 0 };
                    if let Some((i, c)) = icon { self.cv.icon(i, x, y + p(2.0), p16, *c); }
                    for l in self.cv.wrap(F::Body, s, w - pad, 4) { self.cv.text(F::Body, R::new(x + pad, y, w - pad, lh), t.ink, &l); y += lh; }
                    y += p(6.0);
                }
                It::Note(s) => { for l in self.cv.wrap(F::Body, s, w, 30) { self.cv.text(F::Body, R::new(x, y + p(4.0), w, lh), t.ink_muted, &l); y += lh; } y += p8; }
                It::Figures => {
                    let Some(pr) = self.sys.procs.get(&k) else { continue };
                    let f = [(tr("CPU"), if self.sys.samples < 2 { "–".into() } else { pct(pr.cpu) }), (tr("Memory"), size(pr.mem)), (tr("Threads"), commas(pr.threads as u64)), (tr("Handles"), commas(pr.handles as u64))];
                    let mut fx = x;
                    for (i, (l, s)) in f.iter().enumerate() {
                        let fw = w * [22, 34, 20, 24][i] / 100;
                        self.cv.text(F::Big, R::new(fx, y + p(4.0), fw, p(26.0)), t.ink, s);
                        self.cv.text(F::Small, R::new(fx, y + p(30.0), fw, p(16.0)), t.ink_muted, l);
                        fx += fw;
                    }
                    y += p(56.0);
                }
                It::Graph => {
                    let hist: Vec<f32> = self.sys.procs.get(&k).map_or(vec![], |p| p.hist.iter().copied().collect());
                    let peak = hist.iter().copied().fold(0.0, f32::max);
                    let max = [1.0, 5.0, 10.0, 25.0, 50.0, 100.0].into_iter().find(|m| peak <= *m).unwrap_or(100.0);
                    let g = R::new(x, y, w, p(72.0));
                    let rad = self.rad(6.0);
                    self.well(g, rad);
                    for i in 1..4 { self.cv.fill(R::new(g.x + 1, g.y + g.h * i / 4, g.w - 2, 1), t.graph_grid); }
                    self.cv.graph(g.inset(p(1.0).max(1)), &hist, 60, max, t.cpu, true, self.glow());
                    let tw = self.cv.text_r(F::Small, R::new(g.x, g.bottom() + p(2.0), g.w, p(16.0)), t.ink_muted, &fill("top of graph: {n}", &[("n", &percent(max as f64, 0))]));
                    self.cv.text(F::Small, R::new(g.x, g.bottom() + p(2.0), g.w - tw - p8, p(16.0)), t.ink_muted, tr("CPU, last minute"));
                    y += p(96.0);
                }
                It::Bars(n, tone, from, sum) => y += self.draw_bars(x, y, w, n, *tone, from, sum),
                It::Cores(c, slow) => y += self.draw_cores(x, y, w, c, slow) + p8,
                It::Kv(l, s, code) => {
                    self.cv.text(F::Body, R::new(x, y, kv, lh), t.ink_muted, l);
                    let f = if *code { F::Code } else { F::Body };
                    for l in self.cv.wrap(f, s, w - kv, 10) { self.cv.text(f, R::new(x + kv, y, w - kv, lh), t.ink, &l); y += lh; }
                    y += p(6.0);
                }
                It::Two(a, b, c) => {
                    if y + p(40.0) > v.y && y < v.bottom() {
                        let rw = if c.is_empty() { 0 } else { self.cv.text_r(F::Num, R::new(x, y, w, lh), t.ink, c) + p8 };
                        self.cv.text(F::Body, R::new(x, y, w - rw, lh), t.ink, a);
                        let b = self.cv.short(F::Small, b, w);
                        self.cv.text(F::Small, R::new(x, y + p(17.0), w, p(17.0)), t.ink_muted, &b);
                    }
                    y += p(42.0);
                }
            }
        }
        self.cv.unclip(old);
        self.side_items = items;
        self.scroll[1].2 = y - top + p16;
        self.bound();
    }

    /// What the open tab says, most useful first.
    fn items(&self, k: Key) -> Vec<It> {
        let t = self.th();
        let d = &self.det;
        let wait = || vec![It::Note(tr("Looking…").into())];
        let denied = |what: &str| vec![It::Note(what.into())];
        if d.key != k { return wait(); }
        let mut v = vec![];
        match self.tab {
            Tab::Overview => {
                let Some(pr) = self.sys.procs.get(&k) else { return v };
                let when = ago((now() - k.1) / 10_000_000);
                v.push(It::Say(None, match self.sys.parent(pr, &self.sys.by_pid()) {
                    Some(q) => fill("Started {when} by {program}.", &[("when", &when), ("program", &self.sys.procs[&q].exe)]),
                    None => fill("Started {when}. The program that started it has closed.", &[("when", &when)]),
                }));
                let Some(f) = &d.facts else { v.push(It::Note(tr("Looking…").into())); v.push(It::Figures); v.push(It::Graph); return v };
                let me = f.user.eq_ignore_ascii_case(&std::env::var("USERNAME").unwrap_or_default());
                let who = match f.elevated {
                    _ if f.user.is_empty() => key("Windows only says who runs it to an administrator."),
                    Some(true) if me => key("Runs as you, with administrator rights."), Some(false) if me => key("Runs as you, without administrator rights."), None if me => key("Runs as you."),
                    Some(true) => key("Runs as {user}, with administrator rights."), Some(false) => key("Runs as {user}, without administrator rights."), None => key("Runs as {user}."),
                };
                v.push(It::Say(None, fill(who, &[("user", &f.user)])));
                v.push(self.say_signed(d.signed.as_ref()));
                match pr.status {
                    Status::Hung => v.push(It::Say(Some((ic::WARN, t.danger)), tr("Not responding: its window has stopped answering Windows.").into())),
                    Status::Suspended => v.push(It::Say(None, tr("Suspended: Windows has paused it to save power.").into())),
                    Status::None => {}
                }
                if f.eco { v.push(It::Say(None, tr("In efficiency mode: it saves power and lets others go first.").into())); }
                v.push(It::Figures);
                v.push(It::Graph);
                if let Some(r) = self.row().filter(|r| r.kids > 0 && !r.open) {
                    v.push(It::Note(count("These figures are for this process alone. Its row in the list adds the {n} processes inside it.", r.kids, &[])));
                }
                let services = self.names.get(&k).map_or(&[][..], |n| &n.services);
                if !services.is_empty() { v.push(It::Head(tr("Services it runs").into())); v.extend(services.iter().map(|s| It::Say(None, s.clone()))); }
                v.push(It::Head(tr("File").into()));
                let mut kv = |l, s: &str, code| if !s.is_empty() { v.push(It::Kv(l, s.to_string(), code)) };
                kv(tr("Made by"), &f.file.company, false);
                kv(tr("Version"), &f.file.version, false);
                kv(tr("Type"), tr(f.arch), false);
                kv(tr("Trust level"), tr(f.integrity), false);
                kv(tr("Location"), &f.path, true);
                kv(tr("Started with||the command line"), &f.cmd, true);
            }
            Tab::Threads => {
                let Some(names) = &d.threads else { return wait() };
                let mut all: Vec<&Thread> = self.sys.threads.iter().collect();
                all.sort_by(|a, b| b.cpu.total_cmp(&a.cpu).then(a.tid.cmp(&b.tid)));
                let busy = all.iter().filter(|t| t.cpu >= 0.005).count();
                for (i, t) in all.iter().enumerate() {
                    if i == 0 && busy > 0 { v.push(It::Head(fill("Busy ({n})", &[("n", &commas(busy as u64))]))); }
                    if i == busy { v.push(It::Head(fill("Idle ({n})", &[("n", &commas((all.len() - busy) as u64))]))); }
                    let (name, start) = names.get(&t.tid).map_or(("", ""), |n| (n.0.as_str(), n.1.as_str()));
                    let title = if !name.is_empty() { name.to_string() } else if !start.is_empty() { fill("Started in {module}", &[("module", &start)]) } else { tr("Thread").into() };
                    let sub = format!("{}{} · {}", tr(thread_state(t.state, t.wait)), if name.is_empty() || start.is_empty() { String::new() } else { format!(" · {start}") }, fill("ID {id}||a thread's number", &[("id", &t.tid)]));
                    v.push(It::Two(title, sub, if t.cpu >= 0.005 { percent(t.cpu as f64, 2) } else { String::new() }));
                }
            }
            Tab::Modules => {
                let Some(m) = &d.modules else { return wait() };
                let Some(m) = m else { return denied(tr("Windows only shows the modules of this process to an administrator.")) };
                for (win, name) in [(false, key("From the app and others ({n})")), (true, key("From Windows ({n})"))] {
                    let n = m.iter().filter(|m| m.windows == win).count();
                    if n == 0 { continue; }
                    v.push(It::Head(fill(name, &[("n", &commas(n as u64))])));
                    v.extend(m.iter().filter(|m| m.windows == win).map(|m| It::Two(m.name.clone(), m.dir.clone(), size(m.size as u64))));
                }
            }
            Tab::Handles => {
                let Some(h) = &d.handles else { return wait() };
                let Some((h, unnamed)) = h else { return denied(tr("Windows only shows the handles of this process to an administrator.")) };
                for kind in KINDS {
                    let n = h.iter().filter(|o| o.kind == *kind).count();
                    if n == 0 { continue; }
                    v.push(It::Head(fill("{kind} ({n})", &[("kind", &tr(kind)), ("n", &commas(n as u64))])));
                    v.extend(h.iter().filter(|o| o.kind == *kind).map(|o| It::Two(o.name.clone(), if *kind == KINDS[3] { word(&o.dir).into() } else { o.dir.clone() }, String::new())));
                }
                if *unnamed > 0 { v.push(It::Note(count("{n} more have no name, so there is nothing to show for them.||handles", *unnamed, &[]))); }
            }
            Tab::Network => {
                v.extend(self.net.says(k, &self.sys));
                if let Some(r) = self.row().filter(|r| r.kids > 0 && !r.open && !v.is_empty()) { v.push(It::Note(count("This is for this process alone. Its row in the list adds the {n} processes inside it.", r.kids, &[]))); }
                let Some(c) = &d.network else { return wait() };
                if c.is_empty() {
                    let inside = self.row().filter(|r| r.kids > 0).map_or(String::new(), |r| count("The {n} processes inside it may: open its row and pick one.||may have network connections", r.kids, &[]));
                    v.push(It::Note(sentences(&[tr("This process has no network connections."), &inside])));
                    return v;
                }
                for (listen, name) in [(false, key("Connections ({n})")), (true, key("Waiting for connections ({n})"))] {
                    let n = c.iter().filter(|c| (c.state == "Listening") == listen).count();
                    if n == 0 { continue; }
                    v.push(It::Head(fill(name, &[("n", &commas(n as u64))])));
                    for c in c.iter().filter(|c| (c.state == "Listening") == listen) {
                        let kind = if c.udp { "UDP" } else { "TCP" };
                        let (host, port) = c.local.rsplit_once(':').unwrap_or((&c.local, ""));
                        v.push(if !listen { It::Two(c.remote.clone(), format!("{} · {kind} · {}", tr(c.state), fill("from port {port}", &[("port", &port)])), String::new()) } else {
                            let from = if host.starts_with("127.") || host == "[::1]" { tr("this PC only").into() } else if host == "0.0.0.0" || host == "[::]" { tr("any address").into() } else { fill("on {host}||an address", &[("host", &host)]) };
                            It::Two(fill("Port {port}", &[("port", &port)]), format!("{kind} · {from}"), String::new())
                        });
                    }
                }
            }
        }
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A very impatient person: thousands of random clicks, drags and keys on pages of every size. Nothing that would
    /// reach out of the window is pressed, and nothing here knows a real process.
    #[test]
    fn survives_a_monkey() {
        let mut a = App::new(1.0);
        a.cv.resize(1200, 700);
        crate::demo::fill(&mut a);
        crate::demo::perf(&mut a);
        crate::demo::startup(&mut a);
        crate::demo::services(&mut a);
        crate::demo::users(&mut a);
        crate::demo::history(&mut a);
        crate::demo::links(&mut a);
        crate::demo::spikes(&mut a);
        let mut seed = std::env::var("SAIHAI_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(7u64);
        let mut roll = |n: usize| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; (seed >> 8) as usize % n };
        for i in 0..10_000 {
            let (w, h) = (a.cv.full().w, a.cv.full().h);
            // Half the time straight at something, half the time anywhere.
            let (x, y) = match roll(2) { 0 if !a.hits.is_empty() => { let r = a.hits[roll(a.hits.len())].0; (r.x + r.w / 2, r.y + r.h / 2) } _ => (roll(w as usize) as i32, roll(h as usize) as i32) };
            let out = matches!(a.at(x, y), Some(Act::Yes | Act::Folder | Act::Properties | Act::Serve(_) | Act::Leave(_) | Act::Priority(_) | Act::StartTurn(_) | Act::Set(_) | Act::Pick(_) | Act::EndAll | Act::End));
            match roll(12) {
                0..=3 if !out => { a.mouse_move(x, y); a.mouse_down(x, y, roll(6) == 0); if roll(4) == 0 { a.mouse_move(roll(w as usize) as i32, roll(h as usize) as i32); } let m = a.mouse; if a.at(m.0, m.1) == a.press { a.mouse_up(m.0, m.1); } else { a.mouse_up(-1, -1); } }
                4 => { a.mouse_move(x, y); }
                5 => { let vk = [0x09, 0x1B, 0x25, 0x26, 0x27, 0x28, 0x21, 0x22, 0x23, 0x24, 0x08][roll(11)]; let c = roll(4) == 0; a.key(vk, c, roll(4) == 0); }
                6 => a.typed(['a', 's', 'e', ' ', 'é', '采'][roll(6)]),
                7 => a.wheel(roll(9) as f32 - 4.0),
                8 => a.step(0.016),
                9 if roll(10) == 0 => a.confirm = Some(Confirm { title: "End it?".into(), body: "Unsaved work is lost.".into(), verb: "End task", what: What::Admin, yes: false }),
                11 if roll(40) == 0 => match roll(3) { 0 => a.act(Act::Run), 1 => a.act(Act::Spikes), _ => a.fake_cores(1 + roll(64) as u32) },
                10 if roll(60) == 0 => a.cv.resize(300 + roll(1500) as i32, 200 + roll(900) as i32),
                _ => {}
            }
            a.after.clear();
            if roll(3) == 0 { a.render(); }
            if i % 50 == 0 { a.describe(); }
        }
    }
    #[test]
    #[ignore]
    fn where_the_time_goes() {
        let mut a = App::new(1.5);
        a.cv.resize(1422, 960);
        a.tick();
        let mut t = [0.0f64; 5];
        for _ in 0..60 {
            let mut lap = Instant::now();
            let mut next = |i: usize, t: &mut [f64; 5]| { t[i] += lap.elapsed().as_secs_f64() * 1000.0 / 60.0; lap = Instant::now(); };
            a.sys.refresh(None); next(0, &mut t);
            a.tree = tree(&a.sys); next(1, &mut t);
            a.arrange(false); next(2, &mut t);
            a.render(); next(3, &mut t);
            a.describe(); next(4, &mut t);
        }
        println!("{} processes. refresh {:.2}, tree {:.2}, arrange {:.2}, render {:.2}, describe {:.2} ms", a.sys.procs.len(), t[0], t[1], t[2], t[3], t[4]);
    }
    /// Every page on every kind of screen: nothing panics, and no two controls lie over each other or stick out.
    /// With SAIHAI_SHOTS set to a folder, also draws them there.
    #[test]
    fn every_size_of_screen() {
        // Window in points, and Windows' scaling: from a small tablet at 200% to a wall of a monitor.
        let sizes = [(640, 312, 2.0), (688, 360, 1.0), (853, 432, 1.5), (910, 464, 1.5), (960, 360, 1.25), (1024, 720, 1.0), (1093, 566, 1.25), (1080, 1872, 1.0), (1280, 672, 3.0), (1536, 816, 1.25), (1920, 1032, 1.0), (1707, 912, 2.25), (3440, 1392, 1.0), (5120, 1392, 1.0)];
        let dir = std::env::var_os("SAIHAI_SHOTS").map(std::path::PathBuf::from);
        let mut bad = vec![];
        for (w, h, scale) in sizes {
            let mut a = App::new(scale);
            a.cv.resize((w as f32 * scale) as i32, (h as f32 * scale) as i32);
            crate::demo::fill(&mut a);
            crate::demo::perf(&mut a);
            crate::demo::startup(&mut a);
            crate::demo::services(&mut a);
            crate::demo::users(&mut a);
            crate::demo::history(&mut a);
            crate::demo::links(&mut a);
            crate::demo::spikes(&mut a);
            a.smooth = false;
            for deep in [false, true] {
                a.deep = deep;
                for (page, name, _) in perf_page::PAGES {
                    a.go_page(page);
                    a.key(0x28, false, false);
                    for over in 0..9 {
                        match over { 1 => a.act(Act::Themes), 2 => a.key(0x5D, false, false), 3 => a.confirm = Some(Confirm { title: "End everything?".into(), body: "This ends 12 processes: ".to_string() + &"program.exe, ".repeat(30), verb: "End task", what: What::Admin, yes: false }), 4 => a.fake_run(&"C:\\Program Files\\A long folder name\\".repeat(5)), 5 => a.act(Act::Spikes), 6 => a.fake_cores(32), 7 => a.fake_cores(64), 8 => a.fake_end(), _ => {} }
                        a.render();
                        a.render();
                        let at = format!("{w}x{h} at {:.0}%, {name}{}{}", scale * 100.0, if deep { ", Deep" } else { "" }, ["", ", themes", ", menu", ", dialog", ", run", ", spikes", ", cores", ", 64 cores", ", end list"][over]);
                        let full = a.cv.full();
                        let v: Vec<(R, Act)> = a.hits.iter().filter(|h| h.0.w > 0 && h.0.h > 0 && !matches!(h.1, Act::Edge(..) | Act::Slide(_) | Act::Bar(_) | Act::Shade | Act::Twist(_) | Act::UserTwist(_) | Act::StartTurn(Some(_)))).copied().collect();
                        for (i, (r, x)) in v.iter().enumerate() {
                            if r.and(full) != *r { bad.push(format!("{at}: {x:?} sticks out: {r:?}")); }
                            for (q, y) in &v[..i] { let o = r.and(*q); if o.w > 0 && o.h > 0 && !(*x == Act::Deep && *y == Act::Deep) { bad.push(format!("{at}: {x:?} lies over {y:?}")); } }
                        }
                        if let Some(d) = &dir { if over == 0 || page == Page::Processes { a.cv.png(&d.join(format!("{}.png", at.replace(", ", "-").replace([' ', '%'], "")))); } }
                        (a.menu, a.pop, a.confirm, a.sheet) = (false, None, None, None);
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{} problems:\n{}", bad.len(), bad[..bad.len().min(40)].join("\n"));
    }
    /// Everything that can be clicked has a name, on every page, and Tab gets to it.
    #[test]
    fn a_screen_reader_hears_everything() {
        use crate::access::{id, Role, FOCUS, MORE, PRESS};
        let mut a = App::new(1.0);
        a.cv.resize(1400, 700);
        crate::demo::fill(&mut a);
        crate::demo::perf(&mut a);
        crate::demo::startup(&mut a);
        crate::demo::services(&mut a);
        crate::demo::users(&mut a);
        crate::demo::history(&mut a);
        crate::demo::links(&mut a);
        crate::demo::spikes(&mut a);
        a.smooth = false;
        for deep in [false, true] {
            a.deep = deep;
            for (page, name, _) in perf_page::PAGES {
                a.go_page(page);
                a.key(0x28, false, false);
                a.render();
                let t = a.describe();
                for n in &t.nodes[1..] { assert!(!n.name.is_empty(), "{page:?}: nameless {n:?}"); }
                assert!(matches!(t.nodes[t.focus].role, Role::Row | Role::Button | Role::Switch), "{page:?}: the keyboard is on {:?}", t.nodes[t.focus]);
                assert!(t.nodes.iter().any(|n| n.role == Role::Tab && n.chosen == Some(true) && n.name == name));
                for (r, act) in a.hits.clone() {
                    if r.w == 0 || matches!(act, Act::Edge(..) | Act::Slide(_) | Act::Bar(_) | Act::Shade) { continue; }
                    assert!(a.spoken.iter().any(|s| s.act == act || s.more == Some(act)), "{page:?}: nothing says {act:?}");
                }
                // Once round with Tab, and back where it began.
                let n = a.stops().len();
                for _ in 0..n { a.key(0x09, false, false); a.render(); if let Some(r) = a.ring { let t = a.describe(); assert_eq!(t.nodes[t.focus].id, id(format!("{r:?}"))); } }
                assert!(n > 8 && a.ring.is_none(), "{page:?}: {:?}", a.ring);
            }
        }
        // A heading sorts, a row folds, and ending Windows' own asks first, with Cancel chosen.
        a.go_page(Page::Processes);
        a.render();
        a.describe();
        let sorted = a.grid(Table::Procs).sort;
        a.told(PRESS, id(format!("{:?}", Act::Sort(Table::Procs, Col::Cpu))));
        assert!(a.grid(Table::Procs).sort == Col::Cpu && sorted != Col::Cpu && a.pull.is_none());
        let browser = a.sys.by_pid()[&2000];
        let was = a.open.contains(&browser);
        a.told(MORE, id(("process", browser)));
        assert_ne!(a.open.contains(&browser), was);
        a.select(a.sys.by_pid()[&1200]);
        a.render();
        a.describe();
        a.told(PRESS, id(format!("{:?}", Act::End)));
        a.render();
        let t = a.describe();
        assert!(a.confirm.is_some() && t.nodes[t.focus].name == "Cancel" && t.news.contains("Windows uses this"));
        a.told(FOCUS, id(format!("{:?}", Act::Yes)));
        assert!(a.confirm.as_ref().unwrap().yes);
        a.told(PRESS, id(format!("{:?}", Act::No)));
        assert!(a.confirm.is_none());
        // Every sheet, and all that is in it.
        for i in 0..3 {
            match i { 0 => a.act(Act::Run), 1 => a.act(Act::Spikes), _ => a.fake_cores(16) }
            a.render();
            let t = a.describe();
            assert!(t.nodes[1].role == Role::Dialog && !t.news.is_empty());
            for n in &t.nodes[1..] { assert!(!n.name.is_empty(), "nameless {n:?}"); }
            for (_, act) in a.hits.clone() { if let Act::Item(_) = act { assert!(a.spoken.iter().any(|s| s.act == act), "{act:?}"); } }
            a.told(FOCUS, id(("item", 1usize)));
            a.render();
            let t = a.describe();
            assert_eq!(t.nodes[t.focus].id, id(("item", 1usize)));
            a.key(0x1B, false, false);
            assert!(a.sheet.is_none());
        }
        a.render();
        // Delete and Space stay away from the list while the keyboard is elsewhere.
        a.render();
        a.ring = Some(Act::Filter);
        a.key(0x2E, false, false);
        assert!(a.confirm.is_none());
        a.ring = Some(Act::Pause);
        a.key(0x20, false, false);
        a.typed(' ');
        assert!(a.paused, "pressed once, not twice");
    }
    /// A click in the filter shows where typing goes, without losing what is there.
    #[test]
    fn the_filter_is_a_search_box() {
        let mut a = App::new(1.0);
        a.cv.resize(900, 500);
        crate::demo::fill(&mut a);
        a.render();
        let shot = |a: &mut App| { a.render(); let f = a.place_of(Act::Filter); a.cv.grab(f).1 };
        let plain = shot(&mut a);
        let f = a.place_of(Act::Filter);
        let y = f.y + f.h / 2;
        a.mouse_down(f.x + f.w / 2, y, false);
        assert!(a.filtering() && a.sel.is_none());
        let line = a.th().accent;
        let clicked = shot(&mut a);
        assert!(clicked != plain && clicked.iter().filter(|p| **p & 0xffffff == line).count() > f.w as usize * 2, "the outline and the line");
        // The line comes and goes, and only while the window has the keyboard.
        a.blinks = 500;
        a.used = Instant::now();
        assert!(a.blink() && a.next_blink().is_some_and(|ms| ms <= 500));
        a.used = Instant::now() - std::time::Duration::from_millis(700);
        assert!(!a.blink() && shot(&mut a) != clicked);
        a.focused = false;
        assert!(!a.blink() && a.next_blink().is_none());
        (a.focused, a.blinks) = (true, 0);
        // Space neither pauses nor counts as something to look for.
        a.typed(' ');
        assert!(!a.paused && a.filter.is_empty());
        for c in "brwser".chars() { a.typed(c); }
        for _ in 0..4 { a.key(0x25, false, false); }
        a.typed('o');
        assert_eq!((a.filter.as_str(), a.filter_at()), ("browser", 3));
        a.key(0x2E, false, false);
        a.typed('\u{8}');
        assert_eq!((a.filter.as_str(), a.confirm.is_none()), ("brser", true));
        a.key(0x24, false, false);
        assert_eq!(a.filter_at(), 0);
        a.key(0x23, false, false);
        a.typed('\u{7f}');
        assert!(a.filter.is_empty() && a.filtering());
        // A second click keeps the text and goes to the letter that was clicked. Only the cross and Esc empty it.
        for c in "browser".chars() { a.typed(c); }
        a.render();
        let x = a.filter_x + a.cv.width(F::Body, "bro");
        a.mouse_down(x + 1, y, false);
        assert_eq!((a.filter.as_str(), a.filter_at()), ("browser", 3));
        a.mouse_down(f.right() - 60, y, false);
        assert_eq!(a.filter_at(), 7);
        a.render();
        let cross = a.place_of(Act::Wipe);
        a.mouse_down(cross.x + cross.w / 2, y, false);
        assert!(a.filter.is_empty() && a.filtering());
        a.typed('b');
        a.key(0x1B, false, false);
        assert!(a.filter.is_empty() && a.filtering());
        a.key(0x1B, false, false);
        assert!(!a.filtering());
        // Down goes on to the list, and more typing to the end again.
        for c in "bro".chars() { a.typed(c); }
        a.mouse_down(f.x + 1, y, false);
        assert_eq!(a.filter_at(), 0);
        a.key(0x28, false, false);
        assert!(!a.filtering() && a.sel.is_some());
        a.typed('w');
        assert_eq!(a.filter, "brow");
        // More than fits moves along, and stops at some point.
        a.act(Act::Filter);
        for _ in 0..300 { a.typed('m'); }
        a.render();
        assert!(a.filter_len() == 200 && a.filter_x < f.x);
        // Pages without a list have no box, and typing there goes to the processes.
        for p in [Page::Settings, Page::Performance] {
            a.go_page(p);
            a.render();
            assert!(a.place_of(Act::Filter).w == 0 && !a.filtering());
        }
        a.typed('b');
        assert!(a.page == Page::Processes && a.filter == "b");
        // Everywhere else a click stays on the page.
        for p in [Page::Startup, Page::Services, Page::History, Page::Links, Page::Users, Page::Details] {
            a.go_page(p);
            a.render();
            a.mouse_down(f.x + f.w / 2, y, false);
            a.render();
            assert!(a.page == p && a.filtering());
        }
    }
    /// The filter on the Startup page, where Space and Enter turn things on and off.
    #[test]
    fn startup_apps_can_be_found() {
        let mut a = App::new(1.0);
        a.cv.resize(900, 500);
        crate::demo::fill(&mut a);
        crate::demo::startup(&mut a);
        a.go_page(Page::Startup);
        a.render();
        let on = |a: &App| a.starts.list.iter().map(|e| e.on).collect::<Vec<_>>();
        let (was, all) = (on(&a), a.starts_shown().len());
        a.key(0x28, false, false);
        let first = a.start_at();
        assert!(first.is_some());
        let f = a.place_of(Act::Filter);
        a.mouse_down(f.x + 40, f.y + f.h / 2, false);
        // As Windows sends them: the key, then its letter.
        for c in "web b".chars() { a.key(c.to_ascii_uppercase() as u32, false, false); a.typed(c); }
        a.render();
        let found = a.starts_shown();
        assert!(a.page == Page::Startup && a.filter == "web b" && found.len() == 1 && all > 1 && on(&a) == was);
        assert!(a.hits.iter().all(|h| !matches!(h.1, Act::Start(i) if i != found[0])));
        a.key(0x28, false, false);
        assert_eq!(a.start_at(), Some(found[0]));
        a.typed(' ');
        a.key(0x20, false, false);
        assert!(on(&a) == was, "a space only looks for something");
        // What cannot be seen cannot be turned on or off.
        for c in "zzz".chars() { a.typed(c); }
        a.render();
        assert!(a.starts_shown().is_empty() && a.start_at().is_none() && a.empty.contains("zzz"));
        a.key(0x0D, false, false);
        assert!(on(&a) == was);
        a.key(0x1B, false, false);
        assert!(a.starts_shown().len() == all && a.page == Page::Startup);
    }
    #[test]
    fn words_and_numbers() {
        set_gb(true);
        assert_eq!((size(5000 << 20), size(1023 << 20), size(1 << 30), size(200 << 30)), ("4.9 GB".into(), "1,023 MB".into(), "1.0 GB".into(), "200 GB".into()));
        set_gb(false);
        assert_eq!(size(5000 << 20), "5,000 MB");
        assert_eq!((commas(7).as_str(), commas(1234567).as_str()), ("7", "1,234,567"));
        assert_eq!((size(1048576).as_str(), size(1300 << 20).as_str()), ("1.0 MB", "1,300 MB"));
        assert_eq!((ago(3), ago(60), ago(7300)), ("just now".into(), "1 minute ago".into(), "2 hours ago".into()));
    }
    /// From a page without the list back to it, the chosen row is in sight.
    #[test]
    fn the_chosen_row_is_there_again() {
        let mut a = App::new(1.0);
        a.cv.resize(900, 360); a.smooth = false;
        crate::demo::fill(&mut a);
        a.render();
        for _ in 0..7 { a.key(0x28, false, false); }
        let k = a.sel.unwrap();
        for p in [Page::Performance, Page::Processes, Page::Settings, Page::Details, Page::Processes] { a.go_page(p); a.render(); }
        let seen = a.hits.iter().find(|h| h.1 == Act::Row(k)).expect("in sight").0;
        assert!(seen.h == a.line_h(&Line::Proc(a.row().unwrap().clone())), "all of it: {seen:?}");
    }
    #[test]
    fn list_filter_and_folding() {
        let mut a = App::new(1.0);
        a.cv.resize(900, 600);
        crate::demo::fill(&mut a);
        a.render();
        let count = |a: &App| a.lines.iter().filter(|l| matches!(l, Line::Proc(_))).count();
        let all = count(&a);
        for c in "browser".chars() { a.typed(c); }
        assert!(count(&a) > 0 && count(&a) < all);
        a.key(0x1B, false, false);
        assert_eq!(count(&a), all);
        a.key(0x28, false, false);
        assert!(a.sel.is_some());
        let before = a.sel;
        a.key(0x44, true, false);
        assert!(a.deep && a.sel == before, "Deep keeps the selection");
        assert_eq!(count(&a), all, "Deep keeps the list");
        a.key(0x27, false, false);
        assert!(count(&a) > all, "Right opens the row");
    }
    #[test]
    fn performance_page_keeps_its_hands_off_the_list() {
        let mut a = App::new(1.0);
        a.cv.resize(948, 600);
        crate::demo::fill(&mut a);
        crate::demo::perf(&mut a);
        a.key(0x23, false, false);
        let (sel, n) = (a.sel, a.sys.procs.len());
        a.key(0x09, true, false);
        a.render();
        assert!(a.page == Page::Performance);
        a.key(0x2E, false, false);
        a.key(0x2E, false, true);
        assert!(a.confirm.is_none() && a.sel == sel && a.sys.procs.len() == n, "Del does nothing here");
        a.key(0x28, false, false);
        assert_eq!(a.dev, a.devs[1].id);
        a.typed('n');
        assert!(a.page == Page::Processes && a.filter == "n", "typing finds a process");
    }
    #[test]
    fn a_graphics_card_says_who_holds_its_memory() {
        let mut a = App::new(1.0);
        a.cv.resize(948, 900);
        crate::demo::fill(&mut a);
        crate::demo::perf(&mut a);
        crate::demo::gpu(&mut a);
        let card = |a: &App| a.devs.iter().position(|d| d.id == "gpu1").unwrap();
        let says = |a: &App| a.holders(&a.devs[card(a)]);
        let name = |a: &App, pid: u32| a.title(a.sys.by_pid()[&pid]);
        let v = says(&a);
        assert_eq!((v[0].0.clone(), v.last().unwrap().0.as_str()), (name(&a, 2300), "Everything else"), "{v:?}");
        assert!(a.devs.iter().filter(|d| d.id != "gpu1").all(|d| a.holders(d).is_empty()), "only for the card itself");
        // A part of Windows that hoards it stands first, and what no program tells is not kept quiet.
        let windows = *a.tree.roots.iter().find(|r| r.1 == Group::Windows).map(|r| &r.0).expect("the made-up list has one");
        const MB: u64 = 1 << 20;
        let set = |a: &mut App, used: u64, by: &[(u32, u64, u64)]| { let h = &mut a.gpu.as_mut().unwrap().held[0]; h.used = used * MB; h.by = by.iter().map(|b| (b.0, (b.1 * MB, b.2 * MB))).collect(); };
        let lines = |a: &App| says(a).into_iter().map(|s| format!("{}: {}", s.0, s.1)).collect::<Vec<_>>();
        let (w, photo, editor) = (a.title(windows), name(&a, 2300), name(&a, 2100));
        set(&mut a, 13_000, &[(windows.0, 10_885, 10_885), (2300, 900, 900)]);
        assert_eq!(lines(&a), [format!("{w}: {}", size(10_885 * MB)), format!("{photo}: {}", size(900 * MB)), format!("Everything else: {}", size(1215 * MB))]);
        // Windows doesn't say for sure who has it, but only one was given that much.
        set(&mut a, 13_000, &[(windows.0, 178, 10_885), (2300, 900, 1000)]);
        assert_eq!(lines(&a), [format!("{w} (probably): {}", size(10_885 * MB)), format!("{photo}: {}", size(900 * MB)), format!("Everything else: {}", size(1215 * MB))]);
        // Two could have it: nobody is blamed. Nor for a little.
        set(&mut a, 13_000, &[(windows.0, 178, 10_885), (2300, 900, 9000)]);
        assert_eq!(lines(&a).last().unwrap(), &format!("Everything else: {}", size(11_922 * MB)));
        set(&mut a, 1500, &[(2100, 100, 9000), (2300, 900, 900)]);
        assert_eq!(lines(&a), [format!("{photo}: {}", size(900 * MB)), format!("{editor}: {}", size(100 * MB)), format!("Everything else: {}", size(500 * MB))]);
        // A process that has just ended is in the rest.
        set(&mut a, 6000, &[(999_999, 5000, 5000)]);
        assert_eq!(lines(&a), [format!("Everything else: {}", size(6000 * MB))]);
        set(&mut a, 6000, &[(2300, 1000, 1000)]);
        a.go_page(Page::Performance);
        a.pick_dev(card(&a));
        a.render();
        let heard: Vec<String> = a.describe().nodes.iter().map(|n| n.name.clone()).collect();
        assert!(heard.iter().any(|s| s == "Most of its memory is held by") && heard.iter().any(|s| s.starts_with(&name(&a, 2300))), "{heard:?}");
    }
    #[test]
    fn startup_page_turns_only_what_is_chosen() {
        let mut a = App::new(1.0);
        a.cv.resize(948, 600);
        crate::demo::fill(&mut a);
        crate::demo::startup(&mut a);
        a.key(0x23, false, false);
        let sel = a.sel;
        a.key(0x09, true, true);
        assert!(a.page == Page::Links, "Ctrl+Shift+Tab goes back round");
        a.go_page(Page::Startup);
        a.render();
        let on = |a: &App| a.starts.list.iter().map(|e| e.on).collect::<Vec<_>>();
        let was = on(&a);
        a.key(0x0D, false, false);
        a.key(0x2E, false, false);
        assert!(on(&a) == was && a.confirm.is_none() && a.sel == sel, "nothing chosen, nothing turned, nothing ended");
        a.key(0x28, false, false);
        a.key(0x20, false, false);
        a.typed(' ');
        assert!(on(&a)[0] != was[0] && on(&a)[1..] == was[1..] && !a.paused);
        a.sort_by(Table::Startup, Col::Now);
        assert_eq!(a.starts.list[0].title, "Web Browser", "the one using most memory");
        for _ in 0..5 { a.key(0x09, true, false); }
        assert!(a.page == Page::Processes);
    }
    #[test]
    fn users_fold_and_signing_out_asks() {
        let mut a = App::new(1.0);
        a.cv.resize(948, 600);
        crate::demo::fill(&mut a);
        crate::demo::users(&mut a);
        a.go_page(Page::Users);
        a.render();
        let n = a.lines.len();
        a.key(0x28, false, false);
        assert!(a.user().is_some_and(|u| u.me) && a.sel.is_none());
        a.key(0x2E, false, false);
        assert!(a.confirm.is_none(), "Del never reaches a person");
        a.key(0x25, false, false);
        assert!(a.lines.len() < n);
        a.key(0x27, false, false);
        a.key(0x28, false, false);
        assert!(a.user().is_none() && a.sel.is_some());
        a.key(0x26, false, false);
        a.act(Act::Leave(true));
        assert!(a.confirm.as_ref().is_some_and(|c| !c.yes && matches!(c.what, What::Leave(1, true))));
        a.key(0x0D, false, false);
        assert!(a.confirm.is_none());
        a.go_page(Page::Processes);
        assert!(a.user().is_none());
    }
    #[test]
    fn history_adds_up_by_day_week_and_month() {
        let mut a = App::new(1.0);
        a.cv.resize(1400, 600);
        a.deep = true;
        crate::demo::fill(&mut a);
        crate::demo::history(&mut a);
        a.go_page(Page::History);
        let mut last = 0.0;
        for k in 0x31..0x34 { a.key(k, true, false); a.render(); let t = a.past_total(); assert!(t > last); last = t; }
        for c in "brow".chars() { a.typed(c); }
        a.key(0x28, false, false);
        assert!(a.past_at() == Some(0) && a.past_path().is_some_and(|p| p.ends_with("browser.exe")) && a.past_total() == last, "totals are for everything");
        a.render();
        a.typed('~');
        a.render();
        assert!(a.past_at().is_none());
        a.go_page(Page::Startup);
        assert!(a.filter.is_empty());
    }
    #[test]
    fn network_is_counted_and_unknown_is_not_zero() {
        let mut a = App::new(1.0);
        crate::demo::fill(&mut a);
        let row = |a: &App, pid: u32| a.lines.iter().find_map(|l| match l { Line::Proc(r) if r.key.0 == pid => Some(a.cell(r, Col::Net)), _ => None }).unwrap();
        assert_eq!((row(&a, 2000), row(&a, 2400)), ("19.4 Mbps".into(), "0 Mbps".into()), "a row adds up what it holds");
        // Without an administrator, other sessions are unknown.
        a.net = Net::default();
        assert_eq!(row(&a, 2000), "–");
        assert_eq!((mbps(125_000.0), mbps(1000.0), mbps(2e9)), ("1.0 Mbps".into(), "0 Mbps".into(), "16,000 Mbps".into()));
    }
    /// The headings and the line for everything else add up to the totals, with or without groups.
    #[test]
    fn everything_adds_up() {
        let mut a = App::new(1.0);
        a.cv.resize(900, 500);
        crate::demo::fill(&mut a);
        a.sys.cpu = 80.0;
        for one in [false, true] {
            a.one = one;
            a.arrange(true);
            let rest: Vec<&Row> = a.lines.iter().filter_map(|l| if let Line::Rest(r) = l { Some(r) } else { None }).collect();
            let (cpu, mem) = a.lines.iter().fold((0.0, 0), |s, l| match l { Line::Head(_, _, r) if !one => (s.0 + r.cpu, s.1 + r.mem), Line::Proc(r) if one && r.depth == 0 => (s.0 + r.cpu, s.1 + r.mem), _ => s });
            assert!(rest.len() == 1 && rest[0].cpu > 20.0 && (cpu + rest[0].cpu - 80.0).abs() < 0.1 && mem + rest[0].mem == a.sys.used, "{one}: {cpu} {mem}");
            assert_eq!(a.lines.iter().any(|l| matches!(l, Line::Head(..))), !one);
        }
        a.filter = "browser".into();
        a.arrange(true);
        assert!(!a.lines.iter().any(|l| matches!(l, Line::Rest(_))), "not while looking for something");
    }
    /// Ending what is in the way asks first, and leaves Windows' own alone.
    #[test]
    fn locks_ask_before_ending() {
        let mut a = App::new(1.0);
        a.cv.resize(900, 500);
        crate::demo::fill(&mut a);
        let (p, dir) = (a.sys.by_pid(), "D:\\Work");
        let u = |pid: u32, rest: &str| crate::locks::Use { key: p[&pid], path: format!("{dir}{rest}"), n: 1 };
        let found = crate::locks::Found { uses: vec![u(1300, ""), u(2400, "\\a.txt"), u(2000, "\\b.txt"), u(2020, "\\b.txt")], folder: true, ..Default::default() };
        a.fake_locks(dir, found.clone());
        a.render();
        // Explorer is last. The first two are the browser, as one, and Notes; then come the buttons.
        a.act(Act::Item(3));
        let listed = |a: &App| if let Some(sheet::Sheet { kind: sheet::Kind::End(e), .. }) = &a.sheet { (e.keys.clone(), e.list.iter().map(|l| (l.title.clone(), l.n)).collect::<Vec<_>>()) } else { panic!("no list") };
        let (keys, lines) = listed(&a);
        assert!(keys.len() == 3 && !keys.contains(&p[&1300]));
        lines.iter().for_each(|l| assert!([("Web Browser".into(), 2), ("Notes".into(), 1)].contains(l), "{l:?}"));
        a.key(0x0D, false, false);
        assert!(a.confirm.is_none() && a.sheet.is_none() && a.toast.is_none() && a.sys.procs.contains_key(&p[&2400]));
        a.fake_locks(dir, found);
        a.act(Act::Item(2));
        assert!(a.sheet.is_none() && a.sel == Some(p[&1300]), "a line leads to its process");
    }
    #[test]
    fn totals_as_percent_or_amount() {
        let mut a = App::new(1.0);
        a.cv.resize(900, 300);
        crate::demo::fill(&mut a);
        crate::demo::gpu(&mut a);
        assert_eq!([0, 1, 2].map(|i| a.total(i, a.exact[i])), ["53%", "41%", "21%"]);
        for i in 0..3 { a.act(Act::Set(Set::Exact(i))); }
        assert_eq!([0, 1, 2].map(|i| a.total(i, a.exact[i])), ["8.5/16", "13,430 MB", "3,384 MB"]);
        // The last setting can be reached in a small window.
        a.go_page(Page::Settings);
        a.smooth = false;
        for _ in 0..12 { a.key(0x28, false, false); a.render(); }
        assert!(a.scroll[7].1 > 0.0);
    }
    /// With one card nothing is said about which. With more, each total says whose it is, and there is room for it.
    #[test]
    fn a_column_can_be_about_one_card() {
        use crate::gpu::{Card, Pick};
        let mut a = App::new(1.0);
        a.cv.resize(1400, 700);
        crate::demo::fill(&mut a);
        for c in [Col::Gpu, Col::GpuMem] { a.act(Act::Toggle(Table::Procs, c)); }
        let menu = |a: &mut App| { a.act(Act::Columns(Table::Procs)); a.render(); a.pop.as_ref().unwrap().spoken().into_iter().filter(|i| i.0.contains(" of ")).map(|i| (i.0, i.3 == Some(true))).collect::<Vec<_>>() };
        a.cards_all = vec![Card { name: "Example Graphics".into(), nth: 0 }];
        assert_eq!(menu(&mut a), []); // one card: nothing to choose
        a.cards_all.push(Card { name: "Small Graphics".into(), nth: 0 });
        let on = |v: &[(String, bool)]| v.iter().filter(|i| i.1).map(|i| i.0.clone()).collect::<Vec<_>>();
        let v = menu(&mut a);
        assert_eq!(v.iter().map(|i| &*i.0).collect::<Vec<_>>(), ["Use of the busiest GPU", "Use of GPU 0 (Example Graphics)", "Use of GPU 1 (Small Graphics)",
            "Memory of the GPU with the most", "Memory of GPU 0 (Example Graphics)", "Memory of GPU 1 (Small Graphics)", "Memory of all GPUs together"]);
        assert_eq!(on(&v), ["Use of the busiest GPU", "Memory of the GPU with the most"]);
        if let Some(d) = std::env::var_os("SAIHAI_SHOTS").map(std::path::PathBuf::from) { a.cv.png(&d.join("card-menu.png")); }
        let at = |a: &App, s: &str| a.pop.as_ref().unwrap().spoken().iter().position(|i| i.0 == s).unwrap();
        for s in ["Use of GPU 1 (Small Graphics)", "Memory of all GPUs together"] { let i = at(&a, s); a.act(Act::Pick(i)); }
        assert!(a.pop.is_some(), "it stays open, so both can be chosen in one go");
        assert_eq!(a.picks, [Pick::One(a.cards_all[1].clone()), Pick::All]);
        assert_eq!(on(&menu(&mut a)), ["Use of GPU 1 (Small Graphics)", "Memory of all GPUs together"]);
        // The card is gone: as if nothing was chosen, and still chosen once it is back.
        let gone = a.cards_all.pop().unwrap();
        a.cards_all.push(Card { name: "Other Graphics".into(), nth: 0 });
        assert_eq!(on(&menu(&mut a)), ["Use of the busiest GPU", "Memory of all GPUs together"]);
        a.cards_all[1] = gone;
        assert_eq!(on(&menu(&mut a))[0], "Use of GPU 1 (Small Graphics)");
        // Without the column there is nothing to choose for it.
        a.act(Act::Toggle(Table::Procs, Col::GpuMem));
        assert_eq!(menu(&mut a).len(), 3);
    }
    /// What a full card borrows has a column of its own, and is no part of the card's.
    #[test]
    fn borrowed_memory_stands_apart() {
        let mut a = App::new(1.0);
        a.cv.resize(1500, 600);
        crate::demo::fill(&mut a);
        for c in [Col::Gpu, Col::GpuMem, Col::GpuLent] { a.act(Act::Toggle(Table::Procs, c)); }
        a.pop = None;
        crate::demo::gpu(&mut a);
        a.render();
        let heads: Vec<_> = a.describe().nodes.iter().map(|n| n.name.clone()).filter(|n| n.contains("GPU memory")).collect();
        assert_eq!(heads[..2], ["GPU memory, 21% in all", "Borrowed GPU memory, 310 MB in all"]);
        let rows: Vec<_> = a.lines.iter().filter_map(|l| if let Line::Proc(r) = l { Some((r.gmem >> 20, r.glent >> 20)) } else { None }).collect();
        assert!(rows.contains(&(2300, 310)) && rows.iter().all(|r| r.1 == 0 || *r == (2300, 310)), "{rows:?}");
        if let Some(d) = std::env::var_os("SAIHAI_SHOTS").map(std::path::PathBuf::from) { a.cv.png(&d.join("borrowed.png")); }
    }
    #[test]
    fn graphics_totals_say_which_card() {
        let mut a = App::new(1.0);
        a.cv.resize(1400, 600);
        crate::demo::fill(&mut a);
        for c in [Col::Gpu, Col::GpuMem] { a.act(Act::Toggle(Table::Procs, c)); }
        crate::demo::gpu(&mut a);
        let heads = |a: &mut App| { a.render(); a.describe().nodes.iter().filter(|n| n.name.starts_with("GPU")).map(|n| n.name.clone()).collect::<Vec<_>>() };
        let wide = |a: &App| a.hits.iter().find(|h| h.1 == Act::Sort(Table::Procs, Col::Gpu)).unwrap().0.w;
        assert_eq!(heads(&mut a), ["GPU, 31% in all", "GPU memory, 21% in all"]);
        let one = wide(&a);
        a.gpu.as_mut().unwrap().cards = ["GPU 1".into(), "GPU 0".into()];
        assert_eq!(heads(&mut a), ["GPU, 31% in all on GPU 1", "GPU memory, 21% in all on GPU 0"]);
        assert!(wide(&a) > one);
        for (f, s) in [(F::NumBold, "100%"), (F::Small, "GPU 1")] { assert!(a.cv.width(f, s) > 0); }
        assert!(a.cv.width(F::NumBold, "100%") + a.cv.width(F::Small, "GPU 1") + 4 <= wide(&a) - 16);
        if let Some(d) = std::env::var_os("SAIHAI_SHOTS").map(std::path::PathBuf::from) { a.cv.png(&d.join("two-cards.png")); }
    }
    #[test]
    fn columns_come_go_grow_and_move() {
        let mut a = App::new(1.0);
        a.cv.resize(1200, 600);
        crate::demo::fill(&mut a);
        a.render();
        let t = Table::Procs;
        let seen = |a: &App| a.cols(t, R::new(a.rail(), 0, a.wide, 1));
        let names = |a: &App| seen(a).iter().map(|c| c.0).collect::<Vec<_>>();
        let place = |a: &App, c| seen(a).iter().find(|x| x.0 == c).unwrap().1;
        let was = names(&a);
        assert!(!was.contains(&Col::Gpu));
        // A right click on the header, then the GPU line.
        let head = TITLE as i32 + BAR as i32 + 30;
        a.mouse_right(place(&a, Col::Cpu).x + 20, head);
        a.render();
        a.act(Act::Toggle(t, Col::Gpu));
        assert!(a.pop.is_some() && names(&a).contains(&Col::Gpu));
        a.key(0x1B, false, false);
        a.key(0x44, true, false);
        a.cv.resize(1600, 600);
        a.render();
        assert!(names(&a).contains(&Col::Pid) && names(&a).contains(&Col::Gpu), "Deep only adds");
        a.key(0x44, true, false);
        a.cv.resize(1200, 600);
        a.render();
        // Dragging an edge: it follows the pointer, and the table fills the window again afterwards.
        let r = place(&a, Col::Cpu);
        a.mouse_move(r.right() - 1, head);
        a.mouse_down(r.right() - 1, head, false);
        a.mouse_move(r.right() + 39, head);
        assert_eq!((place(&a, Col::Cpu).x, place(&a, Col::Cpu).w), (r.x, r.w + 40));
        a.mouse_up(r.right() + 39, head);
        assert_eq!((place(&a, Col::Cpu).w, place(&a, Col::Gpu).right()), (r.w + 40, a.rail() + a.wide - 10));
        // Dragging a column past its neighbour moves it; a plain click sorts.
        a.render();
        let (cpu, mem) = (place(&a, Col::Cpu), place(&a, Col::Mem));
        a.mouse_down(cpu.x + 20, head, false);
        a.mouse_move(mem.right() - 10, head);
        a.mouse_up(mem.right() - 10, head);
        assert!(place(&a, Col::Cpu).x > place(&a, Col::Mem).x && a.grid(t).sort == Col::Mem);
        a.render();
        let x = place(&a, Col::Cpu).x + 20;
        a.mouse_down(x, head, false);
        a.mouse_up(x, head);
        assert_eq!(a.grid(t).sort, Col::Cpu);
        // All of it survives a restart; nonsense does not.
        let g = Grid::load(t, &a.grid(t).save());
        assert_eq!(g.save(), a.grid(t).save());
        assert_eq!(Grid::load(t, "x").save(), Grid::new(t).save());
        assert!(Grid::load(t, "On,1,NaN;Cpu:99999;Cpu:50;Impact:90;Mem:nan").save().ends_with(",1,0;Cpu:1200"));
        a.act(Act::Reset(t));
        assert_eq!(names(&a), was);
    }
    #[test]
    fn a_wide_table_slides_under_its_names() {
        let mut a = App::new(1.0);
        a.cv.resize(800, 600);
        crate::demo::fill(&mut a);
        a.go_page(Page::Details);
        for c in [Col::Path, Col::Cmd, Col::Threads] { a.act(Act::Toggle(Table::Details, c)); }
        a.render();
        let first = |a: &App| { let c = a.cols(Table::Details, R::new(a.rail(), 0, a.wide, 1)); (c[0].1.x, c.last().unwrap().1.x) };
        let was = first(&a);
        a.wheel_side(2.0);
        assert!(first(&a).0 < was.0 && first(&a).1 == was.1);
        a.wheel_side(-99.0);
        assert_eq!(first(&a), was);
        a.render();
    }
    #[test]
    fn details_are_flat_and_end_one_process() {
        let mut a = App::new(1.0);
        a.cv.resize(948, 600);
        crate::demo::fill(&mut a);
        let k = a.sys.by_pid()[&2010];
        a.select(k);
        a.act(Act::Go(Page::Details));
        assert_eq!(a.lines.len(), a.sys.procs.len() - 1);
        assert_eq!(a.row().unwrap().key, k);
        a.act(Act::Go(Page::Processes));
        assert!(a.row().is_some_and(|r| r.depth == 1), "its parent was opened");
        let root = a.sys.by_pid()[&4];
        a.act(Act::Go(Page::Details));
        a.select(root);
        a.key(0x2E, false, false);
        assert!(matches!(&a.confirm, Some(Confirm { what: What::End(k, _), .. }) if k.len() == 1));
    }
    #[test]
    fn run_takes_its_own_keys() {
        let mut a = App::new(1.0);
        a.cv.resize(948, 600);
        crate::demo::fill(&mut a);
        a.key(0x28, false, false);
        let n = a.sys.procs.len();
        assert!(a.alt_key(0x4E) && !a.alt_key(0x20));
        for c in " notepadd".chars() { a.typed(c); }
        a.key(0x08, false, false);
        a.key(0x24, false, false);
        a.key(0x2E, false, false);
        a.typed('N');
        a.render();
        let text = |a: &mut App| { let t = a.describe(); t.nodes.iter().find_map(|n| n.value.clone()) };
        assert_eq!(text(&mut a), Some("Notepad".into()));
        a.key(0x0D, false, false); // no workers, so nothing starts
        assert!(a.filter.is_empty() && a.sys.procs.len() == n && a.confirm.is_none());
        a.key(0x1B, false, false);
        assert!(a.sheet.is_none() && a.sel.is_some());
    }
    #[test]
    fn explorer_restarts_unless_details_ends_it() {
        let mut a = App::new(1.0);
        a.cv.resize(948, 600);
        crate::demo::fill(&mut a);
        let k = a.sys.by_pid()[&1300];
        a.select(k);
        a.go_to(Page::Processes);
        assert!(a.alt_key(0x45));
        assert!(matches!(&a.confirm, Some(Confirm { what: What::Explorer(e), yes: false, .. }) if *e == k));
        a.key(0x1B, false, false);
        a.go_to(Page::Details);
        a.sel = None; // ending it for good is not for a test
        a.key(0x2E, false, false);
        assert!(a.confirm.is_none());
    }
    #[test]
    fn a_connection_leads_to_its_one_process() {
        let mut a = App::new(1.0);
        a.cv.resize(1400, 600);
        a.deep = true;
        crate::demo::fill(&mut a);
        crate::demo::links(&mut a);
        a.go_page(Page::Links);
        a.render();
        a.key(0x2E, false, false);
        assert!(a.confirm.is_none(), "nothing chosen");
        for c in "198.51".chars() { a.typed(c); }
        assert_eq!(a.links.list().count(), 1);
        a.key(0x28, false, false);
        let r = a.target().unwrap();
        assert!(a.sel == Some(r.key) && r.key.0 == 2020 && a.reach(&r).len() == 1 && r.group == Group::App);
        a.render();
        a.key(0x1B, false, false);
        assert!(a.links.list().count() > 5 && a.link_key() == a.sel);
        // Its program ends, and another gets its number before anything here is read again.
        let was = a.sel.unwrap();
        let names = |a: &App| a.links.list().map(|l| a.link_cell(l, Col::Name)).collect::<Vec<_>>();
        let mut p = a.sys.procs.remove(&was).unwrap();
        p.key = (2020, was.1 + 50);
        a.sys.procs.insert(p.key, p);
        a.names.insert((2020, was.1 + 50), Named { title: "Payroll".into(), ..Default::default() });
        for vk in [0x2E, 0x0D] {
            a.key(vk, false, false);
            assert!(a.confirm.is_none() && a.target().is_none() && a.link_key().is_none());
        }
        assert_eq!(a.toast.as_ref().unwrap().0, ENDED);
        // Read again, Windows still lists the old connection under that number. The new program's own is its own.
        let c = |local: &str| Conn { udp: false, local: local.into(), remote: "198.51.100.25:443".into(), state: "Closing||a connection" };
        a.got_links(vec![(2020, was.1 + 10, c("192.0.2.10:1")), (2020, was.1 + 60, c("192.0.2.10:2"))]);
        assert_eq!(names(&a), ["Payroll", "Process 2020"]);
        assert!(a.links.sel.is_none(), "what was chosen is another program's now");
        a.key(0x23, false, false);
        a.key(0x2E, false, false);
        assert!(a.sel.is_none() && a.target().is_none() && a.confirm.is_none());
        a.key(0x24, false, false);
        assert!(a.target().is_some_and(|r| r.key == (2020, was.1 + 50)));
        // It closes, so there is nothing left to end.
        a.got_links(vec![]);
        a.key(0x2E, false, false);
        assert!(a.target().is_none() && a.confirm.is_none());
    }
    #[test]
    fn larger_text_stops_at_what_fits() {
        let mut a = App::new(1.0);
        crate::demo::fill(&mut a);
        a.zoom_most = 130;
        for _ in 0..9 { a.key(0xBB, true, false); }
        assert_eq!(a.zoom, 125);
        a.act(Act::Set(Set::Zoom));
        assert_eq!(a.zoom, 100, "the button goes round");
        a.key(0xBD, true, false);
        assert_eq!(a.zoom, 100);
    }
    #[test]
    fn stopping_a_service_asks_and_names_what_goes_with_it() {
        let mut a = App::new(1.0);
        a.cv.resize(948, 600);
        crate::demo::fill(&mut a);
        crate::demo::services(&mut a);
        a.go_page(Page::Services);
        for c in "sound m".chars() { a.typed(c); }
        a.render();
        a.key(0x28, false, false);
        assert_eq!(a.svc().unwrap().title, "Sound Mixer");
        a.act(Act::Serve(Do::Start));
        assert!(a.confirm.is_none(), "it runs already");
        a.act(Act::Serve(Do::Stop));
        assert!(a.confirm.as_ref().is_some_and(|c| !c.yes && c.body.contains("Sound Effects")));
        a.key(0x0D, false, false);
        assert!(a.confirm.is_none() && a.svc().unwrap().running());
    }
    /// Everything that ends is in the list with its place, nothing else ends, and Enter alone ends nothing.
    #[test]
    fn a_group_is_listed_before_it_ends() {
        let mut a = App::new(1.0);
        a.cv.resize(1200, 700);
        crate::demo::fill(&mut a);
        let p = a.sys.by_pid();
        a.select(p[&2100]);
        let kids = a.tree.all(p[&2100]);
        assert_eq!(kids.len(), 2);
        let ends = |a: &App| if let Some(sheet::Sheet { kind: sheet::Kind::End(e), .. }) = &a.sheet { Some(e.keys.clone()) } else { None };
        a.act(Act::End);
        assert_eq!(ends(&a), Some(kids.clone()));
        a.render();
        let t = a.describe();
        let said = t.nodes.iter().map(|n| n.name.clone()).collect::<Vec<_>>().join("\n");
        for want in ["End Code Editor?", "Code Editor, C:\\Program Files\\Code Editor\\editor.exe", "Build Tool, C:\\Program Files\\Build Tool\\buildtool.exe", "Unsaved work in them is lost."] { assert!(said.contains(want), "{want} in {said}"); }
        assert_eq!(t.nodes[t.focus].name, "Cancel");
        a.key(0x0D, false, false);
        assert!(ends(&a).is_none() && a.toast.is_none() && a.sys.procs.contains_key(&p[&2110]), "Enter means Cancel");
        // A line can be looked at, but does nothing.
        a.act(Act::End);
        for vk in [0x24, 0x0D, 0x20, 0x28, 0x0D] { a.key(vk, false, false); }
        a.act(Act::Item(0));
        assert!(ends(&a).is_some() && a.toast.is_none());
        // What starts meanwhile is not in the list, so it does not end either.
        let mut new = a.sys.procs[&p[&2110]].clone();
        new.key = (2111, new.key.1 + 5);
        a.sys.procs.insert(new.key, new);
        a.arrange(true);
        assert_eq!(ends(&a), Some(kids));
        a.key(0x1B, false, false);
        assert!(ends(&a).is_none() && a.toast.is_none());
        // One program alone ends as before, without a list.
        a.select(p[&2400]);
        a.act(Act::End);
        assert!(a.sheet.is_none() && a.toast.is_some(), "{:?}", a.confirm.as_ref().map(|c| &c.title));
    }
    #[test]
    fn a_long_list_scrolls_and_keeps_its_warning() {
        let mut a = App::new(1.0);
        a.cv.resize(900, 420);
        crate::demo::fill(&mut a);
        a.fake_end();
        a.render();
        let seen = |a: &App| a.hits.iter().filter_map(|h| if let Act::Item(i) = h.1 { Some(i) } else { None }).collect::<Vec<_>>();
        let (first, n) = (seen(&a), a.describe().nodes.iter().filter(|n| n.role == crate::access::Role::Row).count());
        // 46 processes, 12 of them the same program in the same place.
        assert_eq!(n, 35);
        assert!(first.contains(&0) && !first.contains(&34) && first.contains(&35) && first.contains(&36), "the buttons are always there: {first:?}");
        a.wheel(-99.0);
        a.render();
        assert!(seen(&a).contains(&34) && seen(&a).contains(&36));
        a.key(0x24, false, false);
        a.render();
        assert!(seen(&a).contains(&0));
        let t = a.describe();
        let said = |s: &str| t.nodes.iter().any(|n| n.name.contains(s));
        assert!(said("Launcher Page, 12 processes, D:\\Games\\Launcher\\bin\\page.exe") && said("Overlay Helper, Windows doesn't say where") && said("This ends 46 processes."));
        let long = "C:\\Program Files\\Example Software\\Shared Components\\tool.exe";
        let s = a.squeezed(long, 200);
        assert!(a.cv.width(F::Body, &s) <= 200 && s.starts_with("C:\\") && s.ends_with("tool.exe") && s.contains('…'), "{s}");
        assert_eq!(a.squeezed(long, 2000), long);
    }
    #[test]
    fn ending_windows_processes_asks_first_and_enter_means_cancel() {
        let mut a = App::new(1.0);
        a.cv.resize(900, 600);
        crate::demo::fill(&mut a);
        a.key(0x23, false, false);
        assert_eq!(a.row().unwrap().group, Group::Windows);
        a.key(0x2E, false, false);
        assert!(a.confirm.is_some());
        a.key(0x0D, false, false);
        assert!(a.confirm.is_none() && a.sel.is_some());
    }
}
