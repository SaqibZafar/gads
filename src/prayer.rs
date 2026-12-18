//! Prayer times (solar-angle method) and the tabular Hijri calendar. All times are minutes after local midnight.
pub const NAMES: [&str; 6] = ["Fajr", "Sunrise", "Dhuhr", "Asr", "Maghrib", "Isha"];
/// name, Fajr angle, Isha angle (negative = fixed minutes after Maghrib), Maghrib angle (0 = sunset).
/// The first five keep their old positions so saved settings still point at the same method.
pub const METHODS: [(&str, f64, f64, f64); 18] = [
    ("Karachi", 18.0, 18.0, 0.0),
    ("Muslim World League", 18.0, 17.0, 0.0),
    ("North America (ISNA)", 15.0, 15.0, 0.0),
    ("Egypt", 19.5, 17.5, 0.0),
    ("Umm al-Qura, Makkah", 18.5, -90.0, 0.0),
    ("Gulf region", 19.5, -90.0, 0.0),
    ("Dubai", 18.2, 18.2, 0.0),
    ("Kuwait", 18.0, 17.5, 0.0),
    ("Qatar", 18.0, -90.0, 0.0),
    ("Singapore", 20.0, 18.0, 0.0),
    ("Malaysia (JAKIM)", 20.0, 18.0, 0.0),
    ("Indonesia (Kemenag)", 20.0, 18.0, 0.0),
    ("Turkey (Diyanet)", 18.0, 17.0, 0.0),
    ("France (UOIF)", 12.0, 12.0, 0.0),
    ("Russia", 16.0, 15.0, 0.0),
    ("Moonsighting Committee", 18.0, 18.0, 0.0),
    ("Tehran (Shia)", 17.7, 14.0, 4.5),
    ("Jafari, Qum (Shia)", 16.0, 14.0, 4.0),
];
/// Schools of law. Only the Hanafi school sets Asr later (shadow twice an object's length); Jafari goes with the Shia methods.
pub const SCHOOLS: [&str; 5] = ["Hanafi", "Shafi'i", "Maliki", "Hanbali", "Jafari (Shia)"];
pub const JAFARI: usize = 4;
/// Methods from this index on are Shia methods.
pub const SHIA: usize = 16;
/// Method and school that most people in a country use.
pub fn regional(country: &str) -> (usize, usize) {
    let m = match country {
        "PK" | "IN" | "BD" | "AF" => 0,
        "SA" | "YE" => 4,
        "BH" | "OM" => 5,
        "AE" => 6,
        "KW" => 7,
        "QA" => 8,
        "SG" => 9,
        "MY" | "BN" => 10,
        "ID" => 11,
        "TR" => 12,
        "FR" => 13,
        "RU" => 14,
        "US" | "CA" => 2,
        "EG" | "SD" | "LY" | "SY" | "LB" | "JO" | "PS" | "IQ" => 3,
        "IR" => 16,
        _ => 1,
    };
    let school = match country {
        "PK" | "IN" | "BD" | "AF" | "TR" | "UZ" | "TJ" | "KG" | "KZ" | "TM" | "RU" | "BA" | "AL" | "XK" | "MK" => 0,
        "IR" => JAFARI,
        "SA" | "QA" => 3,
        "MA" | "DZ" | "TN" | "LY" | "MR" | "AE" | "KW" | "BH" => 2,
        _ => 1,
    };
    (m, school)
}
/// The fixed city list of versions up to 0.4, kept so saved settings still find their city.
pub const OLD_CITIES: [(&str, &str, f64, f64); 12] = [
    ("Lahore", "PK", 31.5204, 74.3587), ("Karachi", "PK", 24.8607, 67.0011), ("Islamabad", "PK", 33.6844, 73.0479),
    ("Faisalabad", "PK", 31.4504, 73.1350), ("Multan", "PK", 30.1575, 71.5249), ("Peshawar", "PK", 34.0151, 71.5249),
    ("Quetta", "PK", 30.1798, 66.9750), ("Makkah", "SA", 21.3891, 39.8579), ("Madinah", "SA", 24.5247, 39.5692),
    ("Dubai", "AE", 25.2048, 55.2708), ("London", "GB", 51.5074, -0.1278), ("New York", "US", 40.7128, -74.0060),
];

