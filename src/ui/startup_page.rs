//! The Startup apps page: what starts when you sign in, what it costs, and a switch for each.
use super::*;
use crate::{replace, startup::{self, Entry, Impact, Place}};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scol { Name, By, Now, Impact, On }
const LINE: f32 = 32.0;
type Id = (Place, String);

pub struct Starts {
    pub list: Vec<Entry>,
    /// Whether Windows' record of the last sign-in could be read.
    pub known: bool,
    loaded: bool,
    /// Sort the next list that arrives. Otherwise rows stay where they are, so a switch never moves from under the pointer.
    fresh: bool,
    sel: Option<Id>,
    sort: Scol,
    desc: bool,
    pub(super) view: R,
    busy: bool,
    pub signed: Option<(Id, Signed)>,
}
impl Default for Starts {
    fn default() -> Starts { Starts { list: vec![], known: false, loaded: false, fresh: true, sel: None, sort: Scol::Name, desc: false, view: R::default(), busy: false, signed: None } }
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
    fn sort_startup(&mut self) {
        let now: Vec<u64> = self.running().into_iter().map(|r| r.map_or(0, |r| r.1)).collect();
        let mut v: Vec<(Entry, u64)> = std::mem::take(&mut self.starts.list).into_iter().zip(now).collect();
        let (sort, desc) = (self.starts.sort, self.starts.desc);
        v.sort_by(|(a, x), (b, y)| {
            let o = match sort {
                Scol::Name => std::cmp::Ordering::Equal,
                Scol::By => a.file.company.to_lowercase().cmp(&b.file.company.to_lowercase()),
                Scol::Now => x.cmp(y),
                Scol::Impact => a.impact.cmp(&b.impact),
                Scol::On => a.on.cmp(&b.on),
            };
            let name = a.title.to_lowercase().cmp(&b.title.to_lowercase());
            if sort == Scol::Name && desc { name.reverse() } else { (if desc { o.reverse() } else { o }).then(name) }
        });
        self.starts.list = v.into_iter().map(|e| e.0).collect();
    }
    pub(super) fn sort_startup_by(&mut self, c: Scol) {
        let s = &mut self.starts;
        if s.sort == c { s.desc = !s.desc } else { s.sort = c; s.desc = !matches!(c, Scol::Name | Scol::By); }
        self.sort_startup();
    }
    /// For each entry, how many processes it has now and their memory, with everything they started.
    /// Nothing for programs that only run something else, as they may be running for another reason.
    fn running(&self) -> Vec<Option<(usize, u64)>> { self.processes().iter().map(|s| s.as_ref().map(|s| (s.len(), self.memory(s)))).collect() }
    fn memory(&self, s: &HashSet<Key>) -> u64 { s.iter().filter_map(|k| self.sys.procs.get(k)).map(|p| p.mem).sum() }
    fn processes(&self) -> Vec<Option<HashSet<Key>>> {
        let mut by: HashMap<&str, Vec<Key>> = HashMap::new();
        for (k, n) in &self.names { if !n.path.is_empty() { by.entry(&n.path).or_default().push(*k); } }
        self.starts.list.iter().map(|e| {
            if startup::host(&e.path) || e.path.is_empty() { return None; }
            Some(by.get(e.path.to_lowercase().as_str()).into_iter().flatten().filter(|k| self.sys.procs.contains_key(k)).flat_map(|k| self.tree.all(*k)).collect())
        }).collect()
    }

