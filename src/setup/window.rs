// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! The setup window: the moving scene on the left, words and choices on the right.
use super::{scene::{self, clamp, ease, Show}, *};
use crate::{access::{self, Node, Role, Tree}, gfx::{blend, Canvas, Icon, F, R}, icons as ic, words::{fill, key, keys, percent, tr}, Theme, THEMES};
use std::{cell::RefCell, sync::mpsc, time::Instant};
use windows_sys::{
    w,
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::LibraryLoader::GetModuleHandleW,
        UI::{Controls::WM_MOUSELEAVE, HiDpi::*, Input::KeyboardAndMouse::*},
    },
};

const W: f32 = 720.0;
const H: f32 = 440.0;
const PANE: f32 = 326.0;
const WM_END: u32 = WM_APP + 4;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Screen { Ask, Work, Done, Failed }
#[derive(Clone, Copy, PartialEq, Debug)]
enum A { Min, Close, Go, Open, Place, Desktop, Data, Theme(usize) }
#[derive(Clone, Copy, PartialEq)]
enum Look { Main, Danger, Plain }

struct Setup {
    cv: Canvas,
    icon: Icon,
    mode: Mode,
    /// Saihai was installed before this started.
    had: bool,
    other: bool,
    place: bool,
    /// Windows could not say whose Task Manager's place is: setup leaves it as it is.
    unsure: bool,
    desktop: bool,
    data: bool,
    theme: usize,
    screen: Screen,
    /// Seconds since the window opened, and when this screen began.
    now: f32,
    from: f32,
    step: Option<usize>,
    shown: f32,
    end: Option<Option<u32>>,
    said: &'static str,
    hits: Vec<(R, A)>,
    /// For screen readers: what is written, and what each control is called, with its switch and words.
    told: Vec<String>,
    names: Vec<(A, String, Option<bool>, String)>,
    mouse: (i32, i32),
    press: Option<A>,
    /// The control the keyboard is on, shown once a key has been used.
    at: usize,
    keys: bool,
    motion: bool,
    focused: bool,
    /// Where each of the texts ended, for tests.
    #[cfg(test)] ends: Vec<f32>,
}

impl Setup {
    fn new(mode: Mode, scale: f32, theme: usize) -> Setup {
        let mut s = Setup {
            cv: Canvas::new(scale), icon: Icon { size: 1, px: vec![0] }, mode, had: false, other: false, unsure: false, place: false, desktop: true, data: false, theme, screen: Screen::Ask, now: 0.0, from: 0.0, step: None, shown: 0.0, end: None, said: "",
            hits: vec![], told: vec![], names: vec![], mouse: (-1, -1), press: None, at: usize::MAX, keys: false, motion: true, focused: true, #[cfg(test)] ends: vec![],
        };
        s.sized(scale);
        s
    }
    fn sized(&mut self, scale: f32) {
        self.cv.set_scale(scale);
        self.cv.resize((W * scale).round() as i32, (H * scale).round() as i32);
        if let Some(i) = std::env::current_exe().ok().and_then(|e| crate::info::file_icon(&e.to_string_lossy(), (128.0 * scale) as i32)) { self.icon = i; }
    }
    fn th(&self) -> &'static Theme { &THEMES[self.theme] }
    fn go(&mut self, s: Screen) { self.screen = s; self.from = self.now; self.keys = false; self.at = usize::MAX; }
    /// Moves time on. The bar follows the real steps, but never jumps.
    fn tick(&mut self, dt: f32) {
        self.now += dt;
        if self.screen != Screen::Work { return; }
        let n = self.step.map_or(0.0, |s| (s as f32 + if s < STEPS { 0.7 } else { 0.0 }) / STEPS as f32);
        let target = if matches!(self.end, Some(Some(c)) if fine(c)) { 1.0 } else { n };
        self.shown = if self.motion { (self.shown + dt * 0.5).min(target).max(self.shown) } else { target };
        match self.end {
            Some(Some(c)) if fine(c) => if self.shown >= 1.0 { self.said = explain(Some(c), self.mode); self.go(Screen::Done); },
            Some(c) => { self.said = explain(c, self.mode); self.go(Screen::Failed); }
            None => {}
        }
    }

    // ---- drawing ----

