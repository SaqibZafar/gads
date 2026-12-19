//! Timer: a focus countdown with a ring or a bar, a stopwatch, and the days left until a date the user picks.
use super::*;
use std::time::{Duration, Instant};

/// A clock that can be started, paused and reset. Time is read from the system's steady clock, not counted in
/// ticks, so it stays right when the dock is busy, asleep in the background or showing its settings.
#[derive(Default, Clone, Copy)]
pub struct Watch { from: Option<Instant>, banked: Duration }
impl Watch {
    pub fn running(&self) -> bool { self.from.is_some() }
    pub fn elapsed(&self) -> Duration { self.banked + self.from.map_or(Duration::ZERO, |f| f.elapsed()) }
    pub fn start(&mut self) { if self.from.is_none() { self.from = Some(Instant::now()); } }
    pub fn pause(&mut self) { if let Some(f) = self.from.take() { self.banked += f.elapsed(); } }
    pub fn reset(&mut self) { *self = Watch::default(); }
}

#[derive(Default)]
pub struct State { focus: Watch, stop: Watch }

pub static SPEC: Spec = Spec { id: "timer", name: "Timer", height, paint, click, tick, data: no_data, settings, animated: still };
const KIND: usize = TIMER;

/// The focus lengths on offer, in minutes.
pub const LENGTHS: [u32; 6] = [5, 10, 15, 25, 45, 60];
const START: u32 = 1;
const RESET: u32 = 2;
const LENGTH: u32 = 3;
const SW_START: u32 = 4;
const SW_RESET: u32 = 5;
const NAME: u32 = 20;
const DATE: u32 = 21;
const CLEAR: u32 = 22;
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// The chosen focus length; anything unexpected in the settings file falls back to 25 minutes.
pub fn minutes(s: Option<&str>) -> u32 {
    s.and_then(|s| s.trim().parse::<u32>().ok()).filter(|m| LENGTHS.contains(m)).unwrap_or(25)
}
/// "18:42" for minutes and seconds, "1:05:09" once there are hours.
pub fn clock(secs: u64) -> String {
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{:02}:{s:02}", secs / 60) }
}
/// Seconds left on a countdown, rounded up so it shows 25:00 at the start and 00:00 only at the very end.
pub fn left(len: u64, elapsed: Duration) -> u64 {
    let total = Duration::from_secs(len);
    if elapsed >= total { return 0; }
    let d = total - elapsed;
    d.as_secs() + u64::from(d.subsec_nanos() > 0)
}
/// A date typed as YYYY-MM-DD, checked to be a real day.
pub fn parse_date(s: &str) -> Option<(i32, i32, i32)> {
    let mut p = s.trim().splitn(3, '-');
    let (y, m, d) = (p.next()?, p.next()?, p.next()?);
    if y.len() != 4 || m.is_empty() || m.len() > 2 || d.is_empty() || d.len() > 2 { return None; }
    if !(y.chars().chain(m.chars()).chain(d.chars()).all(|c| c.is_ascii_digit())) { return None; }
    let (y, m, d) = (y.parse::<i32>().ok()?, m.parse::<i32>().ok()?, d.parse::<i32>().ok()?);
    if !(1..=12).contains(&m) || d < 1 || d > month_days(y, m) { return None; }
    Some((y, m, d))
}
fn month_days(y: i32, m: i32) -> i32 {
    match m { 2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29, 2 => 28, 4 | 6 | 9 | 11 => 30, _ => 31 }
}
/// Days since 1970-01-01 for a calendar date (Howard Hinnant's method), so two dates can be subtracted.
pub fn day_number(y: i32, m: i32, d: i32) -> i64 {
    let (y, m, d) = (y as i64 - i64::from(m <= 2), m as i64, d as i64);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}
/// Whether a date lies before today (today itself still counts as "is today").
pub fn passed(at: (i32, i32, i32), today: (i32, i32, i32)) -> bool {
    day_number(at.0, at.1, at.2) < day_number(today.0, today.1, today.2)
}

