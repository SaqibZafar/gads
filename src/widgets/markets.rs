//! Markets: a short watchlist of currencies, crypto coins and shares, each with its price, the day's change and a trend line.
//!
//! Sources, chosen because they answer without a key or with the user's own free one:
//! - currencies: Frankfurter (api.frankfurter.dev), central bank reference rates, no key, no quota; asked hourly;
//! - crypto: CoinGecko's keyless API (api.coingecko.com), one request for every coin, every 5 minutes;
//! - shares: the user's own key for Finnhub (finnhub.io) or Twelve Data (api.twelvedata.com).
//!
//! Only the symbols go out, and a key only to the service it belongs to.
use super::*;
use crate::json::J;

const KIND: usize = MARKETS;
/// The watchlist is kept short so the card stays readable and the services are asked rarely.
const MAX: usize = 8;
const DEFAULT_LIST: &str = "fx:USD/EUR,crypto:bitcoin";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Class { Fx, Crypto, Stock }
impl Class {
    fn ix(self) -> usize { self as usize }
    fn tag(self) -> &'static str { match self { Class::Fx => "fx", Class::Crypto => "crypto", Class::Stock => "stock" } }
}

/// One line of the watchlist: "fx:USD/PKR", "crypto:bitcoin" or "stock:MSFT".
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Entry { pub class: Class, pub sym: String }
impl Entry {
    pub fn key(&self) -> String { format!("{}:{}", self.class.tag(), self.sym) }
}

/// What went wrong for one line; shown in place of its price.
#[derive(Clone, PartialEq, Debug)]
pub enum Fail { NoKey, BadKey, Plan, Limit, NotFound, Offline, Code(u32), Said(String) }
impl Fail {
    fn text(&self) -> String {
        match self {
            Fail::NoKey => t("Add a key in settings").into(),
            Fail::BadKey => t("Check the key in settings").into(),
            Fail::Plan => t("Not included with this key").into(),
            Fail::Limit => t("Too many requests, trying later").into(),
            Fail::NotFound => t("Not found").into(),
            Fail::Offline => t("No connection").into(),
            Fail::Code(0) => t("The service sent an error").into(),
            Fail::Code(c) => tf("Error {0}", &[&n(&c.to_string())]),
            // The service's own words, cut short: they are English and can be long.
            Fail::Said(s) => s.chars().take(60).collect(),
        }
    }
}
/// The service's own error words, kept to one plain line; an empty message becomes a general error.
pub fn said(s: &str) -> Fail {
    let s: String = s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>().trim().to_string();
    if s.is_empty() { Fail::Code(0) } else { Fail::Said(s) }
}
/// Reads the dock's network error ("The server answered with error 401") as a reason the user can act on.
pub fn fail_from(e: &str) -> Fail {
    match e.rsplit_once("error ").and_then(|(_, c)| c.trim().parse::<u32>().ok()) {
        Some(401) => Fail::BadKey,
        Some(403) => Fail::Plan,
        Some(429) => Fail::Limit,
        Some(400 | 404 | 422) => Fail::NotFound,
        Some(c) => Fail::Code(c),
        None => Fail::Offline,
    }
}

/// The last good figures for one line, and what happened on the last try.
#[derive(Clone, Default)]
pub struct Quote {
    pub key: String,
    /// What the service calls it: "BTC" and "Bitcoin".
    pub sym: String, pub name: String,
    pub price: Option<f64>, pub pct: Option<f64>,
    pub hist: Vec<f32>,
    /// When the figures arrived: seconds since 1970, and minutes after local midnight for the label.
    pub at: u64, pub at_min: f64,
    /// The service's own time for the price, so a quiet market doesn't fill the trend line with copies.
    pub stamp: i64,
    pub fail: Option<Fail>,
}

#[derive(Default)]
pub struct State {
    quotes: Vec<Quote>,
    /// Seconds until each class (currencies, crypto, shares) is asked again.
    wait: [u32; 3],
    /// Requests on their way: the tag and the lines they are for.
    asked: Vec<(u32, Vec<String>)>,
    next_tag: u32,
    /// The watchlist and shares service last seen, so a change in settings is fetched at once.
    sig: String,
}

pub static SPEC: Spec = Spec { id: "markets", name: "Markets", height, paint, click, tick, data, settings, animated: still };

// ---- the watchlist ----

/// Reads one "kind:symbol" entry, tidying what a person might type. None when it can't be a valid symbol.
pub fn parse_entry(s: &str) -> Option<Entry> {
    let (k, sym) = s.trim().split_once(':')?;
    let class = match k.trim().to_ascii_lowercase().as_str() { "fx" => Class::Fx, "crypto" => Class::Crypto, "stock" => Class::Stock, _ => return None };
    let sym = clean(class, sym)?;
    Some(Entry { class, sym })
}
/// Makes a typed symbol valid for its kind: "usd pkr" becomes "USD/PKR", "BTC" becomes "bitcoin", " msft" becomes "MSFT".
pub fn clean(class: Class, s: &str) -> Option<String> {
    let s = s.trim();
    match class {
        Class::Fx => {
            let letters: String = s.chars().filter(|c| c.is_ascii_alphabetic()).collect::<String>().to_ascii_uppercase();
            let ok = s.chars().all(|c| c.is_ascii_alphabetic() || " /-_".contains(c));
            if !ok || letters.len() != 6 || letters[..3] == letters[3..] { return None; }
            Some(format!("{}/{}", &letters[..3], &letters[3..]))
        }
        Class::Crypto => {
            let id = s.to_ascii_lowercase().replace(' ', "-");
            // The common tickers, because CoinGecko wants its own names for coins.
            let id = match id.as_str() {
                "btc" => "bitcoin", "eth" => "ethereum", "sol" => "solana", "xrp" => "ripple", "bnb" => "binancecoin", "ada" => "cardano",
                "doge" => "dogecoin", "usdt" => "tether", "usdc" => "usd-coin", "ltc" => "litecoin", "dot" => "polkadot", "trx" => "tron", "ton" => "the-open-network",
                other => other,
            }.to_string();
            if id.is_empty() || id.len() > 60 || !id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') { return None; }
            Some(id)
        }
        Class::Stock => {
            let sym = s.to_ascii_uppercase();
            if sym.is_empty() || sym.len() > 20 || !sym.chars().all(|c| c.is_ascii_alphanumeric() || ".-:".contains(c)) { return None; }
            Some(sym)
        }
    }
}
/// The stored watchlist: entries separated by commas, at most eight, no repeats. A missing setting means the default.
pub fn parse_list(s: Option<&str>) -> Vec<Entry> {
    let mut out: Vec<Entry> = vec![];
    for e in s.unwrap_or(DEFAULT_LIST).split(',').filter_map(parse_entry) {
        if out.len() < MAX && !out.contains(&e) { out.push(e); }
    }
    out
}
pub fn list_text(l: &[Entry]) -> String { l.iter().map(Entry::key).collect::<Vec<_>>().join(",") }
fn list(a: &App) -> Vec<Entry> { parse_list(a.kv("markets.list")) }
fn twelve(a: &App) -> bool { a.kv("markets.src") == Some("twelve") }
/// A key is letters and digits only, which also keeps anything odd out of the request.
pub fn valid_key(k: &str) -> bool { !k.is_empty() && k.len() <= 80 && k.chars().all(|c| c.is_ascii_alphanumeric()) }

