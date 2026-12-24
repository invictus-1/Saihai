// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! What the window keeps of the network feed.
use super::*;
use crate::net::{Flow, Heard};

#[derive(Default)]
pub struct Net {
    /// Last second's traffic by PID. A process that is not here had none.
    pub(super) procs: Option<HashMap<u32, Flow>>,
    pub(super) total: Option<Flow>,
    at: Option<Instant>,
    /// Everything since counting began.
    sums: HashMap<Key, Flow>,
    admin: bool,
    /// The session Saihai runs in. Programs of other sessions are known to an administrator only.
    session: u32,
    feed: Option<std::sync::mpsc::Sender<()>>,
    /// When the helper was lost. It gets a new one after a while.
    lost: Option<Instant>,
}

/// A megabit a second is 125,000 bytes.
pub(super) fn mbps(b: f64) -> String { let m = b / 125_000.0; fill("{n} Mbps", &[("n", &if m < 0.05 { "0".into() } else if m < 99.95 { num(&format!("{m:.1}")) } else { commas(m.round() as u64) })]) }

impl Net {
    pub(super) fn start(&mut self, w: &Workers) {
        // Nothing is sent while nothing happens, so silence means none.
        if self.at.is_some_and(|a| a.elapsed().as_millis() > 2500) { if let Some(p) = &mut self.procs { p.clear(); } if self.total.is_some() { self.total = Some((0.0, 0.0)); } }
        if self.feed.is_none() && self.lost.is_none_or(|l| l.elapsed().as_secs() >= 10) { (self.feed, self.admin) = (Some(w.net()), crate::replace::elevated()); }
    }
    pub(super) fn stop(&mut self) { if self.feed.is_some() { *self = Net::default(); } }
    /// Returns whether it is the first news: the rest can wait for the next tick.
    pub(super) fn heard(&mut self, h: Heard, sys: &Sys) -> bool {
        if self.feed.is_none() { return false; } // sent before it stopped
        self.take(h, sys)
    }
    fn take(&mut self, h: Heard, sys: &Sys) -> bool {
        self.at = Some(Instant::now());
        match h {
            // Nothing is known now, which is not the same as no traffic.
            Heard::End => { *self = Net { lost: Some(Instant::now()), ..Net::default() }; true }
            Heard::Total(t) => self.total.replace(t).is_none(),
            Heard::Procs(p) => {
                self.sums.retain(|k, _| sys.procs.contains_key(k));
                for k in sys.procs.keys() { if let Some(f) = p.get(&k.0) { let s = self.sums.entry(*k).or_default(); s.0 += f.0; s.1 += f.1; } }
                let me = std::process::id();
                if let Some(p) = sys.procs.values().find(|p| p.key.0 == me) { self.session = p.more.session; }
                self.procs.replace(p).is_none()
            }
        }
    }
    pub fn fake(&mut self, p: HashMap<u32, Flow>, sys: &Sys) {
        let t = p.values().fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
        self.admin = true;
        self.take(Heard::Total(t), sys);
        self.take(Heard::Procs(p), sys);
    }
    /// Zero and unknown are not the same.
    pub(super) fn knows(&self, r: &Row, sys: &Sys) -> bool { self.procs.is_some() && (r.down + r.up > 0.0 || self.sees(r.key, sys)) }
    fn sees(&self, k: Key, sys: &Sys) -> bool { self.admin || self.sums.contains_key(&k) || sys.procs.get(&k).is_some_and(|p| p.more.session == self.session) }
    /// For the Network tab.
    pub(super) fn says(&self, k: Key, sys: &Sys) -> Vec<It> {
        let Some(p) = &self.procs else { return vec![] };
        if !self.sees(k, sys) { return vec![It::Note(tr("Windows only tells an administrator how much this process sends and receives.").into())]; }
        let (now, sum) = (p.get(&k.0).copied().unwrap_or_default(), self.sums.get(&k).copied().unwrap_or_default());
        let part = |b: f64| if b < 52428.0 { fill("{n} KB", &[("n", &(b / 1024.0).ceil())]) } else { size(b as u64) };
        let mut v = vec![It::Say(None, fill("Receiving {down} and sending {up}.", &[("down", &mbps(now.0)), ("up", &mbps(now.1))]))];
        if sum.0 + sum.1 > 0.0 { v.push(It::Note(fill("{down} received and {up} sent since Saihai began counting.", &[("down", &part(sum.0)), ("up", &part(sum.1))]))); }
        v
    }
}