    fn start_at(&self) -> Option<usize> { let s = self.starts.sel.as_ref()?; self.starts.list.iter().position(|e| id(e) == *s) }
    pub(super) fn pick_startup(&mut self, i: usize) {
        let Some(e) = self.starts.list.get(i) else { return };
        let new = Some(id(e));
        if self.starts.sel != new { self.starts.sel = new; self.scroll[1] = (0.0, 0.0, 0); self.look_startup(); }
        let (y, h, v) = (i as i32 * self.cv.px(LINE), self.cv.px(LINE), self.starts.view.h);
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
        let (n, page) = (self.starts.list.len() as i32, (self.starts.view.h / self.cv.px(LINE).max(1) - 1).max(1));
        let by = match vk { 0x26 => -1, 0x28 => 1, 0x21 => -page, 0x22 => page, 0x24 => -n, 0x23 => n, 0x0D | 0x20 => return self.turn_startup(None), _ => return };
        if n == 0 { return; }
        let to = match self.start_at() { Some(i) => (i as i32 + by).clamp(0, n - 1), None if vk == 0x23 => n - 1, None => 0 };
        self.pick_startup(to as usize);
    }
    /// Turns the given entry, or the chosen one, on or off.
    pub(super) fn turn_startup(&mut self, i: Option<usize>) {
        if let Some(i) = i { self.pick_startup(i); }
        let Some(i) = self.start_at() else { return };
        if self.starts.busy { return; }
        let e = self.starts.list[i].clone();
        if e.locked { return self.say("Your organisation decides this one.".into()); }
        let on = !e.on;
        let Some(w) = &self.workers else { self.starts.list[i].on = on; return };
        self.starts.busy = true;
        match startup::args(&e, on).filter(|_| !replace::elevated()) {
            Some(a) => w.later(move || Msg::Turned(match replace::as_admin(&a, true) { Some(0) => "", None => "Nothing changed: Windows did not get an administrator's OK.", _ => "Nothing changed: Windows or an antivirus refused it." })),
            None => w.later(move || Msg::Turned(if startup::set(e.place, &e.name, on) { "" } else { "Nothing changed: Windows or an antivirus refused it." })),
        }
    }
    pub(super) fn turned(&mut self, why: &str) {
        self.starts.busy = false;
        if !why.is_empty() { self.say(why.into()); }
        self.load_startup();
    }
    /// The command bar's button: its label, or nothing when there is nothing to turn.
    pub(super) fn turn_label(&self) -> Option<bool> { self.start_at().map(|i| &self.starts.list[i]).filter(|e| !e.locked).map(|e| e.on) }

    // ---- drawing ----

