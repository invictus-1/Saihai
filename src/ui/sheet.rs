// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! Dialogs with more in them than a question: Run new task, processor affinity, what just spiked.
//! Everything in one is numbered from the top, and `at` is where the keyboard is.
use super::*;
use crate::access::{id, Node, Role};
use end_sheet::Ends;
use locks_sheet::Locks;
use spikes::Spike;

pub struct Sheet { pub(super) kind: Kind, at: usize, /** What went wrong. */ said: String, /** The keyboard moved: scroll to it. */ follow: bool }
pub(super) enum Kind {
    Run { text: Vec<char>, caret: usize, admin: bool, busy: bool },
    /// Which of the PC's processors a process may use, as bits.
    Cores { key: Key, name: String, all: usize, on: usize },
    Spikes { list: Vec<Spike>, now: Instant, top: usize },
    Locks(Locks),
    /// Several processes, before they end.
    End(Ends),
}
/// Something in a sheet, as it is drawn and as it is said.
enum Bit { Text, Tick(String, bool), Press(String, bool), Line(usize) }

impl Sheet {
    fn title(&self) -> String { match &self.kind { Kind::Run { .. } => tr("Run new task").into(), Kind::Cores { name, .. } => fill("Processors for {name}", &[("name", name)]), Kind::Spikes { .. } => tr("What just spiked").into(), Kind::Locks(l) => l.title(), Kind::End(e) => e.title() } }
    fn body(&self) -> std::borrow::Cow<'static, str> {
        match &self.kind {
            Kind::End(e) => return e.body().into(),
            Kind::Locks(l) => l.body(),
            Kind::Run { .. } => tr("The name of a program, folder, document or website."),
            Kind::Cores { .. } => tr("Choose which processors it may run on. This lasts until it closes."),
            Kind::Spikes { list, .. } if list.is_empty() => tr("Nothing in the last 10 minutes. Saihai notes programs that suddenly need a lot, while its window is open."),
            Kind::Spikes { .. } => tr("Programs that suddenly needed a lot in the last 10 minutes, noted while Saihai's window was open."),
        }.into()
    }
    /// Whether typing goes into its text.
    pub(super) fn writes(&self) -> bool { self.at == 0 && matches!(self.kind, Kind::Run { busy: false, .. }) }
    fn bits(&self) -> Vec<Bit> {
        match &self.kind {
            Kind::Run { admin, busy, .. } => vec![Bit::Text, Bit::Tick(tr("With administrator rights").into(), *admin), Bit::Press(if *busy { tr("Starting…") } else { tr("Run") }.into(), true), Bit::Press(tr("Cancel").into(), false)],
            Kind::Cores { all, on, .. } => cores(*all).map(|i| Bit::Tick(i.to_string(), on >> i & 1 == 1)).chain([Bit::Tick(tr("All processors").into(), on == all), Bit::Press(tr("Apply").into(), true), Bit::Press(tr("Cancel").into(), false)]).collect(),
            Kind::Spikes { list, .. } => (0..list.len()).map(Bit::Line).chain([Bit::Press(tr("Close").into(), true)]).collect(),
            Kind::Locks(l) => (0..l.list.len()).map(Bit::Line).chain(l.presses().into_iter().map(|p| Bit::Press(p.1, p.0 == locks_sheet::Press::Close))).collect(),
            Kind::End(e) => (0..e.list.len()).map(Bit::Line).chain([Bit::Press(tr("End task").into(), true), Bit::Press(tr("Cancel").into(), false)]).collect(),
        }
    }
    pub(super) fn wheel(&mut self, by: i32) { if let Some((n, top)) = self.kind.rows() { *top = (*top as i32 + by).clamp(0, n as i32) as usize; } }
}
impl Kind {
    /// How many lines there are, and the first in sight.
    fn rows(&mut self) -> Option<(usize, &mut usize)> { match self { Kind::Spikes { list, top, .. } => Some((list.len(), top)), Kind::Locks(l) => Some((l.list.len(), &mut l.top)), Kind::End(e) => Some((e.list.len(), &mut e.top)), _ => None } }
}
fn cores(all: usize) -> impl Iterator<Item = usize> { (0..usize::BITS as usize).filter(move |i| all >> i & 1 == 1) }

