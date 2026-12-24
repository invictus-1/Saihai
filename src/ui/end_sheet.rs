// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! Before several processes end at once: which ones, and where each program is.
use super::{sheet::Kind, *};

/// Processes of one program in one place.
pub(super) struct Line { pub key: Key, pub title: String, pub place: String, pub n: usize }
/// `keys` is what was asked about and what ends: the list does not follow what starts or ends meanwhile.
pub(super) struct Ends { pub keys: Vec<Key>, name: String, windows: bool, pub list: Vec<Line>, pub top: usize, /** The file they are in the way of, if it was asked from there. */ path: Option<String> }

impl Line {
    pub fn many(&self) -> String { if self.n > 1 { format!("×{}", self.n) } else { String::new() } }
    pub fn said(&self) -> String { words::list(&if self.n > 1 { vec![self.title.clone(), count("{n} processes", self.n, &[]), self.place.clone()] } else { vec![self.title.clone(), self.place.clone()] }) }
}
impl Ends {
    pub fn title(&self) -> String { fill("End {name}?||a program or process, as in End task", &[("name", &self.name)]) }
    pub fn body(&self) -> String { sentences(&[&count("This ends {n} processes.", self.keys.len(), &[]), if self.windows { tr("Windows uses this. Ending it can make the PC unstable or sign you out.") } else { tr("Unsaved work in them is lost.") }]) }
}

impl App {
    pub(super) fn ask_end(&mut self, keys: Vec<Key>, name: String, windows: bool, path: Option<String>) {
        let mut list: Vec<Line> = vec![];
        for k in &keys {
            let title = match self.title(*k) { t if t.is_empty() => fill("Process {id}", &[("id", &k.0)]), t => t };
            let place = self.names.get(k).map(|n| n.file.clone()).filter(|f| !f.is_empty()).unwrap_or_else(|| tr("Windows doesn't say where").into());
            match list.iter_mut().find(|l| l.title == title && l.place.eq_ignore_ascii_case(&place)) { Some(l) => l.n += 1, None => list.push(Line { key: *k, title, place, n: 1 }) }
        }
        self.open_sheet(Kind::End(Ends { keys, name, windows, list, top: 0, path }));
        self.point_item(usize::MAX); // Cancel
    }
    /// Only the button ends anything. A line is there to be read.
    pub(super) fn press_end(&mut self, i: usize) {
        if !matches!(&self.sheet, Some(sheet::Sheet { kind: Kind::End(e), .. }) if i == e.list.len()) { return; }
        let Some(sheet::Sheet { kind: Kind::End(e), .. }) = self.sheet.take() else { return };
        self.finish(&e.keys, e.name);
        if let (Some(p), None) = (e.path, &self.confirm) { self.open_locks(&p); }
    }
    /// As much of a text as fits, without its middle: a place is known by where it begins and by its file.
    pub(super) fn squeezed(&self, s: &str, w: i32) -> String {
        if self.cv.width(F::Body, s) <= w { return s.into(); }
        let c: Vec<char> = s.chars().collect();
        let cut = |n: usize| c[..n / 3].iter().chain(&['…']).chain(&c[c.len() - (n - n / 3)..]).collect::<String>();
        let (mut fits, mut not) = (0, c.len());
        while fits + 1 < not { let mid = (fits + not) / 2; if self.cv.width(F::Body, &cut(mid)) <= w { fits = mid; } else { not = mid; } }
        cut(fits)
    }
    /// For drawings and tests: many programs, some in long folders, one of an unknown place.
    pub fn fake_end(&mut self) {
        let start = now() - 600 * 10_000_000;
        let mut keys = vec![];
        for i in 0..46u32 {
            let k = (5000 + i * 4, start + i as i64);
            let (title, file) = match i {
                0 => ("Game Launcher".into(), "D:\\Games\\Launcher\\launcher.exe".into()),
                1..=12 => ("Launcher Page".into(), "D:\\Games\\Launcher\\bin\\page.exe".into()),
                13 => ("Overlay Helper".into(), String::new()),
                _ => (format!("Tool {}", i - 13), format!("C:\\Program Files\\Example Software\\Shared Components\\Version 12.4.{i}\\Runtime\\Plugins\\tool{}.exe", i - 13)),
            };
            self.names.insert(k, Named { title, file, ..Default::default() });
            keys.push(k);
        }
        self.ask_end(keys, "Game Launcher".into(), false, None);
    }
}
