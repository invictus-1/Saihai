// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! GPU use of each process, from Windows' own counters. They cover every user's processes without administrator
//! rights, and one reading takes about a millisecond. Only read while a GPU column is showing.
use std::{collections::{HashMap, HashSet}, ptr::null, sync::mpsc, time::Instant};
use crate::words::{fill, tr};
use windows_sys::{core::GUID, Win32::{Foundation::{ERROR_NOT_ENOUGH_MEMORY, HANDLE}, System::Performance::*}};

#[derive(Clone, Default, Debug)]
pub struct Use { /** Of its busiest engine, in percent. */ pub busy: f32, pub engine: String, /** On the card, or what Windows lends a card without memory of its own. */ pub mem: u64, /** What Windows lends it besides, out of the PC's memory, once the card is full. */ pub lent: u64 }
#[derive(Default)]
pub struct Gpus { /** The busiest engine of the chosen GPU, or of any, in percent. */ pub busy: f32, /** Of the chosen GPU, or the one with the most memory, or of all: in use, and in all. */ pub memory: (u64, u64), /** What Windows lends that GPU besides. */ pub lent: u64, /** Which card `busy` and `memory` are of, by the names of the Performance page. Empty when there is only one, or they are of all. */ pub cards: [String; 2], /** Every card there is. */ pub all: Vec<Card>, pub procs: HashMap<u32, Use>, pub held: Vec<Held> }
/// Who holds a card's memory. `id` is what the Performance page knows the card by.
#[derive(Default)]
pub struct Held { pub id: String, pub used: u64, /** Of each process: what it surely holds, and what Windows ever gave it, some of it long given back. */ pub by: HashMap<u32, (u64, u64)> }