impl App {
    pub(super) fn open_sheet(&mut self, kind: Kind) { (self.menu, self.pop, self.confirm, self.sheet) = (false, None, None, Some(Sheet { kind, at: 0, said: String::new(), follow: false })); }
    pub(super) fn open_run(&mut self) { self.open_sheet(Kind::Run { text: vec![], caret: 0, admin: false, busy: false }); }
    pub(super) fn open_spikes(&mut self) { self.open_sheet(Kind::Spikes { list: self.spikes.list.iter().rev().cloned().collect(), now: Instant::now(), top: 0 }); }
    pub(super) fn open_cores(&mut self) {
        let Some((k, _)) = self.sel.zip(self.workers.as_ref()) else { return };
        match affinity(k) {
            Some((on, all)) if on != 0 => { let name = self.called(k); self.open_sheet(Kind::Cores { key: k, name, all, on }); }
            Some(_) => self.say(tr("It runs on more than 64 processors, and Windows cannot limit that here.").into()),
            None => self.say(sentences(&[tr("Its processors are not known."), tr(DENIED)])),
        }
    }
    /// For drawings and tests.
    pub fn fake_cores(&mut self, n: u32) { self.open_sheet(Kind::Cores { key: (1, 1), name: "browser.exe".into(), all: usize::MAX >> (usize::BITS - n), on: 0xF0F3 & (usize::MAX >> (usize::BITS - n)) }); }
    /// The spikes as they are told some minutes later, in longer words.
    #[cfg(test)]
    pub fn fake_later(&mut self, secs: u64) { if let Some(Sheet { kind: Kind::Spikes { now, .. }, .. }) = &mut self.sheet { *now += std::time::Duration::from_secs(secs); } }
    pub fn fake_run(&mut self, s: &str) { self.open_run(); for c in s.chars() { self.sheet_typed(c); } }
    /// What came of Run new task.
    pub(super) fn ran(&mut self, what: String, r: Result<(), String>) {
        match (r, &mut self.sheet) {
            (Ok(()), s) => { if s.as_ref().is_some_and(|s| matches!(s.kind, Kind::Run { busy: true, .. })) { *s = None; } self.say(fill("Started {name}.||a program, just now", &[("name", &what.trim())])); }
            (Err(e), Some(Sheet { kind: Kind::Run { busy: b @ true, .. }, said, .. })) => { *b = false; *said = e; }
            (Err(e), _) => self.say(e),
        }
    }
    pub(super) fn press_item(&mut self, i: usize) {
        let Some(s) = &mut self.sheet else { return };
        let n = s.bits().len();
        s.at = i.min(n - 1);
        if i + 1 >= n { self.sheet = None; return; }
        match &mut s.kind {
            Kind::Run { admin, busy, .. } if i == 1 && !*busy => *admin = !*admin,
            Kind::Run { text, admin, busy, .. } if i == 2 && !*busy => {
                let (what, admin): (String, bool) = (text.iter().collect(), *admin);
                let (false, Some(w)) = (what.trim().is_empty(), &self.workers) else { return };
                *busy = true;
                s.said.clear();
                w.later(move || { let r = crate::run::go(&what, admin); Msg::Ran(what, r) });
            }
            Kind::Run { .. } => {}
            Kind::Cores { key, name, all, on } => match cores(*all).nth(i) {
                Some(c) => *on ^= 1 << c,
                None if i + 3 == n => *on = if on == all { 1 << cores(*all).next().unwrap_or(0) } else { *all },
                None if *on == 0 => s.said = tr("It needs at least one.||processor").into(),
                None => {
                    if self.workers.is_none() { return; }
                    if !set_affinity(*key, *on) { s.said = sentences(&[tr("Nothing changed."), tr(DENIED)]); return; }
                    let say = count("{name} now runs on {n} processors.", on.count_ones() as usize, &[("name", name)]);
                    self.sheet = None;
                    self.say(say);
                }
            },
            Kind::Spikes { list, .. } => {
                let (k, title) = (list[i].key, list[i].title.clone());
                self.show_one(k, title);
            }
            Kind::Locks(_) => self.press_lock(i),
            Kind::End(_) => self.press_end(i),
        }
    }
    /// Closes the dialog and goes to the process.
    pub(super) fn show_one(&mut self, k: Key, title: String) {
        self.sheet = None;
        if !self.sys.procs.contains_key(&k) { return self.say(fill("{name} has ended.", &[("name", &title)])); }
        if !self.listing() { self.go_page(Page::Processes); }
        self.act(Act::Wipe);
        self.select(k);
        self.go_to(self.page);
    }
    pub(super) fn point_item(&mut self, i: usize) { if let Some(s) = &mut self.sheet { s.at = i.min(s.bits().len() - 1); s.follow = true; } }
    /// The whole text, from a screen reader.
    pub(super) fn write_run(&mut self, s: &str) -> bool {
        let Some(Sheet { kind: Kind::Run { text, caret, busy: false, .. }, .. }) = &mut self.sheet else { return false };
        *text = s.chars().filter(|c| !c.is_control()).take(LONG).collect();
        *caret = text.len();
        true
    }
    fn insert(&mut self, s: &str) {
        let Some(Sheet { kind: Kind::Run { text, caret, busy: false, .. }, at: 0, said, .. }) = &mut self.sheet else { return };
        for c in s.chars().filter(|c| !c.is_control()) { if text.len() < LONG { text.insert(*caret, c); *caret += 1; } }
        said.clear();
    }
    pub(super) fn sheet_typed(&mut self, c: char) {
        // The space that pressed the button comes after it.
        if c == ' ' && matches!(&self.sheet, Some(Sheet { kind: Kind::Run { text, .. }, .. }) if text.is_empty()) { return; }
        if !c.is_control() { self.insert(c.encode_utf8(&mut [0; 4])); }
    }
    pub(super) fn sheet_key(&mut self, vk: u32, ctrl: bool, shift: bool) {
        let Some(s) = &mut self.sheet else { return };
        let (n, at) = (s.bits().len(), s.at);
        if let (Kind::Run { text, caret, busy, .. }, 0) = (&mut s.kind, at) {
            match vk {
                0x56 if ctrl => return self.insert(&crate::run::pasted()),
                0x2D if shift => return self.insert(&crate::run::pasted()),
                0x25 => { *caret = caret.saturating_sub(1); return; }
                0x27 => { *caret = (*caret + 1).min(text.len()); return; }
                0x24 => { *caret = 0; return; }
                0x23 => { *caret = text.len(); return; }
                0x08 | 0x2E if *busy => return,
                0x08 if ctrl => { text.drain(..*caret); *caret = 0; return; }
                0x08 => { if *caret > 0 { *caret -= 1; text.remove(*caret); } return; }
                0x2E => { if *caret < text.len() { text.remove(*caret); } return; }
                0x0D => return self.press_item(2),
                0x20 => return,
                _ => {}
            }
        }
        // Up and down by a whole row of processors.
        let row = match &s.kind { Kind::Cores { all, .. } if at < cores(*all).count() => across(cores(*all).count()), _ => 1 };
        match vk {
            0x0D | 0x20 => return self.press_item(at),
            0x1B => { self.sheet = None; return; }
            0x09 if shift => s.at = (at + n - 1) % n,
            0x09 => s.at = (at + 1) % n,
            0x25 => s.at = at.saturating_sub(1),
            0x26 => s.at = at.saturating_sub(row),
            0x27 => s.at = (at + 1).min(n - 1),
            0x28 => s.at = (at + row).min(n - 1),
            0x21 | 0x24 => s.at = 0,
            0x22 | 0x23 => s.at = n - 1,
            _ => return,
        }
        s.follow = true;
    }

