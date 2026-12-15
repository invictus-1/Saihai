// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! What moves in the setup window: a live graph, rising sparks, the baton whose paper strips fill as the work is
//! done, and the app's icon that lands like a seal. Everything is a function of time, so any moment can be drawn alone.
use crate::{gfx::{blend, Canvas, Icon, R}, Theme};

pub fn clamp(x: f32) -> f32 { x.clamp(0.0, 1.0) }
pub fn ease(x: f32) -> f32 { 1.0 - (1.0 - clamp(x)).powi(3) }
pub fn mix(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
fn hash(i: u32) -> f32 { let x = i.wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995; let x = (x ^ x >> 15).wrapping_mul(0x85eb_ca6b); ((x ^ x >> 13) & 0xffff) as f32 / 65536.0 }

// ---- shapes ----

/// Blends `c` into each pixel of a box, by how much `f` says (0 to 1).
fn paint(cv: &mut Canvas, x0: f32, y0: f32, x1: f32, y1: f32, c: u32, f: impl Fn(f32, f32) -> f32) {
    let w = cv.w;
    let (l, t, r, b) = ((x0.floor() as i32).max(0), (y0.floor() as i32).max(0), (x1.ceil() as i32).min(w), (y1.ceil() as i32).min(cv.h));
    let p = cv.pixels();
    for y in t..b { for x in l..r {
        let a = f(x as f32 + 0.5, y as f32 + 0.5);
        if a > 0.004 { let i = (y * w + x) as usize; p[i] = blend(c, p[i], (a.min(1.0) * 255.0) as u32); }
    } }
}
fn line(cv: &mut Canvas, a: (f32, f32), b: (f32, f32), half: f32, c: u32, al: f32) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l = (dx * dx + dy * dy).max(1e-4);
    paint(cv, a.0.min(b.0) - half - 1.0, a.1.min(b.1) - half - 1.0, a.0.max(b.0) + half + 1.0, a.1.max(b.1) + half + 1.0, c, |x, y| {
        let t = clamp(((x - a.0) * dx + (y - a.1) * dy) / l);
        let (ex, ey) = (x - a.0 - t * dx, y - a.1 - t * dy);
        clamp(half + 0.5 - (ex * ex + ey * ey).sqrt()) * al
    });
}
fn glow(cv: &mut Canvas, x: f32, y: f32, r: f32, c: u32, al: f32) {
    if al <= 0.004 { return; }
    paint(cv, x - r, y - r, x + r, y + r, c, |px, py| { let d = 1.0 - ((px - x).powi(2) + (py - y).powi(2)) / (r * r); if d > 0.0 { d * d * al } else { 0.0 } });
}
fn ring(cv: &mut Canvas, x: f32, y: f32, r: f32, half: f32, c: u32, al: f32) {
    if al <= 0.004 { return; }
    let o = r + half + 1.0;
    paint(cv, x - o, y - o, x + o, y + o, c, |px, py| clamp(half + 0.5 - (((px - x).powi(2) + (py - y).powi(2)).sqrt() - r).abs()) * al);
}
/// A picture, turned and sized about its middle.
fn sprite(cv: &mut Canvas, im: &Icon, x: f32, y: f32, scale: f32, turn: f32, al: f32) {
    if al <= 0.004 || scale <= 0.0 { return; }
    let (s, c, n, w, h) = (turn.sin() / scale, turn.cos() / scale, im.size, cv.w, cv.h);
    let o = n as f32 * scale * 0.75;
    let at = |u: i32, v: i32| if u >= 0 && v >= 0 && u < n && v < n { let p = im.px[(v * n + u) as usize]; let a = (p >> 24) as f32; [a, (p >> 16 & 255) as f32 * a, (p >> 8 & 255) as f32 * a, (p & 255) as f32 * a] } else { [0.0; 4] };
    let px = cv.pixels();
    for yy in ((y - o) as i32).max(0)..((y + o) as i32).min(h) { for xx in ((x - o) as i32).max(0)..((x + o) as i32).min(w) {
        let (dx, dy) = (xx as f32 + 0.5 - x, yy as f32 + 0.5 - y);
        let (u, v) = (dx * c + dy * s + n as f32 / 2.0 - 0.5, -dx * s + dy * c + n as f32 / 2.0 - 0.5);
        if u < -1.0 || v < -1.0 || u > n as f32 || v > n as f32 { continue; }
        let (iu, iv) = (u.floor() as i32, v.floor() as i32);
        let (fu, fv) = (u - iu as f32, v - iv as f32);
        let (a, b, d, e) = (at(iu, iv), at(iu + 1, iv), at(iu, iv + 1), at(iu + 1, iv + 1));
        let m: [f32; 4] = std::array::from_fn(|i| mix(mix(a[i], b[i], fu), mix(d[i], e[i], fu), fv));
        if m[0] < 1.0 { continue; }
        let col = ((m[1] / m[0]) as u32) << 16 | ((m[2] / m[0]) as u32) << 8 | (m[3] / m[0]) as u32;
        let i = (yy * w + xx) as usize;
        px[i] = blend(col, px[i], (m[0] * al) as u32);
    } }
}

