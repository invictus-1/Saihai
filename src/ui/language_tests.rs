// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! The window in every language, and in a made-up one that is 40 % longer than English.
#[cfg(test)]
mod tests {
    use super::super::*;
    use crate::{demo, words::Lang};

    fn made_up(scale: f32, w: i32, h: i32) -> App {
        let mut a = App::new(scale);
        a.cv.resize((w as f32 * scale) as i32, (h as f32 * scale) as i32);
        demo::fill(&mut a);
        demo::perf(&mut a);
        demo::startup(&mut a);
        demo::services(&mut a);
        demo::users(&mut a);
        demo::history(&mut a);
        demo::links(&mut a);
        demo::spikes(&mut a);
        a.smooth = false;
        a
    }

    /// Opens what asks before an end, for a made-up program that is always asked about. Stops the test if nothing asks: only a
    /// question may ever come of this, as after a real end the list would hold this PC's own programs.
    fn ask_to_end(a: &mut App, pid: u32) {
        a.select(a.sys.by_pid()[&pid]);
        a.act(Act::End);
        assert!(a.toast.is_none() && (a.confirm.is_some() || a.sheet.is_some()), "it asks about {pid}");
    }

    /// Nothing Saihai says loses its end (the made-up services' names may, in a column that can be made wider, but never in the question before one ends), no button lies on another, on every page and in all that opens over them.
    #[test]
    fn every_language_has_room() {
        let mut bad = std::collections::BTreeMap::new();
        for l in Lang::ALL.into_iter().chain([Lang::Long]) {
            words::set(l);
            for (w, h, scale) in [(948, 640, 1.0), (948, 640, 1.5), (1340, 700, 1.25), (1920, 1032, 1.0)] {
                let mut a = made_up(scale, w, h);
                for deep in [false, true] {
                    if deep && w < 1300 { continue; }
                    a.deep = deep;
                    for (page, name, _) in perf_page::PAGES {
                        a.go_page(page);
                        a.key(0x28, false, false);
                        for over in 0..14 {
                            match over {
                                1 => a.act(Act::Themes),
                                2 => a.key(0x5D, false, false),
                                3 => a.fake_run("notepad"),
                                4 => { a.act(Act::Spikes); a.fake_later(45); }
                                5 => a.fake_cores(16),
                                6 => a.fake_end(),
                                7 => demo::locks(&mut a),
                                8 if page == Page::Processes => ask_to_end(&mut a, 900),
                                9 if page == Page::Users => a.act(Act::Leave(true)),
                                10 if page == Page::Services => a.act(Act::Serve(Do::Stop)),
                                11 if page == Page::Performance => a.act(Act::Dev(4)),
                                12 | 13 => { a.act(Act::Spikes); a.fake_later(if over == 12 { 0 } else { 3000 }); }
                                8..=11 => continue,
                                _ => {}
                            }
                            a.cv.cut.borrow_mut().clear();
                            a.render();
                            a.cv.cut.borrow_mut().clear();
                            a.render();
                            let at = format!("{w}x{h} at {scale}, {name}{}, {over}", if deep { ", Deep" } else { "" });
                            for c in a.cv.cut.borrow().iter().filter(|c| words::ours(c) && (!["Windows Update", "DHCP Client"].iter().any(|name| c.contains(name)) || a.confirm.as_ref().is_some_and(|q| q.title == **c))) { bad.entry(format!("{l:?} cut: {c}")).or_insert(at.clone()); }
                            let v: Vec<(R, Act)> = a.hits.iter().filter(|h| h.0.w > 0 && h.0.h > 0 && !matches!(h.1, Act::Edge(..) | Act::Slide(_) | Act::Bar(_) | Act::Shade | Act::Twist(_) | Act::UserTwist(_) | Act::StartTurn(Some(_)))).copied().collect();
                            // What belongs to a dialog lies inside it.
                            if let Some(d) = a.hits.iter().find(|h| h.1 == Act::Bar(DIALOG)).map(|h| h.0) {
                                for (r, x) in v.iter().filter(|h| matches!(h.1, Act::Item(_) | Act::Yes | Act::No)) { if r.and(d) != *r { bad.entry(format!("{l:?}: {x:?} sticks out of its dialog")).or_insert(at.clone()); } }
                            }
                            for (i, (r, x)) in v.iter().enumerate() {
                                if r.and(a.cv.full()) != *r { bad.entry(format!("{l:?}: {x:?} sticks out")).or_insert(at.clone()); }
                                for (q, y) in &v[..i] { let o = r.and(*q); if o.w > 0 && o.h > 0 && x != y { bad.entry(format!("{l:?}: {x:?} lies over {y:?}")).or_insert(at.clone()); } }
                            }
                            (a.menu, a.pop, a.confirm, a.sheet) = (false, None, None, None);
                        }
                    }
                }
            }
        }
        let list: Vec<String> = bad.iter().map(|(b, at)| format!("{b} ({at})")).collect();
        assert!(list.is_empty(), "{} problems:\n{}", list.len(), list[..list.len().min(150)].join("\n"));
    }

