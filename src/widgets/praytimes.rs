//! Prayer times: the next prayer, the day's six times and the sun's path, on a sky that follows the time of day.
use super::*;
use crate::prayer as calc;
use std::f64::consts::{PI, TAU};

#[derive(Default)]
pub struct State {}

pub static SPEC: Spec = Spec { id: "prayer", name: "Prayer times", height, paint, click: no_click, tick: no_tick, data: no_data, settings, animated };

const WHITE: Argb = 0xFFF3F6F9;
const SOFT: Argb = 0xDDFFFFFF;
fn height(_: &App, size: Size, _w: f32) -> f32 { match size { Size::S => 62.0, Size::M => 108.0, Size::L => 190.0 } }
/// "1 h 49 min" or "12 min".
pub fn span(m: f64) -> String {
    let m = m.max(0.0).ceil() as i64;
    if m >= 60 { tf("{0} h {1} min", &[&n(&(m / 60).to_string()), &n(&(m % 60).to_string())]) } else { tf("{0} min", &[&n(&m.to_string())]) }
}
/// The sky's colours, top and bottom, for the time of day between the day's own prayer times.
pub fn sky(a: &App) -> (Argb, Argb) {
    let (p, now) = (a.prayers, a.now);
    let sky: [(f64, Argb, Argb); 11] = [
        (0.0, 0xFF131A38, 0xFF1F2850), (p[0] - 20.0, 0xFF18204A, 0xFF2E3468), (p[0] + 45.0, 0xFF2E3A72, 0xFF74567E), (p[1], 0xFF3F558F, 0xFFA5654E),
        (p[1] + 80.0, 0xFF2A5C94, 0xFF3F76A6), (p[2], 0xFF215A94, 0xFF3574AB), (p[3], 0xFF2F5A86, 0xFF66696F), (p[4], 0xFF3C3A74, 0xFFA5543F),
        (p[4] + 45.0, 0xFF292E63, 0xFF684466), (p[5], 0xFF1B2350, 0xFF373A70), (1440.0, 0xFF131A38, 0xFF1F2850)];
    let k = sky.iter().position(|s| s.0 > now).unwrap_or(10).max(1);
    let (x, y) = (sky[k - 1], sky[k]);
    let f = ((now - x.0) / (y.0 - x.0).max(1.0)) as f32;
    (mix(x.1, y.1, f), mix(x.2, y.2, f))
}
/// The next prayer: its index, the minutes left, and its time.
pub fn next(a: &App) -> (usize, f64, f64) {
    let (p, now) = (a.prayers, a.now);
    match (0..6).filter(|&i| i != 1).find(|&i| p[i] > now) { Some(i) => (i, p[i] - now, p[i]), None => (0, a.fajr_next + 1440.0 - now, a.fajr_next) }
}

// ---- the sun's path ----

