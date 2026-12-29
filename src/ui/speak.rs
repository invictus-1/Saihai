// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! The window in words, for screen readers, and the keyboard's way to everything that is not a list.
use super::*;
use crate::access::{id, Node, Role, Tree};

/// What a described thing does: a click, the other half of a row, and where it is in its list.
pub struct Spoken { id: u64, pub(super) act: Act, pub(super) more: Option<Act>, at: Option<(usize, i32, i32)> }

fn it(s: &It) -> (Role, String) {
    match s {
        It::Head(s) => (Role::Heading, s.clone()),
        It::Say(_, s) | It::Note(s) => (Role::Text, s.clone()),
        It::Kv(l, s, _) => (Role::Text, format!("{l}: {s}")),
        It::Two(a, b, c) => (Role::Text, [a, b, c].into_iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(tr(", ||between things in a list"))),
        It::Cores(v, slow) => (Role::Text, v.iter().enumerate().map(|(i, c)| fill(if slow.get(i) == Some(&true) { key("Efficient processor {i}: {percent}") } else { key("Processor {i}: {percent}") }, &[("i", &i), ("percent", &percent(*c as f64, 0))])).collect::<Vec<_>>().join(tr(", ||between things in a list"))),
        It::Bars(.., s) => (Role::Text, s.clone()),
        It::Figures | It::Graph => (Role::Text, String::new()),
    }
}

impl App {
    /// What each thing that can be clicked is called. Nothing for what only a mouse needs, and for rows, which say more than a name.
    pub(super) fn name_of(&self, a: Act) -> Option<(Role, String, &'static str)> {
        let b = |s: &str, key| Some((Role::Button, s.to_string(), key));
        match a {
            Act::Min => b(tr("Minimize"), ""),
            Act::Max => b(if self.maximized { tr("Restore||the window") } else { tr("Maximize") }, ""),
            Act::Close => b(tr("Close"), "Alt+F4"),
            Act::Deep => Some((Role::Switch, tr("Deep").into(), "Ctrl+D")),
            Act::Pause => b(if self.paused { tr("Resume") } else { tr("Pause") }, "Space"),
            Act::End => b(tr("End task"), "Del"),
            Act::Themes => b(&fill("Theme: {name}", &[("name", &self.th().name)]), "Ctrl+T"),
            Act::Filter => Some((Role::Edit, tr("Filter||the field that filters the list").into(), "")),
            Act::Wipe => b(tr("Clear the filter"), "Esc"),
            Act::Serve(d) => b(match d { Do::Start => tr("Start||a service"), Do::Stop => tr("Stop||a service"), Do::Restart => tr("Restart") }, ""),
            Act::Leave(out) => b(if out { tr("Sign out") } else { tr("Disconnect||a person's session") }, ""),
            Act::StartTurn(None) => b(if self.turn_label() == Some(false) { tr("Turn on") } else { tr("Turn off") }, "Enter"),
            Act::Span(s) => Some((Role::Tab, s.name().into(), match s { Span::Day => "Ctrl+1", Span::Week => "Ctrl+2", Span::Month => "Ctrl+3" })),
            Act::Page(p) => Some((Role::Tab, tr(perf_page::PAGES.iter().find(|x| x.0 == p)?.1).into(), if p == Page::Settings { "Ctrl+Comma" } else { "" })),
            Act::Tab(t) => Some((Role::Tab, tr(TABS.iter().find(|x| x.0 == t)?.1).into(), "")),
            Act::Sort(t, c) => Some((Role::Column, tr(table::label(t, c)).into(), "")),
            Act::Yes => b(self.confirm.as_ref()?.verb, ""),
            Act::No => b(tr("Cancel"), "Esc"),
            Act::Run => b(tr("Run new task"), "Alt+N"),
            Act::Spikes => b(tr("What just spiked"), "Ctrl+H"),
            Act::Theme(_) | Act::Pick(_) | Act::Row(_) | Act::User(_) | Act::Group(_) | Act::Start(_) | Act::Svc(_) | Act::Past(_) | Act::Dev(_) | Act::Set(_) | Act::Link(_) | Act::Item(_) | Act::Rest => None,
            Act::Twist(_) | Act::UserTwist(_) | Act::StartTurn(Some(_)) => None, // the other half of a row
            Act::Edge(..) | Act::Slide(_) | Act::Bar(_) | Act::Shade => None,
            Act::Columns(_) | Act::Toggle(..) | Act::Card(..) | Act::Reset(_) | Act::EndAll | Act::Priority(_) | Act::Go(_) | Act::Folder | Act::Properties | Act::Eco(_) | Act::Cores | Act::Dump | Act::Lang(_) => None, // only in menus
        }
    }
    pub(super) fn place_of(&self, a: Act) -> R { self.hits.iter().find(|h| h.1 == a).map_or(R::default(), |h| h.0) }

