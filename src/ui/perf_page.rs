// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! The page rail and the Performance page: device cards, the chosen device's graphs and figures,
//! and, in Deep mode, the rest of what is known about it in the same panel the inspector uses.
use super::*;
use crate::perf::{Dev, Kind, More, Plot, SLOTS};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page { Processes, Performance, History, Startup, Users, Details, Services, Links, Settings }
pub(super) const PAGES: [(Page, &str, &str); 9] = [(Page::Processes, key("Processes"), ic::PROCESSES), (Page::Performance, key("Performance"), ic::PERFORMANCE), (Page::History, key("App history"), ic::HISTORY), (Page::Startup, key("Startup apps"), ic::STARTUP), (Page::Users, key("Users"), ic::USERS), (Page::Details, key("Details"), ic::DETAILS), (Page::Services, key("Services"), ic::SERVICES), (Page::Links, key("Connections"), ic::LINKS), (Page::Settings, key("Settings"), ic::SETTINGS)];

const CARD: f32 = 56.0;
/// How many programs a graphics card's page names.
const HOLDERS: usize = 5;
pub(super) const HELD: &str = key("Most of its memory is held by||a graphics card, a list of programs follows");

impl App {
    fn tone(&self, k: Kind) -> u32 { let t = self.th(); match k { Kind::Cpu => t.cpu, Kind::Mem => t.mem, Kind::Disk => t.disk, Kind::Net => t.net, Kind::Gpu => t.gpu } }
    /// The chosen device, or the first if it has been unplugged.
    pub(super) fn dev_at(&self) -> usize { self.devs.iter().position(|d| d.id == self.dev).unwrap_or(0) }

