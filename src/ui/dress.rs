// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! What a theme has besides its colours: a picture in the empty part of the title bar, texture and glow in the graphs,
//! and Beige box's navy bar and raised buttons. Never behind words. Graphite and High contrast have none, on purpose.
use super::*;

/// The picture, kept for as long as its place, size and theme stay the same.
#[derive(Default)]
pub(super) struct Dress { key: (usize, i32, i32, u32, bool), px: Vec<u32> }

const WIDE: f32 = 300.0;
fn len(x: f32, y: f32) -> f32 { (x * x + y * y).sqrt() }
/// How far from a line between two points.
fn seg(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (d, q) = ((b.0 - a.0, b.1 - a.1), (p.0 - a.0, p.1 - a.1));
    let t = ((q.0 * d.0 + q.1 * d.1) / (d.0 * d.0 + d.1 * d.1)).clamp(0.0, 1.0);
    len(q.0 - d.0 * t, q.1 - d.1 * t)
}
/// The first `n` of the same few places every time, spread over the strip, that are near `x`.
fn spots(n: usize, x: f32) -> impl Iterator<Item = (f32, f32, f32)> {
    static ALL: std::sync::OnceLock<Vec<(f32, f32, f32)>> = std::sync::OnceLock::new();
    let all = ALL.get_or_init(|| (0..46u32).map(|i| { let r = |k: u32| ((i * 2 + 1).wrapping_mul(k) >> 8 & 1023) as f32 / 1023.0; (r(2_654_435_761) * WIDE, 3.0 + r(1_597_334_677) * 34.0, r(3_812_015_801)) }).collect());
    all[..n].iter().copied().filter(move |p| (x - p.0).abs() < 11.0)
}