/// How high the sun is on the card's curve at minute `m`: above 0 between sunrise and Maghrib, below 0 at night.
/// The shape is the one the card has always drawn, so the line crosses the horizon at about sunrise and Maghrib.
pub fn lift(m: f64, p: &[f64; 6]) -> f64 {
    let half = ((p[4] - p[1]) / 1440.0 * PI).cos();
    ((m - p[2]) / 1440.0 * TAU).cos() - half
}
/// Where the horizon goes so the whole curve stays between `top` and `bottom`: the curve always spans twice `amp`,
/// but how much of it is above the line depends on the length of the day, so a long summer day would push the sun
/// off the top of the card and a short winter day would push the moon into the times under it. `ay` is kept when
/// the curve already fits, as it does for most places and seasons.
pub fn fit(ay: f32, amp: f32, top: f32, bottom: f32, p: &[f64; 6]) -> f32 {
    let half = ((p[4] - p[1]) / 1440.0 * PI).cos() as f32;
    if !half.is_finite() { return ay; }
    let (lo, hi) = (top + (1.0 - half) * amp, bottom - (1.0 + half) * amp);
    // A box too small for the curve (it never is on the card) centres it rather than favouring one end.
    if lo > hi { (lo + hi) / 2.0 } else { ay.max(lo).min(hi) }
}
pub fn is_day(now: f64, p: &[f64; 6]) -> bool { now > p[1] && now < p[4] }
/// How strongly the stars show, 0..1: they fade in between Maghrib and Isha and out between Fajr and sunrise.
pub fn nightness(now: f64, p: &[f64; 6]) -> f32 {
    let f = if now >= p[5] || now <= p[0] { 1.0 }
        else if now > p[4] { (now - p[4]) / (p[5] - p[4]).max(1.0) }
        else if now < p[1] { 1.0 - (now - p[0]) / (p[1] - p[0]).max(1.0) }
        else { 0.0 };
    if f.is_nan() { 0.0 } else { f.clamp(0.0, 1.0) as f32 }
}
/// The stretches of the curve already travelled, in minutes: from sunrise to now by day, from Maghrib to now at night
/// (which crosses midnight before dawn, so it comes in two pieces).
pub fn gone(now: f64, p: &[f64; 6]) -> Vec<(f64, f64)> {
    let all = if is_day(now, p) { vec![(p[1], now)] } else if now >= p[4] { vec![(p[4], now)] } else { vec![(p[4], 1440.0), (0.0, now)] };
    all.into_iter().filter(|&(a, b)| b > a && a >= 0.0 && b <= 1440.0).collect()
}
/// A crescent moon of radius `r` around (0, 0), as a closed outline: the disc with a smaller offset disc taken out of
/// it, turned a little so the horns point up and to the right.
pub fn crescent(r: f32) -> Vec<(f32, f32)> {
    let (r0, r1, cx, cy) = (r, r * 0.88, r * 0.5, -r * 0.16);
    let d = (cx * cx + cy * cy).sqrt();
    let phi = cy.atan2(cx);
    // Where the two circles cross, as angles seen from each centre.
    let a = (d * d + r0 * r0 - r1 * r1) / (2.0 * d);
    let h = (r0 * r0 - a * a).max(0.0).sqrt();
    let alpha = (a / r0).clamp(-1.0, 1.0).acos();
    let beta = h.atan2(a - d);
    let mut out = Vec::with_capacity(48);
    for i in 0..=24 { let t = phi + alpha + (std::f32::consts::TAU - 2.0 * alpha) * i as f32 / 24.0; out.push((r0 * t.cos(), r0 * t.sin())); }
    for i in 1..24 { let t = phi - beta - (std::f32::consts::TAU - 2.0 * beta) * i as f32 / 24.0; out.push((cx + r1 * t.cos(), cy + r1 * t.sin())); }
    let (s, c) = (-24f32).to_radians().sin_cos();
    out.into_iter().map(|(x, y)| (x * c - y * s, x * s + y * c)).collect()
}
/// The sun's twelve rays as (x1, y1, x2, y2) around (0, 0): long and short in turn, turned by `turn` radians and
/// scaled by `scale`.
pub fn rays(r: f32, turn: f32, scale: f32) -> [(f32, f32, f32, f32); 12] {
    let mut out = [(0.0, 0.0, 0.0, 0.0); 12];
    for (i, o) in out.iter_mut().enumerate() {
        let a = i as f32 * std::f32::consts::PI / 6.0 + turn;
        let (r1, r2) = (r * 1.5 * scale, r * if i % 2 == 1 { 1.74 } else { 2.02 } * scale);
        *o = (a.cos() * r1, a.sin() * r1, a.cos() * r2, a.sin() * r2);
    }
    out
}
/// The slow movements, from seconds since the dock started: the rays turn 60 degrees in 120 s (a whole step of the
/// pattern, so it never jumps) and breathe between 92% and 105% over 7 s.
pub fn ray_motion(t: f32) -> (f32, f32) {
    let turn = (t / 120.0).fract() * std::f32::consts::FRAC_PI_3;
    (turn, 0.92 + 0.13 * ease(t / 7.0))
}
/// 0 → 1 → 0, smooth at both ends, one way per unit of `x`.
fn ease(x: f32) -> f32 { 0.5 - 0.5 * (x * std::f32::consts::PI).cos() }
/// A twinkling star's opacity, between 0.3 and 0.8, over `d` seconds each way.
pub fn twinkle(t: f32, d: f32, delay: f32) -> f32 { 0.3 + 0.5 * ease((t + delay) / d.max(0.5)) }
/// A star: where it sits in its box (0..1 each way), its diameter, and for the twinkling ones the period and offset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Star { pub x: f32, pub y: f32, pub size: f32, pub d: f32, pub delay: f32 }
/// The same few stars every night, scattered by a fixed sequence so they never jump between frames.
pub fn stars(count: usize) -> Vec<Star> {
    let mut seed: u64 = 11;
    let mut rnd = || { seed = seed * 16807 % 2147483647; seed as f32 / 2147483647.0 };
    (0..count).map(|_| {
        let size = if rnd() < 0.3 { 2.0 } else { 1.3 };
        let (x, y) = (0.04 + rnd() * 0.92, 0.06 + rnd() * 0.84);
        Star { x, y, size, d: 4.0 + rnd() * 4.0, delay: rnd() * 6.0 }
    }).collect()
}
/// How many stars twinkle; the rest hold still.
const TWINKLING: usize = 2;