    pub fn go_page(&mut self, p: Page) {
        if self.page == p { return; }
        let list = self.listing();
        self.page = p;
        self.scroll[1] = (0.0, 0.0, 0);
        if !self.filter.is_empty() { self.filter.clear(); self.refind(); }
        match p {
            Page::Processes | Page::Details | Page::Users => { self.users.sel = None; if p == Page::Users { self.load_users(); } if list { self.scroll[0] = (0.0, 0.0, 0); } self.need(); self.arrange(true); self.inspect(); self.reveal(); }
            Page::Services => self.load_services(),
            Page::Links => { self.links.sel = None; self.need(); self.load_links(); self.inspect(); }
            Page::History => self.load_history(false),
            Page::Settings => self.open_settings(), Page::Startup => self.open_startup(), _ => {} }
    }
    /// Ctrl+Tab goes round the pages, leaving out Settings.
    pub(super) fn next_page(&mut self, back: bool) {
        let n = PAGES.len() - 1;
        let i = PAGES.iter().position(|p| p.0 == self.page).unwrap_or(0);
        self.go_page(PAGES[if i == n { if back { n - 1 } else { 0 } } else { (i + if back { n - 1 } else { 1 }) % n }].0);
    }
    pub(super) fn ask_perf(&self) {
        let compressed = self.sys.procs.values().find(|p| p.exe == "Memory Compression").map_or(0, |p| p.mem);
        if let Some(w) = &self.workers { w.perf(crate::perf::Ask { full: self.page == Page::Performance, compressed }); }
        self.ask_held();
    }
    /// Who holds a graphics card's memory is only asked while that card is looked at.
    fn ask_held(&self) {
        if self.page != Page::Performance || self.sys.samples < 2 || self.devs.get(self.dev_at()).is_none_or(|d| d.kind != Kind::Gpu) { return; }
        if let Some(w) = &self.workers { w.gpu(&self.picks); }
    }
    /// The programs that hold the most of a graphics card's memory, Windows' own too, and what is left of it.
    pub(super) fn holders(&self, d: &Dev) -> Vec<(String, String)> {
        let Some(held) = self.gpu.as_ref().and_then(|g| g.held.iter().find(|h| h.id == d.id)) else { return vec![] };
        let pids = self.sys.by_pid();
        // What each surely holds, and what it was given beyond that.
        let mut sums: Vec<(String, u64, u64)> = vec![];
        for (pid, (sure, given)) in &held.by {
            let Some(k) = pids.get(pid) else { continue };
            let (name, more) = (self.title(*k), given.saturating_sub(*sure));
            match sums.iter_mut().find(|s| s.0 == name) { Some(s) => { s.1 += sure; s.2 += more; } None => sums.push((name, *sure, more)) }
        }
        // Memory no program surely holds is most likely of the one that was given that much, if there is only one like it.
        let lost = held.used.saturating_sub(sums.iter().map(|s| s.1).sum());
        sums.sort_by_key(|s| std::cmp::Reverse(s.2));
        let next = sums.get(1).map_or(0, |s| s.2);
        if let Some(s) = sums.first_mut().filter(|s| lost >= 1 << 30 && s.2 >= lost / 4 * 3 && next <= s.2 / 2) { (s.0, s.1) = (fill("{name} (probably)||a program that most likely holds memory", &[("name", &s.0)]), s.1 + lost.min(s.2)); }
        sums.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        sums.truncate(HOLDERS);
        sums.retain(|s| s.1 >= 1 << 20);
        let rest = held.used.saturating_sub(sums.iter().map(|s| s.1).sum());
        if rest >= 1 << 20 { sums.push((tr("Everything else").into(), rest, 0)); }
        sums.into_iter().map(|(n, v, _)| (n, size(v))).collect()
    }
    pub(super) fn pick_dev(&mut self, i: usize) {
        let Some(d) = self.devs.get(i) else { return };
        if d.id != self.dev { self.dev = d.id.clone(); self.scroll[1] = (0.0, 0.0, 0); self.scroll[3] = (0.0, 0.0, 0); self.ask_held(); }
        let (y, h) = (self.cv.px(8.0) + i as i32 * self.cv.px(CARD + 2.0), self.cv.px(CARD));
        let s = &mut self.scroll[2];
        s.1 = s.1.min(y as f32).max((y + h - self.cards.h) as f32);
        if !self.smooth { s.0 = s.1; }
        self.bound();
    }
    pub(super) fn perf_key(&mut self, vk: u32) {
        let i = self.dev_at();
        match vk {
            0x26 => self.pick_dev(i.saturating_sub(1)),
            0x28 => self.pick_dev((i + 1).min(self.devs.len().saturating_sub(1))),
            0x24 => self.pick_dev(0),
            0x23 => self.pick_dev(self.devs.len().saturating_sub(1)),
            _ => {}
        }
    }

    /// Pages from the top; Settings at the bottom.
    fn rail_item(&self, r: R, i: usize) -> R {
        let p4 = self.cv.px(4.0);
        // A very low window has them closer together.
        let h = self.cv.px(36.0).min((r.h - p4) / PAGES.len() as i32 - p4);
        R::new(r.x + p4, if i + 1 == PAGES.len() { r.bottom() - p4 - h } else { r.y + p4 + i as i32 * (h + p4) }, r.w - p4 * 2, h)
    }
    pub(super) fn draw_rail(&mut self, r: R) {
        let t = self.th();
        let (p3, p9, s) = (self.cv.px(3.0), self.cv.px(9.0), self.cv.px(18.0));
        let rad = self.rad(6.0);
        for (i, (page, _, icon)) in PAGES.into_iter().enumerate() {
            let b = self.rail_item(r, i);
            let hot = self.hit(b, Act::Page(page));
            let on = self.page == page;
            if on { self.cv.round(b, rad, t.accent_soft); self.cv.fill(R::new(b.x, b.y + p9, p3, b.h - p9 * 2), t.accent); } else if hot { self.cv.round(b, rad, t.surface_raised); }
            self.cv.icon(icon, b.x + (b.w - s) / 2, b.y + (b.h - s) / 2, s, if on || hot { t.ink } else { t.ink_muted });
        }
    }
    /// The name of the page under the pointer, drawn over whatever is beside the rail.
    pub(super) fn draw_rail_label(&mut self, r: R) {
        let Some((i, name)) = PAGES.iter().enumerate().find(|(_, p)| self.hot == Some(Act::Page(p.0))).map(|(i, p)| (i, tr(p.1))) else { return };
        let t = self.th();
        let (p4, p10, b) = (self.cv.px(4.0), self.cv.px(10.0), self.rail_item(r, i));
        let w = self.cv.width(F::Body, name) + p10 * 2;
        let b = R::new(r.right() + p4, b.y + p4, w, b.h - p4 * 2);
        let rad = self.rad(6.0);
        self.cv.boxed(b, rad, t.surface_raised, t.line_strong);
        self.cv.text_c(F::Body, b, t.ink, name);
    }

