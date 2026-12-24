// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! The App history page: what each app used in the last day, week or month.
use super::*;
use crate::history::{self, hour, Past, Use};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Span { Day, #[default] Week, Month }
pub(super) const SPANS: [Span; 3] = [Span::Day, Span::Week, Span::Month];

#[derive(Default)]
pub struct History {
    pub all: Vec<Past>,
    /// Places in `all` with what each used in the chosen time, as filtered and sorted.
    shown: Vec<(usize, Use)>,
    total: Use,
    pub span: Span,
    /// When the last reading began, and whether it is still going on.
    at: Option<Instant>,
    reading: bool,
    /// Windows would not tell.
    failed: bool,
    sel: Option<String>,
    /// Whose icon has been asked for.
    asked: HashSet<String>,
    pub(super) view: R,
}

pub(super) fn time(s: f64) -> String { let s = s as u64; format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) }
/// For sentences.
fn long(s: f64) -> String {
    let m = (s / 60.0).round() as usize;
    let (hours, minutes) = (|n| count("{n} hours||for how long", n, &[]), |n| count("{n} minutes||for how long", n, &[]));
    match m { 0 => tr("less than a minute||for how long").into(), 1..=59 => minutes(m), _ if m % 60 == 0 || m >= 600 => hours((m + 30) / 60), _ => fill("{hours} and {minutes}", &[("hours", &hours(m / 60)), ("minutes", &minutes(m % 60))]) }
}
pub(super) fn bytes(b: f64) -> String { if b >= 10_000.0 * 1048576.0 { crate::perf::gb(b as u64) } else if b < 52428.0 { fill("{n} MB", &[("n", &0)]) } else { size(b as u64) } }
impl Span {
    /// Which bar an hour belongs to, counted back from now; nothing when it is too long ago.
    fn slot(self, h: i32, now: i32) -> Option<usize> {
        let (back, n) = match self { Span::Day => (now - h, 24), Span::Week => (now / 24 - h / 24, 7), Span::Month => (now / 24 - h / 24, 30) };
        (back < n).then_some(back.max(0) as usize)
    }
    fn slots(self) -> usize { match self { Span::Day => 24, Span::Week => 7, Span::Month => 30 } }
    pub(super) fn name(self) -> &'static str { match self { Span::Day => tr("Day"), Span::Week => tr("Week"), Span::Month => tr("Month") } }
    fn of(self, texts: [&'static str; 3]) -> &'static str { texts[self as usize] }
}

impl App {
    pub(super) fn load_history(&mut self, force: bool) {
        let Some(w) = &self.workers else { return };
        let h = &mut self.past;
        if h.reading || !force && h.at.is_some_and(|a| a.elapsed().as_secs() < 600) { return; }
        (h.at, h.reading) = (Some(Instant::now()), true);
        // A fuller list on screen is not swapped for the first part of a new one.
        let parts = h.all.is_empty();
        w.stream(move |send| {
            let last = std::cell::RefCell::new(None);
            let ok = history::read(&|v| if parts { send(Msg::History(v)) } else { *last.borrow_mut() = Some(v) });
            if let Some(v) = last.into_inner().filter(|_| ok) { send(Msg::History(v)); }
            send(Msg::HistoryEnd(ok));
        });
    }
    pub fn got_history(&mut self, mut v: Vec<Past>) {
        let icons: HashMap<String, Arc<Icon>> = std::mem::take(&mut self.past.all).into_iter().filter_map(|p| Some((p.id, p.icon?))).collect();
        for p in &mut v { p.icon = icons.get(&p.id).cloned(); }
        self.past.all = v;
        self.sort_history();
    }
    pub(super) fn history_end(&mut self, ok: bool) { (self.past.reading, self.past.failed) = (false, !ok); }
    pub(super) fn got_icons(&mut self, v: Vec<(String, Arc<Icon>)>) { for (id, i) in v { if let Some(p) = self.past.all.iter_mut().find(|p| p.id == id) { p.icon = Some(i); } } }
    pub(super) fn sort_history(&mut self) {
        let (want, now, span) = (self.filter.to_lowercase(), hour(now()), self.past.span);
        let (sort, desc) = self.order(Table::History);
        let mut v: Vec<(usize, Use, String)> = vec![];
        let mut total = Use::default();
        for (i, p) in self.past.all.iter().enumerate() {
            let mut u = Use::default();
            for (_, x) in p.uses.iter().filter(|x| span.slot(x.0, now).is_some()) { u.add(x); }
            if span == Span::Month { (u.cpu, u.front) = (0.0, 0.0); }
            if u == Use::default() { continue; }
            total.add(&u);
            let low = p.title.to_lowercase();
            if want.is_empty() || low.contains(&want) || p.exe.to_lowercase().contains(&want) { v.push((i, u, low)); }
        }
        v.sort_by(|a, b| {
            let o = match figure(sort, &a.1) { Some(x) => x.total_cmp(&figure(sort, &b.1).unwrap_or(0.0)), None if sort == Col::Name => a.2.cmp(&b.2), None => self.past_cell(a.0, &a.1, sort).to_lowercase().cmp(&self.past_cell(b.0, &b.1, sort).to_lowercase()) };
            (if desc { o.reverse() } else { o }).then_with(|| a.2.cmp(&b.2))
        });
        self.past.total = total;
        self.past.shown = v.into_iter().map(|v| (v.0, v.1)).collect();
    }
    pub(super) fn set_span(&mut self, s: Span) { self.past.span = s; self.scroll[6] = (0.0, 0.0, 0); self.sort_history(); }
    pub(super) fn past_at(&self) -> Option<usize> { let id = self.past.sel.as_ref()?; self.past.shown.iter().position(|s| self.past.all[s.0].id == *id) }
    pub(super) fn past_path(&self) -> Option<String> { self.past_at().map(|i| self.past.all[self.past.shown[i].0].path.clone()).filter(|p| !p.is_empty()) }
    pub(super) fn pick_past(&mut self, i: usize) {
        let Some(id) = self.past.shown.get(i).map(|s| self.past.all[s.0].id.clone()) else { return };
        if self.past.sel.as_ref() != Some(&id) { self.past.sel = Some(id); self.scroll[1] = (0.0, 0.0, 0); }
        let (y, h, v) = (i as i32 * self.cv.px(ROW), self.cv.px(ROW), self.past.view.h);
        self.scroll[6].2 = self.past.shown.len() as i32 * h + self.cv.px(8.0);
        let s = &mut self.scroll[6];
        s.1 = s.1.min(y as f32).max((y + h - v) as f32);
        if !self.smooth { s.0 = s.1; }
        self.bound();
    }
    pub(super) fn history_key(&mut self, vk: u32, ctrl: bool) {
        let (n, page) = (self.past.shown.len() as i32, (self.past.view.h / self.cv.px(ROW).max(1) - 1).max(1));
        let by = match vk { 0x31..=0x33 if ctrl => return self.set_span(SPANS[vk as usize - 0x31]), 0x26 => -1, 0x28 => 1, 0x21 => -page, 0x22 => page, 0x24 => -n, 0x23 => n, 0x1B => return self.act(Act::Wipe), _ => return };
        if n == 0 { return; }
        let to = match self.past_at() { Some(i) => (i as i32 + by).clamp(0, n - 1), None if vk == 0x23 => n - 1, None => 0 };
        self.pick_past(to as usize);
    }

    // ---- drawing ----

    fn past_cell(&self, i: usize, u: &Use, c: Col) -> String {
        let p = &self.past.all[i];
        match c {
            Col::CpuTime | Col::Front => time(figure(c, u).unwrap_or(0.0)),
            Col::Down | Col::Up => bytes(figure(c, u).unwrap_or(0.0)),
            Col::By => p.company.clone(),
            Col::Path => p.path.clone(),
            Col::Exe => p.exe.clone(),
            _ => String::new(),
        }
    }
    pub(super) fn past_texts(&self, c: Col) -> Vec<String> { self.past.shown.iter().map(|s| self.past_cell(s.0, &s.1, c)).collect() }
    /// Name, id and cells of every row, for screen readers.
    pub(super) fn past_rows(&self, c: &[Col]) -> Vec<(String, String, Vec<String>)> { self.past.shown.iter().map(|s| { let p = &self.past.all[s.0]; (if p.gone { fill("{name}, no longer here", &[("name", &p.title)]) } else { p.title.clone() }, p.id.clone(), c.iter().map(|c| self.past_cell(s.0, &s.1, *c)).collect()) }).collect() }
    #[cfg(test)]
    pub(super) fn past_total(&self) -> f64 { self.past.total.down }
    pub(super) fn history_line(&self) -> String {
        let n = self.past.shown.len();
        let s = match self.past.span {
            Span::Day => count("{n} apps in the last 24 hours, from Windows' own record of your account.", n, &[]),
            Span::Week => count("{n} apps in the last 7 days, from Windows' own record of your account.", n, &[]),
            Span::Month => count("{n} apps in the last 30 days, from Windows' own record of your account. It keeps CPU time and time in front for a week only.", n, &[]),
        };
        if self.past.reading { sentences(&[&s, tr("Reading…")]) } else { s }
    }
    /// Day, Week and Month, ending at `right`.
    pub(super) fn draw_spans(&mut self, right: i32, y: i32) -> i32 {
        let t = self.th();
        let (p10, h, rad) = (self.cv.px(if self.wide < self.cv.px(450.0) { 5.0 } else { 10.0 }), self.cv.px(30.0), self.rad(6.0));
        let mut x = right;
        for s in SPANS.into_iter().rev() {
            let name = s.name();
            let on = self.past.span == s;
            let w = self.cv.width(F::Bold, name) + p10 * 2;
            x -= w;
            let b = R::new(x, y, w, h);
            let hot = self.hit(b, Act::Span(s));
            if on { self.cv.round(b, rad, t.accent_soft); } else if hot { self.cv.round(b, rad, t.surface_raised); }
            self.cv.text_c(if on { F::Bold } else { F::Body }, b, if on || hot { t.ink } else { t.ink_muted }, name);
        }
        x
    }
    pub(super) fn draw_history(&mut self, r: R) {
        let t = self.th();
        let (p3, p8, p12, p16, head, line) = (self.cv.px(3.0), self.cv.px(8.0), self.cv.px(12.0), self.cv.px(16.0), self.cv.px(HEAD), self.cv.px(ROW));
        let v = R::new(r.x, r.y + head, r.w, r.h - head);
        self.past.view = v;
        self.scroll[6].2 = self.past.shown.len() as i32 * line + p8;
        self.bound();
        let (shown, total) = (std::mem::take(&mut self.past.shown), self.past.total);
        let cells: Vec<(usize, Vec<(Col, R, String)>)> = {
            let top = v.y - self.scroll[6].0 as i32;
            shown.iter().enumerate().map(|(i, s)| (i, s, R::new(v.x, top + i as i32 * line, v.w, line))).filter(|x| x.2.bottom() > v.y && x.2.y < v.bottom())
                .map(|(i, s, row)| (i, self.cols(Table::History, row).into_iter().map(|(c, cr)| (c, cr, self.past_cell(s.0, &s.1, c))).collect())).collect()
        };
        // Two programs may go by one name.
        let mut names: HashMap<String, u32> = HashMap::new();
        for s in &shown { *names.entry(self.past.all[s.0].title.clone()).or_default() += 1; }
        let mut want = vec![];
        let old = self.cv.clip(v);
        for (i, cells) in cells {
            let (at, u) = shown[i];
            let Past { id, title, icon, gone, service, path, exe, .. } = { let p = &self.past.all[at]; Past { uses: vec![], id: p.id.clone(), title: p.title.clone(), company: String::new(), path: p.path.clone(), exe: p.exe.clone(), icon: p.icon.clone(), ..*p } };
            if icon.is_none() && !path.is_empty() && !self.past.asked.contains(&id) { want.push((id.clone(), path)); }
            let row = R::new(v.x, v.y + i as i32 * line - self.scroll[6].0 as i32, v.w, line);
            let on = self.past.sel.as_ref() == Some(&id);
            let hot = self.hit(row.and(v), Act::Past(i));
            self.cv.fill(row, if on { t.accent_soft } else if hot { t.surface_raised } else { t.surface });
            let side = self.beside(Table::History, row);
            for (c, cr, text) in cells {
                let cell = R::new(cr.x + p8, cr.y, cr.w - p8 * 2, cr.h);
                if c == Col::Name {
                    let (s, x) = (self.icon_px(), cr.x + p16);
                    self.draw_tile(icon.clone(), &title, x, cr.y + (cr.h - s) / 2, s);
                    let x = x + s + p8;
                    let w = self.cv.text(F::Body, R::new(x, cr.y, cr.right() - x - p8, cr.h), if gone { t.ink_muted } else { t.ink }, &title);
                    let note = if gone { tr("No longer here") } else if service { tr("Service") } else if self.deep || names[&title] > 1 { &exe } else { "" };
                    let rest = cr.right() - x - w - p12 - p8;
                    if rest >= self.cv.width(F::Small, note) { self.cv.text(F::Small, R::new(x + w + p12, cr.y, rest, cr.h), t.ink_muted, note); }
                    continue;
                }
                let old = self.cv.clip(side);
                match figure(c, &u) {
                    Some(n) => {
                        // Heat goes by its part of everything used.
                        let all = figure(c, &total).unwrap_or(0.0);
                        let level = if all > 0.0 { heat(n * 100.0 / all, [1.0, 5.0, 15.0, 40.0]) } else { 0 };
                        if level > 0 { self.cv.fill(cr, [t.heat_1, t.heat_2, t.heat_3, t.heat_4][level - 1]); }
                        self.cv.text_r(F::Num, cell, if level == 4 { t.on_heat } else if text.starts_with("0 ") || text == "0:00:00" { t.ink_faint } else { t.ink }, &text);
                    }
                    None => { self.cv.text(F::Body, cell, t.ink_muted, &text); }
                }
                self.cv.unclip(old);
            }
            if on { self.cv.fill(R::new(row.x, row.y, p3, row.h), t.accent); }
        }
        if shown.is_empty() {
            let s = if self.past.reading || self.past.at.is_none() && self.workers.is_some() { tr("Reading Windows' record…").into() } else if self.past.failed { tr("Windows did not share its record of app use.").into() } else if !self.filter.is_empty() { fill("No app matches “{filter}”. Esc clears the filter.", &[("filter", &self.filter)]) } else { tr(self.past.span.of([key("Windows has nothing on record for the last 24 hours."), key("Windows has nothing on record for the last 7 days."), key("Windows has nothing on record for the last 30 days.")])).into() };
            self.draw_empty(v, s);
        }
        self.cv.unclip(old);
        self.past.shown = shown;
        if let (Some(w), false) = (&self.workers, want.is_empty()) {
            let px = self.icon_px();
            self.past.asked.extend(want.iter().map(|w| w.0.clone()));
            w.later(move || Msg::HistoryIcons(want.into_iter().filter_map(|(id, p)| Some((id, Arc::new(file_icon(&p, px)?)))).collect()));
        }
        self.draw_head(Table::History, R::new(r.x, r.y, r.w, head), |c| match c { Col::CpuTime | Col::Front => time(figure(c, &total).unwrap_or(0.0)), _ => figure(c, &total).map_or(String::new(), bytes) });
        self.draw_scroll(6);
        self.draw_slide(Table::History, v);
    }
    /// Deep mode: the chosen app, hour by hour or day by day.
    pub(super) fn draw_past(&mut self, r: R) {
        let t = self.th();
        let k1 = self.cv.scale;
        let p = move |v: f32| (v * k1).round() as i32;
        let p16 = p(16.0);
        self.cv.fill(r, t.bg);
        self.cv.fill(R::new(r.x, r.y, 1, r.h), t.line);
        let Some((a, u)) = self.past_at().map(|i| self.past.shown[i]).map(|s| (self.past.all[s.0].clone(), s.1)) else { return self.draw_hint(r, tr("Pick an app on the left"), tr("to see when it was used, and how much.||goes on from Pick an app on the left, or is a sentence of its own")) };
        let (tile, rad, s) = (p(32.0), self.rad(8.0), self.icon_px());
        self.cv.boxed(R::new(r.x + p16, r.y + p(10.0), tile, tile), rad, t.surface_raised, t.line);
        self.draw_tile(a.icon.clone(), &a.title, r.x + p16 + (tile - s) / 2, r.y + p(10.0) + (tile - s) / 2, s);
        let x = r.x + p16 + tile + p(12.0);
        self.cv.text(F::Title, R::new(x, r.y + p(6.0), r.right() - x - p16, p(22.0)), t.ink, &a.title);
        self.cv.text(F::Small, R::new(x, r.y + p(28.0), r.right() - x - p16, p(18.0)), t.ink_muted, if a.service { tr("Windows service") } else { &a.exe });
        self.cv.fill(R::new(r.x, self.side.y - 1, r.w, 1), t.line);
        let (span, now) = (self.past.span, hour(now()));
        let mut bars = vec![Use::default(); span.slots()];
        for (h, x) in &a.uses { if let Some(i) = span.slot(*h, now) { let n = bars.len(); bars[n - 1 - i].add(x); } }
        let mut v = vec![];
        if a.gone { v.push(It::Say(None, tr("It is no longer on this PC, or has moved.").into())); }
        if !a.service && span != Span::Month { v.push(It::Say(None, if u.front >= 1.0 { fill(if span == Span::Day { key("In front of you for {time} in the last 24 hours.") } else { key("In front of you for {time} in the last 7 days.") }, &[("time", &long(u.front))]) } else if span == Span::Day { tr("Not in front of you in the last 24 hours.").into() } else { tr("Not in front of you in the last 7 days.").into() })); }
        let most = if span == Span::Day { key("{total} in all, at most {most} in one hour") } else { key("{total} in all, at most {most} in one day") };
        for (name, c, tone) in [(tr("In front"), Col::Front, t.accent), (tr("CPU time"), Col::CpuTime, t.cpu), (tr("Network"), Col::Down, t.net)] {
            let n: Vec<f32> = bars.iter().map(|b| match c { Col::Down => b.down + b.up, _ => figure(c, b).unwrap_or(0.0) } as f32).collect();
            if self.unknown(Table::History, c) { continue; }
            let (sum, top) = (n.iter().sum::<f32>() as f64, n.iter().copied().fold(0.0, f32::max) as f64);
            let say = |n: f64| if matches!(c, Col::Front | Col::CpuTime) { time(n) } else { bytes(n) };
            if sum < if matches!(c, Col::Front | Col::CpuTime) { 1.0 } else { 52428.0 } { continue; }
            v.push(It::Head(name.into()));
            v.push(It::Bars(n, tone, match span { Span::Day => key("24 hours ago"), Span::Week => key("6 days ago"), Span::Month => key("29 days ago") }, fill(most, &[("total", &say(sum)), ("most", &say(top))])));
        }
        let file = [(tr("Made by"), &a.company, false), (tr("Location"), &a.path, true)];
        if file.iter().any(|f| !f.1.is_empty()) { v.push(It::Head(tr("File").into())); }
        for (l, s, code) in file { if !s.is_empty() { v.push(It::Kv(l, s.clone(), code)); } }
        self.draw_items(v, None);
        self.draw_scroll(1);
    }
    /// One bar for each hour or day, the newest at the right. Returns the height it took.
    pub(super) fn draw_bars(&mut self, x: i32, y: i32, w: i32, n: &[f32], tone: u32, from: &'static str, sum: &str) -> i32 {
        let t = self.th();
        let k1 = self.cv.scale;
        let p = move |v: f32| (v * k1).round() as i32;
        let (g, rad) = (R::new(x, y + p(20.0), w, p(52.0)), self.rad(6.0));
        self.cv.text(F::Small, R::new(x, y, w, p(16.0)), t.ink_muted, sum);
        self.well(g, rad);
        let (top, i, gap) = (n.iter().copied().fold(0.0, f32::max).max(1e-9), g.inset(p(4.0)), p(if n.len() > 7 { 2.0 } else { 6.0 }));
        for (k, b) in n.iter().enumerate() {
            let (a, z) = (i.x + i.w * k as i32 / n.len() as i32, i.x + i.w * (k as i32 + 1) / n.len() as i32);
            let h = if *b > 0.0 { ((b / top * i.h as f32) as i32).max(p(2.0)) } else { 0 };
            self.cv.fill(R::new(a + gap / 2, i.bottom() - h, (z - a - gap).max(1), h), tone);
        }
        self.cv.text(F::Small, R::new(x, g.bottom() + p(2.0), w, p(16.0)), t.ink_muted, tr(from));
        self.cv.text_r(F::Small, R::new(x, g.bottom() + p(2.0), w, p(16.0)), t.ink_muted, if from == "24 hours ago" { tr("now||the end of a graph") } else { tr("today||the end of a graph") });
        g.bottom() + p(22.0) - y
    }
}
fn figure(c: Col, u: &Use) -> Option<f64> { Some(match c { Col::CpuTime => u.cpu, Col::Front => u.front, Col::Down => u.down, Col::Up => u.up, _ => return None }) }