// ---- numbers ----

/// "512.40", "46,905", "1,561.77", "0.9337".
pub fn fmt_price(p: f64) -> String {
    if !p.is_finite() || p <= 0.0 { return "\u{2013}".into(); }
    let s = if p >= 10000.0 { format!("{p:.0}") } else if p >= 1.0 { format!("{p:.2}") } else if p >= 0.01 { format!("{p:.4}") } else { format!("{p:.6}") };
    let (int, frac) = s.split_once('.').map_or((s.as_str(), None), |(i, f)| (i, Some(f)));
    let mut g = String::new();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 { g.push(','); }
        g.push(c);
    }
    match frac { Some(f) => format!("{g}.{f}"), None => g }
}
/// "+0.8%", "−0.4%" (a true minus sign), "0.0%".
pub fn fmt_pct(x: f64) -> String {
    let r = (x * 10.0).round() / 10.0;
    if !r.is_finite() { return String::new(); }
    if r == 0.0 { return "0.0%".into(); }
    format!("{}{:.1}%", if r > 0.0 { "+" } else { "\u{2212}" }, r.abs())
}
/// Keeps at most `n` evenly spaced points, always the first and the last.
pub fn thin(v: &[f64], n: usize) -> Vec<f32> {
    let v: Vec<f64> = v.iter().copied().filter(|x| x.is_finite()).collect();
    if v.len() <= n || n < 2 { return v.iter().map(|&x| x as f32).collect(); }
    (0..n).map(|i| v[i * (v.len() - 1) / (n - 1)] as f32).collect()
}
/// The change from the first to the last of a series, in percent.
pub fn change(v: &[f64]) -> Option<f64> {
    match (v.first(), v.last()) { (Some(&a), Some(&b)) if v.len() > 1 && a > 0.0 => Some((b - a) / a * 100.0), _ => None }
}

// ---- dates, for asking Frankfurter for the last month ----

/// Days since 1970-01-01 for a calendar date.
pub fn days(y: i32, m: i32, d: i32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y } as i64;
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = ((m + 9) % 12) as i64;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
}
/// The calendar date for days since 1970-01-01.
pub fn civil(z: i64) -> (i32, i32, i32) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as i32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as i32;
    ((yoe + era * 400) as i32 + (m <= 2) as i32, m, d)
}
/// The date `back` days before `date`, as "2026-11-19".
pub fn iso_back(date: (i32, i32, i32), back: i64) -> String {
    let (y, m, d) = civil(days(date.0, date.1, date.2) - back);
    format!("{y:04}-{m:02}-{d:02}")
}

// ---- the services' replies ----

/// Figures read from a reply, before they are merged into a line.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Got { pub price: f64, pub pct: Option<f64>, pub sym: Option<String>, pub name: Option<String>, pub hist: Option<Vec<f32>>, pub prev: Option<f64>, pub stamp: i64 }

/// Frankfurter v2: `[{"date":"2026-12-18","base":"USD","quote":"PKR","rate":277.1}, ..]`, a rate a day.
pub fn parse_fx(body: &str, quote: &str) -> Option<Got> {
    let j = J::parse(body)?;
    let mut rows: Vec<(&str, f64)> = j.arr().iter()
        .filter(|r| r.get("quote").str().is_none_or(|q| q.eq_ignore_ascii_case(quote)))
        .filter_map(|r| Some((r.get("date").str()?, r.get("rate").num().filter(|x| x.is_finite() && *x > 0.0)?)))
        .collect();
    rows.sort_by(|a, b| a.0.cmp(b.0));
    let v: Vec<f64> = rows.iter().map(|r| r.1).collect();
    let price = *v.last()?;
    let pct = if v.len() > 1 { change(&v[v.len() - 2..]) } else { None };
    Some(Got { price, pct, hist: Some(thin(&v, 30)), ..Default::default() })
}
/// CoinGecko `/coins/markets`: one object per coin, with a week of hourly prices.
pub fn parse_crypto(body: &str) -> Option<Vec<(String, Got)>> {
    let j = J::parse(body)?;
    if !matches!(j, J::Arr(_)) { return None; }
    Some(j.arr().iter().filter_map(|c| {
        let id = c.get("id").str()?.to_string();
        let price = c.get("current_price").num().filter(|x| x.is_finite() && *x > 0.0)?;
        let spark: Vec<f64> = c.get("sparkline_in_7d").get("price").arr().iter().filter_map(J::num).collect();
        let hist = if spark.len() > 1 { Some(thin(&spark, 42)) } else { None };
        Some((id, Got { price, pct: c.get("price_change_percentage_24h").num(), sym: c.get("symbol").str().map(|s| s.to_uppercase()), name: c.get("name").str().map(str::to_string), hist, ..Default::default() }))
    }).collect())
}
/// Finnhub `/quote`: `{"c":261.74,"d":2.29,"dp":0.88,"pc":259.45,"t":1582641000}`. An unknown symbol answers with zeros.
pub fn parse_finnhub(body: &str) -> Result<Got, Fail> {
    let j = J::parse(body).ok_or(Fail::Offline)?;
    if let Some(e) = j.get("error").str() { return Err(said(e)); }
    let price = j.get("c").num().filter(|x| x.is_finite() && *x > 0.0).ok_or(Fail::NotFound)?;
    let prev = j.get("pc").num().filter(|x| x.is_finite() && *x > 0.0);
    let pct = j.get("dp").num().or_else(|| prev.map(|p| (price - p) / p * 100.0));
    Ok(Got { price, pct, prev, stamp: j.get("t").num().unwrap_or(0.0) as i64, ..Default::default() })
}
/// One Twelve Data quote object, or the error it holds.
fn twelve_one(q: &J) -> Result<Got, Fail> {
    if q.get("status").str() == Some("error") || q.get("code").num().is_some() {
        return Err(match q.get("code").num().map(|c| c as u32) {
            Some(401) => Fail::BadKey, Some(403) => Fail::Plan, Some(429) => Fail::Limit, Some(400 | 404) => Fail::NotFound,
            c => match q.get("message").str().map(said) { Some(Fail::Code(0)) | None => Fail::Code(c.unwrap_or(0)), Some(f) => f },
        });
    }
    let price = q.get("close").num().filter(|x| x.is_finite() && *x > 0.0).ok_or(Fail::NotFound)?;
    let prev = q.get("previous_close").num().filter(|x| x.is_finite() && *x > 0.0);
    let pct = q.get("percent_change").num().or_else(|| prev.map(|p| (price - p) / p * 100.0));
    Ok(Got { price, pct, prev, name: q.get("name").str().map(str::to_string), stamp: q.get("timestamp").num().unwrap_or(0.0) as i64, ..Default::default() })
}
/// Twelve Data `/quote`: one symbol answers with its object; several with an object keyed by symbol.
pub fn parse_twelve(body: &str, syms: &[String]) -> Vec<(String, Result<Got, Fail>)> {
    let Some(j) = J::parse(body) else { return syms.iter().map(|s| (s.clone(), Err(Fail::Offline))).collect() };
    let whole = j.get("status").str() == Some("error") || j.get("close").num().is_some() || syms.len() == 1;
    syms.iter().map(|s| (s.clone(), if whole { twelve_one(&j) } else { match j.get(s) { J::Null => Err(Fail::NotFound), q => twelve_one(q) } })).collect()
}

