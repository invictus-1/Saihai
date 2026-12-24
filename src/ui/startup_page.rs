// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! The Startup apps page: what starts when you sign in, what it costs, and a switch for each.
use super::*;
use crate::{replace, startup::{self, Entry, Impact, Place}};

pub(super) const LINE: f32 = 32.0;
type Id = (Place, String);

pub struct Starts {
    pub list: Vec<Entry>,
    /// Whether Windows' record of the last sign-in could be read.
    pub known: bool,
    loaded: bool,
    /// Sort the next list that arrives. Otherwise rows stay where they are, so a switch never moves from under the pointer.
    fresh: bool,
    sel: Option<Id>,
    pub(super) view: R,
    busy: bool,
    pub signed: Option<(Id, Signed)>,
}
impl Default for Starts {
    fn default() -> Starts { Starts { list: vec![], known: false, loaded: false, fresh: true, sel: None, view: R::default(), busy: false, signed: None } }
}
impl Starts { pub(super) fn blind(&self) -> bool { self.loaded && !self.known } }
fn id(e: &Entry) -> Id { (e.place, e.name.clone()) }

impl App {
    pub(super) fn open_startup(&mut self) { self.starts.fresh = true; self.load_startup(); self.look_startup(); }
    pub(super) fn load_startup(&self) {
        let px = self.icon_px();
        if let Some(w) = &self.workers { w.later(move || { let (v, known) = startup::list(px); Msg::Startup(v, known) }); }
    }
    pub fn got_startup(&mut self, mut v: Vec<Entry>, known: bool) {
        let old = std::mem::take(&mut self.starts.list);
        if !self.starts.fresh { v.sort_by_key(|e| old.iter().position(|o| o.same(e)).unwrap_or(usize::MAX)); }
        let s = &mut self.starts;
        (s.list, s.known, s.loaded) = (v, known, true);
        if s.sel.as_ref().is_some_and(|i| !s.list.iter().any(|e| id(e) == *i)) { s.sel = None; }
        if std::mem::take(&mut s.fresh) { self.sort_startup(); }
    }
    pub(super) fn sort_startup(&mut self) {
        let now: Vec<u64> = self.running().into_iter().map(|r| r.map_or(0, |r| r.1)).collect();
        let mut v: Vec<(Entry, u64)> = std::mem::take(&mut self.starts.list).into_iter().zip(now).collect();
        let (sort, desc) = (self.grid(Table::Startup).sort, self.grid(Table::Startup).desc);
        v.sort_by(|(a, x), (b, y)| {
            let o = match sort {
                Col::By => a.file.company.to_lowercase().cmp(&b.file.company.to_lowercase()),
                Col::Now => x.cmp(y),
                Col::Impact => a.impact.cmp(&b.impact),
                Col::On => a.on.cmp(&b.on),
                _ => std::cmp::Ordering::Equal,
            };
            let name = a.title.to_lowercase().cmp(&b.title.to_lowercase());
            if sort == Col::Name && desc { name.reverse() } else { (if desc { o.reverse() } else { o }).then(name) }
        });
        self.starts.list = v.into_iter().map(|e| e.0).collect();
    }
    /// For each entry, how many processes it has now and their memory, with everything they started.
    /// Nothing for programs that only run something else, as they may be running for another reason.
    pub(super) fn running(&self) -> Vec<Option<(usize, u64)>> { self.processes().iter().map(|s| s.as_ref().map(|s| (s.len(), self.memory(s)))).collect() }
    fn memory(&self, s: &HashSet<Key>) -> u64 { s.iter().filter_map(|k| self.sys.procs.get(k)).map(|p| p.mem).sum() }
    fn processes(&self) -> Vec<Option<HashSet<Key>>> {
        let mut by: HashMap<&str, Vec<Key>> = HashMap::new();
        for (k, n) in &self.names { if !n.path.is_empty() { by.entry(&n.path).or_default().push(*k); } }
        self.starts.list.iter().map(|e| {
            if startup::host(&e.path) || e.path.is_empty() { return None; }
            Some(by.get(e.path.to_lowercase().as_str()).into_iter().flatten().filter(|k| self.sys.procs.contains_key(k)).flat_map(|k| self.tree.all(*k)).collect())
        }).collect()
    }