    fn render(&mut self) {
        let t = self.th();
        let s = if self.motion { self.now - self.from } else { 60.0 };
        let now = if self.motion { self.now } else { 4.0 };
        let (show, busy) = match (self.screen, self.mode) {
            (Screen::Work, Mode::Install) => (Show::Baton(self.shown), ease(s / 0.6)),
            (Screen::Work, Mode::Remove) => (Show::Baton(1.0 - self.shown), ease(s / 0.6) * 0.5),
            (Screen::Done, Mode::Install) => (Show::Seal, 1.0 - 0.8 * ease((s - 0.7) / 1.4)),
            (Screen::Done, Mode::Remove) => (Show::Gone, 0.0),
            _ => (Show::Tile, 0.15),
        };
        scene::draw(&mut self.cv, t, &self.icon, show, now, s, busy);
        self.hits.clear();
        self.told.clear();
        #[cfg(test)] self.ends.clear();
        self.names.clear();
        let k = self.cv.scale;
        let p = move |v: f32| (v * k).round() as i32;
        for (i, (a, icon)) in [(A::Min, ic::MIN), (A::Close, ic::CLOSE)].into_iter().enumerate() {
            let b = R::new(p(W - 92.0) + i as i32 * p(46.0), 0, p(46.0), p(36.0));
            if a == A::Close && self.screen == Screen::Work { continue; }
            let hot = self.hit(b, a);
            if hot { self.cv.fill(b, if a == A::Close { t.danger_fill } else { t.surface_raised }); }
            self.cv.icon(icon, b.x + (b.w - p(14.0)) / 2, (b.h - p(14.0)) / 2, p(14.0), if hot && a == A::Close { t.on_danger } else if self.focused { t.ink } else { t.ink_muted });
        }
        match (self.screen, self.mode) {
            (Screen::Ask, Mode::Install) => self.ask(s),
            (Screen::Ask, Mode::Remove) => self.ask_remove(s),
            (Screen::Work, _) => self.work(s),
            (Screen::Done, _) => self.done(s),
            (Screen::Failed, _) => self.failed(s),
        }
    }
    fn hit(&mut self, r: R, a: A) -> bool { self.hits.push((r, a)); r.has(self.mouse.0, self.mouse.1) }
    /// Each line of a screen arrives just after the one above: how far along line `i` is, and where it starts.
    fn come(&self, s: f32, i: f32) -> (f32, i32) { let e = ease((s - i * 0.045) / 0.26); (e, self.cv.px(PANE + 12.0 * (1.0 - e))) }
    fn ink(&self, c: u32, e: f32) -> u32 { blend(c, self.th().bg, (clamp(e) * 255.0) as u32) }
    fn title(&mut self, s: f32, y: f32, text: &str) {
        self.told.push(text.into());
        let ((e, x), c) = (self.come(s, 0.0), self.th().ink);
        let ink = self.ink(c, e);
        // One that is too long for the big letters gets smaller ones.
        let (w, f) = (self.cv.px(W - PANE - 24.0), if self.cv.width(F::Display, text) > self.cv.px(W - PANE - 24.0) { F::Title } else { F::Display });
        if e > 0.0 { self.cv.text(f, R::new(x, self.cv.px(y), w, self.cv.px(42.0)), ink, text); }
    }
    /// Wrapped words. Returns where they end.
    fn words(&mut self, s: f32, i: f32, y: f32, c: u32, text: &str) -> f32 {
        self.told.push(text.into());
        let (e, x) = self.come(s, i);
        let ink = self.ink(c, e);
        let lines = if e <= 0.0 { vec![] } else { self.cv.wrap(F::Body, text, self.cv.px(W - PANE - 30.0), 8) };
        for (n, l) in lines.iter().enumerate() { let r = R::new(x, self.cv.px(y + n as f32 * 19.0), self.cv.px(W - PANE - 20.0), self.cv.px(19.0)); self.cv.text(F::Body, r, ink, l); }
        #[cfg(test)] self.ends.push(y + lines.len() as f32 * 19.0);
        y + lines.len() as f32 * 19.0
    }
    fn ring(&mut self, r: R, a: A) {
        if self.keys && self.hits.get(self.at).is_some_and(|h| h.1 == a) { let (d, t, rad) = (self.cv.px(3.0), self.th(), self.cv.px(9.0)); self.cv.boxed(R::new(r.x - d, r.y - d, r.w + d * 2, r.h + d * 2), rad, t.bg, t.focus); }
    }
    /// A choice with a switch, and words under it.
    fn choice(&mut self, s: f32, i: f32, y: f32, a: A, on: bool, name: &str, about: &str) -> f32 {
        let t = self.th();
        let (e, x) = self.come(s, i);
        let lines = if about.is_empty() { vec![] } else { self.cv.wrap(F::Small, about, self.cv.px(W - PANE - 94.0), 5) };
        let h = 32.0 + lines.len() as f32 * 16.0 + if lines.is_empty() { 0.0 } else { 6.0 };
        let b = R::new(x, self.cv.px(y), self.cv.px(W - PANE - 24.0), self.cv.px(h));
        if e <= 0.0 { return y + h; }
        let hot = self.hit(b, a);
        self.names.push((a, name.into(), Some(on), about.into()));
        let under = self.cv.grab(b.inset(-self.cv.px(4.0)));
        self.ring(b, a);
        let rad = self.cv.px(6.0);
        self.cv.boxed(b, rad, if hot { t.surface_raised } else { t.surface }, t.line);
        self.cv.text(F::Bold, R::new(b.x + self.cv.px(12.0), b.y, b.w - self.cv.px(66.0), self.cv.px(32.0)), t.ink, name);
        for (n, l) in lines.iter().enumerate() { let r = R::new(b.x + self.cv.px(12.0), b.y + self.cv.px(29.0 + n as f32 * 16.0), b.w - self.cv.px(60.0), self.cv.px(16.0)); self.cv.text(F::Small, r, t.ink_muted, l); }
        let sw = R::new(b.right() - self.cv.px(46.0), b.y + self.cv.px(7.0), self.cv.px(34.0), self.cv.px(18.0));
        let (d, n) = (self.cv.px(4.0), sw.h - self.cv.px(8.0));
        self.cv.boxed(sw, sw.h / 2, if on { t.accent } else { t.surface_sunken }, if on { t.accent } else { t.line_strong });
        self.cv.round(R::new(if on { sw.right() - n - d } else { sw.x + d }, sw.y + d, n, n), n, if on { t.on_accent } else { t.ink_muted });
        self.cv.veil(under, (e * 255.0) as u32);
        y + h
    }
    /// A button, right-aligned at `right`. Returns where the next one ends.
    fn button(&mut self, s: f32, right: f32, a: A, label: &str, look: Look) -> f32 {
        let t = self.th();
        let e = ease((s - 0.25) / 0.3);
        let w = self.cv.width(F::Bold, label) as f32 / self.cv.scale + 40.0;
        let r = R::new(self.cv.px(right - w), self.cv.px(H - 24.0 - 36.0 + 8.0 * (1.0 - e)), self.cv.px(w), self.cv.px(36.0));
        if e <= 0.0 { return right - w - 10.0; }
        let hot = self.hit(r, a);
        self.names.push((a, label.into(), None, String::new()));
        let under = self.cv.grab(r.inset(-self.cv.px(4.0)));
        self.ring(r, a);
        let (fill, ink) = match look { Look::Main => (t.accent, t.on_accent), Look::Danger => (t.danger_fill, t.on_danger), Look::Plain => (t.surface_raised, t.ink) };
        let down = self.press == Some(a) && hot;
        let fill = if down { blend(t.bg, fill, 40) } else if hot { blend(t.ink, fill, 28) } else { fill };
        let rad = self.cv.px(6.0);
        self.cv.round(r, rad, fill);
        self.cv.text_c(F::Bold, r, ink, label);
        self.cv.veil(under, (e * 255.0) as u32);
        right - w - 10.0
    }