/// The colour at a place, and how strong. `x` counts from the right end, `y` from the top; `s` is pixels to a unit.
fn motif(t: &Theme, x: f32, y: f32, s: f32) -> (u32, f32) {
    let cov = |d: f32| (0.5 - d * s).clamp(0.0, 1.0);
    let line = |d: f32, w: f32| cov(d.abs() - w / 2.0);
    let mut out = (t.accent, 0.0f32);
    let mut put = |c: u32, a: f32| if a > out.1 { out = (c, a) };
    match t.id {
        // Gold leaf on lacquer.
        "jin" => for (a, b, r) in spots(46, x) { let (c, n) = (r * 6.0).sin_cos(); let (u, v) = ((x - a) * n + (y - b) * c, (y - b) * n - (x - a) * c); put(t.accent, cov(u.abs().max(v.abs()) - 0.5 - r * 1.5) * (0.35 + r * 0.5)); },
        // Fibres in the paper, and waves in thin ink.
        "washi" => {
            for (a, b, r) in spots(26, x) { put(t.line_strong, line(seg((x, y), (a, b), (a + 9.0, b + (r - 0.5) * 9.0)), 0.7) * 0.3); }
            for row in 0..5 { let (cy, off) = (row as f32 * 10.0 + 8.0, (row % 2) as f32 * 10.0); let cx = ((x - off) / 20.0).round() * 20.0 + off; let d = len(x - cx, y - cy); if y < cy { for r in [3.0, 6.0, 9.0] { put(t.accent, line(d - r, 0.8) * 0.28); } } }
        }
        // Traces that turn at 45 degrees and end in pads.
        "netrunner" => for (i, (a, b, e, c)) in [(0.0, 8.0, 96.0, t.cpu), (0.0, 15.0, 130.0, t.accent), (0.0, 22.0, 70.0, t.cpu), (40.0, 33.0, 190.0, t.cpu), (150.0, 9.0, 240.0, t.accent)].into_iter().enumerate() {
            let (dy, p) = (if i % 2 == 0 { 7.0 } else { -6.0f32 }, (x, y));
            let (m, n) = ((a + e) / 2.0, (a + e) / 2.0 + dy.abs());
            put(c, line(seg(p, (a, b), (m, b)).min(seg(p, (m, b), (n, b + dy))).min(seg(p, (n, b + dy), (e, b + dy))), 1.1) * 0.6);
            put(c, line(len(x - e - 2.5, y - b - dy) - 2.5, 1.2) * 0.9);
        },
        // The sun going down behind the grid.
        "synthwave" => {
            let (cx, hz) = (96.0, 29.0);
            if y < hz { if cov(len(x - cx, y - hz) - 23.0) > 0.0 && !(y > 14.0 && (y * 0.25).fract() > 0.62) { put(blend(t.accent, t.warn, (y * 8.0).min(255.0) as u32), cov(len(x - cx, y - hz) - 23.0) * 0.85); } } else {
                let k = (y - hz + 1.5) / 4.0;
                put(t.cpu, line(((x - cx) / k / 9.0 - ((x - cx) / k / 9.0).round()) * 9.0 * k, 0.9) * 0.6 * (1.0 - (x - cx).abs() / 64.0).max(0.0));
            }
            for h in [hz, 32.0, 36.5] { put(t.cpu, line(y - h, 0.9) * 0.6); }
        }
        // Bits going by.
        "phosphor" => { let (c, r) = ((x / 7.0).floor(), (y / 9.0).floor()); let h = ((c as u32 * 31 + r as u32 * 17 + 7).wrapping_mul(2_654_435_761)) >> 24; if h < 110 && (1.0..5.5).contains(&(x - c * 7.0)) && (2.0..8.0).contains(&(y - r * 9.0)) && (y * 0.5).fract() < 0.6 { put(t.accent, 0.12 + h as f32 / 260.0); } }
        // The moon, and stars.
        "yoru" => { for (a, b, r) in spots(34, x) { put(t.ink, cov(len(x - a, y - b) - 0.35 - r * 0.6) * (0.3 + r * 0.6)); } let moon = (len(x - 62.0, y - 20.0) - 12.0).max(10.5 - len(x - 56.5, y - 16.5)); put(t.accent, cov(moon) * 0.95); }
        // Leaves.
        "matcha" => for (a, b, r) in spots(15, x) { let (c, n) = (r * 6.0).sin_cos(); let (u, v) = ((x - a) * n + (y - b) * c, (y - b) * n - (x - a) * c); let leaf = len(u, v.abs() + 5.0) - 8.5; put(if r > 0.6 { t.warn } else { t.accent }, cov(leaf) * (0.25 + r * 0.35) * (1.0 - cov(v.abs() - 0.3) * 0.6)); },
        // Blossoms, and petals that came loose.
        "sakura" => {
            for (a, b, r) in [(46.0, 13.0, 9.5), (78.0, 29.0, 7.5), (122.0, 12.0, 6.0f32)] {
                let (d, w) = (len(x - a, y - b), ((y - b).atan2(x - a) * 5.0 + a).cos());
                let notch = if w > 0.86 { (w - 0.86) * 9.0 } else { 0.0 };
                put(t.accent, cov(d - r * (0.62 + 0.38 * ((w + 1.0) / 2.0).sqrt()) + notch) * 0.42);
                put(t.accent, cov(d - r * 0.17) * 0.95);
            }
            for (a, b, r) in spots(17, x) { let (c, n) = (r * 6.0).sin_cos(); let (u, v) = ((x - a) * n + (y - b) * c, (y - b) * n - (x - a) * c); put(t.accent, cov(len(u, v.abs() + 2.0) - 3.8) * 0.34); }
        }
        // A part on squared paper, with its measure.
        "blueprint" => {
            let g = |v: f32, n: f32| line(v - (v / n).round() * n, 0.7);
            put(t.ink, g(x, 8.0).max(g(y, 8.0)) * 0.13);
            let d = len(x - 62.0, y - 20.0);
            for (r, a) in [(14.0, 0.85), (6.0, 0.85)] { put(t.ink, line(d - r, 1.1) * a); }
            if (x * 0.16).fract() < 0.65 { put(t.ink, line(y - 20.0, 0.8) * (cov(len(x - 62.0, 0.0) - 20.0) * 0.6)); }
            put(t.ink, line(seg((x, y), (96.0, 34.0), (176.0, 34.0)), 0.9).max(line(seg((x, y), (96.0, 30.0), (96.0, 38.0)), 0.9)).max(line(seg((x, y), (176.0, 30.0), (176.0, 38.0)), 0.9)) * 0.7);
            put(t.ink, line(seg((x, y), (96.0, 10.0), (176.0, 10.0)).min(seg((x, y), (176.0, 10.0), (176.0, 26.0))).min(seg((x, y), (176.0, 26.0), (96.0, 26.0))).min(seg((x, y), (96.0, 26.0), (96.0, 10.0))), 1.1) * 0.7);
        }
        _ => {}
    }
    out
}