    /// In the narrowest window a person can make, a dialog still holds all its buttons, and none lies on another.
    #[test]
    fn dialogs_fit_a_narrow_window() {
        for l in Lang::ALL.into_iter().chain([Lang::Long]) {
            words::set(l);
            let mut a = made_up(1.0, 688, 600);
            a.go_page(Page::Processes);
            for over in 0..6 {
                match over { 0 => demo::locks(&mut a), 1 => a.fake_end(), 2 => a.fake_run("notepad"), 3 => a.fake_cores(16), 4 => { a.act(Act::Spikes); a.fake_later(45); } _ => ask_to_end(&mut a, 900) }
                a.render();
                let d = a.hits.iter().find(|h| h.1 == Act::Bar(DIALOG)).expect("a dialog").0;
                let v: Vec<(R, Act)> = a.hits.iter().filter(|h| matches!(h.1, Act::Item(_) | Act::Yes | Act::No)).copied().collect();
                assert_eq!(d.and(a.cv.full()), d, "{l:?} {over}");
                for (i, (r, x)) in v.iter().enumerate() {
                    assert_eq!(r.and(d), *r, "{l:?} {over}: {x:?} sticks out");
                    for (q, y) in &v[..i] { let o = r.and(*q); assert!(o.w <= 0 || o.h <= 0, "{l:?} {over}: {x:?} lies over {y:?}"); }
                }
                (a.confirm, a.sheet) = (None, None);
            }
        }
    }

    /// Settings changes the language at once, and what is on the page is in it.
    #[test]
    fn a_new_language_is_there_at_once() {
        let mut a = made_up(1.0, 1100, 700);
        a.go_page(Page::Settings);
        let says = |a: &mut App, text: &str| { a.render(); a.describe().nodes.iter().any(|n| n.name == text) };
        for (l, page, end) in [(Lang::De, "Einstellungen", "Prozesse"), (Lang::Es, "Configuración", "Procesos"), (Lang::Ru, "Параметры", "Процессы"), (Lang::Zh, "设置", "进程"), (Lang::Ja, "設定", "プロセス"), (Lang::Ko, "설정", "프로세스"), (Lang::En, "Settings", "Processes")] {
            a.act(Act::Lang(Some(l)));
            assert_eq!((a.lang, words::lang()), (Some(l), l));
            assert!(says(&mut a, page) && says(&mut a, end), "{l:?}");
        }
        a.act(Act::Lang(None));
        assert_eq!((a.lang, words::lang()), (None, Lang::from_windows()));
    }

    /// What is lost and what may happen is said before anything ends, in every language, and Enter still means no.
    #[test]
    fn ending_asks_in_every_language() {
        for l in Lang::ALL {
            words::set(l);
            let mut a = made_up(1.0, 1100, 700);
            for pid in [900, 2100] {
                ask_to_end(&mut a, pid);
                if let Some(c) = &a.confirm {
                    assert!(pid == 900 && !c.yes && c.body == tr("Windows uses this. Ending it can make the PC unstable or sign you out."), "{l:?}");
                    assert!(l == Lang::En || !c.body.contains("Windows uses"), "{l:?}");
                } else {
                    a.render();
                    let said = a.describe().nodes.iter().map(|n| n.name.clone()).collect::<Vec<_>>().join("\n");
                    assert!(pid == 2100 && said.contains(tr("Unsaved work in them is lost.")), "{l:?}: {said}");
                    assert!(l == Lang::En || !said.contains("Unsaved"), "{l:?}");
                }
                a.key(0x0D, false, false);
                assert!(a.confirm.is_none() && a.sheet.is_none() && a.toast.is_none(), "Enter means no, {l:?} {pid}");
            }
        }
    }
}