/// The countdown line: label, days to go, and the date. None when nothing is set or the day has passed.
fn countdown(a: &App) -> Option<(String, i64, (i32, i32, i32))> {
    if a.demo { return Some((t("Ramadan").to_string(), 51, (2027, 2, 8))); }
    let at = parse_date(a.kv("timer.until")?)?;
    if passed(at, a.date) { return None; }
    let (y, m, d) = a.date;
    let days = day_number(at.0, at.1, at.2) - day_number(y, m, d);
    Some((a.kv("timer.label").unwrap_or("").trim().to_string(), days, at))
}
/// Which wording the countdown takes: (has a name, days) folded into today, tomorrow or later.
#[derive(PartialEq, Debug)]
pub enum Wording { Today, Tomorrow, Later }
pub fn wording(days: i64) -> Wording { match days { i64::MIN..=0 => Wording::Today, 1 => Wording::Tomorrow, _ => Wording::Later } }
fn countdown_text(label: &str, days: i64) -> String {
    let k = n(&days.to_string());
    match (label.is_empty(), wording(days)) {
        (true, Wording::Today) => t("Today").to_string(),
        (true, Wording::Tomorrow) => t("Tomorrow").to_string(),
        (true, Wording::Later) => tf("{0} days to go", &[&k]),
        (false, Wording::Today) => tf("{0} is today", &[label]),
        (false, Wording::Tomorrow) => tf("{0} is tomorrow", &[label]),
        (false, Wording::Later) => tf("{0} in {1} days", &[label, &k]),
    }
}
fn date_text((y, m, d): (i32, i32, i32)) -> String {
    tf("{0} {1} {2}", &[&n(&d.to_string()), t(MONTHS[(m.clamp(1, 12) - 1) as usize]), &n(&y.to_string())])
}

/// What the focus timer shows: its length in seconds, the time used, and whether it is running.
fn focus(a: &App) -> (u64, Duration, bool) {
    if a.demo { return (25 * 60, Duration::from_secs(25 * 60 - (18 * 60 + 42)), false); }
    let w = a.ws.timer.focus;
    (u64::from(minutes(a.kv("timer.minutes"))) * 60, w.elapsed(), w.running())
}

fn height(a: &App, size: Size, _w: f32) -> f32 {
    let extra = if countdown(a).is_some() { 32.0 } else { 0.0 };
    match size { Size::S => 62.0, Size::M => 76.0 + extra, Size::L => 124.0 + extra }
}

/// An outlined button, 26 tall, no wider than `cap`: a long translation is set smaller, then cut, before it may
/// push the time off the card. Returns its width so the next one can be placed beside it.
fn button(a: &mut App, label: &str, right: f32, y: f32, code: u32, cap: f32) -> f32 {
    let natural = a.g.width(label, BODY, 600) + 22.0;
    let size = if natural > cap { META } else { BODY };
    let w = if natural > cap { (a.g.width(label, META, 600) + 14.0).min(cap) } else { natural.max(58.0_f32.min(cap)) };
    let x = right - w;
    let hot = a.wz(KIND, code, x, y, w, 26.0);
    let (ink, ink2, hover) = (a.th.ink, a.th.ink2, a.th.hover);
    if hot { a.g.fill(x, y, w, 26.0, 6.0, hover); }
    a.g.stroke(x + 0.5, y + 0.5, w - 1.0, 25.0, 6.0, if a.th.hc { ink } else { alpha(ink2, 0.55) }, 1.0);
    a.g.text(label, x + 3.0, y, w - 6.0, 25.0, size, 600, ink, Al::C);
    w
}