// ---- the scene ----

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Show { /** The tile, landing. */ Tile, /** The baton, this much filled. */ Baton(f32), /** The baton's flourish, then the tile lands. */ Seal, /** The tile is gone; its outline stays. */ Gone }

/// How long the flourish lasts before the tile lands.
const FLOURISH: f32 = 0.42;
const FALL: f32 = 0.26;

/// `t` is the time since the window opened, `s` since this scene began, `busy` how lively the graph is.
pub fn draw(cv: &mut Canvas, th: &Theme, im: &Icon, show: Show, t: f32, s: f32, busy: f32) {
    let k = cv.scale;
    let (cx, cy) = (150.0 * k, 206.0 * k);
    back(cv, th, t, busy);
    let hit = match show { Show::Tile => 0.12 + FALL, Show::Seal => FLOURISH + FALL, _ => f32::MAX };
    // The landing shakes the stage a little.
    let since = s - hit;
    let shake = if (0.0..0.3).contains(&since) { (since * 90.0).sin() * (1.0 - since / 0.3).powi(2) * 4.0 * k } else { 0.0 };
    let big = show == Show::Seal;
    match show {
        Show::Baton(f) => {
            let a = ease(s / 0.35);
            glow(cv, cx, cy, 130.0 * k, th.accent, 0.10 * a + 0.10 * a * f);
            let sway = (t * 2.3).sin() * 0.10 + (t * 1.1).sin() * 0.03;
            baton(cv, th, cx, cy, mix(0.7, 1.0, a), sway - (1.0 - a) * 0.8, f, t, a);
        }
        Show::Seal if s < FLOURISH + 0.12 => {
            // Back, then a sharp cut forward, the way a commander gives the order.
            let x = s / FLOURISH;
            let turn = if x < 0.45 { -0.55 * ease(x / 0.45) } else { mix(-0.55, 0.75, ease((x - 0.45) / 0.55)) };
            glow(cv, cx, cy, 150.0 * k, th.accent, 0.2);
            baton(cv, th, cx, cy, 1.0 + 0.08 * clamp(x), turn, 1.0, t + s * 3.0, 1.0 - clamp((s - FLOURISH + 0.1) / 0.2));
        }
        Show::Gone => {
            let a = 1.0 - ease(s / 0.9);
            sprite(cv, im, cx, cy + (1.0 - a) * 26.0 * k, 96.0 * k / im.size as f32 * mix(0.9, 1.0, a), (1.0 - a) * 0.10, a);
            let r = R::new((cx - 48.0 * k) as i32, (cy - 48.0 * k) as i32, (96.0 * k) as i32, (96.0 * k) as i32);
            let edge = blend(th.line_strong, th.bg, (ease((s - 0.4) / 0.6) * 160.0) as u32);
            if s > 0.4 { cv.boxed(r, (19.0 * k) as i32, th.bg, edge); }
        }
        _ => {}
    }
    if hit < f32::MAX && s > hit - FALL {
        let f = clamp(1.0 - (hit - s) / FALL);
        let size = if big { 118.0 } else { 104.0 } * k / im.size as f32;
        let float = if since > 0.0 { (since * 1.4).sin() * 3.0 * k * clamp(since / 1.5) } else { 0.0 };
        glow(cv, cx, cy, 150.0 * k, th.accent, if since > 0.0 { 0.15 + 0.4 * (1.0 - clamp(since / 0.7)).powi(2) } else { 0.0 });
        if since > 0.0 {
            for i in 0..if big { 2 } else { 1 } {
                let x = (since - i as f32 * 0.13) / 0.75;
                if (0.0..1.0).contains(&x) { ring(cv, cx, cy, mix(56.0, if big { 190.0 } else { 130.0 }, ease(x)) * k, mix(3.0, 0.4, x) * k, th.accent, (1.0 - x).powi(2) * 0.9); }
            }
            sparks(cv, th, cx, cy, since, if big { 46 } else { 18 }, if big { 1.0 } else { 0.6 });
        }
        // It squashes as it lands, then settles.
        let squash = if since > 0.0 { 1.0 - 0.07 * (-since * 9.0).exp() * (since * 30.0).cos() } else { mix(2.1, 0.93, f * f) };
        sprite(cv, im, cx + shake, cy + float, size * squash, mix(-0.16, 0.0, f), clamp(f * 1.6));
    }
}

