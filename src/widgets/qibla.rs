//! Qibla and sun: the direction and distance of the Kaaba from the prayer-times location, sunrise and sunset,
//! and on the large card the moon's phase and the length of the day. Nothing goes online.
use super::*;
use super::praytimes::span;
use std::f64::consts::{PI, TAU};

#[derive(Default)]
pub struct State {
    /// Miles instead of kilometres, read once from the Windows region (only the US uses miles).
    miles: Option<bool>,
}

pub static SPEC: Spec = Spec { id: "qibla", name: "Qibla and sun", height, paint, click: no_click, tick: no_tick, data: no_data, settings: no_settings, animated: still };

/// The Kaaba, in degrees.
pub const KAABA: (f64, f64) = (21.4225, 39.8262);
/// Mean radius of the Earth in kilometres.
const EARTH_KM: f64 = 6371.0088;
/// Days from one new moon to the next, and a known new moon (6 January 2000, 18:14 UTC) as a Julian day.
const SYNODIC: f64 = 29.530588853;
const NEW_MOON: f64 = 2451550.26;

/// The great-circle initial bearing from (lat, lon) to the Kaaba, in degrees clockwise from true north, 0..360.
/// At the Kaaba itself, and for coordinates that are not numbers, it answers 0 rather than NaN.
pub fn bearing(lat: f64, lon: f64) -> f64 {
    let (p1, p2) = (lat.to_radians(), KAABA.0.to_radians());
    let dl = (KAABA.1 - lon).to_radians();
    let y = dl.sin() * p2.cos();
    let x = p1.cos() * p2.sin() - p1.sin() * p2.cos() * dl.cos();
    let b = y.atan2(x).to_degrees().rem_euclid(360.0);
    // rem_euclid can round up to exactly 360 for a tiny negative angle.
    if b.is_finite() && b < 360.0 { b } else { 0.0 }
}
/// The great-circle distance from (lat, lon) to the Kaaba in kilometres (haversine).
pub fn distance_km(lat: f64, lon: f64) -> f64 {
    let (p1, p2) = (lat.to_radians(), KAABA.0.to_radians());
    let (dp, dl) = (p2 - p1, (KAABA.1 - lon).to_radians());
    let h = ((dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2)).clamp(0.0, 1.0);
    let d = 2.0 * EARTH_KM * h.sqrt().atan2((1.0 - h).sqrt());
    if d.is_finite() { d } else { 0.0 }
}
/// Which of the eight compass points a bearing is nearest: 0 north, 1 north-east, ... 7 north-west.
pub fn point(b: f64) -> usize { ((b.rem_euclid(360.0) / 45.0).round() as usize) % 8 }
fn point_word(i: usize) -> &'static str {
    match i % 8 { 0 => t("north"), 1 => t("north-east"), 2 => t("east"), 3 => t("south-east"), 4 => t("south"), 5 => t("south-west"), 6 => t("west"), _ => t("north-west") }
}
fn point_abbr(i: usize) -> &'static str {
    match i % 8 { 0 => t("N"), 1 => t("NE"), 2 => t("E"), 3 => t("SE"), 4 => t("S"), 5 => t("SW"), 6 => t("W"), _ => t("NW") }
}
/// A whole number with thousands separated by commas: 3480 becomes "3,480".
pub fn group(v: f64) -> String {
    let s = (v.max(0.0).round() as u64).to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() { if i > 0 && (s.len() - i) % 3 == 0 { out.push(','); } out.push(c); }
    out
}
/// How far through the synodic month the moon is (0 new, 0.5 full) and the share of its disc that is lit, 0..1,
/// at a Julian day.
pub fn moon(jd: f64) -> (f64, f64) {
    let f = ((jd - NEW_MOON) / SYNODIC).rem_euclid(1.0);
    let f = if f.is_finite() { f } else { 0.0 };
    (f, (1.0 - (TAU * f).cos()) / 2.0)
}
/// The phase's name, from how far through the month the moon is.
fn phase_name(f: f64) -> &'static str {
    match ((f * 8.0).round() as usize) % 8 {
        0 => t("New moon"), 1 => t("Waxing crescent"), 2 => t("First quarter"), 3 => t("Waxing gibbous"),
        4 => t("Full moon"), 5 => t("Waning gibbous"), 6 => t("Last quarter"), _ => t("Waning crescent"),
    }
}