    /// The window in words.
    fn describe(&self) -> Tree {
        let mut t = Tree::new(tr("Saihai Setup"), self.cv.full());
        for s in &self.told { t.text(0, Role::Text, s.clone(), R::default()); }
        for (i, (r, a)) in self.hits.iter().enumerate() {
            let (name, on, help) = match a {
                A::Min => (tr("Minimize").into(), None, String::new()),
                A::Theme(i) => (fill("Theme: {name}", &[("name", &THEMES[*i].name)]), Some(*i == self.theme), String::new()),
                A::Close if i < 2 => (tr("Close").into(), None, String::new()),
                a => match self.names.iter().find(|n| n.0 == *a) { Some(n) => (n.1.clone(), n.2, n.3.clone()), None => continue },
            };
            let n = t.add(0, Node { on, help, press: true, ..Node::new(access::id(("setup", i)), if on.is_some() { Role::Switch } else { Role::Button }, name, *r) });
            if self.keys && self.at == i { t.focus = n; }
        }
        t.news = self.told.join(" ");
        t
    }
    /// What the thing with this number does.
    fn meant(&self, id: u64) -> Option<(usize, A)> { (0..self.hits.len()).find(|i| access::id(("setup", *i)) == id).map(|i| (i, self.hits[i].1)) }