// ---- refreshing ----

fn unix() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }
/// Seconds between refreshes. Twelve Data's free plan allows 800 symbol lookups a day, so many shares slow it down.
pub fn interval(class: Class, twelve: bool, shares: usize) -> u32 {
    match class { Class::Fx => 3600, Class::Crypto => 300, Class::Stock if twelve => 300u32.max(shares as u32 * 120), Class::Stock => 300 }
}
/// Figures older than three refreshes are shown as stale; Twelve Data's slower pace for many shares counts.
pub fn stale_after(class: Class, twelve: bool, shares: usize) -> u64 { interval(class, twelve, shares) as u64 * 3 }
fn share_count(l: &[Entry]) -> usize { l.iter().filter(|e| e.class == Class::Stock).count() }

fn quote_mut<'a>(st: &'a mut State, key: &str) -> &'a mut Quote {
    let i = match st.quotes.iter().position(|q| q.key == key) { Some(i) => i, None => { st.quotes.push(Quote { key: key.to_string(), ..Default::default() }); st.quotes.len() - 1 } };
    &mut st.quotes[i]
}
/// Merges new figures into a line. Shares keep a trend line of their own, a point for each new price.
fn put(st: &mut State, key: &str, r: Result<Got, Fail>, now_min: f64) {
    let q = quote_mut(st, key);
    match r {
        Err(f) => q.fail = Some(f),
        Ok(g) => {
            if let Some(h) = g.hist { q.hist = h; }
            else if q.hist.is_empty() { q.hist = g.prev.map_or(vec![g.price as f32], |p| vec![p as f32, g.price as f32]); }
            else if g.stamp == 0 || g.stamp != q.stamp { q.hist.push(g.price as f32); if q.hist.len() > 48 { q.hist.remove(0); } }
            q.stamp = g.stamp;
            q.price = Some(g.price);
            q.pct = g.pct.filter(|x| x.is_finite());
            if let Some(s) = g.sym { q.sym = s; }
            if let Some(nm) = g.name { q.name = nm; }
            q.at = unix();
            q.at_min = now_min;
            q.fail = None;
        }
    }
}