/// Sunrise and sunset today in local minutes, and the PC's offset from UTC in minutes.
/// `a.prayers[4]` is Maghrib, not sunset: some methods put Maghrib well after sunset, and the user's adjustments
/// and the Karachi timetable's safety minutes are added to both. So the offset is worked back out of the sunrise
/// time (the same for every method) and the sun's own times are computed again without any of that.
fn sun_times(a: &App) -> (f64, f64, f64) {
    let (date, lat, lon, method) = (a.date, a.cfg.lat, a.cfg.lon, a.cfg.method);
    let extra = a.cfg.adjust[1] as f64 + if method == 0 { 1.0 } else { 0.0 };
    let tz = sun_offset(a.prayers[1] - extra, crate::prayer::times(date, lat, lon, 0.0, 1, false)[1]);
    let p = crate::prayer::times(date, lat, lon, tz, 1, false);
    (p[1], p[4], tz)
}
/// The zone offset from a sunrise shown in local time and the same sunrise computed for UTC; 0 if either is not a number.
fn sun_offset(local: f64, utc: f64) -> f64 {
    let tz = (local - utc).round();
    if tz.is_finite() && tz.abs() <= 1440.0 { tz } else { 0.0 }
}

fn height(_: &App, size: Size, _w: f32) -> f32 { match size { Size::S => 62.0, Size::M => 104.0, Size::L => 152.0 } }

/// A compass rose `d` across centred on (cx, cy): ring, four ticks with "N" at the top, and an arrow along the bearing.
/// It is a picture, so it keeps its shape in right-to-left languages. North is always up: it shows a bearing, not
/// which way the PC faces.
fn compass(a: &mut App, cx: f32, cy: f32, d: f32, b: f64) {
    let s = d / 64.0;
    let (track, dim, ink, teal, ink2) = (a.th.track, a.th.dim, a.th.ink, a.th.teal, a.th.ink2);
    let k = a.g.ltr(cx - d / 2.0, d);
    // The ring leaves a gap at the top for the "N", so the letter never sits on the line at small sizes.
    let ring: Vec<_> = (0..=40).map(|i| {
        let th = (24.0 + 312.0 * i as f32 / 40.0).to_radians();
        v(cx + 30.5 * s * th.sin(), cy - 30.5 * s * th.cos())
    }).collect();
    a.g.line(&ring, track, 3.0 * s, None);
    for (dx, dy) in [(0.0, 1.0), (1.0, 0.0), (-1.0, 0.0)] {
        a.g.line(&[v(cx + dx * 27.0 * s, cy + dy * 27.0 * s), v(cx + dx * 21.0 * s, cy + dy * 21.0 * s)], dim, 2.0 * s, None);
    }
    // North is marked with a letter in place of its tick.
    let ns = (16.0 * s).max(8.5);
    a.g.text(point_abbr(0), cx - 10.0, cy - 25.0 * s - ns * 0.6, 20.0, ns * 1.2, ns, 600, ink2, Al::C);
    let (sn, cs) = ((b.to_radians()).sin() as f32, (b.to_radians()).cos() as f32);
    let rot = |x: f32, y: f32| v(cx + (x * cs - y * sn) * s, cy + (x * sn + y * cs) * s);
    a.g.poly(&[rot(0.0, -23.0), rot(8.0, -6.0), rot(-8.0, -6.0)], teal);
    a.g.line(&[rot(0.0, -8.0), rot(0.0, 12.0)], teal, 3.5 * s, None);
    a.g.dot(cx, cy, 3.5 * s, ink);
    a.g.unltr(k);
}

/// The moon as it looks tonight, `r` in radius: the lit part bright, the rest faint. Mirrored south of the equator,
/// where the moon waxes from the left.
fn moon_pic(a: &mut App, cx: f32, cy: f32, r: f32, f: f64, south: bool) {
    // On a light card the lit part is a pale moon colour and the shadow grey, so it does not read as a new moon.
    let light = a.th.light;
    let (lit, dark) = if light { (0xFFFBF3D5, alpha(a.th.ink2, 0.45)) } else { (a.th.ink, a.th.track) };
    let k = a.g.ltr(cx - r, 2.0 * r);
    a.g.dot(cx, cy, r, dark);
    let c = (TAU * f).cos() as f32;
    let waxing = f < 0.5;
    let right = waxing != south;
    // The lit part runs along the limb on one side and back along the terminator, an ellipse of half-width r*|c|.
    let steps = 24;
    let mut p = Vec::with_capacity(2 * steps + 2);
    for i in 0..=steps {
        let th = PI as f32 * i as f32 / steps as f32;
        let (dx, dy) = (r * th.sin(), -r * th.cos());
        p.push(v(if right { cx + dx } else { cx - dx }, cy + dy));
    }
    for i in (0..=steps).rev() {
        let th = PI as f32 * i as f32 / steps as f32;
        let (dx, dy) = (r * th.sin() * c, -r * th.cos());
        p.push(v(if right { cx + dx } else { cx - dx }, cy + dy));
    }
    a.g.poly(&p, lit);
    if light { a.g.stroke(cx - r, cy - r, 2.0 * r, 2.0 * r, r, alpha(a.th.ink, 0.3), 1.0); }
    a.g.unltr(k);
}