    fn ask(&mut self, s: f32) {
        let t = self.th();
        let (about, small) = (tr("Open before you have finished pressing the keys."), tr("Goes to Program Files. Windows will ask you once."));
        let place = tr("Ctrl+Shift+Esc opens Saihai. An antivirus may block this, as Saihai is not signed yet. Settings has it too.");
        let instead = if self.other { tr("Another program replaces Task Manager on this PC, so Ctrl+Shift+Esc stays with it.") } else { tr("Windows couldn't check who has Task Manager's place just now, so setup leaves it as it is. Saihai's Settings has the switch.") };
        // Everything moves up by what a longer language needs, so that the last line stays clear of the button.
        let lines = |f, text: &str, w: f32| self.cv.wrap(f, text, self.cv.px(w), 8).len() as f32;
        let (wide, narrow) = (W - PANE - 30.0, W - PANE - 94.0);
        let middle = if self.other || self.unsure { lines(F::Body, instead, wide) * 19.0 } else { 38.0 + lines(F::Small, place, narrow) * 16.0 };
        let end = 104.0 + lines(F::Body, about, wide) * 19.0 + 14.0 + middle + 8.0 + 32.0 + 14.0 + 46.0 + lines(F::Body, small, wide) * 19.0;
        let top = 56.0 - (end - 370.0).clamp(0.0, 44.0);
        self.title(s, top, "Saihai");
        let ((e, _), w) = (self.come(s, 0.0), self.cv.width(F::Display, "Saihai"));
        let (kanji, ver) = (self.ink(t.accent_ink, e), self.ink(t.ink_muted, e));
        let x = self.cv.px(PANE) + w + self.cv.px(14.0);
        let kw = self.cv.text(F::Kanji, R::new(x, self.cv.px(top), self.cv.px(90.0), self.cv.px(42.0)), kanji, "采配");
        self.cv.text(F::Small, R::new(x + kw + self.cv.px(14.0), self.cv.px(top + 7.0), self.cv.px(80.0), self.cv.px(34.0)), ver, VERSION);
        let y = self.words(s, 1.0, top + 48.0, t.ink_muted, about) + 14.0;
        let y = if self.other || self.unsure { self.words(s, 2.0, y, t.ink_muted, instead) } else { self.choice(s, 2.0, y, A::Place, self.place, tr("Replace Task Manager"), place) };
        let y = self.choice(s, 3.0, y + 8.0, A::Desktop, self.desktop, tr("Desktop shortcut"), "") + 14.0;
        let (e, x) = self.come(s, 4.0);
        let ink = self.ink(t.ink_muted, e);
        let name = fill("Theme: {name}", &[("name", &t.name)]);
        self.cv.text(F::Small, R::new(x, self.cv.px(y - 6.0), self.cv.px(250.0), self.cv.px(20.0)), ink, &name);
        for (i, th) in THEMES.iter().enumerate() {
            // Each swatch pops in after the last.
            let e = ease((s - 0.25 - i as f32 * 0.04) / 0.2);
            let (d, on) = (self.cv.px(22.0), i == self.theme);
            let c = R::new(self.cv.px(PANE + i as f32 * 31.6), self.cv.px(y + 17.0), d, d);
            let hot = self.hit(c, A::Theme(i));
            self.ring(c, A::Theme(i));
            let g = ((1.0 - e) * d as f32 / 2.0) as i32;
            if e > 0.05 { let o = c.inset(g); self.cv.boxed(o, d, th.bg, if on || hot { t.ink } else { t.line_strong }); let i = o.inset((o.w * 3 / 10).max(1)); self.cv.round(i, d, th.accent); }
        }
        self.words(s, 5.0, y + 46.0, t.ink_muted, small);
        self.button(s, W - 24.0, A::Go, if self.had { tr("Update") } else { tr("Install") }, Look::Main);
    }
    fn ask_remove(&mut self, s: f32) {
        let t = self.th();
        self.title(s, 92.0, tr("Remove Saihai?"));
        let y = self.words(s, 1.0, 144.0, t.ink_muted, tr("Windows' Task Manager gets Ctrl+Shift+Esc back first. Then Saihai, its shortcuts and its safety check go."));
        self.choice(s, 2.0, y + 18.0, A::Data, self.data, tr("Forget my settings too"), tr("Your theme, the window's place and Deep."));
        let x = self.button(s, W - 24.0, A::Go, tr("Remove"), Look::Danger);
        self.button(s, x, A::Close, tr("Keep it"), Look::Plain);
    }
    fn work(&mut self, s: f32) {
        let t = self.th();
        let put = self.mode == Mode::Install;
        self.title(s, 74.0, if !put { tr("Removing") } else if self.had { tr("Updating") } else { tr("Installing") });
        let names = if put { [tr("Copy Saihai and check it"), tr("Add the shortcuts"), tr("Add it to Installed apps"), if self.place { tr("Take Task Manager's place") } else { tr("Finish") }] } else { [tr("Give Task Manager its place back"), tr("Remove the shortcuts"), tr("Remove the files"), tr("Finish")] };
        for (i, name) in names.into_iter().enumerate() {
            let (e, x) = self.come(s, 1.0 + i as f32);
            let (y, f) = (138.0 + i as f32 * 34.0, clamp(self.shown * STEPS as f32 - i as f32));
            let (done, now) = (f >= 1.0, f < 1.0 && self.step.is_some() && self.shown * STEPS as f32 >= i as f32);
            let d = self.cv.px(20.0);
            let c = R::new(x, self.cv.px(y), d, d);
            let edge = self.ink(if done || now { t.accent } else { t.line_strong }, e);
            let fill = self.ink(if done { t.accent } else { t.surface }, e);
            self.cv.boxed(c, d, fill, edge);
            if now { let r = (d as f32 * 0.32 * (0.75 + 0.25 * (self.now * 7.0).sin())) as i32; self.cv.round(R::new(c.x + d / 2 - r, c.y + d / 2 - r, r * 2, r * 2), d, t.accent); }
            if done { let m = self.cv.px(14.0); self.cv.icon(ic::CHECK, c.x + (d - m) / 2, c.y + (d - m) / 2, m, t.on_accent); }
            if now { self.told.push(name.into()); }
            let ink = self.ink(if now { t.ink } else { t.ink_muted }, e);
            self.cv.text(if now { F::Bold } else { F::Body }, R::new(x + d + self.cv.px(12.0), c.y, self.cv.px(320.0), d), ink, name);
        }
        let bar = R::new(self.cv.px(PANE), self.cv.px(300.0), self.cv.px(W - PANE - 24.0), self.cv.px(8.0));
        self.cv.round(bar, bar.h / 2, t.surface_raised);
        let w = (bar.w as f32 * self.shown) as i32;
        if w > bar.h {
            let b = R::new(bar.x, bar.y, w, bar.h);
            self.cv.round(b, bar.h / 2, t.accent);
            // A light runs along the filled part.
            let x = bar.x + (((self.now * 0.8).fract() * 1.3 - 0.15) * w as f32) as i32;
            let old = self.cv.clip(b.inset(1));
            for i in 0..24 { self.cv.fill(R::new(x + i * self.cv.px(1.5), b.y, self.cv.px(1.5).max(1), b.h), blend(t.ink, t.accent, (90.0 * (i as f32 / 24.0 * std::f32::consts::PI).sin()) as u32)); }
            self.cv.unclip(old);
        }
        let ink = t.ink_muted;
        if self.step.is_none() { self.words(s, 5.0, 318.0, ink, tr("Waiting for Windows to ask you…")); }
        else { self.cv.text_r(F::Big, R::new(bar.x, self.cv.px(268.0), bar.w, self.cv.px(26.0)), t.ink, &percent(self.shown as f64 * 100.0, 0)); }
    }
    fn done(&mut self, s: f32) {
        let t = self.th();
        // The words wait for the seal to land.
        let s = if self.mode == Mode::Install && self.motion { s - 0.68 } else { s };
        if self.mode == Mode::Remove {
            self.title(s, 132.0, tr("Removed."));
            self.words(s, 1.0, 184.0, t.ink_muted, tr("Ctrl+Shift+Esc opens Windows' Task Manager. Thanks for trying Saihai."));
            self.button(s, W - 24.0, A::Close, tr("Close"), Look::Main);
            return;
        }
        self.title(s, 118.0, tr("Ready."));
        if !self.said.is_empty() {
            let y = self.words(s, 1.0, 170.0, t.ink, tr(self.said));
            self.words(s, 2.0, y + 10.0, t.ink_muted, tr("Saihai itself is installed, and in the Start menu."));
        } else if self.place {
            let (mut x, y) = (PANE, 176.0);
            for (i, key) in ["Ctrl", "Shift", "Esc"].into_iter().enumerate() {
                let key = &keys(key);
                // The keys go down one after the other.
                let e = ease((s - 0.1 - i as f32 * 0.09) / 0.2);
                let w = self.cv.width(F::Bold, key) as f32 / self.cv.scale + 28.0;
                let down = if (0.55 + i as f32 * 0.12..1.5).contains(&s) { 3.0 } else { 0.0 };
                let b = R::new(self.cv.px(x), self.cv.px(y + down), self.cv.px(w), self.cv.px(36.0));
                let (rad, face, edge) = (self.cv.px(6.0), if down > 0.0 { t.accent_soft } else { t.surface_raised }, if down > 0.0 { t.accent } else { t.line_strong });
                let under = self.cv.grab(b.inset(-self.cv.px(5.0)));
                self.cv.round(R::new(b.x, self.cv.px(y + 4.0), b.w, b.h), rad, t.line_strong);
                self.cv.boxed(b, rad, face, edge);
                self.cv.text_c(F::Bold, b, t.ink, key);
                self.cv.veil(under, (e * 255.0) as u32);
                x += w + 10.0;
            }
            self.words(s, 4.0, 232.0, t.ink_muted, tr("opens Saihai, any time.||under the drawn keys Ctrl, Shift, Esc"));
        } else if self.unsure { self.words(s, 1.0, 170.0, t.ink_muted, tr("Saihai is in the Start menu. Replace Task Manager is as it was: its Settings shows which.")); }
        else { self.words(s, 1.0, 170.0, t.ink_muted, tr("Saihai is in the Start menu. To open it with Ctrl+Shift+Esc, turn on Replace Task Manager in its Settings.")); }
        let x = self.button(s, W - 24.0, A::Open, tr("Open Saihai"), Look::Main);
        self.button(s, x, A::Close, tr("Close"), Look::Plain);
    }
    fn failed(&mut self, s: f32) {
        let t = self.th();
        self.title(s, 118.0, if self.mode == Mode::Remove { tr("Not removed") } else { tr("Not finished") });
        self.words(s, 1.0, 170.0, t.ink, tr(self.said));
        let x = self.button(s, W - 24.0, A::Go, tr("Try again"), Look::Main);
        self.button(s, x, A::Close, tr("Close"), Look::Plain);
    }
}

