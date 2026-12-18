//! Every city in the world with 15,000 people or more, built into the program so prayer times need no internet.
//! Data from GeoNames (geonames.org), CC BY 4.0. tools/make_cities.py describes the format.
static CITIES: &[u8] = include_bytes!("../assets/cities.bin");
static COUNTRIES: &str = include_str!("../assets/countries.txt");

#[derive(Clone, Debug)]
pub struct City { pub name: &'static str, pub country: usize, pub lat: f64, pub lon: f64 }

/// (code, name), sorted by name.
pub fn countries() -> impl Iterator<Item = (&'static str, &'static str)> { COUNTRIES.lines().filter_map(|l| l.split_once('\t')) }
pub fn country(i: usize) -> (&'static str, &'static str) { countries().nth(i).unwrap_or(("", "")) }
pub fn country_index(code: &str) -> Option<usize> { countries().position(|c| c.0.eq_ignore_ascii_case(code)) }
pub fn country_name(code: &str) -> &'static str { country_index(code).map(|i| country(i).1).unwrap_or("") }

/// All cities, grouped by country, largest first within each country.
pub fn cities() -> impl Iterator<Item = City> {
    let mut i = 0;
    std::iter::from_fn(move || {
        let b = CITIES.get(i..i + 6)?;
        let n = b[5] as usize;
        let name = std::str::from_utf8(CITIES.get(i + 6..i + 6 + n)?).unwrap_or("");
        let c = City { name, country: b[0] as usize, lat: i16::from_le_bytes([b[1], b[2]]) as f64 / 100.0, lon: i16::from_le_bytes([b[3], b[4]]) as f64 / 100.0 };
        i += 6 + n;
        Some(c)
    })
}
/// The country's cities, largest first.
pub fn in_country(code: &str) -> Vec<City> {
    let Some(k) = country_index(code) else { return vec![] };
    cities().skip_while(|c| c.country != k).take_while(|c| c.country == k).collect()
}
/// A name for a point: the largest listed city within 20 km (so a suburb reads as its city), else the closest one.
pub fn nearest(lat: f64, lon: f64) -> Option<City> {
    let km = |c: &City| { let x = (c.lon - lon) * lat.to_radians().cos(); let y = c.lat - lat; (x * x + y * y).sqrt() * 111.0 };
    let (mut close, mut big): (Option<(f64, City)>, Option<(usize, City)>) = (None, None);
    let (mut rank, mut last) = (0, usize::MAX);
    for c in cities() {
        if c.country != last { (rank, last) = (0, c.country); } else { rank += 1; }
        let d = km(&c);
        if d < 20.0 && big.as_ref().is_none_or(|b| rank < b.0) { big = Some((rank, c.clone())); }
        if close.as_ref().is_none_or(|b| d < b.0) { close = Some((d, c)); }
    }
    big.map(|b| b.1).or(close.map(|c| c.1))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn data_reads_back() {
        assert!(countries().count() > 200);
        assert_eq!(country_name("PK"), "Pakistan");
        let pk = in_country("PK");
        assert!(pk.len() > 300 && pk[0].name == "Lahore", "{:?}", &pk[..3]);
        assert!(pk.iter().any(|c| c.name == "Multan"));
        assert!((pk[0].lat - 31.56).abs() < 0.02 && (pk[0].lon - 74.35).abs() < 0.02);
        assert_eq!(nearest(31.52, 74.36).unwrap().name, "Lahore");
        assert_eq!(nearest(31.474, 74.284).unwrap().name, "Lahore"); // Model Town, a Lahore suburb
        assert_eq!(country(nearest(51.5, -0.12).unwrap().country).0, "GB");
        assert!(cities().count() > 30000);
        // The fallback city is a real entry in the list, so the City drop-down shows it ticked.
        let f = crate::sys::FALLBACK;
        let ny = in_country(f.1).into_iter().find(|c| c.name == f.0).expect("fallback city in list");
        assert!((ny.lat - f.2).abs() < 0.05 && (ny.lon - f.3).abs() < 0.05);
    }
}