/// Grid, graph and sparks, across the whole window.
fn back(cv: &mut Canvas, th: &Theme, t: f32, busy: f32) {
    let (w, h, k) = (cv.w, cv.h, cv.scale);
    cv.fill(cv.full(), th.bg);
    // High contrast keeps everything behind the words plain.
    let plain = th.id == "contrast";
    let grid = blend(th.line, th.bg, 110);
    let gap = 40.0 * k;
    let mut x = gap - (t * 12.0 * k) % gap;
    while x < w as f32 && !plain { cv.fill(R::new(x as i32, 0, 1, h), grid); x += gap; }
    for i in 1..if plain { 1 } else { (h as f32 / gap) as i32 + 1 } { cv.fill(R::new(0, (i as f32 * gap) as i32, w, 1), grid); }
    for (n, tone, lift, strength) in [(0u32, th.mem, 0.75f32, 0.55f32), (1, th.cpu, 1.0, 0.8)] {
        let at = |x: f32| {
            let u = x / k * 0.016 + t * (0.55 + n as f32 * 0.2) + n as f32 * 31.0;
            let v = 0.5 + 0.22 * u.sin() + 0.16 * (u * 2.7 + 1.0).sin() + 0.10 * (u * 6.1).sin() * (0.4 + busy) + 0.06 * (u * 13.0).sin() * busy;
            h as f32 - (14.0 + v.max(0.05) * mix(46.0, 92.0, busy) * lift) * k
        };
        let half = 0.8 * k;
        let p = cv.pixels();
        let mut y0 = at(0.5);
        for x in 0..w {
            let y1 = at(x as f32 + 1.5);
            // Fainter under the words on the right.
            let a = strength * mix(1.0, if plain { 0.0 } else { 0.34 }, clamp((x as f32 / k - 250.0) / 90.0));
            let th2 = half * (1.0 + (y1 - y0).powi(2)).sqrt();
            for y in ((y0 - th2 - 1.0) as i32).max(0)..h {
                let d = y as f32 + 0.5 - y0;
                let cov = clamp(th2 + 0.5 - d.abs()) * a + if d > 0.0 { 0.16 * a * (1.0 - d / (h as f32 - y0)).max(0.0) } else { 0.0 };
                let i = (y * w + x) as usize;
                if cov > 0.004 { p[i] = blend(tone, p[i], (cov.min(1.0) * 255.0) as u32); }
            }
            y0 = y1;
        }
    }
    for i in 0..30 {
        let (a, b, c) = (hash(i * 3), hash(i * 3 + 1), hash(i * 3 + 2));
        let y = (b + t * (0.02 + 0.05 * c) * (1.0 + busy)).fract();
        let x = a * 300.0 * k + (t * (0.4 + c) + a * 9.0).sin() * 9.0 * k;
        glow(cv, x, h as f32 * (1.0 - y), (1.6 + 2.2 * c) * k, th.accent, 0.75 * (y * std::f32::consts::PI).sin() * (0.4 + 0.6 * a));
    }
}