// ---- the window ----

thread_local! { static SETUP: RefCell<Option<Setup>> = const { RefCell::new(None) }; }
fn with<T>(f: impl FnOnce(&mut Setup) -> T) -> Option<T> { SETUP.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f))) }
fn at(l: LPARAM) -> (i32, i32) { (l as i16 as i32, (l >> 16) as i16 as i32) }

/// Starts the administrator's part on a thread of its own, because Windows' question blocks it.
fn begin(h: HWND, s: &mut Setup) {
    if s.mode == Mode::Remove && !removal_settings_ok() {
        s.said = key("The settings folder is linked or unreadable. Nothing was removed.");
        s.go(Screen::Failed);
        return;
    }
    let args = match s.mode { Mode::Install => install_args(h as usize, if s.unsure { None } else { Some(s.place) }, s.desktop), Mode::Remove => format!("--remove {}", h as usize) };
    (s.step, s.shown, s.end, s.said) = (None, 0.0, None, "");
    s.go(Screen::Work);
    let to = h as usize;
    let (tx, rx) = mpsc::channel();
    RESULT.with(|r| *r.borrow_mut() = Some(rx));
    let _ = std::thread::Builder::new().spawn(move || { let _ = tx.send(replace::as_admin(&args, true)); unsafe { PostMessageW(to as HWND, WM_END, 0, 0); } });
}
thread_local! { static RESULT: RefCell<Option<mpsc::Receiver<Option<u32>>>> = const { RefCell::new(None) }; }