impl App {
    fn beige(&self) -> bool { self.th().id == "beige" }
    /// The title bar's ground and the ink on it.
    pub(super) fn title_colors(&self) -> (u32, u32, u32) { let t = self.th(); if self.beige() { if self.focused { (t.accent, t.on_accent, t.on_accent) } else { (t.line_strong, t.on_accent, t.on_accent) } } else if self.focused { (t.bg, t.ink, t.accent_ink) } else { (t.bg, t.ink_muted, t.ink_muted) } }
    /// Fills the part of the title bar that has nothing in it.
    pub(super) fn draw_motif(&mut self, r: R) {
        let (t, s) = (self.th(), self.cv.scale);
        let w = r.w.min(self.cv.px(WIDE));
        if matches!(t.id, "graphite" | "contrast" | "beige") || w < self.cv.px(90.0) { return; }
        let (r, key) = (R::new(r.right() - w, r.y, w, r.h), (self.theme, w, r.h, s.to_bits(), self.focused));
        if self.dress.key != key || self.dress.px.is_empty() {
            let strong = if self.focused { 255.0 } else { 120.0 };
            let px = (0..r.h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| {
                let (c, a) = motif(t, (w - x) as f32 / s - 0.5 / s, (y as f32 + 0.5) / s, s);
                // Gone before it reaches the search box, and the window buttons.
                blend(c, t.bg, (a * strong * (x as f32 / w as f32 * 1.6).min((w - x) as f32 / s / 14.0).min(1.0)) as u32)
            }).collect();
            self.dress = Dress { key, px };
        }
        let px = std::mem::take(&mut self.dress.px);
        self.cv.paste(r, &px);
        self.dress.px = px;
    }
    /// The ground of a graph, and what is ruled on it.
    pub(super) fn well(&mut self, r: R, rad: i32) {
        let t = self.th();
        self.cv.boxed(r, rad, t.graph_bg, t.line);
        let (i, one) = (r.inset(self.cv.px(1.0).max(1)), self.cv.px(1.0).max(1));
        if i.w <= 0 || i.h <= 0 { return; }
        let (down, across, c) = match t.id {
            "phosphor" => (3.0, 0.0, blend(t.accent, t.graph_bg, 16)),
            "netrunner" => (6.0, 0.0, blend(t.cpu, t.graph_bg, 18)),
            "synthwave" => (14.0, 14.0, blend(t.accent, t.graph_bg, 26)),
            "blueprint" => (10.0, 10.0, blend(t.ink, t.graph_bg, 20)),
            _ => return,
        };
        let (down, across) = (self.cv.px(down).max(2), self.cv.px(across));
        let mut y = i.y + down;
        while y < i.bottom() { self.cv.fill(R::new(i.x, y, i.w, one), c); y += down; }
        let mut x = i.x + across;
        while across > 0 && x < i.right() { self.cv.fill(R::new(x, i.y, one, i.h), c); x += across; }
    }
    /// How far a graph's line shines, in pixels.
    pub(super) fn glow(&self) -> f32 { if matches!(self.th().id, "netrunner" | "synthwave" | "phosphor") { 5.0 * self.cv.scale } else { 0.0 } }
    /// The light and dark edges of a raised button.
    pub(super) fn bevel(&mut self, r: R) {
        if !self.beige() { return; }
        let (t, one) = (self.th(), self.cv.px(1.0).max(1));
        self.cv.fill(R::new(r.x, r.y, r.w, one), 0xffffff);
        self.cv.fill(R::new(r.x, r.y, one, r.h), 0xffffff);
        self.cv.fill(R::new(r.x, r.bottom() - one, r.w, one), t.line_strong);
        self.cv.fill(R::new(r.right() - one, r.y, one, r.h), t.line_strong);
    }
}