    // ---- Tab ----

    /// Everything Tab stops at, in order. The list or page itself comes after the column headers, as nothing.
    pub(super) fn stops(&self) -> Vec<Option<Act>> {
        let mut v: Vec<(i32, i32, Option<Act>)> = vec![(3, 0, None)];
        for (r, a) in &self.hits {
            let rank = match a { Act::Filter => 0, Act::Deep | Act::Pause | Act::End | Act::Run | Act::Spikes | Act::StartTurn(None) | Act::Serve(_) | Act::Leave(_) | Act::Span(_) => 1, Act::Sort(..) => 2, Act::Tab(_) => 4, Act::Themes => 5, Act::Page(_) => 6, _ => continue };
            if r.w > 0 && !v.iter().any(|x| x.2 == Some(*a)) { v.push((rank, if rank == 6 { r.y } else { r.x }, Some(*a))); }
        }
        v.sort_by_key(|x| (x.0, x.1));
        v.into_iter().map(|x| x.2).collect()
    }
    /// Keys while something other than the list has the keyboard. Returns whether that was all.
    pub(super) fn ring_key(&mut self, vk: u32, ctrl: bool, shift: bool) -> bool {
        if vk == 0x09 && !ctrl {
            let v = self.stops();
            let i = v.iter().position(|s| *s == self.ring).unwrap_or(0);
            self.ring = v[(i + if shift { v.len() - 1 } else { 1 }) % v.len()];
            self.caret = usize::MAX;
            return true;
        }
        let Some(a) = self.ring else { return false };
        if a == Act::Filter && self.filter_key(vk, ctrl, shift) { return true; }
        match vk {
            0x0D | 0x20 if a != Act::Filter => { self.press_it(a); true }
            0x1B if a != Act::Filter || self.filter.is_empty() => { self.ring = None; true }
            0x25 | 0x27 => {
                // To the next of the same kind.
                let v: Vec<Option<Act>> = self.stops().into_iter().filter(|s| s.is_some_and(|s| std::mem::discriminant(&s) == std::mem::discriminant(&a))).collect();
                let i = v.iter().position(|s| *s == self.ring).unwrap_or(0);
                if !v.is_empty() { self.ring = v[(i + if vk == 0x25 { v.len() - 1 } else { 1 }) % v.len()]; }
                true
            }
            // Never ends a task from elsewhere: the one that would end is not where the keyboard is.
            0x2E => a != Act::End,
            0x21..=0x28 => { self.ring = None; vk == 0x25 || vk == 0x27 }
            _ => false,
        }
    }
    /// As a click, for what a mouse would also drag.
    fn press_it(&mut self, a: Act) { match a { Act::Sort(t, c) => self.sort_by(t, c), a => self.act(a) } }
    pub(super) fn draw_ring(&mut self) {
        // The filter shows it by its own outline.
        let Some(a) = self.ring.filter(|a| *a != Act::Filter) else { return };
        let r = self.place_of(a);
        if r.w <= 0 { if !self.busy() { self.ring = None; } return; }
        let (c, d, r) = (self.th().focus, self.cv.px(2.0), r.inset(self.cv.px(1.0)));
        for e in [R::new(r.x, r.y, r.w, d), R::new(r.x, r.bottom() - d, r.w, d), R::new(r.x, r.y, d, r.h), R::new(r.right() - d, r.y, d, r.h)] { self.cv.fill(e, c); }
    }

