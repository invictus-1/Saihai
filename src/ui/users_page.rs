// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! The Users page: who is signed in, what their programs use, and signing someone out.
//! It is the process list again, gathered by person.
use super::*;
use crate::users::{self, User};

#[derive(Default)]
pub struct Users {
    pub all: Vec<User>,
    pub(super) loaded: bool,
    asking: bool,
    /// The session of the chosen person. While there is one, no process is chosen.
    pub(super) sel: Option<u32>,
    pub(super) shut: HashSet<u32>,
}

impl App {
    pub(super) fn load_users(&mut self) {
        let Some(w) = &self.workers else { return };
        if !std::mem::replace(&mut self.users.asking, true) { w.later(|| Msg::Users(users::list())); }
    }
    pub fn got_users(&mut self, mut v: Vec<User>) {
        v.sort_by_key(|u| (!u.me, !u.active, u.called().to_lowercase()));
        if self.users.sel.is_some_and(|s| !v.iter().any(|u| u.session == s)) { self.users.sel = None; }
        (self.users.all, self.users.loaded, self.users.asking) = (v, true, false);
    }
    pub(super) fn user(&self) -> Option<&User> { if self.page != Page::Users { return None; } let s = self.users.sel?; self.users.all.iter().find(|u| u.session == s) }
    pub(super) fn pick_user(&mut self, s: u32) { if self.users.sel != Some(s) { (self.users.sel, self.sel) = (Some(s), None); self.scroll[1] = (0.0, 0.0, 0); } }
    pub(super) fn twist_user(&mut self, s: u32) { if !self.users.shut.remove(&s) { self.users.shut.insert(s); } self.arrange(true); }
    /// The processes of one person's session, and the topmost among them.
    pub(super) fn session(&self, s: u32) -> (Vec<Key>, Vec<Key>) {
        let mine: HashSet<Key> = self.sys.procs.values().filter(|p| p.key.0 != 0 && p.more.session == s).map(|p| p.key).collect();
        let below: HashSet<Key> = self.tree.kids.iter().filter(|k| mine.contains(k.0)).flat_map(|k| k.1.iter().copied()).collect();
        let top = mine.iter().filter(|k| !below.contains(k)).copied().collect();
        (mine.into_iter().collect(), top)
    }
    pub(super) fn users_line(&self) -> String { count("{n} people signed in", self.users.all.len(), &[]) }

    /// Both ask first: one closes programs, the other takes the screen away.
    pub(super) fn leave(&mut self, out: bool) {
        let Some(u) = self.user() else { return };
        let (who, s) = (u.called().to_string(), u.session);
        let (title, body) = match (out, u.me) {
            (true, true) => (tr("Sign out?").into(), tr("Everything you have open closes, Saihai too. Unsaved work is lost.").to_string()),
            (true, _) => (fill("Sign {name} out?", &[("name", &who)]), tr("Everything they have open closes. Their unsaved work is lost.").into()),
            (_, true) => (tr("Disconnect?").into(), tr("You go to the sign-in screen. Your programs keep running, and are there when you sign in again.").into()),
            _ => (fill("Disconnect {name}?", &[("name", &who)]), tr("They lose the screen. Their programs keep running, and are there when they sign in again.").into()),
        };
        self.confirm = Some(Confirm { title, body, verb: if out { tr("Sign out") } else { tr("Disconnect||a person's session") }, what: What::Leave(s, out), yes: false });
    }
    pub(super) fn left(&mut self, s: u32, out: bool) {
        if self.workers.is_none() { return; } // invented people
        match users::leave(s, out) {
            0 => self.load_users(),
            5 if !crate::replace::elevated() => self.confirm = Some(Confirm { title: tr("Restart as administrator?").into(), body: tr("Only an administrator can do this to someone else. Windows will ask you.").into(), verb: tr("Restart"), what: What::Admin, yes: false }),
            e => self.say(fill("Windows refused it (error {code}).", &[("code", &e)])),
        }
    }