/// A card, known again after a restart: its name, and which one it is of those with the same name. Windows gives it a new number each time.
#[derive(Clone, PartialEq, Debug)]
pub struct Card { pub name: String, pub nth: usize }
/// Which card a column is about.
#[derive(Clone, Default, PartialEq, Debug)]
pub enum Pick { /** The busiest one, or the one with the most memory. */ #[default] Auto, All, One(Card) }
impl Pick {
    pub fn load(v: &str) -> Pick {
        match v {
            "all" => Pick::All,
            v => v.split_once(',').and_then(|(n, name)| Some(Pick::One(Card { name: name.into(), nth: n.parse().ok()? }))).unwrap_or_default(),
        }
    }
    pub fn save(&self) -> String { match self { Pick::Auto => "auto".into(), Pick::All => "all".into(), Pick::One(c) => format!("{},{}", c.nth, c.name) } }
    /// The place of the chosen card. None while it is not there: then it is as if nothing was chosen.
    pub fn place(&self, all: &[Card]) -> Option<usize> { match self { Pick::One(c) if all.len() > 1 => all.iter().position(|a| a == c), _ => None } }
}
fn numbered(names: impl Iterator<Item = String>) -> Vec<Card> {
    let mut out: Vec<Card> = vec![];
    for name in names { let nth = out.iter().filter(|c| c.name == name).count(); out.push(Card { name, nth }); }
    out
}

/// Reads whenever asked, for the cards that are asked for: of the GPU column and of the memory column. On a thread of its own, because a driver may take its time to answer.
pub fn start(send: impl Fn(Gpus) + Send + 'static) -> mpsc::Sender<[Pick; 2]> {
    let (tx, rx) = mpsc::channel::<[Pick; 2]>();
    let _ = std::thread::Builder::new().spawn(move || {
        let mut r: Option<Reader> = None;
        while let Ok(mut want) = rx.recv() {
            while let Ok(w) = rx.try_recv() { want = w; }
            if let Some(g) = r.get_or_insert_with(Reader::new).read(&want) { send(g); }
        }
    });
    tx
}

struct Reader { engines: Option<HANDLE>, memory: [Option<HANDLE>; 3], cards: Vec<crate::perf::Gpu>, /** Seen in the counters, but not a card that draws. */ others: HashSet<(u32, u32)>, buf: Vec<u64>, last: HashMap<String, u64>, at: Option<Instant> }

/// A query for one counter of every instance of a set.
fn query(set: u128, counter: u32) -> Option<HANDLE> {
    #[repr(C)]
    struct Id(PERF_COUNTER_IDENTIFIER, [u16; 4]);
    unsafe {
        let mut h = std::mem::zeroed();
        if PerfOpenQueryHandle(null(), &mut h) != 0 { return None; }
        let mut id = Id(PERF_COUNTER_IDENTIFIER { CounterSetGuid: GUID::from_u128(set), Status: 0, Size: size_of::<Id>() as u32, CounterId: counter, InstanceId: !0, Index: 0, Reserved: 0 }, [42, 0, 0, 0]); // *
        let ok = PerfAddCounters(h, &mut id as *mut _ as *mut _, size_of::<Id>() as u32) == 0 && id.0.Status == 0;
        if !ok { PerfCloseQueryHandle(h); }
        ok.then_some(h)
    }
}

/// Places in `Reader::memory`: what Windows lends, and what it calls Dedicated Usage.
const LENT: usize = 1;
const GIVEN: usize = 2;

impl Reader {
    fn new() -> Reader {
        // "GPU Engine": Running Time. "GPU Process Memory": Local Usage and Non Local Usage. Task Manager
        // shows Dedicated Usage, which keeps counting memory some programs gave back: gigabytes the card does not have in use.
        const MEMORY: u128 = 0xf802502b_77b4_4713_81b3_3be05759da5d;
        Reader { engines: query(0x978c167d_4764_4d9c_9824_14747351dc81, 1), memory: [query(MEMORY, 2), query(MEMORY, 3), query(MEMORY, 4)], cards: crate::perf::gpus(), others: HashSet::new(), buf: vec![0; 64 << 10], last: HashMap::new(), at: None }
    }
    /// Each instance's name and value.
    fn values(&mut self, h: HANDLE) -> Vec<(String, u64)> {
        let mut n = 0;
        loop {
            let e = unsafe { PerfQueryCounterData(h, self.buf.as_mut_ptr() as *mut _, (self.buf.len() * 8) as u32, &mut n) };
            if e == ERROR_NOT_ENOUGH_MEMORY && n as usize > self.buf.len() * 8 { self.buf = vec![0; n as usize / 8 * 5 / 4]; continue; }
            if e != 0 { return vec![]; }
            break;
        }
        parse(unsafe { std::slice::from_raw_parts(self.buf.as_ptr() as *const u8, (n as usize).min(self.buf.len() * 8)) })
    }
    fn read(&mut self, want: &[Pick; 2]) -> Option<Gpus> {
        let mut out = Gpus::default();
        let now = self.values(self.engines?);
        let t = Instant::now();
        let span = self.at.replace(t).map(|a| (t - a).as_secs_f64().max(1e-3) * 1e7);
        let old = std::mem::take(&mut self.last);
        // A driver that starts again gives its card a new number, and the old one answers nothing any more.
        if news(now.iter().filter_map(|n| luid(&n.0)), &self.cards.iter().map(|g| g.luid()).collect::<Vec<_>>(), &mut self.others) { self.cards = crate::perf::gpus(); }
        let ids: Vec<_> = self.cards.iter().map(|g| g.luid()).collect();
        out.all = numbered(self.cards.iter().map(|g| g.name().to_string()));
        let only = [0, 1].map(|i| want[i].place(&out.all));
        let is = |name: &str, card: Option<usize>| card.is_none_or(|i| luid(name) == Some(ids[i]));
        let mut engines: HashMap<&str, f32> = HashMap::new();
        for (name, v) in &now {
            let (Some((pid, rest)), Some(span)) = (owner(name).filter(|_| is(name, only[0])), span) else { continue };
            // A new name has no earlier reading to compare with, so it counts from the next one.
            let busy = old.get(name).map_or(0.0, |o| (v.saturating_sub(*o) as f64 * 100.0 / span) as f32).min(100.0);
            let (engine, kind) = rest.split_once("_engtype_").unwrap_or((rest, ""));
            *engines.entry(engine).or_default() += busy;
            let u = out.procs.entry(pid).or_default();
            if busy > u.busy { (u.busy, u.engine) = (busy, kind_name(kind)); }
        }
        let busiest = engines.iter().max_by(|a, b| a.1.total_cmp(b.1)).map(|(n, v)| (luid(n), v.min(100.0)));
        out.busy = busiest.map_or(0.0, |b| b.1);
        let card = only[0].or_else(|| busiest.filter(|b| b.1 > 0.0).and_then(|b| b.0).and_then(|l| ids.iter().position(|i| *i == l)));
        self.last = now.into_iter().collect();
        out.held = self.cards.iter().map(|g| Held { id: g.id(), used: g.memory().0, by: HashMap::new() }).collect();
        for (what, h) in self.memory.into_iter().enumerate().filter_map(|(i, h)| Some((i, h?))) {
            for (name, v) in self.values(h) {
                let Some((pid, _)) = owner(&name) else { continue };
                // A card with memory of its own is asked about that alone: what Windows lends it is not what runs out.
                // Together they said 50 GB of a card with 24.
                let i = ids.iter().position(|i| luid(&name) == Some(*i));
                let besides = what == LENT && i.is_some_and(|i| self.cards[i].owns());
                if what != GIVEN && is(&name, only[1]) { let u = out.procs.entry(pid).or_default(); if besides { u.lent += v; } else { u.mem += v; } }
                let Some(i) = i.filter(|_| v > 0 && !besides) else { continue };
                let one = out.held[i].by.entry(pid).or_default();
                if what == GIVEN { one.1 += v; } else { one.0 += v; }
            }
        }
        let (of, memory) = total(&self.cards.iter().map(|g| g.memory()).collect::<Vec<_>>(), &want[1], only[1]);
        out.memory = memory;
        out.lent = self.cards.iter().enumerate().filter(|(i, g)| g.owns() && of.is_none_or(|o| o == *i)).map(|(_, g)| g.lent()).sum();
        out.cards = [card, of].map(|i| named(i, ids.len()));
        Some(out)
    }
}
/// The memory in use and in all: of the chosen card, of all of them, or of the one with the most. Which one that is comes first.
fn total(cards: &[(u64, u64)], want: &Pick, only: Option<usize>) -> (Option<usize>, (u64, u64)) {
    if let Some(i) = only { return (Some(i), cards[i]); }
    if *want == Pick::All { return (None, cards.iter().fold((0, 0), |a, c| (a.0 + c.0, a.1 + c.1))); }
    cards.iter().copied().enumerate().max_by_key(|m| m.1.1).map_or((None, (0, 0)), |(i, m)| (Some(i), m))
}
/// "pid_12_luid_0x0_0x1_phys_0_eng_3_engtype_3D" belongs to 12.
fn owner(name: &str) -> Option<(u32, &str)> { let (p, rest) = name.strip_prefix("pid_")?.split_once('_')?; Some((p.parse().ok()?, rest)) }
/// "luid_0x00000000_0x0000D3F1_phys_0_eng_3", with or without a process before it, is of the card with these two halves.
fn luid(name: &str) -> Option<(u32, u32)> {
    let mut p = name.split_once("luid_")?.1.split('_').map(|h| u32::from_str_radix(h.strip_prefix("0x")?, 16).ok());
    Some((p.next()??, p.next()??))
}
/// Whether a card has turned up that was not there when the cards were read. Each is only asked about once.
fn news(seen: impl Iterator<Item = (u32, u32)>, known: &[(u32, u32)], others: &mut HashSet<(u32, u32)>) -> bool {
    let mut any = false;
    for l in seen { if !known.contains(&l) { any |= others.insert(l); } }
    any
}
/// The Performance page counts them the same way.
fn named(card: Option<usize>, all: usize) -> String { card.filter(|_| all > 1).map_or(String::new(), |i| fill("GPU {n}||a graphics card and its number", &[("n", &i)])) }
/// A part of the card as it is shown. Windows' own names for the rest stay as they are.
pub fn engine_name(k: &str) -> String {
    match k { "Video decode" => tr("Video decode"), "Video encode" => tr("Video encode"), "Video processing" => tr("Video processing"), "Copy" => tr("Copy||a part of a graphics card"), "Optical flow" => tr("Optical flow"), "Other" => tr("Other||a part of a graphics card"), k => k }.into()
}
fn kind_name(k: &str) -> String {
    match k.trim_end_matches(|c: char| c.is_ascii_digit() || c == '_' || c == ' ') {
        _ if k == "3D" => "3D".into(),
        "VideoDecode" => "Video decode".into(),
        "VideoEncode" => "Video encode".into(),
        "VideoProcessing" => "Video processing".into(),
        "" => "Other".into(),
        s => s.replace('_', " "),
    }
}
/// A 48-byte header and a 16-byte one for the counter, the size and number of instances, then for each
/// instance: size, ID and name, then data size, whole size and the data.
fn parse(b: &[u8]) -> Vec<(String, u64)> {
    let u = |o: usize| b.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let (mut at, mut out) = (72, vec![]);
    if u(48) != Some(0) || u(52) != Some(4) { return out; }
    for _ in 0..u(68).unwrap_or(0) {
        let Some(head) = u(at).filter(|h| *h >= 8) else { break };
        let (Some(name), Some(size), Some(data)) = (b.get(at + 8..at + head), u(at + head + 4).filter(|s| *s >= 8), b.get(at + head + 8..at + head + 16)) else { break };
        let name: Vec<u16> = name.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
        out.push((String::from_utf16_lossy(&name), u64::from_le_bytes(data.try_into().unwrap())));
        at += head + size;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_names_and_kinds() {
        assert_eq!(owner("pid_12_luid_0x0_0x1_phys_0"), Some((12, "luid_0x0_0x1_phys_0")));
        assert_eq!((kind_name("3D"), kind_name("Compute_1"), kind_name("VideoDecode"), kind_name("")), ("3D".into(), "Compute".into(), "Video decode".into(), "Other".into()));
        assert!(parse(&[0; 60]).is_empty() && parse(&[1; 200]).is_empty());
    }
    #[test]
    fn knows_which_card_is_meant() {
        assert_eq!(luid("pid_12_luid_0x00000000_0x0000D3F1_phys_0_eng_3_engtype_3D"), Some((0, 0xD3F1)));
        assert_eq!((luid("luid_0x1_0xA_phys_0_eng_0"), luid("luid_0x1"), luid("pid_12")), (Some((1, 10)), None, None));
        assert_eq!([named(Some(1), 2), named(Some(0), 1), named(None, 2)], ["GPU 1", "", ""]);
        // The driver starts again and the card has another number: look once, and not again for what is no card.
        let mut others = HashSet::new();
        let known = [(0, 1), (0, 2)];
        assert!(!news(known.into_iter(), &known, &mut others));
        assert!(news([(0, 1), (0, 9)].into_iter(), &known, &mut others));
        assert!(!news([(0, 1), (0, 9)].into_iter(), &known, &mut others));
    }
    #[test]
    fn a_chosen_card_is_found_again() {
        let all = numbered(["Big", "Small", "Big"].into_iter().map(String::from));
        assert_eq!(all[2], Card { name: "Big".into(), nth: 1 });
        for p in [Pick::Auto, Pick::All, Pick::One(all[2].clone()), Pick::One(Card { name: "A, B=C 5".into(), nth: 0 })] { assert_eq!(Pick::load(&p.save()), p); }
        for damaged in ["", "x", "x,Big", "-1,Big", ","] { assert_eq!(Pick::load(damaged), Pick::Auto); }
        let second = Pick::One(all[2].clone());
        assert_eq!((second.place(&all), second.place(&all[..2]), second.place(&all[2..])), (Some(2), None, None)); // taken out, or the only one left
        assert_eq!((Pick::Auto.place(&all), Pick::All.place(&all)), (None, None));
        let has = [(1, 8), (3, 24), (0, 2)];
        assert_eq!(total(&has, &Pick::Auto, None), (Some(1), (3, 24)));
        assert_eq!(total(&has, &second, Some(2)), (Some(2), (0, 2)));
        assert_eq!(total(&has, &second, None), (Some(1), (3, 24))); // not there: as before
        assert_eq!(total(&has, &Pick::All, None), (None, (4, 34)));
        assert_eq!(total(&[], &Pick::Auto, None), (None, (0, 0)));
    }
    /// The figures of each card are of that card alone, and together they are what all of them have.
    #[test]
    fn this_pc_cards_apart() {
        let mut r = Reader::new();
        let Some(g) = r.read(&Default::default()) else { return };
        if g.all.len() < 2 { return; }
        let sum = |g: &Gpus| g.procs.values().map(|u| u.mem).sum::<u64>();
        let (whole, mut parts) = (sum(&g), 0);
        for (i, c) in g.all.iter().enumerate() {
            std::thread::sleep(std::time::Duration::from_millis(250));
            let one = r.read(&[Pick::One(c.clone()), Pick::One(c.clone())]).unwrap();
            assert_eq!(one.cards, [named(Some(i), 2), named(Some(i), 2)]);
            assert!(one.memory.1 <= g.all.iter().enumerate().map(|(i, _)| r.cards[i].memory().1).max().unwrap());
            println!("{i}: {} {:.1}% {} MB in {} MB, programs {} MB", c.name, one.busy, one.memory.0 >> 20, one.memory.1 >> 20, sum(&one) >> 20);
            parts += sum(&one);
        }
        println!("all: programs {} MB, apart {} MB", whole >> 20, parts >> 20);
        assert!(parts <= whole + whole / 4 + (512 << 20));
    }
    /// A PC without a GPU has nothing to read, which is fine too.
    #[test]
    fn this_pc_makes_sense() {
        let mut r = Reader::new();
        let Some(g) = r.read(&Default::default()) else { return };
        assert!(g.procs.values().all(|u| u.busy == 0.0), "the first reading has nothing to compare with");
        std::thread::sleep(std::time::Duration::from_millis(300));
        let t = Instant::now();
        let g = r.read(&Default::default()).unwrap();
        assert!(r.cards.len() > 1 || g.cards.iter().all(|c| c.is_empty()), "one card needs no name");
        println!("{} cards {:?}; {} processes in {:?}, busiest engine {:.1}%", r.cards.len(), g.cards, g.procs.len(), t.elapsed(), g.busy);
        // No program holds more of the cards than there is, and what Windows lends stands apart.
        let room: u64 = r.cards.iter().map(|c| c.memory().1).sum();
        if let Some(u) = g.procs.values().map(|u| u.lent).max() { println!("most borrowed by one process: {} MB, by all: {} MB", u >> 20, g.lent >> 20); }
        assert!(g.procs.values().all(|u| u.mem <= room + room / 50));
        if let Some(g) = g.procs.values().map(|u| u.mem).max() { println!("most memory of one process: {} MB", g >> 20); }
        assert!(g.procs.values().all(|u| (0.0..=100.0).contains(&u.busy) && u.mem < 1 << 40));
        assert!(g.held.iter().map(|h| h.id.clone()).eq(r.cards.iter().map(|c| c.id())));
        for h in &g.held {
            println!("{}: {} MB in use, {} processes hold {} MB, were given {} MB", h.id, h.used >> 20, h.by.len(), h.by.values().map(|v| v.0).sum::<u64>() >> 20, h.by.values().map(|v| v.1).sum::<u64>() >> 20);
            assert!(h.by.iter().all(|(pid, v)| v.0 == 0 || v.0 <= g.procs[pid].mem));
        }
    }
}