/// Where a curve goes on the card and how it is drawn.
/// `top` and `bottom` are the highest the sun's centre and the lowest the moon's centre may go, so its rays and the
/// moon itself stay clear of the text and inside the card.
struct Curve { x: f32, w: f32, ay: f32, top: f32, bottom: f32, amp: f32, r: f32, rays: bool, marks: bool, stars: usize, sky: (f32, f32, f32, f32) }

/// The sun's path with the part of the day (or night) already gone lit, the sun or moon on it, and stars at night.
/// It keeps its left-to-right shape in every language.
fn curve(a: &mut App, card: R, c: Curve) {
    let (p, now) = (a.prayers, a.now);
    let (hc, moving) = (a.th.hc, a.cfg.anim && !a.th.hc);
    let t = a.anim;
    let ay = fit(c.ay, c.amp, c.top, c.bottom, &p);
    let sx = |m: f64| c.x + (m / 1440.0) as f32 * c.w;
    let sy = |m: f64| ay - lift(m, &p) as f32 * c.amp;
    let seg = |from: f64, to: f64| {
        let mut pts = vec![];
        let mut m = from;
        while m < to { pts.push(v(sx(m), sy(m))); m += 6.0; }
        pts.push(v(sx(to), sy(to)));
        pts
    };
    // The glow round the sun may reach past the curve's box, but never past the card.
    a.g.clip(card.x, card.y, card.w, card.h);
    let k = a.g.ltr(c.x, c.w);
    let day = is_day(now, &p);
    // Stars first, so everything else is drawn over them. High contrast shows only the data, no scenery.
    let night = nightness(now, &p);
    if !hc && night > 0.01 {
        let (bx, by, bw, bh) = c.sky;
        for (i, s) in stars(c.stars).into_iter().enumerate() {
            let o = if i < TWINKLING && moving { twinkle(t, s.d, s.delay) } else { 0.55 };
            a.g.dot(bx + s.x * bw, by + s.y * bh, s.size / 2.0, alpha(0xFFFFFFFF, o * night));
        }
    }
    a.g.fill(c.x, ay, c.w, 1.0, 0.0, 0x44FFFFFF);
    let parts = gone(now, &p);
    if !hc {
        // A soft tint between the travelled curve and the horizon: warm by day, blue at night, fading toward the line
        // by day and toward the curve at night. Drawn in thin bands, since a shape can only be filled with one colour.
        for &(s, e) in &parts {
            let mut shape = seg(s, e);
            shape.push(v(sx(e), ay));
            shape.push(v(sx(s), ay));
            let ys = shape.iter().map(|q| q.Y);
            let (top, bottom) = if day { (ys.fold(ay, f32::min), ay) } else { (ay, ys.fold(ay, f32::max)) };
            let bands = ((bottom - top) / 1.5).ceil().clamp(1.0, 24.0) as usize;
            let bh = (bottom - top) / bands as f32;
            for b in 0..bands {
                let f = (b as f32 + 0.5) / bands as f32;
                let (col, o) = if day { (0xFFFFD66E, 0.42 + (0.04 - 0.42) * f) } else { (0xFFAFC2FF, 0.03 + (0.20 - 0.03) * f) };
                a.g.clip(c.x - 1.0, top + b as f32 * bh, c.w + 2.0, bh);
                a.g.poly(&shape, alpha(col, o));
                a.g.unclip();
            }
        }
    }
    a.g.line(&seg(0.0, 1440.0), 0x99FFFFFF, 1.3, None);
    for &(s, e) in &parts { a.g.line(&seg(s, e), 0xEBFFFFFF, 1.5, None); }
    if c.marks { for &m in &p { a.g.dot(sx(m), sy(m), 2.3, 0xE6FFFFFF); } }
    let (cx, cy, r) = (sx(now), sy(now), c.r);
    if day {
        if !hc { a.g.glow(cx, cy, r * 2.6, 0x4DFFD66E); a.g.glow(cx, cy, r * 1.3, 0x40FFD66E); }
        if c.rays {
            let (turn, scale) = if moving { ray_motion(t) } else { (0.0, 1.0) };
            let wt = (r * 0.13).max(0.9);
            for (x1, y1, x2, y2) in rays(r, turn, scale) { a.g.line(&[v(cx + x1, cy + y1), v(cx + x2, cy + y2)], 0xE6FFE08A, wt, None); }
        }
        a.g.dot(cx, cy, r, 0xFFFFC94D);
        a.g.glow(cx, cy, r, 0xFFFFF0BE);
    } else {
        let r = r * 1.1;
        if !hc { a.g.glow(cx, cy, r * 2.4, 0x57C8D6FF); }
        let pts: Vec<_> = crescent(r).into_iter().map(|(x, y)| v(cx + x, cy + y)).collect();
        a.g.poly(&pts, 0xFFEEF1FF);
    }
    a.g.unltr(k);
    a.g.unclip();
}