    pub(super) fn start_path(&self) -> Option<String> { self.start_at().map(|i| &self.starts.list[i]).filter(|e| !e.gone && !e.path.is_empty()).map(|e| e.path.clone()) }
    /// The chosen entry's place in the list. None while the filter hides it, so nothing out of sight is turned on or off.
    pub(super) fn start_at(&self) -> Option<usize> { let s = self.starts.sel.as_ref()?; self.starts.list.iter().position(|e| id(e) == *s && self.start_fits(e)) }
    /// Whether the filter finds it, by its name, who made it or its file.
    fn start_fits(&self, e: &Entry) -> bool { let want = self.filter.to_lowercase(); want.is_empty() || [&e.title, &e.file.company, &e.path].iter().any(|s| s.to_lowercase().contains(&want)) }
    /// Places in the list, as filtered.
    pub(super) fn starts_shown(&self) -> Vec<usize> { (0..self.starts.list.len()).filter(|i| self.start_fits(&self.starts.list[*i])).collect() }
    pub(super) fn pick_startup(&mut self, i: usize) {
        let Some(e) = self.starts.list.get(i) else { return };
        let new = Some(id(e));
        if self.starts.sel != new { self.starts.sel = new; self.scroll[1] = (0.0, 0.0, 0); self.look_startup(); }
        let Some(at) = self.starts_shown().iter().position(|s| *s == i) else { return };
        let (y, h, v) = (at as i32 * self.cv.px(LINE), self.cv.px(LINE), self.starts.view.h);
        let s = &mut self.scroll[4];
        s.1 = s.1.min(y as f32).max((y + h - v) as f32);
        if !self.smooth { s.0 = s.1; }
        self.bound();
    }
    /// Deep mode: checks the chosen entry's signature.
    pub(super) fn look_startup(&mut self) {
        let Some(e) = self.start_at().filter(|_| self.deep).map(|i| &self.starts.list[i]) else { return };
        let (id, path) = (id(e), e.path.clone());
        if self.starts.signed.as_ref().is_some_and(|s| s.0 == id) { return; }
        if let Some(w) = &self.workers { w.later(move || { let s = crate::sign::check(&path); Msg::StartSigned(id, s) }); }
    }
    pub(super) fn startup_key(&mut self, vk: u32) {
        let (n, page) = (self.starts_shown().len() as i32, (self.starts.view.h / self.cv.px(LINE).max(1) - 1).max(1));
        let by = match vk { 0x26 => -1, 0x28 => 1, 0x21 => -page, 0x22 => page, 0x24 => -n, 0x23 => n, 0x1B => return self.act(Act::Wipe),
            0x0D => return self.turn_startup(None),
            // While there is something to look for, it belongs to that.
            0x20 if self.filter.is_empty() => return self.turn_startup(None), _ => return };
        if n == 0 { return; }
        let shown = self.starts_shown();
        let to = match self.start_at().and_then(|i| shown.iter().position(|s| *s == i)) { Some(i) => (i as i32 + by).clamp(0, n - 1), None if vk == 0x23 => n - 1, None => 0 };
        self.pick_startup(shown[to as usize]);
    }
    /// Turns the given entry, or the chosen one, on or off.
    pub(super) fn turn_startup(&mut self, i: Option<usize>) {
        if let Some(i) = i { self.pick_startup(i); }
        let Some(i) = self.start_at() else { return };
        if self.starts.busy { return; }
        let e = self.starts.list[i].clone();
        if e.locked { return self.say(tr("Your organisation decides this one.").into()); }
        let on = !e.on;
        let Some(w) = &self.workers else { self.starts.list[i].on = on; return };
        self.starts.busy = true;
        match startup::args(&e, on).filter(|_| !replace::elevated()) {
            Some(a) => w.later(move || Msg::Turned(match replace::as_admin(&a, true) { Some(0) => "", None => key("Nothing changed: Windows did not get an administrator's OK."), _ => key("Nothing changed: Windows or an antivirus refused it.") })),
            None => w.later(move || Msg::Turned(if startup::set(e.place, &e.name, on) { "" } else { key("Nothing changed: Windows or an antivirus refused it.") })),
        }
    }
    pub(super) fn turned(&mut self, why: &'static str) {
        self.starts.busy = false;
        if !why.is_empty() { self.say(tr(why).into()); }
        self.load_startup();
    }
    /// The command bar's button: its label, or nothing when there is nothing to turn.
    pub(super) fn turn_label(&self) -> Option<bool> { self.start_at().map(|i| &self.starts.list[i]).filter(|e| !e.locked).map(|e| e.on) }

    // ---- drawing ----