    pub(super) fn draw_perf(&mut self, r: R) {
        let t = self.th();
        if self.devs.is_empty() { return self.draw_empty(r, tr("Reading the hardware…").into()); }
        // On a very narrow page the cards are graphs only.
        let cw = self.cv.px(if r.w >= self.cv.px(640.0) { 236.0 } else if r.w >= self.cv.px(420.0) { 196.0 } else { 68.0 });
        self.cards = R::new(r.x, r.y, cw, r.h);
        self.body = R::new(r.x + cw + 1, r.y, r.w - cw - 1, r.h);
        self.scroll[2].2 = self.cv.px(16.0) + self.devs.len() as i32 * self.cv.px(CARD + 2.0);
        self.bound();
        let at = self.dev_at();
        let devs = std::mem::take(&mut self.devs);
        self.draw_cards(&devs, at);
        self.draw_device(&devs[at]);
        self.devs = devs;
        self.cv.fill(R::new(r.x, r.y, r.w, 1), t.line);
    }

    fn draw_cards(&mut self, devs: &[Dev], at: usize) {
        let t = self.th();
        let k1 = self.cv.scale;
        let p = move |v: f32| (v * k1).round() as i32;
        let (v, p8) = (self.cards, p(8.0));
        let (rad, small) = (self.rad(6.0), self.rad(3.0));
        self.cv.fill(v, t.bg);
        self.cv.fill(R::new(v.right(), v.y, 1, v.h), t.line);
        let old = self.cv.clip(v);
        for (i, d) in devs.iter().enumerate() {
            let b = R::new(v.x + p8, v.y + p8 + i as i32 * p(CARD + 2.0) - self.scroll[2].0 as i32, v.w - p8 * 2, p(CARD));
            let hot = self.hit(b.and(v), Act::Dev(i));
            if i == at { self.cv.boxed(b, rad, t.accent_soft, t.line_strong); } else if hot { self.cv.round(b, rad, t.surface_raised); }
            let g = R::new(b.x + p8, b.y + (b.h - p(36.0)) / 2, p(if v.w < p(236.0) { 36.0 } else { 52.0 }), p(36.0));
            self.well(g, small);
            if let Some((plot, (_, l))) = d.plots.first().and_then(|p| Some((p, p.lines.first()?))) { let c = self.tone(d.kind); self.cv.graph(g.inset(p(1.0).max(1)), l, SLOTS, plot.top, c, true, 0.0); }
            let x = g.right() + p(10.0);
            let w = b.right() - x - p(6.0);
            if w < p(40.0) { continue; }
            self.cv.text(F::Bold, R::new(x, b.y + p8, w, p(20.0)), t.ink, &d.name);
            self.cv.text(F::Small, R::new(x, b.y + p(28.0), w, p(18.0)), t.ink_muted, &d.value);
        }
        self.cv.unclip(old);
        self.draw_scroll(2);
    }