/// Sparks thrown out by a landing, falling as they fade.
fn sparks(cv: &mut Canvas, th: &Theme, cx: f32, cy: f32, t: f32, n: u32, power: f32) {
    let k = cv.scale;
    let tones = [th.accent, th.cpu, th.mem, th.disk, th.net, th.accent];
    for i in 0..n {
        let (a, v, l) = (hash(i + 400) * std::f32::consts::TAU, mix(110.0, 330.0, hash(i + 500)) * power, mix(0.5, 1.3, hash(i + 600)));
        if t >= l { continue; }
        let at = |t: f32| { let d = v * (1.0 - (-t * 3.0).exp()) / 3.0 + 46.0; (cx + a.cos() * d * k, cy + (a.sin() * d + 90.0 * t * t) * k) };
        line(cv, at((t - 0.035).max(0.0)), at(t), mix(1.7, 0.5, t / l) * k, tones[i as usize % tones.len()], (1.0 - t / l).powf(0.7));
    }
}

/// The saihai: a stick with four paper strips, one for each thing Saihai watches. They fill from the top.
fn baton(cv: &mut Canvas, th: &Theme, cx: f32, cy: f32, size: f32, turn: f32, fill: f32, t: f32, al: f32) {
    let k = cv.scale * size;
    let (s, c) = turn.sin_cos();
    // Turns about the hand, low on the stick.
    let (hx, hy) = (cx - 46.0 * k, cy + 66.0 * k);
    let at = |x: f32, y: f32| (hx + (x * c - y * s) * k, hy + (x * s + y * c) * k);
    let (hand, top) = (at(-16.0, 34.0), at(54.0, -116.0));
    line(cv, hand, top, 5.2 * k, th.line_strong, al);
    line(cv, hand, top, 3.6 * k, th.ink, al);
    line(cv, at(-9.0, 19.0), at(3.0, -7.0), 5.6 * k, th.accent, al * 0.9);
    for (i, tone) in [th.cpu, th.mem, th.disk, th.net].into_iter().enumerate() {
        let (i, len) = (i as f32, [104.0, 122.0, 112.0, 92.0][i]);
        let (x0, y0) = at(62.0 + i * 17.0, -112.0 + i * 3.0);
        let mine = clamp(fill * 4.0 - i);
        // Strips hang straight down whatever the stick does, and each wave runs down them.
        let p = |u: f32| (x0 + ((t * 3.1 - u * 3.2 + i * 0.7).sin() * 9.0 * u + turn * -46.0 * u * u) * k, y0 + u * len * k);
        const N: usize = 18;
        for j in 0..N {
            let (a, b) = (j as f32 / N as f32, (j + 1) as f32 / N as f32);
            let full = clamp((mine - a) * N as f32);
            line(cv, p(a), p(b), 5.4 * k, blend(tone, blend(th.line_strong, th.bg, 150), (full * 255.0) as u32), al * if full > 0.5 { 1.0 } else { 0.8 });
        }
        if mine > 0.0 && mine < 1.0 { let e = p(mine); glow(cv, e.0, e.1, 18.0 * k, tone, 0.7 * al); }
    }
    line(cv, top, at(118.0, -103.0), 3.2 * k, th.ink, al);
    let knob = at(54.0, -116.0);
    line(cv, knob, knob, 8.5 * k, th.accent, al);
}
