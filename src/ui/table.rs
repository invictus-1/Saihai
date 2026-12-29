// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! What every table shares: which columns it has, how wide they are and in what order, sorting by them,
//! and the menus that open on a right click.
use super::*;
use crate::gpu::Pick;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Table { Procs, Details, Startup, Services, Users, History, Links }
pub const TABLES: [Table; 7] = [Table::Procs, Table::Details, Table::Startup, Table::Services, Table::Users, Table::History, Table::Links]; // settings files go by place

/// Every column of every table. The first six keep their places: older settings files name them by number.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Col {
    Name, Pid, Status, Cpu, Mem, Io, Exe, By, Cmd, Gpu, GpuMem, GpuLent, Engine, Threads, Handles, User, Arch, About, Path, Admin, Priority, CpuTime, Started, Ws, Peak, Commit, Paged, Nonpaged, Faults, Read, Written, Parent, Session,
    Now, Impact, On, Starts, Group, Front, Down, Up, Net, Remote, Local, Kind,
}
use Col::{Name, Pid, Status, Cpu, Mem, Io, Exe, By, Cmd, Gpu, GpuMem, GpuLent, Engine, Threads, Handles, User, Arch, About, Path, Admin, Priority, CpuTime, Started, Ws, Peak, Commit, Paged, Nonpaged, Faults, Read, Written, Parent, Session, Now, Impact, On, Starts, Group, Front, Down, Up, Net, Remote, Local, Kind}; // by name, because some are also names of other things
pub const COLS: [Col; 45] = [Name, Pid, Status, Cpu, Mem, Io, Exe, By, Cmd, Gpu, GpuMem, GpuLent, Engine, Threads, Handles, User, Arch, About, Path, Admin, Priority, CpuTime, Started, Ws, Peak, Commit, Paged, Nonpaged, Faults, Read, Written, Parent, Session, Now, Impact, On, Starts, Group, Front, Down, Up, Net, Remote, Local, Kind];

#[derive(Clone, Copy, PartialEq, Debug)]
enum When { Always, Deep, No }
use When::{Always, Deep, No};
/// A table's columns after Name: how wide they start, and whether they start out showing.
fn spec(t: Table) -> &'static [(Col, f32, When)] {
    match t {
        Table::Procs => &[(Pid, 64.0, Deep), (Status, 112.0, Always), (By, 150.0, No), (Exe, 130.0, No), (Cmd, 260.0, No), (Cpu, 72.0, Always), (Mem, 92.0, Always), (Io, 92.0, Always), (Net, 92.0, Always), (Down, 92.0, No), (Up, 92.0, No), (Gpu, 72.0, No), (GpuMem, 92.0, No), (GpuLent, 150.0, No), (Engine, 110.0, No), (Threads, 72.0, No), (Handles, 76.0, No)],
        Table::Details => &[
            (Pid, 64.0, Always), (Status, 112.0, Always), (User, 110.0, Always), (Cpu, 72.0, Always), (Mem, 92.0, Always), (Arch, 72.0, Always), (About, 190.0, Always), (Io, 92.0, No), (Net, 92.0, No), (Down, 92.0, No), (Up, 92.0, No), (Gpu, 72.0, No), (GpuMem, 92.0, No), (GpuLent, 150.0, No), (Engine, 110.0, No), (By, 150.0, No), (Cmd, 260.0, No), (Path, 260.0, No), (Admin, 104.0, No),
            (Priority, 104.0, No), (Threads, 72.0, No), (Handles, 76.0, No), (CpuTime, 84.0, No), (Started, 132.0, No), (Ws, 100.0, No), (Peak, 100.0, No), (Commit, 100.0, No), (Paged, 92.0, No), (Nonpaged, 92.0, No), (Faults, 100.0, No), (Read, 100.0, No), (Written, 100.0, No), (Parent, 84.0, No), (Session, 72.0, No),
        ],
        Table::Startup => &[(By, 190.0, Always), (Now, 116.0, Always), (Impact, 104.0, Always), (On, 96.0, Always)],
        Table::Services => &[(Exe, 170.0, Always), (Pid, 72.0, Always), (Status, 96.0, Always), (Starts, 140.0, Always), (Group, 170.0, No), (User, 150.0, No), (About, 320.0, No)],
        Table::Users => &[(Pid, 64.0, Deep), (Status, 112.0, Always), (Exe, 130.0, No), (Cpu, 72.0, Always), (Mem, 92.0, Always), (Io, 92.0, Always), (Net, 92.0, Always), (Down, 92.0, No), (Up, 92.0, No), (Gpu, 72.0, No), (GpuMem, 92.0, No), (GpuLent, 150.0, No), (Engine, 110.0, No), (Threads, 72.0, No), (Handles, 76.0, No)],
        Table::History => &[(CpuTime, 100.0, Always), (Front, 100.0, Always), (Down, 100.0, Always), (Up, 100.0, Always), (By, 150.0, No), (Exe, 130.0, No), (Path, 260.0, No)],
        Table::Links => &[(Pid, 64.0, Always), (Status, 100.0, Always), (Remote, 190.0, Always), (Local, 180.0, Always), (Kind, 80.0, Always)],
    }
}
pub fn label(t: Table, c: Col) -> &'static str {
    match c {
        Name => key("Name"), Pid => key("PID"), Status => key("Status"), Cpu => key("CPU"), Mem => key("Memory"), Io => key("I/O"), Exe => if t == Table::Services { key("Service name") } else { key("Program file") }, By => key("Made by"), Cmd => key("Command line"),
        Gpu => key("GPU"), GpuMem => key("GPU memory"), GpuLent => key("Borrowed GPU memory"), Engine => key("GPU engine"), Threads => key("Threads"), Handles => key("Handles"), User => if t == Table::Services { key("Runs as") } else { key("User") }, Arch => key("Type"), About => key("Description"), Path => key("Location"), Admin => key("Administrator"),
        Priority => key("Priority"), CpuTime => key("CPU time"), Started => key("Started||when, a column"), Ws => key("Working set"), Peak => key("Most memory"), Commit => key("Committed"), Paged => key("Paged pool"), Nonpaged => key("Fixed pool"), Faults => key("Page faults"), Read => key("Read||amount read so far, a column"), Written => key("Written||amount written so far, a column"), Parent => key("Parent PID"), Session => key("Session"),
        Remote => key("Connected to"), Local => key("On this PC"), Kind => key("Protocol"),
        Now => key("Running now"), Impact => key("Impact"), On => key("Starts||with Windows or not, a column"), Starts => key("Starts||how a service starts, a column"), Group => key("Group"), Front => key("In front"), Net => key("Network"), Down => if t == Table::History { key("Received||amount, a column") } else { key("Receiving||network speed, a column") }, Up => if t == Table::History { key("Sent||amount, a column") } else { key("Sending||network speed, a column") },
    }
}
/// Figures stand to the right.
fn figure(c: Col) -> bool { matches!(c, Pid | Cpu | Mem | Io | Gpu | GpuMem | GpuLent | Threads | Handles | CpuTime | Ws | Peak | Commit | Paged | Nonpaged | Faults | Read | Written | Parent | Session | Now | On | Front | Down | Up | Net) }
fn fresh(c: Col) -> bool { !figure(c) || matches!(c, Pid | Parent | Session) } // sorts upwards at first