fn paint(a: &mut App, r: R, size: Size) {
    a.card(r);
    let (ink, ink2, accent, track, link) = (a.th.ink, a.th.ink2, a.th.accent, a.th.track, a.th.link);
    let (len, used, running) = focus(a);
    let rest = left(len, used);
    let frac = (used.as_secs_f32() / len.max(1) as f32).clamp(0.0, 1.0);
    let time = n(&clock(rest));
    if size == Size::S {
        let (cx, cy) = (r.x + 10.0 + 18.0, r.y + r.h / 2.0);
        let hot = a.wz(KIND, START, r.x + 6.0, cy - 22.0, 44.0, 44.0);
        a.g.ring(cx, cy, 16.0, 4.0, frac * 100.0, track, accent);
        if hot { a.g.dot(cx, cy, 12.0, a.th.hover); }
        a.g.icon(if running { '\u{E769}' } else { '\u{E768}' }, cx - 10.0, cy - 10.0, 20.0, 20.0, 11.0, ink);
        let x = r.x + 55.0;
        a.g.text(&time, x, r.y + 12.0, r.x + r.w - 8.0 - x, 22.0, 17.0, 600, ink, Al::L);
        a.g.text(t("Focus"), x, r.y + 33.0, r.x + r.w - 8.0 - x, 16.0, META, 400, ink2, Al::L);
        return;
    }
    let (ix, iw, y) = (r.x + 12.0, r.w - 24.0, r.y);
    a.g.text(t("Timer"), ix, y + 8.0, 90.0, 16.0, BODY, 600, ink, Al::L);
    // The length is chosen from a drop-down on its own label.
    let label = tf("Focus, {0} minutes", &[&n(&(len / 60).to_string())]);
    let lw = a.g.width(&label, META, 400).min(iw - 110.0);
    let hot = a.wz(KIND, LENGTH, ix + iw - lw - 16.0, y + 5.0, lw + 16.0, 22.0);
    a.g.text(&label, ix + iw - lw - 14.0, y + 8.0, lw, 16.0, META, 400, if hot { link } else { ink2 }, Al::R);
    a.g.icon('\u{E70D}', ix + iw - 10.0, y + 9.0, 10.0, 16.0, 8.0, if hot { link } else { ink2 });
    let mut bx = ix + iw;
    // The time keeps its full width; the two buttons share what is left.
    let cap = ((iw - a.g.width(&time, FIGURE, 600) - 22.0) / 2.0).max(44.0);
    bx -= button(a, t("Reset"), bx, y + 30.0, RESET, cap) + 6.0;
    let go = if running { t("Pause") } else if used > Duration::ZERO && rest > 0 { t("Resume") } else { t("Start") };
    bx -= button(a, go, bx, y + 30.0, START, cap);
    a.g.text(&time, ix, y + 25.0, (bx - ix - 6.0).max(40.0), 36.0, FIGURE, 600, ink, Al::L);
    a.g.fill(ix, y + 64.0, iw, 3.0, 1.5, track);
    if frac > 0.0 { a.g.fill(ix, y + 64.0, (iw * frac).max(3.0), 3.0, 1.5, accent); }
    let mut cy = y + 76.0;
    if size == Size::L {
        // The stopwatch: start, stop and reset, under a thin rule.
        a.g.fill(ix, y + 78.0, iw, 1.0, 0.0, track);
        let sw = a.ws.timer.stop;
        let (sw_used, sw_on) = if a.demo { (Duration::ZERO, false) } else { (sw.elapsed(), sw.running()) };
        let mut bx = ix + iw;
        let cap = ((iw - 96.0) / 2.0).max(44.0);
        bx -= button(a, t("Reset"), bx, y + 90.0, SW_RESET, cap) + 6.0;
        bx -= button(a, if sw_on { t("Stop") } else if sw_used > Duration::ZERO { t("Resume") } else { t("Start") }, bx, y + 90.0, SW_START, cap);
        let tw = (bx - ix - 6.0).max(40.0);
        a.g.text(t("Stopwatch"), ix, y + 84.0, tw, 16.0, META, 400, ink2, Al::L);
        a.g.text(&n(&clock(sw_used.as_secs())), ix, y + 99.0, tw, 24.0, TITLE, 600, ink, Al::L);
        cy = y + 124.0;
    }
    if let Some((label, days, at)) = countdown(a) {
        a.g.fill(ix, cy + 2.0, iw, 1.0, 0.0, track);
        let line = countdown_text(&label, days);
        let date = date_text(at);
        let dw = a.g.width(&date, META, 400).min(iw * 0.45);
        let hot = a.wz(KIND, NAME, ix, cy + 5.0, iw, 24.0);
        a.g.icon('\u{E787}', ix - 1.0, cy + 8.0, 14.0, 18.0, 11.0, ink2);
        a.g.text(&line, ix + 18.0, cy + 8.0, iw - dw - 26.0, 18.0, BODY, 600, if hot { link } else { ink }, Al::L);
        a.g.text(&date, ix + iw - dw, cy + 8.0, dw, 18.0, META, 400, ink2, Al::R);
    }
}