    pub(super) fn draw_sheet(&mut self) {
        let Some(mut s) = self.sheet.take() else { return };
        let t = self.th();
        let f = self.cv.full();
        let k1 = self.cv.scale;
        let p = move |v: f32| (v * k1).round() as i32;
        self.hits.clear();
        self.hit(f, Act::Shade);
        self.cv.dim(0, 140);
        let (p8, p12, p16, p20, lh, bh, line) = (p(8.0), p(12.0), p(16.0), p(20.0), p(19.0), p(32.0), p(30.0));
        let bits = s.bits();
        let ticks = bits.iter().filter(|b| matches!(b, Bit::Tick(..))).count();
        let w = p(if matches!(s.kind, Kind::Run { .. }) { 420.0 } else if matches!(s.kind, Kind::Spikes { .. }) { 720.0 } else if ticks > 33 || matches!(s.kind, Kind::Locks(_) | Kind::End(_)) { 640.0 } else { 480.0 });
        // Its buttons stand side by side, and in some languages they need more room than the text. A narrow window has them in rows.
        let presses: Vec<i32> = bits.iter().filter_map(|b| if let Bit::Press(name, _) = b { Some(self.cv.width(F::Bold, name) + p20 * 2 + p12) } else { None }).collect();
        let w = w.max(presses.iter().sum::<i32>() - p12 + p20 * 2).min(f.w - p20 * 2);
        let inner = w - p20 * 2;
        let (mut under, mut used) = (0, 0);
        for bw in presses { if used > 0 && used + bw - p12 > inner { under += 1; used = 0; } used += bw; }
        let body = self.cv.wrap(F::Body, &s.body(), inner, 5);
        let said = self.cv.wrap(F::Body, &s.said, inner, 5);
        let chrome = p20 * 2 + p(30.0) + lh * (body.len() + said.len()) as i32 + p12 + p16 + bh + under * (bh + p8);
        // As many lines as there is room for.
        let mut seen = 0..bits.len();
        let (at, follow) = (s.at, s.follow);
        let mid = match &mut s.kind {
            Kind::Run { .. } => bh + p8 + line,
            Kind::Cores { all, .. } => { let n = cores(*all).count(); n.div_ceil(across(n)) as i32 * p(28.0) + line }
            k => {
                let Some((n, top)) = k.rows() else { return };
                let room = (((f.h - p20 - chrome) / line).max(2) as usize).min(10).min(n);
                *top = (*top).min(n - room);
                if at < n && follow { *top = (*top).min(at).max((at + 1).saturating_sub(room)); }
                seen = *top..*top + room;
                room as i32 * line
            }
        };
        s.follow = false;
        let h = chrome + mid;
        let b = R::new((f.w - w) / 2, (f.h - h) / 2, w, h);
        let (rad, small) = (self.rad(10.0), self.rad(6.0));
        self.hit(b, Act::Bar(DIALOG)); // a click inside does not close it
        self.cv.boxed(b, rad, t.surface, t.line_strong);
        let x = b.x + p20;
        self.cv.text(F::Title, R::new(x, b.y + p20, inner, p(22.0)), t.ink, &s.title());
        let mut y = b.y + p20 + p(30.0);
        for l in &body { self.cv.text(F::Body, R::new(x, y, inner, lh), t.ink_muted, l); y += lh; }
        y += p12;
        let (top, n) = (y, if let Kind::Cores { all, .. } = &s.kind { cores(*all).count() } else { 0 });
        let mut right = b.right() - p20;
        for (i, bit) in bits.iter().enumerate() {
            let on = s.at == i;
            let ring = |a: &mut App, r: R| if on { let d = p(3.0); a.cv.boxed(R::new(r.x - d, r.y - d, r.w + d * 2, r.h + d * 2), small + d, t.surface, t.focus); };
            match bit {
                Bit::Text => if let Kind::Run { text, caret, .. } = &s.kind {
                    let r = R::new(x, y, inner, bh);
                    self.hit(r, Act::Item(i));
                    self.cv.boxed(r, small, t.surface_sunken, if on { t.focus } else { t.line_strong });
                    let tr = R::new(r.x + p8, r.y, r.w - p8 * 2, r.h);
                    let (all, left): (String, String) = (text.iter().collect(), text[..*caret].iter().collect());
                    let at = self.cv.width(F::Body, &left);
                    let off = (at + p(2.0) - tr.w).max(0);
                    let old = self.cv.clip(tr);
                    let whole = self.cv.width(F::Body, &all) + p8;
                    self.cv.text(F::Body, R::new(tr.x - off, tr.y, whole, tr.h), t.ink, &all);
                    if on && self.blink() { self.cv.fill(R::new(tr.x - off + at, tr.y + p8, p(1.5).max(1), tr.h - p8 * 2), t.accent); }
                    self.cv.unclip(old);
                    y += bh + p8;
                },
                Bit::Tick(name, yes) => {
                    let r = if i < n {
                        let (ac, ch) = (across(n), p(28.0));
                        let cw = inner / ac as i32;
                        y = top + n.div_ceil(ac) as i32 * ch;
                        R::new(x + (i % ac) as i32 * cw, top + (i / ac) as i32 * ch, cw, ch)
                    } else { R::new(x, y, inner, line) };
                    let hot = self.hit(r, Act::Item(i));
                    if hot || on { self.cv.boxed(r.inset(p(1.0)), small, if hot { t.surface_raised } else { t.surface }, if on { t.focus } else { t.surface_raised }); }
                    let (d, edge, gap) = if i < n && n > 32 { (p(12.0), p(3.0), p(3.0)) } else { (p(14.0), p(5.0), p(5.0)) };
                    let c = R::new(r.x + edge, r.y + (r.h - d) / 2, d, d);
                    let rad = self.rad(3.0);
                    self.cv.boxed(c, rad, if *yes { t.accent } else { t.surface_sunken }, if *yes { t.accent } else { t.line_strong });
                    if *yes { self.cv.icon(ic::CHECK, c.x + p(1.0), c.y + p(1.0), d - p(2.0), t.on_accent); }
                    self.cv.text(if i < n { F::Small } else { F::Body }, R::new(c.right() + gap, r.y, r.right() - c.right() - gap, r.h), t.ink, name);
                    if i >= n { y += line; }
                }
                Bit::Line(j) => if seen.contains(j) {
                    let (key, title, what, side) = match &s.kind { Kind::Spikes { list, now, .. } => (list[*j].key, list[*j].title.clone(), list[*j].what(), list[*j].when(*now)), Kind::Locks(l) => { let k = l.list[*j].keys[0]; (k, self.lock_title(&l.list[*j]), l.list[*j].what(), l.list[*j].many()) } Kind::End(e) => { let l = &e.list[*j]; (l.key, l.title.clone(), l.place.clone(), l.many()) } _ => continue };
                    let end = matches!(s.kind, Kind::End(_));
                    let r = R::new(x, y, inner, line);
                    let hot = self.hit(r, Act::Item(i));
                    if hot || on { self.cv.boxed(r.inset(p(1.0)), small, if hot { t.surface_raised } else { t.surface }, if on { t.focus } else { t.surface_raised }); }
                    let px = self.icon_px();
                    self.draw_tile(self.names.get(&key).and_then(|n| n.icon.clone()), &title, r.x + p8, r.y + (r.h - px) / 2, px);
                    let left = r.x + p8 * 2 + px;
                    let when = self.cv.text_r(F::Small, R::new(left, r.y, r.right() - left - p8, r.h), t.ink_muted, &side);
                    let room = r.right() - left - p8 * 2 - when;
                    // What a spike was about is never cut: a long program name gives way.
                    let most = if matches!(s.kind, Kind::Spikes { .. }) { (room - p8 - self.cv.width(F::Body, &what)).max(room * 2 / 10) } else { room * 6 / 10 };
                    let used = self.cv.text(F::Body, R::new(left, r.y, most, r.h), t.ink, &title) + p8;
                    let what = if end { self.squeezed(&what, room - used) } else { what };
                    self.cv.text(F::Body, R::new(left + used, r.y, room - used, r.h), if end { t.ink_muted } else { t.accent_ink }, &what);
                    y += line;
                },
                Bit::Press(name, main) => {
                    // The first is the rightmost, as in every dialog.
                    let bw = self.cv.width(F::Bold, name) + p20 * 2;
                    if right - bw < x && right < b.right() - p20 { under -= 1; right = b.right() - p20; }
                    let r = R::new(right - bw, b.bottom() - p20 - bh - under * (bh + p8), bw, bh);
                    right -= bw + p12;
                    let hot = self.hit(r, Act::Item(i));
                    let (fill, ink) = match (*main, &s.kind) { (true, Kind::End(_)) => (t.danger_fill, t.on_danger), (true, _) => (t.accent, t.on_accent), _ => (t.surface_raised, t.ink) };
                    ring(self, r);
                    self.cv.round(r, small, if hot { blend(t.ink, fill, 24) } else { fill });
                    self.bevel(r);
                    self.cv.text_c(F::Bold, r, ink, name);
                }
            }
        }
        // More lines than there is room for: how far along these are.
        if let Some((n, first)) = s.kind.rows().map(|(n, t)| (n as i32, *t as i32)).filter(|r| r.0 > seen.len() as i32) {
            let (tall, w) = (seen.len() as i32 * line, p(4.0));
            let h = (tall * seen.len() as i32 / n).max(p(24.0));
            self.cv.round(R::new(b.right() - p(10.0), top + (tall - h) * first / (n - seen.len() as i32), w, h), w / 2, t.line_strong);
        }
        for (i, l) in said.iter().enumerate() { self.cv.text(F::Body, R::new(x, y + p(4.0) + i as i32 * lh, inner, lh), t.danger, l); }
        self.sheet = Some(s);
    }
    /// For screen readers.
    pub(super) fn say_sheet(&mut self, t: &mut crate::access::Tree) {
        let Some(s) = &self.sheet else { return };
        let (title, body, said, at, busy) = (s.title(), s.body(), s.said.clone(), s.at, matches!(s.kind, Kind::Run { busy: true, .. }));
        let mut v = vec![];
        let n = s.bits().len() as i32;
        for (i, b) in s.bits().into_iter().enumerate() {
            let key = id(("item", i));
            let r = self.place_of(Act::Item(i));
            v.push(match (b, &s.kind) {
                (Bit::Text, Kind::Run { text, .. }) => Node { value: Some(text.iter().collect()), ..Node::new(key, Role::Edit, tr("Open"), r) },
                (Bit::Tick(name, on), k) => Node { on: Some(on), ..Node::new(key, Role::Switch, if i as i32 + 3 < n && matches!(k, Kind::Cores { .. }) { fill("Processor {n}", &[("n", &name)]) } else { name }, r) },
                (Bit::Line(j), Kind::Spikes { list, now, .. }) => Node { place: (i as i32 + 1, n - 1, 0), ..Node::new(key, Role::Row, words::list(&[list[j].title.clone(), list[j].what(), list[j].when(*now)]), r) },
                (Bit::Line(j), Kind::Locks(l)) => Node { place: (i as i32 + 1, l.list.len() as i32, 0), ..Node::new(key, Role::Row, words::list(&[self.lock_title(&l.list[j]), l.list[j].what()]), r) },
                (Bit::Line(j), Kind::End(e)) => Node { place: (i as i32 + 1, e.list.len() as i32, 0), ..Node::new(key, Role::Row, e.list[j].said(), r) },
                (Bit::Press(name, _), _) => Node { dead: busy && i == 2, ..Node::new(key, Role::Button, name, r) },
                _ => continue,
            });
        }
        let d = t.add(0, Node::new(id(&title), Role::Dialog, title, self.place_of(Act::Bar(DIALOG))));
        t.text(d, Role::Text, body.clone(), R::default());
        t.text(d, Role::Text, said.clone(), R::default());
        for (i, node) in v.into_iter().enumerate() { let k = self.put(t, d, node, Act::Item(i), None, None); if i == at { t.focus = k; } }
        t.news = if said.is_empty() { body.into() } else { said };
    }
}
const LONG: usize = 2000;
fn across(n: usize) -> usize { if n > 32 { 16 } else { 8 } }