    pub(super) fn draw_user(&mut self, r: R, i: usize, row: &Row) {
        let Some(u) = self.users.all.get(i).cloned() else { return };
        let t = self.th();
        let (p3, p6, p8, p12) = (self.cv.px(3.0), self.cv.px(6.0), self.cv.px(8.0), self.cv.px(12.0));
        let sel = self.users.sel == Some(u.session);
        let hot = self.hit(r.and(self.table), Act::User(u.session));
        self.cv.fill(r, if sel { t.accent_soft } else if hot { t.surface_raised } else { t.surface });
        let side = self.beside(Table::Users, r);
        for (c, cr) in self.cols(Table::Users, r) {
            match c {
                Col::Name => {
                    let x = r.x + self.cv.px(10.0);
                    let hot = self.hit(R::new(x, r.y, self.cv.px(18.0), r.h).and(self.table), Act::UserTwist(u.session));
                    self.cv.icon(if row.open { ic::DOWN } else { ic::RIGHT }, x + p3, r.y + (r.h - p12) / 2, p12, if hot { t.ink } else { t.ink_muted });
                    let (s, x) = (self.icon_px(), x + self.cv.px(20.0));
                    self.cv.icon(ic::USER, x, r.y + (r.h - s) / 2, s, t.accent_ink);
                    let x = x + s + p8;
                    let w = self.cv.text(F::Bold, R::new(x, r.y, cr.right() - x - p6, r.h), t.ink, u.called());
                    self.cv.text(F::Body, R::new(x + w + p6, r.y, (cr.right() - x - w - p6 * 2).max(0), r.h), t.ink_muted, &format!("({})", row.kids));
                }
                _ => {
                    let old = self.cv.clip(side);
                    if c == Col::Status { self.cv.text(F::Body, R::new(cr.x + p8, cr.y, cr.w - p8 * 2, cr.h), t.ink_muted, tr(u.status())); } else if matches!(c, Col::Cpu | Col::Mem | Col::Io | Col::Net | Col::Down | Col::Up | Col::Gpu | Col::GpuMem | Col::GpuLent | Col::Threads | Col::Handles) { self.draw_cell(row, c, cr); }
                    self.cv.unclip(old);
                }
            }
        }
        if sel { self.cv.fill(R::new(r.x, r.y, p3, r.h), t.accent); }
    }
    /// Deep mode: the chosen person.
    pub(super) fn draw_person(&mut self, r: R) {
        let Some(u) = self.user().cloned() else { return };
        let t = self.th();
        let p16 = self.cv.px(16.0);
        self.cv.fill(r, t.bg);
        self.cv.fill(R::new(r.x, r.y, 1, r.h), t.line);
        self.cv.text(F::Title, R::new(r.x + p16, r.y + self.cv.px(6.0), r.w - p16 * 2, self.cv.px(22.0)), t.ink, u.called());
        self.cv.text(F::Small, R::new(r.x + p16, r.y + self.cv.px(28.0), r.w - p16 * 2, self.cv.px(18.0)), t.ink_muted, if u.me { tr("This is you") } else { tr("Someone else") });
        self.cv.fill(R::new(r.x, self.side.y - 1, r.w, 1), t.line);
        let mut v = vec![];
        if u.since > 0 { v.push(It::Say(None, fill("Signed in {when}.||when: like 3 hours ago", &[("when", &ago((now() - u.since) / 10_000_000))]))); }
        v.push(It::Say(None, match (u.active, u.locked) { (false, _) => tr("Disconnected: their programs run on without a screen."), (_, true) => tr("The screen is locked."), _ if u.remote => tr("Using this PC from another one."), _ => tr("Using this PC directly.") }.into()));
        let keys = self.session(u.session).0;
        let mut by: HashMap<String, u64> = HashMap::new();
        for k in &keys { *by.entry(self.title(*k)).or_default() += self.sys.procs[k].mem; }
        let mut by: Vec<_> = by.into_iter().collect();
        by.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        v.push(It::Head(tr("Using the most memory").into()));
        for (n, m) in by.into_iter().take(8) { v.push(It::Two(n, share(m, keys.iter().map(|k| self.sys.procs[k].mem).sum()), size(m))); }
        v.push(It::Head(tr("Session").into()));
        v.push(It::Kv(tr("Number||of a session"), u.session.to_string(), false));
        for (l, s) in [(tr("Account"), if u.domain.is_empty() { String::new() } else { format!("{}\\{}", u.domain, u.name) }), (tr("Connects from"), u.from.clone()), (tr("Signed in||since when"), if u.since > 0 { clock(u.since) } else { String::new() })] { if !s.is_empty() { v.push(It::Kv(l, s, false)); } }
        self.draw_items(v, None);
        self.draw_scroll(1);
    }
}
fn share(a: u64, all: u64) -> String { let p = a as f64 * 100.0 / all.max(1) as f64; if p < 1.0 { tr("Under 1% of what they use").into() } else { fill("{percent} of what they use", &[("percent", &percent(p, 0))]) } }