fn paint(a: &mut App, r: R, size: Size) {
    a.card(r);
    let (ink, ink2, track) = (a.th.ink, a.th.ink2, a.th.track);
    let (lat, lon) = (a.cfg.lat, a.cfg.lon);
    let b = bearing(lat, lon);
    let deg = n(&format!("{:.0}\u{B0}", b.round() % 360.0));
    let pt = point(b);
    if size == Size::S {
        let x = r.x + 10.0;
        compass(a, x + 20.0, r.y + 31.0, 40.0, b);
        let (tx, tw) = (x + 50.0, r.w - 70.0);
        a.g.text(t("Qibla"), tx, r.y + 12.0, tw, 16.0, META, 400, ink2, Al::L);
        a.g.text(&tf("{0} {1}", &[&deg, point_abbr(pt)]), tx, r.y + 28.0, tw, 22.0, 15.0, 600, ink, Al::L);
        return;
    }
    let (ix, iw, y) = (r.x + 12.0, r.w - 24.0, r.y);
    a.g.text(t("Qibla and sun"), ix, y + 8.0, iw * 0.6, 18.0, BODY, 600, ink, Al::L);
    let place = a.cfg.place.clone();
    a.g.text(&place, ix + iw * 0.6, y + 8.0, iw * 0.4, 18.0, META, 400, ink2, Al::R);
    compass(a, ix + 30.0, y + 62.0, 60.0, b);
    // Kilometres, or miles in the US. Screenshots never read the region.
    let miles = if a.demo { false } else { *a.ws.qibla.miles.get_or_insert_with(|| crate::sys::country().eq_ignore_ascii_case("US")) };
    let km = distance_km(lat, lon);
    let far = if miles { tf("{0}, {1} mi", &[point_word(pt), &n(&group(km / 1.609344))]) } else { tf("{0}, {1} km", &[point_word(pt), &n(&group(km))]) };
    let (tx, tw) = (ix + 72.0, iw - 72.0);
    let head = tf("Qibla {0}", &[&deg]);
    let hw = a.g.width(&head, BODY, 600).min(tw);
    a.g.text(&head, tx, y + 29.0, hw + 1.0, 20.0, BODY, 600, ink, Al::L);
    a.g.text(&far, tx + hw + 6.0, y + 29.0, tw - hw - 6.0, 20.0, META, 400, ink2, Al::L);
    a.g.fill(tx, y + 54.0, tw, 1.0, 0.0, track);
    let (rise, set, tz) = sun_times(a);
    for (i, (label, m)) in [(t("Sunrise"), rise), (t("Sunset"), set)].into_iter().enumerate() {
        let ry = y + 59.0 + i as f32 * 19.0;
        a.g.text(label, tx, ry, tw - 80.0, 18.0, META, 400, ink2, Al::L);
        a.g.text(&a.hm_full(m), tx + tw - 90.0, ry, 90.0, 18.0, BODY, 600, ink, Al::R);
    }
    if size != Size::L { return; }
    // The moon tonight and the length of the day.
    a.g.fill(ix, y + 102.0, iw, 1.0, 0.0, track);
    let (yy, mm, dd) = a.date;
    // The phase is reckoned in UTC: the local date and time less the PC's offset.
    let (f, lit) = moon(crate::prayer::julian(yy, mm, dd) + (a.now - tz) / 1440.0);
    moon_pic(a, ix + 30.0, y + 126.0, 11.0, f, lat < 0.0);
    a.g.text(phase_name(f), tx, y + 110.0, tw * 0.55, 18.0, BODY, 600, ink, Al::L);
    a.g.text(&tf("{0}% lit", &[&n(&format!("{:.0}", lit * 100.0))]), tx, y + 128.0, tw * 0.55, 16.0, META, 400, ink2, Al::L);
    a.g.text(t("Day length"), tx + tw * 0.5, y + 110.0, tw * 0.5, 18.0, META, 400, ink2, Al::R);
    a.g.text(&span(set - rise), tx + tw * 0.4, y + 128.0, tw * 0.6, 18.0, BODY, 600, ink, Al::R);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn london_and_lahore() {
        let (b, d) = (bearing(51.5074, -0.1278), distance_km(51.5074, -0.1278));
        assert!((b - 119.0).abs() < 1.0, "London bearing {b}");
        assert!((d - 4790.0).abs() < 30.0, "London distance {d}");
        let (b, d) = (bearing(31.5204, 74.3587), distance_km(31.5204, 74.3587));
        // The brief says "about 259"; the great-circle bearing is 260.37 (qibla finders give 260.3 too).
        assert!((b - 260.37).abs() < 0.05, "Lahore bearing {b}");
        // The mockup's 3,480 km is a placeholder: 10.1 degrees of latitude and 34.5 of longitude make about 3,600 km.
        assert!((d - 3598.0).abs() < 5.0, "Lahore distance {d}");
        assert_eq!(point(259.0), 6);
        assert_eq!(point(119.0), 3);
    }
    #[test]
    fn no_nan_anywhere() {
        for (lat, lon) in [(90.0, 0.0), (-90.0, 0.0), (0.0, 180.0), (0.0, -180.0), (21.4225, 39.8262), (-21.4225, -140.1738), (89.9999, 179.9999), (f64::NAN, 0.0)] {
            let (b, d) = (bearing(lat, lon), distance_km(lat, lon));
            assert!(b.is_finite() && (0.0..360.0).contains(&b), "{lat},{lon}: {b}");
            assert!(d.is_finite() && (0.0..=20016.0).contains(&d), "{lat},{lon}: {d}");
        }
        // At the Kaaba there is no direction and no distance.
        assert!(distance_km(KAABA.0, KAABA.1) < 0.001);
        // The antipode is half the world away.
        assert!((distance_km(-KAABA.0, KAABA.1 - 180.0) - 20015.1).abs() < 1.0);
        assert!(moon(f64::NAN).0.is_finite());
    }
    #[test]
    fn moon_phases() {
        let jd = |y, m, d| crate::prayer::julian(y, m, d) + 0.5;
        // New moon 9 Dec 2026 and 8 Apr 2024 (the eclipse); full moon 24 Dec 2026 and 13 Jan 2025.
        for (y, m, d) in [(2026, 12, 9), (2024, 4, 8)] { let (f, lit) = moon(jd(y, m, d)); assert!(lit < 0.03, "{y}-{m}-{d} {lit}"); assert_eq!(phase_name(f), "New moon"); }
        for (y, m, d) in [(2026, 12, 24), (2025, 1, 13)] { let (f, lit) = moon(jd(y, m, d)); assert!(lit > 0.97, "{y}-{m}-{d} {lit}"); assert_eq!(phase_name(f), "Full moon"); }
        // First quarter 17 Dec 2026: about half lit and waxing.
        let (f, lit) = moon(jd(2026, 12, 17));
        assert!((lit - 0.5).abs() < 0.12 && f < 0.5, "{f} {lit}");
    }
    #[test]
    fn sunset_is_not_maghrib() {
        // Lahore, 19 Dec 2026, UTC+5, Karachi method with its safety minutes and a +2 min user adjustment.
        let (date, lat, lon) = ((2026, 12, 19), 31.5204, 74.3587);
        let shown = crate::prayer::times(date, lat, lon, 300.0, 0, true);
        let tz = sun_offset(shown[1] + 2.0 - 3.0, crate::prayer::times(date, lat, lon, 0.0, 1, false)[1]);
        assert_eq!(tz, 300.0);
        let p = crate::prayer::times(date, lat, lon, tz, 1, false);
        // Sunset in Lahore that day is about 5:02 PM; the Karachi Maghrib shown on the prayer card is 3 min later.
        assert!((p[4] - (17.0 * 60.0 + 2.0)).abs() <= 2.0, "sunset {}", p[4]);
        assert_eq!(shown[4] - p[4], 3.0);
        assert_eq!(sun_offset(f64::NAN, 0.0), 0.0);
    }
    #[test]
    fn thousands() {
        assert_eq!(group(3480.4), "3,480");
        assert_eq!(group(999.0), "999");
        assert_eq!(group(12345.0), "12,345");
        assert_eq!(group(1000000.0), "1,000,000");
        assert_eq!(group(-5.0), "0");
    }
}