unsafe fn act(h: HWND, a: A) {
    match a {
        A::Min => { ShowWindow(h, SW_MINIMIZE); }
        A::Close => { PostMessageW(h, WM_CLOSE, 0, 0); }
        A::Go => { with(|s| begin(h, s)); }
        A::Open => {
            if let Some(e) = replace::installed() { let _ = std::process::Command::new(e).spawn(); }
            PostMessageW(h, WM_CLOSE, 0, 0);
        }
        _ => { with(|s| match a { A::Place => s.place = !s.place, A::Desktop => s.desktop = !s.desktop, A::Data => s.data = !s.data, A::Theme(i) => s.theme = i, _ => {} }); }
    }
}
unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_NCCALCSIZE if wp != 0 => return 0, // no border of Windows' own, but its shadow and corners stay
        WM_NCHITTEST => {
            let mut p = POINT { x: at(lp).0, y: at(lp).1 };
            ScreenToClient(h, &mut p);
            return if with(|s| s.hits.iter().any(|b| b.0.has(p.x, p.y))) == Some(false) { HTCAPTION } else { HTCLIENT } as isize;
        }
        WM_MOUSEMOVE => {
            with(|s| s.mouse = at(lp));
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            TrackMouseEvent(&mut t);
        }
        WM_MOUSELEAVE => { with(|s| s.mouse = (-1, -1)); }
        WM_LBUTTONDOWN => { SetCapture(h); let p = at(lp); with(|s| { s.keys = false; s.press = s.hits.iter().rev().find(|b| b.0.has(p.0, p.1)).map(|b| b.1); }); }
        WM_LBUTTONUP => {
            ReleaseCapture();
            let p = at(lp);
            if let Some(Some(a)) = with(|s| s.press.take().filter(|a| s.hits.iter().any(|b| b.1 == *a && b.0.has(p.0, p.1)))) { act(h, a); }
        }
        WM_KEYDOWN => {
            let a = with(|s| {
                let n = s.hits.len();
                let step = |by: usize| if n == 0 { 0 } else if s.at >= n { if by == 1 { 2.min(n - 1) } else { n - 1 } } else { (s.at + by) % n };
                match wp as u16 {
                    VK_TAB | VK_DOWN | VK_RIGHT | VK_UP | VK_LEFT => { let back = matches!(wp as u16, VK_UP | VK_LEFT) || wp as u16 == VK_TAB && GetKeyState(VK_SHIFT as i32) < 0; s.at = step(if back { n.max(1) - 1 } else { 1 }); s.keys = true; None }
                    VK_RETURN | VK_SPACE if s.keys => s.hits.get(s.at).map(|b| b.1),
                    // Enter takes the main button, except where that removes something.
                    VK_RETURN => match (s.screen, s.mode) { (Screen::Ask, Mode::Install) | (Screen::Failed, _) => Some(A::Go), (Screen::Done, Mode::Install) => Some(A::Open), (Screen::Done, _) => Some(A::Close), _ => None },
                    VK_ESCAPE => Some(A::Close),
                    _ => None,
                }
            });
            if let Some(Some(a)) = a { act(h, a); }
        }
        WM_STEP => { with(|s| if s.screen == Screen::Work { s.step = Some(wp.min(STEPS).max(s.step.unwrap_or(0))); }); }
        WM_END => {
            let code = RESULT.with(|r| r.borrow_mut().take()).and_then(|r| r.try_recv().ok()).flatten();
            with(|s| {
                // Believe the files, not only the number.
                let code = if code == Some(0) && is_installed() != (s.mode == Mode::Install) { Some(replace::BLOCKED) } else { code };
                s.end = Some(code);
                if code == Some(0) && s.mode == Mode::Remove && s.data { forget(); }
                if s.mode == Mode::Install && code.is_some_and(fine) { crate::save_theme(THEMES[s.theme].id); }
            });
            SetForegroundWindow(h);
        }
        WM_GETOBJECT => return access::ask(h, wp, lp).unwrap_or_else(|| DefWindowProcW(h, m, wp, lp)),
        access::WM_ACCESS => {
            match (wp, with(|s| s.meant(lp as u64)).flatten()) {
                (access::PRESS | access::MORE, Some((_, a))) => act(h, a),
                (access::FOCUS, Some((i, _))) => { with(|s| (s.at, s.keys) = (i, true)); }
                _ => {}
            }
            access::looked(with(|s| { s.render(); s.describe() }));
        }
        WM_ACTIVATE => { with(|s| s.focused = wp & 0xffff != 0); }
        WM_DPICHANGED => {
            let size = with(|s| { s.sized(fitting(h, (wp & 0xffff) as f32 / 96.0)); (s.cv.w, s.cv.h) });
            let r = &*(lp as *const RECT);
            if let Some((w, t)) = size { SetWindowPos(h, null_mut(), r.left, r.top, w, t, SWP_NOZORDER | SWP_NOACTIVATE); }
            return 0;
        }
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(h, &mut ps);
            with(|s| { s.render(); BitBlt(dc, 0, 0, s.cv.w, s.cv.h, s.cv.dc, 0, 0, SRCCOPY); });
            EndPaint(h, &ps);
            access::drawn(|| with(|s| s.describe()));
            return 0;
        }
        // Not while files are being changed.
        WM_CLOSE if with(|s| s.screen == Screen::Work && s.end.is_none()) == Some(true) => return 0,
        WM_DESTROY => { access::close(h); PostQuitMessage(0); return 0; }
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    InvalidateRect(h, null(), 0);
    if matches!(m, WM_ACTIVATE) { DefWindowProcW(h, m, wp, lp) } else { 0 }
}
/// The person's own settings, which the administrator's part does not touch.
fn forget() {
    if !removal_settings_ok() { return; }
    if let Some(f) = crate::settings_file() { replace::lowered(|| { for f in [&f, &f.with_extension("new")] { let _ = std::fs::remove_file(f); } let _ = f.parent().map(std::fs::remove_dir); }); }
    unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, w!("Software\\Saihai")); }
}