    // ---- what a screen reader asks for ----

    /// Does what a screen reader asked, to the thing with this number.
    pub fn told(&mut self, what: usize, id: u64) {
        use crate::access as ax;
        if what == ax::WRITE {
            let s = ax::text();
            if self.write_run(&s) { return; }
            if self.busy() || !self.finds() { return; }
            self.filter = s.chars().filter(|c| !c.is_control()).take(200).collect();
            for i in [0, 4, 5, 6, 8] { (self.scroll[i].0, self.scroll[i].1) = (0.0, 0.0); }
            self.arrange(true);
            return self.refind();
        }
        let Some((act, more, at)) = self.spoken.iter().find(|s| s.id == id).map(|s| (s.act, s.more, s.at)) else { return };
        match what {
            ax::PRESS => { self.ring = None; self.press_it(act); if matches!(act, Act::Row(_) | Act::User(_)) { self.reveal(); } }
            ax::MORE => self.act(more.unwrap_or(act)),
            ax::SHOW => if let Some((i, y, h)) = at {
                let v = self.view(i).h;
                let s = &mut self.scroll[i];
                s.1 = s.1.min(y as f32).max((y + h - v) as f32);
                s.0 = s.1;
                self.bound();
            },
            ax::FOCUS => match act {
                Act::Row(_) | Act::User(_) | Act::Start(_) | Act::Svc(_) | Act::Past(_) | Act::Link(_) | Act::Dev(_) => { self.ring = None; self.act(act); if self.listing() { self.reveal(); } }
                Act::Set(s) => { self.ring = None; self.point_at(s); }
                Act::Yes | Act::No => if let Some(c) = &mut self.confirm { c.yes = act == Act::Yes; },
                Act::Item(i) => self.point_item(i),
                Act::Pick(i) => if let Some(p) = &mut self.pop { p.at = Some(i); },
                a if self.stops().contains(&Some(a)) => (self.ring, self.caret) = (Some(a), usize::MAX),
                _ => {}
            },
            _ => {}
        }
    }
    pub(super) fn put(&mut self, t: &mut Tree, up: usize, n: Node, act: Act, more: Option<Act>, at: Option<(usize, i32, i32)>) -> usize {
        let i = t.add(up, Node { press: true, ..n });
        self.spoken.push(Spoken { id: t.nodes[i].id, act, more, at });
        i
    }
    /// Whatever of these is on screen, left to right.
    fn put_all(&mut self, t: &mut Tree, up: usize, want: impl Fn(Act) -> bool) {
        let mut v: Vec<(R, Act)> = vec![];
        for (r, a) in &self.hits { if r.w > 0 && want(*a) && !v.iter().any(|x| x.1 == *a) { v.push((*r, *a)); } }
        if !matches!(v.first(), Some((_, Act::Page(_)))) { v.sort_by_key(|x| x.0.x); }
        for (r, a) in v {
            let Some((role, name, shortcut)) = self.name_of(a) else { continue };
            let mut n = Node { key: shortcut, ..Node::new(id(format!("{a:?}")), role, name, r) };
            match a {
                Act::Deep => n.on = Some(self.deep),
                Act::Page(p) => n.chosen = Some(self.page == p),
                Act::Tab(p) => n.chosen = Some(self.tab == p),
                Act::Span(p) => n.chosen = Some(self.past.span == p),
                Act::Filter => { n.value = Some(self.filter.clone()); n.help = tr("Typing anywhere fills it. Escape clears it.").into(); }
                Act::Sort(tb, c) => {
                    let (sort, desc) = self.order(tb);
                    if let Some(s) = self.totals.iter().find(|x| x.0 == c).map(|x| &x.1).filter(|s| !s.is_empty()) { n.name = if self.card(c).is_empty() { fill("{column}, {total} in all", &[("column", &n.name), ("total", s)]) } else { fill("{column}, {total} in all on {card}", &[("column", &n.name), ("total", s), ("card", &self.card(c))]) }; }
                    if sort == c { n.name = fill(if desc { key("{column}, sorted downwards") } else { key("{column}, sorted upwards") }, &[("column", &n.name)]); }
                }
                _ => {}
            }
            let i = self.put(t, up, n, a, None, None);
            if self.ring == Some(a) { t.focus = i; }
        }
    }
    fn rows(&mut self, t: &mut Tree, list: usize) {
        type One = (Node, Act, Option<Act>, Option<(usize, i32, i32)>);
        fn spell(v: Vec<(&str, String)>) -> String { v.into_iter().filter(|x| !x.1.is_empty() && x.1 != "–").map(|(l, s)| format!("{}{l} {s}", tr(", ||between things in a list"))).collect() }
        let Some(tb) = self.table_now() else { return };
        let cols: Vec<Col> = self.cols(tb, R::new(0, 0, self.wide, 1)).into_iter().map(|c| c.0).filter(|c| *c != Col::Name).collect();
        let mut v: Vec<One> = vec![];
        match tb {
            Table::Procs | Table::Details | Table::Users => {
                let mut y = 0;
                for l in &self.lines {
                    let h = self.line_h(l);
                    let at = Some((0, y, h));
                    y += h;
                    let cells = |r: &Row, only: bool| spell(cols.iter().filter(|c| !only || matches!(c, Col::Cpu | Col::Mem | Col::Io | Col::Net | Col::Gpu | Col::GpuMem | Col::GpuLent)).map(|c| (tr(table::label(tb, *c)), self.cell(r, *c))).collect());
                    let sums = |r: &Row, rest: bool| spell(cols.iter().map(|c| (tr(table::label(tb, *c)), self.sum_of(r, *c, rest))).filter(|c| !c.1.is_empty()).collect());
                    match l {
                        Line::Rest(r) => v.push((Node::new(id("rest"), Role::Row, format!("{}{}", tr("Everything else"), sums(r, true)), R::default()), Act::Rest, None, at)),
                        Line::Head(g, n, r) => {
                            let name = group_name(*g);
                            v.push((Node { open: Some(!self.shut.contains(g) || !self.filter.is_empty()), ..Node::new(id(("group", format!("{g:?}"))), Role::Row, format!("{}{}", fill("{name}, group of {n}", &[("name", &name), ("n", &commas(*n as u64))]), sums(r, false)), R::default()) }, Act::Group(*g), None, at));
                        }
                        Line::User(i, r) => if let Some(u) = self.users.all.get(*i) {
                            let name = words::list(&[u.called().into(), tr(u.status()).into(), count("{n} processes", r.kids, &[])]) + &cells(r, true);
                            v.push((Node { open: Some(r.open), chosen: Some(self.users.sel == Some(u.session)), place: (0, 0, 1), ..Node::new(id(("user", u.session)), Role::Row, name, R::default()) }, Act::User(u.session), Some(Act::UserTwist(u.session)), at));
                        },
                        Line::Proc(r) => {
                            let many = if r.kids > 0 && !r.open { format!("{}{}", tr(", ||between things in a list"), count("{n} processes", r.kids + 1, &[])) } else { String::new() };
                            let kids = r.kids > 0;
                            v.push((Node { open: kids.then_some(r.open), chosen: Some(self.sel == Some(r.key)), place: (0, 0, r.depth + 1), ..Node::new(id(("process", r.key)), Role::Row, format!("{}{many}{}", self.called(r.key), cells(r, false)), R::default()) }, Act::Row(r.key), kids.then_some(Act::Twist(r.key)), at));
                        }
                    }
                }
            }
            Table::Startup => {
                let (now, sel, h) = (self.running(), self.start_at(), self.cv.px(startup_page::LINE));
                for (at, i) in self.starts_shown().into_iter().enumerate() {
                    let e = &self.starts.list[i];
                    let uses = now.get(i).copied().flatten().map_or(String::new(), |n| if n.0 == 0 { tr("not running now").into() } else { fill("using {memory} now", &[("memory", &size(n.1))]) });
                    let more = [e.file.company.clone(), uses, e.impact.map_or(String::new(), |i| tr(match i { crate::startup::Impact::High => key("High impact"), crate::startup::Impact::Medium => key("Medium impact"), crate::startup::Impact::Low => key("Low impact") }).into()), if e.gone { tr("its file is gone").into() } else { String::new() }, if e.locked { tr("your organisation decides this").into() } else { String::new() }];
                    let s = more.into_iter().filter(|s| !s.is_empty()).map(|s| format!("{}{s}", tr(", ||between things in a list"))).collect::<String>();
                    v.push((Node { on: Some(e.on), chosen: Some(sel == Some(i)), ..Node::new(id(("startup", format!("{:?}", e.place), &e.name)), Role::Row, format!("{}{s}", e.title), R::default()) }, Act::Start(i), Some(Act::StartTurn(Some(i))), Some((4, at as i32 * h, h))));
                }
            }
            Table::Services => {
                let (sel, h) = (self.svc_at(), self.cv.px(ROW));
                for (i, s) in self.svcs.list().enumerate() {
                    let cells = spell(cols.iter().map(|c| (tr(table::label(tb, *c)), self.svc_cell(s, *c))).collect());
                    v.push((Node { chosen: Some(sel == Some(i)), ..Node::new(id(("service", &s.name)), Role::Row, format!("{}{cells}", s.title), R::default()) }, Act::Svc(i), None, Some((5, i as i32 * h, h))));
                }
            }
            Table::Links => {
                let h = self.cv.px(ROW);
                for (i, (one, name, cells)) in self.link_rows(&cols).into_iter().enumerate() {
                    let cells = spell(cols.iter().map(|c| tr(table::label(tb, *c))).zip(cells).collect());
                    v.push((Node { chosen: Some(self.links.sel == Some(one)), ..Node::new(id(("link", one)), Role::Row, format!("{name}{cells}"), R::default()) }, Act::Link(one), None, Some((8, i as i32 * h, h))));
                }
            }
            Table::History => {
                let (sel, h) = (self.past_at(), self.cv.px(ROW));
                for (i, (name, key, cells)) in self.past_rows(&cols).into_iter().enumerate() {
                    let cells = spell(cols.iter().map(|c| tr(table::label(tb, *c))).zip(cells).collect());
                    v.push((Node { chosen: Some(sel == Some(i)), ..Node::new(id(("past", key)), Role::Row, format!("{name}{cells}"), R::default()) }, Act::Past(i), None, Some((6, i as i32 * h, h))));
                }
            }
        }
        // One pass over what is on screen, instead of a search for every row.
        let seen: Vec<(R, Act)> = self.hits.iter().filter(|h| matches!(h.1, Act::Row(_) | Act::User(_) | Act::Group(_) | Act::Rest | Act::Start(_) | Act::Svc(_) | Act::Past(_) | Act::Link(_))).copied().collect();
        let (n, mut left) = (v.len() as i32, seen.len());
        for (i, (mut node, a, more, at)) in v.into_iter().enumerate() {
            if left > 0 { if let Some(s) = seen.iter().find(|s| s.1 == a) { node.r = s.0; left -= 1; } }
            (node.place.0, node.place.1) = (i as i32 + 1, n);
            let chosen = node.chosen == Some(true);
            let i = self.put(t, list, node, a, more, at);
            if chosen && self.ring.is_none() { t.focus = i; }
        }
    }
    pub fn describe(&mut self) -> Tree {
        let full = self.cv.full();
        let mut t = Tree::new("Saihai", full);
        self.spoken.clear();
        // Something over the page hides all of it.
        if let Some(c) = &self.confirm {
            let (title, body, yes) = (c.title.clone(), c.body.clone(), c.yes);
            let d = t.add(0, Node::new(id(&title), Role::Dialog, title, self.place_of(Act::Bar(DIALOG))));
            t.text(d, Role::Text, body.clone(), R::default());
            for a in [Act::Yes, Act::No] {
                let Some((role, name, shortcut)) = self.name_of(a) else { continue };
                let n = Node { key: shortcut, ..Node::new(id(format!("{a:?}")), role, name, self.place_of(a)) };
                let i = self.put(&mut t, d, n, a, None, None);
                if yes == (a == Act::Yes) { t.focus = i; }
            }
            t.news = body;
            return t;
        }
        if self.sheet.is_some() { self.say_sheet(&mut t); return t; }
        if let Some((items, at)) = self.pop.as_ref().map(|p| (p.spoken(), p.at)) {
            let m = t.add(0, Node::new(id("menu"), Role::Menu, tr("Menu"), R::default()));
            t.focus = m;
            let n = items.len() as i32;
            for (i, (name, key, on, tick)) in items.into_iter().enumerate() {
                let a = Act::Pick(i);
                let one = Node { key, dead: !on, on: tick, place: (i as i32 + 1, n, 0), ..Node::new(id(("pick", i)), Role::Item, name, self.place_of(a)) };
                let k = self.put(&mut t, m, one, a, None, None);
                if at == Some(i) { t.focus = k; }
            }
            return t;
        }
        if self.menu {
            let m = t.add(0, Node::new(id("themes"), Role::List, tr("Themes"), R::default()));
            for (i, th) in THEMES.iter().enumerate() {
                let a = Act::Theme(i);
                let one = Node { chosen: Some(i == self.theme), place: (i as i32 + 1, THEMES.len() as i32, 0), ..Node::new(id(("theme", i)), Role::Row, th.name, self.place_of(a)) };
                let k = self.put(&mut t, m, one, a, None, None);
                if i == self.theme { t.focus = k; }
            }
            return t;
        }
        let rail = t.add(0, Node::new(id("pages"), Role::Tabs, tr("Pages"), R::default()));
        self.put_all(&mut t, rail, |a| matches!(a, Act::Page(_)));
        self.put_all(&mut t, 0, |a| matches!(a, Act::Filter | Act::Wipe));
        if self.page != Page::Settings {
            let bar = t.add(0, Node::new(id("commands"), Role::Bar, tr("Commands"), R::default()));
            self.put_all(&mut t, bar, |a| matches!(a, Act::Deep | Act::Pause | Act::End | Act::Run | Act::Spikes | Act::StartTurn(None) | Act::Serve(_) | Act::Leave(_) | Act::Span(_)));
        }
        let name = perf_page::PAGES.iter().find(|p| p.0 == self.page).map_or("", |p| tr(p.1));
        let key = id(("page", format!("{:?}", self.page)));
        match self.page {
            Page::Settings => {
                let g = t.add(0, Node::new(key, Role::Panel, name, self.set.view));
                for (s, name, about, on, at, dead) in self.set_rows() {
                    let a = Act::Set(s);
                    let n = Node { help: about, on, dead, ..Node::new(id(format!("{a:?}")), if on.is_some() { Role::Switch } else { Role::Button }, name, self.place_of(a)) };
                    let i = self.put(&mut t, g, n, a, None, None);
                    if at && self.ring.is_none() { t.focus = i; }
                }
            }
            Page::Performance => {
                let g = t.add(0, Node::new(key, Role::List, name, self.cards));
                let at = self.dev_at();
                let v: Vec<(String, String, String)> = self.devs.iter().map(|d| (d.id.clone(), d.name.clone(), d.value.clone())).collect();
                let n = v.len() as i32;
                for (i, (dev, name, value)) in v.into_iter().enumerate() {
                    let a = Act::Dev(i);
                    let one = Node { chosen: Some(i == at), place: (i as i32 + 1, n, 0), ..Node::new(id(("device", dev)), Role::Row, words::list(&[name, value]), self.place_of(a)) };
                    let k = self.put(&mut t, g, one, a, None, None);
                    if i == at && self.ring.is_none() { t.focus = k; }
                }
                if let Some(d) = self.devs.get(at) {
                    let g = t.add(0, Node::new(id("device"), Role::Panel, words::list(&[d.name.clone(), d.model.clone()]), self.body));
                    for f in &d.figures { t.text(g, Role::Text, format!("{}: {}", tr(f.0), f.1), self.body); }
                    let held = self.holders(d);
                    if !held.is_empty() { t.text(g, Role::Text, tr(super::perf_page::HELD), self.body); }
                    for (name, v) in held { t.text(g, Role::Text, format!("{name}: {v}"), self.body); }
                    for f in &d.facts { t.text(g, Role::Text, format!("{}: {}", tr(f.0), f.1), self.body); }
                }
            }
            _ => {
                let head = t.add(0, Node::new(id("columns"), Role::Head, tr("Columns"), R::default()));
                self.put_all(&mut t, head, |a| matches!(a, Act::Sort(..)));
                let g = t.add(0, Node::new(key, Role::List, name, self.view(match self.page { Page::Startup => 4, Page::Services => 5, Page::History => 6, Page::Links => 8, _ => 0 })));
                if self.ring.is_none() { t.focus = g; }
                self.rows(&mut t, g);
            }
        }
        t.text(0, Role::Text, self.empty.clone(), R::default());
        if self.deep && self.page != Page::Settings {
            let title = match self.page {
                Page::Performance => None,
                Page::Services => self.svc().map(|s| s.title.clone()),
                Page::Startup => self.start_at().map(|i| self.starts.list[i].title.clone()),
                Page::History => self.past_at().map(|i| self.past_rows(&[]).swap_remove(i).0),
                _ => self.user().map(|u| u.called().to_string()).or(self.sel.map(|k| self.title(k))),
            };
            let g = t.add(0, Node::new(id("deep"), Role::Panel, title.map_or(tr("More").into(), |s| fill("More about {name}", &[("name", &s)])), self.side));
            if self.hits.iter().any(|h| matches!(h.1, Act::Tab(_))) {
                let tabs = t.add(g, Node::new(id("tabs"), Role::Tabs, tr("Details"), R::default()));
                self.put_all(&mut t, tabs, |a| matches!(a, Act::Tab(_)));
            }
            for x in &self.side_items {
                if let (It::Figures, Some(p)) = (x, self.sel.and_then(|k| self.sys.procs.get(&k))) {
                    t.text(g, Role::Text, words::list(&[fill("CPU {cpu}, memory {memory}", &[("cpu", &pct(p.cpu)), ("memory", &size(p.mem))]), count("{n} threads", p.threads as usize, &[]), count("{n} handles", p.handles as usize, &[])]), self.side);
                    continue;
                }
                let (role, s) = it(x);
                t.text(g, role, s, self.side);
            }
        }
        t.text(0, Role::Text, self.toast.as_ref().map_or(&self.line, |s| &s.0).clone(), R::default());
        self.put_all(&mut t, 0, |a| a == Act::Themes);
        self.put_all(&mut t, 0, |a| matches!(a, Act::Min | Act::Max | Act::Close));
        t.news = self.news();
        t
    }
    /// What to say aloud, if it is not what was last said.
    fn news(&self) -> String {
        if let Some(s) = &self.toast { return s.0.clone(); }
        if self.page == Page::Settings { return if self.set.waiting { tr("Waiting for Windows to ask you.").into() } else { tr(self.set.said).into() }; }
        if !self.empty.is_empty() { return self.empty.clone(); }
        if !self.filter.is_empty() && self.finds() {
            let n = match self.page { Page::Startup => self.starts_shown().len(), Page::Services => self.svcs.list().count(), Page::History => self.past_rows(&[]).len(), Page::Links => self.links.list().count(), _ => self.lines.iter().filter(|l| matches!(l, Line::Proc(_))).count() };
            return count("{filter}: {n} matches", n, &[("filter", &self.filter)]);
        }
        if self.paused { tr("Paused").into() } else { String::new() }
    }
}
