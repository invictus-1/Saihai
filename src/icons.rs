// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! The design system's line icons (24 grid, 1.75 stroke), rasterised to alpha masks on demand.

pub const SEARCH: &str = "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM20 20l-4-4";
pub const CLOSE: &str = "M6 6l12 12M18 6 6 18";
pub const MIN: &str = "M5 12h14";
pub const MAX: &str = "M5 5h14v14H5z";
pub const RIGHT: &str = "M9 6l6 6-6 6";
pub const DOWN: &str = "M6 9l6 6 6-6";
pub const UP: &str = "M6 15l6-6 6 6";
pub const END: &str = "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM9 9l6 6M15 9l-6 6";
pub const DEEP: &str = "M12 3 3 8l9 5 9-5zM3 12l9 5 9-5M3 16l9 5 9-5";
pub const PROCESSES: &str = "M3 5h18v14H3zM3 10h18M9 10v9";
pub const PERFORMANCE: &str = "M3 12h4l2.5-6 4 12 2.5-6H21";
pub const CHECK: &str = "M5 12.5l4.5 4.5L19 7.5";
pub const DETAILS: &str = "M4 6h2M10 6h10M4 12h2M10 12h10M4 18h2M10 18h10";
pub const SERVICES: &str = "M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6zM12 2v3M12 19v3M4.9 4.9l2.1 2.1M17 17l2.1 2.1M2 12h3M19 12h3M4.9 19.1 7 17M17 7l2.1-2.1";
pub const RESTART: &str = "M20 5v5h-5M20 10a8 8 0 1 0 0 5";
pub const USERS: &str = "M9 3a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM2 20a7 7 0 0 1 14 0M16 3.5a4 4 0 0 1 0 7M18.5 13.5a7 7 0 0 1 3.5 6.5";
pub const USER: &str = "M12 3a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM4 21a8 8 0 0 1 16 0";
pub const HISTORY: &str = "M12 7v5l3 2M4 12a8 8 0 1 0 2.5-5.8L4 8.5M4 4v4.5h4.5";
pub const LEAVE: &str = "M14 4h5v16h-5M4 12h10M10 8l4 4-4 4";
pub const SCREEN: &str = "M3 5h18v11H3zM9 20h6M12 16v4";
pub const STARTUP: &str = "M12 3v9M6.3 6.3a8 8 0 1 0 11.4 0";
pub const SETTINGS: &str = "M4 7h10M18 7h2M4 17h2M10 17h10M16 5v4M8 15v4";
pub const LINKS: &str = "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM3 12h18M12 3c-5 5-5 13 0 18M12 3c5 5 5 13 0 18";
pub const RUN: &str = "M12 5v14M5 12h14";
pub const SPIKE: &str = "M13 3 5 14h6l-1 7 8-11h-6z";
pub const PAUSE: &str = "M8 5v14M16 5v14";
pub const PLAY: &str = "M7 5v14l12-7z";
pub const WARN: &str = "M12 3 2 20h20zM12 10v5M12 17.5v.5";
pub const SHIELD_CHECK: &str = "M12 3l8 3v6c0 4.5-3.2 7.8-8 9-4.8-1.2-8-4.5-8-9V6zM9 12l2 2 4-4";

pub type Seg = [f32; 4];

