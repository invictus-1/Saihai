// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! The Services page: every Windows service, whether it runs, and starting, stopping or restarting one.
use super::*;
use crate::{replace, services::{self, Svc}};

#[derive(Default)]
pub struct Svcs {
    pub all: Vec<Svc>,
    /// Places in `all`, as filtered and sorted.
    shown: Vec<usize>,
    loaded: bool,
    asking: bool,
    sel: Option<String>,
    /// The service being changed, and what is being done to it.
    busy: Option<(String, &'static str)>,
    pub(super) view: R,
}

impl Svcs { /** As the page shows them. */ pub(super) fn list(&self) -> impl Iterator<Item = &Svc> { self.shown.iter().map(|i| &self.all[*i]) } }

impl App {
    pub(super) fn load_services(&mut self) {
        let Some(w) = &self.workers else { return };
        if std::mem::replace(&mut self.svcs.asking, true) { return; }
        let old = self.svcs.all.clone();
        w.later(move || Msg::Services(services::list(&old, old.is_empty())));
    }
    pub fn got_services(&mut self, v: Vec<Svc>) {
        (self.svcs.asking, self.svcs.loaded) = (false, true);
        if self.svcs.sel.as_ref().is_some_and(|n| !v.iter().any(|s| s.name == *n)) { self.svcs.sel = None; }
        self.svcs.all = v;
        self.sort_services();
        if !self.all_known() { self.load_services(); }
    }
    /// Until then, nothing can say what else a stop would take with it.
    fn all_known(&self) -> bool { self.svcs.all.iter().all(|s| s.known) }
    pub(super) fn sort_services(&mut self) {
        let want = self.filter.to_lowercase();
        let g = self.grid(Table::Services);
        let (sort, desc) = (g.sort, g.desc);
        let mut v: Vec<(usize, (u32, String), String)> = self.svcs.all.iter().enumerate()
            .filter(|(_, s)| want.is_empty() || s.title.to_lowercase().contains(&want) || s.name.to_lowercase().contains(&want) || s.pid != 0 && s.pid.to_string() == want)
            .map(|(i, s)| (i, if sort == Col::Pid { (s.pid, String::new()) } else { (0, self.svc_cell(s, sort).to_lowercase()) }, s.title.to_lowercase())).collect();
        v.sort_by(|a, b| if desc { b.1.cmp(&a.1) } else { a.1.cmp(&b.1) }.then_with(|| a.2.cmp(&b.2)));
        self.svcs.shown = v.into_iter().map(|v| v.0).collect();
    }
    pub(super) fn svc_at(&self) -> Option<usize> { let n = self.svcs.sel.as_ref()?; self.svcs.shown.iter().position(|i| self.svcs.all[*i].name == *n) }
    pub(super) fn svc(&self) -> Option<&Svc> { self.svc_at().map(|i| &self.svcs.all[self.svcs.shown[i]]) }
    /// The first service that lives in a process.
    pub(super) fn svcs_of(&self, pid: u32) -> Option<&str> {
        if let Some(s) = self.svcs.all.iter().find(|s| s.pid == pid && pid != 0) { return Some(&s.title); }
        self.names.iter().find(|n| n.0.0 == pid).and_then(|n| n.1.services.first()).map(|s| s.as_str())
    }
    /// Shows the services in the chosen process.
    pub(super) fn go_services(&mut self) {
        let Some(pid) = self.sel.map(|k| k.0) else { return };
        self.go_page(Page::Services);
        (self.filter, self.svcs.sel) = (pid.to_string(), None);
        self.sort_services();
    }
    pub(super) fn pick_service(&mut self, i: usize) {
        let Some(s) = self.svcs.shown.get(i).map(|i| self.svcs.all[*i].name.clone()) else { return };
        if self.svcs.sel.as_ref() != Some(&s) { self.svcs.sel = Some(s); self.scroll[1] = (0.0, 0.0, 0); }
        let (y, h, v) = (i as i32 * self.cv.px(ROW), self.cv.px(ROW), self.svcs.view.h);
        self.scroll[5].2 = self.svcs.shown.len() as i32 * h + self.cv.px(8.0);
        let s = &mut self.scroll[5];
        s.1 = s.1.min(y as f32).max((y + h - v) as f32);
        if !self.smooth { s.0 = s.1; }
        self.bound();
    }
    pub(super) fn services_key(&mut self, vk: u32) {
        let (n, page) = (self.svcs.shown.len() as i32, (self.svcs.view.h / self.cv.px(ROW).max(1) - 1).max(1));
        let by = match vk { 0x26 => -1, 0x28 => 1, 0x21 => -page, 0x22 => page, 0x24 => -n, 0x23 => n, 0x1B => return self.act(Act::Wipe), _ => return };
        if n == 0 { return; }
        let to = match self.svc_at() { Some(i) => (i as i32 + by).clamp(0, n - 1), None if vk == 0x23 => n - 1, None => 0 };
        self.pick_service(to as usize);
    }