    fn draw_device(&mut self, d: &Dev) {
        let t = self.th();
        let k1 = self.cv.scale;
        let p = move |v: f32| (v * k1).round() as i32;
        let (v, p8, p16) = (self.body, p(8.0), p(16.0));
        let (x, w) = (v.x + p16, v.w - p16 * 2);
        // Wide figures get wide columns, so nothing shifts as the numbers change.
        let widest = d.figures.iter().map(|f| self.cv.width(F::Big, &f.1)).max().unwrap_or(0) + p8;
        let cell = p(if matches!(d.kind, Kind::Mem | Kind::Gpu) { 190.0 } else { 140.0 }).max((widest + p(19.0)) / p(20.0) * p(20.0));
        let n = d.figures.len() as i32;
        let cols = match (w / cell).clamp(1, if n <= 4 { n.max(1) } else { 3 }) { 3 if n == 4 => 2, c => c };
        let (fh, lh) = (p(50.0), p(22.0));
        let lw = d.facts.iter().map(|f| self.cv.width(F::Body, tr(f.0)) + p(12.0)).max().unwrap_or(0).max(p(122.0)).min(w * 45 / 100);
        let half = w >= p(500.0).max(lw * 2 + p(200.0));
        let fw = if half { w / 2 } else { w };
        // Facts sit two to a row; a long one gets a row to itself.
        let mut cells = vec![];
        let (mut row, mut right) = (0, false);
        for f in &d.facts {
            let long = !half || self.cv.width(F::Body, &f.1) > fw - lw - p8;
            if long && right { row += 1; right = false; }
            cells.push((x + if right { fw } else { 0 }, row, if long { w } else { fw }));
            if long || right { row += 1; right = false; } else { right = true; }
        }
        let facts = (row + right as i32) * lh;
        let (head, bar) = (p(52.0), if d.bar.is_some() { p(46.0) } else { 0 });
        let figures = (n + cols - 1) / cols * fh;
        let plots = d.plots.len().max(1) as i32;
        // Always room for all its lines, so the graphs keep their height as programs come and go.
        let holders = self.holders(d);
        let across = 1 + half as i32;
        let held = if holders.is_empty() { 0 } else { p(20.0) + (HOLDERS as i32 + across) / across * lh + p(8.0) };
        let rest = head + bar + figures + facts + held + p(18.0) + p(40.0);
        let each = ((v.h - rest) / plots).max(p(110.0));
        self.scroll[3].2 = rest + each * plots;
        self.bound();
        let old = self.cv.clip(v);
        let mut y = v.y - self.scroll[3].0 as i32;
        let big = d.figures.first().map_or("", |f| &f.1);
        let bw = if matches!(d.kind, Kind::Cpu | Kind::Disk | Kind::Gpu) { self.cv.text_r(F::Big, R::new(x, y + p8, w, p(28.0)), t.ink, big) + p16 } else { 0 };
        self.cv.text(F::Title, R::new(x, y + p(6.0), w - bw, p(24.0)), t.ink, &d.name);
        self.cv.text(F::Small, R::new(x, y + p(29.0), w - bw, p(18.0)), t.ink_muted, &d.model);
        y += head;
        for plot in &d.plots { self.draw_plot(R::new(x, y, w, each), plot, d.kind); y += each; }
        self.cv.text(F::Small, R::new(x, y - p(4.0), w, p(16.0)), t.ink_muted, tr("60 seconds ago"));
        self.cv.text_r(F::Small, R::new(x, y - p(4.0), w, p(16.0)), t.ink_muted, tr("Now||the end of a graph"));
        y += p(18.0);
        if let Some((used, cached)) = d.bar {
            let b = R::new(x, y + p8, w, p(12.0));
            let (u, c) = ((w as f32 * used) as i32, (w as f32 * cached) as i32);
            self.cv.fill(b, t.graph_bg);
            self.cv.fill(R::new(b.x, b.y, u, b.h), t.mem);
            self.cv.fill(R::new(b.x + u + p(1.0), b.y, (c - p(1.0)).max(0), b.h), blend(t.mem, t.graph_bg, 100));
            let (mut kx, s) = (x, p(8.0));
            for (name, c) in [(tr("In use"), t.mem), (tr("Cached, given back when needed"), blend(t.mem, t.graph_bg, 100)), (tr("Free||memory"), t.graph_bg)] {
                self.cv.boxed(R::new(kx, y + p(28.0), s, s), 0, c, t.line_strong);
                kx += s + p(6.0);
                kx += self.cv.text(F::Small, R::new(kx, y + p(23.0), x + w - kx, p(18.0)), t.ink_muted, name) + p16;
            }
            y += bar;
        }
        y += p8;
        for (i, (l, s)) in d.figures.iter().enumerate() {
            let (cx, cy) = (x + i as i32 % cols * (w / cols), y + i as i32 / cols * fh);
            self.cv.text(F::Small, R::new(cx, cy, w / cols - p8, p(16.0)), t.ink_muted, tr(l));
            self.cv.text(F::Big, R::new(cx, cy + p(16.0), w / cols - p8, p(26.0)), t.ink, s);
        }
        y += figures + p8;
        if !holders.is_empty() {
            self.cv.text(F::Small, R::new(x, y, w, p(16.0)), t.ink_muted, tr(HELD));
            let hw = (fw - p16 * (across - 1)).min(p(420.0));
            for (i, (name, v)) in holders.iter().enumerate() {
                let (hx, hy) = (x + i as i32 % across * fw, y + p(20.0) + i as i32 / across * lh);
                let vw = self.cv.text_r(F::Body, R::new(hx, hy, hw, lh), t.ink, v);
                self.cv.text(F::Body, R::new(hx, hy, hw - vw - p(12.0), lh), t.ink_muted, name);
            }
            y += held;
        }
        for ((l, s), (fx, row, fw)) in d.facts.iter().zip(cells) {
            self.cv.text(F::Body, R::new(fx, y + row * lh, lw, lh), t.ink_muted, tr(l));
            self.cv.text(F::Body, R::new(fx + lw, y + row * lh, fw - lw - p8, lh), t.ink, s);
        }
        self.cv.unclip(old);
        self.draw_scroll(3);
    }