fn paint(a: &mut App, r: R, size: Size) {
    let (p, now) = (a.prayers, a.now);
    let (i, left, at) = next(a);
    let (top, bottom) = sky(a);
    a.sky_card(r, top, bottom);
    let (ix, iw) = (r.x + 12.0, r.w - 24.0);
    let name = t(calc::NAMES[i]);
    if size == Size::S {
        // The next prayer on the leading side, a miniature of the curve on the trailing side.
        let (x, w) = (r.x + 10.0, r.w - 20.0);
        let (cw, ch) = (46.0, 30.0);
        let cx = x + w - cw;
        a.g.text(name, x, r.y + 7.0, w - cw - 4.0, 16.0, META, 400, SOFT, Al::L);
        a.g.text(&a.hm_full(at), x, r.y + 22.0, w - cw - 4.0, 22.0, 17.0, 600, WHITE, Al::L);
        a.g.text(&tf("in {0}", &[&span(left)]), x, r.y + 42.0, w, 16.0, META, 400, SOFT, Al::L);
        curve(a, r, Curve { x: cx, w: cw, ay: r.y + 27.0, top: r.y + 12.0, bottom: r.y + 40.0, amp: 9.0, r: 3.6, rays: false, marks: false, stars: 5, sky: (cx, r.y + 6.0, cw, ch + 4.0) });
        return;
    }
    // A long translation steps down in size before it is cut off.
    let title = tf("{0} in {1}", &[name, &span(left)]);
    let fit = [TITLE, 16.0, 14.5].into_iter().find(|&z| a.g.width(&title, z, 600) <= iw - 98.0).unwrap_or(13.5);
    a.g.text(&title, ix, r.y + 9.0, iw - 98.0, 24.0, fit, 600, WHITE, Al::L);
    if size == Size::L {
        a.g.text(&tf("Azan {0}, {1}", &[&a.hm_full(at), &a.cfg.place]), ix, r.y + 33.0, iw, 16.0, META, 400, SOFT, Al::L);
        // The same curve at full width, with a mark at each prayer time.
        curve(a, r, Curve { x: ix, w: iw, ay: r.y + 92.0, top: r.y + 64.0, bottom: r.y + 133.0, amp: 24.0, r: 7.0, rays: true, marks: true, stars: 12, sky: (ix, r.y + 56.0, iw, 72.0) });
    } else {
        a.g.text(&tf("Azan {0}, {1}", &[&a.hm_full(at), &a.cfg.place]), ix, r.y + 33.0, iw - 110.0, 16.0, META, 400, SOFT, Al::L);
        let (aw, ay) = (96.0, r.y + 32.0);
        let ax = ix + iw - aw;
        curve(a, r, Curve { x: ax, w: aw, ay, top: r.y + 18.0, bottom: r.y + 53.5, amp: 17.0, r: 5.0, rays: true, marks: false, stars: 8, sky: (ax, r.y + 5.0, aw, 50.0) });
    }
    let ty = r.y + r.h - 48.0;
    let cw = (iw + 8.0) / 6.0;
    let (pill, pill_ink) = (a.th.pill, a.th.pill_ink);
    for j in 0..6 {
        let x = ix - 4.0 + j as f32 * cw;
        let on = j == i;
        if on { a.g.fill(x, ty, cw, 39.0, 7.0, pill); }
        let past = p[j] < now && at >= now;
        a.g.text(t(calc::NAMES[j]), x, ty + 3.0, cw, 15.0, META, if on { 600 } else { 400 }, if on { pill_ink } else { SOFT }, Al::C);
        a.g.text(&a.hm(p[j]), x, ty + 18.0, cw, 18.0, VALUE, 600, if on { pill_ink } else if past { 0xC8FFFFFF } else { WHITE }, Al::C);
    }
}
/// Only the sun's rays and two stars move, slowly, and only while animation is on.
fn animated(a: &App) -> bool {
    if !a.cfg.anim || a.th.hc { return false; }
    let p = a.prayers;
    // The rays show on the medium and large cards only; small tiles draw a plain sun.
    let wide = a.cols() > 1 && a.cfg.layout.iter().any(|e| e.0 == PRAYER && e.1 != Size::S);
    (is_day(a.now, &p) && wide) || nightness(a.now, &p) > 0.01
}

