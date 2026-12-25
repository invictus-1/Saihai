// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! What Saihai says, in the language of whoever reads it. The English text is the key; a missing translation stays
//! English. `lang/*.json` hold the rest, build.rs turns them into tables, `words_list.rs` finds every key and checks them.
//!
//! In a key, `{n}` is a place to fill, and what follows `||` is a hint for translators that nobody sees.
use std::fmt::Display;

mod tables { include!(concat!(env!("OUT_DIR"), "/words.rs")); }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En, De, Es, Ru, Zh, Ja, Ko,
    /// Made up, for tests of the room: every text 40 % longer.
    #[cfg(test)]
    Long,
}
impl Lang {
    /// As Settings lists them.
    pub const ALL: [Self; 7] = [Self::En, Self::De, Self::Es, Self::Ru, Self::Zh, Self::Ja, Self::Ko];
    pub fn tag(self) -> &'static str { ["en", "de", "es", "ru", "zh", "ja", "ko", "long"][self as usize] }
    /// Its own name, the same in every language.
    pub fn name(self) -> &'static str { ["English", "Deutsch", "Español", "Русский", "中文", "日本語", "한국어", "Long"][self as usize] }
    /// `de`, `de-AT` or `zh_Hans_CN`. None if Saihai doesn't speak it.
    pub fn from_tag(tag: &str) -> Option<Self> {
        let first = tag.split(['-', '_', '.']).next().unwrap_or("");
        Self::ALL.into_iter().find(|l| l.tag().eq_ignore_ascii_case(first))
    }
    /// The language Windows itself is shown in.
    pub fn from_windows() -> Self {
        #[link(name = "kernel32")]
        extern "system" { fn GetUserDefaultUILanguage() -> u16; }
        Self::from_id(unsafe { GetUserDefaultUILanguage() })
    }
    /// The lower ten bits are the language, the others where it's spoken.
    fn from_id(id: u16) -> Self { match id & 0x3ff { 0x07 => Self::De, 0x0a => Self::Es, 0x19 => Self::Ru, 0x04 => Self::Zh, 0x11 => Self::Ja, 0x12 => Self::Ko, _ => Self::En } }
    fn table(self) -> &'static [(&'static str, &'static [&'static str])] { tables::ALL.get(self as usize).copied().unwrap_or_default() }
    /// How many forms a counted thing has, and which one belongs to `n`.
    #[cfg(test)]
    pub fn forms(self) -> usize { match self { Self::Ru => 3, Self::Zh | Self::Ja | Self::Ko => 1, _ => 2 } }
    fn form(self, n: u64) -> usize {
        match self {
            Self::Ru if n % 10 == 1 && n % 100 != 11 => 0,
            Self::Ru if (2..=4).contains(&(n % 10)) && !(12..=14).contains(&(n % 100)) => 1,
            Self::Ru => 2,
            Self::Zh | Self::Ja | Self::Ko => 0,
            _ => (n != 1) as usize,
        }
    }
}

#[cfg(not(test))]
mod now {
    use super::Lang;
    use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
    static NOW: AtomicU8 = AtomicU8::new(0);
    pub fn set(l: Lang) { NOW.store(l as u8, Relaxed); }
    pub fn lang() -> Lang { Lang::ALL.get(NOW.load(Relaxed) as usize).copied().unwrap_or(Lang::En) }
}
/// Tests run side by side, so each has its own.
#[cfg(test)]
mod now {
    use super::Lang;
    use std::cell::Cell;
    thread_local!(static NOW: Cell<Lang> = const { Cell::new(Lang::En) });
    pub fn set(l: Lang) { NOW.set(l); }
    pub fn lang() -> Lang { NOW.get() }
}
pub use now::{lang, set};

/// The language that was chosen, or else the one of Windows.
pub fn speak(chosen: Option<Lang>) { set(chosen.unwrap_or_else(Lang::from_windows)); }

/// What is shown of a key in English.
fn plain(key: &str) -> &str { key.split_once("||").map_or(key, |(text, _)| text) }
fn forms(l: Lang, key: &str) -> Option<&'static [&'static str]> { let t = l.table(); t.binary_search_by(|e| e.0.cmp(key)).ok().map(|i| t[i].1) }