    // ---- changing one ----

    pub(super) fn can_serve(&self, what: Do) -> bool {
        let Some(s) = self.svc() else { return false };
        self.svcs.busy.is_none() && self.all_known() && match what { Do::Start => !s.running() && s.starts != services::DISABLED, _ => s.running() && s.stoppable }
    }
    /// Stopping always asks, and says what else stops with it.
    pub(super) fn serve(&mut self, what: Do) {
        if !self.can_serve(what) { return; }
        let Some(s) = self.svc().cloned() else { return };
        if what == Do::Start { return self.served(s.name, what); }
        let also: Vec<&str> = services::needing(&self.svcs.all, &s.name).iter().map(|s| s.title.as_str()).collect();
        let stop = what == Do::Stop;
        let (verb, title, then, more) = if stop { (tr("Stop||a service"), key("Stop {name}?||a service"), tr("Whatever relies on it stops working until it is started again."), key("Also stopped, because they need it: {services}.")) } else { (tr("Restart"), key("Restart {name}?||a service"), tr("Whatever relies on it is interrupted for a moment."), key("Also restarted, because they need it: {services}.")) };
        let body = if also.is_empty() { then.to_string() } else { sentences(&[then, &fill(more, &[("services", &also.join(tr(", ||between things in a list")))])]) };
        self.confirm = Some(Confirm { title: fill(title, &[("name", &s.title)]), body, yes: false, verb, what: What::Serve(s.name, what) });
    }
    pub(super) fn served(&mut self, name: String, what: Do) {
        let Some(w) = &self.workers else { return };
        self.svcs.busy = Some((name.clone(), match what { Do::Start => key("Starting"), Do::Stop => key("Stopping"), Do::Restart => key("Restarting") }));
        if replace::elevated() { w.later(move || Msg::Served(services::explain(Some(services::run(&name, what))))); } else { w.later(move || Msg::Served(services::explain(replace::as_admin(&services::args(&name, what), true)))); }
    }
    pub(super) fn done_serving(&mut self, why: &'static str) {
        self.svcs.busy = None;
        if !why.is_empty() { self.say(tr(why).into()); }
        self.load_services();
    }

    // ---- drawing ----