fn tick(a: &mut App) {
    if a.demo { return; }
    let (len, used, running) = focus(a);
    if !running || left(len, used) > 0 { return; }
    // Time is up: stop at zero and say so. Start begins a fresh round.
    a.ws.timer.focus.pause();
    let m = n(&(len / 60).to_string());
    // The notification is drawn on its own dark panel, so it takes the user's accent as chosen, not the themed one.
    let accent = crate::sys::ACCENTS.get(a.cfg.accent).map_or(a.th.accent, |c| c.1);
    a.notify(crate::Note { title: t("Focus time is over").to_string(), body: tf("{0} minutes done. Time for a short break.", &[&m]), icon: '\u{E916}', accent });
}

fn click(a: &mut App, code: u32) {
    match code {
        START => {
            let (len, used, running) = focus(a);
            let w = &mut a.ws.timer.focus;
            if running { w.pause(); } else { if left(len, used) == 0 { w.reset(); } w.start(); }
        }
        RESET => a.ws.timer.focus.reset(),
        LENGTH => {
            let cur = minutes(a.kv("timer.minutes"));
            let items: Vec<(String, bool)> = LENGTHS.iter().map(|&m| (tf("{0} minutes", &[&n(&m.to_string())]), m == cur)).collect();
            let i = a.popup(&items);
            if let Some(&m) = i.checked_sub(1).and_then(|i| LENGTHS.get(i)) {
                if m != cur { a.set_kv("timer.minutes", &m.to_string()); a.ws.timer.focus.reset(); }
            }
        }
        SW_START => { let w = &mut a.ws.timer.stop; if w.running() { w.pause(); } else { w.start(); } }
        SW_RESET => a.ws.timer.stop.reset(),
        NAME => {
            let cur = a.kv("timer.label").unwrap_or("").to_string();
            let Some(s) = a.prompt(t("What are you counting down to?"), &cur, false) else { return };
            let s: String = s.trim().chars().take(40).collect();
            if s.is_empty() { a.del_kv("timer.label"); } else { a.set_kv("timer.label", &s); }
            if a.kv("timer.until").and_then(parse_date).is_none() { click(a, DATE); }
        }
        DATE => {
            let mut title = t("Date, as YYYY-MM-DD");
            let mut text = a.kv("timer.until").unwrap_or("").to_string();
            // Ask again until the date is real and not already past, or the box is cancelled; an empty box removes
            // the countdown. A past date would be saved and then show nothing, which looks like the click did nothing.
            loop {
                let Some(s) = a.prompt(title, &text, false) else { return };
                if s.trim().is_empty() { a.del_kv("timer.until"); return; }
                match parse_date(&s) {
                    Some((y, m, d)) if !passed((y, m, d), a.date) => { a.set_kv("timer.until", &format!("{y:04}-{m:02}-{d:02}")); return; }
                    Some(_) => title = t("That day has passed. Type a later date"),
                    None => title = t("Not a date. Type it like 2027-02-18"),
                }
                text = s;
            }
        }
        CLEAR => { a.del_kv("timer.until"); a.del_kv("timer.label"); }
        _ => {}
    }
}