    fn start_cols(&self, r: R) -> Vec<(Scol, R)> {
        let mut x = r.right() - self.cv.px(10.0);
        let mut out = vec![];
        for (c, w) in [(Scol::On, 96.0), (Scol::Impact, 104.0), (Scol::Now, 116.0), (Scol::By, 190.0)] {
            if c == Scol::By && r.w < self.cv.px(700.0) { continue; }
            x -= self.cv.px(w);
            out.push((c, R::new(x, r.y, self.cv.px(w), r.h)));
        }
        out.push((Scol::Name, R::new(r.x, r.y, x - r.x, r.h)));
        out
    }
    pub(super) fn draw_startup(&mut self, r: R) {
        let t = self.th();
        let k1 = self.cv.scale;
        let p = move |v: f32| (v * k1).round() as i32;
        let (p3, p8, p12, p16, head, line) = (p(3.0), p(8.0), p(12.0), p(16.0), p(HEAD), p(LINE));
        let v = R::new(r.x, r.y + head, r.w, r.h - head);
        self.starts.view = v;
        self.scroll[4].2 = self.starts.list.len() as i32 * line + p8;
        self.bound();
        let all = self.processes();
        let now: Vec<_> = all.iter().map(|s| s.as_ref().map(|s| (s.len(), self.memory(s)))).collect();
        let total = self.memory(&all.into_iter().flatten().flatten().collect()); // each process once
        let list = std::mem::take(&mut self.starts.list);
        let sel = self.starts.sel.clone();
        let old = self.cv.clip(v);
        for (i, e) in list.iter().enumerate() {
            let row = R::new(v.x, v.y + i as i32 * line - self.scroll[4].0 as i32, v.w, line);
            if row.bottom() <= v.y || row.y >= v.bottom() { continue; }
            let on = sel.as_ref().is_some_and(|s| s.0 == e.place && s.1 == e.name);
            let hot = self.hit(row.and(v), Act::Start(i));
            if on || hot { self.cv.fill(row, if on { t.accent_soft } else { t.surface_raised }); }
            for (c, cr) in self.start_cols(row) {
                let tr = R::new(cr.x + p8, cr.y, cr.w - p8 * 2, cr.h);
                match c {
                    Scol::Name => {
                        let (s, x) = (self.icon_px(), cr.x + p16);
                        self.draw_tile(e.icon.clone(), &e.title, x, cr.y + (cr.h - s) / 2, s);
                        let x = x + s + p(10.0);
                        let w = self.cv.text(F::Body, R::new(x, cr.y, cr.right() - x - p8, cr.h), if e.on { t.ink } else { t.ink_muted }, &e.title);
                        if e.gone { self.cv.text(F::Small, R::new(x + w + p12, cr.y, (cr.right() - x - w - p12 - p8).max(0), cr.h), t.warn, "File is gone"); }
                    }
                    Scol::By => { self.cv.text(F::Body, tr, t.ink_muted, &e.file.company); }
                    Scol::Now => match now.get(i).copied().flatten() {
                        Some((n, m)) if n > 0 => {
                            let level = heat(m as f64 / 1048576.0, [100.0, 500.0, 2000.0, 8000.0]);
                            if level > 0 { self.cv.fill(cr, [t.heat_1, t.heat_2, t.heat_3, t.heat_4][level - 1]); }
                            self.cv.text_r(F::Num, tr, if level == 4 { t.on_heat } else { t.ink }, &size(m));
                        }
                        Some(_) => { self.cv.text_r(F::Body, tr, t.ink_muted, "No"); }
                        None => { self.cv.text_r(F::Body, tr, t.ink_muted, "–"); }
                    },
                    Scol::Impact => {
                        let (s, ink) = match e.impact { Some(Impact::High) => ("High", t.danger), Some(Impact::Medium) => ("Medium", t.ink), Some(Impact::Low) => ("Low", t.ink_muted), None if self.starts.known => ("Not measured", t.ink_muted), None => ("–", t.ink_muted) };
                        self.cv.text(F::Body, R::new(tr.x + p8, tr.y, tr.w, tr.h), ink, s);
                    }
                    Scol::On => {
                        let (sw, sh) = (p(34.0), p(18.0));
                        let s = R::new(cr.right() - p8 - sw, cr.y + (cr.h - sh) / 2, sw, sh);
                        if !e.locked { self.hit(cr.and(v), Act::StartTurn(Some(i))); self.draw_switch(s, e.on); }
                        self.cv.text_r(F::Body, R::new(cr.x, cr.y, if e.locked { cr.w - p8 } else { s.x - cr.x - p8 }, cr.h), if e.on { t.ink } else { t.ink_muted }, if e.on { "On" } else { "Off" });
                    }
                }
            }
            if on { self.cv.fill(R::new(row.x, row.y, p3, row.h), t.accent); }
        }
        if list.is_empty() {
            let s = if self.starts.loaded { "Nothing starts by itself when you sign in." } else { "Looking…" };
            self.cv.text_c(F::Body, R::new(v.x, v.y, v.w, p(120.0)), t.ink_muted, s);
        }
        self.cv.unclip(old);
        // The header, with what everything together costs now.
        let hr = R::new(r.x, r.y, r.w, head);
        for (c, cr) in self.start_cols(hr) {
            let hot = self.hit(cr, Act::StartSort(c));
            if hot { self.cv.fill(cr, t.surface_raised); }
            let (name, top) = match c { Scol::Name => ("Name", String::new()), Scol::By => ("Made by", String::new()), Scol::Now => ("Running now", size(total)), Scol::Impact => ("Impact", String::new()), Scol::On => ("Starts", format!("{} on", list.iter().filter(|e| e.on).count())) };
            let lo = R::new(cr.x + p8, cr.y + cr.h / 2, cr.w - p8 * 2, cr.h / 2 - p3);
            let on = self.starts.sort == c;
            let ink = if on { t.accent_ink } else { t.ink_muted };
            let arrow = if self.starts.desc { ic::DOWN } else { ic::UP };
            if matches!(c, Scol::Now | Scol::On) {
                let w = self.cv.text_r(F::Small, lo, ink, name);
                if on { self.cv.icon(arrow, lo.right() - w - p12 - p8 / 2, lo.y + (lo.h - p12) / 2, p12, ink); }
                self.cv.text_r(F::NumBold, R::new(lo.x, cr.y + p(4.0), lo.w, cr.h / 2 - p(2.0)), t.ink, &top);
            } else {
                let lo = if c == Scol::By { lo } else { R::new(lo.x + p8, lo.y, lo.w - p8, lo.h) };
                let w = self.cv.text(F::Small, lo, ink, name);
                if on { self.cv.icon(arrow, lo.x + w + p8 / 2, lo.y + (lo.h - p12) / 2, p12, ink); }
            }
        }
        self.cv.fill(R::new(hr.x, hr.bottom() - 1, hr.w, 1), t.line);
        self.starts.list = list;
        self.draw_scroll(4);
    }