    /// A caption with its key, then the graph. The second line is in the graph's own ink, without an area.
    /// The key shows each colour on the graph's background, which in some themes is unlike the page's.
    fn draw_plot(&mut self, r: R, d: &Plot, kind: Kind) {
        let t = self.th();
        let k1 = self.cv.scale;
        let p = move |v: f32| (v * k1).round() as i32;
        let tone = self.tone(kind);
        // Windows' own share of the CPU is a Deep detail.
        let lines = &d.lines[..if kind == Kind::Cpu && !self.deep { 1 } else { d.lines.len() }];
        let cap = p(18.0);
        let mut x = r.x + self.cv.text(F::Small, R::new(r.x, r.y, r.w, cap), t.ink, tr(d.label)) + p(14.0);
        if lines.len() > 1 {
            for (i, (name, _)) in lines.iter().enumerate() {
                let k = R::new(x, r.y + (cap - p(10.0)) / 2, p(16.0), p(10.0));
                self.cv.boxed(k, 0, t.graph_bg, t.line);
                self.cv.fill(R::new(k.x + p(2.0), k.y + p(4.0), k.w - p(4.0), p(2.0)), if i == 0 { tone } else { t.graph_ink });
                x += p(21.0);
                x += self.cv.text(F::Small, R::new(x, r.y, (r.right() - x).max(0), cap), t.ink_muted, tr(name)) + p(12.0);
            }
        }
        self.cv.text_r(F::Small, R::new(x, r.y, (r.right() - x).max(0), cap), t.ink_muted, &d.top_text);
        let g = R::new(r.x, r.y + cap, r.w, r.h - cap - p(6.0));
        let rad = self.rad(6.0);
        self.well(g, rad);
        for i in 1..4 { self.cv.fill(R::new(g.x + 1, g.y + g.h * i / 4, g.w - 2, 1), t.graph_grid); }
        for i in 1..6 { self.cv.fill(R::new(g.x + g.w * i / 6, g.y + 1, 1, g.h - 2), t.graph_grid); }
        for (i, (_, l)) in lines.iter().enumerate() { self.cv.graph(g.inset(p(1.0).max(1)), l, SLOTS, d.top, if i == 0 { tone } else { t.graph_ink }, i == 0, if i == 0 { self.glow() } else { 0.0 }); }
    }