/// The scaling to draw at: Windows' own, unless the window would not fit the screen then.
unsafe fn fitting(h: HWND, scale: f32) -> f32 {
    let mut m: MONITORINFO = std::mem::zeroed();
    m.cbSize = size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTOPRIMARY), &mut m) == 0 { return scale; }
    let r = m.rcWork;
    scale.min((r.right - r.left) as f32 / W).min((r.bottom - r.top) as f32 / H).max(0.5)
}

pub fn run(mode: Mode, quiet: bool) -> i32 {
    let (had, state) = (is_installed(), replace::state());
    let (place, desktop) = (place_for(&state), !had || on_desktop());
    if quiet {
        let args = if mode == Mode::Install { install_args(0, place, desktop) } else { "--remove 0".into() };
        return replace::as_admin(&args, true).map_or(1, |c| c as i32);
    }
    unsafe {
        let scale = fitting(null_mut(), GetDpiForSystem() as f32 / 96.0);
        let mut s = Setup::new(mode, scale, crate::saved_theme());
        (s.had, s.place, s.desktop, s.other, s.unsure) = (had, place == Some(true), desktop, matches!(state, State::Other(_)), place.is_none());
        let mut anim = 1;
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut anim as *mut _ as *mut _, 0);
        s.motion = anim != 0;
        let (cw, ch) = (s.cv.w, s.cv.h);
        let inst = GetModuleHandleW(null());
        let icon = |w, h| LoadImageW(inst, 1 as *const u16, IMAGE_ICON, GetSystemMetrics(w), GetSystemMetrics(h), LR_SHARED);
        let wc = WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(proc), hInstance: inst, hIcon: icon(SM_CXICON, SM_CYICON), hIconSm: icon(SM_CXSMICON, SM_CYSMICON), hCursor: LoadCursorW(null_mut(), IDC_ARROW), lpszClassName: w!("SaihaiSetup"), ..std::mem::zeroed() };
        RegisterClassExW(&wc);
        let mut work: RECT = std::mem::zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut work as *mut _ as *mut _, 0);
        let (x, y) = ((work.left + work.right - cw) / 2, (work.top + work.bottom - ch) / 2);
        let h = CreateWindowExW(0, w!("SaihaiSetup"), crate::wide(tr("Saihai Setup")).as_ptr(), WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX, x, y, cw, ch, null_mut(), null_mut(), inst, null());
        if h.is_null() { return 1; }
        ChangeWindowMessageFilterEx(h, WM_STEP, MSGFLT_ALLOW, null_mut());
        SETUP.with(|c| *c.borrow_mut() = Some(s));
        SetWindowPos(h, null_mut(), x, y, cw, ch, SWP_NOZORDER | SWP_FRAMECHANGED);
        ShowWindow(h, SW_SHOWNORMAL);
        SetForegroundWindow(h);
        let mut msg: MSG = std::mem::zeroed();
        let mut last = Instant::now();
        loop {
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_QUIT { return 0; }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            // Out of sight, or asked not to move things: wait for a message instead of drawing.
            let still = with(|s| !s.motion && s.end.is_none()).unwrap_or(false);
            if still { with(|s| s.tick(0.0)); InvalidateRect(h, null(), 0); UpdateWindow(h); }
            if IsIconic(h) != 0 || still { WaitMessage(); last = Instant::now(); continue; }
            let dt = last.elapsed().as_secs_f32().min(0.05);
            last = Instant::now();
            with(|s| s.tick(dt));
            if with(|s| !s.motion && s.screen != Screen::Work) == Some(true) { with(|s| s.end = None); }
            InvalidateRect(h, null(), 0);
            UpdateWindow(h);
            // Every refresh of the screen while something moves; about 60 a second for the drifting background, 30 behind other windows.
            let gap = with(|s| if s.screen == Screen::Work || s.now - s.from < 2.5 { 0.0 } else if s.focused { 0.0155 } else { 0.032 }).unwrap_or(0.0);
            loop { DwmFlush(); if last.elapsed().as_secs_f32() >= gap || PeekMessageW(&mut msg, null_mut(), 0, 0, PM_NOREMOVE) != 0 { break; } }
        }
    }
}