    pub(super) fn draw_startup(&mut self, r: R) {
        let t = self.th();
        let k1 = self.cv.scale;
        let p = move |v: f32| (v * k1).round() as i32;
        let (p3, p8, p12, p16, head, line) = (p(3.0), p(8.0), p(12.0), p(16.0), p(HEAD), p(LINE));
        let v = R::new(r.x, r.y + head, r.w, r.h - head);
        self.starts.view = v;
        let shown = self.starts_shown();
        self.scroll[4].2 = shown.len() as i32 * line + p8;
        self.bound();
        let all = self.processes();
        let now: Vec<_> = all.iter().map(|s| s.as_ref().map(|s| (s.len(), self.memory(s)))).collect();
        let total = self.memory(&all.into_iter().enumerate().filter(|x| shown.contains(&x.0)).filter_map(|x| x.1).flatten().collect()); // each process once
        let list = std::mem::take(&mut self.starts.list);
        let sel = self.starts.sel.clone();
        let old = self.cv.clip(v);
        for (at, &i) in shown.iter().enumerate() {
            let e = &list[i];
            let row = R::new(v.x, v.y + at as i32 * line - self.scroll[4].0 as i32, v.w, line);
            if row.bottom() <= v.y || row.y >= v.bottom() { continue; }
            let on = sel.as_ref().is_some_and(|s| s.0 == e.place && s.1 == e.name);
            let hot = self.hit(row.and(v), Act::Start(i));
            if on || hot { self.cv.fill(row, if on { t.accent_soft } else { t.surface_raised }); }
            let side = self.beside(Table::Startup, row);
            for (c, cr) in self.cols(Table::Startup, row) {
                let old = self.cv.clip(if c == Col::Name { row } else { side });
                let cell = R::new(cr.x + p8, cr.y, cr.w - p8 * 2, cr.h);
                match c {
                    Col::Name => {
                        let (s, x) = (self.icon_px(), cr.x + p16);
                        self.draw_tile(e.icon.clone(), &e.title, x, cr.y + (cr.h - s) / 2, s);
                        let x = x + s + p(10.0);
                        let w = self.cv.text(F::Body, R::new(x, cr.y, cr.right() - x - p8, cr.h), if e.on { t.ink } else { t.ink_muted }, &e.title);
                        if e.gone { self.cv.text(F::Small, R::new(x + w + p12, cr.y, (cr.right() - x - w - p12 - p8).max(0), cr.h), t.warn, tr("File is gone")); }
                    }
                    Col::By => { self.cv.text(F::Body, cell, t.ink_muted, &e.file.company); }
                    Col::Now => match now.get(i).copied().flatten() {
                        Some((n, m)) if n > 0 => {
                            let level = heat(m as f64 / 1048576.0, [100.0, 500.0, 2000.0, 8000.0]);
                            if level > 0 { self.cv.fill(cr, [t.heat_1, t.heat_2, t.heat_3, t.heat_4][level - 1]); }
                            self.cv.text_r(F::Num, cell, if level == 4 { t.on_heat } else { t.ink }, &size(m));
                        }
                        Some(_) => { self.cv.text_r(F::Body, cell, t.ink_muted, tr("No")); }
                        None => { self.cv.text_r(F::Body, cell, t.ink_muted, "–"); }
                    },
                    Col::Impact => {
                        let (s, ink) = match e.impact { Some(Impact::High) => (tr("High||impact"), t.danger), Some(Impact::Medium) => (tr("Medium||impact"), t.ink), Some(Impact::Low) => (tr("Low||impact"), t.ink_muted), None if self.starts.known => (tr("Not measured"), t.ink_muted), None => ("–", t.ink_muted) };
                        self.cv.text(F::Body, R::new(cell.x + p8, cell.y, cell.w, cell.h), ink, s);
                    }
                    Col::On => {
                        let (sw, sh) = (p(34.0), p(18.0));
                        let s = R::new(cr.right() - p8 - sw, cr.y + (cr.h - sh) / 2, sw, sh);
                        if !e.locked { self.hit(cr.and(v).and(side), Act::StartTurn(Some(i))); self.draw_switch(s, e.on); }
                        self.cv.text_r(F::Body, R::new(cr.x, cr.y, if e.locked { cr.w - p8 } else { s.x - cr.x - p8 }, cr.h), if e.on { t.ink } else { t.ink_muted }, if e.on { tr("On") } else { tr("Off") });
                    }
                    _ => {}
                }
                self.cv.unclip(old);
            }
            if on { self.cv.fill(R::new(row.x, row.y, p3, row.h), t.accent); }
        }
        if shown.is_empty() {
            let s = if !self.starts.loaded { tr("Looking…").into() } else if list.is_empty() { tr("Nothing starts by itself when you sign in.").into() } else { fill("No startup app matches “{filter}”. Esc clears the filter.", &[("filter", &self.filter)]) };
            self.draw_empty(v, s);
        }
        self.cv.unclip(old);
        // The header, with what everything together costs now.
        let on = shown.iter().filter(|i| list[**i].on).count();
        self.draw_head(Table::Startup, R::new(r.x, r.y, r.w, head), |c| match c { Col::Now => size(total), Col::On => fill("{n} on||how many startup apps are turned on", &[("n", &on)]), _ => String::new() });
        self.starts.list = list;
        self.draw_scroll(4);
        self.draw_slide(Table::Startup, v);
    }