/// Where the times are for, how they are worked out, and fine adjustment.
fn settings(a: &mut App, y: f32) -> f32 {
    use crate::ui::{IW, IX};
    let c = a.cfg.clone();
    let (ink, ink2, dim, track, hover, field) = (a.th.ink, a.th.ink2, a.th.dim, a.th.track, a.th.hover, a.th.field);
    let ph = 466.0;
    a.s_card(y, ph);
    a.s_title(t("Prayer times"), y);
    // Where: a city from the built-in world list, or the PC's own position from Windows.
    a.s_seg(y + 29.0, &[(t("Choose city"), Act::Locate(false), !c.locate), (t("Detect location"), Act::Locate(true), c.locate)]);
    let country = crate::places::country_name(&c.cc);
    if !c.locate {
        a.s_pick(t("Country"), country, y + 62.0, Act::Country);
        a.s_pick(t("City"), &c.place, y + 93.0, Act::City);
    } else {
        let (line, warn) = if a.loc_busy { (t("Finding this PC's location\u{2026}").to_string(), false) }
            else if let Some(e) = &a.loc_err { (t(e).to_string(), true) } else { (format!("{}, {}", c.place, country), false) };
        let amber = a.th.amber;
        a.g.text(&line, IX, y + 62.0, IW, 28.0, BODY, if warn { 400 } else { 600 }, if warn { amber } else { ink }, Al::L);
        let coords = n(&format!("{:.2}\u{B0} {}, {:.2}\u{B0} {}", c.lat.abs(), if c.lat >= 0.0 { "N" } else { "S" }, c.lon.abs(), if c.lon >= 0.0 { "E" } else { "W" }));
        a.g.text(&coords, IX, y + 93.0, 160.0, 28.0, META, 400, ink2, Al::L);
        let (label, act) = if a.loc_err.is_some() { (t("Windows settings"), Act::LocSettings) } else { (t("Update now"), Act::Relocate) };
        let tw = a.g.width(label, META, 600);
        let hot = a.zone(IX + IW - tw - 6.0, y + 96.0, tw + 6.0, 22.0, act);
        let link = a.th.link;
        a.g.text(label, IX + IW - tw - 6.0, y + 93.0, tw + 6.0, 28.0, META, 600, if hot { ink } else { link }, Al::R);
    }
    let z = y + 64.0;
    a.s_pick(t("Madhab"), t(calc::SCHOOLS[c.school]), z + 60.0, Act::School);
    a.s_pick(t("Method"), t(calc::METHODS[c.method].0), z + 91.0, Act::Method);
    let asr = if c.school == 0 { t("Asr: shadow twice the object's height") } else { t("Asr: shadow equal to the object's height") };
    a.g.text(asr, IX, z + 120.0, IW, 16.0, META, 400, ink2, Al::L);
    a.g.text(t("Hijri date"), IX, z + 140.0, 90.0, 28.0, BODY, 400, ink, Al::L);
    let hj = a.hijri_text();
    a.g.text(&hj, IX + 90.0, z + 140.0, IW - 90.0 - 64.0, 28.0, META, 400, ink2, Al::R);
    for (s, d, o) in [('\u{E738}', -1, 56.0), ('\u{E710}', 1, 26.0)] {
        let hot = a.zone(IX + IW - o, z + 141.0, 26.0, 26.0, Act::Hijri(d));
        a.g.fill(IX + IW - o, z + 141.0, 26.0, 26.0, 6.0, if hot { hover } else { field });
        a.g.icon(s, IX + IW - o, z + 141.0, 26.0, 26.0, 10.0, ink);
    }
    // Fine-tuning, so the times can match a local mosque's timetable.
    a.g.fill(IX, z + 176.0, IW, 1.0, 0.0, track);
    a.g.text(t("Adjust each time"), IX, z + 182.0, 150.0, 18.0, BODY, 600, ink, Al::L);
    if c.adjust.iter().any(|&x| x != 0) {
        let hot = a.zone(IX + IW - 60.0, z + 180.0, 60.0, 22.0, Act::ResetAdjust);
        let link = a.th.link;
        a.g.text(t("Reset"), IX + IW - 60.0, z + 182.0, 60.0, 18.0, META, 600, if hot { ink } else { link }, Al::R);
    } else { a.g.text(t("minutes"), IX + IW - 80.0, z + 182.0, 80.0, 18.0, META, 400, ink2, Al::R); }
    for i in 0..6 {
        let ry = z + 206.0 + i as f32 * 28.0;
        let tm = a.prayers[i];
        a.g.text(t(calc::NAMES[i]), IX, ry, 80.0, 26.0, BODY, 400, ink, Al::L);
        a.g.text(&a.hm_full(tm), IX + 80.0, ry, 80.0, 26.0, META, 400, ink2, Al::L);
        let d = c.adjust[i];
        let val = n(&if d == 0 { "0".to_string() } else if d > 0 { format!("+{d}") } else { format!("\u{2212}{}", -d) });
        a.g.text(&val, IX + IW - 60.0, ry, 34.0, 26.0, BODY, 600, if d == 0 { ink2 } else { ink }, Al::C);
        for (s, step, x) in [('\u{E738}', -1, IX + IW - 86.0), ('\u{E710}', 1, IX + IW - 26.0)] {
            let hot = a.zone(x, ry + 1.0, 26.0, 24.0, Act::Adjust(i, step));
            a.g.fill(x, ry + 1.0, 26.0, 24.0, 6.0, if hot { hover } else { field });
            a.g.icon(s, x, ry + 1.0, 26.0, 24.0, 10.0, ink);
        }
    }
    a.g.text(t("City list from GeoNames.org, CC BY 4.0"), IX, z + 376.0, IW, 18.0, META, 400, dim, Al::L);
    ph + GAP
}