    /// Deep mode: everything about the chosen entry, in sentences first.
    pub(super) fn draw_started(&mut self, r: R) {
        let t = self.th();
        let k1 = self.cv.scale;
        let p = move |v: f32| (v * k1).round() as i32;
        let p16 = p(16.0);
        self.cv.fill(r, t.bg);
        self.cv.fill(R::new(r.x, r.y, 1, r.h), t.line);
        let Some(i) = self.start_at() else { return self.draw_hint(r, "Pick an app on the left", "to see what it starts, who made it and where it is set.") };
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
            (true, _) if e.shared() => "Starts when anyone signs in to this PC.".into(),
            (true, _) => "Starts when you sign in.".into(),
            (_, s) if s > 0 => format!("Turned off {}, so it does not start.", ago((crate::sys::now() - s) / 10_000_000)),
            _ => "Turned off, so it does not start.".into(),
        })];
        if e.locked { v.push(It::Say(None, "Your organisation decides this, so it cannot be changed here.".into())); }
        if e.gone { v.push(It::Say(Some((ic::WARN, t.warn)), "Its file was not found, so there is nothing to start.".into())); } else if !e.path.is_empty() {
            v.push(self.say_signed(self.starts.signed.as_ref().filter(|s| s.0 == id(&e)).map(|s| &s.1)));
        }
        v.push(It::Say(None, match now {
            Some((0, _)) => "Not running now.".into(),
            Some((n, m)) => format!("Running now: {}, using {} of memory.", plural(n, "process", "processes"), size(m)),
            None if e.path.is_empty() => "Its program is not known.".into(),
            None => format!("{} runs many things, so what this entry uses cannot be told apart.", split(&e.path).1),
        }));
        v.push(It::Head("At the last sign-in".into()));
        v.push(It::Say(None, match e.impact {
            Some(Impact::High) => "High impact: it used more than a second of processor time, or more than 3 MB of the disk.",
            Some(Impact::Medium) => "Medium impact: it used some processor time or disk.",
            Some(Impact::Low) => "Low impact: it used hardly any processor time or disk.",
            None if self.starts.known => "Windows did not measure it.",
            None => "Windows only shows an administrator how much it slowed things down.",
        }.into()));
        v.push(It::Head("File".into()));
        for (l, s, code) in [("Made by", &e.file.company, false), ("Version", &e.file.version, false), ("Location", &e.path, true), ("Started with", &e.cmd, true)] { if !s.is_empty() { v.push(It::Kv(l, s.clone(), code)); } }
        v.push(It::Head("Where it is set".into()));
        v.push(It::Kv("Place", e.source(), e.place != Place::Store));
        if e.place != Place::Store { v.push(It::Kv("Called", e.name.clone(), true)); }
        if e.shared() && self.workers.is_some() && !replace::elevated() { v.push(It::Note("Everyone on this PC shares it, so Windows asks for an administrator when you change it.".into())); }
        self.draw_items(v, None);
        self.draw_scroll(1);
    }
}