    pub(super) fn svc_cell(&self, s: &Svc, c: Col) -> String {
        match c {
            Col::Name => s.title.clone(),
            Col::Exe => s.name.clone(),
            Col::Pid => if s.pid == 0 { String::new() } else { s.pid.to_string() },
            Col::Status => tr(match &self.svcs.busy { Some((n, doing)) if *n == s.name => doing, _ => s.status() }).into(),
            Col::Starts => tr(s.starts).into(),
            Col::Group => s.group.clone(),
            Col::User => s.user.clone(),
            Col::About => s.about.clone(),
            _ => String::new(),
        }
    }
    pub(super) fn services_line(&self) -> String { words::list(&[count("{n} services", self.svcs.all.len(), &[]), count("{n} running||services", self.svcs.all.iter().filter(|s| s.running()).count(), &[])]) }
    pub(super) fn draw_services(&mut self, r: R) {
        let t = self.th();
        let (p3, p8, p16, head, line) = (self.cv.px(3.0), self.cv.px(8.0), self.cv.px(16.0), self.cv.px(HEAD), self.cv.px(ROW));
        let v = R::new(r.x, r.y + head, r.w, r.h - head);
        self.svcs.view = v;
        self.scroll[5].2 = self.svcs.shown.len() as i32 * line + p8;
        self.bound();
        let (all, shown) = (std::mem::take(&mut self.svcs.all), std::mem::take(&mut self.svcs.shown));
        let old = self.cv.clip(v);
        for (i, s) in shown.iter().map(|i| &all[*i]).enumerate() {
            let row = R::new(v.x, v.y + i as i32 * line - self.scroll[5].0 as i32, v.w, line);
            if row.bottom() <= v.y || row.y >= v.bottom() { continue; }
            let on = self.svcs.sel.as_ref() == Some(&s.name);
            let hot = self.hit(row.and(v), Act::Svc(i));
            let back = if on { t.accent_soft } else if hot { t.surface_raised } else { t.surface };
            self.cv.fill(row, back);
            let side = self.beside(Table::Services, row);
            for (c, cr) in self.cols(Table::Services, row) {
                let tr = R::new(cr.x + p8, cr.y, cr.w - p8 * 2, cr.h);
                let text = self.svc_cell(s, c);
                if c == Col::Name { self.cv.text(F::Body, R::new(cr.x + p16, cr.y, cr.w - p16 - p8, cr.h), if s.running() { t.ink } else { t.ink_muted }, &text); continue; }
                let old = self.cv.clip(side);
                if c == Col::Pid { self.cv.text_r(F::Num, tr, t.ink_muted, &text); } else { self.cv.text(F::Body, tr, if c == Col::Status && s.running() { t.ink } else { t.ink_muted }, &text); }
                self.cv.unclip(old);
            }
            if on { self.cv.fill(R::new(row.x, row.y, p3, row.h), t.accent); }
        }
        if shown.is_empty() {
            let s = if !self.svcs.loaded { tr("Looking…").into() } else { fill("No service matches “{filter}”. Esc clears the filter.", &[("filter", &self.filter)]) };
            self.draw_empty(v, s);
        }
        self.cv.unclip(old);
        (self.svcs.all, self.svcs.shown) = (all, shown);
        self.draw_head(Table::Services, R::new(r.x, r.y, r.w, head), |_| String::new());
        self.draw_scroll(5);
        self.draw_slide(Table::Services, v);
    }
    /// Deep mode: what the chosen service is for, and what it hangs together with.
    pub(super) fn draw_served(&mut self, r: R) {
        let t = self.th();
        let p16 = self.cv.px(16.0);
        self.cv.fill(r, t.bg);
        self.cv.fill(R::new(r.x, r.y, 1, r.h), t.line);
        let Some(s) = self.svc().cloned() else { return self.draw_hint(r, tr("Pick a service on the left"), tr("to see what it does, what it needs and what needs it.||goes on from Pick a service on the left, or is a sentence of its own")) };
        self.cv.text(F::Title, R::new(r.x + p16, r.y + self.cv.px(6.0), r.w - p16 * 2, self.cv.px(22.0)), t.ink, &s.title);
        self.cv.text(F::Small, R::new(r.x + p16, r.y + self.cv.px(28.0), r.w - p16 * 2, self.cv.px(18.0)), t.ink_muted, &s.name);
        self.cv.fill(R::new(r.x, self.side.y - 1, r.w, 1), t.line);
        let mut v = vec![It::Say(None, match (s.running(), s.pid) {
            (true, 0) => fill("{status}.||of a service", &[("status", &tr(s.status()))]),
            (true, pid) => match self.svcs.all.iter().filter(|o| o.pid == pid).count() - 1 { 0 => fill("{status} in process {pid}, on its own.||status: like Running", &[("status", &tr(s.status())), ("pid", &pid)]), n => count("{status} in process {pid}, together with {n} other services.||status: like Running", n, &[("status", &tr(s.status())), ("pid", &pid)]) },
            _ => tr("Not running.").into(),
        })];
        v.push(It::Say(None, tr(match s.starts {
            "Automatic" => key("Starts with Windows."), "Automatic, delayed" => key("Starts a little after Windows, to keep out of the way."), "When needed" => key("Windows starts it when something calls for it."), "Manual" => key("Starts when a program or person starts it."),
            services::DISABLED => key("Disabled, so nothing can start it."), "With Windows" => key("Windows starts it before anything else."), _ => key("Windows does not say when it starts."),
        }).into()));
        if s.running() && !s.stoppable { v.push(It::Say(None, tr("Windows does not let anyone stop it.").into())); }
        if !s.about.is_empty() { v.push(It::Head(tr("What it does").into())); v.push(It::Note(s.about.clone())); }
        let title = |n: &String| self.svcs.all.iter().find(|s| s.name.eq_ignore_ascii_case(n)).map_or(n.clone(), |s| s.title.clone());
        if !s.needs.is_empty() { v.push(It::Head(tr("It needs||other services").into())); v.extend(s.needs.iter().map(|n| It::Say(None, title(n)))); }
        let above = services::needing(&self.svcs.all, &s.name);
        if !above.is_empty() { v.push(It::Head(fill("Running and needing it ({n})", &[("n", &above.len())]))); v.extend(above.iter().map(|s| It::Say(None, s.title.clone()))); }
        v.push(It::Head(tr("Program").into()));
        for (l, s, code) in [(tr("Location"), &s.path, true), (tr("Runs as"), &s.user, false), (tr("Group"), &s.group, false)] { if !s.is_empty() { v.push(It::Kv(l, s.clone(), code)); } }
        self.draw_items(v, None);
        self.draw_scroll(1);
    }
}