    /// Deep mode: everything else about the chosen device.
    pub(super) fn draw_more(&mut self, r: R) {
        let t = self.th();
        let (p16, at) = (self.cv.px(16.0), self.dev_at());
        self.cv.fill(r, t.bg);
        self.cv.fill(R::new(r.x, r.y, 1, r.h), t.line);
        let Some(d) = self.devs.get(at) else { return };
        let (name, model) = (d.name.clone(), d.model.clone());
        let items = d.more.iter().map(|m| match m {
            More::Head(s) => It::Head(tr(s).to_string()),
            More::Kv(l, s) => It::Kv(tr(l), s.clone(), false),
            More::Two(a, b, c) => It::Two(a.clone(), b.clone(), c.clone()),
            More::Cores(v, slow) => It::Cores(v.clone(), slow.clone()),
        }).collect();
        self.cv.text(F::Title, R::new(r.x + p16, r.y + self.cv.px(6.0), r.w - p16 * 2, self.cv.px(22.0)), t.ink, &name);
        self.cv.text(F::Small, R::new(r.x + p16, r.y + self.cv.px(28.0), r.w - p16 * 2, self.cv.px(18.0)), t.ink_muted, &model);
        self.cv.fill(R::new(r.x, self.side.y - 1, r.w, 1), t.line);
        self.draw_items(items, None);
        self.draw_scroll(1);
    }
    /// One small column per logical processor, filled to how busy it is. Efficient ones have a colour of their own.
    pub(super) fn draw_cores(&mut self, x: i32, y: i32, w: i32, v: &[f32], slow: &[bool]) -> i32 {
        let t = self.th();
        let (gap, h, cap) = (self.cv.px(6.0), self.cv.px(32.0), self.cv.px(16.0));
        let cols = if v.len() <= 4 { 4 } else { 8 };
        let cw = (w - gap * (cols - 1)) / cols;
        let rad = self.rad(2.0);
        for (i, c) in v.iter().enumerate() {
            let b = R::new(x + i as i32 % cols * (cw + gap), y + i as i32 / cols * (h + cap + gap), cw, h);
            self.cv.boxed(b, rad, t.graph_bg, t.line);
            let f = b.inset(self.cv.px(1.0).max(1));
            let full = (f.h as f32 * c / 100.0).round() as i32;
            self.cv.fill(R::new(f.x, f.bottom() - full, f.w, full), if slow.get(i) == Some(&true) { t.gpu } else { t.cpu });
            self.cv.text(F::Small, R::new(b.x, b.bottom(), cw, cap), t.ink_muted, &i.to_string());
            self.cv.text_r(F::Small, R::new(b.x, b.bottom(), cw, cap), t.ink, &format!("{c:.0}"));
        }
        let down = (v.len() as i32 + cols - 1) / cols * (h + cap + gap);
        if !slow.contains(&true) { return down; }
        let (mut x, d) = (x, self.cv.px(10.0));
        for (c, s) in [(t.cpu, tr("Fast||processor cores")), (t.gpu, tr("Efficient||processor cores"))] {
            self.cv.fill(R::new(x, y + down + (cap - d) / 2, d, d), c);
            x += d + gap;
            x += self.cv.text(F::Small, R::new(x, y + down, w / 2, cap), t.ink_muted, s) + cap;
        }
        down + cap + gap
    }
}