/// Every screen at telling moments, for checking by eye. Returns how long one frame took on average.
pub fn shots(dir: &Path) -> f64 {
    let (mut n, mut spent) = (0, 0.0);
    let mut snap = |s: &mut Setup, name: &str| { let t = Instant::now(); s.render(); spent += t.elapsed().as_secs_f64() * 1000.0; n += 1; s.cv.png(&dir.join(format!("setup-{name}.png"))); };
    for i in 0..THEMES.len() {
        let mut s = Setup::new(Mode::Install, 1.5, i);
        let id = THEMES[i].id;
        s.now = 3.0;
        snap(&mut s, &format!("ask-{id}"));
        (s.place, s.step, s.shown) = (true, Some(2), 0.62);
        s.go(Screen::Work);
        s.now += 1.0;
        snap(&mut s, &format!("work-{id}"));
        s.go(Screen::Done);
        for (t, part) in if i == 0 { vec![(0.3, "cut"), (0.6, "fall"), (0.8, "land"), (1.0, "ring"), (3.0, "done")] } else { vec![(0.85, "done")] } { s.now = s.from + t; snap(&mut s, &format!("{part}-{id}")); }
    }
    let mut s = Setup::new(Mode::Install, 1.5, 0);
    (s.unsure, s.now) = (true, 3.0);
    snap(&mut s, "ask-unsure");
    s.go(Screen::Done);
    s.now += 3.0;
    snap(&mut s, "done-unsure");
    let mut s = Setup::new(Mode::Remove, 1.5, 0);
    s.now = 3.0;
    snap(&mut s, "remove");
    (s.step, s.shown) = (Some(1), 0.4);
    s.go(Screen::Work);
    s.now += 1.0;
    snap(&mut s, "removing");
    s.go(Screen::Done);
    s.now += 0.5;
    snap(&mut s, "removed-early");
    s.now += 2.0;
    snap(&mut s, "removed");
    let mut s = Setup::new(Mode::Install, 1.5, 0);
    (s.now, s.said) = (0.3, explain(Some(replace::BLOCKED), Mode::Install));
    snap(&mut s, "opening");
    s.go(Screen::Failed);
    s.now += 2.0;
    snap(&mut s, "failed");
    (s.place, s.said) = (true, explain(Some(PLACE + replace::DENIED), Mode::Install));
    s.go(Screen::Done);
    s.now += 3.0;
    snap(&mut s, "half");
    spent / n as f64
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Every screen in every language, and in a made-up one that is 40 % longer: nothing loses its end or lies on a button.
    #[test]
    fn every_language_has_room() {
        use crate::words::{self, Lang};
        let mut bad = vec![];
        for l in Lang::ALL.into_iter().chain([Lang::Long]) {
            words::set(l);
            for scale in [1.0, 1.5] {
                let mut screens: Vec<(String, Setup)> = vec![];
                let mut add = |name: String, mode, screen, set: &dyn Fn(&mut Setup)| { let mut s = Setup::new(mode, scale, 0); (s.motion, s.screen) = (false, screen); set(&mut s); screens.push((name, s)); };
                for (had, other, unsure, place) in [(false, false, false, true), (true, true, false, false), (true, false, true, false), (false, false, false, false)] {
                    for screen in [Screen::Ask, Screen::Work, Screen::Done] { add(format!("{screen:?} {had} {other} {unsure} {place}"), Mode::Install, screen, &|s| { (s.had, s.other, s.unsure, s.place) = (had, other, unsure, place); if other || unsure { s.step = Some(1); } }); }
                }
                for screen in [Screen::Ask, Screen::Work, Screen::Done] { add(format!("remove {screen:?}"), Mode::Remove, screen, &|_| {}); }
                for c in 0..20 { let said = explain(Some(PLACE + c), Mode::Install); add(format!("half {c}"), Mode::Install, Screen::Done, &|s| s.said = said); }
                for mode in [Mode::Install, Mode::Remove] { for c in (0..30).map(Some).chain([None, Some(ENTRY_FAILED), Some(FOLDER), Some(0xC000_0005)]) { let said = explain(c, mode); add(format!("failed {c:?}"), mode, Screen::Failed, &|s| s.said = said); } }
                for (name, mut s) in screens {
                    s.render();
                    let at = format!("{l:?} at {scale}, {name}");
                    for c in s.cv.cut.borrow().iter() { bad.push(format!("{at}: cut: {c}")); }
                    let top = s.hits.iter().filter(|h| !matches!(h.1, A::Min) && h.0.y > s.cv.px(H - 90.0)).map(|h| h.0.y as f32 / scale).fold(H, f32::min);
                    if let Some(e) = s.ends.iter().find(|e| **e > top) { bad.push(format!("{at}: a text ends at {e}, a button begins at {top}")); }
                    for (i, (r, a)) in s.hits.iter().enumerate() {
                        if r.and(s.cv.full()) != *r || a == &A::Go && r.x < s.cv.px(PANE) { bad.push(format!("{at}: {a:?} sticks out")); }
                        for (q, b) in &s.hits[..i] { let o = r.and(*q); if o.w > 0 && o.h > 0 { bad.push(format!("{at}: {a:?} lies on {b:?}")); } }
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{} problems:\n{}", bad.len(), bad[..bad.len().min(60)].join("\n"));
    }
    #[test]
    fn the_bar_follows_the_work_and_ends_where_it_should() {
        let mut s = Setup::new(Mode::Install, 1.0, 0);
        s.go(Screen::Work);
        for _ in 0..100 { s.tick(0.05); }
        assert_eq!(s.shown, 0.0, "nothing moves until Windows has said yes");
        s.step = Some(1);
        for _ in 0..100 { s.tick(0.05); }
        assert!(s.shown > 0.25 && s.shown < 0.5 && s.screen == Screen::Work);
        (s.step, s.end) = (Some(4), Some(Some(0)));
        for _ in 0..100 { s.tick(0.05); }
        assert!(s.screen == Screen::Done && s.said.is_empty());
        for (end, screen) in [(None, Screen::Failed), (Some(replace::BLOCKED), Screen::Failed), (Some(0xC000_0005), Screen::Failed), (Some(PLACE + replace::WRITE), Screen::Done)] {
            s.go(Screen::Work);
            (s.step, s.shown, s.end) = (Some(3), 0.8, Some(end));
            for _ in 0..40 { s.tick(0.05); }
            assert!(s.screen == screen && !s.said.is_empty(), "{end:?}");
        }
    }
}
