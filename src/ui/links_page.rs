// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! The Connections page: what every program is connected to, and what waits for someone to connect.
//! Only what this PC itself knows: no names are looked up online.
use super::*;

pub struct Link { /** Its own number, so that a row stays the same one while others come and go. */ id: u64, pub pid: u32, /** The program that made it, for as long as it is known to run. Never looked up by number again: that may be another's by then. */ key: Option<Key>, pub conn: Conn }
#[derive(Default)]
pub struct Links {
    all: Vec<Link>,
    shown: Vec<usize>,
    /// The rows as last shown.
    order: Vec<u64>,
    loaded: bool,
    asking: bool,
    pub(super) sel: Option<u64>,
    pub(super) view: R,
}
impl Links { pub(super) fn list(&self) -> impl Iterator<Item = &Link> { self.shown.iter().map(|i| &self.all[*i]) } }

impl App {
    pub(super) fn load_links(&mut self) {
        let Some(w) = &self.workers else { return };
        if !std::mem::replace(&mut self.links.asking, true) { w.later(|| Msg::Links(connections())); }
    }
    pub fn got_links(&mut self, v: Vec<Owned>) {
        let first = !std::mem::replace(&mut self.links.loaded, true);
        self.links.asking = false;
        let (mut seen, pids) = (HashSet::new(), self.sys.by_pid());
        // What nobody owns any more is only Windows tidying up.
        self.links.all = v.into_iter().filter(|c| c.0 != 0).map(|(pid, at, conn)| { let key = pids.get(&pid).copied().filter(|k| made(*k, at)); Link { id: crate::access::id((pid, key, conn.udp, &conn.local, &conn.remote)), pid, key, conn } }).filter(|l| seen.insert(l.id)).collect();
        self.sort_links(false);
        if first { if let Some(k) = self.sel { let one = self.links.list().find(|l| l.key == Some(k)).map(|l| l.id); self.links.sel = one; } }
        if self.links.sel.is_some_and(|s| !seen.contains(&s)) { self.links.sel = None; }
    }
    /// While the pointer is busy over the list, rows stay where they are.
    pub(super) fn sort_links(&mut self, force: bool) {
        let hold = !force && self.links.view.has(self.mouse.0, self.mouse.1) && self.moved.is_some_and(|m| m.elapsed().as_secs() < 3);
        let old: HashMap<u64, usize> = if hold { self.links.order.iter().enumerate().map(|(i, l)| (*l, i)).collect() } else { HashMap::new() };
        let want = self.filter.to_lowercase();
        let (sort, desc) = { let g = self.grid(Table::Links); (g.sort, g.desc) };
        let mut v: Vec<(usize, (u32, String), String)> = self.links.all.iter().enumerate().filter_map(|(i, l)| {
            let name = self.link_name(l).to_lowercase();
            let exe = || self.owner(l).is_some_and(|k| self.sys.procs[&k].exe.to_lowercase().contains(&want));
            if !(want.is_empty() || name.contains(&want) || l.conn.remote.contains(&want) || l.conn.local.contains(&want) || l.pid.to_string() == want || exe()) { return None; }
            let by = match sort { Col::Pid => (l.pid, String::new()), Col::Name => (0, name.clone()), c => (0, self.link_cell(l, c)) };
            Some((i, by, name))
        }).collect();
        v.sort_by(|a, b| if desc { b.1.cmp(&a.1) } else { a.1.cmp(&b.1) }.then_with(|| a.2.cmp(&b.2)).then(a.0.cmp(&b.0)));
        if hold { v.sort_by_key(|x| old.get(&self.links.all[x.0].id).copied().unwrap_or(usize::MAX)); }
        self.links.shown = v.into_iter().map(|v| v.0).collect();
        self.links.order = self.links.list().map(|l| l.id).collect();
    }
    fn owner(&self, l: &Link) -> Option<Key> { l.key.filter(|k| self.sys.procs.contains_key(k)) }
    fn link_name(&self, l: &Link) -> String { self.owner(l).map_or(fill("Process {id}", &[("id", &l.pid)]), |k| self.title(k)) }
    pub(super) fn link_cell(&self, l: &Link, c: Col) -> String {
        match c {
            Col::Name => self.link_name(l),
            Col::Pid => l.pid.to_string(),
            Col::Status => tr(l.conn.state).into(),
            Col::Remote => l.conn.remote.clone(),
            Col::Local => l.conn.local.clone(),
            Col::Kind => if l.conn.udp { "UDP" } else { "TCP" }.into(),
            _ => String::new(),
        }
    }
    pub(super) fn link_texts(&self, c: Col) -> Vec<String> { self.links.all.iter().map(|l| self.link_cell(l, c)).collect() }
    /// For screen readers: every row's number, name and cells.
    pub(super) fn link_rows(&self, cols: &[Col]) -> Vec<(u64, String, Vec<String>)> {
        self.links.list().map(|l| (l.id, self.link_name(l), cols.iter().map(|c| self.link_cell(l, *c)).collect())).collect()
    }
    pub(super) fn link_at(&self) -> Option<usize> { let s = self.links.sel?; self.links.list().position(|l| l.id == s) }
    /// The process behind the chosen row.
    pub(super) fn link_key(&self) -> Option<Key> { self.owner(self.links.list().nth(self.link_at()?)?) }
    pub(super) fn pick_link(&mut self, l: u64) {
        self.links.sel = Some(l);
        match self.link_key() { Some(k) => self.select(k), None => self.sel = None }
        let Some(i) = self.link_at() else { return };
        let (y, h, v) = (i as i32 * self.cv.px(ROW), self.cv.px(ROW), self.links.view.h);
        self.scroll[8].2 = self.links.shown.len() as i32 * h + self.cv.px(8.0);
        let s = &mut self.scroll[8];
        s.1 = s.1.min(y as f32).max((y + h - v) as f32);
        if !self.smooth { s.0 = s.1; }
        self.bound();
    }
    pub(super) fn links_key(&mut self, vk: u32, ctrl: bool) {
        let (n, page) = (self.links.shown.len() as i32, (self.links.view.h / self.cv.px(ROW).max(1) - 1).max(1));
        let by = match vk {
            0x31..=0x35 if ctrl && self.deep => return self.act(Act::Tab(TABS[vk as usize - 0x31].0)),
            0x2E => return self.end_task(false),
            0x1B => return self.act(Act::Wipe),
            0x26 => -1, 0x28 => 1, 0x21 => -page, 0x22 => page, 0x24 => -n, 0x23 => n, _ => return,
        };
        if n == 0 { return; }
        let to = match self.link_at() { Some(i) => (i as i32 + by).clamp(0, n - 1), None if vk == 0x23 => n - 1, None => 0 };
        let l = self.links.list().nth(to as usize).map(|l| l.id);
        if let Some(l) = l { self.pick_link(l); }
    }
    pub(super) fn links_line(&self) -> String {
        let live = self.links.all.iter().filter(|l| l.conn.state != "Listening").count();
        words::list(&[count("{n} connections", live, &[]), count("{n} open ports", self.links.all.len() - live, &[])])
    }
    pub(super) fn draw_links(&mut self, r: R) {
        let t = self.th();
        let (p3, p8, p16, head, line, px) = (self.cv.px(3.0), self.cv.px(8.0), self.cv.px(16.0), self.cv.px(HEAD), self.cv.px(ROW), self.icon_px());
        let v = R::new(r.x, r.y + head, r.w, r.h - head);
        self.links.view = v;
        self.scroll[8].2 = self.links.shown.len() as i32 * line + p8;
        self.bound();
        let (all, shown) = (std::mem::take(&mut self.links.all), std::mem::take(&mut self.links.shown));
        let old = self.cv.clip(v);
        for (i, l) in shown.iter().map(|i| &all[*i]).enumerate() {
            let row = R::new(v.x, v.y + i as i32 * line - self.scroll[8].0 as i32, v.w, line);
            if row.bottom() <= v.y || row.y >= v.bottom() { continue; }
            let on = self.links.sel == Some(l.id);
            let hot = self.hit(row.and(v), Act::Link(l.id));
            self.cv.fill(row, if on { t.accent_soft } else if hot { t.surface_raised } else { t.surface });
            let (side, live) = (self.beside(Table::Links, row), l.conn.state == "Connected");
            for (c, cr) in self.cols(Table::Links, row) {
                if c == Col::Name {
                    let (x, name) = (cr.x + p16, self.link_name(l));
                    match self.owner(l) { Some(k) => self.draw_icon(k, x, cr.y + (cr.h - px) / 2, px), None => self.draw_tile(None, &name, x, cr.y + (cr.h - px) / 2, px) }
                    self.cv.text(F::Body, R::new(x + px + p8, cr.y, cr.right() - x - px - p8 * 2, cr.h), t.ink, &name);
                    continue;
                }
                let (tr, text) = (R::new(cr.x + p8, cr.y, cr.w - p8 * 2, cr.h), self.link_cell(l, c));
                let old = self.cv.clip(side);
                if c == Col::Pid { self.cv.text_r(F::Num, tr, t.ink_muted, &text); } else { self.cv.text(F::Body, tr, if live && matches!(c, Col::Status | Col::Remote) { t.ink } else { t.ink_muted }, &text); }
                self.cv.unclip(old);
            }
            if on { self.cv.fill(R::new(row.x, row.y, p3, row.h), t.accent); }
        }
        if shown.is_empty() {
            let s = if !self.links.loaded { tr("Looking…").into() } else if self.filter.is_empty() { tr("No program has a connection.").into() } else { fill("No connection matches “{filter}”. Esc clears the filter.", &[("filter", &self.filter)]) };
            self.draw_empty(v, s);
        }
        self.cv.unclip(old);
        (self.links.all, self.links.shown) = (all, shown);
        self.draw_head(Table::Links, R::new(r.x, r.y, r.w, head), |_| String::new());
        self.draw_scroll(8);
        self.draw_slide(Table::Links, v);
    }
}