/// The focus length and the countdown.
fn settings(a: &mut App, y: f32) -> f32 {
    use crate::ui::{IW, IX};
    let set = a.kv("timer.until").and_then(parse_date);
    let h = 30.0 + 31.0 * 3.0 + 8.0;
    a.s_card(y, h);
    a.s_title(t("Timer"), y);
    if set.is_some() {
        let ink = a.th.ink;
        let link = a.th.link;
        let tw = a.g.width(t("Remove countdown"), META, 600);
        let hot = a.wz(KIND, CLEAR, IX + IW - tw - 6.0, y + 6.0, tw + 6.0, 22.0);
        a.g.text(t("Remove countdown"), IX + IW - tw - 6.0, y + 8.0, tw + 6.0, 18.0, META, 600, if hot { ink } else { link }, Al::R);
    }
    let len = tf("{0} minutes", &[&n(&minutes(a.kv("timer.minutes")).to_string())]);
    a.s_pick(t("Focus length"), &len, y + 29.0, Act::W(KIND, LENGTH));
    let label = a.kv("timer.label").unwrap_or("").to_string();
    a.s_pick(t("Count down to"), if label.is_empty() { t("Name it") } else { &label }, y + 60.0, Act::W(KIND, NAME));
    let date = set.map(date_text).unwrap_or_else(|| t("Not set").to_string());
    a.s_pick(t("Date"), &date, y + 91.0, Act::W(KIND, DATE));
    h + GAP
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lengths_from_settings() {
        assert_eq!(minutes(None), 25);
        assert_eq!(minutes(Some("45")), 45);
        assert_eq!(minutes(Some(" 5 ")), 5);
        assert_eq!(minutes(Some("7")), 25);
        assert_eq!(minutes(Some("-5")), 25);
        assert_eq!(minutes(Some("abc")), 25);
        assert_eq!(minutes(Some("99999999999999999999")), 25);
    }
    #[test]
    fn clock_faces() {
        assert_eq!(clock(0), "00:00");
        assert_eq!(clock(18 * 60 + 42), "18:42");
        assert_eq!(clock(60 * 60), "1:00:00");
        assert_eq!(clock(3909), "1:05:09");
        assert_eq!(clock(59), "00:59");
    }
    #[test]
    fn time_left_rounds_up() {
        assert_eq!(left(1500, Duration::ZERO), 1500);
        assert_eq!(left(1500, Duration::from_millis(300)), 1500);
        assert_eq!(left(1500, Duration::from_millis(1000)), 1499);
        assert_eq!(left(1500, Duration::from_millis(1499_900)), 1);
        assert_eq!(left(1500, Duration::from_secs(1500)), 0);
        assert_eq!(left(1500, Duration::from_secs(9999)), 0);
        assert_eq!(left(0, Duration::ZERO), 0);
    }
    #[test]
    fn dates() {
        assert_eq!(parse_date("2027-02-08"), Some((2027, 2, 8)));
        assert_eq!(parse_date(" 2027-2-8 "), Some((2027, 2, 8)));
        assert_eq!(parse_date("2028-02-29"), Some((2028, 2, 29)));
        assert_eq!(parse_date("2027-02-29"), None);
        assert_eq!(parse_date("2100-02-29"), None);
        assert_eq!(parse_date("2000-02-29"), Some((2000, 2, 29)));
        assert_eq!(parse_date("2027-13-01"), None);
        assert_eq!(parse_date("2027-04-31"), None);
        assert_eq!(parse_date("2027-00-10"), None);
        assert_eq!(parse_date("27-02-08"), None);
        assert_eq!(parse_date("2027-02"), None);
        assert_eq!(parse_date("2027-+2-08"), None);
        assert_eq!(parse_date("2027-02-08-01"), None);
        assert_eq!(parse_date(""), None);
        assert_eq!(parse_date("٢٠٢٧-٠٢-٠٨"), None);
    }
    #[test]
    fn days_between() {
        assert_eq!(day_number(1970, 1, 1), 0);
        assert_eq!(day_number(2000, 3, 1) - day_number(2000, 2, 28), 2);
        assert_eq!(day_number(2027, 2, 8) - day_number(2026, 12, 19), 51);
        assert_eq!(day_number(2027, 1, 1) - day_number(2026, 12, 31), 1);
        assert_eq!(day_number(1969, 12, 31), -1);
    }
    #[test]
    fn past_dates() {
        let today = (2026, 12, 19);
        assert!(passed((2026, 12, 18), today));
        assert!(passed((2025, 12, 31), today));
        assert!(!passed((2026, 12, 19), today), "today is not past");
        assert!(!passed((2026, 12, 20), today));
        assert!(!passed((2027, 1, 1), today));
    }
    #[test]
    fn countdown_wording() {
        // Strings themselves go through the language tables, which other tests switch, so only the choice is checked.
        assert_eq!(wording(51), Wording::Later);
        assert_eq!(wording(2), Wording::Later);
        assert_eq!(wording(1), Wording::Tomorrow);
        assert_eq!(wording(0), Wording::Today);
    }
    #[test]
    fn watch_pauses_and_resets() {
        let mut w = Watch::default();
        assert!(!w.running());
        assert_eq!(w.elapsed(), Duration::ZERO);
        w.start();
        assert!(w.running());
        std::thread::sleep(Duration::from_millis(20));
        w.pause();
        let e = w.elapsed();
        assert!(e >= Duration::from_millis(20));
        std::thread::sleep(Duration::from_millis(20));
        assert_eq!(w.elapsed(), e, "a paused watch does not move");
        w.start();
        w.start();
        assert!(w.elapsed() >= e);
        w.reset();
        assert!(!w.running());
        assert_eq!(w.elapsed(), Duration::ZERO);
    }
}
