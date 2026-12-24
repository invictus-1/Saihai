// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! What's locking this? Opened by right-clicking a file or folder in Windows.
use super::{sheet::Kind, *};
use crate::{locks::{find, fit, Found, Why, ASK}, replace};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Press { End, Again, Admin, Close }
/// One program, with all its processes that are in the way.
pub(super) struct Lock { pub keys: Vec<Key>, exe: String, /** One of the things it uses, from the folder on. */ path: String, n: usize, /** Whether Windows needs it. */ windows: bool }
pub(super) struct Locks { path: String, /** Which question this is, so that an old answer is not taken for a new one. */ ask: u32, busy: bool, found: Found, pub list: Vec<Lock>, pub top: usize, admin: bool }

impl Lock {
    pub fn what(&self) -> String { if self.n > 1 { count("{path} and {n} more||files", self.n - 1, &[("path", &self.path)]) } else { self.path.clone() } }
    pub fn many(&self) -> String { if self.keys.len() > 1 { count("{n} processes", self.keys.len(), &[]) } else { String::new() } }
}
impl Locks {
    pub fn title(&self) -> String { fill("What's locking {name}?", &[("name", &split(&self.path).1)]) }
    pub fn body(&self) -> &'static str {
        let more = self.found.hidden && !self.admin;
        tr(match self.found.why {
            _ if self.busy => key("Looking…"),
            Why::Failed => key("Saihai could not look at this one. It looks at files and folders on this PC's own drives."),
            Why::Gone => key("It is no longer there."),
            _ if !self.list.is_empty() && more => key("These programs use it. Close them, then try again. Programs with administrator rights may use it too, and only an administrator can look into those."),
            _ if !self.list.is_empty() => key("These programs use it. Close them, then try again. Choose one to see it in the list."),
            Why::Denied => key("No program was found using it, but this account is not allowed to delete it. An administrator may be."),
            Why::Held => key("Something uses it, but Windows does not say what. It may be a driver or an antivirus program. Try again in a moment, or after a restart."),
            Why::Free if more => key("No program was found using it. Programs with administrator rights may be, and only an administrator can look into those."),
            Why::Free => key("Nothing. No program uses it."),
        })
    }
    /// Those Saihai offers to end. Windows' own are left to the list, one at a time.
    fn ends(&self) -> Vec<&Lock> { self.list.iter().filter(|l| !l.windows).collect() }
    /// From right to left; the last one closes.
    pub fn presses(&self) -> Vec<(Press, String)> {
        let mut v = vec![];
        if !self.busy {
            let n = self.ends().len();
            if n > 0 { v.push((Press::End, count("End {n} programs…", n, &[]))); }
            v.push((Press::Again, tr("Look again").into()));
            if !self.admin && (self.found.hidden || self.found.why == Why::Denied) { v.push((Press::Admin, tr("As administrator").into())); }
        }
        v.push((Press::Close, tr("Close").into()));
        v
    }
}

impl App {
    pub fn open_locks(&mut self, path: &str) {
        thread_local! { static ASKS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) }; }
        let Some(w) = &self.workers else { return };
        let ask = ASKS.get() + 1;
        ASKS.set(ask);
        let good = fit(path);
        let mut l = Locks { path: good.clone().unwrap_or_else(|| path.chars().filter(|c| !c.is_control()).take(300).collect()), ask, busy: good.is_some(), found: Found::default(), list: vec![], top: 0, admin: replace::elevated() };
        match good { Some(p) => w.later(move || Msg::Locks(ask, find(&p))), None => l.found.why = Why::Failed }
        self.open_sheet(Kind::Locks(l));
    }
    pub(super) fn got_locks(&mut self, ask: u32, f: Found) {
        // A program may have started since the last look.
        if self.workers.is_some() && f.uses.iter().any(|u| !self.sys.procs.contains_key(&u.key)) { self.tick(); }
        let Some(mut s) = self.sheet.take() else { return };
        if let Kind::Locks(l) = &mut s.kind { if l.ask == ask { self.fill_locks(l, f); } }
        self.sheet = Some(s);
    }
    fn fill_locks(&self, l: &mut Locks, f: Found) {
        (l.busy, l.top, l.list) = (false, 0, vec![]);
        for u in &f.uses {
            let Some(p) = self.sys.procs.get(&u.key) else { continue };
            // Each service host is a different thing.
            if let Some(o) = l.list.iter_mut().find(|o| o.exe == p.exe && !p.exe.eq_ignore_ascii_case("svchost.exe")) { o.keys.push(u.key); o.n = o.n.max(u.n); continue; }
            let path = u.path.get(l.path.len() + 1..).filter(|_| u.path.get(..l.path.len()).is_some_and(|a| a.eq_ignore_ascii_case(&l.path))).map_or_else(|| if f.folder { tr("the folder itself").into() } else { String::new() }, String::from);
            l.list.push(Lock { keys: vec![u.key], exe: p.exe.clone(), path, n: u.n, windows: false });
        }
        for o in &mut l.list { o.windows = o.exe.eq_ignore_ascii_case("explorer.exe") || o.keys.iter().any(|k| k.0 == self.me || self.group_of(*k) == Group::Windows); }
        l.list.sort_by_cached_key(|o| (o.windows, o.exe.to_lowercase()));
        l.found = f;
    }
    pub(super) fn lock_title(&self, l: &Lock) -> String { let t = self.title(l.keys[0]); if t.is_empty() { l.exe.clone() } else { t } }
    pub(super) fn press_lock(&mut self, i: usize) {
        let Some(sheet::Sheet { kind: Kind::Locks(l), .. }) = &self.sheet else { return };
        if let Some(o) = l.list.get(i) { let (k, t) = (o.keys[0], self.lock_title(o)); return self.show_one(k, t); }
        let path = l.path.clone();
        match l.presses().get(i - l.list.len()).map(|p| p.0) {
            Some(Press::Again) => self.open_locks(&path),
            Some(Press::Admin) => { self.sheet = None; let safe = fit(&path); if let Some(p) = safe { self.restart_with(format!("--again {ASK} \"{p}\"")); } }
            Some(Press::End) => {
                let v = l.ends();
                let keys: Vec<Key> = v.iter().flat_map(|o| o.keys.clone()).collect();
                let names: Vec<String> = v.iter().map(|o| self.lock_title(o)).collect();
                let name = if let [one] = &names[..] { one.clone() } else { count("{n} programs", names.len(), &[]) };
                if keys.len() > 1 { return self.ask_end(keys, name, false, Some(path)); }
                let body = tr("Unsaved work is lost, so close it yourself if you can.").to_string();
                self.sheet = None;
                self.confirm = Some(Confirm { title: fill("End {name}?||a program or process, as in End task", &[("name", &name)]), body, verb: tr("End||a program"), what: What::EndLocks(keys, name, path), yes: false });
            }
            _ => self.sheet = None,
        }
    }
    /// For drawings and tests.
    pub fn fake_locks(&mut self, path: &str, found: Found) {
        let mut l = Locks { path: path.into(), ask: 0, busy: false, found: Found::default(), list: vec![], top: 0, admin: false };
        self.fill_locks(&mut l, found);
        self.open_sheet(Kind::Locks(l));
    }
}