/// Marks a text that is translated later, where it's shown. So the list of all of them has it.
pub const fn key(text: &'static str) -> &'static str { text }
pub fn tr(key: &'static str) -> &'static str {
    let l = lang();
    #[cfg(test)]
    if l == Lang::Long { let text = long(plain(key)); heard(text); return text; }
    let text = match forms(l, key) { Some([one]) => one, _ => plain(key) };
    // One that came in a variable without its hint would stay English and nobody would see it. Kinds of memory have no small letters.
    #[cfg(test)]
    assert!(l == Lang::En || forms(l, key).is_some() || !key.contains(|c: char| c.is_lowercase()), "{l:?} has no {key:?}");
    #[cfg(test)]
    heard(text);
    text
}
/// `fill("End {name}?", &[("name", &name)])`
pub fn fill(key: &'static str, with: &[(&str, &dyn Display)]) -> String { put(tr(key), with) }
/// `count("{n} processes", 3, &[])`: `{n}` is the number, and the form fits it.
pub fn count(key: &'static str, n: usize, with: &[(&str, &dyn Display)]) -> String {
    let l = lang();
    let of = |l: Lang| forms(l, key).and_then(|f| f.get(l.form(n as u64)).or(f.last()).copied());
    let text = of(l).or_else(|| of(Lang::En)).unwrap_or_else(|| plain(key));
    #[cfg(test)]
    let text = if l == Lang::Long { long(text) } else { text };
    // One given by hand comes first.
    let written = whole(n as u64);
    let mut all = with.to_vec();
    all.push(("n", &written));
    put(text, &all)
}
/// Fills the places of a text. What is put in is never looked at again, a program may be called `{n}`.
fn put(text: &str, with: &[(&str, &dyn Display)]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(text.len() + 32);
    let mut rest = text;
    while let Some(at) = rest.find('{') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        match rest.find('}').and_then(|end| Some((end, with.iter().find(|w| w.0 == &rest[1..end])?))) {
            Some((end, w)) => { let _ = write!(out, "{}", w.1); rest = &rest[end + 1..]; }
            None => { out.push('{'); rest = &rest[1..]; }
        }
    }
    out.push_str(rest);
    #[cfg(test)]
    heard(&out);
    out
}

#[cfg(test)]
thread_local!(static HEARD: std::cell::RefCell<std::collections::HashSet<String>> = Default::default());
#[cfg(test)]
fn heard(text: &str) { HEARD.with(|h| h.borrow_mut().insert(text.into())); }
/// Whether this is something Saihai says, and not a name or a path of someone else's.
#[cfg(test)]
pub fn ours(text: &str) -> bool { HEARD.with(|h| h.borrow().contains(text)) }

/// A number written the English way, 1,234.5, in this language's.
pub fn num(english: &str) -> String {
    let (thousand, point) = match lang() { Lang::De | Lang::Es => ('.', ','), Lang::Ru => ('\u{a0}', ','), _ => return english.into() };
    english.chars().map(|c| match c { ',' => thousand, '.' => point, c => c }).collect()
}
/// A whole number with its thousands apart.
pub fn whole(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + 6);
    for (i, c) in s.chars().enumerate() { if i > 0 && (s.len() - i) % 3 == 0 { out.push(','); } out.push(c); }
    num(&out)
}
/// 53% or 53,2 %.
pub fn percent(v: f64, digits: usize) -> String { fill("{n}%", &[("n", &num(&format!("{v:.digits$}")))]) }
/// Whole sentences, one after the other. Those left empty don't count.
pub fn sentences(all: &[&str]) -> String { all.iter().copied().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(if matches!(lang(), Lang::Zh | Lang::Ja) { "" } else { " " }) }
/// Things one after the other in a sentence.
pub fn list(all: &[String]) -> String { all.join(tr(", ||between things in a list")) }
/// A shortcut as the keys are called on that language's keyboard: Strg+D.
pub fn keys(shortcut: &str) -> String {
    shortcut.split('+').map(|k| match k { "Ctrl" => tr("Ctrl||key"), "Shift" => tr("Shift||key"), "Enter" => tr("Enter||key"), "Space" => tr("Space||key"), "Del" => tr("Del||key"), "Esc" => tr("Esc||key"), "Left" => tr("Left||arrow key"), "Right" => tr("Right||arrow key"), "Comma" => tr("Comma||key"), k => k }).collect::<Vec<_>>().join("+")
}

/// Made up: 40 % longer, with the places as they are.
#[cfg(test)]
fn long(text: &'static str) -> &'static str {
    use std::{collections::HashMap, sync::Mutex};
    static MADE: Mutex<Option<HashMap<&'static str, &'static str>>> = Mutex::new(None);
    let mut made = MADE.lock().unwrap_or_else(|e| e.into_inner());
    made.get_or_insert_with(HashMap::new).entry(text).or_insert_with(|| {
        // Units and what stands between things stay: no language writes those longer.
        if text.chars().filter(|c| c.is_alphabetic()).count() < 4 || text.starts_with("{n} ") && text.len() < 9 { return text; }
        let more = (text.chars().count() * 2).div_ceil(5);
        // In words of a usual length, and before the last sign, so it still ends like a sentence.
        let tail: String = "xxxxxx ".chars().cycle().take(more).collect();
        let cut = text.trim_end_matches(['.', '?', ':', '!', '…']).len();
        Box::leak(format!("{}{}{}", &text[..cut], tail.trim_end(), &text[cut..]).into_boxed_str())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn languages_are_found() {
        for (tag, l) in [("de-AT", Some(Lang::De)), ("zh-TW", Some(Lang::Zh)), ("zh_Hans_CN", Some(Lang::Zh)), ("KO", Some(Lang::Ko)), ("en-GB", Some(Lang::En)), ("pt-BR", None), ("", None), ("deu", None)] { assert_eq!(Lang::from_tag(tag), l, "{tag}"); }
        // en-US, de-AT, es-MX, ru-RU, zh-CN, zh-TW, ja-JP, ko-KR, pt-BR
        for (id, l) in [(0x0409, Lang::En), (0x0c07, Lang::De), (0x080a, Lang::Es), (0x0419, Lang::Ru), (0x0804, Lang::Zh), (0x0404, Lang::Zh), (0x0411, Lang::Ja), (0x0412, Lang::Ko), (0x0416, Lang::En)] { assert_eq!(Lang::from_id(id), l, "{id:x}"); }
    }
    #[test]
    fn russian_counts_by_the_last_digits() {
        assert_eq!([1, 21, 101, 2, 4, 22, 0, 5, 11, 12, 14, 111, 112].map(|n| Lang::Ru.form(n)), [0, 0, 0, 1, 1, 1, 2, 2, 2, 2, 2, 2, 2]);
        assert_eq!([0, 1, 2].map(|n| Lang::De.form(n)), [1, 0, 1]);
        assert_eq!([0, 1, 2].map(|n| Lang::Ja.form(n)), [0, 0, 0]);
    }
    #[test]
    fn places_are_filled_once() {
        assert_eq!(put("{a} of {b}, {c}", &[("a", &"{b}"), ("b", &2)]), "{b} of 2, {c}");
        assert_eq!(put("100 { {}", &[]), "100 { {}");
        assert_eq!(fill("Open||button", &[]), "Open");
        assert_eq!(count("{n} made-up things", 3000, &[]), "3,000 made-up things");
    }
    #[test]
    fn numbers_and_keys_are_written_each_languages_way() {
        assert_eq!((num("1,234.5"), whole(98412), whole(7)), ("1,234.5".into(), "98,412".into(), "7".into()));
        set(Lang::De);
        assert_eq!((num("1,234.5"), whole(98412), keys("Ctrl+Shift+Esc"), keys("Alt+V")), ("1.234,5".into(), "98.412".into(), "Strg+Umschalt+Esc".into(), "Alt+V".into()));
        set(Lang::Ru);
        assert_eq!(num("1,234.5"), "1\u{a0}234,5");
        set(Lang::Ja);
        assert_eq!((num("1,234.5"), sentences(&["あ。", "", "い。"])), ("1,234.5".into(), "あ。い。".into()));
    }
    #[test]
    fn a_long_language_for_tests() {
        set(Lang::Long);
        let text = fill("Couldn't end {name}.", &[("name", &"a")]);
        assert!(text.starts_with("Couldn't end a") && text.ends_with("x.") && text.len() > 20, "{text}");
    }
}
