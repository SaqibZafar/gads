//! Prayer times: the next prayer, the day's six times and the sun's path, on a sky that follows the time of day.
use super::*;
use crate::prayer as calc;

#[derive(Default)]
pub struct State {}

pub static SPEC: Spec = Spec { id: "prayer", name: "Prayer times", height, paint, click: no_click, tick: no_tick, data: no_data, settings, animated: still };

const WHITE: Argb = 0xFFF3F6F9;
fn height(_: &App, size: Size, _w: f32) -> f32 { match size { Size::S => 62.0, _ => 108.0 } }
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
fn paint(a: &mut App, r: R, size: Size) {
    let (p, now) = (a.prayers, a.now);
    let (i, left, at) = next(a);
    let (top, bottom) = sky(a);
    a.sky_card(r, top, bottom);
    let (ix, iw) = (r.x + 12.0, r.w - 24.0);
    let name = t(calc::NAMES[i]);
    if size == Size::S {
        let (x, w) = (r.x + 10.0, r.w - 20.0);
        a.g.text(name, x, r.y + 7.0, w, 16.0, META, 400, 0xDDFFFFFF, Al::L);
        a.g.text(&a.hm_full(at), x, r.y + 22.0, w, 22.0, 17.0, 600, WHITE, Al::L);
        a.g.text(&tf("in {0}", &[&span(left)]), x, r.y + 42.0, w, 16.0, META, 400, 0xDDFFFFFF, Al::L);
        return;
    }
    a.g.text(&tf("{0} in {1}", &[name, &span(left)]), ix, r.y + 9.0, iw - 98.0, 24.0, TITLE, 600, WHITE, Al::L);
    a.g.text(&tf("Azan {0}, {1}", &[&a.hm_full(at), &a.cfg.place]), ix, r.y + 33.0, iw - 110.0, 16.0, META, 400, 0xDDFFFFFF, Al::L);
    // The sun's path. It keeps its left-to-right shape in every language.
    let (aw, ay) = (96.0, r.y + 32.0);
    let ax = ix + iw - aw;
    let k = a.g.ltr(ax, aw);
    let half = ((p[4] - p[1]) / 1440.0 * std::f64::consts::PI).cos();
    let sy = |m: f64| ay - (((m - p[2]) / 1440.0 * std::f64::consts::TAU).cos() - half) as f32 * 17.0;
    let sx = |m: f64| ax + (m / 1440.0) as f32 * aw;
    a.g.fill(ax, ay, aw, 1.0, 0.0, 0x44FFFFFF);
    let path: Vec<_> = (0..=48).map(|i| v(sx(i as f64 * 30.0), sy(i as f64 * 30.0))).collect();
    a.g.line(&path, 0x99FFFFFF, 1.3, None);
    let (cx, cy) = (sx(now), sy(now));
    let day = now > p[1] && now < p[4];
    a.g.dot(cx, cy, 8.0, 0x2EFFFFFF);
    a.g.dot(cx, cy, 4.5, if day { 0xFFFFDF9A } else { 0xFFE3E9FF });
    a.g.unltr(k);
    let cw = (iw + 8.0) / 6.0;
    let (pill, pill_ink) = (a.th.pill, a.th.pill_ink);
    for j in 0..6 {
        let x = ix - 4.0 + j as f32 * cw;
        let on = j == i;
        if on { a.g.fill(x, r.y + 60.0, cw, 39.0, 7.0, pill); }
        let past = p[j] < now && at >= now;
        a.g.text(t(calc::NAMES[j]), x, r.y + 63.0, cw, 15.0, META, if on { 600 } else { 400 }, if on { pill_ink } else { 0xDDFFFFFF }, Al::C);
        a.g.text(&a.hm(p[j]), x, r.y + 78.0, cw, 18.0, VALUE, 600, if on { pill_ink } else if past { 0xC8FFFFFF } else { WHITE }, Al::C);
    }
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