#[cfg(test)]
mod tests {
    use super::*;
    const P: [f64; 6] = [331.0, 418.0, 724.0, 925.0, 1025.0, 1109.0];
    #[test]
    fn curve_crosses_the_line_at_sunrise_and_maghrib() {
        // Dhuhr is not quite halfway between sunrise and Maghrib, so the crossing is close rather than exact.
        assert!(lift(P[1], &P).abs() < 0.02);
        assert!(lift(P[4], &P).abs() < 0.02);
        assert!(lift(P[2], &P) > 0.0 && lift(0.0, &P) < 0.0);
        assert!(is_day(816.0, &P) && !is_day(1290.0, &P) && !is_day(210.0, &P));
    }
    #[test]
    fn the_curve_stays_on_the_card_in_every_season() {
        // Lahore in December fits as the card has always drawn it, so the medium card does not move.
        assert_eq!(fit(32.0, 17.0, 18.0, 53.5, &P), 32.0);
        // A long summer day lowers the line so the sun stays clear of the card's top; a short winter day raises it
        // so the moon stays clear of the times. Either way the whole curve is inside the box.
        let summer = [97.0, 241.0, 725.0, 1050.0, 1205.0, 1346.0];
        let winter = [384.0, 567.0, 725.0, 773.0, 879.0, 1059.0];
        for q in [&summer, &winter, &P] {
            let ay = fit(32.0, 17.0, 18.0, 53.5, q);
            let (hi, lo) = (ay - lift(q[2], q) as f32 * 17.0, ay - lift(q[2] + 720.0, q) as f32 * 17.0);
            assert!(hi >= 18.0 - 1e-3 && lo <= 53.5 + 1e-3, "{hi} {lo}");
        }
        assert!(fit(32.0, 17.0, 18.0, 53.5, &summer) > 32.0 && fit(32.0, 17.0, 18.0, 53.5, &winter) < 32.0);
        // Times that cannot be worked out leave the line where it was, and a box too small never panics.
        assert_eq!(fit(32.0, 17.0, 18.0, 53.5, &[f64::NAN; 6]), 32.0);
        assert!(fit(32.0, 17.0, 30.0, 31.0, &P).is_finite());
    }
    #[test]
    fn stars_fade_with_dusk_and_dawn() {
        assert_eq!(nightness(816.0, &P), 0.0);
        assert_eq!(nightness(1290.0, &P), 1.0);
        assert_eq!(nightness(210.0, &P), 1.0);
        assert!((nightness((P[4] + P[5]) / 2.0, &P) - 0.5).abs() < 1e-6);
        assert!((nightness((P[0] + P[1]) / 2.0, &P) - 0.5).abs() < 1e-6);
        // Times that cannot be worked out (far north in summer) must not break anything.
        assert_eq!(nightness(600.0, &[f64::NAN; 6]), 0.0);
        assert_eq!(nightness(1200.0, &[300.0, 400.0, 700.0, 900.0, 1000.0, 1000.0]), 1.0);
    }
    #[test]
    fn the_part_already_gone() {
        assert_eq!(gone(816.0, &P), vec![(P[1], 816.0)]);
        assert_eq!(gone(1290.0, &P), vec![(P[4], 1290.0)]);
        assert_eq!(gone(210.0, &P), vec![(P[4], 1440.0), (0.0, 210.0)]);
        assert_eq!(gone(0.0, &P), vec![(P[4], 1440.0)]);
        assert!(gone(f64::NAN, &P).iter().all(|s| s.1 > s.0));
    }
    #[test]
    fn crescent_is_a_closed_moon_shape() {
        let c = crescent(10.0);
        assert!(c.len() > 30);
        // Every point lies on or inside the moon's disc, and the shape is thin: it never covers the cut-out's middle.
        assert!(c.iter().all(|&(x, y)| (x * x + y * y).sqrt() <= 10.01));
        let (s, co) = (-24f32).to_radians().sin_cos();
        let (mx, my) = (5.0 * co + 1.6 * s, 5.0 * s - 1.6 * co);
        assert!(c.iter().all(|&(x, y)| ((x - mx).powi(2) + (y - my).powi(2)).sqrt() >= 8.8 - 0.01));
        // The two ends meet: the last point is next to the first.
        let (a, b) = (c[0], c[c.len() - 1]);
        assert!(((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt() < 3.0);
    }
    #[test]
    fn rays_alternate_and_move_slowly() {
        let r = rays(5.0, 0.0, 1.0);
        let len = |q: (f32, f32, f32, f32)| (q.2 * q.2 + q.3 * q.3).sqrt();
        assert!((len(r[0]) - 10.1).abs() < 1e-3 && (len(r[1]) - 8.7).abs() < 1e-3);
        assert!(((r[0].0 * r[0].0 + r[0].1 * r[0].1).sqrt() - 7.5).abs() < 1e-3);
        let (t0, s0) = ray_motion(0.0);
        assert_eq!((t0, s0), (0.0, 0.92));
        let (t1, s1) = ray_motion(7.0);
        assert!((s1 - 1.05).abs() < 1e-5);
        assert!((t1 - 7.0 / 120.0 * std::f32::consts::FRAC_PI_3).abs() < 1e-5);
        assert!(ray_motion(119.9).0 < std::f32::consts::FRAC_PI_3 && ray_motion(120.0).0 < 1e-4);
        for k in 0..100 { let o = twinkle(k as f32 * 0.37, 5.0, 1.0); assert!((0.3..=0.8).contains(&o)); }
    }
    #[test]
    fn stars_stay_put_and_in_their_box() {
        let a = stars(12);
        assert_eq!(a, stars(12));
        assert!(a.iter().all(|s| (0.0..=1.0).contains(&s.x) && (0.0..=1.0).contains(&s.y) && (4.0..=8.0).contains(&s.d)));
        assert_eq!(stars(5)[..], a[..5]);
    }
}