fn tick(a: &mut App) {
    if a.demo { return; }
    let entries = list(a);
    let tw = twelve(a);
    let key = a.kv("markets.key").filter(|k| valid_key(k)).map(str::to_string);
    let sig = format!("{}|{}|{}", list_text(&entries), tw, key.is_some());
    let date = a.date;
    let st = &mut a.ws.markets;
    if st.sig != sig {
        st.sig = sig;
        st.wait = [0; 3];
        st.quotes.retain(|q| entries.iter().any(|e| e.key() == q.key));
    }
    for w in st.wait.iter_mut() { *w = w.saturating_sub(1); }
    // (tag, address, headers) to send once the state is no longer borrowed.
    let mut out: Vec<(u32, String, Vec<(&'static str, String)>)> = vec![];
    for class in [Class::Fx, Class::Crypto, Class::Stock] {
        let mine: Vec<&Entry> = entries.iter().filter(|e| e.class == class).collect();
        if mine.is_empty() || st.wait[class.ix()] > 0 { continue; }
        // Never two requests for the same class at once.
        if st.asked.iter().any(|(_, ks)| ks.iter().any(|k| k.starts_with(&format!("{}:", class.tag())))) { continue; }
        st.wait[class.ix()] = interval(class, tw, mine.len());
        let mut ask = |st: &mut State, keys: Vec<String>, url: String, hs: Vec<(&'static str, String)>| {
            st.next_tag = st.next_tag.wrapping_add(1);
            let tag = st.next_tag;
            st.asked.push((tag, keys));
            out.push((tag, url, hs));
        };
        match class {
            Class::Fx => for e in &mine {
                let (b, q) = e.sym.split_once('/').unwrap_or(("USD", "EUR"));
                let url = format!("https://api.frankfurter.dev/v2/rates?from={}&base={b}&quotes={q}", iso_back(date, 30));
                ask(st, vec![e.key()], url, vec![]);
            },
            Class::Crypto => {
                let ids: Vec<&str> = mine.iter().map(|e| e.sym.as_str()).collect();
                let url = format!("https://api.coingecko.com/api/v3/coins/markets?vs_currency=usd&ids={}&sparkline=true&price_change_percentage=24h", crate::net::encode(&ids.join(",")));
                ask(st, mine.iter().map(|e| e.key()).collect(), url, vec![]);
            }
            Class::Stock => {
                let Some(k) = key.clone() else {
                    for e in &mine { put(st, &e.key(), Err(Fail::NoKey), 0.0); }
                    continue;
                };
                if tw {
                    let syms: Vec<&str> = mine.iter().map(|e| e.sym.as_str()).collect();
                    let url = format!("https://api.twelvedata.com/quote?symbol={}", crate::net::encode(&syms.join(",")));
                    ask(st, mine.iter().map(|e| e.key()).collect(), url, vec![("Authorization", format!("apikey {k}"))]);
                } else {
                    for e in &mine {
                        let url = format!("https://finnhub.io/api/v1/quote?symbol={}", crate::net::encode(&e.sym));
                        ask(st, vec![e.key()], url, vec![("X-Finnhub-Token", k.clone())]);
                    }
                }
            }
        }
    }
    for (tag, url, hs) in out {
        let hs: Vec<(&str, &str)> = hs.iter().map(|(k, v)| (*k, v.as_str())).collect();
        a.fetch_with(KIND, tag, &url, &hs, crate::net::AGENT);
    }
}

/// A service's own error words are drawn on the card, so the key is taken out of them in case a service repeats it.
pub fn hide_key(r: Result<Got, Fail>, key: Option<&str>) -> Result<Got, Fail> {
    match (r, key) {
        (Err(Fail::Said(s)), Some(k)) if !k.is_empty() && s.contains(k) => Err(said(&s.replace(k, "\u{2026}"))),
        (r, _) => r,
    }
}

fn data(a: &mut App, tag: u32, r: Result<Vec<u8>, String>) {
    let now_min = a.now;
    let tw = twelve(a);
    let key = a.kv("markets.key").map(str::to_string);
    let st = &mut a.ws.markets;
    let Some(i) = st.asked.iter().position(|x| x.0 == tag) else { return };
    let (_, keys) = st.asked.remove(i);
    let Some(first) = keys.first().and_then(|k| parse_entry(k)) else { return };
    let class = first.class;
    let body = match r {
        Ok(b) => String::from_utf8_lossy(&b).into_owned(),
        Err(e) => {
            let f = fail_from(&e);
            // A refusal for too many requests waits longer; a dropped connection is tried again sooner for the hourly rates.
            if f == Fail::Limit { st.wait[class.ix()] = st.wait[class.ix()].max(900); }
            if f == Fail::Offline && class == Class::Fx { st.wait[class.ix()] = st.wait[class.ix()].min(600); }
            for k in &keys { put(st, k, Err(f.clone()), now_min); }
            return;
        }
    };
    match class {
        Class::Fx => {
            let quote = first.sym.split_once('/').map_or("", |p| p.1).to_string();
            put(st, &keys[0], parse_fx(&body, &quote).ok_or(Fail::NotFound), now_min);
        }
        Class::Crypto => {
            let got = parse_crypto(&body);
            for k in &keys {
                let id = k.strip_prefix("crypto:").unwrap_or("");
                let r = match &got { None => Err(Fail::Offline), Some(v) => v.iter().find(|x| x.0 == id).map(|x| x.1.clone()).ok_or(Fail::NotFound) };
                put(st, k, r, now_min);
            }
        }
        Class::Stock if tw => {
            let syms: Vec<String> = keys.iter().map(|k| k.strip_prefix("stock:").unwrap_or("").to_string()).collect();
            for (s, r) in parse_twelve(&body, &syms) {
                if r == Err(Fail::Limit) { st.wait[class.ix()] = st.wait[class.ix()].max(900); }
                put(st, &format!("stock:{s}"), hide_key(r, key.as_deref()), now_min);
            }
        }
        Class::Stock => put(st, &keys[0], hide_key(parse_finnhub(&body), key.as_deref()), now_min),
    }
}

// ---- drawing ----

/// One line as drawn.
struct Row { sym: String, name: String, price: Option<f64>, pct: Option<f64>, hist: Vec<f32>, msg: Option<String>, stale: bool }

fn currency(code: &str) -> String {
    match code {
        "USD" => t("US dollar"), "EUR" => t("Euro"), "GBP" => t("British pound"), "JPY" => t("Japanese yen"), "CNY" => t("Chinese yuan"),
        "INR" => t("Indian rupee"), "PKR" => t("Pakistani rupee"), "BDT" => t("Bangladeshi taka"), "SAR" => t("Saudi riyal"), "AED" => t("UAE dirham"),
        "QAR" => t("Qatari riyal"), "KWD" => t("Kuwaiti dinar"), "OMR" => t("Omani rial"), "BHD" => t("Bahraini dinar"), "TRY" => t("Turkish lira"),
        "EGP" => t("Egyptian pound"), "IRR" => t("Iranian rial"), "AFN" => t("Afghan afghani"), "MYR" => t("Malaysian ringgit"), "IDR" => t("Indonesian rupiah"),
        "CAD" => t("Canadian dollar"), "AUD" => t("Australian dollar"), "NZD" => t("New Zealand dollar"), "CHF" => t("Swiss franc"), "SGD" => t("Singapore dollar"),
        "HKD" => t("Hong Kong dollar"), "SEK" => t("Swedish krona"), "NOK" => t("Norwegian krone"), "ZAR" => t("South African rand"), "KRW" => t("South Korean won"),
        "RUB" => t("Russian ruble"), "BRL" => t("Brazilian real"), "MXN" => t("Mexican peso"),
        other => other,
    }.to_string()
}

fn rows(a: &App) -> Vec<Row> {
    if a.demo {
        let s = |sym: &str, name: &str, p: f64, c: f64, h: &[f32]| Row { sym: sym.into(), name: name.into(), price: Some(p), pct: Some(c), hist: h.to_vec(), msg: None, stale: false };
        return vec![
            s("MSFT", t("Microsoft"), 512.40, 0.8, &[2.0, 4.4, 2.0, 6.8, 9.2, 6.8, 11.6, 14.0]),
            s("AAPL", t("Apple"), 241.15, -0.4, &[14.0, 11.0, 14.0, 8.0, 11.0, 5.0, 5.0, 2.0]),
            s("USD/PKR", &currency("USD"), 278.60, 0.1, &[2.0, 2.0, 8.0, 2.0, 8.0, 8.0, 8.0, 14.0]),
        ];
    }
    let now = unix();
    let l = list(a);
    let (tw, shares) = (twelve(a), share_count(&l));
    l.into_iter().map(|e| {
        let q = a.ws.markets.quotes.iter().find(|q| q.key == e.key());
        let sym = match (e.class, q) { (Class::Crypto, Some(q)) if !q.sym.is_empty() => q.sym.clone(), _ => e.sym.clone() };
        let name = match (e.class, q) {
            (Class::Fx, _) => currency(e.sym.split('/').next().unwrap_or("")),
            (_, Some(q)) => q.name.clone(),
            _ => String::new(),
        };
        let Some(q) = q else { return Row { sym, name, price: None, pct: None, hist: vec![], msg: Some(t("Loading\u{2026}").into()), stale: false } };
        let stale = q.price.is_some() && (q.fail.is_some() || now.saturating_sub(q.at) > stale_after(e.class, tw, shares));
        let msg = if q.price.is_none() { Some(q.fail.as_ref().map_or_else(|| t("Loading\u{2026}").to_string(), Fail::text)) } else { None };
        Row { sym, name, price: q.price, pct: q.pct, hist: q.hist.clone(), msg, stale }
    }).collect()
}

/// When the figures arrived (minutes after midnight), and whether any line is out of date; for "Updated 3:40 PM".
/// With a line out of date it is the oldest such line's time, so the label says how old the old figures are.
fn updated(a: &App) -> Option<(f64, bool)> {
    if a.demo { return Some((a.now, false)); }
    let now = unix();
    let l = list(a);
    let (tw, shares) = (twelve(a), share_count(&l));
    let qs: Vec<&Quote> = a.ws.markets.quotes.iter().filter(|q| q.price.is_some() && l.iter().any(|e| e.key() == q.key)).collect();
    let is_stale = |q: &Quote| q.fail.is_some() || parse_entry(&q.key).is_some_and(|e| now.saturating_sub(q.at) > stale_after(e.class, tw, shares));
    match qs.iter().filter(|q| is_stale(q)).min_by_key(|q| q.at) {
        Some(q) => Some((q.at_min, true)),
        None => qs.iter().max_by_key(|q| q.at).map(|q| (q.at_min, false)),
    }
}
fn has_crypto(a: &App) -> bool { !a.demo && list(a).iter().any(|e| e.class == Class::Crypto) }

fn cap(size: Size) -> usize { if size == Size::L { MAX } else { 4 } }
/// Medium rows are one line; large rows have two, with the name under the symbol and a wider trend line.
fn row_h(size: Size) -> f32 { if size == Size::L { 38.0 } else { 22.0 } }
fn shown(a: &App, size: Size) -> usize { (if a.demo { 3 } else { list(a).len() }).clamp(1, cap(size)) }
fn height(a: &App, size: Size, _w: f32) -> f32 {
    match size { Size::S => 62.0, Size::M => 31.0 + shown(a, size) as f32 * row_h(size) + 9.0, Size::L => 32.0 + shown(a, size) as f32 * row_h(size) + 30.0 }
}

/// A trend line scaled between its own lowest and highest points. Time runs left to right in every language.
fn trend(a: &App, h: &[f32], x: f32, y: f32, w: f32, ht: f32, c: Argb, fill: bool) {
    if h.len() < 2 { return; }
    let (lo, hi) = h.iter().fold((f32::MAX, f32::MIN), |m, &q| (m.0.min(q), m.1.max(q)));
    let span = hi - lo;
    let k = a.g.ltr(x, w);
    let p: Vec<_> = h.iter().enumerate().map(|(i, &q)| {
        let f = if span > 0.0 { (q - lo) / span } else { 0.5 };
        v(x + i as f32 / (h.len() - 1) as f32 * w, y + ht - f * ht)
    }).collect();
    a.g.line(&p, c, 1.4, if fill { Some(y + ht + 4.0) } else { None });
    a.g.unltr(k);
}
/// Green for a rise, red for a fall, plain for no change.
fn tone(a: &App, pct: Option<f64>, hist: &[f32]) -> Argb {
    let up = match pct { Some(p) if (p * 10.0).round() != 0.0 => p > 0.0, Some(_) => return a.th.ink2, None => match (hist.first(), hist.last()) { (Some(f), Some(l)) if l != f => l > f, _ => return a.th.ink2 } };
    if up { a.th.teal } else { a.th.red }
}
fn line_tone(a: &App, r: &Row) -> Argb {
    match (r.hist.first(), r.hist.last()) { (Some(f), Some(l)) if l > f => a.th.teal, (Some(f), Some(l)) if l < f => a.th.red, _ => tone(a, r.pct, &r.hist) }
}

fn paint(a: &mut App, r: R, size: Size) {
    a.card(r);
    let (ink, ink2, link) = (a.th.ink, a.th.ink2, a.th.link);
    let rows = rows(a);
    if size == Size::S {
        let (x, w) = (r.x + 10.0, r.w - 20.0);
        let Some(row) = rows.first() else {
            a.g.text(t("Markets"), x, r.y + 7.0, w, 16.0, META, 400, ink2, Al::L);
            a.g.text(t("Add symbols in settings"), x, r.y + 26.0, w, 28.0, META, 400, ink2, Al::L);
            return;
        };
        a.g.text(&row.sym, x, r.y + 7.0, w - 50.0, 16.0, META, 400, ink2, Al::L);
        if let (Some(p), None) = (row.price, &row.msg) {
            let s = n(&fmt_price(p));
            let pw = w - 52.0;
            let size = if a.g.width(&s, 15.0, 600) <= pw { 15.0 } else { VALUE };
            a.g.text(&s, x, r.y + 22.0, pw, 22.0, size, 600, if row.stale { ink2 } else { ink }, Al::L);
            if let Some(c) = row.pct { let col = tone(a, Some(c), &row.hist); a.g.text(&n(&fmt_pct(c)), x, r.y + 42.0, pw, 14.0, META, 400, col, Al::L); }
            let col = line_tone(a, row);
            trend(a, &row.hist, r.x + r.w - 56.0, r.y + 18.0, 46.0, 26.0, col, true);
        } else {
            let msg = row.msg.clone().unwrap_or_default();
            a.g.para(&msg, x, r.y + 25.0, w, 32.0, META, 400, ink2);
        }
        return;
    }
    let (ix, iw, y) = (r.x + 12.0, r.w - 24.0, r.y);
    let large = size == Size::L;
    a.g.text(t("Markets"), ix, y + 8.0, 110.0, 18.0, BODY, 600, ink, Al::L);
    let up = updated(a);
    let note = if a.demo { t("Sample figures").to_string() }
        else if let Some((m, true)) = up { tf("Updated {0}", &[&a.hm_full(m)]) }
        else if has_crypto(a) && !large { t("Powered by CoinGecko").to_string() } else { String::new() };
    a.g.text(&note, ix + 110.0, y + 8.0, iw - 110.0, 18.0, META, 400, ink2, Al::R);
    let rh = row_h(size);
    if rows.is_empty() {
        let msg = t("Add symbols in settings");
        let w = a.g.width(msg, META, 600) + 4.0;
        let hot = a.zone(ix, y + 30.0, w, 22.0, Act::Settings);
        a.g.text(msg, ix, y + 30.0, iw, 22.0, META, 600, if hot { ink } else { link }, Al::L);
    }
    // Columns from the far edge: change, price, trend line; the symbol column fits the widest symbol and the name takes the rest.
    let widest = rows.iter().take(cap(size)).map(|r| r.sym.clone()).collect::<Vec<_>>().iter().map(|s| a.g.width(s, BODY, 600)).fold(0.0, f32::max);
    let (pcw, pw, sw) = if large { (64.0, 76.0, (iw - 76.0 - 110.0).max(40.0)) } else { (42.0, 58.0, 44.0) };
    let symw = if large { 0.0 } else { (widest + 8.0).clamp(44.0, 74.0) };
    let (pcx, px) = (ix + iw - pcw, ix + iw - pcw - pw);
    let px = if large { ix + iw - pw } else { px };
    let sx = if large { ix + 100.0 } else { px - sw - 8.0 };
    let nx = if large { ix } else { ix + symw };
    for (i, row) in rows.iter().take(cap(size)).enumerate() {
        let ry = y + 31.0 + i as f32 * rh;
        // The large card puts the name under the symbol and the change under the price.
        let (ly, lh, ny, nh) = if large { (ry + 1.0, 19.0, ry + 19.0, 15.0) } else { (ry, rh, ry, rh) };
        a.g.text(&row.sym, ix, ly, if large { 96.0 } else { symw - 4.0 }, lh, BODY, 600, ink, Al::L);
        if large && i > 0 { let track = a.th.track; a.g.fill(ix, ry - 2.0, iw, 1.0, 0.0, track); }
        if let (Some(p), None) = (row.price, &row.msg) {
            a.g.text(&row.name, nx, ny, if large { 96.0 } else { sx - nx - 6.0 }, nh, META, 400, ink2, Al::L);
            let col = line_tone(a, row);
            if large { trend(a, &row.hist, sx, ry + 6.0, sw, 20.0, col, true); } else { trend(a, &row.hist, sx, ry + (rh - 14.0) / 2.0, sw, 14.0, col, false); }
            a.g.text(&n(&fmt_price(p)), px, ly, pw, lh, if large { VALUE } else { BODY }, 600, if row.stale { ink2 } else { ink }, Al::R);
            if let Some(c) = row.pct {
                let col = tone(a, Some(c), &row.hist);
                let (cx, cw) = if large { (ix + iw - pcw, pcw) } else { (pcx, pcw) };
                a.g.text(&n(&fmt_pct(c)), cx, ny, cw, nh, META, if large { 600 } else { 400 }, col, Al::R);
            }
        } else {
            let msg = row.msg.clone().unwrap_or_default();
            let key_missing = msg == t("Add a key in settings") || msg == t("Check the key in settings");
            let room = ix + iw - nx;
            let mw = a.g.width(&msg, META, 600).min(room);
            if large && !row.name.is_empty() { a.g.text(&row.name, ix, ny, 96.0, nh, META, 400, ink2, Al::L); }
            else if !large { a.g.text(&row.name, nx, ry, (room - mw - 8.0).max(0.0), rh, META, 400, ink2, Al::L); }
            let my = if large { ry + 7.0 } else { ry };
            let mh = if large { 22.0 } else { rh };
            if key_missing {
                let hot = a.zone(ix + iw - mw, my, mw, mh, Act::Settings);
                a.g.text(&msg, nx, my, room, mh, META, 600, if hot { ink } else { link }, Al::R);
            } else {
                a.g.text(&msg, if large { ix + 100.0 } else { nx }, my, if large { iw - 100.0 } else { room }, mh, META, 400, ink2, Al::R);
            }
        }
    }
    if large {
        // The large card has room for when the figures arrived and where they come from.
        let fy = y + r.h - 26.0;
        let track = a.th.track;
        a.g.fill(ix, fy - 1.0, iw, 1.0, 0.0, track);
        let src = if a.demo { format!("{} \u{B7} {}", t("Finnhub"), t("Frankfurter")) } else { sources(a) };
        let left = match up { Some((m, _)) => tf("Updated {0}", &[&a.hm_full(m)]), None => String::new() };
        let lw = if left.is_empty() { 0.0 } else { a.g.width(&left, META, 400) + 10.0 };
        a.g.text(&left, ix, fy, iw, 22.0, META, 400, ink2, Al::L);
        a.g.text(&src, ix + lw, fy, iw - lw, 22.0, META, 400, ink2, Al::R);
    }
}
/// The services the current list uses, for the large card's footer.
fn sources(a: &App) -> String {
    let l = list(a);
    let mut v: Vec<&str> = vec![];
    if l.iter().any(|e| e.class == Class::Fx) { v.push(t("Frankfurter")); }
    if l.iter().any(|e| e.class == Class::Crypto) { v.push(t("Powered by CoinGecko")); }
    if l.iter().any(|e| e.class == Class::Stock) { v.push(if twelve(a) { t("Twelve Data") } else { t("Finnhub") }); }
    v.join(" \u{B7} ")
}

// ---- settings ----

const ADD: u32 = 100;
const SOURCE: u32 = 101;
const KEY: u32 = 102;
const GET_KEY: u32 = 103;
const SITE_FX: u32 = 104;
const SITE_CRYPTO: u32 = 105;
const SITE_SHARES: u32 = 106;
const REMOVE: u32 = 200;

/// After the key or the share service changes: drop the share figures, ignore any reply still on its way
/// (it was asked with the old key or of the other service), and ask again at the next tick.
fn forget_shares(st: &mut State) {
    st.quotes.retain(|q| !q.key.starts_with("stock:"));
    st.asked.retain(|(_, ks)| !ks.iter().any(|k| k.starts_with("stock:")));
    st.wait[Class::Stock.ix()] = 0;
}
fn click(a: &mut App, code: u32) {
    let mut l = list(a);
    match code {
        ADD if l.len() < MAX => {
            let kinds = [(t("Currency pair").to_string(), false), (t("Crypto coin").to_string(), false), (t("Share").to_string(), false)];
            let class = match a.popup(&kinds) { 1 => Class::Fx, 2 => Class::Crypto, 3 => Class::Stock, _ => return };
            let title = match class { Class::Fx => t("Currency pair, such as USD/PKR"), Class::Crypto => t("CoinGecko coin, such as bitcoin"), Class::Stock => t("Share symbol, such as MSFT") };
            let Some(s) = a.prompt(title, "", false) else { return };
            let Some(sym) = clean(class, &s) else { a.note = Some((t("That symbol doesn't look right").to_string(), std::time::Instant::now())); return };
            let e = Entry { class, sym };
            if !l.contains(&e) { l.push(e); a.set_kv("markets.list", &list_text(&l)); }
        }
        SOURCE => {
            let tw = twelve(a);
            let pick = a.popup(&[(t("Finnhub").to_string(), !tw), (t("Twelve Data").to_string(), tw)]);
            if pick == 0 || (pick == 2) == tw { return; }
            // A key belongs to one service: it is never sent to the other.
            a.del_kv("markets.key");
            if pick == 2 { a.set_kv("markets.src", "twelve"); } else { a.del_kv("markets.src"); }
            forget_shares(&mut a.ws.markets);
        }
        KEY => {
            let title = if twelve(a) { t("Your Twelve Data key (empty to remove)") } else { t("Your Finnhub key (empty to remove)") };
            let Some(s) = a.prompt(title, "", false) else { return };
            let s = s.trim();
            if s.is_empty() { a.del_kv("markets.key"); }
            else if valid_key(s) { a.set_kv("markets.key", s); }
            else { a.note = Some((t("That key doesn't look right").to_string(), std::time::Instant::now())); return; }
            forget_shares(&mut a.ws.markets);
        }
        GET_KEY => crate::open_url(if twelve(a) { "https://twelvedata.com/pricing" } else { "https://finnhub.io/register" }),
        SITE_FX => crate::open_url("https://frankfurter.dev"),
        SITE_CRYPTO => crate::open_url("https://www.coingecko.com"),
        SITE_SHARES => crate::open_url(if twelve(a) { "https://twelvedata.com" } else { "https://finnhub.io" }),
        c if (REMOVE..REMOVE + MAX as u32).contains(&c) => {
            let i = (c - REMOVE) as usize;
            if i < l.len() { l.remove(i); a.set_kv("markets.list", &list_text(&l)); }
        }
        _ => {}
    }
}

fn settings(a: &mut App, y: f32) -> f32 {
    use crate::ui::{IW, IX};
    let l = list(a);
    let tw = twelve(a);
    let has_key = a.kv("markets.key").is_some_and(valid_key);
    let (ink, ink2, dim, link, hover, field, track) = (a.th.ink, a.th.ink2, a.th.dim, a.th.link, a.th.hover, a.th.field, a.th.track);
    let lh = 28.0;
    let list_h = l.len() as f32 * lh + if l.len() < MAX { 34.0 } else { 20.0 };
    let h = 30.0 + list_h + 8.0 + 31.0 * 2.0 + 22.0 + 3.0 * 18.0 + 10.0;
    a.s_card(y, h);
    a.s_title(t("Markets"), y);
    a.g.text(&n(&tf("{0} of {1}", &[&l.len().to_string(), &MAX.to_string()])), IX + 120.0, y + 8.0, IW - 120.0, 18.0, META, 400, dim, Al::R);
    for (i, e) in l.iter().enumerate() {
        let ry = y + 29.0 + i as f32 * lh;
        let kind = match e.class { Class::Fx => t("Currency"), Class::Crypto => t("Crypto"), Class::Stock => t("Share") };
        a.g.text(&e.sym, IX, ry, 150.0, lh, BODY, 600, ink, Al::L);
        a.g.text(kind, IX + 150.0, ry, IW - 150.0 - 34.0, lh, META, 400, ink2, Al::R);
        let bx = IX + IW - 26.0;
        let hot = a.wz(KIND, REMOVE + i as u32, bx, ry + 2.0, 26.0, 24.0);
        a.g.fill(bx, ry + 2.0, 26.0, 24.0, 6.0, if hot { hover } else { field });
        a.g.icon('\u{E711}', bx, ry + 2.0, 26.0, 24.0, 9.0, ink);
    }
    let mut z = y + 29.0 + l.len() as f32 * lh;
    if l.len() < MAX { a.s_button(t("Add"), IX, z + 2.0, 96.0, Act::W(KIND, ADD), false); z += 34.0; }
    else { a.g.text(t("The list is full"), IX, z, IW, 18.0, META, 400, dim, Al::L); z += 20.0; }
    a.g.fill(IX, z + 4.0, IW, 1.0, 0.0, track);
    z += 8.0;
    a.s_pick(t("Shares from"), if tw { t("Twelve Data") } else { t("Finnhub") }, z, Act::W(KIND, SOURCE));
    a.s_pick(t("Key"), if has_key { t("Set") } else { t("Not set") }, z + 31.0, Act::W(KIND, KEY));
    z += 62.0;
    let get = if tw { t("Get a free Twelve Data key") } else { t("Get a free Finnhub key") };
    let gw = a.g.width(get, META, 600) + 4.0;
    let hot = a.wz(KIND, GET_KEY, IX, z, gw, 20.0);
    a.g.text(get, IX, z, IW, 20.0, META, 600, if hot { ink } else { link }, Al::L);
    z += 22.0;
    // The credit each service asks for. CoinGecko's terms ask for "Powered by CoinGecko", legibly.
    let credits: [(&str, u32, Argb); 3] = [
        (t("Exchange rates from Frankfurter.dev"), SITE_FX, dim),
        (t("Powered by CoinGecko"), SITE_CRYPTO, ink2),
        (if tw { t("Share prices from Twelve Data") } else { t("Share prices from Finnhub") }, SITE_SHARES, dim),
    ];
    for (s, code, c) in credits {
        let w = a.g.width(s, META, 400).min(IW);
        let hot = a.wz(KIND, code, IX, z, w, 18.0);
        a.g.text(s, IX, z, IW, 18.0, META, 400, if hot { ink } else { c }, Al::L);
        z += 18.0;
    }
    h + GAP
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_entries() {
        assert_eq!(parse_entry("fx:usd/pkr"), Some(Entry { class: Class::Fx, sym: "USD/PKR".into() }));
        assert_eq!(parse_entry(" crypto: BTC "), Some(Entry { class: Class::Crypto, sym: "bitcoin".into() }));
        assert_eq!(parse_entry("stock:msft"), Some(Entry { class: Class::Stock, sym: "MSFT".into() }));
        assert_eq!(parse_entry("stock:BRK.B"), Some(Entry { class: Class::Stock, sym: "BRK.B".into() }));
        for bad in ["", "msft", "bond:X", "fx:USD", "fx:USD/USD", "fx:US1/EUR", "stock:", "stock:A B", "stock:a\r\nX-Evil: 1", "crypto:bit$coin", "crypto:"] {
            assert_eq!(parse_entry(bad), None, "{bad:?}");
        }
        assert_eq!(clean(Class::Fx, "usd pkr").as_deref(), Some("USD/PKR"));
        assert_eq!(clean(Class::Fx, "EURGBP").as_deref(), Some("EUR/GBP"));
        assert_eq!(clean(Class::Crypto, "Shiba Inu").as_deref(), Some("shiba-inu"));
    }
    #[test]
    fn reads_the_list() {
        assert_eq!(list_text(&parse_list(None)), "fx:USD/EUR,crypto:bitcoin");
        assert!(parse_list(Some("")).is_empty());
        let l = parse_list(Some("stock:MSFT,stock:msft,junk,fx:USD/PKR,crypto:a,crypto:b,crypto:c,crypto:d,crypto:e,crypto:f,crypto:g,crypto:h"));
        assert_eq!(l.len(), MAX);
        assert_eq!(l[0].key(), "stock:MSFT");
        assert_eq!(l[1].key(), "fx:USD/PKR");
        assert_eq!(parse_list(Some(&list_text(&l))), l);
    }
    #[test]
    fn checks_keys() {
        assert!(valid_key("abc123XYZ"));
        assert!(!valid_key(""));
        assert!(!valid_key("abc 123"));
        assert!(!valid_key("abc\r\nHost: x"));
        assert!(!valid_key(&"a".repeat(81)));
    }
    #[test]
    fn formats_prices() {
        assert_eq!(fmt_price(512.4), "512.40");
        assert_eq!(fmt_price(46905.4), "46,905");
        assert_eq!(fmt_price(1561.77), "1,561.77");
        assert_eq!(fmt_price(1234567.0), "1,234,567");
        assert_eq!(fmt_price(0.93367), "0.9337");
        assert_eq!(fmt_price(0.000012345), "0.000012");
        assert_eq!(fmt_price(0.0), "\u{2013}");
        assert_eq!(fmt_price(f64::NAN), "\u{2013}");
    }
    #[test]
    fn formats_changes() {
        assert_eq!(fmt_pct(0.8), "+0.8%");
        assert_eq!(fmt_pct(-0.4), "\u{2212}0.4%");
        assert_eq!(fmt_pct(0.04), "0.0%");
        assert_eq!(fmt_pct(-0.04), "0.0%");
        assert_eq!(fmt_pct(12.345), "+12.3%");
        assert_eq!(fmt_pct(f64::NAN), "");
    }
    #[test]
    fn thins_and_measures() {
        let v: Vec<f64> = (0..100).map(|i| i as f64).collect();
        let t = thin(&v, 10);
        assert_eq!(t.len(), 10);
        assert_eq!((t[0], t[9]), (0.0, 99.0));
        assert_eq!(thin(&[1.0, f64::NAN, 2.0], 10), vec![1.0, 2.0]);
        assert_eq!(change(&[100.0, 101.0]), Some(1.0));
        assert_eq!(change(&[100.0]), None);
        assert_eq!(change(&[0.0, 1.0]), None);
    }
    #[test]
    fn counts_dates() {
        assert_eq!(days(1970, 1, 1), 0);
        assert_eq!(days(2000, 3, 1), 11017);
        for z in [-1000, 0, 11016, 11017, 20806, 21000] { let (y, m, d) = civil(z); assert_eq!(days(y, m, d), z); }
        assert_eq!(iso_back((2026, 12, 19), 30), "2026-11-19");
        assert_eq!(iso_back((2026, 3, 1), 1), "2026-02-28");
        assert_eq!(iso_back((2024, 3, 1), 1), "2024-02-29");
        assert_eq!(iso_back((2027, 1, 10), 30), "2026-12-11");
    }
    #[test]
    fn reads_network_errors() {
        assert_eq!(fail_from("The server answered with error 401"), Fail::BadKey);
        assert_eq!(fail_from("The server answered with error 403"), Fail::Plan);
        assert_eq!(fail_from("The server answered with error 429"), Fail::Limit);
        assert_eq!(fail_from("The server answered with error 422"), Fail::NotFound);
        assert_eq!(fail_from("The server answered with error 503"), Fail::Code(503));
        assert_eq!(fail_from("Could not reach the server (The server name could not be resolved)"), Fail::Offline);
    }
    #[test]
    fn reads_frankfurter() {
        let body = r#"[{"date":"2026-12-18","base":"USD","quote":"PKR","rate":277.0},{"date":"2026-12-17","base":"USD","quote":"PKR","rate":276.0},{"date":"2026-12-19","base":"USD","quote":"PKR","rate":277.277}]"#;
        let g = parse_fx(body, "PKR").unwrap();
        assert_eq!(g.price, 277.277);
        assert!((g.pct.unwrap() - 0.1).abs() < 1e-9);
        assert_eq!(g.hist.unwrap(), vec![276.0, 277.0, 277.277]);
        assert_eq!(parse_fx(r#"{"status":422,"message":"invalid currency: XYZ"}"#, "XYZ"), None);
        assert_eq!(parse_fx("[]", "EUR"), None);
        assert_eq!(parse_fx("not json", "EUR"), None);
        assert_eq!(parse_fx(r#"[{"date":"2026-12-18","quote":"EUR","rate":-1}]"#, "EUR"), None);
    }
    #[test]
    fn reads_coingecko() {
        let body = r#"[{"id":"bitcoin","symbol":"btc","name":"Bitcoin","current_price":46911,"price_change_percentage_24h":6.05999,"sparkline_in_7d":{"price":[47624.1,47689.0,46911.0]}},{"id":"broken","current_price":null}]"#;
        let v = parse_crypto(body).unwrap();
        assert_eq!(v.len(), 1);
        let (id, g) = &v[0];
        assert_eq!(id, "bitcoin");
        assert_eq!((g.price, g.sym.as_deref(), g.name.as_deref()), (46911.0, Some("BTC"), Some("Bitcoin")));
        assert_eq!(g.hist.as_ref().unwrap().len(), 3);
        assert_eq!(parse_crypto("[]").unwrap().len(), 0);
        assert!(parse_crypto(r#"{"status":{"error_code":429}}"#).is_none());
        assert!(parse_crypto("<html>").is_none());
    }
    #[test]
    fn reads_finnhub() {
        let g = parse_finnhub(r#"{"c":261.74,"d":2.29,"dp":0.8826,"h":263.31,"l":260.68,"o":261.07,"pc":259.45,"t":1582641000}"#).unwrap();
        assert_eq!((g.price, g.prev, g.stamp), (261.74, Some(259.45), 1582641000));
        assert!((g.pct.unwrap() - 0.8826).abs() < 1e-9);
        // Without "dp" the change is worked out from the previous close.
        let g = parse_finnhub(r#"{"c":110,"pc":100,"t":1}"#).unwrap();
        assert!((g.pct.unwrap() - 10.0).abs() < 1e-9);
        assert_eq!(parse_finnhub(r#"{"c":0,"d":null,"dp":null,"h":0,"l":0,"o":0,"pc":0,"t":0}"#), Err(Fail::NotFound));
        assert_eq!(parse_finnhub(r#"{"error":"Invalid API key."}"#), Err(Fail::Said("Invalid API key.".into())));
        assert_eq!(parse_finnhub("garbage"), Err(Fail::Offline));
    }
    #[test]
    fn reads_twelve_data() {
        let one = r#"{"symbol":"MSFT","name":"Microsoft Corp","close":"512.40","previous_close":"508.33","percent_change":"0.8","timestamp":1797600000}"#;
        let r = parse_twelve(one, &["MSFT".into()]);
        let g = r[0].1.clone().unwrap();
        assert_eq!((g.price, g.name.as_deref(), g.stamp), (512.4, Some("Microsoft Corp"), 1797600000));
        let many = r#"{"MSFT":{"symbol":"MSFT","close":"512.40","percent_change":"0.8"},"XXXX":{"code":404,"message":"symbol not found","status":"error"}}"#;
        let r = parse_twelve(many, &["MSFT".into(), "XXXX".into(), "AAPL".into()]);
        assert_eq!(r[0].1.as_ref().map(|g| g.price), Ok(512.4));
        assert_eq!(r[1].1, Err(Fail::NotFound));
        assert_eq!(r[2].1, Err(Fail::NotFound));
        let bad = r#"{"code":401,"message":"**apikey** parameter is incorrect","status":"error"}"#;
        for (_, e) in parse_twelve(bad, &["MSFT".into(), "AAPL".into()]) { assert_eq!(e, Err(Fail::BadKey)); }
        assert_eq!(parse_twelve("", &["MSFT".into()])[0].1, Err(Fail::Offline));
    }
    #[test]
    fn spaces_out_requests() {
        assert_eq!(interval(Class::Fx, false, 0), 3600);
        assert_eq!(interval(Class::Crypto, false, 0), 300);
        assert_eq!(interval(Class::Stock, false, 8), 300);
        assert_eq!(interval(Class::Stock, true, 2), 300);
        // Eight shares a refresh at Twelve Data stay under its 800 a day.
        let every = interval(Class::Stock, true, 8);
        assert!(86400 / every * 8 <= 800);
    }
    #[test]
    fn service_words_are_tidied_and_never_show_the_key() {
        assert_eq!(said("  bad\r\nthing "), Fail::Said("bad  thing".into()));
        assert_eq!(said(" "), Fail::Code(0));
        assert_eq!(parse_finnhub(r#"{"error":""}"#), Err(Fail::Code(0)));
        assert_eq!(parse_twelve(r#"{"code":500,"status":"error"}"#, &["MSFT".into()])[0].1, Err(Fail::Code(500)));
        assert_eq!(hide_key(Err(Fail::Said("key abc123 is wrong".into())), Some("abc123")), Err(Fail::Said("key \u{2026} is wrong".into())));
        assert_eq!(hide_key(Err(Fail::NotFound), Some("abc123")), Err(Fail::NotFound));
    }
    #[test]
    fn staleness_follows_the_real_pace() {
        // Eight shares at Twelve Data are asked every 16 minutes, so they must not look stale after 15.
        assert!(stale_after(Class::Stock, true, 8) > interval(Class::Stock, true, 8) as u64);
        assert_eq!(stale_after(Class::Fx, false, 0), 3 * 3600);
    }
    #[test]
    fn a_new_key_drops_replies_meant_for_the_old_one() {
        let mut st = State::default();
        st.asked = vec![(1, vec!["stock:MSFT".into()]), (2, vec!["fx:USD/EUR".into()])];
        st.wait = [100, 100, 100];
        put(&mut st, "stock:MSFT", Ok(Got { price: 1.0, ..Default::default() }), 0.0);
        put(&mut st, "fx:USD/EUR", Ok(Got { price: 1.0, ..Default::default() }), 0.0);
        forget_shares(&mut st);
        assert_eq!(st.asked.len(), 1);
        assert_eq!(st.wait, [100, 100, 0]);
        assert_eq!(st.quotes.iter().map(|q| q.key.as_str()).collect::<Vec<_>>(), vec!["fx:USD/EUR"]);
    }
    #[test]
    fn builds_a_trend_for_shares() {
        let mut st = State::default();
        put(&mut st, "stock:MSFT", Ok(Got { price: 101.0, prev: Some(100.0), stamp: 1, ..Default::default() }), 0.0);
        assert_eq!(st.quotes[0].hist, vec![100.0, 101.0]);
        // The same trade again adds nothing; a new one adds a point.
        put(&mut st, "stock:MSFT", Ok(Got { price: 101.0, stamp: 1, ..Default::default() }), 0.0);
        assert_eq!(st.quotes[0].hist.len(), 2);
        put(&mut st, "stock:MSFT", Ok(Got { price: 102.0, stamp: 2, ..Default::default() }), 0.0);
        assert_eq!(st.quotes[0].hist, vec![100.0, 101.0, 102.0]);
        // A failure keeps the last figures.
        put(&mut st, "stock:MSFT", Err(Fail::Offline), 0.0);
        assert_eq!((st.quotes[0].price, st.quotes[0].fail.clone()), (Some(102.0), Some(Fail::Offline)));
    }
}
