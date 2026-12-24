// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! The Settings page: taking Task Manager's place, opening the original, administrator rights, theme.
use super::*;
use crate::replace::{self, State};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Set { Replace, Original, Admin, Top, Tray, One, Zoom, Gb, /** CPU, memory or GPU memory, side by side. */ Exact(usize), Theme, Lang }
const ROWS: [Set; 13] = [Set::Replace, Set::Original, Set::Admin, Set::Top, Set::Tray, Set::One, Set::Zoom, Set::Gb, Set::Exact(0), Set::Exact(1), Set::Exact(2), Set::Theme, Set::Lang];
enum Control { Switch(bool), Button(&'static str), None }

#[derive(Default)]
pub struct Settings {
    pub state: State,
    pub admin: bool,
    /// Windows is asking for an administrator.
    pub waiting: bool,
    /** A text's key. */ pub said: &'static str,
    /// When and why the safety check gave Windows' Task Manager its place back, if it was the last to change it.
    pub back: Option<(String, String)>,
    at: usize,
    pub(super) view: R,
    /// The chosen row moved by key: scroll to it.
    follow: bool,
}

/// Why the safety check gave Task Manager its place back. The log is in English, whatever Saihai speaks.
fn reason(why: &str) -> String {
    let code = why.strip_prefix("Saihai failed its test on two checks five minutes apart, the last with code ").and_then(|c| c.strip_suffix('.'));
    if why == "Saihai's file was missing." { tr("Saihai's file was missing.").into() }
    else if let Some(c) = code { fill("Saihai failed its test on two checks five minutes apart, the last with code {code}.", &[("code", &c)]) }
    else { why.into() }
}

impl App {
    pub(super) fn open_settings(&mut self) {
        self.set.said = "";
        // Invented data must not depend on the PC that draws it.
        if self.workers.is_some() { (self.set.state, self.set.admin) = (replace::state(), replace::elevated()); }
        self.look_back();
    }
    /// Only while it is off: once turned on again, that is old news.
    pub(super) fn look_back(&mut self) { self.set.back = if self.workers.is_some() && self.set.state == State::Off { replace::given_back() } else { None }; }
    pub(super) fn settings_key(&mut self, vk: u32) {
        match vk {
            0x26 | 0x25 => { self.set.at = self.set.at.saturating_sub(1); self.set.follow = true; }
            0x28 | 0x27 => { self.set.at = (self.set.at + 1).min(ROWS.len() - 1); self.set.follow = true; }
            0x0D | 0x20 => self.change(ROWS[self.set.at]),
            _ => {}
        }
    }
    pub(super) fn change(&mut self, s: Set) {
        self.set.at = ROWS.iter().position(|r| *r == s).unwrap_or(0);
        if self.set.waiting { return; }
        match s {
            Set::Replace => {
                let Some(w) = &self.workers else { return };
                let on = match self.set.state {
                    State::Off | State::Older => true,
                    State::On => false,
                    State::Other(_) => return,
                    // Only look again: the switch was not shown, so nobody chose on or off.
                    State::Unknown => { self.set.state = replace::state(); self.look_back(); return }
                };
                self.set.waiting = true;
                w.later(move || Msg::Replaced(replace::explain(replace::as_admin(if on { "--replace on" } else { "--replace off" }, true), on)));
            }
            Set::Original => if self.workers.is_some() && !replace::task_manager(false) { self.set.said = key("Windows' Task Manager did not start."); },
            Set::Admin => self.restart_as_admin(),
            Set::Top => { self.top = !self.top; self.after.push(After::Top(self.top)); }
            Set::Tray => self.tray = !self.tray,
            Set::One => { self.one = !self.one; self.arrange(true); }
            Set::Zoom => self.set_zoom(Some(1), true),
            Set::Gb => set_gb(!in_gb()),
            Set::Exact(i) => self.exact[i] = !self.exact[i],
            Set::Theme => self.act(Act::Themes),
            Set::Lang => self.languages(),
        }
    }
    /// Speaks another language at once: with the letters it needs, and everything that was read before said again.
    pub(super) fn set_lang(&mut self, l: Option<words::Lang>) {
        self.lang = l;
        words::speak(l);
        self.cv.set_scale(self.cv.scale);
        self.ask_names();
        self.arrange(true);
        if self.workers.is_some() { self.look_back(); self.tick(); }
        self.after.push(After::Title);
    }
    pub(super) fn restart_as_admin(&mut self) { self.restart_with("--again".into()); }
    pub(super) fn restart_with(&mut self, args: String) {
        if self.set.admin || self.set.waiting { return; }
        let Some(w) = &self.workers else { return };
        self.set.waiting = true;
        w.later(move || Msg::Restarted(replace::as_admin(&args, false).is_some()));
    }

    /// A setting in words, and what changes it.
    fn set_row(&self, s: Set) -> (&'static str, String, Control) {
        match s {
            Set::Replace => match &self.set.state {
                State::Off if self.set.back.is_some() => {
                    let (when, why) = self.set.back.as_ref().unwrap();
                    (tr("Replace Task Manager"), fill("Off since {when}. The safety check gave Windows' Task Manager its place back: {why}", &[("when", when), ("why", &reason(why))]), Control::Switch(false))
                }
                State::Off | State::On => (tr("Replace Task Manager"), tr("Ctrl+Shift+Esc, Ctrl+Alt+Del and the taskbar menu open Saihai. Windows asks for an administrator once. If Saihai ever fails, Windows' Task Manager opens instead.").to_string(), Control::Switch(self.set.state == State::On)),
                State::Older => (tr("Replace Task Manager"), tr("On, but Ctrl+Shift+Esc opens a different build of Saihai than this one.").into(), Control::Button(tr("Use this one"))),
                State::Other(v) if v.is_empty() => (tr("Replace Task Manager"), tr("Another program already does this. Turn it off there first.").into(), Control::None),
                State::Other(v) => (tr("Replace Task Manager"), fill("Another program already does this: {program}. Turn it off there first.", &[("program", v)]), Control::None),
                State::Unknown => (tr("Replace Task Manager"), tr("Windows couldn't check just now. Try again.").into(), Control::Button(tr("Try again"))),
            },
            Set::Original => (tr("Windows' Task Manager"), tr("Opens the original, whenever you want it.").into(), Control::Button(tr("Open"))),
            Set::Admin if self.set.admin => (tr("Administrator rights"), tr("Saihai has them now, until you close it.").into(), Control::None),
            Set::Admin => (tr("Administrator rights"), tr("Needed to end or look inside programs that run as administrator.").into(), Control::Button(tr("Restart with them"))),
            Set::Top => (tr("Always on top"), tr("Keeps Saihai in front of other windows.").into(), Control::Switch(self.top)),
            Set::Tray => (tr("Keep in the notification area"), tr("Closing the window hides Saihai beside the clock, where it does nothing until you open it again.").into(), Control::Switch(self.tray)),
            Set::One => (tr("One list of processes"), tr("Puts whatever uses most at the top, instead of sorting apps, background and Windows apart.").into(), Control::Switch(self.one)),
            Set::Zoom => (tr("Text and button size"), fill("{n}%. Ctrl+Plus and Ctrl+Minus change it on any page, Ctrl+0 sets it back.", &[("n", &self.zoom)]), Control::Button(tr("Change"))),
            Set::Gb => (tr("Memory in GB"), tr("Writes a gigabyte and more as GB: 4.9 GB instead of 5,000 MB. GPU memory too.").into(), Control::Switch(in_gb())),
            Set::Exact(i) => { let say = [[key("Shown as 53%."), key("Shown as 8.5/16.")], [key("Shown as 41%."), key("Shown as 13.1 GB.")], [key("Shown as 21%."), key("Shown as 3.3 GB.")]]; ([tr("Exact CPU total"), tr("Exact memory total"), tr("Exact GPU memory")][i], tr(say[i][self.exact[i] as usize]).into(), Control::Switch(self.exact[i])) }
            Set::Lang => (tr("Language"), self.lang.map_or(tr("Same as Windows"), |l| l.name()).to_string(), Control::Button(tr("Change"))),
            Set::Theme => (tr("Theme"), self.th().name.to_string(), Control::Button(tr("Change"))),
        }
    }
    /// For screen readers: which, name, words, switch, whether the keyboard is on it, and whether nothing can change it.
    pub(super) fn set_rows(&self) -> Vec<(Set, &'static str, String, Option<bool>, bool, bool)> {
        ROWS.into_iter().enumerate().map(|(i, s)| { let (n, about, c) = self.set_row(s); (s, n, if s == Set::Replace && !self.set.said.is_empty() { sentences(&[&about, tr(self.set.said)]) } else { about }, if let Control::Switch(on) = c { Some(on) } else { None }, i == self.set.at, matches!(c, Control::None)) }).collect()
    }
    pub(super) fn point_at(&mut self, s: Set) { self.set.at = ROWS.iter().position(|r| *r == s).unwrap_or(0); self.set.follow = true; }

    pub(super) fn draw_settings(&mut self, r: R) {
        let t = self.th();
        let k1 = self.cv.scale;
        let p = move |v: f32| (v * k1).round() as i32;
        let (p4, p16, lh) = (p(4.0), p(16.0), p(19.0));
        self.cv.fill(R::new(r.x, r.y, r.w, 1), t.line);
        let (left, full) = (r.x + p16, (r.w - p16 * 2).min(p(680.0)));
        let r = R::new(r.x, r.y + 1, r.w, r.h - 1);
        self.set.view = r;
        let top = r.y - self.scroll[7].0 as i32;
        let mut y = top + p(12.0);
        let rad = self.rad(6.0);
        let old = self.cv.clip(r);
        for (i, s) in ROWS.into_iter().enumerate() {
            let wait = self.set.waiting;
            let third = (full - p(16.0)) / 3;
            let (x, w) = if let Set::Exact(i) = s { (left + i as i32 * (third + p(8.0)), third) } else { (left, full) };
            let lines = |a: &App, s: Set| {
                let (name, about, control) = a.set_row(s);
                let side = match &control { Control::Switch(_) => p(34.0), Control::Button(b) => a.cv.width(F::Body, b) + p(28.0), Control::None => 0 };
                (a.cv.wrap(F::Bold, name, w - side - p16 * 3, 3), a.cv.wrap(F::Body, &about, w - side - p16 * 3, 6), control, side)
            };
            let (name, about, control, side) = lines(self, s);
            // The three beside each other are as high as the highest of them.
            let most = |f: fn(&(Vec<String>, Vec<String>, Control, i32)) -> usize, own: usize| if let Set::Exact(_) = s { (0..3).map(|i| f(&lines(self, Set::Exact(i)))).max().unwrap_or(own) } else { own } as i32;
            let (rows, words) = (most(|l| l.0.len(), name.len()), most(|l| l.1.len(), about.len()));
            let said = if s == Set::Replace { if wait { tr("Waiting for Windows to ask you…") } else { tr(self.set.said) } } else { "" };
            let said = if said.is_empty() { Vec::new() } else { self.cv.wrap(F::Body, said, w - side - p16 * 3, 6) };
            let h = p(12.0) * 2 + lh * (rows + words + said.len() as i32) + p4;
            let b = R::new(x, y, w, h);
            let hot = self.hit(b.and(r), Act::Set(s)) && !matches!(control, Control::None);
            self.cv.boxed(b, rad, if hot { t.surface_raised } else { t.bg }, if i == self.set.at { t.focus } else { t.line });
            let mut ty = y + p(12.0);
            for l in &name { self.cv.text(F::Bold, R::new(x + p16, ty, w - side - p16 * 3, lh), t.ink, l); ty += lh; }
            ty += p4 + (rows - name.len() as i32) * lh;
            for l in &about { self.cv.text(F::Body, R::new(x + p16, ty, w - side - p16 * 3, lh), t.ink_muted, l); ty += lh; }
            for l in &said { self.cv.text(F::Body, R::new(x + p16, ty, w - side - p16 * 3, lh), t.accent_ink, l); ty += lh; }
            match control {
                Control::Switch(on) => self.draw_switch(R::new(b.right() - p16 - side, y + p(14.0), side, p(18.0)), on),
                Control::Button(label) => {
                    let c = R::new(b.right() - p16 - side, y + (h - p(30.0)) / 2, side, p(30.0));
                    self.cv.boxed(c, rad, t.surface_raised, t.line_strong);
                    self.bevel(c);
                    self.cv.text_c(F::Body, c, t.ink, label);
                }
                Control::None => {}
            }
            if i == self.set.at && std::mem::take(&mut self.set.follow) { let s = &mut self.scroll[7]; s.1 = s.1.min((y - top - p(12.0)) as f32).max((y + h - top + p(12.0) - r.h) as f32); }
            if !matches!(s, Set::Exact(0 | 1)) { y += h + p(8.0); }
        }
        self.cv.unclip(old);
        self.scroll[7].2 = y - top + p(4.0);
        self.bound();
        self.draw_scroll(7);
    }
}