pub struct Grid {
    /// Left to right after Name, which takes the rest of the width.
    cols: Vec<(Col, f32, bool)>, // the last says: only in Deep mode
    /// How much wider than the window all columns together are. Below zero leaves room at the right.
    extra: f32,
    pub sort: Col,
    pub desc: bool,
    /// How far the columns after Name have been scrolled.
    x: i32,
}
impl Grid {
    pub fn new(t: Table) -> Grid { Grid { cols: spec(t).iter().filter(|s| s.2 != No).map(|s| (s.0, s.1, s.2 == Deep)).collect(), extra: 0.0, sort: match t { Table::Procs | Table::Users => Mem, Table::History => CpuTime, _ => Name }, desc: matches!(t, Table::Procs | Table::Users | Table::History), x: 0 } }
    /// Shows a column where it stands by default: after the nearest column before it that is showing.
    pub fn put(&mut self, t: Table, c: Col) {
        let s = spec(t);
        let i = s.iter().position(|x| x.0 == c).unwrap_or(0);
        if self.cols.iter().any(|x| x.0 == c) { return; }
        let at = s[..i].iter().rev().find_map(|b| self.cols.iter().position(|x| x.0 == b.0)).map_or(0, |p| p + 1);
        self.cols.insert(at, (c, s[i].1, false));
    }
    pub fn save(&self) -> String { format!("{:?},{},{:.0}{}", self.sort, self.desc as u8, self.extra, self.cols.iter().map(|c| format!(";{:?}:{:.0}{}", c.0, c.1, if c.2 { "d" } else { "" })).collect::<String>()) }
    /// Reads what `save` wrote. Anything this version does not know is left out.
    pub fn load(t: Table, s: &str) -> Grid {
        let (mut g, mut parts) = (Grid::new(t), s.split(';'));
        let col = |s: &str| COLS.into_iter().find(|c| format!("{c:?}") == s).filter(|c| *c == Name || spec(t).iter().any(|s| s.0 == *c));
        let head: Vec<&str> = parts.next().unwrap_or("").split(',').collect();
        let [sort, desc, extra] = head[..] else { return g };
        (g.sort, g.desc, g.extra) = (col(sort).unwrap_or(g.sort), desc == "1", extra.parse().ok().filter(|e: &f32| e.is_finite()).unwrap_or(0.0).clamp(-4000.0, 4000.0));
        g.cols.clear();
        for (c, w) in parts.filter_map(|p| p.split_once(':')) {
            let (Some(c), Ok(n)) = (col(c), w.trim_end_matches('d').parse::<f32>()) else { continue };
            if c != Name && n.is_finite() && !g.cols.iter().any(|g| g.0 == c) { g.cols.push((c, n.clamp(LEAST, MOST), w.ends_with('d'))); }
        }
        g
    }
}
const LEAST: f32 = 44.0;
const MOST: f32 = 1200.0;

/// Dragging in a header.
pub enum Pull {
    /// A column's right edge: the pointer's start, the width then, and `extra` then.
    Edge(Table, Col, i32, f32, f32, bool),
    /// A column to another place, once the pointer has moved far enough.
    Col(Table, Col, i32, bool),
    /// The bar below: the pointer's start, and how far it was scrolled.
    Bar(Table, i32, i32),
}