pub fn julian(y: i32, m: i32, d: i32) -> f64 {
    let (y, m) = if m <= 2 { (y - 1, m + 12) } else { (y, m) };
    let a = (y as f64 / 100.0).floor();
    (365.25 * (y + 4716) as f64).floor() + (30.6001 * (m + 1) as f64).floor() + d as f64 + (2.0 - a + (a / 4.0).floor()) - 1524.5
}
fn fix(a: f64, n: f64) -> f64 { a.rem_euclid(n) }
fn sun(jd: f64) -> (f64, f64) {
    let d = jd - 2451545.0;
    let g = fix(357.529 + 0.98560028 * d, 360.0).to_radians();
    let q = fix(280.459 + 0.98564736 * d, 360.0);
    let l = fix(q + 1.915 * g.sin() + 0.020 * (2.0 * g).sin(), 360.0).to_radians();
    let e = (23.439 - 0.00000036 * d).to_radians();
    let ra = (e.cos() * l.sin()).atan2(l.cos()).to_degrees() / 15.0;
    let mut eqt = q / 15.0 - fix(ra, 24.0);
    if eqt > 12.0 { eqt -= 24.0 } else if eqt < -12.0 { eqt += 24.0 }
    ((e.sin() * l.sin()).asin(), eqt)
}
pub fn times(date: (i32, i32, i32), lat: f64, lon: f64, tz_min: f64, method: usize, hanafi: bool) -> [f64; 6] {
    let jd = julian(date.0, date.1, date.2) - lon / 360.0;
    let m = METHODS[method % METHODS.len()];
    let la = lat.to_radians();
    let noon = |h: f64| 12.0 - sun(jd + h / 24.0).1;
    let at = |angle: f64, h: f64, sign: f64| {
        let dec = sun(jd + h / 24.0).0;
        let c = (-angle.to_radians().sin() - dec.sin() * la.sin()) / (dec.cos() * la.cos());
        noon(h) + sign * c.clamp(-1.0, 1.0).acos().to_degrees() / 15.0
    };
    let asr_dec = sun(jd + 15.0 / 24.0).0;
    let f = if hanafi { 2.0 } else { 1.0 };
    let asr_angle = -(1.0 / (f + (la - asr_dec).abs().tan())).atan().to_degrees();
    let sunset = at(0.833, 18.0, 1.0);
    let mut h = [at(m.1, 5.0, -1.0), at(0.833, 6.0, -1.0), noon(12.0), at(asr_angle, 15.0, 1.0), if m.3 > 0.0 { at(m.3, 18.0, 1.0) } else { sunset }, 0.0];
    h[5] = if m.2 < 0.0 { sunset - m.2 / 60.0 } else { at(m.2, 18.0, 1.0) };
    // Far from the equator the sun may never sink far enough for Fajr or Isha. Then use a share of the night
    // in proportion to the angle, the usual "angle-based" rule. It changes nothing at Pakistani latitudes.
    let night = 24.0 - (sunset - h[1]);
    let cap = |a: f64| night * a / 60.0;
    if !(h[1] - h[0] <= cap(m.1)) { h[0] = h[1] - cap(m.1); }
    if m.2 > 0.0 && !(h[5] - sunset <= cap(m.2)) { h[5] = sunset + cap(m.2); }
    if m.3 > 0.0 && !(h[4] - sunset <= cap(m.3)) { h[4] = sunset + cap(m.3); }
    let mut t = h.map(|x| (x * 60.0 + tz_min - lon * 4.0).round());
    // Pakistani timetables add a few safety minutes.
    if method == 0 { for (a, b) in t.iter_mut().zip([1.0, 1.0, 4.0, 0.0, 3.0, 0.0]) { *a += b; } }
    t
}
pub fn hijri(date: (i32, i32, i32), adjust: i32) -> String {
    const M: [&str; 12] = ["Muharram", "Safar", "Rabi I", "Rabi II", "Jumada I", "Jumada II", "Rajab", "Shaban", "Ramadan", "Shawwal", "Dhul Qadah", "Dhul Hijjah"];
    let jd = (julian(date.0, date.1, date.2) + 0.5) as i64 + adjust as i64;
    let l = jd - 1948440 + 10632;
    let n = (l - 1) / 10631;
    let l = l - 10631 * n + 354;
    let j = ((10985 - l) / 5316) * ((50 * l) / 17719) + (l / 5670) * ((43 * l) / 15238);
    let l = l - ((30 - j) / 15) * ((17719 * j) / 50) - (j / 16) * ((15238 * j) / 43) + 29;
    let m = (24 * l) / 709;
    format!("{} {} {}", l - (709 * m) / 24, M[(m - 1).clamp(0, 11) as usize], 30 * n + j - 30)
}
pub fn clock(m: f64) -> String {
    let m = (m as i64).rem_euclid(1440);
    format!("{}:{:02}", if (m / 60) % 12 == 0 { 12 } else { (m / 60) % 12 }, m % 60)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lahore_december() {
        // Reference: a Lahore timetable, 17 Dec 2026.
        let t = times((2026, 12, 17), 31.5204, 74.3587, 300.0, 0, true);
        println!("{:?} {}", t.map(clock), hijri((2026, 12, 17), 0));
        for (a, b) in t.iter().zip([329.0, 416.0, 723.0, 924.0, 1025.0, 1109.0]) { assert!((a - b).abs() < 0.5, "{a} vs {b}"); }
    }
    #[test]
    fn high_latitude_summer() {
        // London in June: the sun never reaches 18 degrees below the horizon, so Fajr and Isha need the night share.
        for m in 0..METHODS.len() {
            let t = times((2026, 6, 21), 51.5074, -0.1278, 60.0, m, false);
            assert!(t.windows(2).all(|w| w[0] < w[1]) && t[0] > 60.0 && t[5] < 1440.0, "{} {:?}", METHODS[m].0, t.map(clock));
        }
    }
    #[test]
    fn every_method_is_in_order() {
        for m in 0..METHODS.len() {
            for hanafi in [false, true] {
                let t = times((2026, 12, 17), 31.5204, 74.3587, 300.0, m, hanafi);
                assert!(t.windows(2).all(|w| w[0] < w[1]), "{} {:?}", METHODS[m].0, t.map(clock));
            }
        }
        // Shia methods wait for the red sky to pass: Maghrib comes a little after sunset.
        let s = times((2026, 12, 17), 31.5204, 74.3587, 300.0, 1, false)[4];
        let j = times((2026, 12, 17), 31.5204, 74.3587, 300.0, 17, false)[4];
        assert!(j - s >= 10.0 && j - s <= 25.0, "{s} {j}");
        assert_eq!(regional("PK"), (0, 0));
        assert_eq!(regional("IR"), (16, JAFARI));
        assert_eq!(regional("SA").0, 4);
    }
}