    /// Deep mode: everything about the chosen entry, in sentences first.
    pub(super) fn draw_started(&mut self, r: R) {
        let t = self.th();
        let k1 = self.cv.scale;
        let p = move |v: f32| (v * k1).round() as i32;
        let p16 = p(16.0);
        self.cv.fill(r, t.bg);
        self.cv.fill(R::new(r.x, r.y, 1, r.h), t.line);
        let Some(i) = self.start_at() else { return self.draw_hint(r, tr("Pick an app on the left"), tr("to see what it starts, who made it and where it is set.||goes on from Pick an app on the left, or is a sentence of its own")) };
        let e = self.starts.list[i].clone();
        let now = self.running()[i];
        let tile = p(32.0);
        let rad = self.rad(8.0);
        self.cv.boxed(R::new(r.x + p16, r.y + p(10.0), tile, tile), rad, t.surface_raised, t.line);
        let s = self.icon_px();
        self.draw_tile(e.icon.clone(), &e.title, r.x + p16 + (tile - s) / 2, r.y + p(10.0) + (tile - s) / 2, s);
        let x = r.x + p16 + tile + p(12.0);
        self.cv.text(F::Title, R::new(x, r.y + p(6.0), r.right() - x - p16, p(22.0)), t.ink, &e.title);
        self.cv.text(F::Small, R::new(x, r.y + p(28.0), r.right() - x - p16, p(18.0)), t.ink_muted, &split(&e.path).1);
        self.cv.fill(R::new(r.x, self.side.y - 1, r.w, 1), t.line);
        let mut v = vec![It::Say(None, match (e.on, e.since) {
            (true, _) if e.shared() => tr("Starts when anyone signs in to this PC.").into(),
            (true, _) => tr("Starts when you sign in.").into(),
            (_, s) if s > 0 => fill("Turned off {when}, so it does not start.", &[("when", &ago((crate::sys::now() - s) / 10_000_000))]),
            _ => tr("Turned off, so it does not start.").into(),
        })];
        if e.locked { v.push(It::Say(None, tr("Your organisation decides this, so it cannot be changed here.").into())); }
        if e.gone { v.push(It::Say(Some((ic::WARN, t.warn)), tr("Its file was not found, so there is nothing to start.").into())); } else if !e.path.is_empty() {
            v.push(self.say_signed(self.starts.signed.as_ref().filter(|s| s.0 == id(&e)).map(|s| &s.1)));
        }
        v.push(It::Say(None, match now {
            Some((0, _)) => tr("Not running now.").into(),
            Some((n, m)) => count("Running now: {n} processes, using {memory} of memory.", n, &[("memory", &size(m))]),
            None if e.path.is_empty() => tr("Its program is not known.").into(),
            None => fill("{program} runs many things, so what this entry uses cannot be told apart.", &[("program", &split(&e.path).1)]),
        }));
        v.push(It::Head(tr("At the last sign-in").into()));
        v.push(It::Say(None, tr(match e.impact {
            Some(Impact::High) => key("High impact: it used more than a second of processor time, or more than 3 MB of the disk."),
            Some(Impact::Medium) => key("Medium impact: it used some processor time or disk."),
            Some(Impact::Low) => key("Low impact: it used hardly any processor time or disk."),
            None if self.starts.known => key("Windows did not measure it."),
            None => key("Windows only shows an administrator how much it slowed things down."),
        }).into()));
        v.push(It::Head(tr("File").into()));
        for (l, s, code) in [(tr("Made by"), &e.file.company, false), (tr("Version"), &e.file.version, false), (tr("Location"), &e.path, true), (tr("Started with||the command line"), &e.cmd, true)] { if !s.is_empty() { v.push(It::Kv(l, s.clone(), code)); } }
        v.push(It::Head(tr("Where it is set").into()));
        v.push(It::Kv(tr("Place||where a startup app is set"), e.source(), e.place != Place::Store));
        if e.place != Place::Store { v.push(It::Kv(tr("Called||its name there"), e.name.clone(), true)); }
        if e.shared() && self.workers.is_some() && !replace::elevated() { v.push(It::Note(tr("Everyone on this PC shares it, so Windows asks for an administrator when you change it.").into())); }
        self.draw_items(v, None);
        self.draw_scroll(1);
    }
}