/// An open menu.
/// Instead of a card's place.
pub(super) const AUTO: usize = usize::MAX;
pub(super) const ALL: usize = usize::MAX - 1;
pub struct Pop { x: i32, y: i32, items: Vec<Item>, pub at: Option<usize>, columns: Option<Table> }
impl Pop { /** Label, key, whether it can be chosen, tick. */ pub(super) fn spoken(&self) -> Vec<(String, &'static str, bool, Option<bool>)> { self.items.iter().map(|i| (i.label.clone(), i.key, i.on, i.tick)).collect() } }
struct Item { label: String, key: &'static str, act: Act, on: bool, /** Ticked or not, if it can be. */ tick: Option<bool>, /** A line above it. */ line: bool }
fn item(label: impl Into<String>, key: &'static str, act: Act, on: bool) -> Item { Item { label: label.into(), key, act, on, tick: None, line: false } }
/// Windows' number for it, its name in the menu, and its name in the column.
const PRIORITIES: [(u32, &str, &str); 5] = [(0x80, key("High priority"), key("High||priority")), (0x8000, key("Above normal priority"), key("Above normal||priority")), (0x20, key("Normal priority"), key("Normal||priority")), (0x4000, key("Below normal priority"), key("Below normal||priority")), (0x40, key("Low priority"), key("Low||priority"))];
fn priority(base: i32) -> &'static str { PRIORITIES[match base { ..=4 => 4, 5 | 6 => 3, 7 | 8 => 2, 9 | 10 => 1, 11..=15 => 0, _ => return key("Realtime||priority") }].2 }
/// What is said once a process has this priority.
pub(super) fn now_has(class: u32) -> &'static str { match class { 0x80 => key("{name} now has high priority."), 0x8000 => key("{name} now has above normal priority."), 0x4000 => key("{name} now has below normal priority."), 0x40 => key("{name} now has low priority."), _ => key("{name} now has normal priority.") } }

pub(super) enum Rank { Num(f64), Text(String) }
impl Rank {
    pub(super) fn cmp(&self, o: &Rank) -> std::cmp::Ordering { match (self, o) { (Rank::Num(a), Rank::Num(b)) => a.total_cmp(b), (Rank::Text(a), Rank::Text(b)) => a.cmp(b), _ => std::cmp::Ordering::Equal } }
}

impl App {
    /// The table on the page that is showing.
    pub(super) fn table_now(&self) -> Option<Table> { match self.page { Page::Processes => Some(Table::Procs), Page::Details => Some(Table::Details), Page::Startup => Some(Table::Startup), Page::Services => Some(Table::Services), Page::Users => Some(Table::Users), Page::History => Some(Table::History), Page::Links => Some(Table::Links), _ => None } }
    pub(super) fn grid(&self, t: Table) -> &Grid { &self.grids[t as usize] }
    /// Which graphics card a total is of, when there is more than one.
    pub(super) fn card(&self, c: Col) -> &str { self.gpu.as_ref().map_or("", |g| match c { Gpu => &g.cards[0], GpuMem | GpuLent => &g.cards[1], _ => "" }) }
    /// A column's width in points: at least what the card's name needs beside the total.
    fn broad(&self, t: Table, c: &(Col, f32, bool)) -> f32 {
        let w = if self.gpu.as_ref().is_some_and(|g| g.cards.iter().any(|c| !c.is_empty())) { c.1.max(match c.0 { Gpu => 96.0, GpuMem => 124.0, _ => 0.0 }) } else { c.1 };
        // Other languages have longer names for some, unless the person made the column narrower.
        let first = spec(t).iter().find(|s| s.0 == c.0).map_or(0.0, |s| s.1);
        if words::lang() == words::Lang::En || c.1 < first { return w; }
        let at = (words::lang() as u8, t as u8, c.0 as u8, self.cv.scale.to_bits());
        w.max(*self.broads.borrow_mut().entry(at).or_insert_with(|| self.needs(t, c.0).min(first * 1.8)))
    }
    /// What a column's name and the longest of what stands in it need, in points.
    fn needs(&self, t: Table, c: Col) -> f32 {
        let of = |f, words: &[&'static str]| words.iter().map(|s| self.cv.width(f, tr(s))).max().unwrap_or(0) as f32 / self.cv.scale;
        let cell = match (t, c) {
            (Table::Services, Status) => of(F::Body, &["Running", "Stopped", "Starting", "Stopping"]),
            (_, Status) => of(F::Body, &["Not responding", "Suspended", "Running"]),
            (_, Starts) => of(F::Body, &["Automatic", "Automatic, delayed", "When needed", "Manual", "With Windows", crate::services::DISABLED]),
            (_, Impact) => of(F::Body, &["Not measured", "High||impact", "Medium||impact", "Low||impact"]) + 8.0,
            // Beside its switch, or the count above it.
            (_, On) => (of(F::Body, &["On", "Off"]) + 42.0).max(self.cv.width(F::NumBold, &fill("{n} on||how many startup apps are turned on", &[("n", &88)])) as f32 / self.cv.scale),
            (Table::Procs | Table::Details | Table::Users, Net | Down | Up) => self.cv.width(F::NumBold, &fill("{n} Mbps", &[("n", &num("888.8"))])) as f32 / self.cv.scale,
            _ => 0.0,
        };
        (self.cv.width(F::Small, tr(label(t, c))) as f32 / self.cv.scale + 32.0).max(cell + 18.0)
    }
    fn seen(&self, t: Table) -> impl Iterator<Item = &(Col, f32, bool)> { self.grid(t).cols.iter().filter(move |c| (!c.2 || self.deep) && !self.unknown(t, c.0)) }
    /// Windows keeps these for a week only.
    pub(super) fn unknown(&self, t: Table, c: Col) -> bool { t == Table::History && self.past.span == Span::Month && matches!(c, CpuTime | Front) }
    /// What a table is sorted by, and whether the most comes first.
    pub(super) fn order(&self, t: Table) -> (Col, bool) { let g = self.grid(t); if self.unknown(t, g.sort) { (Down, true) } else { (g.sort, g.desc) } }
    pub(super) fn shows(&self, c: &[Col]) -> bool { self.table_now().is_some_and(|t| self.seen(t).any(|x| c.contains(&x.0))) }
    /// Name's width, and that of all the others together.
    fn widths(&self, t: Table, w: i32) -> (i32, i32) {
        let p = |v: f32| self.cv.px(v);
        let rest = self.seen(t).map(|c| p(self.broad(t, c))).sum::<i32>() + p(10.0);
        // However wide Name is made, some of the rest stays in sight.
        let most = (w - rest).max(w - p(170.0)).max(p(80.0));
        ((w + p(self.grid(t).extra) - rest).clamp(p(140.0).min(most), most), rest)
    }
    /// Where each column of a row (or header) `r` is. Name comes last, because it is drawn over the others.
    pub(super) fn cols(&self, t: Table, r: R) -> Vec<(Col, R)> {
        let (name, rest) = self.widths(t, r.w);
        let mut x = r.x + name - self.grid(t).x.clamp(0, (name + rest - r.w).max(0));
        let mut out: Vec<(Col, R)> = self.seen(t).map(|c| { let w = self.cv.px(self.broad(t, c)); x += w; (c.0, R::new(x - w, r.y, w, r.h)) }).collect();
        out.push((Name, R::new(r.x, r.y, name, r.h)));
        out
    }
    /// The part of `r` that columns after Name may draw in.
    pub(super) fn beside(&self, t: Table, r: R) -> R { let n = self.widths(t, r.w).0; R::new(r.x + n, r.y, r.w - n, r.h) }
    pub(super) fn slide(&mut self, by: i32) {
        let Some(t) = self.table_now() else { return };
        let (n, rest) = self.widths(t, self.wide);
        let g = &mut self.grids[t as usize];
        g.x = (g.x + by).clamp(0, (n + rest - self.wide).max(0));
    }
    pub(super) fn sort_by(&mut self, t: Table, c: Col) {
        let g = &mut self.grids[t as usize];
        if g.sort == c { g.desc = !g.desc } else { (g.sort, g.desc) = (c, !fresh(c)); }
        self.resort(t);
    }
    fn resort(&mut self, t: Table) { match t { Table::Startup => self.sort_startup(), Table::Services => self.sort_services(), Table::History => self.sort_history(), Table::Links => self.sort_links(true), _ => self.arrange(true) } }

    // ---- dragging ----

    pub(super) fn grab_edge(&mut self, t: Table, c: Col) {
        let (n, rest) = self.widths(t, self.wide);
        let w = if c == Name { 0.0 } else { self.grid(t).cols.iter().find(|x| x.0 == c).map_or(0.0, |x| self.broad(t, x)) };
        let extra = (n + rest - self.wide) as f32 / self.cv.scale;
        self.pull = Some(Pull::Edge(t, c, self.mouse.0, w, extra, extra.abs() < 1.0 && c != Name));
    }
    pub(super) fn grab_bar(&mut self, t: Table) { self.pull = Some(Pull::Bar(t, self.mouse.0, self.grid(t).x)); }
    /// Whether the pointer is on an edge that can be dragged.
    pub fn sizing(&self) -> bool { match &self.pull { Some(p) => matches!(p, Pull::Edge(..)), None => matches!(self.at(self.mouse.0, self.mouse.1), Some(Act::Edge(..))) } }
    pub fn mouse_lost(&mut self) { (self.drag, self.press) = (None, None); if matches!(self.pull, Some(Pull::Edge(..))) { self.let_go(); } self.pull = None; }
    pub(super) fn pulling(&mut self, x: i32) -> bool {
        let k = self.cv.scale;
        match self.pull {
            Some(Pull::Edge(t, c, x0, w0, e0, _)) => {
                let by = (x - x0) as f32 / k;
                let g = &mut self.grids[t as usize];
                if c == Name { g.extra = e0 + by; } else if let Some(col) = g.cols.iter_mut().find(|x| x.0 == c) { col.1 = (w0 + by).clamp(LEAST, MOST); g.extra = e0 + col.1 - w0; }
            }
            Some(Pull::Col(t, c, x0, moved)) => {
                if !moved && (x - x0).abs() < self.cv.px(6.0) { return false; }
                self.pull = Some(Pull::Col(t, c, x0, true));
                let cols = self.cols(t, R::new(self.rail(), 0, self.wide, 1));
                let Some((over, r)) = cols.iter().find(|o| o.0 != Name && o.0 != c && x >= o.1.x && x < o.1.right()).copied() else { return true };
                let Some(mine) = cols.iter().find(|o| o.0 == c).map(|o| o.1) else { return true };
                // Past where its own edge would come to lie, so two columns never swap back and forth.
                let right = r.x > mine.x;
                if if right { x < r.right() - mine.w } else { x > r.x + mine.w } { return true; }
                let v = &mut self.grids[t as usize].cols;
                let (Some(from), Some(to)) = (v.iter().position(|o| o.0 == c), v.iter().position(|o| o.0 == over)) else { return true };
                let col = v.remove(from);
                v.insert(to, col);
            }
            Some(Pull::Bar(t, x0, s0)) => {
                let (n, rest) = self.widths(t, self.wide);
                let g = &mut self.grids[t as usize];
                g.x = s0 + ((x - x0) as i64 * rest as i64 / (self.wide - n).max(1) as i64) as i32;
                self.slide(0);
            }
            None => return false,
        }
        true
    }
    pub(super) fn let_go(&mut self) {
        match self.pull.take() {
            // The columns filled the window before, so they do again: Name gives or takes the difference.
            Some(Pull::Edge(t, _, _, _, _, true)) => self.grids[t as usize].extra = 0.0,
            Some(Pull::Col(t, c, _, false)) => self.sort_by(t, c),
            _ => {}
        }
        self.slide(0);
    }
    /// A double click on an edge makes the column as wide as what is in it; Name fills the window again.
    pub(super) fn fit(&mut self, t: Table, c: Col) {
        self.pull = None;
        if c == Name { self.grids[t as usize].extra = 0.0; return; }
        let mut w = self.cv.width(F::Small, tr(label(t, c))) + self.cv.px(18.0);
        for s in self.texts(t, c) { w = w.max(self.cv.width(if figure(c) { F::Num } else { F::Body }, &s)); }
        let w = ((w + self.cv.px(18.0)) as f32 / self.cv.scale).clamp(LEAST, 600.0);
        if let Some(col) = self.grids[t as usize].cols.iter_mut().find(|x| x.0 == c) { col.1 = w; }
    }
    fn texts(&self, t: Table, c: Col) -> Vec<String> {
        match t {
            Table::History => self.past_texts(c),
            Table::Links => self.link_texts(c),
            Table::Services => self.svcs.all.iter().map(|s| self.svc_cell(s, c)).collect(),
            Table::Startup => match c { By => self.starts.list.iter().map(|e| e.file.company.clone()).collect(), Impact => vec![tr("Not measured").into()], On => vec![tr("Off").into(), "........".into()], _ => vec![size(88_888 << 20)] },
            _ => self.lines.iter().filter_map(|l| match l { Line::Proc(r) => Some(self.cell(r, c)), _ => None }).collect(),
        }
    }

    // ---- what a process's cells say ----

    pub(super) fn by(&self, r: &Row, c: Col) -> Rank { match self.num(r, c) { Some(n) => Rank::Num(n), None if c == Name => Rank::Text(self.called(r.key).to_lowercase()), None => Rank::Text(self.cell(r, c).to_lowercase()) } }
    fn num(&self, r: &Row, c: Col) -> Option<f64> {
        let p = self.sys.procs.get(&r.key)?;
        let x = &p.more;
        Some(match c {
            Pid => r.key.0 as f64, Status => r.status as u8 as f64, Cpu => r.cpu as f64, Mem => r.mem as f64, Io => r.io, Net => r.down + r.up, Down => r.down, Up => r.up, Gpu => r.gpu as f64, GpuMem => r.gmem as f64, GpuLent => r.glent as f64, Threads => r.threads as f64, Handles => r.handles as f64,
            Priority => x.priority as f64, CpuTime => p.cpu_time as f64, Started => r.key.1 as f64, Ws => x.ws as f64, Peak => x.peak as f64, Commit => x.commit as f64, Paged => x.paged as f64, Nonpaged => x.nonpaged as f64, Faults => x.faults as f64, Read => x.read as f64, Written => x.written as f64, Parent => p.ppid as f64, Session => x.session as f64,
            _ => return None,
        })
    }
    pub(super) fn cell(&self, r: &Row, c: Col) -> String {
        let Some(p) = self.sys.procs.get(&r.key) else { return String::new() };
        let (x, n, known) = (&p.more, self.names.get(&r.key), self.sys.samples > 1);
        let own = |f: fn(&Own) -> String| n.and_then(|n| n.own.as_ref()).map_or(String::new(), f);
        match c {
            Name => self.called(r.key),
            Pid => r.key.0.to_string(),
            Status => match r.status { crate::sys::Status::Hung => tr("Not responding"), crate::sys::Status::Suspended => tr("Suspended"), crate::sys::Status::None if self.page == Page::Details => tr("Running"), _ => "" }.into(),
            Cpu => if known { pct(r.cpu) } else { "–".into() },
            Mem => size(r.mem),
            Io => if known { rate(r.io) } else { "–".into() },
            Net | Down | Up => if self.net.knows(r, &self.sys) { mbps(match c { Down => r.down, Up => r.up, _ => r.down + r.up }) } else { "–".into() },
            Gpu => if self.gpu.is_some() { pct(r.gpu) } else { "–".into() },
            GpuMem | GpuLent => { let n = if c == GpuMem { r.gmem } else { r.glent }; if self.gpu.is_none() { "–".into() } else if n < 52428 { fill("{n} MB", &[("n", &0)]) } else { size(n) } }
            Engine => crate::gpu::engine_name(&r.engine),
            Threads => commas(r.threads as u64),
            Handles => commas(r.handles as u64),
            Exe => p.exe.clone(),
            By => n.map_or(String::new(), |n| n.company.clone()),
            About => n.map_or(String::new(), |n| n.title.clone()),
            Path => n.map_or(String::new(), |n| n.file.clone()),
            Cmd => own(|o| o.cmd.clone()),
            // Empty when only an administrator may know.
            User => own(|o| if o.user.is_empty() { "–".into() } else { o.user.clone() }),
            Arch => own(|o| if o.arch.is_empty() { "–" } else { tr(o.arch) }.into()),
            Admin => own(|o| match o.admin { Some(true) => tr("Yes"), Some(false) => tr("No"), None => "–" }.into()),
            Priority => tr(priority(x.priority)).into(),
            CpuTime => { let s = p.cpu_time / 10_000_000; format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) }
            Started => if r.key.1 > 0 { crate::sys::clock(r.key.1) } else { String::new() },
            Ws => size(x.ws), Peak => size(x.peak), Commit => size(x.commit), Paged => size(x.paged), Nonpaged => size(x.nonpaged), Read => size(x.read), Written => size(x.written),
            Faults => commas(x.faults as u64),
            Parent => p.ppid.to_string(),
            Session => x.session.to_string(),
            Now | Impact | On | Starts | Group | Front | Remote | Local | Kind => String::new(),
        }
    }
    /// One cell after Name.
    pub(super) fn draw_cell(&mut self, row: &Row, c: Col, cr: R) {
        let t = self.th();
        let p8 = self.cv.px(8.0);
        let tr = R::new(cr.x + p8, cr.y, cr.w - p8 * 2, cr.h);
        let s = self.cell(row, c);
        if !figure(c) {
            let ink = if c == Status && row.status == crate::sys::Status::Hung { t.danger } else if matches!(c, About) { t.ink } else { t.ink_muted };
            self.cv.text(F::Body, tr, ink, &s);
            return;
        }
        let (mb, zero) = (1048576.0, row.cpu < 0.05);
        let (level, faint) = match c {
            Cpu => (heat(row.cpu as f64, [0.5, 5.0, 15.0, 40.0]), zero),
            Mem => (heat(row.mem as f64 / mb, [100.0, 500.0, 2000.0, 8000.0]), false),
            Io => (heat(row.io / mb, [0.1, 10.0, 100.0, 500.0]), row.io < 52428.0),
            Net | Down | Up => { let m = match c { Down => row.down, Up => row.up, _ => row.down + row.up } / 125_000.0; (heat(m, [0.1, 5.0, 50.0, 250.0]), m < 0.05) }
            Gpu => (heat(row.gpu as f64, [0.5, 5.0, 15.0, 40.0]), row.gpu < 0.05),
            GpuMem => (heat(row.gmem as f64 / mb, [100.0, 500.0, 2000.0, 8000.0]), row.gmem < 52428),
            GpuLent => (heat(row.glent as f64 / mb, [100.0, 500.0, 2000.0, 8000.0]), row.glent < 52428),
            _ => (0, false),
        };
        if level > 0 { self.cv.fill(cr, [t.heat_1, t.heat_2, t.heat_3, t.heat_4][level - 1]); }
        let ink = if level == 4 { t.on_heat } else if faint { t.ink_faint } else if matches!(c, Pid | Parent | Session) { t.ink_muted } else { t.ink };
        self.cv.text_r(F::Num, tr, ink, &s);
    }

    // ---- the header ----

    /// Names, sort arrow and totals. Edges can be dragged, and so can whole columns.
    pub(super) fn draw_head(&mut self, tb: Table, r: R, total: impl Fn(Col) -> String) {
        let t = self.th();
        let (p3, p4, p8, p12) = (self.cv.px(3.0), self.cv.px(4.0), self.cv.px(8.0), self.cv.px(12.0));
        self.cv.fill(r, t.surface);
        let side = self.beside(tb, r);
        let (sort, desc) = self.order(tb);
        let cols = self.cols(tb, r);
        self.totals.clear();
        for &(c, cr) in &cols {
            let area = if c == Name { r } else { side };
            let old = self.cv.clip(area);
            let held = matches!(self.pull, Some(Pull::Col(_, m, _, true)) if m == c);
            let hot = self.hit(cr.and(area), Act::Sort(tb, c)) && self.pull.is_none();
            if held { self.cv.fill(cr, t.accent_soft); } else if hot { self.cv.fill(cr, t.surface_raised); }
            let lo = R::new(cr.x + p8, cr.y + cr.h / 2, cr.w - p8 * 2, cr.h / 2 - p3);
            let ink = if sort == c { t.accent_ink } else { t.ink_muted };
            let arrow = if desc { ic::DOWN } else { ic::UP };
            let name = tr(label(tb, c));
            if figure(c) {
                let w = self.cv.text_r(F::Small, lo, ink, name);
                if sort == c { self.cv.icon(arrow, lo.right() - w - p12 - p4, lo.y + (lo.h - p12) / 2, p12, ink); }
                let all = total(c);
                let up = R::new(lo.x, cr.y + p4, lo.w, cr.h / 2 - self.cv.px(2.0));
                let w = self.cv.text_r(F::NumBold, up, t.ink, &all);
                let card = self.card(c).to_string();
                if !card.is_empty() { self.cv.text_r(F::Small, R::new(up.x, up.y, up.w - w - p4, up.h), t.ink_muted, &card); }
                self.totals.push((c, all));
            } else {
                let lo = if matches!(c, Name | Impact) { R::new(lo.x + p8, lo.y, lo.w - p8, lo.h) } else { lo };
                let w = self.cv.text(F::Small, lo, ink, name);
                if sort == c { self.cv.icon(arrow, lo.x + w + p4, lo.y + (lo.h - p12) / 2, p12, ink); }
            }
            self.cv.unclip(old);
        }
        // Edges last, so that they win over the columns they lie between.
        for &(c, cr) in &cols {
            let e = R::new(cr.right() - p4, r.y, p8, r.h).and(if c == Name { r } else { side });
            if e.w == 0 { continue; }
            let hot = self.hit(e, Act::Edge(tb, c)) && self.pull.is_none() || matches!(self.pull, Some(Pull::Edge(_, m, ..)) if m == c);
            let h = if hot { r.h } else { self.cv.px(14.0) };
            self.cv.fill(R::new(cr.right() - 1, r.bottom() - h - if hot { 0 } else { p4 }, if hot { p3 - 1 } else { 1 }, h), if hot { t.accent } else { t.line });
        }
        self.cv.fill(R::new(r.x, r.bottom() - 1, r.w, 1), t.line);
    }
    /// The bar that shows there is more to the right. `v` is the table without its header.
    pub(super) fn draw_slide(&mut self, tb: Table, v: R) {
        self.slide(0);
        let (n, rest) = self.widths(tb, v.w);
        let room = v.w - n;
        if rest <= room || room <= 0 { return; }
        let t = self.th();
        if self.grid(tb).x > 0 { self.cv.fill(R::new(v.x + n, v.y, 1, v.h), t.line_strong); }
        let w = ((room as i64 * room as i64 / rest as i64) as i32).max(self.cv.px(28.0));
        let x = v.x + n + (self.grid(tb).x as i64 * (room - w) as i64 / (rest - room) as i64) as i32;
        let hot = self.hit(R::new(x, v.bottom() - self.cv.px(10.0), w, self.cv.px(10.0)), Act::Slide(tb)) || matches!(self.pull, Some(Pull::Bar(..)));
        let h = self.cv.px(if hot { 6.0 } else { 4.0 });
        self.cv.round(R::new(x, v.bottom() - h - self.cv.px(2.0), w, h), h / 2, if hot { t.ink_muted } else { t.line_strong });
    }

    // ---- menus ----

    fn column_items(&self, t: Table) -> Vec<Item> {
        let mut v: Vec<Item> = spec(t).iter().filter(|s| !self.unknown(t, s.0)).map(|s| Item { tick: Some(self.seen(t).any(|c| c.0 == s.0)), ..item(tr(label(t, s.0)), "", Act::Toggle(t, s.0), true) }).collect();
        let gb = spec(t).iter().any(|s| matches!(s.0, Mem | Now));
        if gb { v.push(Item { line: true, tick: Some(in_gb()), ..item(tr("Memory in GB"), "", Act::Set(Set::Gb), true) }); }
        let mut line = !gb;
        if t == Table::Procs { v.push(Item { line: std::mem::take(&mut line), tick: Some(self.one), ..item(tr("One list, no groups"), "", Act::Set(Set::One), true) }); }
        for (i, (c, name)) in [(Cpu, tr("Exact CPU total")), (Mem, tr("Exact memory total")), (GpuMem, tr("Exact GPU memory total"))].into_iter().enumerate() {
            if t != Table::Startup && self.seen(t).any(|x| x.0 == c) { v.push(Item { line: std::mem::take(&mut line), tick: Some(self.exact[i]), ..item(name, "", Act::Set(Set::Exact(i)), true) }); }
        }
        if self.cards_all.len() > 1 {
            for (n, c) in [Gpu, GpuMem].into_iter().enumerate().filter(|(_, c)| self.seen(t).any(|x| x.0 == *c || *c == Gpu && x.0 == Engine || *c == GpuMem && x.0 == GpuLent)) {
                let of = self.picks[n].place(&self.cards_all);
                let all = c == GpuMem && self.picks[n] == Pick::All;
                let one = |on, label: String, i, line| Item { line, tick: Some(on), ..item(label, "", Act::Card(c, i), true) };
                v.push(one(of.is_none() && !all, tr(if c == Gpu { key("Use of the busiest GPU") } else { key("Memory of the GPU with the most") }).into(), AUTO, true));
                for (i, card) in self.cards_all.iter().enumerate() {
                    let name = fill("GPU {n}||a graphics card and its number", &[("n", &i)]);
                    let name = if card.name.is_empty() { name } else { format!("{name} ({})", card.name) };
                    v.push(one(of == Some(i), fill(if c == Gpu { key("Use of {card}||a graphics card") } else { key("Memory of {card}||a graphics card") }, &[("card", &name)]), i, false));
                }
                if c == GpuMem { v.push(one(all, tr("Memory of all GPUs together").into(), ALL, false)); }
            }
            line = true;
        }
        v.push(Item { line, ..item(tr("Reset columns"), "", Act::Reset(t), true) });
        v
    }
    pub(super) fn toggle(&mut self, t: Table, c: Col) {
        let on = self.seen(t).any(|x| x.0 == c);
        let g = &mut self.grids[t as usize];
        g.cols.retain(|x| x.0 != c);
        if on { if g.sort == c { (g.sort, g.desc) = (Name, false); } } else {
            g.put(t, c);
        }
        self.slide(0);
        self.need();
        self.resort(t);
    }
    pub(super) fn pick_card(&mut self, c: Col, i: usize) {
        self.picks[(c == GpuMem) as usize] = match i { AUTO => Pick::Auto, ALL => Pick::All, i => match self.cards_all.get(i) { Some(c) => Pick::One(c.clone()), None => return } };
        // The old figures are of another card. The new ones are here in a moment.
        self.gpu = None;
        self.need();
        self.arrange(true);
    }
    pub(super) fn reset(&mut self, t: Table) { self.grids[t as usize] = Grid::new(t); self.resort(t); }

    pub(super) fn columns(&mut self, t: Table) { let (x, y) = self.mouse; self.pop = Some(Pop { x, y, items: self.column_items(t), at: None, columns: Some(t) }); }
    pub fn mouse_right(&mut self, x: i32, y: i32) {
        if self.confirm.is_some() || self.sheet.is_some() || self.menu || self.pull.is_some() { return; }
        self.pop = None;
        self.mouse = (x, y);
        // An open menu hid what is under it; find that again.
        self.render();
        match self.at(x, y) {
            Some(Act::Sort(t, _) | Act::Edge(t, _)) => self.columns(t),
            Some(Act::Row(k) | Act::Twist(k)) => { self.select(k); self.row_menu(x, y); }
            Some(Act::Start(i) | Act::StartTurn(Some(i))) => { self.pick_startup(i); self.row_menu(x, y); }
            Some(Act::User(s) | Act::UserTwist(s)) => { self.pick_user(s); self.row_menu(x, y); }
            Some(Act::Past(i)) => { self.pick_past(i); self.row_menu(x, y); }
            Some(Act::Link(l)) => { self.pick_link(l); self.row_menu(x, y); }
            Some(Act::Svc(i)) => { self.pick_service(i); self.row_menu(x, y); }
            _ => {}
        }
    }
    /// The menu of the chosen row.
    pub(super) fn row_menu(&mut self, x: i32, y: i32) {
        let Some(t) = self.table_now() else { return };
        let mut v = vec![];
        match t {
            Table::Users if self.user().is_some() => {
                let s = self.users.sel.unwrap_or(0);
                let shut = self.users.shut.contains(&s);
                v.push(item(if shut { tr("Expand") } else { tr("Collapse") }, if shut { "Right" } else { "Left" }, Act::UserTwist(s), true));
                v.push(Item { line: true, ..item(tr("Disconnect||a person's session"), "", Act::Leave(false), true) });
                v.push(item(tr("Sign out"), "", Act::Leave(true), true));
            }
            Table::Links => {
                let Some(r) = self.target() else { return };
                let file = self.file().is_some();
                v.push(item(if self.is_explorer(r.key) { tr("Restart") } else { tr("End task") }, "Del", Act::End, true));
                v.push(Item { line: true, ..item(tr("Go to process"), "", Act::Go(Page::Processes), true) });
                v.push(item(tr("Go to details"), "", Act::Go(Page::Details), true));
                v.push(item(tr("Open file location"), "", Act::Folder, file));
                v.push(item(tr("Properties"), "", Act::Properties, file));
            }
            Table::History => {
                if self.past_at().is_none() { return; }
                let file = self.past_path().is_some();
                v.push(item(tr("Open file location"), "", Act::Folder, file));
                v.push(item(tr("Properties"), "", Act::Properties, file));
            }
            Table::Procs | Table::Details | Table::Users => {
                let Some(r) = self.row() else { return };
                let (k, group, file) = (r.key, r.group, self.names.get(&r.key).is_some_and(|n| !n.file.is_empty()));
                if r.kids > 0 { v.push(item(if r.open { tr("Collapse") } else { tr("Expand") }, if r.open { "Left" } else { "Right" }, Act::Twist(k), true)); }
                v.push(item(if t != Table::Details && self.is_explorer(k) { tr("Restart") } else { tr("End task") }, "Del", Act::End, true));
                v.push(item(tr("End everything it started"), "Shift+Del", Act::EndAll, self.tree.kids.contains_key(&k)));
                let slow = eco(k);
                v.push(Item { tick: Some(slow == Some(true)), ..item(tr("Efficiency mode"), "Alt+V", Act::Eco(slow != Some(true)), group != crate::sys::Group::Windows) });
                if t == Table::Details {
                    let now = self.sys.procs.get(&k).map_or("", |p| priority(p.more.priority));
                    for (i, (class, name, short)) in PRIORITIES.into_iter().enumerate() { v.push(Item { line: i == 0, tick: Some(now == short), ..item(tr(name), "", Act::Priority(class), true) }); }
                    v.push(item(tr("Processors…"), "", Act::Cores, true));
                }
                v.push(item(tr("Make a dump file"), "", Act::Dump, true));
                v.push(Item { line: true, ..if t != Table::Details { item(tr("Go to details"), "", Act::Go(Page::Details), true) } else { item(tr("Go to process"), "", Act::Go(Page::Processes), true) } });
                if self.svcs_of(k.0).is_some() { v.push(item(tr("Go to service"), "", Act::Go(Page::Services), true)); }
                v.push(item(tr("Open file location"), "", Act::Folder, file));
                v.push(item(tr("Properties"), "", Act::Properties, file));
            }
            Table::Startup => {
                let on = self.turn_label();
                v.push(item(if on == Some(false) { tr("Turn on") } else { tr("Turn off") }, "Enter", Act::StartTurn(None), on.is_some()));
                let file = self.start_path().is_some();
                v.push(Item { line: true, ..item(tr("Open file location"), "", Act::Folder, file) });
                v.push(item(tr("Properties"), "", Act::Properties, file));
            }
            Table::Services => {
                let Some(s) = self.svc() else { return };
                let pid = s.pid;
                for (what, name) in [(Do::Start, tr("Start||a service")), (Do::Stop, tr("Stop||a service")), (Do::Restart, tr("Restart"))] { v.push(item(name, "", Act::Serve(what), self.can_serve(what))); }
                v.push(Item { line: true, ..item(tr("Go to details"), "", Act::Go(Page::Details), pid != 0) });
            }
        }
        v.push(Item { line: true, ..item(tr("Choose columns…"), "", Act::Columns(t), true) });
        self.pop = Some(Pop { x, y, items: v, at: None, columns: None });
    }
    /// From the keyboard: beside the chosen row.
    pub(super) fn menu_key(&mut self) {
        let (x, y) = self.hits.iter().find(|h| match h.1 { Act::Row(k) => self.sel == Some(k), Act::Start(i) => self.start_at() == Some(i), Act::Svc(i) => self.svc_at() == Some(i), Act::Past(i) => self.past_at() == Some(i), Act::Link(l) => self.links.sel == Some(l), Act::User(s) => self.users.sel == Some(s), _ => false }).map_or((self.rail() + self.cv.px(40.0), self.cv.px(TITLE + BAR + HEAD)), |h| (h.0.x + self.cv.px(40.0), h.0.bottom()));
        self.row_menu(x, y);
        if let Some(p) = &mut self.pop { p.at = p.items.iter().position(|i| i.on); } else if let Some(t) = self.table_now() { self.mouse = (x, y); self.columns(t); }
    }
    /// The languages, below the setting.
    pub(super) fn languages(&mut self) {
        let r = self.place_of(Act::Set(Set::Lang));
        let one = |l: Option<words::Lang>, name| Item { tick: Some(self.lang == l), ..item(name, "", Act::Lang(l), true) };
        let items: Vec<Item> = [one(None, tr("Same as Windows"))].into_iter().chain(words::Lang::ALL.map(|l| Item { line: l == words::Lang::En, ..one(Some(l), l.name()) })).collect();
        let at = items.iter().position(|i| i.tick == Some(true));
        self.pop = Some(Pop { x: r.right(), y: r.y, items, at, columns: None });
    }
    pub(super) fn pick(&mut self, i: usize) {
        let Some(p) = &mut self.pop else { return };
        let Some((act, t)) = p.items.get(i).filter(|i| i.on).map(|i| (i.act, p.columns)) else { return };
        p.at = p.at.map(|_| i);
        match t {
            // The column menu stays open, so several can be chosen in one go.
            Some(t) => { self.act(act); let v = self.column_items(t); if let Some(p) = &mut self.pop { p.items = v; } }
            None => { let was = self.pop.take(); self.act(act); if let (Act::Columns(_), Some(p), Some(was)) = (act, &mut self.pop, was) { (p.x, p.y, p.at) = (was.x, was.y, was.at.map(|_| 0)); } }
        }
    }
    pub(super) fn pop_key(&mut self, vk: u32) {
        let Some(p) = &mut self.pop else { return };
        let n = p.items.len();
        match vk {
            0x26 | 0x28 => {
                let by = if vk == 0x28 { 1 } else { n - 1 };
                let mut i = p.at.map_or(if vk == 0x28 { 0 } else { n - 1 }, |i| (i + by) % n);
                for _ in 0..n { if p.items[i].on { break; } i = (i + by) % n; }
                p.at = Some(i);
            }
            0x0D | 0x20 => if let Some(i) = p.at { self.pick(i) },
            0x1B | 0x5D => self.pop = None,
            _ => {}
        }
    }
    pub(super) fn draw_pop(&mut self) {
        let Some(p) = self.pop.take() else { return };
        let t = self.th();
        let f = self.cv.full();
        self.hits.clear();
        self.hit(f, Act::Shade);
        let (p4, p6, p10, p16, h) = (self.cv.px(4.0), self.cv.px(6.0), self.cv.px(10.0), self.cv.px(16.0), self.cv.px(28.0));
        let ticks = if p.items.iter().any(|i| i.tick.is_some()) { p16 + p6 } else { 0 };
        let w = p.items.iter().map(|i| self.cv.width(F::Body, &i.label) + if i.key.is_empty() { 0 } else { self.cv.width(F::Small, &words::keys(i.key)) + p16 }).max().unwrap_or(0) + ticks + p10 * 2 + p4;
        // Too long for the window: more columns of items, side by side.
        let room = ((f.h - p16 * 2 - p6 * 2) / h).max(4) as usize;
        let across = p.items.len().div_ceil(room);
        let down = p.items.len().div_ceil(across);
        let lines = p.items.chunks(down).map(|c| c[1..].iter().filter(|i| i.line).count()).max().unwrap_or(0) as i32 * p6;
        let (bw, bh) = (w * across as i32 + p6 * 2, down as i32 * h + lines + p6 * 2);
        let b = R::new(p.x.min(f.w - bw - p4).max(p4), p.y.min(f.h - bh - p4).max(p4), bw, bh);
        let (rad, small) = (self.rad(8.0), self.rad(4.0));
        self.cv.boxed(b, rad, t.surface_raised, t.line_strong);
        let mut y = b.y + p6;
        for (i, it) in p.items.iter().enumerate() {
            if i % down == 0 { y = b.y + p6; }
            let x = b.x + p6 + (i / down) as i32 * w;
            if it.line && i % down > 0 { self.cv.fill(R::new(x, y + p6 / 2, w, 1), t.line); y += p6; }
            let r = R::new(x, y, w, h);
            let hot = self.hit(r, Act::Pick(i));
            if it.on && (hot || p.at == Some(i)) { self.cv.round(r, small, t.accent_soft); }
            if it.tick == Some(true) { self.cv.icon(ic::CHECK, r.x + p6, r.y + (h - p16) / 2, p16, t.accent_ink); }
            let ink = if it.on { t.ink } else { t.line_strong };
            self.cv.text(F::Body, R::new(r.x + p10 + ticks, r.y, r.w - p10 - ticks, h), ink, &it.label);
            self.cv.text_r(F::Small, R::new(r.x, r.y, r.w - p10, h), if it.on { t.ink_muted } else { t.line_strong }, &words::keys(it.key));
            y += h;
        }
        self.pop = Some(p);
    }
}