/// Flattens an SVG path (M L H V A C S Z, both cases) into line segments.
pub fn flatten(d: &str) -> Vec<Seg> {
    let b = d.as_bytes();
    let mut i = 0;
    let mut out = Vec::new();
    let (mut x, mut y, mut sx, mut sy) = (0f32, 0f32, 0f32, 0f32);
    let mut ctrl: Option<(f32, f32)> = None;
    let mut cmd = b'M';
    let num = |i: &mut usize| -> f32 {
        while *i < b.len() && (b[*i] == b' ' || b[*i] == b',') { *i += 1; }
        let s = *i;
        if *i < b.len() && b[*i] == b'-' { *i += 1; }
        let mut dot = false;
        while *i < b.len() && (b[*i].is_ascii_digit() || (b[*i] == b'.' && !dot)) { dot |= b[*i] == b'.'; *i += 1; }
        d[s..*i].parse().unwrap_or(0.0)
    };
    loop {
        while i < b.len() && b[i] == b' ' { i += 1; }
        if i >= b.len() { break; }
        if b[i].is_ascii_alphabetic() { cmd = b[i]; i += 1; }
        let rel = cmd.is_ascii_lowercase();
        let (ox, oy) = if rel { (x, y) } else { (0.0, 0.0) };
        let mut keep = None;
        match cmd.to_ascii_uppercase() {
            b'M' => { x = ox + num(&mut i); y = oy + num(&mut i); sx = x; sy = y; cmd = if rel { b'l' } else { b'L' }; }
            b'L' => { let (a, c) = (ox + num(&mut i), oy + num(&mut i)); out.push([x, y, a, c]); x = a; y = c; }
            b'H' => { let a = ox + num(&mut i); out.push([x, y, a, y]); x = a; }
            b'V' => { let c = oy + num(&mut i); out.push([x, y, x, c]); y = c; }
            b'Z' => { out.push([x, y, sx, sy]); x = sx; y = sy; }
            k @ (b'C' | b'S') => {
                let (x1, y1) = if k == b'C' { (ox + num(&mut i), oy + num(&mut i)) } else { ctrl.map_or((x, y), |(a, c)| (2.0 * x - a, 2.0 * y - c)) };
                let (x2, y2) = (ox + num(&mut i), oy + num(&mut i));
                let (x3, y3) = (ox + num(&mut i), oy + num(&mut i));
                let (mut px, mut py) = (x, y);
                for s in 1..=12 {
                    let t = s as f32 / 12.0; let u = 1.0 - t;
                    let f = |a: f32, b: f32, c: f32, d: f32| u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d;
                    let (qx, qy) = (f(x, x1, x2, x3), f(y, y1, y2, y3));
                    out.push([px, py, qx, qy]); px = qx; py = qy;
                }
                keep = Some((x2, y2)); x = x3; y = y3;
            }
            b'A' => {
                // Circular arcs only (rx == ry, no rotation), which is all the icon set uses.
                let mut r = num(&mut i); num(&mut i); num(&mut i);
                let (large, sweep) = (num(&mut i) != 0.0, num(&mut i) != 0.0);
                let (ex, ey) = (ox + num(&mut i), oy + num(&mut i));
                let (dx, dy) = (ex - x, ey - y);
                let len = (dx * dx + dy * dy).sqrt().max(1e-4);
                r = r.max(len / 2.0);
                let h = (r * r - len * len / 4.0).max(0.0).sqrt() * if large == sweep { -1.0 } else { 1.0 };
                let (cx, cy) = ((x + ex) / 2.0 - dy / len * h, (y + ey) / 2.0 + dx / len * h);
                let a0 = (y - cy).atan2(x - cx);
                let mut da = (ey - cy).atan2(ex - cx) - a0;
                let tau = std::f32::consts::TAU;
                if sweep && da <= 0.0 { da += tau } else if !sweep && da >= 0.0 { da -= tau }
                let (mut px, mut py) = (x, y);
                for s in 1..=20 {
                    let a = a0 + da * s as f32 / 20.0;
                    let (qx, qy) = (cx + r * a.cos(), cy + r * a.sin());
                    out.push([px, py, qx, qy]); px = qx; py = qy;
                }
                x = ex; y = ey;
            }
            _ => break,
        }
        ctrl = keep;
    }
    out
}

pub fn dist(px: f32, py: f32, s: &Seg) -> f32 {
    let (dx, dy) = (s[2] - s[0], s[3] - s[1]);
    let l = dx * dx + dy * dy;
    let t = if l > 0.0 { (((px - s[0]) * dx + (py - s[1]) * dy) / l).clamp(0.0, 1.0) } else { 0.0 };
    let (ex, ey) = (px - s[0] - t * dx, py - s[1] - t * dy);
    (ex * ex + ey * ey).sqrt()
}

pub fn mask(path: &str, size: i32) -> Vec<u8> {
    let k = size as f32 / 24.0;
    let segs: Vec<Seg> = flatten(path).iter().map(|s| [s[0] * k, s[1] * k, s[2] * k, s[3] * k]).collect();
    let half = (1.75 * k / 2.0).max(0.6);
    let mut m = vec![0u8; (size * size) as usize];
    for y in 0..size { for x in 0..size {
        let d = segs.iter().map(|s| dist(x as f32 + 0.5, y as f32 + 0.5, s)).fold(f32::MAX, f32::min);
        m[(y * size + x) as usize] = ((half + 0.5 - d).clamp(0.0, 1.0) * 255.0) as u8;
    } }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn circle_closes_and_stays_on_radius() {
        let s = flatten("M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14z");
        for g in &s { let r = ((g[2] - 11.0).powi(2) + (g[3] - 11.0).powi(2)).sqrt(); assert!((r - 7.0).abs() < 0.02, "{g:?}"); }
        assert!(s.iter().any(|g| g[2] > 17.5) && s.iter().any(|g| g[2] < 4.5));
    }
    #[test]
    fn compact_numbers() { assert_eq!(flatten("M7.5 11h.01"), vec![[7.5, 11.0, 7.51, 11.0]]); }
}
